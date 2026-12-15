use ab_glyph::{point, Font, FontArc, OutlinedGlyph, ScaleFont};
use anyhow::{Context, Result};
use fast_image_resize::{
    images::{Image, ImageRef},
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
};
use image::{DynamicImage, GrayImage, Luma, Pixel, RgbImage, Rgba, RgbaImage};
use std::{cell::RefCell, collections::VecDeque};

use crate::pipeline::types::{RecapperConfig, TextPosition};
use crate::recapper::font_resolver::load_font;

thread_local! {
    // Each Rayon worker can reuse the resizer's temporary buffers across photos.
    static FRAME_RESIZER: RefCell<Resizer> = RefCell::new(Resizer::new());
}

pub fn render_frame(
    image_path: &std::path::Path,
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
) -> Result<RgbImage> {
    let font = load_font(&config.font_path).or_else(|_| load_font("inter"))?;
    render_frame_with_font(image_path, config, date_str, location_str, &font)
}

pub fn render_frame_with_font(
    image_path: &std::path::Path,
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
    font: &FontArc,
) -> Result<RgbImage> {
    let image =
        image::open(image_path).with_context(|| format!("Cannot open {}", image_path.display()))?;
    Ok(render_image_with_font(
        image,
        config,
        date_str,
        location_str,
        font,
    ))
}

pub fn render_image_with_font(
    image: DynamicImage,
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
    font: &FontArc,
) -> RgbImage {
    render_framed_image_with_font(image, config, date_str, location_str, font, false)
}

pub(crate) fn render_framed_image_with_font(
    image: DynamicImage,
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
    font: &FontArc,
    fit_inside: bool,
) -> RgbImage {
    let (width, height) = config.resolution;
    let source = image.into_rgb8();
    let mut frame = if fit_inside {
        resize_to_fit(source, width, height)
    } else {
        resize_background(source, width, height, true)
    };
    draw_overlays(config, date_str, location_str, font, |x, y, color| {
        let pixel = frame.get_pixel_mut(x, y);
        let alpha = u16::from(color[3]);
        for channel in 0..3 {
            pixel[channel] = ((u16::from(color[channel]) * alpha
                + u16::from(pixel[channel]) * (255 - alpha)
                + 127)
                / 255) as u8;
        }
    });
    frame
}

fn resize_to_fit(source: RgbImage, width: u32, height: u32) -> RgbImage {
    let scale = (f64::from(width) / f64::from(source.width()))
        .min(f64::from(height) / f64::from(source.height()));
    let fitted_width = ((f64::from(source.width()) * scale).round() as u32).clamp(1, width);
    let fitted_height = ((f64::from(source.height()) * scale).round() as u32).clamp(1, height);
    let fitted = resize_background(source, fitted_width, fitted_height, false);
    let mut frame = RgbImage::new(width, height);
    image::imageops::replace(
        &mut frame,
        &fitted,
        i64::from((width - fitted_width) / 2),
        i64::from((height - fitted_height) / 2),
    );
    frame
}

fn resize_background(source: RgbImage, width: u32, height: u32, crop: bool) -> RgbImage {
    if source.dimensions() == (width, height) {
        return source;
    }
    let source = ImageRef::new(
        source.width(),
        source.height(),
        source.as_raw(),
        PixelType::U8x3,
    )
    .expect("valid RGB source");
    let mut destination = Image::new(width, height, PixelType::U8x3);
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
    let options = if crop { options.fit_into_destination(None) } else { options };
    FRAME_RESIZER.with_borrow_mut(|resizer| {
        resizer
            .resize(&source, &mut destination, &options)
            .expect("valid cover resize to RGB");
    });
    RgbImage::from_raw(width, height, destination.into_vec()).expect("valid RGB frame")
}

#[cfg(test)]
#[test]
fn landscape_fit_keeps_both_edges_visible_within_a_portrait_frame() {
    let source = RgbImage::from_fn(8, 4, |x, _| {
        if x < 4 { image::Rgb([255, 0, 0]) } else { image::Rgb([0, 0, 255]) }
    });
    let result = resize_to_fit(source, 8, 12);
    assert_eq!(result.get_pixel(0, 5).0, [255, 0, 0]);
    assert_eq!(result.get_pixel(7, 5).0, [0, 0, 255]);
    assert_eq!(result.get_pixel(0, 2).0, [0, 0, 0]);
}

pub fn preview_overlays(
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
    font: &FontArc,
) -> RgbaImage {
    let (width, height) = config.resolution;
    let mut overlay = RgbaImage::new(width, height);
    draw_overlays(config, date_str, location_str, font, |x, y, color| {
        overlay.get_pixel_mut(x, y).blend(&color);
    });
    let scale = (480.0 / width.max(height) as f32).min(1.0);
    if scale == 1.0 {
        overlay
    } else {
        image::imageops::resize(
            &overlay,
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    }
}

struct GlyphRun {
    glyphs: Vec<OutlinedGlyph>,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl GlyphRun {
    fn new(text: &str, font: &FontArc, size: f32) -> Option<Self> {
        let scaled = font.as_scaled(size);
        let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        let mut x = 0.0;
        let mut previous = None;
        let mut glyphs = Vec::new();
        for character in text.chars().filter(|character| !character.is_control()) {
            let mut glyph = scaled.scaled_glyph(character);
            if let Some(previous) = previous {
                x += scaled.kern(previous, glyph.id);
            }
            glyph.position = point(x, 0.0);
            x += scaled.h_advance(glyph.id);
            previous = Some(glyph.id);
            if let Some(outline) = scaled.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                left = left.min(bounds.min.x as i32);
                top = top.min(bounds.min.y as i32);
                right = right.max(bounds.max.x as i32);
                bottom = bottom.max(bounds.max.y as i32);
                glyphs.push(outline);
            }
        }
        (!glyphs.is_empty()).then(|| Self {
            glyphs,
            left,
            top,
            width: right - left,
            height: bottom - top,
        })
    }

    fn fit(text: &str, font: &FontArc, size: f32, width: i32, height: i32) -> Option<Self> {
        let mut size = size;
        loop {
            let run = Self::new(text, font, size)?;
            if run.width <= width && run.height <= height {
                return Some(run);
            }
            // Glyph bounds include rounding so leave a pixel for the next layout.
            let ratio = ((width - 1) as f32 / run.width as f32)
                .min((height - 1) as f32 / run.height as f32)
                .clamp(0.0, 0.99);
            size *= ratio;
            if size < 0.01 {
                return None;
            }
        }
    }

    fn mask(&self, padding: u32) -> GrayImage {
        let mut mask = GrayImage::new(
            self.width as u32 + padding * 2,
            self.height as u32 + padding * 2,
        );
        for glyph in &self.glyphs {
            let bounds = glyph.px_bounds();
            let x_offset = (bounds.min.x as i32 - self.left) as u32 + padding;
            let y_offset = (bounds.min.y as i32 - self.top) as u32 + padding;
            glyph.draw(|x, y, coverage| {
                let pixel = mask.get_pixel_mut(x + x_offset, y + y_offset);
                pixel[0] = pixel[0].max((coverage * 255.0).round() as u8);
            });
        }
        mask
    }
}

fn draw_overlays(
    config: &RecapperConfig,
    date_str: &str,
    location_str: &str,
    font: &FontArc,
    mut blend: impl FnMut(u32, u32, Rgba<u8>),
) {
    let (width, height) = (config.resolution.0 as i32, config.resolution.1 as i32);
    let shortest_edge = width.min(height);
    if shortest_edge < 16 || !(config.date_enabled || config.location_enabled) {
        return;
    }

    let outline = config
        .outline_width
        .clamp(0, 20)
        .min(shortest_edge as u32 / 20);
    let shadow = config
        .shadow_strength
        .clamp(0, 35)
        .min(shortest_edge as u32 / 10);
    let margin = (shortest_edge / 45).max((outline + shadow) as i32 + 2);
    let size = config.font_size.clamp(30, 200) as f32;
    let gap = 10 + (2 * outline + shadow) as i32;
    let stacked = config.date_enabled
        && config.location_enabled
        && !date_str.trim().is_empty()
        && matches!(
            config.location_position,
            TextPosition::AboveDate | TextPosition::BelowDate
        );
    let max_width = width - 2 * margin;
    let max_height = if stacked {
        (height - 2 * margin - gap) / 2
    } else {
        height - 2 * margin
    };
    if max_width <= 1 || max_height <= 1 {
        return;
    }

    let date = config
        .date_enabled
        .then(|| GlyphRun::fit(date_str, font, size, max_width, max_height))
        .flatten();
    let location = config
        .location_enabled
        .then(|| GlyphRun::fit(location_str, font, size, max_width, max_height))
        .flatten();
    let mut date_position = date.as_ref().map(|run| {
        anchor(
            &config.date_position,
            width,
            height,
            run,
            config.date_offset,
        )
    });
    let location_position = location.as_ref().map(|run| {
        if let (true, Some(date), Some((date_x, date_y))) = (stacked, &date, date_position) {
            let above = config.location_position == TextPosition::AboveDate;
            let (first_height, second_height) = if above {
                (run.height, date.height)
            } else {
                (date.height, run.height)
            };
            let offset = i64::from(config.location_offset.1);
            let gap = (i64::from(gap) + offset * if above { -1 } else { 1 }).clamp(
                0,
                i64::from(height - 2 * margin - first_height - second_height),
            ) as i32;
            let group_y = if above {
                date_y.saturating_sub(first_height + gap)
            } else {
                date_y
            }
            .clamp(margin, height - margin - first_height - gap - second_height);
            let second_y = group_y + first_height + gap;
            date_position = Some((date_x, if above { second_y } else { group_y }));
            let date_x = date_x.clamp(margin, width - margin - date.width);
            let x =
                (date_x + (date.width - run.width) / 2).saturating_add(config.location_offset.0);
            (x, if above { group_y } else { second_y })
        } else {
            anchor(
                &config.location_position,
                width,
                height,
                run,
                config.location_offset,
            )
        }
    });

    let fill = parse_color(&config.text_color).unwrap_or([255, 255, 255]);
    let border = parse_color(&config.outline_color).unwrap_or([0, 0, 0]);
    for (run, position) in [(&date, date_position), (&location, location_position)] {
        let (Some(run), Some((x, y))) = (run, position) else {
            continue;
        };
        let x = x.clamp(margin, width - margin - run.width) as u32 - outline;
        let y = y.clamp(margin, height - margin - run.height) as u32 - outline;
        let mask = run.mask(outline);
        let silhouette = (outline > 0).then(|| expand_mask(&mask, outline));
        if shadow > 0 {
            blend_mask(
                silhouette.as_ref().unwrap_or(&mask),
                x + shadow,
                y + shadow,
                [0, 0, 0],
                180,
                &mut blend,
            );
        }
        if let Some(silhouette) = silhouette {
            blend_mask(&silhouette, x, y, border, 255, &mut blend);
        }
        blend_mask(&mask, x, y, fill, 255, &mut blend);
    }
}

fn anchor(
    position: &TextPosition,
    width: i32,
    height: i32,
    run: &GlyphRun,
    (offset_x, offset_y): (i32, i32),
) -> (i32, i32) {
    let x = match position {
        TextPosition::TopLeft | TextPosition::MiddleLeft | TextPosition::BottomLeft => 50,
        TextPosition::TopRight | TextPosition::MiddleRight | TextPosition::BottomRight => {
            width - run.width - 50
        }
        _ => (width - run.width) / 2,
    };
    let y = match position {
        TextPosition::TopLeft | TextPosition::TopCenter | TextPosition::TopRight => 50,
        TextPosition::MiddleLeft | TextPosition::MiddleCenter | TextPosition::MiddleRight => {
            (height - run.height) / 2
        }
        _ => height - run.height - 50,
    };
    (x.saturating_add(offset_x), y.saturating_add(offset_y))
}

fn parse_color(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

fn blend_mask(
    mask: &GrayImage,
    left: u32,
    top: u32,
    [red, green, blue]: [u8; 3],
    opacity: u8,
    blend: &mut impl FnMut(u32, u32, Rgba<u8>),
) {
    for (x, y, &Luma([coverage])) in mask.enumerate_pixels() {
        if coverage > 0 {
            let alpha = (u16::from(coverage) * u16::from(opacity) / 255) as u8;
            blend(left + x, top + y, Rgba([red, green, blue, alpha]));
        }
    }
}

/// A separable maximum filter grows the anti-aliased glyph mask in linear time,
/// regardless of outline width.
fn expand_mask(mask: &GrayImage, radius: u32) -> GrayImage {
    let mut horizontal = GrayImage::new(mask.width(), mask.height());
    let mut expanded = GrayImage::new(mask.width(), mask.height());
    let mut window = VecDeque::new();
    for y in 0..mask.height() {
        maximum_filter(
            mask.width(),
            radius,
            &mut window,
            |x| mask.get_pixel(x, y)[0],
            |x, value| horizontal.put_pixel(x, y, Luma([value])),
        );
    }
    for x in 0..mask.width() {
        maximum_filter(
            mask.height(),
            radius,
            &mut window,
            |y| horizontal.get_pixel(x, y)[0],
            |y, value| expanded.put_pixel(x, y, Luma([value])),
        );
    }
    expanded
}

fn maximum_filter(
    length: u32,
    radius: u32,
    window: &mut VecDeque<(u32, u8)>,
    read: impl Fn(u32) -> u8,
    mut write: impl FnMut(u32, u8),
) {
    window.clear();
    let mut next = 0;
    for index in 0..length {
        while window
            .front()
            .is_some_and(|(position, _)| *position + radius < index)
        {
            window.pop_front();
        }
        while next < length && next <= index + radius {
            let value = read(next);
            while window
                .back()
                .is_some_and(|(_, previous)| *previous <= value)
            {
                window.pop_back();
            }
            window.push_back((next, value));
            next += 1;
        }
        write(index, window.front().expect("nonempty filter window").1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_long_stacked_text_inside_the_frame_with_outline_and_offsets() {
        let mut config = RecapperConfig {
            resolution: (320, 420),
            font_size: 200,
            date_position: TextPosition::BottomRight,
            date_offset: (i32::MAX, i32::MAX),
            location_position: TextPosition::BelowDate,
            location_offset: (i32::MIN, i32::MAX),
            outline_width: 16,
            shadow_strength: 35,
            text_color: "#ff0000".into(),
            outline_color: "#00ff00".into(),
            ..Default::default()
        };
        let inter = load_font("inter").unwrap();
        let date = "24 August 2026";
        let location = "Stratford-upon-Avon, Warwickshire, United Kingdom";
        let mut painted = [0; 2];
        draw_overlays(&config, date, location, &inter, |x, y, color| {
            assert!(x > 0 && x < 319 && y > 0 && y < 419, "{x}, {y}");
            if color[0] > 0 {
                painted[0] += 1;
            }
            if color[1] > 0 {
                painted[1] += 1;
            }
        });
        assert!(painted.into_iter().all(|pixels| pixels > 100));

        config.location_position = TextPosition::AboveDate;
        config.date_offset.1 = i32::MIN;
        draw_overlays(&config, date, location, &inter, |x, y, _| {
            assert!(x > 0 && x < 319 && y > 0 && y < 419, "{x}, {y}");
        });
    }

    #[test]
    fn preview_and_export_use_the_same_font_and_fill() {
        let config = RecapperConfig {
            resolution: (300, 400),
            font_size: 70,
            location_enabled: false,
            outline_width: 0,
            shadow_strength: 0,
            text_color: "#fc8050".into(),
            ..Default::default()
        };
        let date = "September";
        let inter = load_font("inter").unwrap();
        let bebas = load_font("bebas").unwrap();
        let preview = preview_overlays(&config, date, "", &bebas);
        assert_ne!(preview, preview_overlays(&config, date, "", &inter));

        let source = DynamicImage::ImageRgb8(RgbImage::new(600, 600));
        let frame = render_image_with_font(source, &config, date, "", &bebas);
        assert_eq!(frame.dimensions(), (300, 400));
        let full_coverage_pixels = preview
            .enumerate_pixels()
            .filter(|(_, _, pixel)| pixel[3] == 255);
        let mut count = 0;
        for (x, y, pixel) in full_coverage_pixels {
            count += 1;
            assert_eq!(&pixel.0[..3], &[252, 128, 80]);
            assert_eq!(&frame.get_pixel(x, y).0, &[252, 128, 80]);
        }
        assert!(count > 100);
    }
}
