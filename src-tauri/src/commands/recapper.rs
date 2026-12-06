use std::{path::{Path, PathBuf}, time::Instant};
use tauri::{AppHandle, State};

use crate::{
    pipeline::{
        date_filter,
        exif_writer,
        types::*,
        parser::parse_taken_at,
    },
    recapper::{
        audio,
        timing,
        geocoder,
        font_resolver,
        frame_renderer,
        video_encoder,
    },
    state::{AppState, ProgressEmitter},
};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapPhoto {
    path: PathBuf,
    taken_at: String,
}

/// Main Tauri command: run the Recapper video generation pipeline.
#[tauri::command]
pub async fn start_recapper(
    mut config: RecapperConfig,
    job_id: Option<String>,
    photos: Option<Vec<RecapPhoto>>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProcessingResult, String> {
    config.font_size = config.font_size.clamp(30, 200);
    let destination = config.output_path.clone();
    crate::job_output::run(
        app, state.inner().clone(), job_id, "recapper", destination, config.input_folder.clone(), false,
        move |output_path, emitter| {
            config.output_path = output_path;
            run_recapper(config, photos, emitter)
        },
    ).await
}

#[tauri::command]
pub async fn cancel_recapper(state: State<'_, AppState>) -> Result<(), String> {
    state.request_abort();
    Ok(())
}

fn run_recapper(
    config: RecapperConfig,
    photos: Option<Vec<RecapPhoto>>,
    emitter: ProgressEmitter,
) -> anyhow::Result<ProcessingResult> {
    let start = Instant::now();
    emitter.info("Starting BeReal Recapper...");

    // ── Step 1: Collect and filter images ────────────────────────────────────
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Scanning,
        current: 0,
        total: 0,
        percentage: 0.0,
        current_file: None,
    });

    let (image_paths, capture_dates) = if let Some(photos) = photos {
        let mut selected: Vec<_> = photos.into_iter()
            .map(|photo| (photo.path, parse_taken_at(&photo.taken_at)))
            .collect();
        for (path, _) in &selected {
            if !path.is_file() {
                anyhow::bail!("Selected photo is unavailable: {}", path.display());
            }
        }
        selected.sort_by_key(|(_, date)| *date);
        let (paths, dates): (Vec<_>, Vec<_>) = selected.into_iter().unzip();
        (paths, Some(dates))
    } else {
        let paths = date_filter::filter_images_by_date(
            Path::new(&config.input_folder),
            config.date_range_start.as_deref(),
            config.date_range_end.as_deref(),
        )?;
        (paths, None)
    };

    if image_paths.is_empty() {
        anyhow::bail!("No images found in '{}' for the selected date range.", config.input_folder);
    }
    emitter.info(format!("Found {} images for the recap.", image_paths.len()));

    // ── Step 2: Load audio duration ───────────────────────────────────────────
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::LoadingAudio,
        current: 0,
        total: 0,
        percentage: 5.0,
        current_file: None,
    });
    emitter.info("Analysing audio...");
    let raw_audio_duration = audio::get_audio_duration(Path::new(&config.music_path))?;
    if !raw_audio_duration.is_finite() || raw_audio_duration <= 0.0 {
        anyhow::bail!("Invalid or unreadable audio track duration ({:.2}s). Please verify the audio file is valid.", raw_audio_duration);
    }
    let mut audio_duration = raw_audio_duration;
    let min_d = config.min_duration_secs.unwrap_or(0.0).max(0.0);
    let max_d = config.max_duration_secs.unwrap_or(0.0).max(0.0);

    if min_d > 0.0 && max_d > 0.0 && max_d < min_d {
        emitter.warn(format!("Max video length ({:.1}s) was less than min length ({:.1}s); aligning max to min.", max_d, min_d));
    }

    if min_d > 0.0 && audio_duration < min_d {
        audio_duration = min_d;
    }
    if max_d > 0.0 && audio_duration > max_d {
        audio_duration = max_d.max(min_d);
    }
    // Clamp target audio duration to sane limits [0.5s, 7200s]
    audio_duration = audio_duration.clamp(0.5, 7200.0);
    emitter.info(format!("Slideshow target duration: {:.1}s (audio: {:.1}s)", audio_duration, raw_audio_duration));

    // ── Step 3: Calculate per-image durations ─────────────────────────────────
    let durations = timing::calculate_durations(
        audio_duration,
        image_paths.len(),
        config.start_padding.max(0.0),
        config.end_padding.max(0.0),
        &config.speed_mode,
    );

    if durations.is_empty() {
        anyhow::bail!("Failed to calculate slideshow frame durations for {} images over {:.1}s.", image_paths.len(), audio_duration);
    }

    // ── Step 4: Geocode if needed (sequential due to rate limit) ─────────────
    let total = image_paths.len();
    let mut location_warning = None;
    let mut location_strings: Vec<String> = vec![String::new(); total];

    if config.location_enabled {
        emitter.emit_progress(&ProgressEvent {
            job_id: None,
            stage: ProcessingStage::Geocoding,
            current: 0,
            total,
            percentage: 8.0,
            current_file: None,
        });

        let is_offline = config.geocoding_mode == GeocodingMode::Offline;
        if is_offline {
            if let Err(e) = geocoder::load_spatial_grid(&emitter.app) {
                emitter.warn(format!("Could not pre-load offline geodata: {}", e));
            } else {
                let count = geocoder::spatial_grid_city_count();
                emitter.info(format!("Loaded offline GeoNames database ({} cities in RAM) for instantaneous reverse geocoding.", count));
            }
        } else {
            emitter.info("Using online Nominatim reverse geocoder (1 req/sec rate limit)...");
        }

        // 1. Batch extract GPS from all images in a single call using ExifTool
        let gps_map = if let Some(tool) = exif_writer::detect_exiftool() {
            emitter.info("Extracting GPS coordinates from image EXIF metadata...");
            exif_writer::extract_gps_batch(&tool, &image_paths)
        } else {
            std::collections::HashMap::new()
        };

        if !gps_map.is_empty() {
            emitter.info(format!("Found GPS metadata on {} of {} images.", gps_map.len(), total));
        }

        // 2. Resolve locations instantly (sub-millisecond RAM lookups)
        let mut lookup_failures = 0;
        let mut consecutive_failures = 0;
        for (i, img_path) in image_paths.iter().enumerate() {
            if emitter.is_aborted() { break; }

            if let Some(&(lat, lon)) = gps_map.get(img_path) {
                match geocoder::try_resolve_location(lat, lon, &config.location_rules, &config.geocoding_mode, Some(&emitter.app)) {
                    Ok(location) => {
                        consecutive_failures = 0;
                        location_strings[i] = location;
                    }
                    Err(error) => {
                        lookup_failures += 1;
                        consecutive_failures += 1;
                        if consecutive_failures >= 3 {
                            emitter.warn(format!("Location lookup unavailable: {error}. Continuing without remaining labels."));
                            break;
                        }
                    }
                }
            }

            let pct = 8.0 + (i as f32 / total as f32) * 12.0;
            emitter.emit_progress(&ProgressEvent {
                job_id: None,
                stage: ProcessingStage::Geocoding,
                current: i + 1,
                total,
                percentage: pct,
                current_file: img_path.file_name().map(|n| n.to_string_lossy().to_string()),
            });
        }
        if lookup_failures > 0 {
            location_warning = Some(if consecutive_failures >= 3 {
                "Location lookup stopped after repeated errors. The remaining photos have no location labels.".to_string()
            } else {
                format!("Could not resolve {lookup_failures} location labels.")
            });
        } else if gps_map.is_empty() {
            location_warning = Some("No readable GPS metadata was available for location labels.".into());
        }
    }

    // ── Step 5 & 6: On-Demand Streaming Frame Rendering & Hardware Video Encoding ──
    let font = font_resolver::load_font(&config.font_path)
        .or_else(|_| font_resolver::load_font("inter"))?;

    let out_path = Path::new(&config.output_path);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", parent.display(), e))?;
    }

    let fps = config.fps;
    let total_video_frames: u64 = durations
        .iter()
        .map(|dur| (dur * fps as f64).round() as u64)
        .sum();

    emitter.info("Preparing the video encoder…");

    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::EncodingVideo,
        current: 0,
        total: total_video_frames as usize,
        percentage: 20.0,
        current_file: None,
    });

    let mut current_img_idx = 0usize;
    let mut render_errors = Vec::new();
    let emitter_clone = emitter.clone();
    let res = video_encoder::encode_slideshow_streaming(
        total_video_frames,
        || {
            if emitter_clone.is_aborted() || current_img_idx >= total {
                return Ok(None);
            }
            let i = current_img_idx;
            current_img_idx += 1;

            let img_path = &image_paths[i];
            let duration = durations[i];

            let date_str = if config.date_enabled {
                capture_dates.as_ref().and_then(|dates| dates[i])
                    .or_else(|| extract_date_from_filename(img_path))
                    .map(|dt| dt.format(&config.date_format).to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let loc_str = &location_strings[i];

            let frame = match frame_renderer::render_frame_with_font(img_path, &config, &date_str, loc_str, &font) {
                Ok(f) => f,
                Err(e) => {
                    let message = format!("Frame render error for {}: {}", img_path.display(), e);
                    emitter_clone.warn(&message);
                    render_errors.push(message);
                    let (w, h) = config.resolution;
                    image::RgbImage::new(w, h)
                }
            };

            Ok(Some((frame, duration)))
        },
        Path::new(&config.music_path),
        out_path,
        &config,
        |stream_pct| {
            let encode_pct = 20.0 + stream_pct * 79.0;
            let current_frames = (stream_pct * total_video_frames as f32) as usize;
            emitter_clone.emit_progress(&ProgressEvent {
                job_id: None,
                stage: ProcessingStage::EncodingVideo,
                current: current_frames,
                total: total_video_frames as usize,
                percentage: encode_pct,
                current_file: None,
            });
        },
        || emitter.is_aborted(),
    );

    if emitter.is_aborted() || res.is_err() {
        if out_path.exists() {
            let _ = std::fs::remove_file(out_path);
        }
        if emitter.is_aborted() {
            emitter.warn("Recap video generation cancelled by user.");
            anyhow::bail!("Recap video generation cancelled by user.");
        }
    }
    res?;

    emitter.info(format!(
        "Recap complete! Output: {} ({:.1}s)",
        config.output_path,
        start.elapsed().as_secs_f64()
    ));
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Complete,
        current: total,
        total,
        percentage: 100.0,
        current_file: None,
    });

    let mut result = make_result(total, &config.output_path, start.elapsed().as_secs_f64(), render_errors);
    result.errors.extend(location_warning);
    Ok(result)
}

fn make_result(entries: usize, output_path: &str, duration: f64, errors: Vec<String>) -> ProcessingResult {
    ProcessingResult {
        entries_processed: entries,
        files_converted: entries.saturating_sub(errors.len()),
        combined_created: 0,
        reversed_created: 0,
        motion_photos_created: 0,
        live_photos_created: 0,
        files_skipped: errors.len(),
        errors,
        duration_secs: duration,
        output_path: output_path.to_string(),
    }
}



fn extract_date_from_filename(path: &Path) -> Option<chrono::DateTime<chrono::Utc>> {
    let stem = path.file_stem()?.to_str()?;
    if stem.len() < 19 { return None; }
    let prefix = &stem[..19];
    let normalized = format!("{}T{}Z", &prefix[..10], prefix[11..].replace('-', ":"));
    parse_taken_at(&normalized)
}
