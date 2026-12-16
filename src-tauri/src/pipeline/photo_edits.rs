use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::types::PipCorner;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PhotoEdits {
    pub primary_rotation: u16,
    pub primary_flip: bool,
    pub secondary_flip: bool,
    pub secondary_rotation: u16,
    pub pip_corner: Option<PipCorner>,
    pub frame: PhotoFrame,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhotoFrame {
    #[default]
    Auto,
    Portrait,
    Landscape,
}

/// Decode EXIF orientation once, including mirrored orientations. Encoders write
/// fresh pixels/metadata, so a viewer cannot accidentally apply the tag twice.
pub fn open_upright(path: &Path) -> Result<DynamicImage> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)
        .with_context(|| format!("Cannot decode {}", path.display()))?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Keep only small, EXIF-normalized preview pixels. File changes invalidate the
/// entry; full-resolution exports always decode the source independently.
pub fn preview_source(path: &Path, limit: u32) -> Result<DynamicImage> {
    use std::{collections::VecDeque, path::PathBuf, sync::{Mutex, OnceLock}, time::SystemTime};
    type Entry = (PathBuf, u64, Option<SystemTime>, u32, DynamicImage);
    static CACHE: OnceLock<Mutex<VecDeque<Entry>>> = OnceLock::new();
    let metadata = std::fs::metadata(path)?;
    let modified = metadata.modified().ok();
    let cache = CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    {
        let mut entries = cache.lock().map_err(|_| anyhow::anyhow!("Preview cache unavailable"))?;
        if let Some(index) = entries.iter().position(|entry| entry.0 == path && entry.1 == metadata.len() && entry.2 == modified && entry.3 == limit) {
            let entry = entries.remove(index).unwrap();
            let image = entry.4.clone();
            entries.push_back(entry);
            return Ok(image);
        }
    }
    let image = DynamicImage::ImageRgb8(open_upright(path)?.thumbnail(limit, limit).to_rgb8());
    let mut entries = cache.lock().map_err(|_| anyhow::anyhow!("Preview cache unavailable"))?;
    entries.retain(|entry| entry.0 != path);
    while entries.len() >= 12 { entries.pop_front(); }
    entries.push_back((path.to_path_buf(), metadata.len(), modified, limit, image.clone()));
    Ok(image)
}

pub fn rotate(image: DynamicImage, degrees: u16) -> Result<DynamicImage> {
    Ok(match degrees {
        0 => image,
        90 => image.rotate90(),
        180 => image.rotate180(),
        270 => image.rotate270(),
        _ => anyhow::bail!("Photo rotation must be 0, 90, 180 or 270 degrees"),
    })
}

pub fn open_edited(path: &Path, degrees: u16, frame: PhotoFrame) -> Result<DynamicImage> {
    Ok(fit_frame(rotate(open_upright(path)?, degrees)?, frame))
}

/// Explicit framing fits the entire image without cropping or stretching.
pub fn fit_frame(image: DynamicImage, frame: PhotoFrame) -> DynamicImage {
    if frame == PhotoFrame::Auto {
        return image;
    }
    let (w, h) = image.dimensions();
    let long = w.max(h).max(4);
    let short = (long as f64 * 0.75).round() as u32;
    let (tw, th) = if frame == PhotoFrame::Landscape {
        (long, short)
    } else {
        (short, long)
    };
    let resized = image
        .resize(tw, th, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    let mut canvas = image::RgbImage::new(tw, th);
    image::imageops::overlay(
        &mut canvas,
        &resized,
        ((tw - resized.width()) / 2) as i64,
        ((th - resized.height()) / 2) as i64,
    );
    DynamicImage::ImageRgb8(canvas)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoInspection {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub exif_orientation: u8,
    pub error: Option<String>,
    pub content: Option<super::orientation_detector::ContentOrientation>,
    pub content_error: Option<String>,
}

pub fn inspect(path: &str) -> PhotoInspection {
    let result = (|| -> Result<(u32, u32, u8)> {
        let mut decoder = ImageReader::open(path)?
            .with_guessed_format()?
            .into_decoder()?;
        let orientation = decoder.orientation()?;
        let (w, h) = decoder.dimensions();
        let tag = orientation.to_exif();
        let (w, h) = if (5..=8).contains(&tag) {
            (h, w)
        } else {
            (w, h)
        };
        Ok((w, h, tag))
    })();
    match result {
        Ok((width, height, exif_orientation)) => PhotoInspection {
            path: path.into(),
            width,
            height,
            exif_orientation,
            error: None,
            content: None,
            content_error: None,
        },
        Err(e) => PhotoInspection {
            path: path.into(),
            width: 0,
            height: 0,
            exif_orientation: 1,
            error: Some(e.to_string()),
            content: None,
            content_error: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_turns_keep_pixel_identity_and_four_turns_restore_original() {
        let pixels = image::RgbImage::from_fn(4, 6, |x, y| image::Rgb([x as u8, y as u8, 0]));
        let original = DynamicImage::ImageRgb8(pixels.clone());
        let sideways = rotate(original.clone(), 90).unwrap().to_rgb8();
        assert_eq!(sideways.dimensions(), (6, 4));
        assert_eq!(sideways.get_pixel(5, 0), pixels.get_pixel(0, 0));
        let upside_down = rotate(original.clone(), 180).unwrap().to_rgb8();
        assert_eq!(upside_down.get_pixel(3, 5), pixels.get_pixel(0, 0));
        let mut restored = original.clone();
        for _ in 0..4 {
            restored = rotate(restored, 90).unwrap();
        }
        assert_eq!(restored.to_rgb8(), pixels);
        assert!(rotate(original, 45).is_err());
    }

    #[test]
    fn fixed_frames_fit_without_stretching_or_cropping() {
        let portrait =
            DynamicImage::ImageRgb8(image::RgbImage::from_pixel(30, 40, image::Rgb([255, 0, 0])));
        let result = fit_frame(portrait, PhotoFrame::Landscape).to_rgb8();
        assert_eq!(result.dimensions(), (40, 30));
        assert_eq!(result.get_pixel(0, 15).0, [0, 0, 0]);
        assert_eq!(result.get_pixel(20, 0).0, [255, 0, 0]);
        assert_eq!(result.get_pixel(20, 29).0, [255, 0, 0]);
    }

    #[test]
    fn exif_all_orientations_are_applied_once_and_inspected_in_display_coordinates() {
        use image::codecs::jpeg::JpegEncoder;
        let dir = std::env::temp_dir().join(format!("bereal_orientation_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let original = image::RgbImage::from_fn(40, 60, |x, y| {
            image::Rgb([(x * 5) as u8, (y * 3) as u8, 20])
        });
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 100)
            .encode_image(&original)
            .unwrap();
        let decoded = image::load_from_memory(&jpeg).unwrap();
        for tag in 1u8..=8 {
            let mut exif =
                b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x01\0\0\0\0\0\0\0"
                    .to_vec();
            exif[24] = tag;
            let mut tagged = jpeg[..2].to_vec();
            tagged.extend_from_slice(&[0xff, 0xe1]);
            tagged.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
            tagged.extend_from_slice(&exif);
            tagged.extend_from_slice(&jpeg[2..]);
            let path = dir.join(format!("{tag}.jpg"));
            std::fs::write(&path, tagged).unwrap();
            let info = inspect(path.to_str().unwrap());
            assert_eq!(info.exif_orientation, tag);
            assert_eq!(
                (info.width, info.height),
                if tag >= 5 { (60, 40) } else { (40, 60) }
            );
            let normalized = open_upright(&path).unwrap();
            let mut expected = decoded.clone();
            expected.apply_orientation(image::metadata::Orientation::from_exif(tag).unwrap());
            assert_eq!(normalized.to_rgb8(), expected.to_rgb8());
            let output = dir.join(format!("normalized-{tag}.jpg"));
            super::super::image_ops::save_rgb_image(
                &normalized.to_rgb8(),
                &output,
                &super::super::types::OutputFormat::Jpeg,
                95,
            )
            .unwrap();
            assert_eq!(inspect(output.to_str().unwrap()).exif_orientation, 1);
            assert_eq!(
                open_upright(&output).unwrap().dimensions(),
                normalized.dimensions()
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_photos_are_reported_per_file() {
        let inspection = inspect("nonexistent-orientation-fixture.jpg");
        assert!(inspection.error.is_some());
        assert_eq!((inspection.width, inspection.height), (0, 0));
    }
}

#[cfg(test)]
mod preview_cache_tests {
    use super::*;
    #[test]
    fn preview_cache_reuses_pixels_and_invalidates_changed_sources() {
        let path = std::env::temp_dir().join(format!("preview-{}.png", uuid::Uuid::new_v4()));
        image::RgbImage::from_pixel(1200, 800, image::Rgb([255, 0, 0])).save(&path).unwrap();
        let start = std::time::Instant::now();
        let cold = preview_source(&path, 300).unwrap();
        let cold_time = start.elapsed();
        let start = std::time::Instant::now();
        let warm = preview_source(&path, 300).unwrap();
        println!("Preview cache: cold={cold_time:?}, reused={:?}", start.elapsed());
        assert_eq!(cold.to_rgb8(), warm.to_rgb8());
        assert_eq!((warm.width(), warm.height()), (300, 200));
        assert_eq!(preview_source(&path, 150).unwrap().width(), 150);
        image::RgbImage::from_pixel(800, 1200, image::Rgb([0, 255, 0])).save(&path).unwrap();
        let changed = preview_source(&path, 300).unwrap();
        assert_eq!((changed.width(), changed.height()), (200, 300));
        assert_eq!(changed.to_rgb8().get_pixel(0, 0).0, [0, 255, 0]);
        std::fs::remove_file(path).unwrap();
    }
}
