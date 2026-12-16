use anyhow::{Context, Result};
use fast_image_resize::{images::{Image, ImageRef}, PixelType, ResizeOptions, Resizer};
use image::{DynamicImage, GenericImage, GenericImageView, ImageFormat, Rgba};
use std::path::Path;

use crate::pipeline::types::{OutputFormat, PipCorner};
use crate::pipeline::photo_edits::{self, PhotoEdits, PhotoFrame};

/// Convert an image file from its source format to the target format.
pub fn convert_image(
    input: &Path,
    output: &Path,
    format: &OutputFormat,
    quality: u8,
) -> Result<()> {
    let img = photo_edits::open_upright(input)?;
    let rgb = img.into_rgb8();
    save_rgb_image(&rgb, output, format, quality)?;
    Ok(())
}

/// Save an RGB8 image buffer to disk with the given format and quality.
pub fn save_rgb_image(
    img: &image::RgbImage,
    output: &Path,
    format: &OutputFormat,
    quality: u8,
) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match format {
        OutputFormat::Jpeg => {
            let mut out = std::io::BufWriter::new(
                std::fs::File::create(output)
                    .with_context(|| format!("Cannot create {}", output.display()))?,
            );
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
            encoder.encode_image(img)?;
            std::io::Write::flush(&mut out)?;
        }
        OutputFormat::WebP => {
            image::DynamicImage::ImageRgb8(img.clone())
                .save_with_format(output, ImageFormat::WebP)?;
        }
        OutputFormat::Png => {
            image::DynamicImage::ImageRgb8(img.clone())
                .save_with_format(output, ImageFormat::Png)?;
        }
    }
    Ok(())
}

/// Open an image and copy it (format-converting as needed) to the output path.
pub fn copy_image(input: &Path, output: &Path, format: &OutputFormat, quality: u8) -> Result<()> {
    convert_image(input, output, format, quality)
}

/// Create a Picture-in-Picture composite: secondary camera overlaid on primary.
/// Match the inset geometry measured from 1080x1440 native BeReal exports.
pub fn combine_pip(
    primary_path: &Path,
    secondary_path: &Path,
    corner: PipCorner,
) -> Result<DynamicImage> {
    compose_pip(photo_edits::open_upright(primary_path)?, photo_edits::open_upright(secondary_path)?, corner)
}

pub fn compose_pip(primary: DynamicImage, secondary: DynamicImage, corner: PipCorner) -> Result<DynamicImage> {

    let (pw, ph) = primary.dimensions();
    let (sw, sh) = secondary.dimensions();

    if pw == 0 || ph == 0 {
        anyhow::bail!("Primary image has invalid zero dimensions: {}x{}", pw, ph);
    }
    if sw == 0 || sh == 0 {
        anyhow::bail!("Secondary image has invalid zero dimensions: {}x{}", sw, sh);
    }

    let scale = pw.min(ph) as f64 / 1080.0;
    // The quarter-pixel offset reproduces the partially covered straight edges.
    let margin = 29.75 * scale;
    // Keep the secondary's aspect ratio. The familiar portrait inset has an
    // inner long edge of 428px and an 8px total border at the reference scale.
    let inner_long = 428.0 * scale;
    let ratio_scale = inner_long / sw.max(sh) as f64;
    let w = sw as f64 * ratio_scale + 8.0 * scale;
    let h = sh as f64 * ratio_scale + 8.0 * scale;

    let (x, y) = match corner {
        PipCorner::TopLeft => (margin, margin),
        PipCorner::TopRight => (pw as f64 - w - margin, margin),
        PipCorner::BottomLeft => (margin, ph as f64 - h - margin),
        PipCorner::BottomRight => (pw as f64 - w - margin, ph as f64 - h - margin),
    };
    let border = 4.0 * scale;
    let radius = 33.0 * scale;
    let inner_x = x + border;
    let inner_y = y + border;
    let inner_w = (w - 2.0 * border).max(1.0);
    let inner_h = (h - 2.0 * border).max(1.0);
    let inner_radius = (radius - border).max(0.0);

    let inset_w = inner_w.round() as u32;
    let inset_h = inner_h.round() as u32;
    let source = secondary.into_rgba8();
    let resized = resize_lanczos(source.as_raw(), sw, sh, inset_w, inset_h, PixelType::U8x4)?;
    let secondary_resized = image::RgbaImage::from_raw(inset_w, inset_h, resized)
        .context("Invalid resized inset")?;
    let mut canvas = primary.into_rgba8();
    let x_start = ((x - 1.0).floor().max(0.0) as u32).min(pw);
    let y_start = ((y - 1.0).floor().max(0.0) as u32).min(ph);
    let x_end = ((x + w + 1.0).ceil().max(0.0) as u32).min(pw);
    let y_end = ((y + h + 1.0).ceil().max(0.0) as u32).min(ph);

    for cy in y_start..y_end {
        for cx in x_start..x_end {
            let px = cx as f64 + 0.5;
            let py = cy as f64 + 0.5;
            let outer_alpha = rounded_rect_coverage(px, py, x, y, w, h, radius);
            if outer_alpha <= 0.0 {
                continue;
            }
            let inner_alpha =
                rounded_rect_coverage(px, py, inner_x, inner_y, inner_w, inner_h, inner_radius);
            if inner_alpha == 0.0 {
                let dst = canvas.get_pixel_mut(cx, cy);
                for channel in 0..3 {
                    dst[channel] = (dst[channel] as f64 * (1.0 - outer_alpha)).round() as u8;
                }
                dst[3] = 255;
                continue;
            }
            let dst = canvas.get_pixel(cx, cy);
            let sx = (((px - inner_x) / inner_w * secondary_resized.width() as f64).floor() as i64)
                .clamp(0, secondary_resized.width() as i64 - 1) as u32;
            let sy = (((py - inner_y) / inner_h * secondary_resized.height() as f64).floor() as i64)
                .clamp(0, secondary_resized.height() as i64 - 1) as u32;
            let src = secondary_resized.get_pixel(sx, sy);
            if inner_alpha == 1.0 {
                canvas.put_pixel(cx, cy, Rgba([src[0], src[1], src[2], 255]));
                continue;
            }
            let mut out = [0u8; 4];
            for channel in 0..3 {
                let black_with_primary = dst[channel] as f64 * (1.0 - outer_alpha);
                out[channel] = (black_with_primary * (1.0 - inner_alpha)
                    + src[channel] as f64 * inner_alpha)
                    .round() as u8;
            }
            out[3] = 255;
            canvas.put_pixel(cx, cy, Rgba(out));
        }
    }

    Ok(DynamicImage::ImageRgba8(canvas))
}

/// Create a side-by-side composite: both images placed horizontally at equal height.
pub fn combine_side_by_side(primary_path: &Path, secondary_path: &Path) -> Result<DynamicImage> {
    compose_side_by_side(photo_edits::open_upright(primary_path)?, photo_edits::open_upright(secondary_path)?)
}

pub fn compose_side_by_side(primary: DynamicImage, secondary: DynamicImage) -> Result<DynamicImage> {

    let (pw, ph) = primary.dimensions();
    let target_h = ph;
    let (sw, sh) = secondary.dimensions();

    if pw == 0 || ph == 0 {
        anyhow::bail!("Primary image has invalid zero dimensions: {}x{}", pw, ph);
    }
    if sw == 0 || sh == 0 {
        anyhow::bail!("Secondary image has invalid zero dimensions: {}x{}", sw, sh);
    }

    // Scale secondary to same height as primary
    let new_sw = (sw.saturating_mul(target_h) / sh.max(1)).max(1);
    let secondary_resized = if (sw, sh) == (new_sw, target_h) {
        secondary.into_rgb8()
    } else {
        let source = secondary.into_rgb8();
        let resized = resize_lanczos(source.as_raw(), sw, sh, new_sw, target_h, PixelType::U8x3)?;
        image::RgbImage::from_raw(new_sw, target_h, resized).context("Invalid resized photo")?
    };
    let primary_rgb = primary.into_rgb8();

    // Create wide canvas
    let total_w = pw.saturating_add(new_sw);
    let mut canvas = image::RgbImage::new(total_w, target_h);
    canvas.copy_from(&primary_rgb, 0, 0)?;
    canvas.copy_from(&secondary_resized, pw, 0)?;

    Ok(DynamicImage::ImageRgb8(canvas))
}

fn resize_lanczos(
    pixels: &[u8], width: u32, height: u32, target_width: u32, target_height: u32, pixel_type: PixelType,
) -> Result<Vec<u8>> {
    let source = ImageRef::new(width, height, pixels, pixel_type)?;
    let mut destination = Image::new(target_width, target_height, pixel_type);
    Resizer::new().resize(&source, &mut destination, &ResizeOptions::new().use_alpha(false))?;
    Ok(destination.into_vec())
}

/// Shared by previews and every still-photo export. Camera edits always precede
/// framing/composition; swapping display roles never changes camera identity.
pub fn render_photo(primary_path: &Path, secondary_path: Option<&Path>, kind: &str, edits: PhotoEdits, corner: PipCorner, preview_limit: Option<u32>) -> Result<DynamicImage> {
    let load = |path: &Path, rotation, flip: bool| -> Result<DynamicImage> {
        let image = if let Some(limit) = preview_limit {
            photo_edits::rotate(photo_edits::preview_source(path, limit)?, rotation)?
        } else {
            photo_edits::open_edited(path, rotation, PhotoFrame::Auto)?
        };
        Ok(if flip { image.fliph() } else { image })
    };
    if kind == "secondary_only" {
        let secondary = secondary_path.ok_or_else(|| anyhow::anyhow!("No secondary photo available"))?;
        return Ok(photo_edits::fit_frame(load(secondary, edits.secondary_rotation, edits.secondary_flip)?, edits.frame));
    }
    let primary = load(primary_path, edits.primary_rotation, edits.primary_flip)?;
    if kind == "primary_only" || secondary_path.is_none() {
        return Ok(photo_edits::fit_frame(primary, edits.frame));
    }
    let secondary = load(secondary_path.unwrap(), edits.secondary_rotation, edits.secondary_flip)?;
    if kind == "combined_sidebyside" {
        return Ok(photo_edits::fit_frame(compose_side_by_side(primary, secondary)?, edits.frame));
    }
    compose_pip(photo_edits::fit_frame(primary, edits.frame), secondary, edits.pip_corner.unwrap_or(corner))
}

/// One-pixel anti-aliasing around a rounded rectangle's signed-distance edge.
fn rounded_rect_coverage(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64, r: f64) -> f64 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let qx = (px - (x + w / 2.0)).abs() - (w / 2.0 - r);
    let qy = (py - (y + h / 2.0)).abs() - (h / 2.0 - r);
    if qx <= 0.0 || qy <= 0.0 {
        return (0.5 + r - qx.max(qy)).clamp(0.0, 1.0);
    }
    let distance = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    (0.5 - distance).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landscape_and_portrait_insets_keep_proportions_in_every_corner() {
        for (pw, ph) in [(1080, 1440), (1440, 1080)] {
            for (sw, sh) in [(320, 428), (428, 320)] {
                for corner in [PipCorner::TopLeft, PipCorner::TopRight, PipCorner::BottomLeft, PipCorner::BottomRight] {
                    let primary = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(pw, ph, image::Rgb([255, 255, 255])));
                    let secondary = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(sw, sh, image::Rgb([255, 0, 0])));
                    let result = compose_pip(primary, secondary, corner).unwrap().to_rgb8();
                    let mut min_x = pw; let mut max_x = 0; let mut min_y = ph; let mut max_y = 0;
                    for (x, y, pixel) in result.enumerate_pixels() {
                        if pixel.0 == [255, 0, 0] { min_x = min_x.min(x); max_x = max_x.max(x); min_y = min_y.min(y); max_y = max_y.max(y); }
                    }
                    assert!(((max_x - min_x + 1) as f64 / (max_y - min_y + 1) as f64 - sw as f64 / sh as f64).abs() < 0.01);
                    let left = matches!(corner, PipCorner::TopLeft | PipCorner::BottomLeft);
                    let top = matches!(corner, PipCorner::TopLeft | PipCorner::TopRight);
                    assert_eq!(min_x < pw / 2, left);
                    assert_eq!(min_y < ph / 2, top);
                    assert_eq!(if left { min_x } else { pw - 1 - max_x }, 34);
                    assert_eq!(if top { min_y } else { ph - 1 - max_y }, 34);
                }
            }
        }
    }

    #[test]
    fn rendering_rotates_cameras_independently_before_composition() {
        let dir = std::env::temp_dir().join(format!("bereal_camera_edits_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("primary.png"); let s = dir.join("secondary.png");
        let primary = image::RgbImage::from_fn(108, 144, |x, y| image::Rgb([x as u8, y as u8, 0]));
        let secondary = image::RgbImage::from_fn(32, 44, |x, y| image::Rgb([0, x as u8, y as u8]));
        primary.save(&p).unwrap(); secondary.save(&s).unwrap();
        for pr in [0, 90, 180, 270] {
            for sr in [0, 90, 180, 270] {
                let edits = PhotoEdits { primary_rotation: pr, secondary_rotation: sr, ..Default::default() };
                let large = render_photo(&p, Some(&s), "primary_only", edits, PipCorner::TopLeft, None).unwrap().to_rgb8();
                let small = render_photo(&p, Some(&s), "secondary_only", edits, PipCorner::TopLeft, None).unwrap().to_rgb8();
                assert_eq!(large, photo_edits::rotate(DynamicImage::ImageRgb8(primary.clone()), pr).unwrap().to_rgb8());
                assert_eq!(small, photo_edits::rotate(DynamicImage::ImageRgb8(secondary.clone()), sr).unwrap().to_rgb8());
                let combined = render_photo(&p, Some(&s), "combined_pip", edits, PipCorner::BottomRight, None).unwrap().to_rgb8();
                assert_eq!(combined.dimensions(), large.dimensions());
                assert_eq!(combined.get_pixel(0, 0), large.get_pixel(0, 0));
            }
        }
        assert!(render_photo(&p, None, "secondary_only", PhotoEdits::default(), PipCorner::TopLeft, None).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rounded_border_matches_native_reference_coordinates() {
        // Native 1080x1440 references have black at these samples, and background
        // immediately outside them. The corner also follows a 33 px circle.
        let alpha = |x: f64, y: f64| {
            rounded_rect_coverage(x + 0.5, y + 0.5, 29.75, 29.75, 328.0, 436.0, 33.0)
        };
        assert_eq!(alpha(30.0, 70.0), 1.0);
        assert!(alpha(29.0, 70.0) > 0.0 && alpha(29.0, 70.0) < 1.0);
        assert_eq!(alpha(28.0, 70.0), 0.0);
        assert!(alpha(56.0, 30.0) > 0.5);
        assert_eq!(alpha(45.0, 30.0), 0.0);
        assert_eq!(alpha(200.0, 466.0), 0.0);

        // First and last black pixels sampled from two of the supplied native
        // JPEGs. JPEG compression moves a threshold crossing by up to one pixel.
        let native_edges: [(i32, i32, i32); 11] = [
            (30, 56, 330),
            (33, 48, 339),
            (36, 43, 343),
            (39, 40, 346),
            (42, 37, 349),
            (45, 35, 351),
            (48, 33, 353),
            (51, 32, 354),
            (54, 31, 355),
            (57, 30, 356),
            (60, 30, 356),
        ];
        for (y, native_left, native_right) in native_edges {
            let left = (25..80)
                .find(|&x| alpha(x as f64, y as f64) >= 0.5)
                .unwrap();
            let right = (300..365)
                .rev()
                .find(|&x| alpha(x as f64, y as f64) >= 0.5)
                .unwrap();
            assert!((left - native_left).abs() <= 1, "left edge at y={y}");
            assert!((right - native_right).abs() <= 1, "right edge at y={y}");
        }
    }

    #[test]
    fn composite_places_the_native_sized_inset() {
        let directory = std::env::temp_dir().join(format!(
            "bereal_pip_geometry_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let primary_path = directory.join("primary.png");
        let secondary_path = directory.join("secondary.png");
        image::RgbImage::from_pixel(1080, 1440, image::Rgb([255, 255, 255]))
            .save(&primary_path)
            .unwrap();
        image::RgbImage::from_pixel(320, 428, image::Rgb([200, 100, 50]))
            .save(&secondary_path)
            .unwrap();

        let result = combine_pip(&primary_path, &secondary_path, PipCorner::TopLeft)
            .unwrap()
            .to_rgb8();
        assert_eq!(result.dimensions(), (1080, 1440));
        assert_eq!(result.get_pixel(28, 100).0, [255, 255, 255]);
        assert_eq!(result.get_pixel(31, 100).0, [0, 0, 0]);
        assert_eq!(result.get_pixel(100, 100).0, [200, 100, 50]);
        assert_eq!(result.get_pixel(45, 30).0, [255, 255, 255]);
        assert_eq!(result.get_pixel(200, 466).0, [255, 255, 255]);

        // Test bottom-right placement
        let result_br = combine_pip(&primary_path, &secondary_path, PipCorner::BottomRight)
            .unwrap()
            .to_rgb8();
        assert_eq!(result_br.dimensions(), (1080, 1440));
        // Top-left is now primary white
        assert_eq!(result_br.get_pixel(100, 100).0, [255, 255, 255]);
        // Inset is at bottom-right (center around 1080 - 164 = 916, 1440 - 218 = 1222)
        assert_eq!(result_br.get_pixel(916, 1222).0, [200, 100, 50]);

        std::fs::remove_file(primary_path).unwrap();
        std::fs::remove_file(secondary_path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
