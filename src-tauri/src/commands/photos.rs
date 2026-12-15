use crate::pipeline::{
    image_ops,
    orientation_detector::{self, MODEL_BYTES, MODEL_FILE, MODEL_URL, MODEL_VERSION},
    photo_edits::{self, PhotoEdits, PhotoInspection},
    types::PipCorner,
};
use base64::Engine;
use rayon::prelude::*;
use serde::Serialize;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use std::{io::Cursor, path::Path};
use tauri::{AppHandle, Emitter, Manager};

static ACTIVE_SCAN: Mutex<Option<(String, Arc<AtomicBool>)>> = Mutex::new(None);
/// Reserve a single worker. Retrying after an editor is reopened also cancels
/// the orphaned request; its guard still owns the slot until the worker exits.
fn register_scan(active: &mut Option<(String, Arc<AtomicBool>)>, scan_id: String) -> Result<Arc<AtomicBool>, String> {
    if let Some((_, previous_cancel)) = active.as_ref() {
        previous_cancel.store(true, Ordering::Release);
        return Err("ORIENTATION_SCAN_BUSY: Waiting for the previous scan to stop.".into());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    *active = Some((scan_id, cancel.clone()));
    Ok(cancel)
}
struct ScanGuard(String);
impl Drop for ScanGuard {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE_SCAN.lock() {
            if active.as_ref().is_some_and(|(id, _)| id == &self.0) {
                *active = None;
            }
        }
    }
}

#[tauri::command]
pub fn cancel_orientation_scan(scan_id: Option<String>) {
    if let Ok(active) = ACTIVE_SCAN.lock() {
        if let Some((id, cancel)) = active.as_ref() {
            if scan_id.as_ref().is_none_or(|requested| id == requested) {
                cancel.store(true, Ordering::Release);
            }
        }
    }
}

#[tauri::command]
pub async fn scan_photo_orientations(
    app: AppHandle,
    paths: Vec<String>,
    include_content: bool,
    scan_id: String,
    on_progress: tauri::ipc::Channel<crate::pipeline::orientation_scan::ScanProgress>,
) -> Result<crate::pipeline::orientation_scan::ScanSummary, String> {
    if paths.len() > 100_000 {
        return Err("Scan at most 100,000 camera images at a time".into());
    }
    let cancel = {
        let mut active = ACTIVE_SCAN.lock().map_err(|_| "Orientation scan unavailable")?;
        register_scan(&mut active, scan_id.clone())?
    };
    let guard = ScanGuard(scan_id);
    let path = model_path(&app)?;
    let cache = path.parent().unwrap().join("predictions-v3");
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        crate::pipeline::orientation_scan::run_scan(
            paths,
            include_content.then_some(path.as_path()),
            &cache,
            &cancel,
            |progress| {
                on_progress.send(progress).map_err(|error| {
                    cancel.store(true, Ordering::Release);
                    anyhow::anyhow!(error.to_string())
                })
            },
        )
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| format!("Photo scan failed: {error:#}"))
}

#[tauri::command]
pub async fn inspect_photo_paths(
    app: AppHandle,
    paths: Vec<String>,
    include_content: Option<bool>,
) -> Result<Vec<PhotoInspection>, String> {
    if paths.len() > 64 {
        return Err("Inspect at most 64 photos at a time".into());
    }
    let model_path = include_content
        .unwrap_or(false)
        .then(|| model_path(&app))
        .transpose()?;
    if model_path.as_ref().is_some_and(|path| !path.is_file()) {
        return Err("Download the orientation model before running content detection.".into());
    }
    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<Vec<PhotoInspection>> {
        if let Some(model_path) = model_path {
            orientation_detector::ensure_detector_loaded(&model_path)?;
            Ok(paths
                .iter()
                .map(|p| {
                    let mut result = photo_edits::inspect(p);
                    if result.error.is_none() {
                        match orientation_detector::inspect_content(&model_path, Path::new(p)) {
                            Ok(content) => result.content = Some(content),
                            Err(error) => result.content_error = Some(format!("{error:#}")),
                        }
                    }
                    result
                })
                .collect())
        } else {
            Ok(paths.par_iter().map(|p| photo_edits::inspect(p)).collect())
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Photo scan could not start: {e:#}"))
}

fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("orientation")
        .join(MODEL_FILE))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrientationModelStatus {
    installed: bool,
    bytes: u64,
    version: &'static str,
}

#[tauri::command]
pub async fn orientation_model_status(app: AppHandle) -> Result<OrientationModelStatus, String> {
    let path = model_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || OrientationModelStatus {
        installed: orientation_detector::verify_model(&path).is_ok(),
        bytes: MODEL_BYTES,
        version: MODEL_VERSION,
    })
    .await
    .map_err(|e| e.to_string())
}

static MODEL_DOWNLOAD_BUSY: AtomicBool = AtomicBool::new(false);
struct DownloadGuard;
impl Drop for DownloadGuard {
    fn drop(&mut self) {
        MODEL_DOWNLOAD_BUSY.store(false, Ordering::Release);
    }
}
struct PartialFile(PathBuf);
impl Drop for PartialFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelProgress {
    downloaded: u64,
    total: u64,
}

#[tauri::command]
pub async fn download_orientation_model(
    app: AppHandle,
    force: Option<bool>,
) -> Result<OrientationModelStatus, String> {
    if MODEL_DOWNLOAD_BUSY.swap(true, Ordering::AcqRel) {
        return Err("The orientation model is already downloading.".into());
    }
    let _guard = DownloadGuard;
    let result = async {
        let path = model_path(&app).map_err(anyhow::Error::msg)?;
        let check_path = path.clone();
        let valid = tauri::async_runtime::spawn_blocking(move || {
            orientation_detector::verify_model(&check_path).is_ok()
        })
        .await?;
        if force.unwrap_or(false) || !valid {
            fs::create_dir_all(path.parent().unwrap())?;
            let partial =
                PartialFile(path.with_extension(format!("{}.part", uuid::Uuid::new_v4())));
            let mut file = fs::File::create(&partial.0)?;
            let client = reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(30))
                .timeout(Duration::from_secs(600))
                .build()?;
            let mut response = client.get(MODEL_URL).send().await?.error_for_status()?;
            let mut downloaded = 0;
            let mut last_event = Instant::now();
            let _ = app.emit(
                "orientation-model-progress",
                ModelProgress {
                    downloaded,
                    total: MODEL_BYTES,
                },
            );
            while let Some(chunk) = response.chunk().await? {
                downloaded += chunk.len() as u64;
                if downloaded > MODEL_BYTES {
                    anyhow::bail!("Orientation model download exceeds its expected size");
                }
                file.write_all(&chunk)?;
                if last_event.elapsed() >= Duration::from_millis(250) {
                    let _ = app.emit(
                        "orientation-model-progress",
                        ModelProgress {
                            downloaded,
                            total: MODEL_BYTES,
                        },
                    );
                    last_event = Instant::now();
                }
            }
            file.sync_all()?;
            drop(file);
            let verify_path = partial.0.clone();
            tauri::async_runtime::spawn_blocking(move || {
                orientation_detector::verify_model(&verify_path)
            })
            .await??;
            replace_verified_model(&partial.0, &path)?;
            let _ = app.emit(
                "orientation-model-progress",
                ModelProgress {
                    downloaded: MODEL_BYTES,
                    total: MODEL_BYTES,
                },
            );
        }
        tauri::async_runtime::spawn_blocking(orientation_detector::reset_detector).await??;
        Ok::<_, anyhow::Error>(OrientationModelStatus {
            installed: true,
            bytes: MODEL_BYTES,
            version: MODEL_VERSION,
        })
    }
    .await;
    result.map_err(|e| format!("Unable to download the orientation model: {e:#}"))
}

/// On Windows, rename cannot overwrite an existing file. Retain the previous
/// model until the verified replacement is installed, and restore it on failure.
fn replace_verified_model(partial: &Path, destination: &Path) -> anyhow::Result<()> {
    if destination.exists() && !destination.is_file() {
        anyhow::bail!("The orientation model destination is not a file");
    }
    let backup = destination.with_extension(format!("{}.backup", uuid::Uuid::new_v4()));
    let had_previous = destination.exists();
    if had_previous {
        fs::rename(destination, &backup)?;
    }
    if let Err(error) = fs::rename(partial, destination) {
        if had_previous {
            fs::rename(&backup, destination).map_err(|restore| anyhow::anyhow!("Model replacement failed ({error}); restore the previous model from {} ({restore})", backup.display()))?;
        }
        return Err(error.into());
    }
    if had_previous {
        let _ = fs::remove_file(&backup);
    }
    Ok(())
}

#[cfg(test)]
mod model_install_tests {
    use super::*;

    #[test]
    fn reopening_review_cancels_the_previous_scan_without_overlapping_workers() {
        let mut active = None;
        let previous = register_scan(&mut active, "previous-editor".into()).unwrap();
        let error = register_scan(&mut active, "reopened-editor".into()).unwrap_err();
        assert!(error.starts_with("ORIENTATION_SCAN_BUSY:"));
        assert!(previous.load(Ordering::Acquire));
        assert_eq!(active.as_ref().unwrap().0, "previous-editor");
        // Completion releases the slot; only then may the new request run.
        active.take();
        let resumed = register_scan(&mut active, "reopened-editor".into()).unwrap();
        assert!(!resumed.load(Ordering::Acquire));
        assert_eq!(active.as_ref().unwrap().0, "reopened-editor");
    }

    #[test]
    fn replacement_preserves_previous_model_if_installing_fails() {
        let dir =
            std::env::temp_dir().join(format!("bereal_model_replace_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let destination = dir.join("model.onnx");
        fs::write(&destination, b"previous working model").unwrap();
        assert!(replace_verified_model(&dir.join("missing.part"), &destination).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"previous working model");
        let partial = dir.join("verified.part");
        fs::write(&partial, b"verified replacement").unwrap();
        replace_verified_model(&partial, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"verified replacement");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoPreview {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub async fn render_photo_preview(
    primary_path: String,
    secondary_path: Option<String>,
    kind: String,
    edits: PhotoEdits,
    corner: PipCorner,
    full_resolution: Option<bool>,
) -> Result<PhotoPreview, String> {
    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<PhotoPreview> {
        let image = image_ops::render_photo(
            Path::new(&primary_path),
            secondary_path.as_deref().map(Path::new),
            &kind,
            edits,
            corner,
            if full_resolution.unwrap_or(false) { None } else { Some(900) },
        )?;
        let mut bytes = Cursor::new(Vec::new());
        image
            .to_rgb8()
            .write_to(&mut bytes, image::ImageFormat::Png)?;
        Ok(PhotoPreview {
            width: image.width(),
            height: image.height(),
            data_url: format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes.into_inner())
            ),
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
