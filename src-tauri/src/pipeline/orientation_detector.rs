//! Local natural-photo orientation inference. The model predicts the corrective
//! clockwise turn, relative to pixels after EXIF normalization (never raw pixels).
use anyhow::{bail, Context, Result};
use image::DynamicImage;
use ort::{session::Session, value::Tensor};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use super::photo_edits::{open_upright, rotate};

pub const MODEL_VERSION: &str = "duarte-efficientnetv2-v2-cffe911c";
pub const MODEL_FILE: &str = "orientation-v2-cffe911c.onnx";
pub const MODEL_BYTES: u64 = 80_578_424;
pub const MODEL_SHA256: &str = "cffe911c1dff47fbfbbd90110aaab9c07134645c460d35b3ae8832079bea91ba";
pub const MODEL_URL: &str = "https://huggingface.co/DuarteBarbosa/deep-image-orientation-detection/resolve/9bc7687b9fd5152e220084ca23e13e7fa1daec38/orientation_model_v2_0.9882.onnx";
const INPUT_SIZE: usize = 384;
const RESIZE_SIZE: u32 = INPUT_SIZE as u32 + 32;
const MIN_SCORE: f32 = 0.90;
const MIN_MARGIN: f32 = 0.50;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentOrientation {
    /// Corrective clockwise degrees, not the angle the image was captured at.
    pub rotation: u16,
    /// Softmax model score, not a calibrated probability of correctness.
    pub score: f32,
    pub confident: bool,
    pub candidate: bool,
    pub reason: Option<String>,
    pub model_version: String,
}

pub fn verify_model(path: &Path) -> Result<()> {
    if fs::metadata(path)?.len() != MODEL_BYTES {
        bail!("Orientation model is incomplete. Download it again.");
    }
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let len = file.read(&mut buffer)?;
        if len == 0 {
            break;
        }
        hash.update(&buffer[..len]);
    }
    if format!("{:x}", hash.finalize()) != MODEL_SHA256 {
        bail!("Orientation model checksum does not match. Download it again.");
    }
    Ok(())
}

struct CachedPrediction {
    bytes: u64,
    modified: SystemTime,
    result: ContentOrientation,
}
pub struct OrientationDetector {
    model: Mutex<(Session, bool)>,
    path: PathBuf,
    cache: HashMap<PathBuf, CachedPrediction>,
}

impl OrientationDetector {
    pub fn load(path: &Path) -> Result<Self> {
        verify_model(path)?;
        // Native, optimized kernels stay fast in development builds too. Bound
        // intra-op parallelism so scanning leaves CPU capacity for the editor.
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(1).clamp(1, 4));
        let model = crate::ort_session::load(path, Some(path), threads)?;
        Ok(Self {
            path: path.into(),
            model: Mutex::new(model),
            cache: HashMap::new(),
        })
    }

    pub fn inspect(&mut self, path: &Path) -> Result<ContentOrientation> {
        let metadata = fs::metadata(path)?;
        let modified = metadata.modified()?;
        if let Some(cached) = self.cache.get(path) {
            if cached.bytes == metadata.len() && cached.modified == modified {
                return Ok(cached.result.clone());
            }
        }
        let result = self.predict(open_upright(path)?)?;
        if self.cache.len() >= 4096 {
            self.cache.clear();
        }
        self.cache.insert(
            path.into(),
            CachedPrediction {
                bytes: metadata.len(),
                modified,
                result: result.clone(),
            },
        );
        Ok(result)
    }

    pub fn predict(&self, image: DynamicImage) -> Result<ContentOrientation> {
        self.predict_thumbnail(prepare_thumbnail(&image))
    }

    pub fn predict_thumbnail(&self, thumbnail: image::RgbImage) -> Result<ContentOrientation> {
        Ok(self.batch(vec![thumbnail])?.remove(0))
    }

    fn batch(&self, thumbnails: Vec<image::RgbImage>) -> Result<Vec<ContentOrientation>> {
        let mut inputs = Vec::new();
        let mut detail = Vec::new();
        for image in &thumbnails {
            let (input, valid) = preprocess_thumbnail(image);
            if valid {
                inputs.extend(input);
            }
            detail.push(valid);
        }
        let mut raw = self.classify(inputs)?.into_iter();
        let mut predictions = Vec::new();
        let mut checks = Vec::new();
        let mut indices = Vec::new();
        for (i, (thumbnail, valid)) in thumbnails.into_iter().zip(detail).enumerate() {
            let prediction = if valid {
                raw.next().context("Missing prediction")?
            } else {
                ContentOrientation {
                    rotation: 0,
                    score: 0.,
                    confident: false,
                    candidate: false,
                    reason: Some("Not enough visual detail to infer orientation".into()),
                    model_version: MODEL_VERSION.into(),
                }
            };
            if prediction.confident && prediction.rotation != 0 {
                let corrected =
                    rotate(DynamicImage::ImageRgb8(thumbnail), prediction.rotation)?.to_rgb8();
                checks.extend(preprocess_thumbnail(&corrected).0);
                indices.push(i);
            }
            predictions.push(prediction);
        }
        for (i, checked) in indices.into_iter().zip(self.classify(checks)?) {
            let prediction = &mut predictions[i];
            // A half turn preserves the horizon. Require strong evidence in
            // both directions, and report the weaker of the two scores.
            let minimum = if prediction.rotation == 180 {
                0.98
            } else {
                MIN_SCORE
            };
            if checked.rotation == 0 {
                prediction.score = prediction.score.min(checked.score);
            }
            if checked.rotation != 0 || prediction.score < minimum {
                prediction.confident = false;
                prediction.reason = Some("Rotation check is uncertain; review manually".into());
            }
        }
        Ok(predictions)
    }

    fn classify(&self, input: Vec<f32>) -> Result<Vec<ContentOrientation>> {
        if input.is_empty() {
            return Ok(vec![]);
        }
        let n = input.len() / (3 * INPUT_SIZE * INPUT_SIZE);
        let run = |session: &mut Session| -> Result<Vec<ContentOrientation>> {
            let tensor = Tensor::from_array(([n, 3, INPUT_SIZE, INPUT_SIZE], input.clone()))?;
            let outputs = session.run(ort::inputs![tensor])?;
            let (_, values) = outputs[0].try_extract_tensor::<f32>()?;
            anyhow::ensure!(values.len() == 4 * n, "Unexpected orientation batch shape");
            values.chunks_exact(4).map(from_logits).collect()
        };
        let mut session = self
            .model
            .lock()
            .map_err(|_| anyhow::anyhow!("Orientation session unavailable"))?;
        match run(&mut session.0) {
            Err(e) if session.1 => {
                log::warn!("ONNX accelerator inference failed, retrying on CPU: {e}");
                *session = crate::ort_session::load(&self.path, None, 4)?;
                run(&mut session.0)
            }
            result => result,
        }
    }
}

/// Reproduce the v2 publisher's validation pipeline: RGB over white, bilinear
/// resize to 416-square, centered 384 crop, ImageNet normalization, NCHW.
pub fn prepare_thumbnail(image: &DynamicImage) -> image::RgbImage {
    if let Some(rgb) = image.as_rgb8() {
        return resize_thumbnail(rgb);
    }
    let rgba = image.to_rgba8();
    let rgb = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let alpha = p[3] as f32 / 255.0;
        image::Rgb(std::array::from_fn(|c| {
            (p[c] as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8
        }))
    });
    resize_thumbnail(&rgb)
}

fn resize_thumbnail(rgb: &image::RgbImage) -> image::RgbImage {
    use fast_image_resize::{
        images::{Image, ImageRef},
        FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
    };
    let source = ImageRef::new(rgb.width(), rgb.height(), rgb.as_raw(), PixelType::U8x3)
        .expect("valid RGB source");
    let mut destination = Image::new(RESIZE_SIZE, RESIZE_SIZE, PixelType::U8x3);
    Resizer::new()
        .resize(
            &source,
            &mut destination,
            &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
        )
        .expect("matching RGB pixel types");
    image::RgbImage::from_raw(RESIZE_SIZE, RESIZE_SIZE, destination.into_vec())
        .expect("valid RGB thumbnail")
}

fn preprocess_thumbnail(resized: &image::RgbImage) -> (Vec<f32>, bool) {
    let mut sum = 0.0f64;
    let mut squares = 0.0f64;
    let mean = [0.485, 0.456, 0.406];
    let std = [0.229, 0.224, 0.225];
    let plane = INPUT_SIZE * INPUT_SIZE;
    let mut tensor = vec![0.0; plane * 3];
    for y in 0..INPUT_SIZE {
        for x in 0..INPUT_SIZE {
            let pixel = resized.get_pixel(x as u32 + 16, y as u32 + 16);
            let luma =
                (0.299 * pixel[0] as f64 + 0.587 * pixel[1] as f64 + 0.114 * pixel[2] as f64)
                    / 255.0;
            sum += luma;
            squares += luma * luma;
            for c in 0..3 {
                tensor[c * plane + y * INPUT_SIZE + x] =
                    (pixel[c] as f32 / 255.0 - mean[c]) / std[c];
            }
        }
    }
    let count = (INPUT_SIZE * INPUT_SIZE) as f64;
    (tensor, squares / count - (sum / count).powi(2) >= 0.0002)
}

fn from_logits(logits: &[f32]) -> Result<ContentOrientation> {
    if logits.len() != 4 || logits.iter().any(|v| !v.is_finite()) {
        bail!("Invalid orientation model output");
    }
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let scores: Vec<f32> = logits.iter().map(|v| (v - max).exp()).collect();
    let total: f32 = scores.iter().sum();
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    let score = scores[order[0]] / total;
    let margin = score - scores[order[1]] / total;
    let rotation = [0, 90, 180, 270][order[0]];
    Ok(ContentOrientation {
        rotation,
        score,
        confident: score >= MIN_SCORE && margin >= MIN_MARGIN,
        candidate: rotation != 0 && score >= 0.60 && margin >= 0.15,
        reason: None,
        model_version: MODEL_VERSION.into(),
    })
}

static DETECTOR: Mutex<Option<(PathBuf, OrientationDetector)>> = Mutex::new(None);

/// A bounded, shared CPU session avoids loading 80MB of weights per image or
/// running multiple inference jobs on top of one another during scan/retry.
pub fn inspect_content(model_path: &Path, path: &Path) -> Result<ContentOrientation> {
    let mut detector = DETECTOR
        .lock()
        .map_err(|_| anyhow::anyhow!("Orientation detector is unavailable; restart the app"))?;
    load_detector_if_needed(&mut detector, model_path)?;
    detector.as_mut().unwrap().1.inspect(path)
}

pub fn inspect_batch(
    model_path: &Path,
    thumbnails: Vec<image::RgbImage>,
) -> Result<Vec<ContentOrientation>> {
    let mut detector = DETECTOR
        .lock()
        .map_err(|_| anyhow::anyhow!("Orientation detector unavailable"))?;
    load_detector_if_needed(&mut detector, model_path)?;
    detector.as_ref().unwrap().1.batch(thumbnails)
}

fn load_detector_if_needed(
    detector: &mut Option<(PathBuf, OrientationDetector)>,
    model_path: &Path,
) -> Result<()> {
    if detector.as_ref().map(|(p, _)| p.as_path()) != Some(model_path) {
        *detector = Some((
            model_path.into(),
            OrientationDetector::load(model_path)
                .context("Cannot load the local orientation model")?,
        ));
    }
    Ok(())
}

/// Fail a scan once at startup if the model cannot load, rather than retrying
/// verification and graph compilation for every camera image in the archive.
pub fn ensure_detector_loaded(model_path: &Path) -> Result<()> {
    let mut detector = DETECTOR
        .lock()
        .map_err(|_| anyhow::anyhow!("Orientation detector is unavailable; restart the app"))?;
    load_detector_if_needed(&mut detector, model_path)
}

pub fn reset_detector() -> Result<()> {
    let mut detector = DETECTOR
        .lock()
        .map_err(|_| anyhow::anyhow!("Orientation detector is unavailable; restart the app"))?;
    *detector = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the pinned model and photographic fixtures; prints scan timings"]
    fn real_model_scan_benchmark() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let start = std::time::Instant::now();
        let mut detector = OrientationDetector::load(&root.join("model.onnx")).unwrap();
        println!(
            "BENCH load_ms={:.1}",
            start.elapsed().as_secs_f64() * 1000.0
        );
        for pass in ["cold", "cached"] {
            let start = std::time::Instant::now();
            for name in ["scene.jpg", "portrait.jpg", "desk.jpg"] {
                let photo = std::time::Instant::now();
                let result = detector.inspect(&root.join(name)).unwrap();
                println!(
                    "BENCH {pass} {name} ms={:.1} rotation={}",
                    photo.elapsed().as_secs_f64() * 1000.0,
                    result.rotation
                );
            }
            println!(
                "BENCH {pass} total_ms={:.1}",
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
        let start = std::time::Instant::now();
        let image = open_upright(&root.join("scene.jpg")).unwrap();
        let decoded = start.elapsed();
        let thumbnail = prepare_thumbnail(&image);
        let resized = start.elapsed() - decoded;
        detector.predict_thumbnail(thumbnail).unwrap();
        println!(
            "BENCH stages decode_ms={:.1} resize_ms={:.1} inference_ms={:.1}",
            decoded.as_secs_f64() * 1000.0,
            resized.as_secs_f64() * 1000.0,
            (start.elapsed() - decoded - resized).as_secs_f64() * 1000.0
        );
    }

    #[test]
    #[ignore = "requires photographic fixtures; validates SIMD bilinear preprocessing against the previous resize path"]
    fn real_model_thumbnail_preprocessing_parity() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        for name in ["scene.jpg", "portrait.jpg", "desk.jpg"] {
            let image = open_upright(&root.join(name)).unwrap();
            let previous = image::imageops::resize(
                &image.to_rgb8(),
                RESIZE_SIZE,
                RESIZE_SIZE,
                image::imageops::FilterType::Triangle,
            );
            let current = prepare_thumbnail(&image);
            let difference = previous
                .as_raw()
                .iter()
                .zip(current.as_raw())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap();
            println!("SIMD preprocessing {name}: max channel rounding difference={difference}");
            assert!(difference <= 2, "Bilinear preprocessing changed for {name}");
        }
    }

    #[test]
    fn logits_map_to_corrective_clockwise_turns_and_abstain_on_ties() {
        for (class, rotation) in [0, 90, 180, 270].into_iter().enumerate() {
            let mut logits = [-5.0; 4];
            logits[class] = 5.0;
            let result = from_logits(&logits).unwrap();
            assert_eq!(result.rotation, rotation);
            assert!(result.confident);
            assert_eq!(result.candidate, rotation != 0);
        }
        assert!(!from_logits(&[1.0; 4]).unwrap().confident);
        assert!(!from_logits(&[1.0; 4]).unwrap().candidate);
        assert!(from_logits(&[f32::NAN; 4]).is_err());
        assert!(from_logits(&[0.0; 3]).is_err());
    }

    #[test]
    fn preprocessing_is_nchw_imagenet_and_rejects_blank_content() {
        let white = DynamicImage::new_rgba8(32, 48); // transparent => white
        let (tensor, detail) = preprocess_thumbnail(&prepare_thumbnail(&white));
        assert!(!detail);
        assert_eq!(tensor.len(), 3 * 384 * 384);
        assert!((tensor[0] - (1.0 - 0.485) / 0.229).abs() < 0.0001);
        for color in [[127, 127, 127], [25, 90, 180], [0, 0, 0]] {
            let solid =
                DynamicImage::ImageRgb8(image::RgbImage::from_pixel(400, 300, image::Rgb(color)));
            assert!(
                !preprocess_thumbnail(&prepare_thumbnail(&solid)).1,
                "Solid colors must not acquire false variance"
            );
        }
    }

    #[test]
    fn incomplete_model_is_rejected() {
        let file =
            std::env::temp_dir().join(format!("bereal_bad_model_{}.onnx", uuid::Uuid::new_v4()));
        fs::write(&file, b"incomplete").unwrap();
        assert!(verify_model(&file).is_err());
        // Correct byte length alone must never allow damaged weights to load.
        fs::File::create(&file)
            .unwrap()
            .set_len(MODEL_BYTES)
            .unwrap();
        assert!(verify_model(&file)
            .unwrap_err()
            .to_string()
            .contains("checksum"));
        fs::remove_file(file).unwrap();
    }

    /// Downloads are deliberate, separate from the offline preflight suite.
    /// Run via node scripts/verify_orientation_model.mjs.
    #[test]
    #[ignore = "requires the pinned 80MB model and photographic evaluation fixtures"]
    fn real_model_corrects_photographs_in_all_four_orientations() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let detector = OrientationDetector::load(&root.join("model.onnx")).unwrap();
        for name in ["scene.jpg", "portrait.jpg", "desk.jpg"] {
            let original = open_upright(&root.join(name)).unwrap();
            for applied in [0, 90, 180, 270] {
                let image = rotate(original.clone(), applied).unwrap();
                let expected = (360 - applied) % 360;
                let result = detector.predict(image).unwrap();
                println!("{name} input={applied} expected={expected} result={result:?}");
                assert_eq!(result.rotation, expected, "{name}, applied {applied}");
                if applied == 180 {
                    assert!(result.candidate);
                    assert_eq!(result.confident, result.score >= 0.98);
                } else {
                    assert!(result.confident, "{name}, applied {applied}");
                }
            }
        }
        let empty = detector.predict(DynamicImage::new_rgb8(300, 400)).unwrap();
        assert!(!empty.confident);
        assert!(!empty.candidate);
    }

    #[test]
    #[ignore = "requires the pinned model and evaluation photographs"]
    fn real_model_metadata_normalization_and_cache_invalidation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let mut detector = OrientationDetector::load(&root.join("model.onnx")).unwrap();
        let original = open_upright(&root.join("portrait.jpg")).unwrap();
        let upside_down = rotate(original, 180).unwrap().to_rgb8();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode_image(&upside_down)
            .unwrap();
        let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x03\0\0\0\0\0\0\0";
        let mut tagged = jpeg[..2].to_vec();
        tagged.extend_from_slice(&[0xff, 0xe1]);
        tagged.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        tagged.extend_from_slice(exif);
        tagged.extend_from_slice(&jpeg[2..]);
        let file = root.join(format!("metadata-cache-{}.jpg", uuid::Uuid::new_v4()));
        fs::write(&file, tagged).unwrap();
        assert_eq!(
            super::super::photo_edits::inspect(file.to_str().unwrap()).exif_orientation,
            3
        );
        let first = detector.inspect(&file).unwrap();
        assert_eq!(
            first.rotation, 0,
            "EXIF already corrected the upside-down source"
        );
        assert!(first.confident);
        let cached = detector.inspect(&file).unwrap();
        assert_eq!(cached.score, first.score);
        assert_eq!(detector.cache.len(), 1);
        image::RgbImage::new(100, 200).save(&file).unwrap();
        let changed = detector.inspect(&file).unwrap();
        assert!(
            !changed.confident,
            "Changed pixels must invalidate the cached prediction"
        );
        assert!(!changed.candidate);
        fs::remove_file(file).unwrap();
    }

    #[test]
    #[ignore = "requires the pinned model for ambiguity probes"]
    fn real_model_ambiguous_content_probes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let detector = OrientationDetector::load(&root.join("model.onnx")).unwrap();
        let mut seed = 17u32;
        let noise = image::RgbImage::from_fn(384, 384, |_, _| {
            image::Rgb(std::array::from_fn(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            }))
        });
        let checker = image::RgbImage::from_fn(384, 384, |x, y| {
            image::Rgb([if (x / 24 + y / 24) % 2 == 0 { 230 } else { 25 }; 3])
        });
        let gradient =
            image::RgbImage::from_fn(384, 384, |x, _| image::Rgb([(x * 255 / 383) as u8; 3]));
        for (name, image) in [
            ("noise", noise),
            ("checker", checker),
            ("gradient", gradient),
        ] {
            let result = detector.predict(DynamicImage::ImageRgb8(image)).unwrap();
            println!("Ambiguity probe {name}: {result:?}");
            assert!(
                !result.confident || result.rotation == 0,
                "Unoriented synthetic content must not receive a bulk rotation: {name}"
            );
        }
    }
}
