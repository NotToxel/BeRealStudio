use crate::pipeline::photo_edits::{self, PhotoEdits, PhotoFrame};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicUsize, Ordering}, Arc},
    time::Instant,
};

use chrono::DateTime;
use rayon::prelude::*;
use tauri::{AppHandle, State};
use zip::ZipArchive;

use crate::{
    pipeline::{
        cleanup,
        date_filter,
        exif_writer,
        image_ops,
        live_photo,
        motion_photo,
        parser,
        timezone,
        types::*,
        video_ops,
    },
    state::{AppState, ProgressEmitter},
};

/// Main Tauri command: run the photo toolkit processing pipeline.
struct ExtractedArchive(PathBuf);

impl Drop for ExtractedArchive {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tauri::command]
pub async fn start_toolkit(
    mut config: ToolkitConfig,
    job_id: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProcessingResult, String> {
    let destination = config.output_path.clone();
    crate::job_output::run(
        app, state.inner().clone(), job_id, "toolkit",
        crate::job_output::JobPaths { destination, input: config.input_path.clone(), is_directory: true },
        move |output_path, emitter| {
            config.output_path = output_path;
            run_toolkit(config, emitter)
        },
    ).await
}

/// Check whether running this toolkit export will actually overwrite any existing files on disk.
#[tauri::command]
pub async fn check_toolkit_conflicts(config: ToolkitConfig) -> Result<DestinationStatus, String> {
    let out_base = Path::new(&config.output_path);
    if !out_base.exists() {
        return Ok(DestinationStatus {
            exists: false,
            is_directory: true,
            is_file: false,
            file_count: 0,
        });
    }

    let input_path = Path::new(&config.input_path);
    if !input_path.exists() {
        return Ok(DestinationStatus {
            exists: false,
            is_directory: true,
            is_file: false,
            file_count: 0,
        });
    }

    let is_zip = input_path.is_file()
        || input_path.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false);

    let all_posts = if is_zip {
        if let Ok(file) = File::open(input_path) {
            if let Ok(mut archive) = ZipArchive::new(file) {
                let mut memories_posts = Vec::new();
                let mut posts_json_posts = Vec::new();

                for i in 0..archive.len() {
                    if let Ok(mut entry) = archive.by_index(i) {
                        let name = entry.name().to_lowercase();
                        if name.ends_with("memories.json") {
                            let mut buf = Vec::new();
                            if std::io::Read::read_to_end(&mut entry, &mut buf).is_ok() {
                                if let Ok(root_val) = serde_json::from_slice::<serde_json::Value>(&buf) {
                                    let raw_posts: Vec<serde_json::Value> = match root_val {
                                        serde_json::Value::Array(arr) => arr,
                                        serde_json::Value::Object(map) => {
                                            if let Some(serde_json::Value::Array(arr)) = map.get("memories").or_else(|| map.get("posts")).or_else(|| map.get("data")) {
                                                arr.clone()
                                            } else {
                                                Vec::new()
                                            }
                                        }
                                        _ => Vec::new(),
                                    };
                                    for val in raw_posts {
                                        let raw_str = serde_json::to_string(&val).unwrap_or_default();
                                        if let Ok(p) = serde_json::from_value::<BeRealPost>(val) {
                                            memories_posts.push((p, raw_str));
                                        }
                                    }
                                }
                            }
                        } else if name.ends_with("posts.json") {
                            let mut buf = Vec::new();
                            if std::io::Read::read_to_end(&mut entry, &mut buf).is_ok() {
                                if let Ok(root_val) = serde_json::from_slice::<serde_json::Value>(&buf) {
                                    let raw_posts: Vec<serde_json::Value> = match root_val {
                                        serde_json::Value::Array(arr) => arr,
                                        serde_json::Value::Object(map) => {
                                            if let Some(serde_json::Value::Array(arr)) = map.get("memories").or_else(|| map.get("posts")).or_else(|| map.get("data")) {
                                                arr.clone()
                                            } else {
                                                Vec::new()
                                            }
                                        }
                                        _ => Vec::new(),
                                    };
                                    for val in raw_posts {
                                        let raw_str = serde_json::to_string(&val).unwrap_or_default();
                                        if let Ok(p) = serde_json::from_value::<BeRealPost>(val) {
                                            posts_json_posts.push((p, raw_str));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                let merged = parser::merge_posts_and_memories(memories_posts, posts_json_posts);
                merged.into_iter().map(|(p, _)| p).collect()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    } else {
        let memories_json = input_path.join("memories.json");
        let posts_json = input_path.join("posts.json");
        let memories_posts: Vec<(BeRealPost, String)> = if memories_json.exists() {
            parser::parse_posts(&memories_json).unwrap_or_default().into_iter().map(|p| (p, String::new())).collect()
        } else {
            Vec::new()
        };
        let posts_json_posts: Vec<(BeRealPost, String)> = if posts_json.exists() {
            parser::parse_posts(&posts_json).unwrap_or_default().into_iter().map(|p| (p, String::new())).collect()
        } else {
            Vec::new()
        };

        if !memories_posts.is_empty() || !posts_json_posts.is_empty() {
            let merged = parser::merge_posts_and_memories(memories_posts, posts_json_posts);
            merged.into_iter().map(|(p, _)| p).collect()
        } else if let Ok(found_p) = parser::find_posts_json(input_path) {
            parser::parse_posts(&found_p).unwrap_or_default()
        } else {
            Vec::new()
        }
    };

    let filtered_posts = date_filter::filter_by_media_type(all_posts, &config.media_filter);
    let posts = date_filter::filter_by_date_range(
        filtered_posts,
        config.date_range_start.as_deref(),
        config.date_range_end.as_deref(),
    );

    let dir_singles = out_base.join("singles");
    let dir_combined = out_base.join("combined");
    let dir_reversed = out_base.join("combined_reversed");
    let dir_live_photos = out_base.join("live_photos");

    let mut conflicting_files_count = 0;
    let ext = config.convert_format.extension();

    for post in &posts {
        let dt = match DateTime::parse_from_rfc3339(&post.taken_at) {
            Ok(d) => d.with_timezone(&chrono::Utc),
            Err(_) => match chrono::NaiveDateTime::parse_from_str(&post.taken_at, "%Y-%m-%dT%H:%M:%S%.fZ") {
                Ok(ndt) => DateTime::<chrono::Utc>::from_naive_utc_and_offset(ndt, chrono::Utc),
                Err(_) => continue,
            },
        };
        let capture_timezone = capture_timezone_for_post(&config, post);
        let localized = timezone::localize_post_time_with_fallback(&dt, post.location.as_ref(), config.adjust_timezone, capture_timezone.or(config.fallback_timezone.as_deref()));
        let time_str = &localized.filename_prefix;

        // 1. Singles
        if post.primary.is_some() {
            let p_ext = if post.primary.as_ref().map(|p| p.is_video()).unwrap_or(false) { "mp4" } else { ext };
            if dir_singles.join(format!("{}_primary.{}", time_str, p_ext)).exists() {
                conflicting_files_count += 1;
            }
        }
        if post.secondary.is_some() {
            let s_ext = if post.secondary.as_ref().map(|s| s.is_video()).unwrap_or(false) { "mp4" } else { ext };
            if dir_singles.join(format!("{}_secondary.{}", time_str, s_ext)).exists() {
                conflicting_files_count += 1;
            }
        }
        if post.bts_media.is_some()
            && dir_singles.join(format!("{}_bts.mp4", time_str)).exists()
        {
            conflicting_files_count += 1;
        }

        // 2. Combined
        if config.create_combined
            && (dir_combined.join(format!("{}_combined.{}", time_str, ext)).exists()
                || dir_combined.join(format!("{}_combined.mp4", time_str)).exists())
        {
            conflicting_files_count += 1;
        }

        // 3. Reversed
        if config.create_reversed
            && (dir_reversed.join(format!("{}_combined_reversed.{}", time_str, ext)).exists()
                || dir_reversed.join(format!("{}_combined_reversed.mp4", time_str)).exists())
        {
            conflicting_files_count += 1;
        }

        // 4. Live Photos
        if config.create_live_photos
            && (dir_live_photos.join(format!("{}_combined.pvt", time_str)).exists()
                || dir_live_photos.join(format!("{}_combined_reversed.pvt", time_str)).exists()
                || dir_live_photos.join(format!("{}_combined.jpg", time_str)).exists()
                || dir_live_photos.join(format!("{}_combined.mov", time_str)).exists())
        {
            conflicting_files_count += 1;
        }
    }

    Ok(DestinationStatus {
        exists: conflicting_files_count > 0,
        is_directory: true,
        is_file: false,
        file_count: conflicting_files_count,
    })
}

/// Cancel an in-progress toolkit run.
#[tauri::command]
pub async fn cancel_toolkit(state: State<'_, AppState>) -> Result<(), String> {
    state.request_abort();
    Ok(())
}

fn run_toolkit(
    config: ToolkitConfig,
    emitter: ProgressEmitter,
) -> anyhow::Result<ProcessingResult> {
    let start = Instant::now();
    emitter.info("Starting BeReal Studio photo processing...");

    let input_path = Path::new(&config.input_path);
    if !input_path.exists() {
        anyhow::bail!("Input path does not exist: {}", config.input_path);
    }

    let is_zip = input_path.is_file()
        || input_path.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false);

    // If input is a ZIP archive, automatically extract it safely to a temporary working folder
    let mut _extraction_cleanup = None;
    let (working_dir, is_temp_dir): (PathBuf, bool) = if is_zip {
        emitter.emit_progress(&ProgressEvent {
            job_id: None,
            stage: ProcessingStage::Extracting,
            current: 0,
            total: 0,
            percentage: 1.0,
            current_file: None,
        });
        emitter.info(format!(
            "Extracting ZIP archive '{}' to working directory...",
            input_path.file_name().unwrap_or_default().to_string_lossy()
        ));

        let temp_dir = std::env::temp_dir().join(format!("bereal_studio_extract_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&temp_dir)?;
        _extraction_cleanup = Some(ExtractedArchive(temp_dir.clone()));

        let file = File::open(input_path)?;
        let mut archive = ZipArchive::new(file)?;
        let total_entries = archive.len();

        for i in 0..total_entries {
            if emitter.is_aborted() {
                let _ = std::fs::remove_dir_all(&temp_dir);
                anyhow::bail!("Processing cancelled by user during extraction.");
            }

            let mut entry = archive.by_index(i)?;
            let outpath = match entry.enclosed_name() {
                Some(p) => temp_dir.join(p),
                None => continue,
            };

            if entry.name().ends_with('/') || entry.name().ends_with('\\') {
                std::fs::create_dir_all(&outpath)?;
            } else {
                if let Some(parent) = outpath.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out = File::create(&outpath)?;
                use std::io::{Read, Write};
                let mut buffer = [0; 64 * 1024];
                loop {
                    if emitter.is_aborted() {
                        anyhow::bail!("Processing cancelled by user during extraction.");
                    }
                    let count = entry.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    out.write_all(&buffer[..count])?;
                }
            }

            if i % 30 == 0 || i == total_entries - 1 {
                let pct = 1.0 + (i as f32 / total_entries.max(1) as f32) * 5.0;
                emitter.emit_progress(&ProgressEvent {
            job_id: None,
                    stage: ProcessingStage::Extracting,
                    current: i + 1,
                    total: total_entries,
                    percentage: pct,
                    current_file: Some(entry.name().to_string()),
                });
            }
        }

        emitter.info(format!("Extracted {} items from ZIP archive.", total_entries));
        (temp_dir, true)
    } else {
        (input_path.to_path_buf(), false)
    };

    // ── Stage 1: Parse JSON ───────────────────────────────────────────────────
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Scanning,
        current: 0,
        total: 0,
        percentage: 6.0,
        current_file: None,
    });
    emitter.info("Scanning BeReal export directory...");

    let posts_json = match parser::find_posts_json(&working_dir) {
        Ok(p) => p,
        Err(e) => {
            if is_temp_dir {
                let _ = std::fs::remove_dir_all(&working_dir);
            }
            return Err(e);
        }
    };
    let media_base = posts_json.parent().unwrap_or(&working_dir).to_path_buf();

    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Parsing,
        current: 0,
        total: 0,
        percentage: 7.0,
        current_file: None,
    });
    emitter.info("Parsing posts.json...");

    let all_posts = date_filter::filter_by_media_type(
        match parser::parse_posts(&posts_json) {
            Ok(p) => p,
            Err(e) => {
                if is_temp_dir {
                    let _ = std::fs::remove_dir_all(&working_dir);
                }
                return Err(e);
            }
        },
        &config.media_filter,
    );
    emitter.info(format!("Found {} BeReal entries after media filtering.", all_posts.len()));

    // ── Stage 2: Date filter ──────────────────────────────────────────────────
    let posts = date_filter::filter_by_date_range(
        all_posts,
        config.date_range_start.as_deref(),
        config.date_range_end.as_deref(),
    );
    if config.date_range_start.is_some() || config.date_range_end.is_some() {
        emitter.info(format!("{} entries after date filtering.", posts.len()));
    }

    if posts.is_empty() {
        emitter.warn("No entries matched the selected filters.");
        if is_temp_dir {
            let _ = std::fs::remove_dir_all(&working_dir);
        }
        return Ok(ProcessingResult {
            entries_processed: 0,
            files_converted: 0,
            combined_created: 0,
            reversed_created: 0,
            motion_photos_created: 0,
            live_photos_created: 0,
            files_skipped: 0,
            errors: vec![],
            duration_secs: start.elapsed().as_secs_f64(),
            output_path: config.output_path.clone(),
            capture_range: None,
            video_duration_secs: None,
            photos_exported: Some(0),
        });
    }

    // ── Stage 3: Set up output directories ───────────────────────────────────
    let out_base = Path::new(&config.output_path);
    let dir_singles = out_base.join("singles");
    let dir_combined = out_base.join("combined");
    let dir_reversed = out_base.join("combined_reversed");
    let dir_live_photos = out_base.join("live_photos");
    std::fs::create_dir_all(&dir_singles)
        .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", dir_singles.display(), e))?;
    if config.create_combined {
        std::fs::create_dir_all(&dir_combined)
            .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", dir_combined.display(), e))?;
    }
    if config.create_reversed {
        std::fs::create_dir_all(&dir_reversed)
            .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", dir_reversed.display(), e))?;
    }
    if config.create_live_photos {
        std::fs::create_dir_all(&dir_live_photos)
            .map_err(|e| anyhow::anyhow!("Cannot create directory '{}' ({}). Please check folder write permissions or select an alternative output directory.", dir_live_photos.display(), e))?;
    }
    emitter.info(format!("Output: {}", out_base.display()));
    let metadata = ToolkitMetadata {
        exiftool: config.embed_exif.then(exif_writer::detect_exiftool).flatten(),
        writes: std::sync::Mutex::new(Vec::new()),
        config: &config,
    };

    // ── Stage 4: Process each entry (parallel) ───────────────────────────────
    let total = posts.len();
    let counter = Arc::new(AtomicUsize::new(0));
    let errors: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let files_converted = Arc::new(AtomicUsize::new(0));
    let photos_exported = AtomicUsize::new(0);
    let combined_created = Arc::new(AtomicUsize::new(0));
    let reversed_created = Arc::new(AtomicUsize::new(0));
    let motion_photos_created = Arc::new(AtomicUsize::new(0));
    let live_photos_created = Arc::new(AtomicUsize::new(0));
    let files_skipped = Arc::new(AtomicUsize::new(0));
    // Collect pairs for combination phase
    let pairs = std::sync::Mutex::new(Vec::new());

    emitter.info("Processing individual files...");
    if !config.photo_edits.is_empty() && (config.create_motion_photos || config.create_live_photos) {
        emitter.warn("Saved photo adjustments are not applied while creating Motion or Live Photos, to keep stills aligned with the original video. Turn off Motion/Live Photos to export adjusted stills.");
    }
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Converting,
        current: 0,
        total,
        percentage: 5.0,
        current_file: None,
    });

    // Process in parallel with Rayon
    posts.par_iter().for_each(|post| {
        if emitter.is_aborted() { return; }

        let taken_at_str = &post.taken_at;
        let dt = match parser::parse_taken_at(taken_at_str) {
            Some(dt) => dt,
            None => {
                if let Ok(mut e) = errors.lock() {
                    e.push(format!("Cannot parse date '{}', skipping entry.", taken_at_str));
                }
                files_skipped.fetch_add(1, Ordering::Relaxed);
                return;
            }
        };
        let capture_timezone = capture_timezone_for_post(&config, post);
        let localized = timezone::localize_post_time_with_fallback(&dt, post.location.as_ref(), config.adjust_timezone, capture_timezone.or(config.fallback_timezone.as_deref()));
        let time_str = &localized.filename_prefix;

        let edit_key = post.primary.as_ref().and_then(|p| Path::new(&p.path).file_name()).and_then(|n| n.to_str()).unwrap_or("");
        let edits = config.photo_edits.get(edit_key).copied().unwrap_or_default();
        // Motion/Live Photo stills must keep matching the unedited moving clip.
        let edits = if config.create_motion_photos || config.create_live_photos { PhotoEdits::default() } else { edits };
        let mut prim_out: Option<PathBuf> = None;
        let mut sec_out: Option<PathBuf> = None;
        let mut bts_out: Option<PathBuf> = None;

        for (asset_opt, role) in [
            (&post.primary, "primary"),
            (&post.secondary, "secondary"),
            (&post.bts_media, "bts"),
        ] {
            let asset = match asset_opt {
                Some(a) => a,
                None => continue,
            };

            let src = match parser::resolve_media_path(asset, &media_base) {
                Some(p) => p,
                None => {
                    let msg = format!("File not found: {}", Path::new(&asset.path).file_name().unwrap_or_default().to_string_lossy());
                    emitter.warn(&msg);
                    files_skipped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };

            let filename_base = if config.keep_original_filename {
                let orig = src.file_stem().unwrap_or_default().to_string_lossy();
                format!("{}_{}_{}.", time_str, role, orig)
            } else {
                format!("{}_{}", time_str, role)
            };

            let result: anyhow::Result<PathBuf> = if asset.is_video() {
                let ext = src.extension().unwrap_or_default().to_string_lossy();
                let dest = dir_singles.join(format!("{}.{}", filename_base, ext));
                std::fs::copy(&src, &dest)
                    .map(|_| {
                        let ft = filetime::FileTime::from_unix_time(dt.timestamp(), 0);
                        let _ = filetime::set_file_times(&dest, ft, ft);
                        if config.embed_exif {
                            let _ = metadata.write(&dest, &dt, post.location.as_ref(), post.caption.as_deref(), capture_timezone, true);
                        }
                        dest.clone()
                    })
                    .map_err(|e| e.into())
            } else {
                let ext = config.convert_format.extension();
                let dest = dir_singles.join(format!("{}.{}", filename_base, ext));
                photo_edits::open_edited(&src, if role == "primary" { edits.primary_rotation } else if role == "secondary" { edits.secondary_rotation } else { 0 }, PhotoFrame::Auto)
                    .map(|image| if (role == "primary" && edits.primary_flip) || (role == "secondary" && edits.secondary_flip) { image.fliph() } else { image })
                    .and_then(|image| image_ops::save_rgb_image(&image.into_rgb8(), &dest, &config.convert_format, config.quality))
                    .map(|_| {
                        let ft = filetime::FileTime::from_unix_time(dt.timestamp(), 0);
                        let _ = filetime::set_file_times(&dest, ft, ft);
                        if config.embed_exif && matches!(config.convert_format, OutputFormat::Jpeg) {
                            if let Err(e) = metadata.write(&dest, &dt, post.location.as_ref(), post.caption.as_deref(), capture_timezone, true) {
                                emitter.warn(format!("EXIF write error for {}: {}", dest.display(), e));
                            }
                        }
                        dest.clone()
                    })
            };

            match result {
                Ok(out_path) => {
                    files_converted.fetch_add(1, Ordering::Relaxed);
                    if !asset.is_video() {
                        photos_exported.fetch_add(1, Ordering::Relaxed);
                    }
                    match role {
                        "primary" => prim_out = Some(out_path),
                        "secondary" => sec_out = Some(out_path),
                        "bts" => bts_out = Some(out_path),
                        _ => {}
                    }
                }
                Err(e) => {
                    if let Ok(mut errs) = errors.lock() {
                        errs.push(format!("Error processing {}: {}", src.display(), e));
                    }
                    files_skipped.fetch_add(1, Ordering::Relaxed);
                }
            }
        }

        // Collect pairs for combination phase
        if let (Some(p), Some(s)) = (prim_out, sec_out) {
            if let Ok(mut pairs_lock) = pairs.lock() {
                pairs_lock.push(PhotoPair {
                    primary: p, secondary: s, dt, location: post.location.as_ref(),
                    caption: post.caption.as_deref(), bts_path: bts_out,
                    edits: PhotoEdits { primary_rotation: 0, secondary_rotation: 0, primary_flip: false, secondary_flip: false, ..edits },
                    capture_timezone,
                });
            }
        }

        let done = counter.fetch_add(1, Ordering::Relaxed) + 1;
        let pct = 5.0 + (done as f32 / total as f32) * 60.0;
        emitter.emit_progress(&ProgressEvent {
            job_id: None,
            stage: ProcessingStage::Converting,
            current: done,
            total,
            percentage: pct,
            current_file: Some(time_str.clone()),
        });
    });

    metadata.flush(&emitter);
    if emitter.is_aborted() {
        if is_temp_dir {
            let _ = std::fs::remove_dir_all(&working_dir);
        }
        emitter.warn("Processing cancelled by user.");
        anyhow::bail!("Photo processing cancelled by user.");
    }

    // ── Stage 5: Create combined images ──────────────────────────────────────
    let pairs_vec = pairs.into_inner().unwrap();
    let combo_total = pairs_vec.len();

    if (config.create_combined || config.create_reversed) && !pairs_vec.is_empty() {
        emitter.info("Creating combined images in parallel...");
        let combo_counter = Arc::new(AtomicUsize::new(0));

        emitter.emit_progress(&ProgressEvent {
            job_id: None,
            stage: ProcessingStage::Compositing,
            current: 0,
            total: combo_total,
            percentage: 65.0,
            current_file: None,
        });

        pairs_vec.par_iter().for_each(|pair| {
            let PhotoPair { primary: prim_path, secondary: sec_path, dt, bts_path, .. } = pair;
            let (location, caption, capture_timezone) = (pair.location, pair.caption, pair.capture_timezone);
            if emitter.is_aborted() {
                return;
            }

            let fallback_timezone = capture_timezone.or(config.fallback_timezone.as_deref());
            let localized = timezone::localize_post_time_with_fallback(dt, location, config.adjust_timezone, fallback_timezone);
            let timestamp = &localized.filename_prefix;

            if config.create_combined {
                let ext = config.convert_format.extension();
                let dest = dir_combined.join(format!("{}_combined.{}", timestamp, ext));
                match combine_and_save(prim_path, sec_path, &dest, &metadata, pair) {
                    Ok(actual_dest) => {
                        combined_created.fetch_add(1, Ordering::Relaxed);
                        // Samsung/Google Motion photo
                        if config.create_motion_photos {
                            if let Some(bts) = bts_path {
                                if bts.exists() && matches!(config.convert_format, OutputFormat::Jpeg) && actual_dest.extension().map(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")).unwrap_or(false) {
                                    match motion_photo::create_motion_photo(&actual_dest, bts) {
                                        Ok(_) => { motion_photos_created.fetch_add(1, Ordering::Relaxed); }
                                        Err(e) => emitter.warn(format!("Motion photo failed for {}: {}", actual_dest.display(), e)),
                                    }
                                }
                            }
                        }

                        // Apple Live Photos pair (.jpg + .mov)
                        if config.create_live_photos {
                            if let Some(bts) = bts_path {
                                if bts.exists() && matches!(config.convert_format, OutputFormat::Jpeg) && actual_dest.extension().map(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")).unwrap_or(false) {
                                    let base_name = format!("{}_combined", timestamp);
                                    let result = if config.package_live_photos {
                                        live_photo::create_apple_live_photo_package(
                                            &actual_dest, bts, &dir_live_photos.join(format!("{}.pvt", base_name)),
                                            dt, location, caption,
                                            fallback_timezone,
                                        ).map(|_| ())
                                    } else {
                                        live_photo::create_apple_live_photo_pair(
                                            &actual_dest, bts,
                                            live_photo::PairOutput { directory: &dir_live_photos, base_name: &base_name },
                                            dt, location, caption,
                                            fallback_timezone,
                                        ).map(|_| ())
                                    };
                                    match result {
                                        Ok(_) => { live_photos_created.fetch_add(1, Ordering::Relaxed); }
                                        Err(e) => emitter.warn(format!("Apple Live Photo pair failed for {}: {}", actual_dest.display(), e)),
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        if let Ok(mut errs) = errors.lock() {
                            errs.push(format!("Combined image error: {}", e));
                        }
                    }
                }
            }

            if config.create_reversed {
                let ext = config.convert_format.extension();
                let dest = dir_reversed.join(format!("{}_combined_reversed.{}", timestamp, ext));
                match combine_and_save(sec_path, prim_path, &dest, &metadata, pair) {
                    Ok(actual_dest) => {
                        reversed_created.fetch_add(1, Ordering::Relaxed);
                        // Apple Live Photos for reversed composite
                        if config.create_live_photos {
                            if let Some(bts) = bts_path {
                                if bts.exists() && matches!(config.convert_format, OutputFormat::Jpeg) && actual_dest.extension().map(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg")).unwrap_or(false) {
                                    let base_name = format!("{}_combined_reversed", timestamp);
                                    let result = if config.package_live_photos {
                                        live_photo::create_apple_live_photo_package(
                                            &actual_dest, bts, &dir_live_photos.join(format!("{}.pvt", base_name)),
                                            dt, location, caption,
                                            fallback_timezone,
                                        ).map(|_| ())
                                    } else {
                                        live_photo::create_apple_live_photo_pair(
                                            &actual_dest, bts,
                                            live_photo::PairOutput { directory: &dir_live_photos, base_name: &base_name },
                                            dt, location, caption,
                                            fallback_timezone,
                                        ).map(|_| ())
                                    };
                                    match result {
                                        Ok(_) => { live_photos_created.fetch_add(1, Ordering::Relaxed); }
                                        Err(e) => emitter.warn(format!("Apple Live Photo pair failed for reversed composite {}: {}", actual_dest.display(), e)),
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        if let Ok(mut errs) = errors.lock() {
                            errs.push(format!("Reversed combined error: {}", e));
                        }
                    }
                }
            }

            let done = combo_counter.fetch_add(1, Ordering::Relaxed) + 1;
            let pct = 65.0 + (done as f32 / combo_total as f32) * 25.0;
            emitter.emit_progress(&ProgressEvent {
                job_id: None,
                stage: ProcessingStage::Compositing,
                current: done,
                total: combo_total,
                percentage: pct,
                current_file: Some(timestamp.clone()),
            });
        });
    }

    metadata.flush(&emitter);
    // ── Stage 6: Cleanup ──────────────────────────────────────────────────────
    if config.cleanup_intermediates {
        emitter.info("Cleaning up intermediate files...");
        let _ = cleanup::cleanup_intermediates(&dir_combined, &config.convert_format);
        let _ = cleanup::cleanup_intermediates(&dir_reversed, &config.convert_format);
        let _ = cleanup::remove_backup_files(&dir_singles);
        let _ = cleanup::remove_backup_files(&dir_combined);
        let _ = cleanup::remove_backup_files(&dir_reversed);
    }

    if is_temp_dir {
        let _ = std::fs::remove_dir_all(&working_dir);
    }

    let mut result = ProcessingResult {
        entries_processed: counter.load(Ordering::Relaxed),
        files_converted: files_converted.load(Ordering::Relaxed),
        combined_created: combined_created.load(Ordering::Relaxed),
        reversed_created: reversed_created.load(Ordering::Relaxed),
        motion_photos_created: motion_photos_created.load(Ordering::Relaxed),
        live_photos_created: live_photos_created.load(Ordering::Relaxed),
        files_skipped: files_skipped.load(Ordering::Relaxed),
        errors: std::mem::take(&mut *errors.lock().unwrap()),
        duration_secs: start.elapsed().as_secs_f64(),
        output_path: config.output_path.clone(),
        capture_range: None,
        video_duration_secs: None,
        photos_exported: Some(photos_exported.load(Ordering::Relaxed)),
    };
    for date in posts.iter().filter_map(|post| parser::parse_taken_at(&post.taken_at)) {
        CaptureDateRange::include(&mut result.capture_range, date.date_naive());
    }

    emitter.info(format!(
        "Complete! Processed: {}, Combined: {}, Live Photos: {}, Skipped: {}, Errors: {} ({:.1}s)",
        result.entries_processed,
        result.combined_created,
        result.live_photos_created,
        result.files_skipped,
        result.errors.len(),
        result.duration_secs,
    ));
    emitter.emit_progress(&ProgressEvent {
        job_id: None,
        stage: ProcessingStage::Complete,
        current: total,
        total,
        percentage: 100.0,
        current_file: None,
    });

    Ok(result)
}

fn capture_timezone_for_post<'a>(config: &'a ToolkitConfig, post: &BeRealPost) -> Option<&'a str> {
    if !config.adjust_timezone || post.location.is_some() || config.capture_timezones.is_empty() {
        return None;
    }
    fn basename(asset: Option<&MediaAsset>) -> Option<&str> {
        asset.and_then(|asset| asset.path.rsplit(['/', '\\']).next())
    }
    let key = serde_json::json!([
        post.taken_at,
        basename(post.primary.as_ref()),
        basename(post.secondary.as_ref()),
    ]);
    config.capture_timezones.get(&key.to_string()).map(String::as_str)
}

struct ToolkitMetadata<'a> {
    exiftool: Option<PathBuf>,
    writes: std::sync::Mutex<Vec<exif_writer::MetadataWrite>>,
    config: &'a ToolkitConfig,
}

impl ToolkitMetadata<'_> {
    fn write(
        &self, path: &Path, datetime: &DateTime<chrono::Utc>, location: Option<&Location>,
        caption: Option<&str>, capture_timezone: Option<&str>, allow_batch: bool,
    ) -> anyhow::Result<()> {
        let is_video = path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("mov"));
        match self.exiftool.as_deref() {
            Some(_) if allow_batch => {
                self.writes.lock().unwrap().push(exif_writer::MetadataWrite {
                    path: path.to_owned(), datetime: *datetime, location: location.cloned(),
                    caption: caption.map(str::to_owned), is_video,
                    capture_timezone: capture_timezone.map(str::to_owned),
                });
                Ok(())
            }
            Some(exiftool) => exif_writer::write_metadata_exiftool_with_options(
                exiftool, path, datetime, location, caption,
                exif_writer::ExifToolOptions {
                    is_video, apple_asset_id: None, adjust_timezone: self.config.adjust_timezone,
                    fallback_timezone: capture_timezone.or(self.config.fallback_timezone.as_deref()),
                },
            ),
            None => exif_writer::write_native_metadata(
                path, datetime, location, caption, None, self.config.adjust_timezone,
                capture_timezone.or(self.config.fallback_timezone.as_deref()),
            ),
        }
    }

    fn flush(&self, emitter: &ProgressEmitter) {
        let Some(exiftool) = self.exiftool.as_deref() else { return };
        let writes = std::mem::take(&mut *self.writes.lock().unwrap());
        if writes.is_empty() { return; }
        emitter.info(format!("Writing metadata to {} files...", writes.len()));
        writes.par_chunks(32).for_each(|batch| {
            for error in exif_writer::write_metadata_batch(
                exiftool, batch, self.config.adjust_timezone, self.config.fallback_timezone.as_deref(),
            ) {
                emitter.warn(error);
            }
        });
    }
}

struct PhotoPair<'a> {
    primary: PathBuf,
    secondary: PathBuf,
    dt: DateTime<chrono::Utc>,
    location: Option<&'a Location>,
    caption: Option<&'a str>,
    bts_path: Option<PathBuf>,
    edits: PhotoEdits,
    capture_timezone: Option<&'a str>,
}

fn combine_and_save(
    primary: &Path,
    secondary: &Path,
    dest: &Path,
    metadata: &ToolkitMetadata<'_>,
    pair: &PhotoPair<'_>,
) -> anyhow::Result<PathBuf> {
    let dt = &pair.dt;
    let edits = pair.edits;
    let config = metadata.config;
    let p_is_video = primary.extension().map(|e| e.eq_ignore_ascii_case("mp4") || e.eq_ignore_ascii_case("mov")).unwrap_or(false);
    let s_is_video = secondary.extension().map(|e| e.eq_ignore_ascii_case("mp4") || e.eq_ignore_ascii_case("mov")).unwrap_or(false);

    if p_is_video || s_is_video {
        let video_dest = dest.with_extension("mp4");
        video_ops::combine_videos_pip(primary, secondary, &video_dest, PipCorner::TopLeft, |_| {})?;
        let ft = filetime::FileTime::from_unix_time(dt.timestamp(), 0);
        let _ = filetime::set_file_times(&video_dest, ft, ft);
        let _ = video_ops::set_video_metadata(&video_dest, dt);
        return Ok(video_dest);
    }

    let combined = match config.combine_mode {
        CombineMode::PictureInPicture => image_ops::render_photo(primary, Some(secondary), "combined_pip", edits, PipCorner::TopLeft, None)?,
        CombineMode::SideBySide => image_ops::render_photo(primary, Some(secondary), "combined_sidebyside", edits, PipCorner::TopLeft, None)?,
    };
    let rgb = combined.into_rgb8();
    image_ops::save_rgb_image(&rgb, dest, &config.convert_format, config.quality)?;

    let ft = filetime::FileTime::from_unix_time(dt.timestamp(), 0);
    let _ = filetime::set_file_times(dest, ft, ft);

    if config.embed_exif && matches!(config.convert_format, OutputFormat::Jpeg) {
        let _ = metadata.write(dest, dt, pair.location, pair.caption, pair.capture_timezone, !config.create_motion_photos && !config.create_live_photos);
    }
    Ok(dest.to_path_buf())
}
