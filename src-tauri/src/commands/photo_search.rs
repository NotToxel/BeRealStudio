mod hybrid;
use anyhow::{ensure, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, RwLock,
    },
    time::Duration,
};
use tauri::{ipc::Channel, AppHandle, Manager};

use crate::photo_search::{
    self, Embedding, Palette, PhotoCache, PhotoFile, TextEncoder, VisionEncoder,
    GPU_MODEL_FILE, MODEL_FILES, MODEL_VERSION,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMemory {
    id: String,
    primary_path: Option<PathBuf>,
    secondary_path: Option<PathBuf>,
    #[serde(default)]
    metadata: serde_json::Value,
}

#[derive(Clone, Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum SearchProgress {
    MetadataReady,
    Downloading {
        completed: u64,
        total: u64,
    },
    #[serde(rename_all = "camelCase")]
    Indexing {
        cached: usize,
        uncached_done: usize,
        uncached_total: usize,
        fresh_batches: usize,
        completed: usize,
        total: usize,
        indexed: usize,
        device: Option<&'static str>,
    },
}

#[derive(Serialize)]
pub struct IndexSummary {
    suggestions: Vec<hybrid::SuggestionSeed>,
    indexed: usize,
    skipped: usize,
    canceled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    downloaded: u64,
    total: u64,
    saved_index: bool,
    completed_index: bool,
    base_ready: bool,
}

struct IndexedMemory {
    id: String,
    views: [Option<usize>; 2],
}

#[derive(Default)]
struct ArchiveIndex {
    database: PathBuf,
    views: Vec<Embedding>,
    palettes: Vec<Palette>,
    memories: Vec<IndexedMemory>,
}

struct IndexJob {
    id: String,
    canceled: AtomicBool,
}

static ACTIVE_JOB: Mutex<Option<Arc<IndexJob>>> = Mutex::new(None);
static READY_INDEX: Mutex<Option<(String, Arc<RwLock<ArchiveIndex>>)>> = Mutex::new(None);
static VERIFIED_MODELS: Mutex<Option<(PathBuf, bool)>> = Mutex::new(None);
static WARM_GPU: Mutex<Option<VisionEncoder>> = Mutex::new(None);
static TEXT_SEARCH: Mutex<TextSearch> = Mutex::new(TextSearch {
    encoder: None,
    recent: VecDeque::new(),
});

struct RunningJob;

impl Drop for RunningJob {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE_JOB.lock() {
            *active = None;
        }
    }
}

fn search_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join("photo-search").join(MODEL_VERSION))
        .map_err(|error| error.to_string())
}

fn cache_path(dir: &Path, archive_key: &str) -> PathBuf {
    let key = format!("{:x}", Sha256::digest(archive_key.as_bytes()));
    dir.join("archive-index").join(key).with_extension("bin")
}

fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |file| file.len())
}

fn base_models_present(dir: &Path) -> bool {
    MODEL_FILES.iter().all(|file| length(&dir.join(file.name)) == file.bytes)
}

#[tauri::command]
pub async fn photo_search_status(
    app: AppHandle,
    archive_key: String,
) -> Result<SetupStatus, String> {
    let dir = search_dir(&app)?;
    let index = cache_path(&dir, &archive_key);
    let gpu = photo_search::gpu_supported();
    let files = MODEL_FILES.iter().chain(gpu.then_some(&GPU_MODEL_FILE));
    let downloaded = files
        .clone()
        .map(|file| {
            if length(&dir.join(file.name)) == file.bytes {
                file.bytes
            } else {
                length(&dir.join(format!("{}.part", file.name))).min(file.bytes.saturating_sub(1))
            }
        })
        .sum();
    Ok(SetupStatus {
        downloaded,
        total: files.map(|file| file.bytes).sum(),
        base_ready: base_models_present(&dir),
        saved_index: length(&index) > 0,
        completed_index: index.with_extension("ready").is_file(),
    })
}

async fn install_until_cancelled(
    dir: &Path,
    progress: &Channel<SearchProgress>,
    job: &IndexJob,
    gpu: bool,
) -> Result<()> {
    tokio::select! {
        result = install_models(dir, progress, job, gpu) => result,
        _ = async {
            while !job.canceled.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        } => Ok(()),
    }
}

async fn install_models(
    dir: &Path,
    progress: &Channel<SearchProgress>,
    job: &IndexJob,
    gpu: bool,
) -> Result<()> {
    let files = MODEL_FILES.iter().chain(gpu.then_some(&GPU_MODEL_FILE));
    let valid_in_process = VERIFIED_MODELS.lock().ok().is_some_and(|verified| {
        verified
            .as_ref()
            .is_some_and(|(path, has_gpu)| path == dir && (!gpu || *has_gpu))
    });
    if valid_in_process
        && files
            .clone()
            .all(|file| length(&dir.join(file.name)) == file.bytes)
    {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(1800))
        .read_timeout(Duration::from_secs(15))
        .build()?;
    let total = files.clone().map(|file| file.bytes).sum();
    let mut completed = 0;
    for file in files {
        if job.canceled.load(Ordering::Relaxed) {
            return Ok(());
        }
        let destination = dir.join(file.name);
        let valid = tauri::async_runtime::spawn_blocking({
            let destination = destination.clone();
            move || file.verify(&destination).is_ok()
        })
        .await?;
        if !valid {
            let part = dir.join(format!("{}.part", file.name));
            let mut offset = length(&part);
            if offset != file.bytes {
                if offset > file.bytes {
                    offset = 0;
                }
                let _ = progress.send(SearchProgress::Downloading {
                    completed: completed + offset,
                    total,
                });
                let mut response = if offset > 0 {
                    client
                        .get(file.url())
                        .header(reqwest::header::RANGE, format!("bytes={offset}-"))
                        .send()
                        .await?
                } else {
                    client.get(file.url()).send().await?
                };
                if offset > 0 {
                    let expected = format!("bytes {offset}-{}/{}", file.bytes - 1, file.bytes);
                    let can_resume = response.status() == reqwest::StatusCode::PARTIAL_CONTENT
                        && response
                            .headers()
                            .get(reqwest::header::CONTENT_RANGE)
                            .and_then(|value| value.to_str().ok())
                            == Some(expected.as_str());
                    if !can_resume {
                        offset = 0;
                        if response.status() != reqwest::StatusCode::OK {
                            response = client.get(file.url()).send().await?;
                        }
                    }
                }
                let mut response = response.error_for_status()?;
                let mut output = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .append(offset > 0)
                    .truncate(offset == 0)
                    .open(&part)?;
                let mut reported = offset;
                while !job.canceled.load(Ordering::Relaxed) {
                    let Some(chunk) = response.chunk().await? else {
                        break;
                    };
                    offset += chunk.len() as u64;
                    ensure!(
                        offset <= file.bytes,
                        "Model download exceeded its expected size"
                    );
                    output.write_all(&chunk)?;
                    if offset - reported >= 512 * 1024 {
                        let _ = progress.send(SearchProgress::Downloading {
                            completed: completed + offset,
                            total,
                        });
                        reported = offset;
                    }
                }
            }
            if job.canceled.load(Ordering::Relaxed) {
                return Ok(());
            }
            if offset < file.bytes {
                anyhow::bail!("The model download was interrupted. Resume to continue.");
            }
            let verified = tauri::async_runtime::spawn_blocking({
                let part = part.clone();
                move || file.verify(&part)
            })
            .await?;
            if let Err(error) = verified {
                let _ = fs::remove_file(&part);
                return Err(error);
            }
            fs::rename(&part, destination)?;
            let _ = progress.send(SearchProgress::Downloading {
                completed: completed + file.bytes,
                total,
            });
        }
        completed += file.bytes;
    }
    if let Ok(mut verified) = VERIFIED_MODELS.lock() {
        *verified = Some((dir.to_path_buf(), gpu));
    }
    Ok(())
}

#[tauri::command]
pub fn cancel_photo_search_index(id: String) {
    if let Ok(active) = ACTIVE_JOB.lock() {
        if let Some(job) = active.as_ref().filter(|job| job.id == id) {
            job.canceled.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
pub async fn prepare_photo_search(
    app: AppHandle,
    id: String,
    archive_key: String,
    memories: Vec<SearchMemory>,
    on_progress: Channel<SearchProgress>,
    allow_gpu_download: Option<bool>,
) -> Result<IndexSummary, String> {
    let dir = search_dir(&app)?;
    let job = Arc::new(IndexJob {
        id,
        canceled: AtomicBool::new(false),
    });
    {
        let mut active = ACTIVE_JOB.lock().map_err(|e| e.to_string())?;
        if active.is_some() {
            return Err("Photo indexing is still finishing. Try again in a moment.".into());
        }
        *active = Some(job.clone());
    }
    let guard = RunningJob;
    // Publish a usable SQL/FTS index before any optional model traffic.
    let cache = cache_path(&dir, &archive_key);
    let database = super::morphe::index(Path::new(&archive_key))
        .map(|file| file.with_file_name("search.sqlite"))
        .unwrap_or_else(|| cache.with_extension("sqlite"));
    let (memories, database) = tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        hybrid::rebuild(&database, &memories)?;
        Ok((memories, database))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let index = Arc::new(RwLock::new(ArchiveIndex {
        database,
        ..Default::default()
    }));
    *READY_INDEX.lock().map_err(|e| e.to_string())? = Some((job.id.clone(), index.clone()));
    let _ = on_progress.send(SearchProgress::MetadataReady);
    let mut gpu = photo_search::gpu_supported()
        && (allow_gpu_download.unwrap_or(true) || dir.join(GPU_MODEL_FILE.name).is_file());
    let mut installed = install_until_cancelled(&dir, &on_progress, &job, gpu).await;
    // CPU and GPU share the base files. Retrying those after a network
    // failure would double the wait. Only fall back for the optional weights.
    if gpu && installed.is_err() && !job.canceled.load(Ordering::Relaxed) && base_models_present(&dir) {
        log::warn!("GPU model setup failed; trying the CPU model");
        gpu = false;
        installed = install_until_cancelled(&dir, &on_progress, &job, false).await;
    }
    if job.canceled.load(Ordering::Relaxed) {
        return Ok(IndexSummary {
            suggestions: vec![],
            indexed: 0,
            skipped: 0,
            canceled: true,
        });
    }
    installed.map_err(|e| if e.is::<reqwest::Error>() {
        "Model download interrupted. Check your connection and retry to resume.".to_string()
    } else { format!("Model setup failed: {e:#}") })?;

    // Warm the text encoder while vision indexing gets the first memories ready.
    let text_dir = dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut text) = TEXT_SEARCH.lock() {
            let _ = text.encoder(&text_dir);
        }
    });
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        (|| -> Result<IndexSummary> {
            let mut summary = build_index(&dir, &cache, memories, &on_progress, &job, &index, gpu)?;
            if !summary.canceled {
                let data = index
                    .read()
                    .map_err(|_| anyhow::anyhow!("Index unavailable"))?;
                summary.suggestions = hybrid::suggestions(&data, &dir)?;
            }
            Ok(summary)
        })()
        .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn still_photo(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    !["mp4", "mov", "webm", "m4v"]
        .iter()
        .any(|video| extension.eq_ignore_ascii_case(video))
}

fn build_index(
    dir: &Path,
    cache_file: &Path,
    memories: Vec<SearchMemory>,
    progress: &Channel<SearchProgress>,
    job: &IndexJob,
    index: &RwLock<ArchiveIndex>,
    gpu: bool,
) -> Result<IndexSummary> {
    const BATCH: usize = 16;
    let total = memories.len();
    let mut completed = 0;
    let mut indexed = 0;
    let mut cached = 0;
    let mut fresh_batches = 0;
    let mut uncached_done = 0;
    let _ = progress.send(SearchProgress::Indexing {
        completed,
        total,
        indexed,
        cached,
        uncached_done,
        uncached_total: 0,
        fresh_batches,
        device: None,
    });
    fs::create_dir_all(cache_file.parent().expect("archive cache directory"))?;
    let ready_marker = cache_file.with_extension("ready");
    if let Err(error) = fs::remove_file(&ready_marker) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error.into());
        }
    }
    let mut cache = PhotoCache::open(cache_file, dir.join("index"))?;
    // Count unique camera files independently of the memory progress bar.
    let mut planned = HashMap::new();
    let mut uncached_total = 0;
    for memory in &memories {
        if job.canceled.load(Ordering::Relaxed) {
            break;
        }
        for path in [&memory.primary_path, &memory.secondary_path]
            .into_iter()
            .flatten()
        {
            if !still_photo(path) || planned.contains_key(path) {
                continue;
            }
            if let Some(file) = PhotoFile::open(path.clone()) {
                let hit = cache.reuse(&file)?;
                uncached_total += usize::from(hit.is_none());
                planned.insert(path.clone(), (file, hit.map(Box::new)));
            }
        }
    }
    let _ = progress.send(SearchProgress::Indexing {
        completed,
        total,
        indexed,
        cached,
        uncached_done,
        uncached_total,
        fresh_batches,
        device: None,
    });
    let mut known: HashMap<PathBuf, Option<usize>> = HashMap::new();
    let mut vision = if gpu {
        WARM_GPU.lock().ok().and_then(|mut session| session.take())
    } else {
        None
    };
    let workers =
        std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).clamp(1, 4));
    let decode = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    std::thread::scope(|scope| -> Result<()> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let producer = scope.spawn(move || -> Result<()> {
            let mut memories = memories.into_iter();
            loop {
                let mut group = Vec::new();
                let mut fresh = Vec::new();
                let mut photos = Vec::new();
                while photos.len() < BATCH && group.len() < 128 {
                    if job.canceled.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let Some(memory) = memories.next() else {
                        break;
                    };
                    for path in [&memory.primary_path, &memory.secondary_path]
                        .into_iter()
                        .flatten()
                    {
                        let Some((file, hit)) = planned.remove(path) else {
                            continue;
                        };
                        if let Some(features) = hit {
                            fresh.push((path.clone(), *features));
                        } else {
                            photos.push((path.clone(), file));
                        }
                    }
                    group.push(memory);
                }
                if group.is_empty() {
                    break;
                }
                let decoded: Vec<_> =
                    decode.install(|| photos.par_iter().map(|(_, file)| file.prepare()).collect());
                if tx.send((group, fresh, photos, decoded)).is_err() {
                    break;
                }
            }
            Ok(())
        });
        for (group, mut fresh, photos, decoded) in &rx {
            if job.canceled.load(Ordering::Relaxed) {
                break;
            }
            cached += fresh.len();
            uncached_done += photos.len();
            fresh_batches += usize::from(!photos.is_empty());
            let inputs: Vec<_> = decoded.iter().flatten().collect();
            if !inputs.is_empty() {
                if vision.is_none() {
                    vision = Some(VisionEncoder::load(dir, gpu)?);
                }
                let output = vision
                    .as_mut()
                    .expect("vision encoder loaded")
                    .encode(&inputs)?;
                for (((path, file), _), features) in photos
                    .iter()
                    .zip(&decoded)
                    .filter(|(_, input)| input.is_some())
                    .zip(output)
                {
                    if file.unchanged() {
                        cache.append(file, &features)?;
                        fresh.push(((*path).clone(), features));
                    }
                }
            }
            cache.checkpoint()?;
            if job.canceled.load(Ordering::Relaxed) {
                break;
            }
            completed += group.len();
            {
                let mut data = index
                    .write()
                    .map_err(|_| anyhow::anyhow!("Photo index unavailable"))?;
                for (path, features) in fresh {
                    known.insert(path, Some(data.views.len()));
                    data.views.push(features.embedding);
                    data.palettes.push(features.colors);
                }
                for memory in group {
                    let views = [memory.primary_path, memory.secondary_path]
                        .map(|path| path.and_then(|path| known.get(&path).copied().flatten()));
                    if views == [None, None] {
                        continue;
                    }
                    data.memories.push(IndexedMemory {
                        id: memory.id,
                        views,
                    });
                }
                indexed = data.memories.len();
            }
            let _ = progress.send(SearchProgress::Indexing {
                completed,
                total,
                indexed,
                cached,
                uncached_done,
                uncached_total,
                fresh_batches,
                device: vision.as_ref().map(VisionEncoder::device),
            });
        }
        drop(rx);
        producer
            .join()
            .map_err(|_| anyhow::anyhow!("Photo decoding thread failed"))?
    })?;
    let canceled = job.canceled.load(Ordering::Relaxed);
    if !canceled {
        fs::write(ready_marker, [])?;
    }
    if vision
        .as_ref()
        .is_some_and(|encoder| encoder.device() == "gpu")
    {
        if let Ok(mut warm) = WARM_GPU.lock() {
            *warm = vision;
        }
    }
    Ok(IndexSummary {
        suggestions: vec![],
        indexed,
        skipped: completed - indexed,
        canceled,
    })
}

struct TextSearch {
    encoder: Option<TextEncoder>,
    recent: VecDeque<(String, Embedding)>,
}

impl TextSearch {
    fn encoder(&mut self, dir: &Path) -> Result<&mut TextEncoder> {
        if self.encoder.is_none() {
            self.encoder = Some(TextEncoder::load(dir)?);
        }
        Ok(self.encoder.as_mut().expect("text encoder loaded"))
    }

    fn embed(&mut self, dir: &Path, query: &str) -> Result<Embedding> {
        if let Some(position) = self.recent.iter().position(|(phrase, _)| phrase == query) {
            let entry = self.recent.remove(position).expect("cached text embedding");
            let embedding = entry.1;
            self.recent.push_back(entry);
            return Ok(embedding);
        }
        let embedding = self.encoder(dir)?.encode(query)?;
        if self.recent.len() == 32 {
            self.recent.pop_front();
        }
        self.recent.push_back((query.to_string(), embedding));
        Ok(embedding)
    }
}

#[tauri::command]
pub async fn search_photo_content(
    app: AppHandle,
    id: String,
    query: String,
    filters: Option<serde_json::Value>,
) -> Result<Vec<String>, String> {
    let query = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if query.chars().count() > 240 {
        return Err("Use 240 characters or fewer to describe the photo.".into());
    }

    let dir = search_dir(&app)?;
    let index = READY_INDEX
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .filter(|(key, _)| *key == id)
        .map(|(_, index)| index.clone())
        .ok_or_else(|| "Prepare photo search for this archive first.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = || -> Result<Vec<String>> {
            let database = index
                .read()
                .map_err(|_| anyhow::anyhow!("Index unavailable"))?
                .database
                .clone();
            let filters = filters.unwrap_or_default();
            let camera: Option<usize> = match filters["camera"].as_str() {
                Some("primary") => Some(0),
                Some("secondary") => Some(1),
                _ => None,
            };
            let (candidates, exact) = hybrid::select(&database, &filters, &query)?;
            let metadata_only = index.read()
                .map_err(|_| anyhow::anyhow!("Photo index unavailable"))?
                .views.is_empty();
            if metadata_only || query.is_empty() || query.starts_with('@') || candidates.is_empty() {
                if let Some(slot) = camera {
                    let data = index.read().map_err(|_| anyhow::anyhow!("Photo index unavailable"))?;
                    let present: std::collections::HashSet<_> = data.memories.iter()
                        .filter(|memory| memory.views[slot].is_some())
                        .map(|memory| &memory.id)
                        .collect();
                    return Ok(exact.into_iter().filter(|id| present.contains(id)).collect());
                }
                return Ok(exact);
            }
            let signal = if let Some(color) = photo_search::color_query(&query) {
                SearchSignal::Color(color)
            } else {
                let mut text = TEXT_SEARCH
                    .lock()
                    .map_err(|_| anyhow::anyhow!("Text encoder unavailable"))?;
                SearchSignal::Text(Box::new(text.embed(&dir, &query)?))
            };
            let data = index
                .read()
                .map_err(|_| anyhow::anyhow!("Photo index unavailable"))?;
            let visual = rank_filtered(&data, &signal, Some(&candidates), camera);
            // Captions and comments describe the post, not an individual camera.
            Ok(if camera.is_some() {
                visual
            } else {
                hybrid::fuse(exact, visual)
            })
        };
        result().map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

enum SearchSignal {
    Color(usize),
    Text(Box<Embedding>),
}

#[cfg(test)]
fn rank(index: &ArchiveIndex, signal: &SearchSignal) -> Vec<String> {
    rank_filtered(index, signal, None, None)
}

fn rank_filtered(
    index: &ArchiveIndex,
    signal: &SearchSignal,
    candidates: Option<&std::collections::HashSet<String>>,
    camera: Option<usize>,
) -> Vec<String> {
    let mut scores = Vec::new();
    for memory in &index.memories {
        let views = match camera {
            Some(slot) => &memory.views[slot..=slot],
            None => &memory.views[..],
        };
        let score = views
            .iter()
            .flatten()
            .map(|&view| match signal {
                SearchSignal::Color(color) => index.palettes[view][*color],
                SearchSignal::Text(text) => photo_search::dot(&index.views[view], text),
            })
            .fold(f32::NEG_INFINITY, f32::max);
        if score.is_finite() {
            scores.push((&memory.id, score));
        }
    }
    // Calibrate against the whole camera selection. A date or place filter
    // must not promote a weak match just because stronger photos are hidden.
    let cutoff = match signal {
        SearchSignal::Color(_) => 0.12,
        SearchSignal::Text(_) => visual_cutoff(&scores),
    };
    scores.retain(|(id, score)| {
        *score >= cutoff && candidates.is_none_or(|ids| ids.contains(*id))
    });
    // Stable sorting preserves archive order for equally strong matches.
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores.into_iter().map(|(id, _)| id.clone()).collect()
}

fn visual_cutoff(scores: &[(&String, f32)]) -> f32 {
    // CLIP cosines are not probabilities. Even unrelated photos can cluster
    // above 0.20. Require a strong absolute score close to the best match.
    let best = scores.iter().map(|s| s.1).fold(0.0, f32::max);
    // Small collections have fewer chances for a high-scoring example.
    // Keep a tight window around the leader without requiring a large-library peak.
    if scores.len() < 100 {
        return 0.22_f32.max(best - 0.020);
    }
    let minimum = 0.245_f32.max(best - 0.030);
    // Reject the background for high-baseline phrases. Bound this adjustment
    // so a common subject (e.g. screens) can still return multiple matches.
    let n = scores.len() as f32;
    let mean = scores.iter().map(|s| s.1).sum::<f32>() / n;
    let variance = scores.iter().map(|s| (s.1 - mean).powi(2)).sum::<f32>() / n;
    minimum.max((mean + 3.0 * variance.sqrt()).min(0.270))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_search_rejects_the_background_even_with_a_narrow_filter() {
        let mut index = ArchiveIndex::default();
        let mut query = [0.; photo_search::DIMENSIONS];
        query[0] = 1.;
        for i in 0..200 {
            let mut view = query;
            view[0] = match i {
                0 => 0.290,
                1 => 0.282,
                2 => 0.261,
                _ if i % 2 == 0 => 0.230,
                _ => 0.255,
            };
            index.views.push(view);
            index.memories.push(IndexedMemory {
                id: i.to_string(),
                views: [Some(i), None],
            });
        }
        let signal = SearchSignal::Text(Box::new(query));
        assert_eq!(rank(&index, &signal), ["0", "1"]);
        let subset = ["2".to_owned()].into_iter().collect();
        assert!(rank_filtered(&index, &signal, Some(&subset), None).is_empty());
        index.memories.truncate(3);
        index.views[2][0] = 0.255;
        assert_eq!(rank(&index, &signal), ["0", "1"]);
        index.memories.drain(..2);
        index.views[2][0] = 0.210;
        assert!(rank(&index, &signal).is_empty());
    }

    #[test]
    fn camera_excludes_the_other_view_and_missing_photos() {
        let mut index = ArchiveIndex::default();
        let mut vector = [0.; photo_search::DIMENSIONS];
        vector[0] = 1.;
        index.views = vec![vector, [-1.; photo_search::DIMENSIONS]];
        index.memories.push(IndexedMemory {
            id: "a".into(),
            views: [Some(1), Some(0)],
        });
        let signal = SearchSignal::Text(Box::new(vector));
        assert_eq!(rank(&index, &signal), ["a"]);
        assert!(rank_filtered(&index, &signal, None, Some(0)).is_empty());
        assert_eq!(rank_filtered(&index, &signal, None, Some(1)), ["a"]);
        let mut blue = Palette::default();
        blue[photo_search::color_query("blue").unwrap()] = 1.;
        index.palettes = vec![blue, Palette::default()];
        let color = SearchSignal::Color(photo_search::color_query("blue").unwrap());
        assert_eq!(rank_filtered(&index, &color, None, Some(1)), ["a"]);
        assert!(rank_filtered(&index, &color, None, Some(0)).is_empty());
        index.memories[0].views[1] = None;
        assert!(rank_filtered(&index, &signal, None, Some(1)).is_empty());
    }

    #[test]
    #[ignore = "requires the pinned CLIP weights and orientation test photos"]
    fn pinned_model_search_ranks_both_views_and_reuses_the_archive_cache() -> Result<()> {
        let model_dir = PathBuf::from(std::env::var("BEREAL_CLIP_TEST_MODELS")?);
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let scratch = tempfile::tempdir()?;
        let journal = cache_path(scratch.path(), "fixture");
        let memories = || {
            [
                ("portrait", "portrait.jpg", None),
                ("desk", "portrait.jpg", Some("desk.jpg")),
                ("city", "scene.jpg", None),
            ]
            .into_iter()
            .map(|(id, primary, secondary)| SearchMemory {
                id: id.into(),
                metadata: Default::default(),
                primary_path: Some(fixtures.join(primary)),
                secondary_path: secondary.map(|path| fixtures.join(path)),
            })
            .collect()
        };
        let job = IndexJob {
            id: "fixture".into(),
            canceled: AtomicBool::new(false),
        };
        let progress = Channel::new(|_| Ok(()));
        let index = RwLock::new(ArchiveIndex::default());
        assert_eq!(
            build_index(
                &model_dir,
                &journal,
                memories(),
                &progress,
                &job,
                &index,
                false
            )?
            .indexed,
            3
        );
        let mut text = TextEncoder::load(&model_dir)?;
        let screen = SearchSignal::Text(Box::new(text.encode("computer screen")?));
        let river = SearchSignal::Text(Box::new(text.encode("buildings along a river")?));
        let cold = index.into_inner().unwrap();
        assert_eq!(
            cold.views.len(),
            3,
            "the shared portrait should be indexed once"
        );
        assert_eq!(rank(&cold, &screen)[0], "desk");
        assert_eq!(rank(&cold, &river)[0], "city");

        // Reopen with a deliberately missing model directory. An interrupted
        // trailing record may be discarded, but all three views must survive.
        let original_size = fs::metadata(&journal)?.len();
        OpenOptions::new()
            .append(true)
            .open(&journal)?
            .write_all(b"partial")?;
        let warm = RwLock::new(ArchiveIndex::default());
        assert_eq!(
            build_index(
                scratch.path(),
                &journal,
                memories(),
                &progress,
                &job,
                &warm,
                false
            )?
            .indexed,
            3
        );
        assert_eq!(fs::metadata(&journal)?.len(), original_size);
        assert_eq!(
            rank(&warm.into_inner().unwrap(), &screen),
            rank(&cold, &screen)
        );
        Ok(())
    }

    #[cfg(any(windows, target_os = "macos", all(target_os = "linux", feature = "linux-cuda")))]
    #[test]
    #[ignore = "requires the pinned FP16 model, test photos and a working accelerator"]
    fn accelerator_ranks_the_same_fixture_as_cpu() -> Result<()> {
        let model_dir = PathBuf::from(std::env::var("BEREAL_CLIP_TEST_MODELS")?);
        GPU_MODEL_FILE.verify(&model_dir.join(GPU_MODEL_FILE.name))?;
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/orientation-test");
        let photos = ["desk.jpg", "portrait.jpg", "scene.jpg"].map(|file| {
            photo_search::PreparedPhoto::open(&fixtures.join(file)).expect("test photo")
        });
        let mut encoder = VisionEncoder::load(&model_dir, true)?;
        let vectors = encoder.encode(&photos.iter().collect::<Vec<_>>())?;
        assert_eq!(encoder.device(), "gpu");
        let mut text = TextEncoder::load(&model_dir)?;
        for (phrase, expected) in [("computer screen", 0), ("buildings along a river", 2)] {
            let query = text.encode(phrase)?;
            let best = vectors
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    photo_search::dot(&a.embedding, &query)
                        .total_cmp(&photo_search::dot(&b.embedding, &query))
                })
                .map(|(index, _)| index);
            assert_eq!(best, Some(expected), "{phrase}");
        }
        Ok(())
    }
}
