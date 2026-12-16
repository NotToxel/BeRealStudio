//! Streaming, bounded-memory orientation scanning. Cheap metadata is surfaced
//! first; a producer overlaps decode/resize with native inference. Predictions
//! are addressed by source bytes so reopening or re-extracting an archive does
//! not repeat inference, and changing either camera invalidates only that file.
use super::{
    orientation_detector,
    photo_edits::{self, PhotoInspection},
};
use anyhow::{Context, Result};
use image::{DynamicImage, ImageDecoder, ImageReader};
use rayon::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::Cursor,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Instant,
};

// Bump for any preprocessing, engine, threshold, or verification-policy change.
const CACHE_SCHEMA: &str = "onnx-cpu-v4";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub phase: &'static str,
    pub completed: usize,
    pub total: usize,
    pub cached: usize,
    pub results: Vec<PhotoInspection>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub completed: usize,
    pub cached: usize,
    pub stopped: bool,
    pub elapsed_ms: u128,
}

fn cache_key(bytes: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(CACHE_SCHEMA.as_bytes());
    digest.update(orientation_detector::MODEL_VERSION.as_bytes());
    digest.update(bytes);
    format!("{:x}", digest.finalize())
}

fn read_cached(cache: &Path, key: &str, source: &PhotoInspection) -> Option<PhotoInspection> {
    let file = cache.join(format!("{key}.json"));
    if fs::metadata(&file).ok()?.len() > 64 * 1024 {
        return None;
    }
    let mut result: PhotoInspection = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    let prediction = result.content.as_ref()?;
    if prediction.model_version != orientation_detector::MODEL_VERSION
        || !prediction.score.is_finite()
        || ![0, 90, 180, 270].contains(&prediction.rotation)
        || (result.width, result.height, result.exif_orientation)
            != (source.width, source.height, source.exif_orientation)
        || result.error.is_some()
        || result.content_error.is_some()
    {
        return None;
    }
    result.path = source.path.clone();
    Some(result)
}

fn save_cached(cache: &Path, key: &str, result: &PhotoInspection) {
    // Cache errors must never prevent review or exports. Unique temporary files
    // prevent interrupted writes being accepted as successful predictions.
    let write = || -> Result<()> {
        fs::create_dir_all(cache)?;
        let destination = cache.join(format!("{key}.json"));
        let temporary = cache.join(format!("{}.part", uuid::Uuid::new_v4()));
        let outcome = (|| -> Result<()> {
            fs::write(&temporary, serde_json::to_vec(result)?)?;
            if destination.is_file() {
                fs::remove_file(&destination)?;
            }
            fs::rename(&temporary, destination)?;
            Ok(())
        })();
        let _ = fs::remove_file(temporary);
        outcome
    };
    if let Err(error) = write() {
        log::debug!("Orientation cache write skipped: {error:#}");
    }
}

enum Prepared {
    Cached(PhotoInspection),
    Image {
        key: String,
        inspection: PhotoInspection,
        thumbnail: image::RgbImage,
    },
    Failed(PhotoInspection),
}

fn prepare(source: PhotoInspection, cache: &Path) -> Prepared {
    if source.error.is_some() {
        return Prepared::Failed(source);
    }
    let mut inspection = source;
    let result = (|| -> Result<(String, Option<PhotoInspection>, Option<image::RgbImage>)> {
        let bytes = fs::read(&inspection.path)?;
        let key = cache_key(&bytes);
        if let Some(cached) = read_cached(cache, &key, &inspection) {
            return Ok((key, Some(cached), None));
        }
        // Read/decode the same buffer, avoiding another filesystem open and
        // keeping the fingerprint tied to the exact pixels being classified.
        let mut decoder = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()?
            .into_decoder()?;
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        Ok((
            key,
            None,
            Some(orientation_detector::prepare_thumbnail(&image)),
        ))
    })();
    match result {
        Ok((_, Some(cached), _)) => Prepared::Cached(cached),
        Ok((key, _, Some(thumbnail))) => Prepared::Image {
            key,
            inspection,
            thumbnail,
        },
        Err(error) => {
            inspection.content_error = Some(format!("{error:#}"));
            Prepared::Failed(inspection)
        }
        _ => unreachable!(),
    }
}

fn analyze(
    item: Prepared,
    model: &Path,
    cache: &Path,
    extra: Option<&orientation_detector::OrientationDetector>,
) -> (PhotoInspection, bool) {
    match item {
        Prepared::Cached(inspection) => (inspection, true),
        Prepared::Failed(inspection) => (inspection, false),
        Prepared::Image {
            key,
            mut inspection,
            thumbnail,
        } => {
            let prediction = match extra {
                Some(detector) => detector.predict_thumbnail(thumbnail),
                None => orientation_detector::inspect_thumbnail(model, thumbnail),
            };
            match prediction {
                Ok(prediction) => {
                    inspection.content = Some(prediction);
                    save_cached(cache, &key, &inspection);
                }
                Err(error) => inspection.content_error = Some(format!("{error:#}")),
            }
            (inspection, false)
        }
    }
}

pub fn run_scan(
    paths: Vec<String>,
    model: Option<&Path>,
    cache: &Path,
    cancel: &AtomicBool,
    mut report: impl FnMut(ScanProgress) -> Result<()>,
) -> Result<ScanSummary> {
    let start = Instant::now();
    let mut unique = HashSet::new();
    let paths: Vec<_> = paths
        .into_iter()
        .filter(|path| unique.insert(path.clone()))
        .collect();
    let total = paths.len();
    let mut inspections = Vec::with_capacity(total);
    for chunk in paths.chunks(64) {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let results: Vec<_> = chunk
            .par_iter()
            .map(|path| photo_edits::inspect(path))
            .collect();
        inspections.extend(results.iter().cloned());
        report(ScanProgress {
            phase: "metadata",
            completed: inspections.len(),
            total,
            cached: 0,
            results,
        })?;
    }
    let mut summary = ScanSummary::default();
    if let Some(model) = model.filter(|_| !cancel.load(Ordering::Acquire)) {
        report(ScanProgress {
            phase: "content",
            completed: 0,
            total,
            cached: 0,
            results: Vec::new(),
        })?;
        std::thread::scope(|scope| -> Result<()> {
            let (sender, receiver) = mpsc::sync_channel(2);
            scope.spawn(move || {
                // Prepare a bounded group in parallel while inference consumes
                // the previous group. Never hold decoded export-sized images.
                for chunk in inspections.chunks(4) {
                    if cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let prepared: Vec<_> = chunk
                        .par_iter()
                        .map(|inspection| prepare(inspection.clone(), cache))
                        .collect();
                    for item in prepared {
                        if cancel.load(Ordering::Acquire) || sender.send(item).is_err() {
                            return;
                        }
                    }
                }
            });
            let mut pending = Vec::new();
            let mut emitted = Instant::now();
            let mut loaded = false;
            // Keep the second session local to this scan. Only pay for it on
            // larger uncached scans with room for two four-thread sessions.
            let parallel =
                total >= 32 && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 12);
            let secondary = std::cell::OnceCell::new();
            let mut images = receiver.iter();
            while let Some(first) = images.next() {
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let second = if parallel && matches!(first, Prepared::Image { .. }) {
                    images.next()
                } else {
                    None
                };
                let pair = matches!(second, Some(Prepared::Image { .. }));
                if !loaded && matches!(first, Prepared::Image { .. }) {
                    orientation_detector::ensure_detector_loaded(model)
                        .context("Content scan could not start")?;
                    loaded = true;
                }
                let extra = if pair {
                    secondary
                        .get_or_init(|| {
                            orientation_detector::OrientationDetector::load(model)
                                .map_err(|error| log::debug!("Using a single detector: {error:#}"))
                                .ok()
                        })
                        .as_ref()
                } else {
                    None
                };
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                let (one, two) = match (second, extra) {
                    (Some(next), Some(detector)) => rayon::join(
                        || analyze(first, model, cache, None),
                        || Some(analyze(next, model, cache, Some(detector))),
                    ),
                    (next, _) => (
                        analyze(first, model, cache, None),
                        next.map(|item| analyze(item, model, cache, None)),
                    ),
                };
                for (result, cached) in std::iter::once(one).chain(two) {
                    summary.cached += usize::from(cached);
                    summary.completed += 1;
                    pending.push(result);
                    if pending.len() >= 16 || emitted.elapsed().as_millis() >= 150 {
                        report(ScanProgress {
                            phase: "content",
                            completed: summary.completed,
                            total,
                            cached: summary.cached,
                            results: std::mem::take(&mut pending),
                        })?;
                        emitted = Instant::now();
                    }
                }
            }
            // Drop the receiver before joining the bounded producer, including
            // on cancellation/error, so it cannot remain blocked in send().
            drop(receiver);
            if !pending.is_empty() {
                report(ScanProgress {
                    phase: "content",
                    completed: summary.completed,
                    total,
                    cached: summary.cached,
                    results: pending,
                })?;
            }
            Ok(())
        })?;
    } else {
        summary.completed = inspections.len();
    }
    summary.stopped = cancel.load(Ordering::Acquire);
    summary.elapsed_ms = start.elapsed().as_millis();
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires pinned model and photographic fixtures"]
    fn benchmark_archive_scan() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let dir = root.join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let paths: Vec<_> = (0..60)
            .map(|i| {
                let path = dir.join(format!("{i}.jpg"));
                let mut bytes =
                    fs::read(root.join(["scene.jpg", "portrait.jpg", "desk.jpg"][i % 3])).unwrap();
                bytes.push(i as u8);
                fs::write(&path, bytes).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect();
        let model = root.join("model.onnx");
        for expected in [0, paths.len()] {
            let summary = run_scan(
                paths.clone(),
                Some(&model),
                &dir,
                &AtomicBool::new(false),
                |progress| {
                    if progress.phase == "content" {
                        assert!(progress.results.iter().all(|photo| photo.content.is_some()));
                    }
                    Ok(())
                },
            )
            .unwrap();
            println!("{summary:?}");
            assert_eq!(summary.completed, paths.len());
            assert_eq!(summary.cached, expected);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires the pinned model and photos; verifies real streaming, cancellation and disk-cache reuse"]
    fn real_model_streaming_cache_and_cancellation() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let dir = fixtures.join(format!("stream-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let paths: Vec<_> = ["scene.jpg", "portrait.jpg", "desk.jpg"]
            .into_iter()
            .map(|name| {
                let path = dir.join(name);
                fs::copy(fixtures.join(name), &path).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect();
        let cache = dir.join("cache");
        let model = fixtures.join("model.onnx");
        orientation_detector::reset_detector().unwrap();
        let cancel = AtomicBool::new(false);
        let mut metadata_seen = false;
        let first = run_scan(paths.clone(), Some(&model), &cache, &cancel, |progress| {
            if progress.phase == "metadata" {
                metadata_seen = true;
            }
            if progress.phase == "content" && !progress.results.is_empty() {
                assert!(metadata_seen);
                cancel.store(true, Ordering::Release);
            }
            Ok(())
        })
        .unwrap();
        assert!(first.stopped);
        assert!(first.completed > 0);
        cancel.store(false, Ordering::Release);
        let resumed = run_scan(paths.clone(), Some(&model), &cache, &cancel, |_| Ok(())).unwrap();
        assert_eq!(resumed.completed, 3);
        assert!(resumed.cached >= first.completed);
        orientation_detector::reset_detector().unwrap();
        // No model file exists at this path. A fully cached scan must complete
        // without attempting to initialize any inference session.
        let cached = run_scan(
            paths.clone(),
            Some(&dir.join("no-model.onnx")),
            &cache,
            &cancel,
            |progress| {
                if progress.phase == "content" {
                    for photo in progress.results {
                        assert!(photo.content.unwrap().confident);
                    }
                }
                Ok(())
            },
        )
        .unwrap();
        println!(
            "BENCH streaming first_ms={} resumed_ms={} fully_cached_ms={}",
            first.elapsed_ms, resumed.elapsed_ms, cached.elapsed_ms
        );
        assert_eq!(cached.cached, 3);
        // Changed pixels must invalidate a disk prediction, even at the same
        // location and with the same displayed image dimensions.
        let dimensions = image::image_dimensions(&paths[0]).unwrap();
        image::RgbImage::new(dimensions.0, dimensions.1)
            .save(&paths[0])
            .unwrap();
        let changed = run_scan(
            vec![paths[0].clone()],
            Some(&model),
            &cache,
            &cancel,
            |progress| {
                if progress.phase == "content" {
                    for photo in progress.results {
                        assert!(!photo.content.unwrap().confident);
                    }
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(changed.cached, 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn metadata_stream_is_deduplicated_and_can_stop_before_content() {
        let cancel = AtomicBool::new(false);
        let mut updates = 0;
        let summary = run_scan(
            vec!["missing.jpg".into(); 3],
            None,
            Path::new("unused"),
            &cancel,
            |progress| {
                updates += 1;
                assert_eq!(progress.total, 1);
                assert!(progress.results[0].error.is_some());
                cancel.store(true, Ordering::Release);
                Ok(())
            },
        )
        .unwrap();
        assert!(summary.stopped);
        assert_eq!(updates, 1);
    }

    #[test]
    fn disconnected_progress_consumer_releases_the_bounded_worker() {
        let cancel = AtomicBool::new(false);
        let paths = (0..100)
            .map(|index| format!("missing-{index}.jpg"))
            .collect();
        let result = run_scan(
            paths,
            Some(Path::new("unused.onnx")),
            Path::new("unused-cache"),
            &cancel,
            |progress| {
                if progress.phase == "content" && !progress.results.is_empty() {
                    anyhow::bail!("review closed");
                }
                Ok(())
            },
        );
        assert!(result.unwrap_err().to_string().contains("review closed"));
    }

    #[test]
    fn persistent_predictions_follow_content_and_survive_new_paths() {
        let dir = std::env::temp_dir().join(format!("orientation-cache-{}", uuid::Uuid::new_v4()));
        let mut inspection = photo_edits::inspect("unused.jpg");
        inspection.error = None;
        inspection.width = 400;
        inspection.height = 300;
        inspection.content = Some(orientation_detector::ContentOrientation {
            rotation: 180,
            score: 0.99,
            confident: true,
            candidate: true,
            reason: None,
            model_version: orientation_detector::MODEL_VERSION.into(),
        });
        let key = cache_key(b"photo one");
        assert_ne!(key, cache_key(b"photo two"));
        save_cached(&dir, &key, &inspection);
        inspection.path = "re-extracted/new-folder.jpg".into();
        assert_eq!(
            read_cached(&dir, &key, &inspection).unwrap().path,
            inspection.path
        );
        inspection.width = 999;
        assert!(read_cached(&dir, &key, &inspection).is_none());
        fs::write(dir.join(format!("{key}.json")), b"interrupted JSON").unwrap();
        assert!(read_cached(&dir, &key, &inspection).is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
