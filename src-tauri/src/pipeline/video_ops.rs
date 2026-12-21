use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::io::{self, Read};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};
use crate::pipeline::types::PipCorner;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn silent_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub(crate) fn bounded_output(command: &mut Command, seconds: u64) -> io::Result<Output> {
    bounded_output_until(command, seconds, || false)
}

pub(crate) fn bounded_output_until(
    command: &mut Command, seconds: u64, is_cancelled: impl Fn() -> bool,
) -> io::Result<Output> {
    if is_cancelled() {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "External media tool cancelled"));
    }
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    std::thread::scope(|scope| {
        let output = scope.spawn(move || {
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).map(|_| bytes)
        });
        let diagnostics = scope.spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).map(|_| bytes)
        });
        let started = Instant::now();
        let status = loop {
            if is_cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                break Err(io::Error::new(io::ErrorKind::Interrupted, "External media tool cancelled"));
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if started.elapsed() < Duration::from_secs(seconds) => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                result => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(result.err().unwrap_or_else(|| io::Error::new(
                        io::ErrorKind::TimedOut, "External media tool stopped responding",
                    )));
                }
            }
        };
        Ok(Output {
            status: status?,
            stdout: output.join().map_err(|_| io::Error::other("Could not read tool output"))??,
            stderr: diagnostics.join().map_err(|_| io::Error::other("Could not read tool diagnostics"))??,
        })
    })
}

// Finder launches do not inherit shell PATH customizations.
fn media_tool(name: &str) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&path).chain(
            ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/opt/local/bin"].map(PathBuf::from)
        ) {
            let file = dir.join(name);
            if file.is_absolute() && file.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
                return file;
            }
        }
    }
    PathBuf::from(name)
}

/// Detect FFmpeg and return its path.
pub fn detect_ffmpeg() -> Result<PathBuf> {
    let cmd = if cfg!(target_os = "windows") { "ffmpeg.exe" } else { "ffmpeg" };
    let executable = media_tool(cmd);
    let output = bounded_output(silent_command(&executable).arg("-version"), 10)
        .with_context(|| {
            "FFmpeg not found. Please install FFmpeg and ensure it is on your PATH.\n\
             Download: https://ffmpeg.org/download.html"
        })?;

    if output.status.success() {
        #[cfg(windows)]
        if let Ok(out) = bounded_output(silent_command("where").arg(cmd), 10) {
            if let Ok(path_str) = String::from_utf8(out.stdout) {
                let path = PathBuf::from(path_str.lines().next().unwrap_or(cmd).trim());
                return Ok(path);
            }
        }
        Ok(executable)
    } else {
        anyhow::bail!("FFmpeg found but returned an error. Please reinstall FFmpeg.");
    }
}

/// Combine two video files using Picture-in-Picture overlay via FFmpeg.
/// Secondary is scaled to 1/3.333, given rounded corners, placed at (55,55).
pub fn combine_videos_pip(
    primary: &Path,
    secondary: &Path,
    output: &Path,
    corner: PipCorner,
    progress_cb: impl Fn(f32),
) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let ffmpeg = detect_ffmpeg().context("FFmpeg required for video combining")?;

    let overlay_coords = match corner {
        PipCorner::TopLeft => "W*0.0378:W*0.0378".to_string(),
        PipCorner::TopRight => "main_w-overlay_w-W*0.0378:W*0.0378".to_string(),
        PipCorner::BottomLeft => "W*0.0378:main_h-overlay_h-W*0.0378".to_string(),
        PipCorner::BottomRight => "main_w-overlay_w-W*0.0378:main_h-overlay_h-W*0.0378".to_string(),
    };

    // Exact proportional PIP overlay matching official BeReal layout
    let filter = format!(
        "[1:v]scale=main_w*0.3047:main_w*0.3047*4/3[pip_raw];\
         [pip_raw]format=rgba,geq=\
           r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':\
           a='if(gt(hypot(X-W/2,Y-H/2),hypot(W/2,H/2)*0.95),0,255)'[pip];\
         [0:v][pip]overlay={}[out]",
        overlay_coords
    );

    let status = bounded_output(silent_command(&ffmpeg)
        .args([
            "-i", primary.to_str().unwrap_or(""),
            "-i", secondary.to_str().unwrap_or(""),
            "-filter_complex", &filter,
            "-map", "[out]",
            "-map", "0:a?",
            "-c:v", "libx264",
            "-preset", "medium",
            "-crf", "23",
            "-c:a", "aac",
            "-shortest",
            "-y",
            output.to_str().unwrap_or(""),
        ])
        , 120).map(|output| output.status)
        .context("Failed to launch FFmpeg for video combining")?;

    if !status.success() {
        anyhow::bail!("FFmpeg video combine failed with exit code: {}", status);
    }
    progress_cb(1.0);
    Ok(())
}

/// Combine two video files side by side via FFmpeg.
pub fn combine_videos_side_by_side(
    primary: &Path,
    secondary: &Path,
    output: &Path,
) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let ffmpeg = detect_ffmpeg().context("FFmpeg required for video combining")?;

    let filter = "[0:v][1:v]hstack=inputs=2[out]";

    let status = bounded_output(silent_command(&ffmpeg)
        .args([
            "-i", primary.to_str().unwrap_or(""),
            "-i", secondary.to_str().unwrap_or(""),
            "-filter_complex", filter,
            "-map", "[out]",
            "-map", "0:a?",
            "-c:v", "libx264",
            "-preset", "medium",
            "-crf", "23",
            "-c:a", "aac",
            "-shortest",
            "-y",
            output.to_str().unwrap_or(""),
        ])
        , 120).map(|output| output.status)
        .context("Failed to launch FFmpeg for side-by-side video combining")?;

    if !status.success() {
        anyhow::bail!("FFmpeg side-by-side video combine failed with exit code: {}", status);
    }
    Ok(())
}

/// Set video file metadata (creation date) via FFmpeg.
pub fn set_video_metadata(video_path: &Path, datetime: &chrono::DateTime<chrono::Utc>) -> Result<()> {
    // Try FFmpeg metadata (optional — don't fail if FFmpeg not available)
    if let Ok(ffmpeg) = detect_ffmpeg() {
        let date_str = datetime.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let temp_out = video_path.with_extension(format!("{}.tmp.mp4", uuid::Uuid::new_v4()));
        let status = bounded_output(silent_command(&ffmpeg)
            .args([
                "-i", video_path.to_str().unwrap_or(""),
                "-metadata", &format!("creation_time={}", date_str),
                "-metadata", &format!("date={}", date_str),
                "-c", "copy",
                "-y",
                temp_out.to_str().unwrap_or(""),
            ])
            , 30).map(|output| output.status);

        if status.is_ok_and(|status| status.success()) {
            if let Err(error) = std::fs::rename(&temp_out, video_path) {
                log::warn!("Could not replace video metadata: {error}");
                let _ = std::fs::remove_file(&temp_out);
            }
        } else {
            let _ = std::fs::remove_file(&temp_out);
        }
    }
    // Renaming the remuxed file replaces the original filesystem timestamps.
    let ts = filetime::FileTime::from_unix_time(datetime.timestamp(), datetime.timestamp_subsec_nanos());
    filetime::set_file_times(video_path, ts, ts).context("Failed to set file timestamps")
}

/// Get the duration of a video file in seconds using FFprobe.
pub fn get_video_duration(path: &Path) -> Result<f64> {
    let output = bounded_output(silent_command(media_tool("ffprobe"))
        .args([
            "-v", "quiet",
            "-print_format", "json",
            "-show_format",
            path.to_str().unwrap_or(""),
        ])
        , 20).context("FFprobe could not read the video")?;

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .context("Failed to parse ffprobe output")?;
    let dur_str = json["format"]["duration"]
        .as_str()
        .context("No duration in ffprobe output")?;
    dur_str.parse::<f64>().context("Cannot parse duration")
}

#[cfg(all(test, any(windows, unix)))]
mod tests {
    use super::*;

    #[test]
    fn external_tool_deadline_kills_and_reaps_the_child() {
        #[cfg(windows)]
        let mut command = {
            let mut command = silent_command("ping.exe");
            command.args(["-t", "127.0.0.1"]);
            command
        };
        #[cfg(unix)]
        let mut command = {
            let mut command = silent_command("sleep");
            command.arg("30");
            command
        };
        let started = Instant::now();
        let error = bounded_output(&mut command, 0).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
