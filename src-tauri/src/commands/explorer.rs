use crate::pipeline::photo_edits::PhotoEdits;
use anyhow::Result;
use chrono::{Datelike, Utc};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, atomic::{AtomicBool, AtomicUsize, Ordering}},
};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use crate::state::AppState;
#[path = "explorer_zip.rs"]
mod explorer_zip;

use crate::{
    pipeline::{
        exif_writer, image_ops, motion_photo, timezone, video_ops,
        parser::{self, parse_taken_at},
        types::{BeRealPost, Location, LocationRule, OutputFormat, PipCorner, RuleCondition},
    },
    recapper::geocoder,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerMemory {
    pub id: String,
    pub index: usize,
    pub taken_at: String,
    pub filename_prefix: String,
    pub date_formatted: String,
    pub day_number: String,
    pub month_key: String,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time_formatted: String,
    pub is_late: bool,
    pub late_duration: Option<String>,
    pub late_exact: Option<String>,
    pub late_in_seconds: Option<i64>,
    pub retake_counter: Option<u32>,
    pub caption: Option<String>,
    pub location: Option<Location>,
    pub location_name: Option<String>,
    pub suburb: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    pub primary_path: Option<String>,
    pub secondary_path: Option<String>,
    pub bts_path: Option<String>,
    pub is_video: bool,
    pub timezone: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub raw_json: Option<String>,
    pub debug_info: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerData {
    pub memories: Vec<ExplorerMemory>,
    pub total_count: usize,
    pub unique_years: Vec<i32>,
    pub unique_months: Vec<String>,
    pub unique_suburbs: Vec<String>,
    pub unique_cities: Vec<String>,
    pub unique_countries: Vec<String>,
    pub user_name: Option<String>,
    pub user_fullname: Option<String>,
    pub profile_picture_data_url: Option<String>,
    #[serde(default)]
    pub friends: Vec<serde_json::Value>,
    #[serde(default)]
    pub own_comments: Vec<serde_json::Value>,
    #[serde(default)]
    pub own_realmojis: Vec<serde_json::Value>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub enhanced: Option<serde_json::Value>,
    pub media_base_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSinglePostOptions {
    #[serde(default)]
    pub photo_edits: PhotoEdits,
    pub memory_index: usize,
    pub primary_path: String,
    pub secondary_path: Option<String>,
    pub bts_path: Option<String>,
    pub output_path: String,
    pub export_type: String, // "combined_pip", "combined_sidebyside", "primary_only", "secondary_only", "bts_only", "motion_photo"
    pub format: String,      // "Jpeg", "WebP", "Png"
    pub quality: u8,
    pub embed_exif: bool,
    pub taken_at: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub caption: Option<String>,
    pub fallback_timezone: Option<String>,
    pub pip_corner: Option<PipCorner>,
}

/// Command: Load and parse all memories for the Explorer view with parallel Rayon processing, smart media index, and offline geocoding.
#[tauri::command]
pub async fn load_explorer_memories(
    app: AppHandle,
    archive_path: String,
    preview: Channel<explorer_zip::Preview>,
) -> Result<ExplorerData, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cache_root = app.path().app_cache_dir()?.join("bereal_explorer_cache");
        load_explorer_memories_inner(Path::new(&archive_path), &cache_root, Some(&app), Some(preview))
    })
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// Command: Read an image file as a Data URL for guaranteed, cross-platform webview rendering.
#[tauri::command]
pub async fn read_media_file_data_url(file_path: String) -> Result<String, String> {
    let path = Path::new(&file_path);
    if !path.exists() {
        return Err(format!("File not found: {}", file_path));
    }

    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("jpeg")
        .to_lowercase();

    let mime = match ext.as_str() {
        "webp" => "image/webp",
        "png" => "image/png",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        _ => "image/jpeg",
    };

    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{};base64,{}", mime, b64))
}

pub(super) fn load_explorer_memories_inner(
    input_path: &Path,
    cache_root: &Path,
    app: Option<&AppHandle>,
    preview: Option<Channel<explorer_zip::Preview>>,
) -> Result<ExplorerData> {
    let archive_metadata = input_path.metadata()
        .map_err(|error| anyhow::anyhow!("Could not open {}: {error}", input_path.display()))?;

    let (working_dir, cache_file) = if archive_metadata.is_file() {
        fs::create_dir_all(cache_root)?;

        let archive_key = cache_key((
            input_path,
            archive_metadata.len(),
            archive_metadata.modified()?,
        ));
        let dest_dir = cache_root.join(format!("zip-{archive_key:016x}"));
        if !dest_dir.is_dir() {
            explorer_zip::extract(input_path, &dest_dir, preview)?;
        }

        // Keep extracted media reusable when the index schema or location data changes.
        const INDEX_VERSION: u32 = 8; // Include the account owner’s comments and reaction post IDs.
        let geodata = app
            .and_then(|app| geocoder::get_geodata_path(app).ok())
            .and_then(|path| path.metadata().ok())
            .and_then(|metadata| Some((metadata.len(), metadata.modified().ok()?)));
        let index_key = cache_key((INDEX_VERSION, geodata));
        let cache_file = cache_root.join(format!("explorer-{archive_key:016x}-{index_key:016x}.json"));
        if let Ok(bytes) = fs::read(&cache_file) {
            if let Ok(data) = serde_json::from_slice::<ExplorerData>(&bytes) {
                return Ok(data);
            }
        }
        (dest_dir, Some(cache_file))
    } else {
        (input_path.to_path_buf(), None)
    };

    let memories_json = parser::archive_metadata_file(&working_dir, "memories.json");
    let posts_json = parser::archive_metadata_file(&working_dir, "posts.json");
    let memories_posts = parse_posts_from_path(&memories_json).unwrap_or_default();
    let posts_json_posts = parse_posts_from_path(&posts_json).unwrap_or_default();
    let mut enhanced = None;
    let all_raw_posts = if super::morphe::index(&working_dir).is_some() {
        let (metadata, records) = super::morphe::library(&working_dir)?;
        enhanced = Some(metadata);
        records
    } else if !memories_posts.is_empty() || !posts_json_posts.is_empty() {
        parser::merge_posts_and_memories(memories_posts, posts_json_posts)
    } else {
        let fallback_file = parser::find_posts_json(&working_dir)?;
        parse_posts_from_path(&fallback_file)?
    };
    let (user_name, user_fullname, profile_pic, _) = parser::find_posts_json(&working_dir)
        .ok()
        .and_then(|path| {
            let media_base = path.parent()?;
            Some(parser::read_directory_profile(&working_dir, media_base))
        })
        .unwrap_or_default();

    // Deduplicate posts by taken_at timestamp and media paths
    let mut seen_keys = HashSet::new();
    let mut posts = Vec::with_capacity(all_raw_posts.len());
    for (p, raw_json_str) in all_raw_posts {
        let prim_str = p.primary.as_ref().map(|a| a.path.as_str()).unwrap_or("");
        let sec_str = p.secondary.as_ref().map(|a| a.path.as_str()).unwrap_or("");
        let dedupe_key = format!("{}:{}:{}", p.taken_at, prim_str, sec_str);
        if enhanced.is_some() || seen_keys.insert(dedupe_key) {
            posts.push((p, raw_json_str));
        }
    }

    let from_info = |key: &str| enhanced.as_ref()?.get(key)?.as_str().map(str::to_owned);
    let user_name = user_name.or_else(|| from_info("username"));
    let user_fullname = user_fullname.or_else(|| from_info("fullname"));
    let profile_pic = profile_pic.or_else(|| from_info("avatar"));
    // Most exports contain usable paths. Only walk the tree if a lookup misses,
    // and share that fallback across Rayon workers for this archive.
    let media_index = enhanced.is_none().then(OnceLock::new);

    let default_rules = Arc::new(vec![LocationRule {
        comment: Some("Explorer default rule".into()),
        condition: RuleCondition::Default,
        format: "{city}, {country}".into(),
    }]);

    // Process all posts in parallel across CPU cores with Rayon
    let memories: Vec<ExplorerMemory> = posts
        .par_iter()
        .enumerate()
        .map(|(idx, (post, raw_json_str))| {
            let dt = parse_taken_at(&post.taken_at).unwrap_or_else(Utc::now);
            let localized = timezone::localize_post_time(&dt, post.location.as_ref(), true);
            let capture_local_dt = localized.datetime;

            // Use the BeReal moment cycle date (from post.date) if available to anchor the BeReal to its true calendar day
            let cycle_dt = post.date.as_deref()
                .and_then(|date| {
                    // Midnight UTC encodes the calendar label, not a capture instant.
                    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok().or_else(|| {
                        parse_taken_at(date)
                            .filter(|dt| dt.time() == chrono::NaiveTime::MIN)
                            .map(|dt| dt.date_naive())
                    })
                })
                .or_else(|| {
                    post.date.as_deref().and_then(parse_taken_at)
                        .or_else(|| post.notification_at.as_deref().and_then(parse_taken_at))
                        .map(|dt| timezone::localize_post_time(&dt, post.location.as_ref(), true).datetime.date_naive())
                })
                .unwrap_or_else(|| capture_local_dt.date_naive());

            let year = cycle_dt.year();
            let month = cycle_dt.month();
            let day = cycle_dt.day();
            let month_key = format!("{:04}-{:02}", year, month);

            // Fast indexed media lookup
            let primary_path = post
                .primary
                .as_ref()
                .and_then(|a| resolve_indexed_media_path(a, &working_dir, media_index.as_ref()))
                .map(|p| p.to_string_lossy().to_string());

            let secondary_path = post
                .secondary
                .as_ref()
                .and_then(|a| resolve_indexed_media_path(a, &working_dir, media_index.as_ref()))
                .map(|p| p.to_string_lossy().to_string());

            let bts_path = post
                .bts_media
                .as_ref()
                .and_then(|a| resolve_indexed_media_path(a, &working_dir, media_index.as_ref()))
                .map(|p| p.to_string_lossy().to_string());

            let is_video = post
                .primary
                .as_ref()
                .map(|p| p.is_video())
                .unwrap_or(false);

            // Fast Offline Location & Geocoding
            let mut location_name = None;
            let mut suburb = None;
            let mut city = None;
            let mut country = None;

            if let Some(ref loc) = post.location {
                let resolved = geocoder::resolve_location(
                    loc.latitude,
                    loc.longitude,
                    &default_rules,
                    &crate::pipeline::types::GeocodingMode::Offline,
                    app,
                );

                if !resolved.is_empty() {
                    location_name = Some(resolved.clone());
                    let parts: Vec<&str> = resolved.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                    if parts.len() >= 3 {
                        suburb = Some(parts[0].to_string());
                        city = Some(parts[1].to_string());
                        country = Some(parts[parts.len() - 1].to_string());
                    } else if parts.len() == 2 {
                        city = Some(parts[0].to_string());
                        country = Some(parts[1].to_string());
                    } else if parts.len() == 1 {
                        city = Some(parts[0].to_string());
                    }
                }
            }

            let date_formatted = cycle_dt.format("%d %B %Y").to_string();
            let day_number = format!("{}", day);
            let time_formatted = capture_local_dt.format("%H:%M").to_string();

            let retake_counter = post.retake_counter;
            
            // Calculate moment difference between notification time and actual post time
            let notif_dt = post.notification_at.as_deref().and_then(parser::parse_taken_at);
            let post_dt = parser::parse_taken_at(&post.taken_at);
            let moment_diff_sec = match (notif_dt, post_dt) {
                (Some(n), Some(p)) => {
                    let d = (p - n).num_seconds();
                    if d > 0 { Some(d) } else { None }
                }
                _ => None,
            };

            // A post is determined to be late when the boolean tag is true (or fallback if absent)
            let is_late = match post.is_late {
                Some(b) => b,
                None => {
                    if let Some(s) = post.late_in_seconds {
                        s > 0
                    } else if let Some(diff) = moment_diff_sec {
                        diff > 120
                    } else {
                        false
                    }
                }
            };

            let (late_duration, late_exact, late_seconds) = if is_late {
                let late_sec = post.late_in_seconds.filter(|s| *s > 0)
                    .or(moment_diff_sec)
                    .unwrap_or(0)
                    .max(0);

                if late_sec > 0 {
                    let hrs = late_sec / 3600;
                    let mins = (late_sec % 3600) / 60;
                    let secs = late_sec % 60;

                    let dur_str = if hrs > 0 {
                        format!("{}h late", hrs)
                    } else if mins > 0 {
                        format!("{}m late", mins)
                    } else {
                        format!("{}s late", secs)
                    };

                    let exact_str = if hrs > 0 && mins > 0 {
                        format!("{} hr {} min late", hrs, mins)
                    } else if hrs > 0 {
                        format!("{} hr late", hrs)
                    } else if mins > 0 && secs > 0 {
                        format!("{} min {} sec late", mins, secs)
                    } else if mins > 0 {
                        format!("{} min late", mins)
                    } else {
                        format!("{} sec late", secs)
                    };

                    (Some(dur_str), Some(exact_str), Some(late_sec))
                } else {
                    (Some("Late".to_string()), Some("Late (duration unknown)".to_string()), None)
                }
            } else {
                (None, None, None)
            };

            let debug_info = format!(
                "is_late: {:?} | raw_is_late: {:?} | late_sec: {:?} | notif: {:?} | taken: {}",
                is_late, post.is_late, late_seconds, post.notification_at, post.taken_at
            );

            ExplorerMemory {
                id: enhanced.as_ref()
                    .and_then(|v| v["events"][idx]["id"].as_str())
                    .map(|id| format!("morphe-{id}"))
                    .unwrap_or_else(|| format!("bereal-{idx}")),
                index: idx,
                taken_at: post.taken_at.clone(),
                filename_prefix: if parse_taken_at(&post.taken_at).is_some() { localized.filename_prefix } else { "unknown-date".into() },
                date_formatted,
                day_number,
                month_key,
                year,
                month,
                day,
                time_formatted,
                is_late,
                late_duration,
                late_exact,
                late_in_seconds: late_seconds,
                retake_counter,
                caption: post.caption.clone(),
                location: post.location.clone(),
                location_name,
                suburb,
                city,
                country,
                primary_path,
                secondary_path,
                bts_path,
                is_video,
                timezone: localized.iana_tz,
                width: post.primary.as_ref().and_then(|p| p.width),
                height: post.primary.as_ref().and_then(|p| p.height),
                raw_json: if enhanced.is_some() { None } else { Some(raw_json_str.clone()) },
                debug_info: Some(debug_info),
            }
        })
        .collect();

    let mut years_set = HashSet::new();
    let mut months_set = HashSet::new();
    let mut suburbs_set = HashSet::new();
    let mut cities_set = HashSet::new();
    let mut countries_set = HashSet::new();

    for m in &memories {
        years_set.insert(m.year);
        months_set.insert(m.month_key.clone());
        if let Some(sub) = &m.suburb {
            suburbs_set.insert(sub.clone());
        }
        if let Some(c) = &m.city {
            cities_set.insert(c.clone());
        }
        if let Some(ctry) = &m.country {
            countries_set.insert(ctry.clone());
        }
    }

    let mut unique_years: Vec<i32> = years_set.into_iter().collect();
    unique_years.sort();

    let mut unique_months: Vec<String> = months_set.into_iter().collect();
    unique_months.sort();

    let mut unique_suburbs: Vec<String> = suburbs_set.into_iter().collect();
    unique_suburbs.sort();

    let mut unique_cities: Vec<String> = cities_set.into_iter().collect();
    unique_cities.sort();

    let mut unique_countries: Vec<String> = countries_set.into_iter().collect();
    unique_countries.sort();

    let total_count = memories.len();

    let friends = if enhanced.is_none() {
        let path = parser::archive_metadata_file(&working_dir, "friends.json");
        let path = if path.is_file() { path } else {
            parser::find_posts_json(&working_dir).ok().and_then(|p| p.parent().map(|d| parser::archive_metadata_file(d, "friends.json"))).unwrap_or(path)
        };
        read_friends(&path)
    } else { vec![] };
    let base = enhanced.as_ref().and_then(|info| info["base"].as_str()).map(Path::new)
        .unwrap_or(&working_dir);
    let data = ExplorerData {
        own_comments: read_comments(base),
        own_realmojis: read_realmojis(base, media_index.as_ref()),
        friends,
        memories,
        total_count,
        unique_years,
        unique_months,
        unique_suburbs,
        unique_cities,
        unique_countries,
        user_name,
        user_fullname,
        profile_picture_data_url: profile_pic,
        enhanced,
        media_base_path: working_dir.to_string_lossy().to_string(),
    };

    if let Some(cache_file) = cache_file {
        // A separate temporary file prevents readers from observing a partial index.
        let temporary_file = cache_file.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| -> Result<()> {
            let mut writer = BufWriter::with_capacity(256 * 1024, File::create(&temporary_file)?);
            serde_json::to_writer(&mut writer, &data)?;
            writer.flush()?;
            drop(writer);
            fs::rename(&temporary_file, cache_file)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary_file);
        }
    }

    Ok(data)
}

fn interaction_export(base: &Path, name: &str, key: &str) -> serde_json::Value {
    let mut file = parser::archive_metadata_file(base, name);
    if !file.is_file() {
        if let Ok(posts) = parser::find_posts_json(base) {
            file = parser::archive_metadata_file(posts.parent().unwrap_or(base), name);
        }
    }
    let mut data = fs::read(&file).ok().and_then(|bytes| {
        serde_json::from_slice::<serde_json::Value>(
            bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)
        ).ok()
    }).unwrap_or_default();
    if data.is_object() { data = data[key].take(); }

    data
}

fn interaction_date(row: &serde_json::Value) -> Option<&str> {
    ["postedAt", "createdAt"].into_iter()
        .filter_map(|key| row[key].as_str())
        .find(|stamp| chrono::DateTime::parse_from_rfc3339(stamp).is_ok())
}

fn read_comments(base: &Path) -> Vec<serde_json::Value> {
    let data = interaction_export(base, "comments.json", "comments");
    data.as_array().into_iter().flatten().filter_map(|row| {
        let text = row["content"].as_str().or_else(|| row["text"].as_str())?;
        if text.trim().is_empty() { return None; }
        Some(serde_json::json!({
            "text": text, "postId": row["postId"].as_str(), "postedAt": interaction_date(row)
        }))
    }).collect()
}

fn read_realmojis(base: &Path, index: Option<&OnceLock<HashMap<String, PathBuf>>>) -> Vec<serde_json::Value> {
    let data = interaction_export(base, "realmojis.json", "realmojis");
    let fallback = OnceLock::new();
    let index = index.unwrap_or(&fallback);
    let root = base.canonicalize().ok();
    let mut linked = HashSet::new();
    let mut items = Vec::new();
    for row in data.as_array().into_iter().flatten() {
        let created = interaction_date(row);
        let path = row["media"]["path"].as_str().and_then(|raw| {
            let relative = raw.trim_start_matches('/').replace('\\', "/");
            if !Path::new(&relative).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
                return None;
            }
            let asset = crate::pipeline::types::MediaAsset { path: relative, ..Default::default() };
            let path = resolve_indexed_media_path(&asset, base, Some(index))?;
            (path.is_file() && path.canonicalize().ok()?.starts_with(root.as_ref()?)).then_some(path)
        });
        if let Some(path) = &path {
            linked.insert(path.clone());
        } else if created.is_none() {
            continue;
        }
        let emoji = row["emoji"].as_str().unwrap_or_else(|| {
            if row["isInstant"] == true { "\u{26a1}" } else { "" }
        });
        items.push(serde_json::json!({"emoji": emoji, "createdAt": created, "postId": row["postId"].as_str(), "path": path}));
    }

    // The export can include many more photos than the JSON activity history.
    // Preserve repeated uses above, but only add unlisted files once.
    let mut extra: Vec<_> = index.get_or_init(|| build_media_file_index(base)).values()
        .filter(|path| {
            path.parent().and_then(Path::file_name).and_then(|n| n.to_str())
                .is_some_and(|dir| dir.eq_ignore_ascii_case("realmoji"))
                && path.extension().and_then(|e| e.to_str()).is_some_and(|ext|
                    matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "webp" | "png"))
                && !linked.contains(*path) && !path.is_symlink()
        }).collect();
    extra.sort_unstable();
    items.extend(extra.into_iter().map(|path| serde_json::json!({
        "emoji": "", "createdAt": null, "path": path
    })));
    items
}

pub(super) fn read_friends(path: &Path) -> Vec<serde_json::Value> {
    let Ok(bytes) = fs::read(path) else { return vec![] };
    let Ok(mut data) = serde_json::from_slice::<serde_json::Value>(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes)) else { return vec![] };
    if data.is_object() { data = data["friends"].take(); }
    match data {
        serde_json::Value::Array(rows) => rows,
        _ => vec![],
    }
}

/// Helper: Scan directory recursively and build a map of lowercase filename -> absolute PathBuf
fn build_media_file_index(root: &Path) -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    collect_files_recursive(root, &mut map);
    map
}

fn collect_files_recursive(dir: &Path, map: &mut HashMap<String, PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_file() || (kind.is_symlink() && path.is_file()) {
                if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                    map.insert(fname.to_lowercase(), path.clone());
                }
            } else if kind.is_dir() {
                collect_files_recursive(&path, map);
            }
        }
    }
}

/// Helper: Resolve media path using fast O(1) filename index with fallbacks
fn resolve_indexed_media_path(
    asset: &crate::pipeline::types::MediaAsset,
    media_base: &Path,
    index: Option<&OnceLock<HashMap<String, PathBuf>>>,
) -> Option<PathBuf> {
    let Some(index) = index else {
        return parser::resolve_media_path(asset, media_base);
    };
    let raw = asset.path.trim_start_matches('/').replace('\\', "/");
    let candidate = media_base.join(&raw);
    if candidate.exists() {
        return Some(candidate);
    }

    if let Some(fname) = Path::new(&raw).file_name().and_then(|n| n.to_str()) {
        let fname_lower = fname.to_lowercase();
        let files = index.get_or_init(|| build_media_file_index(media_base));
        if let Some(indexed) = files.get(&fname_lower) {
            return Some(indexed.clone());
        }
    }

    // Standard fallback
    parser::resolve_media_path(asset, media_base)
}

/// Command: Export a single memory card to disk on demand (PIP, Side-by-Side, or single camera).
#[tauri::command]
pub async fn export_single_memory(
    _app: AppHandle,
    opts: ExportSinglePostOptions,
) -> Result<String, String> {
    export_single_memory_inner(opts)
        .map_err(|e| e.to_string())
}

fn export_single_memory_inner(opts: ExportSinglePostOptions) -> Result<String> {
    let out_dest = Path::new(&opts.output_path);
    if let Some(parent) = out_dest.parent() {
        fs::create_dir_all(parent)?;
    }

    let prim_path = Path::new(&opts.primary_path);
    if !prim_path.exists() {
        anyhow::bail!("Primary photo file does not exist: {}", opts.primary_path);
    }

    let dt = opts
        .taken_at
        .as_deref()
        .and_then(parse_taken_at)
        .unwrap_or_else(Utc::now);

    let location = if let (Some(latitude), Some(longitude)) = (opts.latitude, opts.longitude) {
        Some(Location {
            latitude,
            longitude,
        })
    } else {
        None
    };

    let is_video = prim_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let e = ext.to_lowercase();
            e == "mp4" || e == "mov" || e == "webm"
        })
        .unwrap_or(false);

    let corner = opts.pip_corner.unwrap_or_default();

    if is_video {
        match opts.export_type.as_str() {
            "primary_only" => {
                fs::copy(prim_path, out_dest)?;
                let _ = video_ops::set_video_metadata(out_dest, &dt);
            }
            "secondary_only" => {
                if let Some(sec_str) = &opts.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        fs::copy(sec_path, out_dest)?;
                        let _ = video_ops::set_video_metadata(out_dest, &dt);
                    } else {
                        anyhow::bail!("Secondary video not found: {}", sec_str);
                    }
                } else {
                    anyhow::bail!("No secondary video available for this memory.");
                }
            }
            "combined_sidebyside" => {
                if let Some(sec_str) = &opts.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        video_ops::combine_videos_side_by_side(prim_path, sec_path, out_dest)?;
                        let _ = video_ops::set_video_metadata(out_dest, &dt);
                    } else {
                        fs::copy(prim_path, out_dest)?;
                        let _ = video_ops::set_video_metadata(out_dest, &dt);
                    }
                } else {
                    fs::copy(prim_path, out_dest)?;
                    let _ = video_ops::set_video_metadata(out_dest, &dt);
                }
            }
            "bts_only" => {
                if let Some(bts_str) = &opts.bts_path {
                    let bts_path = Path::new(bts_str);
                    if bts_path.exists() {
                        fs::copy(bts_path, out_dest)?;
                    } else {
                        anyhow::bail!("BTS video file not found on disk: {}", bts_str);
                    }
                } else {
                    anyhow::bail!("No BTS video available for this memory.");
                }
            }
            _ => {
                // Default to PIP video
                if let Some(sec_str) = &opts.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        video_ops::combine_videos_pip(prim_path, sec_path, out_dest, corner, |_| {})?;
                        let _ = video_ops::set_video_metadata(out_dest, &dt);
                    } else {
                        fs::copy(prim_path, out_dest)?;
                        let _ = video_ops::set_video_metadata(out_dest, &dt);
                    }
                } else {
                    fs::copy(prim_path, out_dest)?;
                    let _ = video_ops::set_video_metadata(out_dest, &dt);
                }
            }
        }
        return Ok(out_dest.display().to_string());
    }

    let fmt = match opts.format.to_lowercase().as_str() {
        "webp" => OutputFormat::WebP,
        "png" => OutputFormat::Png,
        _ => OutputFormat::Jpeg,
    };

    if matches!(opts.export_type.as_str(), "combined_pip" | "combined_sidebyside" | "primary_only" | "secondary_only") {
        let image = image_ops::render_photo(prim_path, opts.secondary_path.as_deref().map(Path::new), &opts.export_type, opts.photo_edits, corner, None)?;
        image_ops::save_rgb_image(&image.to_rgb8(), out_dest, &fmt, opts.quality)?;
        if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
            exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref())?;
        }
        return Ok(out_dest.to_string_lossy().to_string());
    }

    match opts.export_type.as_str() {
        "primary_only" => {
            image_ops::convert_image(prim_path, out_dest, &fmt, opts.quality)?;
            if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
            }
        }
        "secondary_only" => {
            if let Some(sec_str) = &opts.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    image_ops::convert_image(sec_path, out_dest, &fmt, opts.quality)?;
                    if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                    }
                } else {
                    anyhow::bail!("Secondary photo not found: {}", sec_str);
                }
            } else {
                anyhow::bail!("No secondary photo available for this memory.");
            }
        }
        "combined_sidebyside" => {
            if let Some(sec_str) = &opts.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_side_by_side(prim_path, sec_path)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, out_dest, &fmt, opts.quality)?;
                    if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                    }
                } else {
                    image_ops::convert_image(prim_path, out_dest, &fmt, opts.quality)?;
                    if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                    }
                }
            }
        }
        "bts_only" => {
            if let Some(bts_str) = &opts.bts_path {
                let bts_path = Path::new(bts_str);
                if bts_path.exists() {
                    fs::copy(bts_path, out_dest)?;
                } else {
                    anyhow::bail!("BTS video file not found on disk: {}", bts_str);
                }
            } else {
                anyhow::bail!("No BTS video available for this memory.");
            }
        }
        "motion_photo" => {
            if let Some(sec_str) = &opts.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, out_dest, &OutputFormat::Jpeg, opts.quality)?;
                } else {
                    image_ops::convert_image(prim_path, out_dest, &OutputFormat::Jpeg, opts.quality)?;
                }
            } else {
                image_ops::convert_image(prim_path, out_dest, &OutputFormat::Jpeg, opts.quality)?;
            }

            if opts.embed_exif {
                let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
            }

            if let Some(bts_str) = &opts.bts_path {
                let bts_path = Path::new(bts_str);
                if bts_path.exists() {
                    let _ = motion_photo::create_motion_photo(out_dest, bts_path);
                }
            }
        }
        "apple_live_photo" | "live_photo" | "apple_live_photo_pvt" => {
            let parent_dir = out_dest.parent().unwrap_or(Path::new("."));
            let file_stem = out_dest.file_stem().and_then(|s| s.to_str()).unwrap_or("bereal_live_photo");
            let bts_path = opts.bts_path.as_deref().map(Path::new)
                .filter(|path| path.is_file())
                .ok_or_else(|| anyhow::anyhow!("Apple Live Photo export requires a BTS video clip."))?;
            let temp_composite = parent_dir.join(format!(".{}_{}.jpg", file_stem, uuid::Uuid::new_v4()));
            if let Some(sec_str) = &opts.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, &temp_composite, &OutputFormat::Jpeg, opts.quality)?;
                } else {
                    image_ops::convert_image(prim_path, &temp_composite, &OutputFormat::Jpeg, opts.quality)?;
                }
            } else {
                image_ops::convert_image(prim_path, &temp_composite, &OutputFormat::Jpeg, opts.quality)?;
            }

            let result = if opts.export_type == "apple_live_photo_pvt" {
                crate::pipeline::live_photo::create_apple_live_photo_package(
                    &temp_composite,
                    bts_path,
                    out_dest,
                    &dt,
                    location.as_ref(),
                    opts.caption.as_deref(),
                    opts.fallback_timezone.as_deref(),
                ).map(|package| package.display().to_string())
            } else {
                crate::pipeline::live_photo::create_apple_live_photo_pair(
                        &temp_composite,
                        bts_path,
                        crate::pipeline::live_photo::PairOutput { directory: parent_dir, base_name: file_stem },
                        &dt,
                        location.as_ref(),
                        opts.caption.as_deref(),
                        opts.fallback_timezone.as_deref(),
                ).map(|(jpg, mov)| format!("{} + {}", jpg.display(), mov.display()))
            };
            let _ = std::fs::remove_file(&temp_composite);
            return result;
        }
        _ => {
            if let Some(sec_str) = &opts.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, out_dest, &fmt, opts.quality)?;
                    if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                    }
                } else {
                    image_ops::convert_image(prim_path, out_dest, &fmt, opts.quality)?;
                    if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                    }
                }
            } else {
                image_ops::convert_image(prim_path, out_dest, &fmt, opts.quality)?;
                if opts.embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                    let _ = exif_writer::write_metadata_full(out_dest, &dt, location.as_ref(), opts.caption.as_deref(), None, true, opts.fallback_timezone.as_deref());
                }
            }
        }
    }

    Ok(out_dest.to_string_lossy().to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportItem {
    #[serde(default)]
    pub photo_edits: PhotoEdits,
    pub id: String,
    pub primary_path: String,
    pub secondary_path: Option<String>,
    pub bts_path: Option<String>,
    pub taken_at: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub caption: Option<String>,
    pub timezone_override: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportOptions {
    #[serde(default)]
    pub naming: crate::pipeline::naming::Naming,
    pub items: Vec<BatchExportItem>,
    pub output_dir: String,
    pub export_type: String, // "combined_pip", "combined_sidebyside", "primary_only", "secondary_only", "bts_only", "motion_photo", "apple_live_photo"
    #[serde(default)]
    pub export_types: Vec<String>,
    pub format: String,      // "Jpeg", "WebP", "Png"
    pub quality: u8,
    pub embed_exif: bool,
    pub fallback_timezone: Option<String>,
    pub pip_corner: Option<PipCorner>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchZipExportOptions {
    #[serde(default)]
    pub naming: crate::pipeline::naming::Naming,
    pub items: Vec<BatchExportItem>,
    pub output_zip_path: String,
    pub export_type: String,
    #[serde(default)]
    pub export_types: Vec<String>,
    pub format: String,
    pub quality: u8,
    pub embed_exif: bool,
    pub fallback_timezone: Option<String>,
    pub pip_corner: Option<PipCorner>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportResult {
    #[serde(default)]
    pub unchanged: usize,
    pub cancelled: bool,
    pub total_requested: usize,
    pub success_count: usize,
    pub error_count: usize,
    pub exported_paths: Vec<String>,
    pub errors: Vec<String>,
}

fn get_unique_filepath(target_dir: &Path, base_stem: &str, ext: &str) -> PathBuf {
    for counter in 0.. {
        let stem = if counter == 0 { base_stem.to_owned() } else { format!("{base_stem}_{counter}") };
        let candidate = target_dir.join(format!("{stem}.{ext}"));
        if !candidate.exists() && (ext != "jpg" || !candidate.with_extension("mov").exists()) {
            return candidate;
        }
    }
    unreachable!()
}

#[derive(Clone, Copy)]
struct BatchRenderOptions<'a> {
    naming: &'a crate::pipeline::naming::Naming,
    format: &'a str,
    quality: u8,
    embed_exif: bool,
    fallback_timezone: Option<&'a str>,
    corner: PipCorner,
}

fn export_batch_item(
    item: &BatchExportItem,
    target_dir: &Path,
    export_type: &str,
    options: BatchRenderOptions<'_>,
) -> Result<Vec<PathBuf>> {
    let BatchRenderOptions {
        naming, format: format_str, quality, embed_exif, fallback_timezone: default_fallback_tz, corner,
    } = options;
    let prim_path = Path::new(&item.primary_path);
    if !prim_path.exists() {
        anyhow::bail!("Primary photo file does not exist: {}", item.primary_path);
    }

    let capture = item.taken_at.as_deref().and_then(parse_taken_at);
    let raw_dt = capture.unwrap_or_else(Utc::now);

    let location = if let (Some(lat), Some(lon)) = (item.latitude, item.longitude) {
        Some(Location { latitude: lat, longitude: lon })
    } else {
        None
    };

    let fb_tz = item.timezone_override.as_deref().or(default_fallback_tz);
    let localized = timezone::localize_post_time_with_fallback(&raw_dt, location.as_ref(), true, fb_tz);
    let kind = if matches!(export_type, "motion_photo" | "apple_live_photo" | "apple_live_photo_pvt")
        && !item.secondary_path.as_deref().is_some_and(|path| Path::new(path).exists()) {
        "primary_only"
    } else { export_type };
    let date_prefix = if capture.is_some() { localized.filename_prefix.as_str() } else { "unknown-date" };

    let is_video = prim_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let e = ext.to_lowercase();
            e == "mp4" || e == "mov" || e == "webm"
        })
        .unwrap_or(false);

    let fmt = match format_str.to_lowercase().as_str() {
        "webp" => OutputFormat::WebP,
        "png" => OutputFormat::Png,
        _ => OutputFormat::Jpeg,
    };
    let ext = fmt.extension();

    // Same-second captures (including missing dates) must not claim the same stem
    // while Rayon is still rendering the first image.
    static LOCKS: [std::sync::Mutex<()>; 256] = [const { std::sync::Mutex::new(()) }; 256];
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    naming.stem(date_prefix, kind, false).hash(&mut hash);
    let _guard = LOCKS[hash.finish() as usize % LOCKS.len()].lock().unwrap_or_else(|e| e.into_inner());

    let mut out_paths = Vec::new();

    if is_video {
        let base_stem = naming.stem(date_prefix, kind, false);
        let out_dest = get_unique_filepath(target_dir, &base_stem, "mp4");

        match export_type {
            "primary_only" => {
                fs::copy(prim_path, &out_dest)?;
                let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
            }
            "secondary_only" => {
                if let Some(sec_str) = &item.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        fs::copy(sec_path, &out_dest)?;
                        let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                    } else {
                        anyhow::bail!("Secondary video not found: {}", sec_str);
                    }
                } else {
                    anyhow::bail!("No secondary video available.");
                }
            }
            "bts_only" => {
                if let Some(bts_str) = &item.bts_path {
                    let bts_path = Path::new(bts_str);
                    if bts_path.exists() {
                        fs::copy(bts_path, &out_dest)?;
                    } else {
                        anyhow::bail!("BTS video not found: {}", bts_str);
                    }
                } else {
                    anyhow::bail!("No BTS video available.");
                }
            }
            "combined_sidebyside" => {
                if let Some(sec_str) = &item.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        video_ops::combine_videos_side_by_side(prim_path, sec_path, &out_dest)?;
                        let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                    } else {
                        fs::copy(prim_path, &out_dest)?;
                        let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                    }
                } else {
                    fs::copy(prim_path, &out_dest)?;
                    let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                }
            }
            _ => {
                if let Some(sec_str) = &item.secondary_path {
                    let sec_path = Path::new(sec_str);
                    if sec_path.exists() {
                        video_ops::combine_videos_pip(prim_path, sec_path, &out_dest, corner, |_| {})?;
                        let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                    } else {
                        fs::copy(prim_path, &out_dest)?;
                        let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                    }
                } else {
                    fs::copy(prim_path, &out_dest)?;
                    let _ = video_ops::set_video_metadata(&out_dest, &raw_dt);
                }
            }
        }
        out_paths.push(out_dest);
        return Ok(out_paths);
    }

    if matches!(export_type, "combined_pip" | "combined_sidebyside" | "primary_only" | "secondary_only") {
        let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), ext);
        let image = image_ops::render_photo(prim_path, item.secondary_path.as_deref().map(Path::new), export_type, item.photo_edits, corner, None)?;
        image_ops::save_rgb_image(&image.to_rgb8(), &out_dest, &fmt, quality)?;
        if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
            exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz)?;
        }
        return Ok(vec![out_dest]);
    }

    match export_type {
        "primary_only" => {
            let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), ext);
            image_ops::convert_image(prim_path, &out_dest, &fmt, quality)?;
            if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
            }
            out_paths.push(out_dest);
        }
        "secondary_only" => {
            if let Some(sec_str) = &item.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), ext);
                    image_ops::convert_image(sec_path, &out_dest, &fmt, quality)?;
                    if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                    }
                    out_paths.push(out_dest);
                } else {
                    anyhow::bail!("Secondary photo not found: {}", sec_str);
                }
            } else {
                anyhow::bail!("No secondary photo available.");
            }
        }
        "bts_only" => {
            if let Some(bts_str) = &item.bts_path {
                let bts_path = Path::new(bts_str);
                if bts_path.exists() {
                    let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), "mp4");
                    fs::copy(bts_path, &out_dest)?;
                    out_paths.push(out_dest);
                } else {
                    anyhow::bail!("BTS video file not found: {}", bts_str);
                }
            } else {
                anyhow::bail!("No BTS video available.");
            }
        }
        "combined_sidebyside" => {
            let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), ext);
            if let Some(sec_str) = &item.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_side_by_side(prim_path, sec_path)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, &out_dest, &fmt, quality)?;
                    if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                    }
                } else {
                    image_ops::convert_image(prim_path, &out_dest, &fmt, quality)?;
                    if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                    }
                }
            } else {
                image_ops::convert_image(prim_path, &out_dest, &fmt, quality)?;
                if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                    let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                }
            }
            out_paths.push(out_dest);
        }
        "motion_photo" => {
            let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), "jpg");
            if let Some(sec_str) = &item.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, &out_dest, &OutputFormat::Jpeg, quality)?;
                } else {
                    image_ops::convert_image(prim_path, &out_dest, &OutputFormat::Jpeg, quality)?;
                }
            } else {
                image_ops::convert_image(prim_path, &out_dest, &OutputFormat::Jpeg, quality)?;
            }

            if embed_exif {
                let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
            }

            if let Some(bts_str) = &item.bts_path {
                let bts_path = Path::new(bts_str);
                if bts_path.exists() {
                    let _ = motion_photo::create_motion_photo(&out_dest, bts_path);
                }
            }
            out_paths.push(out_dest);
        }
        "apple_live_photo" | "live_photo" | "apple_live_photo_pvt" => {
            let bts_path = item.bts_path.as_deref().map(Path::new)
                .filter(|path| path.is_file())
                .ok_or_else(|| anyhow::anyhow!("Apple Live Photo requires a BTS video clip."))?;
            let temp_composite = target_dir.join(format!(".live_temp_{}.jpg", uuid::Uuid::new_v4()));
            if let Some(sec_str) = &item.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, &temp_composite, &OutputFormat::Jpeg, quality)?;
                } else {
                    image_ops::convert_image(prim_path, &temp_composite, &OutputFormat::Jpeg, quality)?;
                }
            } else {
                image_ops::convert_image(prim_path, &temp_composite, &OutputFormat::Jpeg, quality)?;
            }

            let base_name = naming.stem(date_prefix, kind, false);
            let result = if export_type == "apple_live_photo_pvt" {
                let destination = get_unique_filepath(target_dir, &base_name, "pvt");
                crate::pipeline::live_photo::create_apple_live_photo_package(
                    &temp_composite, bts_path, &destination, &raw_dt,
                    location.as_ref(), item.caption.as_deref(), fb_tz,
                ).map(|package| vec![package])
            } else {
                let destination = get_unique_filepath(target_dir, &base_name, "jpg");
                let stem = destination.file_stem().and_then(|s| s.to_str()).unwrap_or(&base_name);
                crate::pipeline::live_photo::create_apple_live_photo_pair(
                    &temp_composite, bts_path,
                    crate::pipeline::live_photo::PairOutput { directory: target_dir, base_name: stem }, &raw_dt,
                    location.as_ref(), item.caption.as_deref(), fb_tz,
                ).map(|(jpg, mov)| vec![jpg, mov])
            };
            let _ = fs::remove_file(&temp_composite);
            out_paths.extend(result?);
        }
        _ => {
            // Default: PIP combined
            let out_dest = get_unique_filepath(target_dir, &naming.stem(date_prefix, kind, false), ext);
            if let Some(sec_str) = &item.secondary_path {
                let sec_path = Path::new(sec_str);
                if sec_path.exists() {
                    let combined = image_ops::combine_pip(prim_path, sec_path, corner)?;
                    let rgb = combined.to_rgb8();
                    image_ops::save_rgb_image(&rgb, &out_dest, &fmt, quality)?;
                    if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                    }
                } else {
                    image_ops::convert_image(prim_path, &out_dest, &fmt, quality)?;
                    if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                        let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                    }
                }
            } else {
                image_ops::convert_image(prim_path, &out_dest, &fmt, quality)?;
                if embed_exif && matches!(fmt, OutputFormat::Jpeg) {
                    let _ = exif_writer::write_metadata_full(&out_dest, &raw_dt, location.as_ref(), item.caption.as_deref(), None, true, fb_tz);
                }
            }
            out_paths.push(out_dest);
        }
    }

    Ok(out_paths)
}

fn supports_batch_composition(item: &BatchExportItem, composition: &str) -> bool {
    if item.primary_path.is_empty() {
        return false;
    }
    match composition {
        "combined_pip" | "combined_sidebyside" | "secondary_only" => item.secondary_path.is_some(),
        "bts_only" => item.bts_path.is_some(),
        "motion_photo" | "apple_live_photo" | "apple_live_photo_pvt" => {
            item.bts_path.is_some() && !matches!(
                Path::new(&item.primary_path).extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref(),
                Some("mp4" | "mov" | "webm")
            )
        }
        "primary_only" => true,
        _ => false,
    }
}

struct BatchExportObserver {
    abort: Arc<AtomicBool>,
    progress: Option<Channel<Option<usize>>>,
    completed: AtomicUsize,
}

impl BatchExportObserver {
    fn cancelled(&self) -> bool {
        self.abort.load(Ordering::Acquire)
    }

    fn report(&self, completed: Option<usize>) {
        if let Some(progress) = &self.progress {
            let _ = progress.send(completed);
        }
    }
}

fn export_batch_compositions(
    items: &[BatchExportItem],
    output: &Path,
    primary_type: &str,
    export_types: &[String],
    options: BatchRenderOptions<'_>,
    observer: Option<&BatchExportObserver>,
) -> BatchExportResult {
    let mut selected = Vec::new();
    for composition in export_types {
        if !selected.contains(&composition.as_str()) {
            selected.push(composition.as_str());
        }
    }
    // Finish each composition before starting the next one. Live Photo pairs and
    // packages can share a name stem, and every export goes to the same destination.
    let mut result = BatchExportResult {
        unchanged: 0,
        cancelled: false,
        total_requested: 0,
        success_count: 0,
        error_count: 0,
        exported_paths: Vec::new(),
        errors: Vec::new(),
    };
    let legacy = selected.is_empty();
    if legacy {
        selected.push(primary_type);
    }
    for composition in selected {
        let eligible: Vec<_> = items.iter()
            .filter(|item| legacy || supports_batch_composition(item, composition))
            .collect();
        result.total_requested += eligible.len();
        let outcomes: Vec<_> = eligible.par_iter().filter_map(|item| {
            if observer.is_some_and(BatchExportObserver::cancelled) {
                return None;
            }
            let outcome = export_batch_item(
                item, output, composition, options,
            ).map_err(|error| format!("Export error for item {} ({}): {}", item.id, composition, error));
            if let Some(observer) = observer {
                observer.report(Some(observer.completed.fetch_add(1, Ordering::Relaxed) + 1));
            }
            Some(outcome)
        }).collect();

        for outcome in outcomes {
            match outcome {
                Ok(paths) => {
                    result.success_count += 1;
                    result.exported_paths.extend(paths.into_iter().map(|path| path.to_string_lossy().into_owned()));
                }
                Err(error) => {
                    result.error_count += 1;
                    result.errors.push(error);
                }
            }
        }
    }
    result.cancelled = observer.is_some_and(BatchExportObserver::cancelled);
    result
}

async fn run_batch_export(
    state: AppState,
    export_id: Option<String>,
    progress: Option<Channel<Option<usize>>>,
    export: impl FnOnce(&BatchExportObserver, &AppState, Option<&str>) -> Result<BatchExportResult, String> + Send + 'static,
) -> Result<BatchExportResult, String> {
    let observer = BatchExportObserver {
        abort: export_id.as_ref().map(|id| state.register_job(id)).unwrap_or_default(),
        progress,
        completed: AtomicUsize::new(0),
    };
    let worker_state = state.clone();
    let worker_id = export_id.clone();
    let result = tauri::async_runtime::spawn_blocking(move || export(&observer, &worker_state, worker_id.as_deref()))
        .await;
    if let Some(id) = export_id {
        state.finish_job(&id);
    }
    result.map_err(|error| error.to_string())?
}

fn batch_receipt(app: &AppHandle, items: &[BatchExportItem], settings: &impl Serialize, observer: &BatchExportObserver)
    -> Option<crate::export_output::Receipt> {
    let sources = items.iter().flat_map(|item| [Some(&item.primary_path), item.secondary_path.as_ref(), item.bts_path.as_ref()])
        .flatten().map(PathBuf::from);
    crate::export_output::Receipt::for_inputs(app,(settings, exif_writer::detect_exiftool()),sources,|| observer.cancelled())
}

fn previous_batch(cache: &Option<crate::export_output::Receipt>, observer: &BatchExportObserver) -> Option<BatchExportResult> {
    let mut previous = cache.as_ref()?.verified::<BatchExportResult>(|| observer.cancelled())?;
    previous.unchanged = previous.success_count;
    Some(previous)
}

fn remember_batch(cache: Option<crate::export_output::Receipt>, result: &BatchExportResult) {
    if let Some(cache) = cache.filter(|_| !result.cancelled && result.error_count == 0 && result.success_count > 0) {
        let _ = cache.save(result, result.exported_paths.iter().map(PathBuf::from));
    }
}

#[tauri::command]
pub async fn export_selected_memories(
    opts: BatchExportOptions,
    app: AppHandle,
    state: State<'_, AppState>,
    export_id: Option<String>,
    progress: Channel<Option<usize>>,
) -> Result<BatchExportResult, String> {
    run_batch_export(state.inner().clone(), export_id, Some(progress), move |observer, state, id| {
        let cache = batch_receipt(&app, &opts.items, &opts, observer);
        if let Some(previous) = previous_batch(&cache, observer) { return Ok(previous); }
        let out_dir = Path::new(&opts.output_dir);
        let output = crate::job_output::JobOutput::new(out_dir, true).map_err(|e| e.to_string())?;
        fs::create_dir_all(&output.path).map_err(|e| e.to_string())?;
        let mut result = export_batch_compositions(
            &opts.items, &output.path, &opts.export_type, &opts.export_types,
            BatchRenderOptions {
                naming: &opts.naming,
                format: &opts.format, quality: opts.quality, embed_exif: opts.embed_exif,
                fallback_timezone: opts.fallback_timezone.as_deref(), corner: opts.pip_corner.unwrap_or_default(),
            },
            Some(observer),
        );
        result.cancelled |= id.and_then(|id| state.seal_job(id)).is_some();
        if result.success_count > 0 {
            // Failed conversions may have left incomplete files. Publish only completed items.
            let complete: HashSet<_> = result.exported_paths.iter().map(PathBuf::from).collect();
            for entry in fs::read_dir(&output.path).map_err(|e| e.to_string())? {
                let path = entry.map_err(|e| e.to_string())?.path();
                if !complete.contains(&path) {
                    if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.map_err(|e| e.to_string())?;
                }
            }
            let saved = output.publish(|prompt| prompt.ask(&app)).map_err(|e| format!("{e:#}"))?;
            result.unchanged = saved.unchanged;
            result.exported_paths = result.exported_paths.iter().filter_map(|p| saved.paths.get(Path::new(p)))
                .map(|path| path.to_string_lossy().into_owned()).collect();
        }
        remember_batch(cache, &result);
        Ok(result)
    }).await
}

#[tauri::command]
pub async fn export_selected_memories_zip(
    opts: BatchZipExportOptions,
    app: AppHandle,
    state: State<'_, AppState>,
    export_id: Option<String>,
    progress: Channel<Option<usize>>,
) -> Result<BatchExportResult, String> {
    run_batch_export(state.inner().clone(), export_id, Some(progress), move |observer, state, id| {
        let cache = batch_receipt(&app, &opts.items, &opts, observer);
        if let Some(previous) = previous_batch(&cache, observer) { return Ok(previous); }
        let result = export_selected_memories_zip_inner(opts, observer, state, id, &app)?;
        remember_batch(cache, &result);
        Ok(result)
    }).await
}

fn export_selected_memories_zip_inner(
    opts: BatchZipExportOptions,
    observer: &BatchExportObserver,
    state: &AppState,
    id: Option<&str>,
    app: &AppHandle,
) -> Result<BatchExportResult, String> {
    let output = crate::job_output::JobOutput::new(Path::new(&opts.output_zip_path), false)
        .map_err(|error| format!("{error:#}"))?;
    let temp_dir = output.directory.join(format!("media-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
    let mut result = export_batch_compositions(
        &opts.items, &temp_dir, &opts.export_type, &opts.export_types,
        BatchRenderOptions {
            naming: &opts.naming,
            format: &opts.format, quality: opts.quality, embed_exif: opts.embed_exif,
            fallback_timezone: opts.fallback_timezone.as_deref(), corner: opts.pip_corner.unwrap_or_default(),
        },
        Some(observer),
    );
    observer.report(None);
    let archive = (|| -> Result<()> {
        if observer.cancelled() || result.success_count == 0 {
            return Ok(());
        }
        let mut writer = zip::ZipWriter::new(File::create(&output.path)?);
        let options = zip::write::SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .compression_method(zip::CompressionMethod::Deflated);
        for path in &result.exported_paths {
            for entry in walkdir::WalkDir::new(path).sort_by_file_name() {
                let entry = entry?;
                if !entry.file_type().is_file() {
                    continue;
                }
                let name = entry.path().strip_prefix(&temp_dir)?.to_string_lossy().replace('\\', "/");
                writer.start_file(name, options)?;
                let mut source = File::open(entry.path())?;
                let mut buffer = [0; 64 * 1024];
                loop {
                    if observer.cancelled() {
                        return Ok(());
                    }
                    let count = source.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    writer.write_all(&buffer[..count])?;
                }
            }
        }
        writer.finish()?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    result.cancelled |= id.and_then(|id| state.seal_job(id)).is_some() || observer.cancelled();
    if result.cancelled || result.success_count == 0 {
        result.success_count = 0;
        result.exported_paths.clear();
        return Ok(result);
    }
    archive.map_err(|error| error.to_string())?;
    let zip_path = output.path.clone();
    let saved = output.publish(|prompt| prompt.ask(app)).map_err(|error| format!("{error:#}"))?;
    if saved.unchanged > 0 { result.unchanged = result.success_count; }
    result.exported_paths = vec![saved.paths[&zip_path].to_string_lossy().into_owned()];
    Ok(result)
}

/// Helper: Parse BeRealPost vector with raw JSON strings from a JSON file path
fn parse_posts_from_path(path: &Path) -> Result<Vec<(BeRealPost, String)>> {
    parse_post_bytes(&fs::read(path)?)
}

fn parse_post_bytes(bytes: &[u8]) -> Result<Vec<(BeRealPost, String)>> {
    let root_val: serde_json::Value = serde_json::from_slice(bytes)?;

    let raw_posts: Vec<serde_json::Value> = match root_val {
        serde_json::Value::Array(arr) => arr,
        serde_json::Value::Object(mut map) => {
            if let Some(serde_json::Value::Array(arr)) = map.remove("posts").or_else(|| map.remove("memories")).or_else(|| map.remove("data")) {
                arr
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    };

    let mut posts = Vec::with_capacity(raw_posts.len());
    for val in raw_posts {
        let raw_str = serde_json::to_string(&val).unwrap_or_default();
        if let Ok(mut p) = BeRealPost::deserialize(&val) {
            if p.taken_at.is_empty() {
                if let Some(ref d) = p.date {
                    p.taken_at = d.clone();
                }
            }
            // Check direct raw field fallbacks if serde left something as None
            if p.is_late.is_none() {
                if let Some(val_late) = val.get("isLate")
                    .or_else(|| val.get("is_late"))
                    .or_else(|| val.get("late"))
                    .or_else(|| val.get("wasLate"))
                    .or_else(|| val.get("isLatePost"))
                {
                    if let Some(b) = val_late.as_bool() {
                        p.is_late = Some(b);
                    } else if let Some(i) = val_late.as_i64() {
                        p.is_late = Some(i != 0);
                    } else if let Some(s) = val_late.as_str() {
                        p.is_late = Some(s.eq_ignore_ascii_case("true") || s == "1");
                    }
                }
            }

            if p.late_in_seconds.is_none() {
                if let Some(val_sec) = val.get("lateInSeconds")
                    .or_else(|| val.get("late_in_seconds"))
                    .or_else(|| val.get("secondsLate"))
                    .or_else(|| val.get("lateSeconds"))
                    .or_else(|| val.get("lateTime"))
                {
                    if let Some(i) = val_sec.as_i64() {
                        p.late_in_seconds = Some(i);
                    } else if let Some(s) = val_sec.as_str() {
                        p.late_in_seconds = s.trim().parse::<i64>().ok();
                    }
                }
            }

            if p.notification_at.is_none() {
                if let Some(val_notif) = val.get("notificationAt")
                    .or_else(|| val.get("momentAt"))
                    .or_else(|| val.get("notification_at"))
                    .or_else(|| val.get("berealMoment"))
                    .or_else(|| val.get("notificationDate"))
                {
                    if let Some(s) = val_notif.as_str() {
                        p.notification_at = Some(s.to_string());
                    }
                }
            }

            posts.push((p, raw_str));
        }
    }
    Ok(posts)
}

pub(super) fn cache_key(data: impl std::hash::Hash) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher;
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod explorer_cache_tests {
    #[test]
    fn own_realmojis_resolve_nested_media() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("nested"))?;
        fs::write(root.join("nested").join("self.jpg"), b"photo")?;
        fs::write(root.join("RealMojis.json"), r#"[
            {"createdAt":"2023-02-10T09:45:52.971Z","emoji":"x","media":{"path":"Photos/self.jpg","mediaType":"image"}},
            {"createdAt":"2023-02-11T09:45:52Z","media":{"path":"../self.jpg","mediaType":"image"}},
            {}
        ]"#)?;
        let items = read_realmojis(root, None);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["path"], serde_json::json!(root.join("nested").join("self.jpg")));
        assert!(items[1]["path"].is_null());
        Ok(())
    }

    #[test]
    fn realmoji_history_and_unlisted_images() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let photos = root.join("Photos").join("realmoji");
        fs::create_dir_all(&photos)?;
        for name in ["instant.webp", "extra.jpg", "ignore.txt"] {
            fs::write(photos.join(name), b"sample")?;
        }
        fs::write(root.join("realmojis.json"), r#"[
            {"postedAt":"2025-01-11T18:51:28.257Z","isInstant":true,"media":{"path":"Photos/user/realmoji/instant.webp","mediaType":"image"}},
            {"postedAt":"2025-01-12T18:51:28Z","emoji":"x","media":{"path":"Photos/user/realmoji/instant.webp"}}
        ]"#)?;
        let items = read_realmojis(root, None);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["createdAt"], "2025-01-11T18:51:28.257Z");
        assert_eq!(items[0]["path"], serde_json::json!(photos.join("instant.webp")));
        assert_eq!(items[1]["path"], items[0]["path"]);
        assert_eq!(items[2]["path"], serde_json::json!(photos.join("extra.jpg")));
        assert!(items[2]["createdAt"].is_null());
        Ok(())
    }

    #[test]
    fn owner_comments_preserve_undated_content() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("Comments.json"), r#"[
            {"postId":"abc","content":"hello"},
            {"content":"second","postedAt":"2025-10-02T15:00:00Z"},
            {"content":""}
        ]"#)?;
        let entries = read_comments(dir.path());
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["text"], "hello");
        assert_eq!(entries[0]["postId"], "abc");
        assert!(entries[0]["postedAt"].is_null());
        assert_eq!(entries[1]["postedAt"], "2025-10-02T15:00:00Z");
        Ok(())
    }

    #[test]
    fn optional_friends_file() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("friends.json");
        assert!(super::read_friends(&path).is_empty());
        std::fs::write(&path, b"invalid")?;
        assert!(super::read_friends(&path).is_empty());
        std::fs::write(&path, r#"{"friends":[{"friendUsername":"friend"}]}"#)?;
        assert_eq!(super::read_friends(&path)[0]["friendUsername"], "friend");
        Ok(())
    }

    use super::*;

    #[test]
    fn direct_media_paths_skip_the_fallback_walk() -> Result<()> {
        let root = tempfile::tempdir()?;
        let photos = root.path().join("Photos");
        fs::create_dir(&photos)?;
        let file = photos.join("photo.jpg");
        fs::write(&file, b"photo")?;
        let index = OnceLock::new();
        let mut asset: crate::pipeline::types::MediaAsset = serde_json::from_str(
            r#"{"path":"Photos/photo.jpg","mediaType":"image"}"#,
        )?;
        assert_eq!(resolve_indexed_media_path(&asset, root.path(), Some(&index)), Some(file.clone()));
        assert!(index.get().is_none());
        asset.path = "other/PHOTO.JPG".into();
        assert_eq!(resolve_indexed_media_path(&asset, root.path(), Some(&index)), Some(file));
        assert!(index.get().is_some());
        Ok(())
    }

    #[test]
    fn explorer_preserves_zero_and_missing_retakes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("posts.json"), br#"[
          {"takenAt":"2026-09-01T12:00:00Z","primary":{"path":"one.jpg","mediaType":"image"},"retakeCounter":0},
          {"takenAt":"2026-09-02T12:00:00Z","primary":{"path":"two.jpg","mediaType":"image"}},
          {"takenAt":"2026-09-03T12:00:00Z","primary":{"path":"three.jpg","mediaType":"image"},"retakeCounter":4}
        ]"#)?;
        let data = load_explorer_memories_inner(dir.path(), &dir.path().join("cache"), None, None)?;
        let mut counts: Vec<_> = data.memories.iter().map(|m| (m.day, m.retake_counter)).collect();
        counts.sort_unstable();
        assert_eq!(counts, [(1, Some(0)), (2, None), (3, Some(4))]);
        Ok(())
    }

    fn write_archive(path: &Path, caption: &str, media: &[u8]) -> Result<()> {
        use zip::write::SimpleFileOptions;

        let mut archive = zip::ZipWriter::new(File::create(path)?);
        archive.start_file("user.json", SimpleFileOptions::default())?;
        archive.write_all(br#"{"username":"tester"}"#)?;
        archive.start_file("memories.json", SimpleFileOptions::default())?;
        serde_json::to_writer(&mut archive, &serde_json::json!({
            "memories": [{
                "id": "first",
                "takenAt": "2026-09-21T12:00:00Z",
                "caption": caption,
                "primary": { "path": "Photos/first.jpg", "mediaType": "image" }
            }]
        }))?;
        archive.start_file("Photos/first.jpg", SimpleFileOptions::default())?;
        archive.write_all(media)?;
        archive.finish()?;
        Ok(())
    }

    #[test]
    fn explorer_reuses_zip_index_without_late_or_location_metadata_and_refreshes_replaced_zip() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("bereal-explorer-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir)?;
        let result = (|| -> Result<()> {
            let zip_path = dir.join("archive.zip");
            let cache_dir = dir.join("cache");
            write_archive(&zip_path, "original", b"first")?;

            let initial = load_explorer_memories_inner(&zip_path, &cache_dir, None, None)?;
            assert_eq!(initial.total_count, 1);
            assert_eq!(initial.user_name.as_deref(), Some("tester"));
            assert_eq!(initial.memories[0].caption.as_deref(), Some("original"));
            assert!(!initial.memories[0].is_late);
            let extracted = PathBuf::from(&initial.media_base_path);

            // Remove a source manifest to prove a reopen uses the computed index.
            fs::remove_file(extracted.join("memories.json"))?;
            let reopened = load_explorer_memories_inner(&zip_path, &cache_dir, None, None)?;
            assert_eq!(reopened.total_count, 1);
            assert_eq!(reopened.media_base_path, initial.media_base_path);

            write_archive(&zip_path, "replacement", b"new camera file")?;
            let replaced = load_explorer_memories_inner(&zip_path, &cache_dir, None, None)?;
            assert_eq!(replaced.memories[0].caption.as_deref(), Some("replacement"));
            assert_ne!(replaced.media_base_path, initial.media_base_path);
            let media = replaced.memories[0].primary_path.as_ref().expect("indexed photo");
            assert_eq!(fs::read(media)?, b"new camera file");
            Ok(())
        })();
        let _ = fs::remove_dir_all(dir);
        result
    }
}

#[cfg(test)]
mod photo_export_tests {
    use super::*;
    use crate::pipeline::photo_edits::PhotoFrame;

    #[test]
    fn composition_names_keep_pairs_together() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let naming = crate::pipeline::naming::Naming::default();
        for kind in ["combined_pip", "motion_photo", "apple_live_photo", "apple_live_photo_pvt"] {
            assert_eq!(naming.stem("t", kind, false), "t_combined");
        }
        fs::write(dir.path().join("t_combined.mov"), [])?;
        fs::write(dir.path().join("t_combined_1.jpg"), [])?;
        assert_eq!(get_unique_filepath(dir.path(), "t_combined", "jpg"), dir.path().join("t_combined_2.jpg"));
        Ok(())
    }

    #[test]
    fn batch_exports_each_selected_composition_for_eligible_memories() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("bereal_multi_export_{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir)?;
        let result = (|| -> Result<()> {
            let primary = dir.join("primary.png");
            let secondary = dir.join("secondary.png");
            image::RgbImage::new(108, 144).save(&primary)?;
            image::RgbImage::new(32, 44).save(&secondary)?;
            let items: Vec<BatchExportItem> = serde_json::from_value(serde_json::json!([
                { "id": "pair", "primaryPath": primary, "secondaryPath": secondary, "takenAt": "2024-08-25T12:00:00Z" },
                { "id": "single", "primaryPath": primary, "takenAt": "2024-08-26T12:00:00Z" }
            ]))?;
            let selected = ["primary_only", "combined_pip"].map(str::to_string);
            let result = export_batch_compositions(
                &items, &dir, "primary_only", &selected, BatchRenderOptions { naming: &Default::default(), format: "Png", quality: 95, embed_exif: false, fallback_timezone: Some("UTC"), corner: PipCorner::TopLeft },
                None,);
            assert_eq!(result.total_requested, 3);
            assert_eq!(result.success_count, 3);
            assert_eq!(result.error_count, 0);
            assert_eq!(result.exported_paths.iter().filter(|path| path.ends_with("_combined.png")).count(), 1);
            assert_eq!(result.exported_paths.iter().filter(|path| path.ends_with("_primary.png")).count(), 2);
            assert!(result.exported_paths.iter().all(|path| Path::new(path).is_file()));
            Ok(())
        })();
        let _ = fs::remove_dir_all(dir);
        result
    }

    #[test]
    fn individual_and_batch_exports_use_the_same_camera_edits_and_layout() {
        let dir = std::env::temp_dir().join(format!("bereal_photo_export_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let primary = dir.join("primary.png"); let secondary = dir.join("secondary.png");
        let p = image::RgbImage::from_fn(108, 144, |x, y| image::Rgb([x as u8, y as u8, 0]));
        let s = image::RgbImage::from_fn(32, 44, |x, y| image::Rgb([0, x as u8, y as u8]));
        p.save(&primary).unwrap(); s.save(&secondary).unwrap();
        let edits = PhotoEdits { primary_rotation: 90, secondary_rotation: 180, pip_corner: Some(PipCorner::BottomRight), frame: PhotoFrame::Landscape, ..Default::default() };
        for kind in ["combined_pip", "combined_sidebyside", "primary_only", "secondary_only"] {
            let out = dir.join(format!("single-{kind}.png"));
            let opts: ExportSinglePostOptions = serde_json::from_value(serde_json::json!({
                "memoryIndex": 0, "primaryPath": primary, "secondaryPath": secondary,
                "outputPath": out, "exportType": kind, "format": "Png", "quality": 95,
                "embedExif": false, "takenAt": "2024-08-25T12:00:00Z", "photoEdits": edits
            })).unwrap();
            export_single_memory_inner(opts).unwrap();
            let item: BatchExportItem = serde_json::from_value(serde_json::json!({
                "id": "stable-media-id", "primaryPath": primary, "secondaryPath": secondary,
                "takenAt": "2024-08-25T12:00:00Z", "photoEdits": edits
            })).unwrap();
            let outputs = export_batch_item(&item, &dir, kind, BatchRenderOptions { naming: &Default::default(), format: "Png", quality: 95, embed_exif: false, fallback_timezone: Some("UTC"), corner: PipCorner::TopLeft }).unwrap();
            let expected = image_ops::render_photo(&primary, Some(&secondary), kind, edits, PipCorner::TopLeft, None).unwrap().to_rgb8();
            assert_eq!(image::open(out).unwrap().to_rgb8(), expected, "individual {kind}");
            assert_eq!(image::open(&outputs[0]).unwrap().to_rgb8(), expected, "batch/ZIP item {kind}");
        }
        // Source pixels were never overwritten by rotation or composition.
        assert_eq!(image::open(primary).unwrap().to_rgb8(), p);
        assert_eq!(image::open(secondary).unwrap().to_rgb8(), s);
        fs::remove_dir_all(dir).unwrap();
    }
}
