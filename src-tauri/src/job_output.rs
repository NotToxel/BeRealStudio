use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::export_output::{self, Published, Prompt};
use anyhow::{Context, Result};
use tauri::{AppHandle, Manager, State};
use serde::{Deserialize, Serialize};

use crate::{
    pipeline::types::{ProcessingResult, ProcessingStage, ProgressEvent},
    state::{AppState, Cancellation, ProgressEmitter},
};


#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterruptedJob {
    id: String,
    feature: String,
    destination: String,
    #[serde(default)]
    input: String,
    staging: PathBuf,
}

fn journal_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("interrupted-jobs"))
}

#[tauri::command]
pub fn list_interrupted_jobs(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<InterruptedJob>, String> {
    let dir = journal_dir(&app).map_err(|error| error.to_string())?;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let active = state.list_active_jobs();
    Ok(entries.filter_map(|entry| {
        let path = entry.ok()?.path();
        let job: InterruptedJob = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        if active.contains(&job.id) {
            return None;
        }
        Some(job)
    }).collect())
}

pub const CANCELLED: &str = "Job cancelled.";

pub struct JobPaths {
    pub destination: String,
    pub input: String,
    pub is_directory: bool,
}

pub async fn run(
    app: AppHandle,
    state: AppState,
    job_id: Option<String>,
    feature: &'static str,
    paths: JobPaths,
    process: impl FnOnce(&mut JobOutput, ProgressEmitter) -> Result<ProcessingResult> + Send + 'static,
) -> Result<ProcessingResult, String> {
    let JobPaths { destination, input, is_directory } = paths;
    let logs = state.log_buffer.clone();
    let abort = state.abort_flag.clone();
    let job_id = job_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let emitter = ProgressEmitter::with_job(
        app.clone(),
        logs,
        abort,
        state.register_job(&job_id),
        job_id.clone(),
        feature,
    );
    let worker_state = state.clone();
    let worker_id = job_id.clone();

    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut output = JobOutput::new(Path::new(&destination), is_directory)?;
        let journals = journal_dir(&app)?;
        fs::create_dir_all(&journals).context("Could not prepare job recovery")?;
        let journal_file = journals.join(output.directory.file_name().unwrap()).with_extension("json");
        let recovery = InterruptedJob {
            id: worker_id.clone(), feature: feature.into(), destination: destination.clone(),
            input, staging: output.directory.clone(),
        };
        fs::write(&journal_file, serde_json::to_vec(&recovery)?)
            .context("Could not record job recovery")?;
        let staging = output.directory.clone();
        let result = (|| {
            let mut result = process(&mut output, emitter.clone());
            let cancellation = worker_state.seal_job(&worker_id);
            if (cancellation.is_none() && result.is_ok()) || cancellation == Some(Cancellation::KeepOutput) {
                emitter.emit_progress(&ProgressEvent {
                    job_id: None, stage: ProcessingStage::Publishing, current: 0, total: 0,
                    percentage: 99.0, current_file: None,
                });
            }
            match cancellation {
                Some(Cancellation::DiscardOutput) => output.discard()?,
                Some(Cancellation::KeepOutput) if is_directory => {
                    let kept_files = output.publish(|prompt| prompt.ask(&app))?.written;
                    if kept_files > 0 {
                        anyhow::bail!("{CANCELLED} {kept_files}");
                    }
                }
                Some(Cancellation::KeepOutput) => output.discard()?,
                None if result.is_ok() => {
                    let photo_cache = output.photo_cache.take();
                    let video = output.path.clone();
                    let cache = output.recap_cache.clone();
                    let saved = output.publish(|prompt| prompt.ask(&app))?;
                    if let Ok(done) = &mut result {
                        done.unchanged += saved.unchanged;
                        if is_directory {
                            done.outputs_written = Some(saved.written);
                            done.output_path = destination.clone();
                            if let Some(cache) = photo_cache.filter(|_| done.errors.is_empty() && done.files_skipped == 0) {
                                let _ = cache.save(done, saved.paths.values().cloned());
                            }
                            emitter.info(format!("Saved {} outputs, {} unchanged.", saved.written, done.unchanged));
                        } else if let Some(actual) = saved.paths.get(&video) {
                            done.output_path = actual.to_string_lossy().into_owned();
                            if let Some(cache) = cache.filter(|_| done.errors.is_empty()) {
                                let _ = export_output::remember_video(&cache, actual);
                            }
                        }
                    }
                },
                None => {}
            }
            if cancellation.is_some() {
                anyhow::bail!(CANCELLED);
            }
            result.map(|mut result| {
                if is_directory { result.output_path = destination; }
                result
            })
        })();
        // Keep the journal when publication leaves recoverable files behind.
        if staging.try_exists().is_ok_and(|exists| !exists) {
            let _ = fs::remove_file(journal_file);
        }
        result
    })
    .await;

    // Also unregister jobs that failed before processing or panicked.
    state.finish_job(&job_id);
    joined
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
fn count_output_files(path: &Path) -> std::io::Result<usize> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let mut count = 0;
    for entry in entries {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            count += count_output_files(&entry.path())?;
        } else if file_type.is_file() {
            count += 1;
        }
    }
    Ok(count)
}

pub(crate) struct JobOutput {
    pub(crate) directory: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) destination: PathBuf,
    pub(crate) automatic_video: bool,
    pub(crate) photo_cache: Option<export_output::Receipt>,
    pub(crate) recap_cache: Option<PathBuf>,
    preserve: bool,
}

impl JobOutput {
    pub(crate) fn new(destination: &Path, is_directory: bool) -> Result<Self> {
        let name = destination
            .file_name()
            .context("Choose an output path with a final name")?;
        let parent = destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let directory = parent.join(format!(".bereal-job-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).context("Could not create a staging folder for the job")?;
        let path = if is_directory {
            directory.join("output")
        } else {
            directory.join(name)
        };
        Ok(Self {
            directory,
            path,
            destination: destination.to_path_buf(),
            automatic_video: false,
            recap_cache: None,
            photo_cache: None,
            preserve: false,
        })
    }

    fn discard(self) -> Result<()> {
        fs::remove_dir_all(&self.directory)
            .context("Could not remove the cancelled job's staged files")
    }

    pub(crate) fn publish(mut self, ask: impl FnOnce(Prompt) -> Result<String>) -> Result<Published> {
        if !self.path.try_exists()? { return Ok(Published::default()); }
        let result = export_output::publish(&self.path, &self.destination, self.automatic_video, ask);
        if let Err(error) = &result {
            if error.to_string() == CANCELLED { return result; }
            self.preserve = true;
        }
        result.with_context(|| format!("Could not finish writing output to {}. Remaining files are in {}", self.destination.display(), self.directory.display()))
    }
}

impl Drop for JobOutput {
    fn drop(&mut self) {
        if !self.preserve {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_or_cancelled_staged_zip_keeps_existing_destination() {
        let root = std::env::temp_dir().join(format!("bereal-stage-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let destination = root.join("memories.zip");
        fs::write(&destination, b"existing archive").unwrap();

        let staged = JobOutput::new(&destination, false).unwrap();
        fs::write(&staged.path, b"partial archive").unwrap();
        let staging = staged.directory.clone();
        drop(staged);
        assert_eq!(fs::read(&destination).unwrap(), b"existing archive");
        assert!(!staging.exists());

        let staged = JobOutput::new(&destination, false).unwrap();
        fs::write(&staged.path, b"finished archive").unwrap();
        staged.publish(|_| Ok("replace".into())).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"finished archive");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn publishing_job_is_visible_but_cannot_be_cancelled() {
        let state = AppState::new();
        state.register_job("publishing");
        assert!(state.seal_job("publishing").is_none());
        assert_eq!(state.list_active_jobs(), vec!["publishing".to_string()]);
        assert!(!state.cancel_job("publishing", Cancellation::DiscardOutput));
        state.finish_job("publishing");
        assert!(state.list_active_jobs().is_empty());
    }

    #[test]
    fn cancelled_output_cannot_delete_existing_exports() {
        let root = std::env::temp_dir().join(format!("bereal-job-test-{}", uuid::Uuid::new_v4()));
        let destination = root.join("existing");
        fs::create_dir_all(destination.join("singles")).unwrap();
        fs::write(destination.join("singles/old.jpg"), b"previous export").unwrap();

        let abandoned = JobOutput::new(&destination, true).unwrap();
        fs::create_dir_all(abandoned.path.join("singles")).unwrap();
        fs::write(
            abandoned.path.join("singles/old.jpg"),
            b"cancelled overwrite",
        )
        .unwrap();
        abandoned.discard().unwrap();
        assert_eq!(
            fs::read(destination.join("singles/old.jpg")).unwrap(),
            b"previous export"
        );

        let kept = JobOutput::new(&destination, true).unwrap();
        fs::create_dir_all(kept.path.join("singles")).unwrap();
        fs::write(kept.path.join("singles/new.jpg"), b"new export").unwrap();
        assert_eq!(count_output_files(&kept.path).unwrap(), 1);
        kept.publish(|_| unreachable!()).unwrap();
        assert!(destination.join("singles/old.jpg").is_file());
        assert!(destination.join("singles/new.jpg").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_can_only_be_requested_once_before_worker_finishes() {
        let state = AppState::new();
        assert!(!state.cancel_job("missing", Cancellation::DiscardOutput));
        let abort = state.register_job("test");
        assert!(state.cancel_job("test", Cancellation::KeepOutput));
        assert!(abort.load(std::sync::atomic::Ordering::SeqCst));
        assert!(!state.cancel_job("test", Cancellation::DiscardOutput));
        assert!(state.finish_job("test") == Some(Cancellation::KeepOutput));
        assert!(!state.cancel_job("test", Cancellation::DiscardOutput));
    }
}
