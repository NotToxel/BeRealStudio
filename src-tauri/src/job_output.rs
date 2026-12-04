use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use tauri::AppHandle;

use crate::{
    pipeline::types::ProcessingResult,
    state::{AppState, Cancellation, ProgressEmitter},
};

pub const CANCELLED: &str = "Job cancelled.";

pub async fn run(
    app: AppHandle,
    state: AppState,
    job_id: Option<String>,
    feature: &'static str,
    destination: String,
    is_directory: bool,
    process: impl FnOnce(String, ProgressEmitter) -> Result<ProcessingResult> + Send + 'static,
) -> Result<ProcessingResult, String> {
    let logs = state.log_buffer.clone();
    let abort = state.abort_flag.clone();
    let Some(job_id) = job_id else {
        state.clear_abort();
        return tauri::async_runtime::spawn_blocking(move || {
            process(destination, ProgressEmitter::new(app, logs, abort, feature))
        })
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string());
    };
    let emitter = ProgressEmitter::with_job(
        app,
        logs,
        abort,
        state.register_job(&job_id),
        job_id.clone(),
        feature,
    );
    let worker_state = state.clone();
    let worker_id = job_id.clone();

    let joined = tauri::async_runtime::spawn_blocking(move || {
        let output = JobOutput::new(Path::new(&destination), is_directory)?;
        let result = process(output.path.to_string_lossy().into_owned(), emitter);
        // The worker has finished writing. Remove the job before publishing so
        // a concurrent cancellation cannot change the publication decision.
        let cancellation = worker_state.finish_job(&worker_id);
        match cancellation {
            Some(Cancellation::DiscardOutput) => output.discard()?,
            Some(Cancellation::KeepOutput) if is_directory => {
                let kept_files = count_output_files(&output.path)?;
                output.publish()?;
                if kept_files > 0 {
                    anyhow::bail!("{CANCELLED} {kept_files}");
                }
            }
            Some(Cancellation::KeepOutput) => output.discard()?,
            None if result.is_ok() => output.publish()?,
            None => {}
        }
        if cancellation.is_some() {
            anyhow::bail!(CANCELLED);
        }
        result.map(|mut result| {
            result.output_path = destination;
            result
        })
    })
    .await;

    // Also unregister jobs that failed before processing or panicked.
    state.finish_job(&job_id);
    joined
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("{error:#}"))
}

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

struct JobOutput {
    directory: PathBuf,
    path: PathBuf,
    destination: PathBuf,
    preserve: bool,
}

impl JobOutput {
    fn new(destination: &Path, is_directory: bool) -> Result<Self> {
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
            preserve: false,
        })
    }

    fn discard(self) -> Result<()> {
        fs::remove_dir_all(&self.directory)
            .context("Could not remove the cancelled job's staged files")
    }

    fn publish(mut self) -> Result<()> {
        if self
            .path
            .symlink_metadata()
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(());
        }
        self.preserve = true;
        publish_path(&self.path, &self.destination).with_context(|| {
            format!(
                "Could not finish writing output. Remaining files are in {}",
                self.directory.display()
            )
        })?;
        self.preserve = false;
        Ok(())
    }
}

impl Drop for JobOutput {
    fn drop(&mut self) {
        if !self.preserve {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }
}

fn publish_path(staged: &Path, destination: &Path) -> std::io::Result<()> {
    if staged.is_dir() && destination.is_dir() {
        for entry in fs::read_dir(staged)? {
            let entry = entry?;
            publish_path(&entry.path(), &destination.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::rename(staged, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        kept.publish().unwrap();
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
