use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use base64::Engine;
use chrono::{DateTime, Utc};
use rayon::prelude::*;
use std::fmt::Write as _;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    pipeline::{
        date_filter,
        exif_writer,
        image_ops,
        photo_edits::{self, PhotoEdits, PhotoFrame},
        types::*,
        parser::parse_taken_at,
    },
    recapper::{
        audio, beat_sync,
        timing,
        geocoder,
        font_resolver,
        frame_renderer,
        video_encoder,
    },
    state::{AppState, ProgressEmitter},
};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapOverlayPreview {
    image: String,
    caption: String,
    used_fallback_font: bool,
}

fn validate_recap_date_format(config: &RecapperConfig) -> Result<(), String> {
    if config.date_enabled && write!(
        String::new(),
        "{}",
        DateTime::<Utc>::UNIX_EPOCH.format(&config.date_format)
    ).is_err() {
        return Err("The date format contains an unsupported token. Choose a preset or edit the pattern.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn render_recap_overlays(
    config: RecapperConfig,
    sample_timestamp: String,
    location: String,
) -> Result<RecapOverlayPreview, String> {
    let (width, height) = config.resolution;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err("The selected video resolution cannot be previewed.".into());
    }
    validate_recap_date_format(&config)?;
    tauri::async_runtime::spawn_blocking(move || {
        let date = if config.date_enabled {
            DateTime::parse_from_rfc3339(&sample_timestamp)
                .map_err(|error| error.to_string())?
                .format(&config.date_format)
                .to_string()
        } else {
            String::new()
        };
        let location = if config.location_enabled { location } else { String::new() };
        let requested_font = font_resolver::load_font(&config.font_path);
        let used_fallback_font = requested_font.is_err();
        let font = requested_font.or_else(|_| font_resolver::load_font("inter"))
            .map_err(|error| error.to_string())?;
        let overlay = frame_renderer::preview_overlays(&config, &date, &location, &font);
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(overlay)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(|error| error.to_string())?;
        Ok(RecapOverlayPreview {
            image: format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes.into_inner())
            ),
            caption: [date, location].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · "),
            used_fallback_font,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecapPhoto {
    path: PathBuf,
    taken_at: String,
    secondary_path: Option<PathBuf>,
    photo_edits: Option<PhotoEdits>,
    timezone: Option<String>,
    metadata_path: Option<PathBuf>,
    location: Option<Location>,
}

struct RecapImage {
    path: PathBuf,
    secondary_path: Option<PathBuf>,
    edits: PhotoEdits,
    captured: Option<DateTime<Utc>>,
    timezone: Option<chrono_tz::Tz>,
    metadata_path: Option<PathBuf>,
    location: Option<Location>,
    source_index: usize,
    framing: RecapFraming,
}

#[derive(Clone, Copy, Default)]
enum RecapFraming {
    #[default]
    Selected,
    OriginalPortrait,
    AlternatePortrait,
    FitLandscape,
}

impl RecapImage {
    fn metadata_path(&self) -> &Path {
        self.metadata_path.as_deref().unwrap_or(&self.path)
    }

    fn render_background(&self) -> anyhow::Result<image::DynamicImage> {
        image_ops::render_photo(
            &self.path,
            self.secondary_path.as_deref(),
            "combined_pip",
            self.edits,
            PipCorner::TopLeft,
            None,
        )
    }
}

#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecapSourceInfo {
    entry_count: usize,
    portrait_fallback_count: usize,
    landscape_fit_count: usize,
    unreadable_count: usize,
    earliest_date: Option<String>,
    latest_date: Option<String>,
    monthly_histogram: Vec<MonthCount>,
    daily_counts: BTreeMap<String, usize>,
    naming_dates: Vec<String>,
    preview: Option<RecapPreview>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecapPreview {
    index: usize,
    path: PathBuf,
    captured_at: Option<String>,
    photo_edits: PhotoEdits,
    swap_cameras: bool,
    fit_landscape: bool,
}

fn selected_images(photos: Vec<RecapPhoto>) -> Vec<RecapImage> {
    photos.into_iter().enumerate().map(|(source_index, photo)| RecapImage {
        path: photo.path,
        secondary_path: photo.secondary_path,
        edits: photo.photo_edits.unwrap_or_default(),
        captured: parse_taken_at(&photo.taken_at),
        timezone: photo.timezone.and_then(|timezone| timezone.parse().ok()),
        metadata_path: photo.metadata_path,
        location: photo.location.filter(|location| {
            (-90.0..=90.0).contains(&location.latitude) && (-180.0..=180.0).contains(&location.longitude)
        }),
        source_index,
        framing: RecapFraming::Selected,
    }).collect()
}

fn folder_images(path: &Path, start: Option<&str>, end: Option<&str>) -> anyhow::Result<Vec<RecapImage>> {
    std::fs::read_dir(path)?;
    Ok(date_filter::filter_images_by_date(path, start, end)?
        .into_iter().enumerate().map(|(source_index, path)| RecapImage {
            captured: date_filter::image_capture_date(&path),
            path,
            secondary_path: None,
            edits: PhotoEdits::default(),
            timezone: None,
            metadata_path: None,
            location: None,
            source_index,
            framing: RecapFraming::Selected,
        }).collect())
}

fn is_portrait(photo: &photo_edits::PhotoInspection, rotation: u16) -> bool {
    if matches!(rotation, 90 | 270) {
        photo.height < photo.width
    } else {
        photo.width < photo.height
    }
}

fn prepare_image(mut photo: RecapImage) -> Option<RecapImage> {
    let primary = photo_edits::inspect(&photo.path.to_string_lossy());
    let secondary = photo.secondary_path.as_ref()
        .map(|path| photo_edits::inspect(&path.to_string_lossy()));
    if primary.error.is_some() || secondary.as_ref().is_some_and(|info| info.error.is_some()) {
        return None;
    }
    let main_is_portrait = is_portrait(&primary, photo.edits.primary_rotation);
    if photo.edits.frame == PhotoFrame::Portrait
        || (photo.edits.frame == PhotoFrame::Auto && main_is_portrait)
    {
        return Some(photo);
    }

    // Override the display choices for this video only. EXIF orientation is
    // always honored and the saved Memories settings stay with the originals.
    photo.edits.frame = PhotoFrame::Auto;
    if main_is_portrait || is_portrait(&primary, 0) {
        if !main_is_portrait {
            photo.edits.primary_rotation = 0;
        }
        photo.framing = RecapFraming::OriginalPortrait;
    } else if let Some(secondary) = secondary.filter(|info|
        is_portrait(info, 0) || is_portrait(info, photo.edits.secondary_rotation)
    ) {
        let alternate_path = photo.secondary_path.take().expect("inspected secondary");
        let original_path = std::mem::replace(&mut photo.path, alternate_path);
        photo.metadata_path.get_or_insert_with(|| original_path.clone());
        photo.secondary_path = Some(original_path);
        let alternate_rotation = photo.edits.secondary_rotation;
        std::mem::swap(&mut photo.edits.primary_flip, &mut photo.edits.secondary_flip);
        photo.edits.secondary_rotation = photo.edits.primary_rotation;
        photo.edits.primary_rotation = if is_portrait(&secondary, alternate_rotation) {
            alternate_rotation
        } else {
            0
        };
        photo.framing = RecapFraming::AlternatePortrait;
    } else {
        photo.framing = RecapFraming::FitLandscape;
    }
    Some(photo)
}

fn prepare_images(images: Vec<RecapImage>) -> (Vec<RecapImage>, RecapSourceInfo) {
    let inspected: Vec<_> = images.into_par_iter().map(prepare_image).collect();
    let mut summary = RecapSourceInfo::default();
    let mut images = Vec::with_capacity(inspected.len());
    for image in inspected {
        let Some(image) = image else {
            summary.unreadable_count += 1;
            continue;
        };
        match image.framing {
            RecapFraming::OriginalPortrait | RecapFraming::AlternatePortrait => summary.portrait_fallback_count += 1,
            RecapFraming::FitLandscape => summary.landscape_fit_count += 1,
            RecapFraming::Selected => {}
        }
        images.push(image);
    }
    images.sort_by(|a, b| (a.captured, &a.path).cmp(&(b.captured, &b.path)));
    let mut months = BTreeMap::new();
    for date in images.iter().filter_map(|image| image.captured) {
        let date_text = date.format("%Y-%m-%d").to_string();
        summary.earliest_date.get_or_insert_with(|| date_text.clone());
        summary.latest_date = Some(date_text.clone());
        *summary.daily_counts.entry(date_text).or_insert(0) += 1;
        *months.entry(date.format("%Y-%m").to_string()).or_insert(0) += 1;
    }
    summary.monthly_histogram = months.into_iter().map(|(month, count)| MonthCount { month, count }).collect();
    summary.naming_dates = images.iter().filter_map(|image| {
        let date = image.captured?;
        Some(date.with_timezone(&image.timezone.unwrap_or(chrono_tz::UTC)).format("%Y-%m-%d").to_string())
    }).collect();
    summary.entry_count = images.len();
    summary.preview = images.first().map(|image| RecapPreview {
        index: image.source_index,
        path: image.path.clone(),
        captured_at: image.captured.map(|captured| captured.with_timezone(&image.timezone.unwrap_or(chrono_tz::UTC)).to_rfc3339()),
        photo_edits: image.edits,
        swap_cameras: matches!(image.framing, RecapFraming::AlternatePortrait),
        fit_landscape: matches!(image.framing, RecapFraming::FitLandscape),
    });
    (images, summary)
}

#[tauri::command]
pub async fn scan_recap_folder(path: PathBuf) -> Result<RecapSourceInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        folder_images(&path, None, None)
            .map(|images| {
                let (images, mut info) = prepare_images(images);
                // Ignore modification times when choosing the name of a folder recap.
                info.naming_dates = images.iter().filter_map(|image| date_filter::extract_date_from_path(&image.path))
                    .map(|date| date.format("%Y-%m-%d").to_string()).collect();
                info
            })
            .map_err(|error| error.to_string())
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn scan_recap_selection(photos: Vec<RecapPhoto>) -> Result<RecapSourceInfo, String> {
    tauri::async_runtime::spawn_blocking(move || prepare_images(selected_images(photos)).1)
        .await.map_err(|error| error.to_string())
}

/// Return the exact candidates for review. Export receives the approved rows
/// through the existing selection path, so a rescan cannot silently change them.
#[tauri::command]
pub async fn suggest_recap_photos(
    photos: Option<Vec<RecapPhoto>>, folder: PathBuf, start: Option<String>,
    end: Option<String>, limit: usize,
) -> Result<(Vec<RecapPhoto>, Vec<usize>), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let candidates = if let Some(ref rows) = photos {
            selected_images(rows.clone())
        } else {
            folder_images(&folder, start.as_deref(), end.as_deref()).map_err(|e| e.to_string())?
        };
        let (images, _) = prepare_images(candidates);
        if limit < 2 || images.len() < limit {
            return Err("Too few readable photos. Refresh the source and try again.".to_string());
        }
        let times = images.iter().map(|p| p.captured.map(|t| t.timestamp())).collect::<Vec<_>>();
        let indices = beat_sync::spread_indices(&times, limit);
        let rows = images.into_iter().map(|p| match &photos {
            Some(originals) => originals[p.source_index].clone(),
            None => RecapPhoto {
                path: p.path,
                taken_at: p.captured.map(|t| t.to_rfc3339()).unwrap_or_default(),
                secondary_path: None, photo_edits: None, timezone: None,
                metadata_path: None, location: None,
            },
        }).collect();
        Ok((rows, indices))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn preview_beat_plan(
    analysis: audio::AudioAnalysis, total: f64, count: usize, start: f64, end: f64, limits: beat_sync::Limits,
) -> Result<beat_sync::Preview, String> {
    if count > 1_000_000 || !total.is_finite() || total <= 0.0 {
        return Err("Invalid preview length or photo count".into());
    }
    Ok(beat_sync::preview(Some(&analysis), total, count, start, end, limits))
}

/// Main Tauri command: run the Recapper video generation pipeline.
#[tauri::command]
pub async fn start_recapper(
    mut config: RecapperConfig,
    job_id: Option<String>,
    automatic_name: Option<bool>,
    photos: Option<Vec<RecapPhoto>>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProcessingResult, String> {
    validate_recap_date_format(&config)?;
    config.font_size = config.font_size.clamp(30, 200);
    let destination = config.output_path.clone();
    crate::job_output::run(
        app, state.inner().clone(), job_id, "recapper",
        crate::job_output::JobPaths { destination, input: config.input_folder.clone(), is_directory: false },
        move |output_path, emitter| {
            config.output_path = output_path.path.to_string_lossy().into_owned();
            output_path.automatic_video = automatic_name.unwrap_or(false);
            run_recapper(config, photos, emitter, output_path)
        },
    ).await
}

#[tauri::command]
pub async fn cancel_recapper(state: State<'_, AppState>) -> Result<(), String> {
    state.request_abort();
    Ok(())
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecapRenderPreview {
    image_url: String,
    position_secs: f64,
}

fn render_preview(frame: &image::RgbImage, position_secs: f64) -> image::ImageResult<RecapRenderPreview> {
    let (width, height) = frame.dimensions();
    let scale = (480.0 / f64::from(width.max(height))).min(1.0);
    let thumbnail = image::imageops::thumbnail(
        frame,
        (f64::from(width) * scale).round().max(1.0) as u32,
        (f64::from(height) * scale).round().max(1.0) as u32,
    );
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 75).encode_image(&thumbnail)?;
    Ok(RecapRenderPreview {
        image_url: format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
        position_secs,
    })
}

fn run_recapper(
    config: RecapperConfig,
    photos: Option<Vec<RecapPhoto>>,
    emitter: ProgressEmitter,
    output: &mut crate::job_output::JobOutput,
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

    let candidates = if let Some(photos) = photos {
        selected_images(photos)
    } else {
        folder_images(
            Path::new(&config.input_folder),
            config.date_range_start.as_deref(),
            config.date_range_end.as_deref(),
        )?
    };

    let (images, source_info) = prepare_images(candidates);
    anyhow::ensure!(!images.is_empty(), "No readable photos were found in the selected source and date range.");
    if source_info.portrait_fallback_count > 0 {
        emitter.info(format!("Used a portrait view for {} photos with a landscape layout.", source_info.portrait_fallback_count));
    }
    if source_info.landscape_fit_count > 0 {
        emitter.info(format!("Fit {} landscape photos inside the video frame.", source_info.landscape_fit_count));
    }
    if source_info.unreadable_count > 0 {
        emitter.warn(format!("Skipped {} unreadable photos.", source_info.unreadable_count));
    }
    emitter.info(format!("Found {} photos for the recap.", images.len()));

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
    let mut beat_analysis_failed = false;
    let beat_analysis = if matches!(config.speed_mode, SpeedMode::Beat) {
        emitter.info("Detecting beats across the soundtrack...");
        match beat_sync::analyze(Path::new(&config.music_path)) {
            Ok(analysis) => {
                if let Some(bpm) = analysis.bpm {
                    emitter.info(format!("Beat detector: {}", analysis.beat_detector.as_deref().unwrap_or("Studio")));
                    emitter.info(format!(
                        "Detected {} BPM with {} beats in the main section ({:.1}s–{:.1}s).",
                        bpm,
                        analysis.beats.len(),
                        analysis.main_start.unwrap_or(0.0),
                        analysis.main_end.unwrap_or(analysis.duration)
                    ));
                }
                Some(analysis)
            }
            Err(error) => {
                beat_analysis_failed = true;
                emitter.warn(format!("Beat analysis failed ({error}); Beat Sync will use Even pace."));
                None
            }
        }
    } else {
        None
    };
    let raw_audio_duration = match &beat_analysis {
        Some(analysis) => analysis.duration,
        None => audio::get_audio_duration(Path::new(&config.music_path))?,
    };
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
    let durations = if matches!(config.speed_mode, SpeedMode::Beat) {
        let plan = beat_sync::preview(beat_analysis.as_ref(), audio_duration, images.len(),
            config.start_padding, config.end_padding, beat_sync::Limits {
                fps: config.fps,
                min: config.min_photo_secs.unwrap_or_default(),
                max: config.max_photo_secs.unwrap_or_default(),
            });
        if let Some(error) = plan.conflict { anyhow::bail!(error); }
        if let Some(reason) = plan.fallback_reason {
            if !beat_analysis_failed { emitter.warn(reason); }
        }
        emitter.info(format!("Beat Sync: {} whole-beat cuts, {} half-beat cuts.", plan.whole_cuts, plan.half_cuts));
        plan.durations
    } else {
        timing::plan_pacing(audio_duration, images.len(), config.start_padding,
            config.end_padding, &config.speed_mode, None).durations
    };

    if durations.is_empty() {
        anyhow::bail!("Failed to calculate slideshow frame durations for {} images over {:.1}s.", images.len(), audio_duration);
    }
    let fps = config.fps;
    anyhow::ensure!(fps > 0, "The video frame rate must be greater than zero.");
    let mut end_seconds = 0.0;
    let mut total_video_frames = 0u64;
    let frame_jobs: Vec<_> = durations.iter().enumerate().filter_map(|(index, duration)| {
        end_seconds += duration;
        let end_frame = (end_seconds * f64::from(fps)).round() as u64;
        let frames = end_frame - total_video_frames;
        total_video_frames = end_frame;
        (frames > 0).then_some((index, frames as f64 / f64::from(fps)))
    }).collect();
    anyhow::ensure!(total_video_frames > 0, "The selected duration is shorter than a video frame.");
    if frame_jobs.len() < images.len() {
        emitter.info(format!(
            "{} photos fell between video frames at the selected duration and frame rate.",
            images.len() - frame_jobs.len()
        ));
    }

    // ── Step 4: Geocode if needed (sequential due to rate limit) ─────────────
    let total = images.len();
    let mut location_warning = None;
    let mut location_strings: Vec<String> = vec![String::new(); total];

    if config.location_enabled {
        let geocode_total = frame_jobs.len();
        emitter.emit_progress(&ProgressEvent {
            job_id: None,
            stage: ProcessingStage::Geocoding,
            current: 0,
            total: geocode_total,
            percentage: 8.0,
            current_file: None,
        });

        let is_offline = config.geocoding_mode == GeocodingMode::Offline;
        if is_offline {
            if geocoder::spatial_grid_city_count() == 0 && geocoder::check_offline_geodb_status(&emitter.app).is_installed {
                if let Err(error) = geocoder::load_spatial_grid_until(&emitter.app, || emitter.is_aborted()) {
                    anyhow::ensure!(!emitter.is_aborted(), "Recap video generation cancelled by user.");
                    emitter.warn(format!("Could not load the downloaded offline database: {error}"));
                }
            }
            let count = geocoder::spatial_grid_city_count();
            if count > 0 {
                emitter.info(format!("Using the offline GeoNames database ({count} cities indexed)."));
            } else {
                emitter.info("Using the built-in offline place index.");
            }
        } else {
            emitter.info("Using online Nominatim reverse geocoder (1 req/sec rate limit)...");
        }

        // 1. Batch extract GPS from all images in a single call using ExifTool
        let metadata_paths: Vec<_> = frame_jobs.iter()
            .map(|(i, _)| &images[*i])
            .filter(|image| image.location.is_none())
            .map(|image| image.metadata_path().to_path_buf()).collect();
        let gps_map = if let Some(tool) = (!metadata_paths.is_empty()).then(exif_writer::detect_exiftool).flatten() {
            emitter.info("Extracting GPS coordinates from image EXIF metadata...");
            exif_writer::extract_gps_batch(&tool, &metadata_paths, || emitter.is_aborted())
        } else {
            std::collections::HashMap::new()
        };
        anyhow::ensure!(!emitter.is_aborted(), "Recap video generation cancelled by user.");

        let location_count = frame_jobs.iter().filter(|(i, _)| {
            let image = &images[*i];
            image.location.is_some() || gps_map.contains_key(image.metadata_path())
        }).count();
        if location_count > 0 {
            emitter.info(format!("Found GPS coordinates for {location_count} of {geocode_total} images."));
        }

        // 2. Resolve locations instantly (sub-millisecond RAM lookups)
        let mut lookup_failures = 0;
        let mut mode = config.geocoding_mode;
        let mut last_progress = Instant::now();
        for (current, (i, _)) in frame_jobs.iter().enumerate() {
            anyhow::ensure!(!emitter.is_aborted(), "Recap video generation cancelled by user.");

            let i = *i;
            let image = &images[i];
            let coordinates = image.location.as_ref()
                .map(|location| (location.latitude, location.longitude))
                .or_else(|| gps_map.get(image.metadata_path()).copied());
            if let Some((lat, lon)) = coordinates {
                let resolve = |mode| geocoder::try_resolve_location(
                    lat, lon, &config.location_rules, &mode, Some(&emitter.app), || emitter.is_aborted());
                let mut result = resolve(mode);
                anyhow::ensure!(!emitter.is_aborted(), "Recap video generation cancelled by user.");
                if result.is_err() && mode == GeocodingMode::Online {
                    emitter.warn("Online locations unavailable. Using offline place names.".to_string());
                    mode = GeocodingMode::Offline;
                    result = resolve(mode);
                }
                match result {
                    Ok(location) => location_strings[i] = location,
                    Err(_) => lookup_failures += 1,
                }
            }

            let processed = current + 1;
            if processed == geocode_total || last_progress.elapsed() >= Duration::from_millis(100) {
                let pct = 8.0 + (processed as f32 / geocode_total as f32) * 12.0;
                emitter.emit_progress(&ProgressEvent {
                    job_id: None,
                    stage: ProcessingStage::Geocoding,
                    current: processed,
                    total: geocode_total,
                    percentage: pct,
                    current_file: image.path.file_name().map(|n| n.to_string_lossy().to_string()),
                });
                last_progress = Instant::now();
            }
        }
        if lookup_failures > 0 {
            location_warning = Some(format!("Could not resolve {lookup_failures} location labels."));
        } else if location_count == 0 {
            location_warning = Some("No GPS coordinates were available for location labels.".into());
        }
    }

    anyhow::ensure!(!emitter.is_aborted(), "Recap video generation cancelled by user.");
    // ── Step 5 & 6: On-Demand Streaming Frame Rendering & Hardware Video Encoding ──
    let font = font_resolver::load_font(&config.font_path).or_else(|error| {
        emitter.warn(format!("{error}. Using Inter for recap captions."));
        font_resolver::load_font("inter")
    })?;

    // The output path below is private staging and changes on every run.
    // Match the intended destination, render settings and actual input bytes instead.
    if let Ok(cache_dir) = emitter.app.path().app_local_data_dir() {
        use sha2::{Digest, Sha256};
        use crate::export_output::{digest, matching_video, Prompt};
        let mut recipe = config.clone();
        recipe.output_path = output.destination.to_string_lossy().into_owned();
        let mut hash = Sha256::new();
        hash.update(serde_json::to_vec(&(&recipe, &location_strings))?);
        hash.update(digest(Path::new(&config.music_path))?);
        if Path::new(&config.font_path).is_file() { hash.update(digest(Path::new(&config.font_path))?); }
        for image in &images {
            anyhow::ensure!(!emitter.is_aborted(), "Rendering cancelled");
            hash.update(serde_json::to_vec(&(
                &image.path, &image.secondary_path, image.captured, image.timezone.map(|tz|tz.name()),
                image.edits, &image.location,
            ))?);
            hash.update(digest(&image.path)?);
            if let Some(path) = &image.secondary_path { hash.update(digest(path)?); }
        }
        let cache = cache_dir.join("recap-exports").join(format!("{:x}.json", hash.finalize()));
        if let Some(existing) = matching_video(&cache, &output.destination) {
            match Prompt::new("recap", &existing).ask(&emitter.app)?.as_str() {
                "open" => anyhow::bail!("Existing recap opened."),
                "again" => output.automatic_video = true,
                _ => anyhow::bail!(crate::job_output::CANCELLED),
            }
        }
        output.recap_cache = Some(cache);
    }
    let out_path = Path::new(&config.output_path);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", parent.display(), e))?;
    }

    emitter.info("Preparing the video encoder…");

    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::EncodingVideo,
        current: 0,
        total: total_video_frames as usize,
        percentage: 20.0,
        current_file: None,
    });

    let mut render_errors = Vec::new();
    let mut capture_range = None;
    let emitted_frames = frame_jobs.len();
    let res = thread::scope(|scope| {
        // Keep the next few photos rendering while FFmpeg encodes the current ones.
        // A bounded channel prevents large archives from filling all available memory.
        let batch_size = rayon::current_num_threads().clamp(1, 6);
        let (sender, receiver) = mpsc::sync_channel(1);
        let render_config = &config;
        let render_emitter = &emitter;
        let render = scope.spawn(move || {
            for batch in frame_jobs.chunks(batch_size) {
                if render_emitter.is_aborted() {
                    break;
                }
                let frames: Vec<_> = batch.par_iter().map(|&(i, duration)| {
                    let source = &images[i];
                    let date = if render_config.date_enabled {
                        source.captured.map(|date| {
                            if let Some(zone) = source.timezone {
                                date.with_timezone(&zone).format(&render_config.date_format).to_string()
                            } else {
                                date.format(&render_config.date_format).to_string()
                            }
                        }).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    let frame = source.render_background().map(|image| frame_renderer::render_framed_image_with_font(
                        image, render_config, &date, &location_strings[i], &font,
                        matches!(source.framing, RecapFraming::FitLandscape),
                    )).map_err(|error| format!("Frame render error for {}: {error}", source.path.display()));
                    let captured = source.captured.map(|date| match source.timezone {
                        Some(zone) => date.with_timezone(&zone).date_naive(),
                        None => date.date_naive(),
                    });
                    (frame, duration, captured)
                }).collect();
                if sender.send(frames).is_err() {
                    break;
                }
            }
        });

        let mut rendered = receiver.iter().flatten();
        let preview_event = emitter.job_id.as_ref().map(|id| format!("job-preview-{id}"));
        let mut next_preview = Instant::now();
        let mut position_secs = 0.0;
        let result = video_encoder::encode_slideshow_streaming(
            total_video_frames,
            || {
                if emitter.is_aborted() {
                    return Ok(None);
                }
                let Some((frame, duration, captured)) = rendered.next() else {
                    return Ok(None);
                };
                let frame = match frame {
                    Ok(frame) => {
                        if let Some(date) = captured {
                            CaptureDateRange::include(&mut capture_range, date);
                        }
                        if let Some(event) = &preview_event {
                            if Instant::now() >= next_preview {
                                if let Ok(preview) = render_preview(&frame, position_secs) {
                                    let _ = emitter.app.emit(event, preview);
                                }
                                next_preview = Instant::now() + Duration::from_millis(500);
                            }
                        }
                        frame
                    }
                    Err(message) => {
                        emitter.warn(&message);
                        render_errors.push(message);
                        let (w, h) = config.resolution;
                        image::RgbImage::new(w, h)
                    }
                };
                position_secs += duration;
                Ok(Some((frame, duration)))
            },
            Path::new(&config.music_path),
            out_path,
            &config,
            |stream_pct| {
                let encode_pct = 20.0 + stream_pct * 79.0;
                let current_frames = (stream_pct * total_video_frames as f32) as usize;
                emitter.emit_progress(&ProgressEvent {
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
        drop(receiver);
        render.join().map_err(|_| anyhow::anyhow!("Recap frame rendering stopped unexpectedly"))?;
        result
    });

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

    let mut result = make_result(emitted_frames, &config.output_path, start.elapsed().as_secs_f64(), render_errors);
    result.capture_range = capture_range;
    result.video_duration_secs = Some(total_video_frames as f64 / f64::from(fps));
    result.files_skipped += source_info.unreadable_count;
    if source_info.unreadable_count > 0 {
        result.errors.push(format!("Skipped {} unreadable source photos.", source_info.unreadable_count));
    }
    result.errors.extend(location_warning);
    Ok(result)
}

fn make_result(entries: usize, output_path: &str, duration: f64, errors: Vec<String>) -> ProcessingResult {
    ProcessingResult {
        unchanged: 0, outputs_written: None,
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
        capture_range: None,
        video_duration_secs: None,
        photos_exported: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn render_preview_keeps_the_framing_and_timestamp() {
        let frame = RgbImage::from_pixel(540, 960, Rgb([30, 40, 50]));
        let preview = render_preview(&frame, 1.5).unwrap();
        let encoded = preview.image_url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).unwrap();
        let thumbnail = image::load_from_memory(&bytes).unwrap();
        assert_eq!((thumbnail.width(), thumbnail.height()), (270, 480));
        assert_eq!(preview.position_secs, 1.5);
    }

    #[test]
    fn folder_timeline_includes_landscapes_and_omits_unreadable_photos() {
        let dir = std::env::temp_dir().join(format!("bereal-recap-{}", uuid::Uuid::new_v4()));
        let combined = dir.join("combined");
        std::fs::create_dir_all(&combined).unwrap();
        RgbImage::new(4, 3).save(combined.join("2024-01-02T00-00-00_landscape.png")).unwrap();
        RgbImage::new(3, 4).save(combined.join("2024-02-10T00-00-00_portrait.png")).unwrap();
        RgbImage::new(3, 4).save(combined.join("2024-03-12T00-00-00_portrait.png")).unwrap();
        std::fs::write(combined.join("bad.png"), b"corrupt").unwrap();

        let (_, summary) = prepare_images(folder_images(&dir, None, None).unwrap());
        let (filtered, _) = prepare_images(folder_images(&dir, Some("2024-03-01"), None).unwrap());
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(summary.entry_count, 3);
        assert_eq!(summary.landscape_fit_count, 1);
        assert_eq!(summary.unreadable_count, 1);
        assert_eq!(summary.earliest_date.as_deref(), Some("2024-01-02"));
        assert_eq!(summary.latest_date.as_deref(), Some("2024-03-12"));
        assert_eq!(summary.monthly_histogram.len(), 3);
        assert_eq!(summary.daily_counts.get("2024-03-12"), Some(&filtered.len()));
        assert!(summary.preview.unwrap().fit_landscape);
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn selected_memory_composites_both_cameras_after_saved_rotation() {
        let dir = std::env::temp_dir().join(format!("bereal-recap-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let primary = dir.join("primary.png");
        let secondary = dir.join("secondary.png");
        RgbImage::from_pixel(144, 108, Rgb([240, 10, 10])).save(&primary).unwrap();
        RgbImage::from_pixel(108, 144, Rgb([10, 10, 240])).save(&secondary).unwrap();
        let photos = vec![RecapPhoto {
            path: primary,
            taken_at: "2024-03-01T00:00:00Z".into(),
            secondary_path: Some(secondary),
            photo_edits: Some(PhotoEdits { primary_rotation: 90, ..Default::default() }),
            timezone: None,
            metadata_path: None,
            location: None,
        }];
        let (images, summary) = prepare_images(selected_images(photos));
        let rendered = images[0].render_background().unwrap().into_rgb8();
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(summary.entry_count, 1);
        assert_eq!(rendered.dimensions(), (108, 144));
        assert_eq!(*rendered.get_pixel(12, 12), Rgb([10, 10, 240]));
        assert_eq!(*rendered.get_pixel(80, 100), Rgb([240, 10, 10]));
    }

    #[test]
    fn recap_restores_portrait_layout_without_changing_either_source() {
        let dir = std::env::temp_dir().join(format!("bereal-recap-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let landscape = dir.join("landscape.png");
        let portrait = dir.join("portrait.png");
        RgbImage::from_pixel(144, 108, Rgb([240, 10, 10])).save(&landscape).unwrap();
        RgbImage::from_pixel(108, 144, Rgb([10, 10, 240])).save(&portrait).unwrap();
        let original_bytes = std::fs::read(&portrait).unwrap();
        let layout = PhotoEdits { primary_rotation: 90, frame: PhotoFrame::Landscape, ..Default::default() };
        let photos = |main: &Path, inset: &Path, edits| selected_images(vec![RecapPhoto {
            path: main.to_owned(),
            taken_at: "2024-03-01T00:00:00Z".into(),
            secondary_path: Some(inset.to_owned()),
            photo_edits: Some(edits),
            timezone: None,
            metadata_path: None,
            location: None,
        }]);

        let (images, summary) = prepare_images(photos(&portrait, &landscape, layout));
        assert_eq!(summary.portrait_fallback_count, 1);
        let preview = summary.preview.unwrap();
        assert_eq!(preview.photo_edits.frame, PhotoFrame::Auto);
        assert_eq!(preview.photo_edits.primary_rotation, 0);
        assert!(!preview.swap_cameras);
        assert_eq!(images[0].render_background().unwrap().into_rgb8().get_pixel(80, 100).0, [10, 10, 240]);

        let (images, summary) = prepare_images(photos(&landscape, &portrait, PhotoEdits::default()));
        assert_eq!(summary.portrait_fallback_count, 1);
        assert!(summary.preview.unwrap().swap_cameras);
        assert_eq!(images[0].metadata_path(), landscape.as_path());
        assert_eq!(images[0].render_background().unwrap().into_rgb8().get_pixel(80, 100).0, [10, 10, 240]);
        assert_eq!(std::fs::read(&portrait).unwrap(), original_bytes);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
