use anyhow::{Context, Result};
use image::RgbImage;
use std::{
    io::{Read, Write},
    path::Path,
    process::Stdio,
    sync::{atomic::{AtomicBool, Ordering}, Mutex},
    thread,
    time::{Duration, Instant},
};

use crate::pipeline::types::RecapperConfig;
use crate::pipeline::video_ops::{bounded_output, detect_ffmpeg, silent_command};

fn can_encode(ffmpeg: &Path, encoder: &str) -> bool {
    bounded_output(
        silent_command(ffmpeg).args([
            "-hide_banner", "-loglevel", "error", "-f", "lavfi",
            "-i", "color=c=black:size=256x256:rate=1", "-frames:v", "1",
            "-pix_fmt", "yuv420p", "-c:v", encoder, "-f", "null", "-",
        ]),
        5,
    ).is_ok_and(|output| output.status.success())
}

/// Detect the best available video encoder (NVIDIA NVENC, Intel QSV, AMD AMF, Apple VideoToolbox, or CPU libx264).
pub fn detect_best_encoder(ffmpeg: &Path) -> (Vec<String>, &'static str) {
    if let Ok(output) = bounded_output(silent_command(ffmpeg).args(["-hide_banner", "-encoders"]), 10) {
        let text = String::from_utf8_lossy(&output.stdout);
        // 1. NVIDIA NVENC GPU
        if text.contains("h264_nvenc") && can_encode(ffmpeg, "h264_nvenc") {
            return (
                vec![
                    "-c:v".into(), "h264_nvenc".into(),
                    "-preset".into(), "p4".into(),
                    "-cq".into(), "23".into(),
                ],
                "NVIDIA NVENC (GPU)",
            );
        }
        // 2. Apple VideoToolbox GPU
        if text.contains("h264_videotoolbox") && can_encode(ffmpeg, "h264_videotoolbox") {
            return (
                vec![
                    "-c:v".into(), "h264_videotoolbox".into(),
                    "-q:v".into(), "65".into(),
                ],
                "Apple VideoToolbox (GPU)",
            );
        }
        // 3. Intel QuickSync GPU
        if text.contains("h264_qsv") && can_encode(ffmpeg, "h264_qsv") {
            return (
                vec![
                    "-c:v".into(), "h264_qsv".into(),
                    "-global_quality".into(), "23".into(),
                ],
                "Intel QuickSync (GPU)",
            );
        }
        // 4. AMD AMF GPU
        if text.contains("h264_amf") && can_encode(ffmpeg, "h264_amf") {
            return (
                vec![
                    "-c:v".into(), "h264_amf".into(),
                    "-quality".into(), "balanced".into(),
                ],
                "AMD AMF (GPU)",
            );
        }
    }

    // High-performance CPU fallback with multi-threaded libx264
    (
        vec![
            "-c:v".into(), "libx264".into(),
            "-preset".into(), "veryfast".into(),
            "-crf".into(), "23".into(),
            "-threads".into(), "0".into(),
        ],
        "libx264 (Multi-threaded CPU)",
    )
}

struct StopEncoderOnPanic<'a>(&'a AtomicBool);

impl Drop for StopEncoderOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::Release);
        }
    }
}

/// Encode a slideshow by streaming rendered RGB frames on-demand into FFmpeg stdin.
/// Memory usage is strictly bounded to a single active frame buffer (zero-copy buffer streaming).
pub fn encode_slideshow_streaming<F>(
    total_expected_frames: u64,
    mut frame_generator: F,
    audio_path: &Path,
    output_path: &Path,
    config: &RecapperConfig,
    progress_cb: impl Fn(f32),
    is_cancelled: impl Fn() -> bool + Sync,
) -> Result<()>
where
    F: FnMut() -> Result<Option<(RgbImage, f64)>>,
{
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let ffmpeg = detect_ffmpeg().context("FFmpeg required for video encoding")?;
    let (width, height) = config.resolution;
    let fps = config.fps;

    let (encoder_args, encoder_name) = detect_best_encoder(&ffmpeg);
    anyhow::ensure!(!is_cancelled(), "Recap video generation cancelled");
    log::info!("🎬 Recapper video encoder selected: {}", encoder_name);

    let mut base_cmd = silent_command(&ffmpeg);
    base_cmd.args(["-hide_banner", "-nostats", "-loglevel", "warning"]);
    base_cmd.args([
        "-f", "rawvideo",
        "-pixel_format", "rgb24",
        "-video_size", &format!("{}x{}", width, height),
        "-framerate", &fps.to_string(),
        "-i", "pipe:0",                           // Video from stdin
        "-i", audio_path.to_str().unwrap_or(""),  // Audio file
    ]);
    base_cmd.args(&encoder_args);
    base_cmd.args([
        "-pix_fmt", "yuv420p",
        "-c:a", "aac",
        "-b:a", "192k",
        "-af", "apad",
        "-shortest",
        "-y",
        output_path.to_str().unwrap_or(""),
    ]);

    let mut child = base_cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to launch FFmpeg for streaming encoding")?;

    let child_stdin = child.stdin.take().expect("piped FFmpeg stdin");
    let mut stderr = child.stderr.take().expect("piped FFmpeg stderr");
    let stop = AtomicBool::new(false);
    let deadline = Mutex::new(None::<Instant>);

    thread::scope(|scope| {
        let diagnostics = scope.spawn(move || {
            let mut tail = Vec::new();
            let mut chunk = [0; 4096];
            while let Ok(size @ 1..) = stderr.read(&mut chunk) {
                tail.extend_from_slice(&chunk[..size]);
                if tail.len() > 16_384 {
                    tail.drain(..tail.len() - 16_384);
                }
            }
            tail
        });
        let stop_signal = &stop;
        let write_deadline = &deadline;
        let cancelled = &is_cancelled;
        let supervisor = scope.spawn(move || -> Result<_> {
            loop {
                let expired = write_deadline.lock().unwrap()
                    .is_some_and(|deadline| Instant::now() >= deadline);
                if expired || cancelled() || stop_signal.load(Ordering::Acquire) {
                    let _ = child.kill();
                    let status = child.wait()?;
                    anyhow::ensure!(!expired, "FFmpeg stopped responding while writing video");
                    return Ok(status);
                }
                match child.try_wait() {
                    Ok(Some(status)) => return Ok(status),
                    Ok(None) => thread::sleep(Duration::from_millis(50)),
                    Err(error) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(error).context("Could not monitor FFmpeg");
                    }
                }
            }
        });

        let mut writer = child_stdin;
        let _stop_on_panic = StopEncoderOnPanic(&stop);
        let mut frames_written = 0u64;
        let mut last_update = Instant::now();
        let write_result: Result<()> = (|| {
            while let Some((img, duration)) = frame_generator()? {
                let n_frames = (duration * fps as f64).round() as u64;
                for _ in 0..n_frames {
                    anyhow::ensure!(!is_cancelled(), "Recap video generation cancelled");
                    *deadline.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
                    writer.write_all(img.as_raw()).context("Failed to stream frames to FFmpeg")?;
                    *deadline.lock().unwrap() = None;
                    frames_written += 1;
                    if total_expected_frames > 0 && last_update.elapsed() >= Duration::from_millis(100) {
                        progress_cb((frames_written as f32 / total_expected_frames as f32).min(1.0));
                        last_update = Instant::now();
                    }
                }
            }
            *deadline.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
            writer.flush().context("Failed to flush video frames to FFmpeg")
        })();
        if write_result.is_err() {
            stop.store(true, Ordering::Release);
        }
        // Closing stdin signals EOF and starts the finalization deadline.
        drop(writer);

        let status = supervisor.join().map_err(|_| anyhow::anyhow!("FFmpeg supervisor stopped unexpectedly"))??;
        let tail = diagnostics.join().unwrap_or_default();
        if !status.success() && !tail.is_empty() {
            let text = String::from_utf8_lossy(&tail);
            let lines: Vec<_> = text.lines().collect();
            anyhow::bail!("FFmpeg encoding failed ({status}): {}", lines[lines.len().saturating_sub(8)..].join("\\n"));
        }
        write_result?;
        anyhow::ensure!(status.success(), "FFmpeg encoding failed ({status})");
        Ok(())
    })
}

/// Encode a slideshow by piping raw RGB frames into FFmpeg (memory buffered compatibility).
pub fn encode_slideshow(
    frames: &[(RgbImage, f64)],
    audio_path: &Path,
    output_path: &Path,
    config: &RecapperConfig,
    progress_cb: impl Fn(f32),
) -> Result<()> {
    let fps = config.fps;
    let total_frames: u64 = frames
        .iter()
        .map(|(_, dur)| (dur * fps as f64).round() as u64)
        .sum();

    let mut idx = 0;
    encode_slideshow_streaming(
        total_frames,
        || {
            if idx < frames.len() {
                let (img, dur) = &frames[idx];
                idx += 1;
                Ok(Some((img.clone(), *dur)))
            } else {
                Ok(None)
            }
        },
        audio_path,
        output_path,
        config,
        progress_cb,
        || false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_encoder_writes_a_playable_container_when_ffmpeg_is_available() {
        let Ok(ffmpeg) = detect_ffmpeg() else {
            return;
        };
        let directory = std::env::temp_dir().join(format!("bereal-recap-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let audio = directory.join("audio.wav");
        let video = directory.join("video.mp4");
        let silence = [0u8; 16_000];
        let mut wave = b"RIFF".to_vec();
        wave.extend_from_slice(&(36 + silence.len() as u32).to_le_bytes());
        wave.extend_from_slice(b"WAVEfmt ");
        wave.extend_from_slice(&16u32.to_le_bytes());
        wave.extend_from_slice(&1u16.to_le_bytes());
        wave.extend_from_slice(&1u16.to_le_bytes());
        wave.extend_from_slice(&8_000u32.to_le_bytes());
        wave.extend_from_slice(&16_000u32.to_le_bytes());
        wave.extend_from_slice(&2u16.to_le_bytes());
        wave.extend_from_slice(&16u16.to_le_bytes());
        wave.extend_from_slice(b"data");
        wave.extend_from_slice(&(silence.len() as u32).to_le_bytes());
        wave.extend_from_slice(&silence);
        std::fs::write(&audio, wave).unwrap();

        let config = RecapperConfig { resolution: (256, 256), fps: 10, ..Default::default() };
        let frames = [(RgbImage::new(256, 256), 2.0)];
        let result = encode_slideshow(&frames, &audio, &video, &config, |_| {});
        let bytes = std::fs::read(&video);
        let decoded = bounded_output(silent_command(&ffmpeg)
            .args(["-loglevel", "error", "-i"]).arg(&video)
            .args(["-map", "0:v:0", "-f", "framecrc", "-"]), 10);
        std::fs::remove_dir_all(directory).unwrap();
        result.unwrap();
        let bytes = bytes.unwrap();
        assert!(bytes.windows(4).any(|atom| atom == b"moov"));
        assert!(bytes.windows(4).any(|atom| atom == b"mdat"));
        let decoded = decoded.unwrap();
        assert!(decoded.status.success(), "{}", String::from_utf8_lossy(&decoded.stderr));
        let decoded_frames = String::from_utf8_lossy(&decoded.stdout)
            .lines().filter(|line| line.starts_with("0,")).count();
        assert_eq!(decoded_frames, 20);
    }
}
