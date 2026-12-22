//! Experimental libraries. Original files remain owned by the source directories.
use crate::commands::sqlite::open_sqlite;
use crate::pipeline::{
    parser,
    types::{BeRealPost, MediaAsset},
};
use anyhow::{ensure, Context, Result};
use rayon::prelude::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        OnceLock,
    },
};
use tauri::{AppHandle, Manager};
use tauri_plugin_store::StoreExt;

const DB: &str = "library.sqlite";
const KEY: &str = "experimentalMorpheImport";
static ROOT: OnceLock<PathBuf> = OnceLock::new();
static ON: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
fn hash(s: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(s.as_ref()))
}
pub fn setup(app: &AppHandle) -> Result<()> {
    let _ = ROOT.set(app.path().app_data_dir()?.join("enhanced"));
    ON.store(
        app.store("settings.json")?
            .get(KEY)
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        SeqCst,
    );
    Ok(())
}
fn enabled() -> Result<()> {
    ensure!(
        ON.load(SeqCst),
        "Enable experimental import in Settings first."
    );
    Ok(())
}
fn root() -> Result<&'static PathBuf> {
    ROOT.get().context("Library storage unavailable")
}
fn check(dir: &Path) -> Result<()> {
    enabled()?;
    check_location(dir)
}
fn check_location(dir: &Path) -> Result<()> {
    ensure!(
        dir.parent() == Some(root()?)
            && dir
                .file_name()
                .and_then(|v| v.to_str())
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())),
        "Invalid library"
    );
    Ok(())
}
#[tauri::command]
pub fn morphe_setting(app: AppHandle, value: Option<bool>) -> Result<bool, String> {
    if let Some(v) = value {
        let store = app.store("settings.json").map_err(|e| e.to_string())?;
        store.set(KEY, json!(v));
        store.save().map_err(|e| e.to_string())?;
        ON.store(v, SeqCst);
        if !v {
            GENERATION.fetch_add(1, SeqCst);
        }
    }
    Ok(ON.load(SeqCst))
}
pub fn index(dir: &Path) -> Option<PathBuf> {
    let file = dir.join(DB);
    if ROOT.get().is_some_and(|r| dir.parent() == Some(r)) && file.is_file() {
        Some(file)
    } else {
        None
    }
}
fn open(dir: &Path) -> Result<Connection> {
    check(dir)?;
    Ok(open_sqlite(dir.join(DB), false)?)
}
fn meta(db: &Connection) -> Result<V> {
    Ok(serde_json::from_str(&db.query_row(
        "SELECT data FROM info",
        [],
        |r| r.get::<_, String>(0),
    )?)?)
}
pub fn read_posts(file: &Path) -> std::io::Result<String> {
    if file.file_name() != Some(DB.as_ref()) {
        return fs::read_to_string(file);
    }
    let load = || -> Result<String> {
        let db = open(file.parent().context("Missing library")?)?;
        let mut q = db.prepare("SELECT post FROM records ORDER BY rowid")?;
        let rows = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(format!("[{}]", rows.join(",")))
    };
    load().map_err(std::io::Error::other)
}
fn instant(s: &str) -> Result<i64> {
    Ok(chrono::DateTime::parse_from_rfc3339(s)?.timestamp_millis())
}
fn field<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty())
        .with_context(|| format!("Missing {k}"))
}
fn name(p: &str) -> &str {
    p.split('?')
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("")
}
fn owner(url: &str) -> Option<&str> {
    url.split_once("Photos/")?
        .1
        .split_once('/')
        .map(|x| x.0)
        .filter(|s| !s.is_empty())
}
fn local_file(root: &Path, f: &str) -> Result<PathBuf> {
    ensure!(
        !f.contains(['/', '\\', ':']) && !matches!(f, "." | ".." | ""),
        "Unsafe media filename"
    );
    let p = root.join(f);
    if p.exists() {
        ensure!(
            p.is_file() && p.canonicalize()?.starts_with(root.canonicalize()?),
            "Media outside backup"
        );
    }
    Ok(p)
}
fn sidecar(dir: &Path, x: &V) -> Result<BeRealPost> {
    field(x, "id")?;
    ensure!(
        x["isMain"].is_null() || x["isMain"].is_boolean(),
        "Invalid main flag"
    );
    ensure!(
        x["music"].is_null() || x["music"].is_string(),
        "Invalid music"
    );
    ensure!(
        x["visibility"].is_null()
            || x["visibility"]
                .as_array()
                .is_some_and(|v| v.iter().all(V::is_string)),
        "Invalid visibility"
    );
    let taken_at = field(x, "takenAt")?.to_owned();
    instant(&taken_at)?;
    instant(field(x, "postedAt")?)?;
    for (key, props) in [
        ("comments", &["username", "text"][..]),
        ("realmojis", &["username", "emoji", "url"][..]),
    ] {
        for event in x[key].as_array().context("Invalid activity list")? {
            instant(field(event, "postedAt")?)?;
            for p in props {
                ensure!(event[p].is_string(), "Invalid activity");
            }
        }
    }
    let files = x["files"].as_array().context("Missing files list")?;
    for f in files {
        local_file(dir, f.as_str().context("Invalid file")?)?;
    }
    let asset = |role: &str| -> Result<Option<MediaAsset>> {
        let f = files.iter().filter_map(V::as_str).find(|s| {
            s.rsplit_once('.')
                .is_some_and(|(stem, _)| stem.ends_with(&format!("_{role}")))
        });
        let Some(f) = f else { return Ok(None) };
        let ext = f.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        ensure!(
            matches!(ext.as_str(), "jpg" | "jpeg" | "webp" | "png" | "mp4"),
            "Unsupported media"
        );
        let p = local_file(dir, f)?;
        if !p.is_file() {
            return Ok(None);
        }
        Ok(Some(MediaAsset {
            path: p.to_string_lossy().into_owned(),
            media_type: if ext == "mp4" { "video" } else { "image" }.into(),
            width: x[role]["width"].as_u64().map(|w| w as u32),
            height: x[role]["height"].as_u64().map(|h| h as u32),
            ..Default::default()
        }))
    };
    Ok(BeRealPost {
        taken_at,
        primary: asset("back")?,
        secondary: asset("front")?,
        bts_media: asset("bts")?,
        is_late: x["isLate"].as_bool(),
        caption: x["caption"].as_str().map(str::to_owned),
        location: serde_json::from_value(x["location"].clone()).ok(),
        visibility: serde_json::from_value(x["visibility"].clone()).ok(),
        ..Default::default()
    })
}

struct Record {
    post: BeRealPost,
    raw: V,
}
struct Scan {
    records: Vec<Record>,
    info: V,
}
#[cfg(test)]
fn scan(dir: &Path, base: Option<&Path>, original: Option<&str>) -> Result<Scan> {
    scan_progress(dir, base, original, None)
}
fn scan_progress(
    dir: &Path,
    base: Option<&Path>,
    original: Option<&str>,
    progress: Option<&tauri::ipc::Channel<V>>,
) -> Result<Scan> {
    let canonical_dir = dir.canonicalize()?;
    let mut records = Vec::<Record>::new();
    let mut by_time: HashMap<i64, Vec<(usize, String, String)>> = HashMap::new();
    let mut owners = HashSet::new();
    let mut friends = json!([]);
    let mut username = None;
    let mut fullname = None;
    let mut avatar = None;
    if let Some(base) = base {
        let canonical_base = base.canonicalize()?;
        let load = |key: &str| -> Result<Vec<_>> {
            let f = base.join(key);
            if !f.is_file() {
                return Ok(vec![]);
            }
            Ok(parser::parse_posts(&f)?
                .into_iter()
                .map(|p| (p, String::new()))
                .collect())
        };
        let posts = parser::merge_posts_and_memories(load("memories.json")?, load("posts.json")?);
        ensure!(
            !posts.is_empty(),
            "Open the original GDPR archive again before merging."
        );
        (username, fullname, avatar, _) = parser::read_directory_profile(base, base);
        friends = V::Array(super::explorer::read_friends(&parser::archive_metadata_file(base, "friends.json")));
        let mut seen = HashSet::new();
        for (mut p, _) in posts {
            let t = instant(&p.taken_at)?;
            let asset =
                |a: &Option<MediaAsset>| a.as_ref().map(|v| v.path.clone()).unwrap_or_default();
            let (back, front) = (asset(&p.primary), asset(&p.secondary));
            if !seen.insert((t, name(&back).to_string(), name(&front).to_string())) {
                continue;
            }
            if let Some(id) = owner(&back) {
                owners.insert(id.to_string());
            }
            by_time.entry(t).or_default().push((
                records.len(),
                name(&back).into(),
                name(&front).into(),
            ));
            for a in [
                &mut p.primary,
                &mut p.secondary,
                &mut p.bts_media,
                &mut p.primary_placeholder,
                &mut p.secondary_placeholder,
            ] {
                if let Some(media) = a {
                    if let Some(path) = parser::resolve_media_path(media, base) {
                        ensure!(
                            path.canonicalize()?.starts_with(&canonical_base),
                            "Invalid archive media"
                        );
                        media.path = path.to_string_lossy().into_owned();
                    } else {
                        *a = None
                    }
                }
            }
            records.push(Record {
                post: p,
                raw: V::Null,
            });
        }
    }
    let mut old = records.len();
    let mut files = fs::read_dir(dir)?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|s| s == "json"))
        .collect::<Vec<_>>();
    files.sort();
    let mut seen = HashMap::new();
    let (mut duplicates, mut matched, mut missing, mut reactions, mut comments) = (0, 0, 0, 0, 0);
    let mut issues = vec![];
    let count = files.len();
    // Read in bounded parallel batches. Merge in filename order for deterministic conflicts.
    for (batch, chunk) in files.chunks(96).enumerate() {
        let data = chunk
            .par_iter()
            .map(|f| -> Result<(V, BeRealPost)> {
                ensure!(
                    f.metadata()?.len() < 16_777_216
                        && f.canonicalize()?.starts_with(&canonical_dir),
                    "Invalid sidecar"
                );
                let x: V = serde_json::from_slice(&fs::read(f)?)?;
                let p = sidecar(dir, &x)?;
                Ok((x, p))
            })
            .collect::<Vec<_>>();
        if let Some(ch) = progress {
            let _ = ch.send(json!({"current":((batch+1)*96).min(count),"total":count}));
        }
        for (f, result) in chunk.iter().zip(data) {
            let filename = f.file_name().unwrap().to_string_lossy();
            let (x, mut p) = match result {
                Ok(v) => v,
                Err(e) => {
                    issues.push(format!("{filename}: {e}"));
                    continue;
                }
            };
            let id = field(&x, "id")?.to_string();
            let digest = hash(x.to_string());
            if let Some(prev) = seen.get(&id) {
                if prev == &digest {
                    duplicates += 1;
                } else {
                    issues.push(format!("{filename}: conflicting post ID, kept first copy"))
                }
                continue;
            }
            seen.insert(id, digest);
            let url = |k: &str| x[k]["url"].as_str().unwrap_or("");
            for k in ["front", "back"] {
                if let Some(account) = owner(url(k)) {
                    owners.insert(account.to_string());
                }
            }
            ensure!(
                owners.len() <= 1,
                "The selected archives contain different account IDs."
            );
            let t = instant(&p.taken_at)?;
            let candidates = by_time.get(&t).map(Vec::as_slice).unwrap_or_default();
            let pair = (name(url("back")), name(url("front")));
            let matches: Vec<_> = candidates
                .iter()
                .filter(|(_, b, f)| {
                    (b.is_empty() || pair.0.is_empty() || pair.0 == b)
                        && (f.is_empty() || pair.1.is_empty() || pair.1 == f)
                })
                .collect();
            let idx = if let [entry] = matches.as_slice() {
                let i = entry.0;
                if !records[i].raw.is_null() {
                    issues.push(format!("{filename}: already matched, skipped"));
                    continue;
                }
                let g = &records[i].post;
                p.primary = g.primary.clone().or(p.primary);
                p.secondary = g.secondary.clone().or(p.secondary);
                p.bts_media = g.bts_media.clone().or(p.bts_media);
                p.primary_placeholder = g.primary_placeholder.clone();
                p.secondary_placeholder = g.secondary_placeholder.clone();
                p.date = g.date.clone();
                p.notification_at = g.notification_at.clone();
                p.is_late = p.is_late.or(g.is_late);
                p.late_in_seconds = g.late_in_seconds;
                p.retake_counter = g.retake_counter;
                p.caption = p.caption.or(g.caption.clone());
                p.location = p.location.or(g.location.clone());
                matched += 1;
                Some(i)
            } else if !candidates.is_empty() {
                issues.push(format!("{filename}: ambiguous media, skipped"));
                continue;
            } else {
                None
            };
            if p.primary.is_none() || p.secondary.is_none() {
                missing += 1;
            }
            reactions += x["realmojis"].as_array().unwrap().len();
            comments += x["comments"].as_array().unwrap().len();
            let r = Record { post: p, raw: x };
            if let Some(i) = idx {
                records[i] = r
            } else {
                records.push(r)
            }
        }
    }
    // A GDPR export can repeat both media IDs with different timestamps.
    // Prefer the entry corroborated by the sidecar, then retain the first otherwise.
    let mut pairs = HashMap::new();
    let mut discard = HashSet::new();
    for (i, b, f) in by_time.values().flatten() {
        if b.is_empty() || f.is_empty() {
            continue;
        }
        let keep = pairs.entry((b, f)).or_insert(*i);
        if *keep == *i {
            continue;
        }
        if records[*i].raw.is_null() && (!records[*keep].raw.is_null() || *keep < *i) {
            discard.insert(*i);
        } else if records[*keep].raw.is_null() {
            discard.insert(*keep);
            *keep = *i;
        }
    }
    old -= discard.len();
    let mut pos = 0;
    records.retain(|_| {
        pos += 1;
        !discard.contains(&(pos - 1))
    });
    ensure!(
        records.len() + matched > old,
        "No valid Morphe sidecars found."
    );
    let info = json!({
      "folder":dir,"base":base,"original":original,
      "username":username,"fullname":fullname,"avatar":avatar,
      "friends":friends.as_array().cloned().unwrap_or_default(),
      "account":owners.into_iter().next(),"total":records.len(),
      "matched":matched,"added":records.len()-old,"retained":old-matched,
      "duplicates":duplicates,"missing":missing,"issues":issues,
      "reactions":reactions,"comments":comments
    });
    Ok(Scan { records, info })
}

fn persist(dir: &Path, s: &Scan) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut db = open_sqlite(dir.join(DB), true)?;
    let tx = db.transaction()?;
    tx.execute_batch("PRAGMA user_version=1; CREATE TABLE IF NOT EXISTS records(post TEXT NOT NULL, activity TEXT NOT NULL); CREATE TABLE IF NOT EXISTS info(data TEXT NOT NULL); DELETE FROM records; DELETE FROM info;")?;
    tx.execute("INSERT INTO info VALUES (?)", [s.info.to_string()])?;
    {
        let mut q = tx.prepare("INSERT INTO records VALUES (?,?)")?;
        for r in &s.records {
            q.execute(params![serde_json::to_string(&r.post)?, r.raw.to_string()])?;
        }
    }
    tx.commit()?;
    Ok(())
}
fn activity(db: &Connection) -> Result<Vec<V>> {
    let mut q = db.prepare("SELECT activity FROM records ORDER BY rowid")?;
    let rows = q.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|s| Ok(serde_json::from_str(&s?)?)).collect()
}
// Read both columns from one snapshot. Never associate an interaction with a
// different memory if another window happens to refresh the library.
pub fn library(dir: &Path) -> Result<(V, Vec<(BeRealPost, String)>)> {
    let mut db = open(dir)?;
    let tx = db.transaction()?;
    let mut v = meta(&tx)?;
    let mut posts = Vec::new();
    let mut events = Vec::new();
    let mut q = tx.prepare("SELECT post,activity FROM records ORDER BY rowid")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let post: BeRealPost = serde_json::from_str(&row.get::<_, String>(0)?)?;
        let mut social: V = serde_json::from_str(&row.get::<_, String>(1)?)?;
        // Keep unrecognized fields and original camera URLs in SQLite only.
        if let Some(obj) = social.as_object_mut() {
            obj.retain(|k, _| {
                matches!(
                    k.as_str(),
                    "id" | "takenAt"
                        | "postedAt"
                        | "isMain"
                        | "music"
                        | "visibility"
                        | "comments"
                        | "realmojis"
                )
            });
        }
        posts.push((post, String::new()));
        events.push(social);
    }
    if let Some(base) = v["base"].as_str() {
        let friends = super::explorer::read_friends(&parser::archive_metadata_file(Path::new(base), "friends.json"));
        if !friends.is_empty() {
            v["friends"] = V::Array(friends);
        }
    }
    v["events"] = V::Array(events);
    Ok((v, posts))
}
#[tauri::command]
pub fn is_morphe_folder(folder: String) -> bool {
    if enabled().is_err() {
        return false;
    }
    let dir = Path::new(&folder);
    if !dir.is_dir()
        || parser::archive_metadata_file(dir, "posts.json").exists()
        || parser::archive_metadata_file(dir, "memories.json").exists()
        || index(dir).is_some()
    {
        return false;
    }
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let n = entry.file_name();
            let s = n.to_string_lossy();
            s.ends_with(".json")
                && s.as_bytes().get(10) == Some(&b'_')
                && s.as_bytes().get(4) == Some(&b'-')
        })
}
// An advisory check only. The import still verifies and hashes the parsed content.
fn folder_stamp(folder: &Path) -> Result<String> {
    let mut files = Vec::new();
    for item in fs::read_dir(folder)? {
        let entry = item?;
        let info = entry.metadata()?;
        if info.is_file() {
            files.push((entry.file_name(), info.len(), info.modified()?));
        }
    }
    files.sort_unstable();
    Ok(hash(format!("{files:?}")))
}

#[tauri::command]
pub async fn metadata_changed(folder: String, stamp: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<bool> {
        enabled()?;
        Ok(folder_stamp(Path::new(&folder))? != stamp)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn preview(
    folder: String,
    base: Option<String>,
    original: Option<String>,
    token: Option<String>,
    previous: Option<String>,
    progress: Option<&tauri::ipc::Channel<V>>,
) -> Result<V> {
    enabled()?;
    let path = Path::new(&folder);
    ensure!(path.is_absolute(), "Select an absolute folder");
    let stamp = folder_stamp(path).ok();
    let mut s = scan_progress(
        path,
        base.as_deref().map(Path::new),
        original.as_deref(),
        progress,
    )?;
    s.info["folderStamp"] = json!(stamp);
    let dir = if let Some(p) = previous {
        PathBuf::from(p)
    } else {
        root()?.join(hash(format!("{folder}\n{original:?}")))
    };
    check(&dir)?;
    if dir.join(DB).exists() {
        let db = open(&dir)?;
        let before = meta(&db)?;
        ensure!(
            before["account"] == s.info["account"],
            "Account differs from the previous import."
        );
        let mut current: HashMap<_, _> = s
            .records
            .iter()
            .filter(|r| !r.raw.is_null())
            .map(|r| (r.raw["id"].as_str().unwrap(), &r.raw))
            .collect();
        let (mut changed, mut removed) = (0, 0);
        let mut changes = Vec::new();
        for x in activity(&db)? {
            if let Some(id) = x["id"].as_str() {
                match current.remove(id) {
                    None => {
                        removed += 1;
                        changes.push(json!([x["takenAt"], "Removed"]));
                    }
                    Some(v) if *v != x => {
                        changed += 1;
                        let fields = [
                            "comments",
                            "realmojis",
                            "caption",
                            "music",
                            "visibility",
                            "location",
                            "postedAt",
                            "takenAt",
                            "isMain",
                        ]
                        .into_iter()
                        .filter(|k| v[*k] != x[*k])
                        .collect::<Vec<_>>();
                        changes.push(json!([
                            v["takenAt"],
                            if fields.is_empty() {
                                "Metadata".to_string()
                            } else {
                                fields.join(", ")
                            }
                        ]));
                    }
                    _ => (),
                }
            }
        }
        let mut same = current.is_empty()
            && changed == 0
            && removed == 0
            && s.info
                .as_object()
                .unwrap()
                .iter()
                .all(|(k, v)| k == "folderStamp" || before[k] == *v);
        if same {
            let mut q = db.prepare("SELECT post FROM records ORDER BY rowid")?;
            let mut rows = q.query([])?;
            for record in &s.records {
                if rows.next()?.map(|r| r.get::<_, String>(0)).transpose()?
                    != Some(serde_json::to_string(&record.post)?)
                {
                    same = false;
                    break;
                }
            }
        }
        for record in current.values() {
            changes.push(json!([record["takenAt"], "Added"]));
        }
        changes.sort_by(|a, b| {
            b[0].as_str()
                .cmp(&a[0].as_str())
                .then_with(|| a[1].as_str().cmp(&b[1].as_str()))
        });
        s.info["newPosts"] = json!(current.len());
        for key in ["comments", "reactions"] {
            s.info[format!("{key}Delta")] =
                json!(s.info[key].as_i64().unwrap_or(0) - before[key].as_i64().unwrap_or(0));
        }
        s.info["unchanged"] = json!(same);
        s.info["changes"] = json!(changes);
        s.info["removed"] = json!(removed);
        s.info["changed"] = json!(changed);
    }
    let mut fingerprint = Sha256::new();
    fingerprint.update(s.info.to_string());
    for r in &s.records {
        fingerprint.update(r.raw.to_string());
        fingerprint.update(serde_json::to_vec(&r.post)?);
    }
    let signature = format!("{:x}", fingerprint.finalize());
    if let Some(expected) = token {
        ensure!(expected == signature, "Backup changed. Preview it again.");
        check(&dir)?;
        let mut stored = s.info.clone();
        for key in [
            "newPosts",
            "commentsDelta",
            "reactionsDelta",
            "changes",
            "unchanged",
            "removed",
            "changed",
        ] {
            stored.as_object_mut().unwrap().remove(key);
        }
        persist(
            &dir,
            &Scan {
                records: s.records,
                info: stored,
            },
        )?;
    }
    s.info["path"] = json!(dir);
    s.info["token"] = json!(signature);
    s.info["avatar"] = V::Null;
    s.info["friends"] = V::Null;
    Ok(s.info)
}
#[tauri::command]
pub async fn import_morphe(
    folder: String,
    base: Option<String>,
    original: Option<String>,
    token: Option<String>,
    previous: Option<String>,
    progress: tauri::ipc::Channel<V>,
) -> Result<V, String> {
    tauri::async_runtime::spawn_blocking(move || {
        preview(folder, base, original, token, previous, Some(&progress)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn saved_libraries() -> Result<Vec<V>> {
    let mut list = Vec::new();
    if !root()?.is_dir() {
        return Ok(list);
    }
    for entry in fs::read_dir(root()?)? {
        let dir = entry?.path();
        if check_location(&dir).is_err() || !dir.join(DB).is_file() {
            continue;
        }
        // Check references even when Morphe is hidden, so clearing a ZIP
        // cannot strand a library that still needs the extracted media.
        let info = meta(&open_sqlite(dir.join(DB), false)?)?;
        list.push(json!({"path":dir,"folder":info["folder"],"original":info["original"],"base":info["base"],"total":info["total"],"modified":dir.join(DB).metadata()?.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_millis()}));
    }
    list.sort_by_key(|v| std::cmp::Reverse(v["modified"].as_u64()));
    Ok(list)
}
#[tauri::command]
pub async fn list_morphe_libraries() -> Result<Vec<V>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        enabled()
            .and_then(|_| saved_libraries())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

// Accept only an immediate Studio cache child. An archive's source path is never a deletion target.
fn clear_extraction(root: &Path, name: &str) -> Result<()> {
    let key = name.strip_prefix("zip-").unwrap_or("");
    ensure!(
        key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid cache key"
    );
    if !root.exists() {
        return Ok(());
    }
    let dir = root.join(name);
    if dir.exists() {
        ensure!(
            dir.canonicalize()? == root.canonicalize()?.join(name),
            "Unexpected cache link"
        );
        fs::remove_dir_all(dir)?;
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with(&format!("explorer-{key}-")) && s.ends_with(".json"))
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn remove_studio_archive(app: AppHandle, path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        let source = Path::new(&path);
        let cache = app.path().app_cache_dir()?.join("bereal_explorer_cache");
        let indexed = index(source).is_some();
        if indexed {
            check(source)?;
        }
        let libraries = saved_libraries()?;
        let linked = libraries
            .iter()
            .find(|i| i["path"].as_str() == Some(path.as_str()));
        let mut extraction = None;
        if indexed {
            let info = linked.context("Library not found")?;
            ensure!(
                source.canonicalize()?.parent() == Some(root()?.canonicalize()?.as_path()),
                "Unexpected library path"
            );
            if let Some(base) = info["base"].as_str().map(Path::new).filter(|p| {
                p.parent() == Some(cache.as_path())
                    && info["original"]
                        .as_str()
                        .is_some_and(|original| Path::new(original) != *p)
            }) {
                extraction = base.file_name().map(|s| s.to_string_lossy().into_owned());
            }
        } else if source.is_file() {
            let m = source.metadata()?;
            let key = super::explorer::cache_key((source, m.len(), m.modified()?));
            extraction = Some(format!("zip-{key:016x}"));
        }
        if let Some(name) = extraction {
            let shared = libraries.iter().any(|i| {
                i["path"] != path
                    && i["base"].as_str().map(Path::new) == Some(cache.join(&name).as_path())
            });
            if !shared {
                clear_extraction(&cache, &name)?;
            }
        }
        if indexed {
            fs::remove_file(source.join(DB))?;
            let _ = fs::remove_dir(source); // Only if empty
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn cache() -> Result<(PathBuf, Connection)> {
    enabled()?;
    let d = root()?.join("images");
    fs::create_dir_all(&d)?;
    let db = open_sqlite(d.join("cache.sqlite"), true)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS assets(key TEXT PRIMARY KEY, file TEXT NOT NULL); CREATE TABLE IF NOT EXISTS portraits(key TEXT, file TEXT, seen INTEGER, PRIMARY KEY(key,file)); CREATE TABLE IF NOT EXISTS validators(key TEXT PRIMARY KEY, url_hash TEXT, file TEXT, etag TEXT)",
    )?;
    Ok((d, db))
}
fn cached() -> Result<V> {
    let (d, db) = cache()?;
    let mut q = db.prepare("SELECT key,file FROM assets")?;
    let mut paths = json!({});
    for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (key, file) = row?;
        if d.join(&file).is_file() {
            paths[key] = json!(d.join(file));
        }
    }
    Ok(paths)
}
#[tauri::command]
pub async fn profile_history(username: String) -> Result<Vec<V>, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<V>> {
        let (d, db) = cache()?;
        let mut q=db.prepare("SELECT file,seen FROM portraits WHERE key=? AND file!=(SELECT file FROM assets WHERE key=portraits.key) ORDER BY seen DESC")?;
        let rows=q.query_map([format!("@{username}")],|r|Ok(json!({"path":d.join(r.get::<_,String>(0)?),"seen":r.get::<_,Option<i64>>(1)?})))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }).await.map_err(|e|e.to_string())?.map_err(|e|e.to_string())
}

fn save_reaction(
    source: &Path,
    output: &Path,
    posted: &str,
    user: &str,
    emoji: &str,
    batch: bool,
) -> Result<()> {
    ensure!(output.is_absolute(), "Choose an absolute destination");
    let persist = |tmp: tempfile::NamedTempFile| -> Result<()> {
        if batch {
            tmp.persist_noclobber(output)?;
        } else {
            tmp.persist(output)?;
        }
        Ok(())
    };
    if let Ok(existing) = output.canonicalize() {
        ensure!(source.canonicalize()? != existing, "Choose a destination outside the source file");
    }
    // Unlisted images have no reliable timestamp. Preserve the original bytes,
    // including embedded metadata, instead of writing a synthetic capture time.
    if posted.is_empty() {
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or_default();
        ensure!(matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "webp" | "png")
            && output.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)), "Keep the original image format");
        image::image_dimensions(source)?;
        let mut tmp = tempfile::NamedTempFile::new_in(output.parent().context("Missing destination")?)?;
        std::io::copy(&mut fs::File::open(source)?, &mut tmp)?;
        persist(tmp)?;
        return Ok(());
    }
    ensure!(
        output.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg")),
        "Choose a JPEG file"
    );
    let date = chrono::DateTime::parse_from_rfc3339(posted)?.to_utc();
    let img = image::open(source)?;
    let tmp = tempfile::Builder::new()
        .suffix(".jpg")
        .tempfile_in(output.parent().context("Missing destination")?)?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(tmp.as_file(), 96)
        .encode_image(&img.to_rgb8())?;
    crate::pipeline::exif_writer::write_native_metadata(
        tmp.path(),
        &date,
        None,
        Some(&format!("RealMoji {emoji} by @{user}")),
        None,
        false,
        None,
    )?;
    persist(tmp)?;
    Ok(())
}

#[tauri::command]
pub async fn export_realmoji(
    key: String,
    local_image: Option<PathBuf>,
    output: String,
    posted: String,
    username: String,
    emoji: String,
    batch: Option<bool>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<()> {
        if let Some(source) = local_image {
            ensure!(key.is_empty() && source.is_absolute() && source.is_file(), "Missing local RealMoji");
            return save_reaction(&source, Path::new(&output), &posted, &username, &emoji, batch.unwrap_or_default());
        }
        let (d, db) = cache()?;
        let file: String = db
            .query_row("SELECT file FROM assets WHERE key=?", [key], |r| r.get(0))
            .context("Download this RealMoji first")?;
        let stem = file.strip_suffix(".webp").context("Invalid cached image")?;
        ensure!(
            stem.len() == 64 && stem.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid cached image"
        );
        let source = ["jpg", "jpeg", "webp", "png", "gif", "avif"]
            .iter()
            .map(|ext| d.join(format!("{stem}.original.{ext}")))
            .find(|p| p.is_file())
            .unwrap_or_else(|| d.join(file));
        save_reaction(&source, Path::new(&output), &posted, &username, &emoji, batch.unwrap_or_default())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn clear_images(dir: &Path, db: &Connection, keys: &[String]) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    let mut candidates = HashSet::new();
    {
        let mut files = tx.prepare(
            "SELECT file FROM assets WHERE key=?1 UNION SELECT file FROM portraits WHERE key=?1",
        )?;
        for key in keys {
            for file in files.query_map([key], |r| r.get::<_, String>(0))? {
                candidates.insert(file?);
            }
            tx.execute("DELETE FROM assets WHERE key=?", [key])?;
            tx.execute("DELETE FROM portraits WHERE key=?", [key])?;
            tx.execute("DELETE FROM validators WHERE key=?", [key])?;
        }
    }
    // Different usernames and reactions can reference the same SHA-256 image.
    {
        let mut retained =
            tx.prepare("SELECT file FROM assets UNION ALL SELECT file FROM portraits")?;
        for file in retained.query_map([], |r| r.get::<_, String>(0))? {
            candidates.remove(&file?);
        }
    }
    let mut unused = HashSet::new();
    for file in candidates {
        let stem = file.strip_suffix(".webp").context("Invalid image")?;
        ensure!(
            stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid image"
        );
        unused.insert(stem.to_owned());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some((stem, suffix)) = name.to_str().and_then(|n| n.split_once('.')) else {
            continue;
        };
        if unused.contains(stem)
            && (matches!(suffix, "webp" | "thumb.webp") || suffix.starts_with("original."))
        {
            fs::remove_file(entry.path())?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn morphe_cache(action: String, keys: Option<Vec<String>>) -> Result<V, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<V> {
        match action.as_str() {
            "list" => cached(),
            "stop" => {
                GENERATION.fetch_add(1, SeqCst);
                Ok(V::Null)
            }
            "clear_selected" => {
                let keys = keys.context("Choose images to clear")?;
                let (dir, db) = cache()?;
                clear_images(&dir, &db, &keys)?;
                cached()
            }
            "clear" | "remove" => {
                GENERATION.fetch_add(1, SeqCst);
                let dir = if action == "clear" {
                    root()?.join("images")
                } else {
                    root()?.clone()
                };
                if dir.is_dir() {
                    fs::remove_dir_all(dir)?;
                }
                Ok(V::Null)
            }
            _ => anyhow::bail!("Unknown action"),
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
fn cdn(s: &str, profile: bool) -> Result<reqwest::Url> {
    let u = reqwest::Url::parse(s)?;
    ensure!(
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some("cdn.bereal.network" | "cdn-us1.bereal.network")
            )
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none(),
        "Unexpected image host"
    );
    ensure!(
        u.path().starts_with("/Photos/")
            && u.path()
                .contains(if profile { "/profile/" } else { "/realmoji/" })
            && !u.path().contains('%'),
        "Unexpected image path"
    );
    Ok(u)
}
// Only send the stage and classification across IPC. Network errors can contain
// a private URL and are deliberately kept out of both the UI and logs.
#[derive(Debug, thiserror::Error, serde::Serialize)]
#[error("{kind} during {stage}")]
#[serde(rename_all = "camelCase")]
struct ImageProblem {
    stage: &'static str,
    kind: &'static str,
    status: Option<u16>,
    retry_after: Option<u64>,
}
fn problem(stage: &'static str, kind: &'static str) -> ImageProblem {
    ImageProblem {
        stage,
        kind,
        status: None,
        retry_after: None,
    }
}
fn response_problem(stage: &'static str, status: u16, wait: Option<&str>) -> ImageProblem {
    let retry_after = wait.and_then(|s| {
        s.trim().parse::<u64>().ok().or_else(|| {
            chrono::DateTime::parse_from_rfc2822(s)
                .ok()
                .map(|d| (d.timestamp() - chrono::Utc::now().timestamp()).max(0) as u64)
        })
    });
    let kind = match status {
        429 => "limited",
        404 | 410 => "missing",
        401 | 403 => "denied",
        408 | 425 | 500..=599 => "server",
        300..=399 => "redirect",
        _ => "http",
    };
    ImageProblem {
        stage,
        kind,
        status: Some(status),
        retry_after,
    }
}
struct DownloadResponse {
    bytes: Vec<u8>,
    etag: Option<String>,
}

fn validator(
    dir: &Path,
    db: &Connection,
    key: &str,
    url_hash: &str,
) -> Result<Option<(String, PathBuf)>> {
    let stored = db.query_row(
        "SELECT v.etag,a.file FROM validators v JOIN assets a ON a.key=v.key AND a.file=v.file WHERE v.key=? AND v.url_hash=?",
        params![key,url_hash], |row| Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?))
    ).optional()?;
    Ok(stored.and_then(|(tag, file)| {
        let stem = file.strip_suffix(".webp")?;
        if stem.len() != 64 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let path = dir.join(file);
        path.is_file().then_some((tag, path))
    }))
}

fn remember_validator(
    db: &Connection,
    key: &str,
    url_hash: &str,
    file: &str,
    etag: Option<&str>,
) -> Result<()> {
    if let Some(tag) = etag {
        db.execute(
            "INSERT OR REPLACE INTO validators VALUES (?,?,?,?)",
            params![key, url_hash, file, tag],
        )?;
    } else {
        db.execute("DELETE FROM validators WHERE key=?", [key])?;
    }
    Ok(())
}

async fn get(
    client: &reqwest::Client,
    url: reqwest::Url,
    max: usize,
    version: u64,
    stage: &'static str,
    etag: Option<&str>,
) -> Result<Option<DownloadResponse>> {
    enabled()?;
    ensure!(GENERATION.load(SeqCst) == version, "Stopped");
    let transport =
        |e: reqwest::Error| problem(stage, if e.is_timeout() { "timeout" } else { "network" });
    let mut request = client.get(url);
    if let Some(tag) = etag {
        request = request.header(reqwest::header::IF_NONE_MATCH, tag);
    }
    let mut r = request.send().await.map_err(transport)?;
    ensure!(GENERATION.load(SeqCst) == version, "Stopped");
    if etag.is_some() && r.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    let etag = r
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        .map(str::to_owned);
    if !r.status().is_success() {
        return Err(response_problem(
            stage,
            r.status().as_u16(),
            r.headers().get("retry-after").and_then(|v| v.to_str().ok()),
        )
        .into());
    }
    if r.content_length().unwrap_or(0) > max as u64 {
        return Err(problem(stage, "oversize").into());
    }
    let mut bytes = Vec::new();
    while let Some(c) = r.chunk().await.map_err(transport)? {
        ensure!(GENERATION.load(SeqCst) == version, "Stopped");
        if bytes.len() + c.len() > max {
            return Err(problem(stage, "oversize").into());
        }
        bytes.extend_from_slice(&c);
    }
    Ok(Some(DownloadResponse { bytes, etag }))
}

fn profile_url(html: &str, account: Option<&str>) -> Result<reqwest::Url> {
    let attribute = |tag: &str, key: &str| -> Option<String> {
        let (_, rest) = tag
            .match_indices(&format!("{key}="))
            .find(|(i, _)| tag[..*i].ends_with(char::is_whitespace))
            .map(|(i, m)| tag.split_at(i + m.len()))?;
        let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        Some(rest[1..].split(quote).next()?.to_owned())
    };
    let mut saw_metadata = false;
    let mut expected = account.map(str::to_owned);
    for tag in html
        .split("<meta")
        .skip(1)
        .map(|t| t.split('>').next().unwrap_or(""))
    {
        let key = attribute(tag, "property").or_else(|| attribute(tag, "name"));
        if !matches!(
            key.as_deref(),
            Some("og:image" | "og:image:secure_url" | "twitter:image")
        ) {
            continue;
        }
        saw_metadata = true;
        let Some(s) = attribute(tag, "content") else {
            continue;
        };
        let Ok(outer) = reqwest::Url::parse(&s.replace("&amp;", "&")) else {
            continue;
        };
        let inner = outer
            .query_pairs()
            .find(|(k, _)| k == "url")
            .map(|(_, v)| v.into_owned())
            .unwrap_or(s);
        if let Ok(u) = cdn(&inner, true) {
            if expected
                .as_deref()
                .is_some_and(|id| owner(u.path()) != Some(id))
            {
                return Err(problem("profile", "mismatch").into());
            }
            return Ok(u);
        }
        // Newer public pages advertise a share card instead of an avatar.
        if outer.path().contains("/preview-card/") {
            if let Some(id) = owner(outer.path()) {
                if expected.as_deref().is_some_and(|other| other != id) {
                    return Err(problem("profile", "mismatch").into());
                }
                expected = Some(id.to_owned());
            }
        }
    }
    if let Some(id) = expected.filter(|_| saw_metadata) {
        for tag in html
            .split("<img")
            .skip(1)
            .filter_map(|t| t.split('>').next())
        {
            if let Some(src) = attribute(tag, "src") {
                if let Ok(u) = cdn(&src.replace("&amp;", "&"), true) {
                    if owner(u.path()) == Some(id.as_str()) {
                        return Ok(u);
                    }
                }
            }
        }
    }
    Err(problem(
        "profile",
        if saw_metadata
            || html.contains("class=\"mobile-profile-image-placeholder\"")
            || html.contains("class=\"phone-image-placeholder\"")
        {
            "no_photo"
        } else {
            "metadata"
        },
    )
    .into())
}
async fn download(key: String, account: Option<String>) -> Result<PathBuf> {
    enabled()?;
    let version = GENERATION.load(SeqCst);
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    let client = if let Some(c) = CLIENT.get() {
        c.clone()
    } else {
        let c = reqwest::Client::builder()
            .user_agent(concat!("BeRealStudio/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let _ = CLIENT.set(c.clone());
        c
    };
    let url = if let Some(user) = key.strip_prefix('@') {
        ensure!(
            !user.is_empty()
                && user.len() < 100
                && !matches!(user, "." | "..")
                && user
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            problem("profile", "invalid")
        );
        let page = get(
            &client,
            reqwest::Url::parse(&format!("https://bere.al/{user}"))?,
            2_000_000,
            version,
            "profile",
            None,
        )
        .await?
        .context("Missing profile")?
        .bytes;
        let html = String::from_utf8(page).map_err(|_| problem("profile", "metadata"))?;
        profile_url(&html, account.as_deref())?
    } else {
        cdn(&key, false).map_err(|_| problem("reaction", "invalid"))?
    };
    let stage = if key.starts_with('@') {
        "avatar"
    } else {
        "reaction"
    };
    // Scope validators to both the exact CDN resource and the locally available image.
    let url_hash = hash(url.as_str());
    let previous = if stage == "avatar" {
        let user = key.clone();
        let resource = url_hash.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let (dir, db) = cache()?;
            validator(&dir, &db, &user, &resource)
        })
        .await??
    } else {
        None
    };
    let tag = previous.as_ref().map(|(tag, _)| tag.as_str());
    let response = get(&client, url.clone(), 12_000_000, version, stage, tag).await?;
    let DownloadResponse { bytes, etag } = match response {
        Some(body) => body,
        None => {
            if let Some((_, path)) = previous.filter(|(_, path)| path.is_file()) {
                return Ok(path);
            }
            get(&client, url, 12_000_000, version, stage, None)
                .await?
                .context("Missing image")?
        }
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf> {
        let digest = hash(&bytes);
        let file = format!("{digest}.webp");
        ensure!(version == GENERATION.load(SeqCst), "Stopped");
        let (d, db) = cache()?;
        let path = d.join(&file);
        if path.is_file()
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM assets WHERE key=? AND file=?)",
                params![key, file],
                |r| r.get::<_, bool>(0),
            )?
        {
            if stage == "avatar" {
                remember_validator(&db, &key, &url_hash, &file, etag.as_deref())?;
            }
            return Ok(path);
        }
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(96 * 1024 * 1024);
        reader.limits(limits);
        let img = reader.decode().map_err(|_| problem(stage, "decode"))?;
        ensure!(version == GENERATION.load(SeqCst), "Stopped");
        if !path.exists() {
            let mut tmp = tempfile::NamedTempFile::new_in(&d)?;
            use std::io::Write;
            tmp.write_all(&bytes)?;
            let original = d.join(format!(
                "{digest}.original.{}",
                image::guess_format(&bytes)?.extensions_str()[0]
            ));
            tmp.persist(&original)?;
            let mut thumbnail = tempfile::NamedTempFile::new_in(&d)?;
            img.thumbnail(144, 144)
                .write_to(&mut thumbnail, image::ImageFormat::WebP)?;
            thumbnail.persist(path.with_extension("thumb.webp"))?;
            let mut preview = tempfile::NamedTempFile::new_in(&d)?;
            img.thumbnail(720, 720)
                .write_to(&mut preview, image::ImageFormat::WebP)?;
            preview.persist(&path)?;
        }
        let tx = db.unchecked_transaction()?;
        if key.starts_with('@') {
            remember_validator(&tx, &key, &url_hash, &file, etag.as_deref())?;
            tx.execute(
                "INSERT OR IGNORE INTO portraits SELECT key,file,NULL FROM assets WHERE key=?",
                [&key],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO portraits VALUES (?,?,?)",
                params![key, file, chrono::Utc::now().timestamp_millis()],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO assets VALUES (?,?)",
            params![key, file],
        )?;
        tx.commit()?;
        Ok(path)
    })
    .await?
}
#[tauri::command]
pub async fn download_morphe_image(transfer_id: String, key: String, account: Option<String>) -> Result<PathBuf, V> {
    super::network::transfer(transfer_id, download(key, account)).await.map_err(|e| {
        let fallback = problem("cache", "storage");
        json!(e.downcast_ref::<ImageProblem>().unwrap_or(&fallback))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn realmoji_jpeg_includes_reaction_time() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("source.webp");
        image::RgbImage::new(16, 16).save(&src)?;
        let out = dir.path().join("export.jpg");
        save_reaction(&src, &out, "2026-01-01T21:50:40Z", "alex", "👍", false)?;
        let data = fs::read(out)?;
        assert!(data.windows(4).any(|w| w == b"Exif"));
        assert!(data.windows(19).any(|w| w == b"2026:01:01 21:50:40"));
        assert!(data.windows(5).any(|w| w == b"@alex"));
        Ok(())
    }
    #[test]
    fn undated_realmoji_preserves_original() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("source.webp");
        let out = dir.path().join("copy.webp");
        image::RgbImage::new(16, 16).save(&src)?;
        save_reaction(&src, &out, "", "alex", "", false)?;
        assert!(save_reaction(&src, &out, "", "alex", "", true).is_err());
        assert_eq!(fs::read(&src)?, fs::read(&out)?);
        assert!(save_reaction(&src, &src, "", "alex", "", false).is_err());
        assert!(save_reaction(&src, &out.with_extension("jpg"), "", "alex", "", false).is_err());
        Ok(())
    }

    #[test]
    fn only_selected_extraction_is_removed() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let cache = tmp.path().join("cache");
        let name = "zip-0123456789abcdef";
        fs::create_dir_all(cache.join(name))?;
        fs::write(cache.join(name).join("copy"), "media")?;
        fs::write(cache.join("explorer-0123456789abcdef-123.json"), "{}")?;
        fs::write(tmp.path().join("original.zip"), "source")?;
        fs::create_dir(cache.join("zip-ffffffffffffffff"))?;
        assert!(clear_extraction(&cache, "../original.zip").is_err());
        clear_extraction(&cache, name)?;
        assert!(tmp.path().join("original.zip").exists());
        assert_eq!(fs::read_dir(&cache)?.count(), 1);
        Ok(())
    }
    #[test]
    fn selective_clear_preserves_shared_images() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE assets(key,file); CREATE TABLE portraits(key,file,seen); CREATE TABLE validators(key,url_hash,file,etag)")?;
        let shared = format!("{}.webp", hash("shared"));
        let old = hash("old");
        db.execute(
            "INSERT INTO assets VALUES ('@one',?1),('other',?1)",
            [&shared],
        )?;
        db.execute(
            "INSERT INTO portraits VALUES ('@one',?,0)",
            [format!("{old}.webp")],
        )?;
        fs::write(dir.path().join(&shared), "shared")?;
        for ext in ["webp", "original.jpg", "thumb.webp"] {
            fs::write(dir.path().join(format!("{old}.{ext}")), "old")?;
        }
        remember_validator(&db, "@one", "url", &shared, Some("tag"))?;
        assert!(validator(dir.path(), &db, "@one", "url")?.is_some());
        assert!(validator(dir.path(), &db, "@one", "other")?.is_none());
        clear_images(dir.path(), &db, &["@one".into()])?;
        assert!(validator(dir.path(), &db, "@one", "url")?.is_none());
        assert!(dir.path().join(&shared).exists());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        clear_images(dir.path(), &db, &["other".into()])?;
        assert_eq!(fs::read_dir(dir.path())?.count(), 0);
        Ok(())
    }

    #[test]
    fn download_diagnostics() {
        let rate = response_problem("profile", 429, Some("75"));
        assert_eq!(rate.retry_after, Some(75));
        assert_eq!(rate.kind, "limited");
        assert_eq!(response_problem("avatar", 403, None).kind, "denied");
        assert_eq!(response_problem("reaction", 404, None).kind, "missing");
        let valid = r#"<meta content='https://bere.al/og-image?url=https%3A%2F%2Fcdn-us1.bereal.network%2FPhotos%2Fx%2Fprofile%2Fa.webp' property='og:image'>"#;
        assert!(profile_url(valid, Some("x")).is_ok());
        assert!(profile_url(valid, Some("other")).is_err());
        let card = r#"<meta property="og:image" content="https://cdn-us1.bereal.network/Photos/x/preview-card/v3/a.jpg">"#;
        let page = format!(
            r#"{card}<img src="https://cdn.bereal.network/Photos/y/profile/a.webp"><img src="https://cdn.bereal.network/Photos/x/profile/b.webp">"#
        );
        assert_eq!(
            profile_url(&page, None).unwrap().path(),
            "/Photos/x/profile/b.webp"
        );
        assert!(profile_url(&page, Some("y")).is_err());
        assert!(profile_url(card, Some("x")).is_err());
        for (page, kind) in [
            ("<html></html>", "metadata"),
            (
                r#"<div class="mobile-profile-image-placeholder" >"#,
                "no_photo",
            ),
        ] {
            assert_eq!(
                profile_url(page, None)
                    .unwrap_err()
                    .downcast_ref::<ImageProblem>()
                    .unwrap()
                    .kind,
                kind
            );
        }
        assert!(profile_url(
            "<meta property='og:image' content='https://bere.al/default.jpg'>",
            None
        )
        .is_err());
    }
    #[test]
    fn rejects_non_cdn_media() {
        assert!(cdn(
            "https://cdn.bereal.network/Photos/id/realmoji/a.webp",
            false
        )
        .is_ok());
        assert!(cdn(
            "https://cdn.bereal.network.other.example/Photos/id/realmoji/a.webp",
            false
        )
        .is_err());
        assert!(cdn("http://cdn.bereal.network/Photos/id/realmoji/a.webp", false).is_err());
        assert!(cdn("https://cdn.bereal.network/Photos/id/realmoji/a.webp", true).is_err());
    }
    #[test]
    fn duplicate_camera_pair_uses_matching_timestamp() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let phone = tmp.path().join("phone");
        fs::create_dir(&phone)?;
        let t = "2022-01-01T00:00:00Z";
        let mut post = json!({"takenAt":t,"primary":{"path":"Photos/owner/post/a.jpg","mediaType":"image"},"secondary":{"path":"Photos/owner/post/b.jpg","mediaType":"image"}});
        let original = post.clone();
        post["takenAt"] = json!("2022-01-01T00:11:00Z");
        fs::write(
            tmp.path().join("posts.json"),
            json!([post, original]).to_string(),
        )?;
        let mut x = json!({"id":"one","takenAt":t,"postedAt":t,"back":{"url":"https://cdn.bereal.network/Photos/owner/post/a.jpg"},"front":{"url":"https://cdn.bereal.network/Photos/owner/post/b.jpg"},"comments":[],"realmojis":[],"files":[]});
        let file = phone.join("one.json");
        fs::write(&file, x.to_string())?;
        let s = scan(&phone, Some(tmp.path()), None)?;
        assert_eq!(s.records.len(), 1);
        assert_eq!(s.info["matched"], 1);
        assert_eq!(s.records[0].raw["id"], "one");
        x["back"]["url"] = json!("https://cdn.bereal.network/Photos/other/post/a.jpg");
        fs::write(file, x.to_string())?;
        assert!(scan(&phone, Some(tmp.path()), None).is_err());
        Ok(())
    }
    fn stalled_avatar_body_is_retryable() -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let url = reqwest::Url::parse(&format!("http://{}/avatar", listener.local_addr()?))?;
        let (stop, hold) = std::sync::mpsc::channel::<()>();
        let server = std::thread::spawn(move || -> Result<()> {
            let (mut stream, _) = listener.accept()?;
            // An early response can be rejected as an unsolicited HTTP message.
            // Only stall the body after the client has sent its complete request.
            stream.set_read_timeout(Some(std::time::Duration::from_secs(3)))?;
            let mut request = BufReader::new(&stream);
            let mut line = String::new();
            loop {
                line.clear();
                ensure!(request.read_line(&mut line)? > 0, "Incomplete avatar request");
                if line == "\r\n" {
                    break;
                }
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\na")?;
            let _ = hold.recv_timeout(std::time::Duration::from_secs(5));
            Ok(())
        });
        tauri::async_runtime::block_on(async {
            let client = reqwest::Client::builder()
                .no_proxy()
                .read_timeout(std::time::Duration::from_millis(300))
                .timeout(std::time::Duration::from_secs(3))
                .build()?;
            let failure = get(&client, url, 100, GENERATION.load(SeqCst), "avatar", None)
                .await.err().context("expected a timeout")?;
            assert_eq!(failure.downcast_ref::<ImageProblem>().unwrap().kind, "timeout");
            Ok::<_, anyhow::Error>(())
        })?;
        drop(stop);
        server.join().unwrap()
    }

    fn conditional_photo_check() -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let url = reqwest::Url::parse(&format!("http://{}/avatar", listener.local_addr()?))?;
        let server = std::thread::spawn(move || -> Result<()> {
            for round in 0..2 {
                let (mut stream, _) = listener.accept()?;
                let headers = BufReader::new(&stream)
                    .lines()
                    .map_while(|line| line.ok())
                    .take_while(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                if round == 0 {
                    assert!(!headers.contains("if-none-match"));
                    stream.write_all(b"HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc")?;
                } else {
                    assert!(headers.contains("if-none-match: \"v1\""));
                    stream.write_all(b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n")?;
                }
            }
            Ok(())
        });
        tauri::async_runtime::block_on(async {
            let client = reqwest::Client::builder()
                .no_proxy()
                .timeout(std::time::Duration::from_secs(5))
                .build()?;
            let generation = GENERATION.load(SeqCst);
            let first = get(&client, url.clone(), 10, generation, "avatar", None)
                .await?
                .unwrap();
            assert_eq!(first.bytes, b"abc");
            assert!(get(
                &client,
                url,
                10,
                generation,
                "avatar",
                first.etag.as_deref()
            )
            .await?
            .is_none());
            Ok::<_, anyhow::Error>(())
        })?;
        server.join().unwrap()
    }

    #[test]
    fn import_roundtrip() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        ROOT.set(root.into()).unwrap();
        let folder = root.join("phone");
        fs::create_dir(&folder)?;
        let x = json!({"id":"a","takenAt":"2022-01-01T00:00:00Z","postedAt":"2022-01-01T00:00:03Z","files":["a_front.jpg","a_back.jpg"],"comments":[],"realmojis":[],"music":"A - B","extra":true});
        fs::write(folder.join("a.json"), x.to_string())?;
        fs::write(folder.join("duplicate.json"), x.to_string())?;
        fs::write(folder.join("bad.json"), "bad")?;
        fs::write(folder.join("a_front.jpg"), [1])?;
        let dir = root.join(hash("test"));
        assert!(check(&dir).is_err());
        ON.store(true, SeqCst);
        conditional_photo_check()?;
        stalled_avatar_body_is_retryable()?;
        assert!(local_file(&folder, "../bad.jpg").is_err());
        let s = scan(&folder, None, None)?;
        assert_eq!(s.info["duplicates"], 1);
        assert_eq!(s.info["missing"], 1);
        assert_eq!(s.info["issues"].as_array().unwrap().len(), 1);
        persist(&dir, &s)?;
        persist(&dir, &s)?;
        assert_eq!(activity(&open(&dir)?)?, vec![x]);
        assert_eq!(parser::parse_posts(&dir.join(DB))?.len(), 1);
        let parsed = parser::scan_archive(dir.to_str().unwrap())?;
        assert!(parsed.is_valid, "{:?}", parsed.validation_errors);
        let loaded = super::super::explorer::load_explorer_memories_inner(&dir, root, None, None)?;
        assert_eq!(loaded.total_count, 1);
        assert!(loaded.memories[0].secondary_path.is_some());
        assert_eq!(loaded.enhanced.unwrap()["events"][0]["id"], "a");
        let refresh = |token| {
            preview(
                folder.to_string_lossy().into_owned(),
                None,
                None,
                token,
                Some(dir.to_string_lossy().into_owned()),
                None,
            )
        };
        let unchanged = refresh(None)?;
        assert_eq!(unchanged["unchanged"], true);
        let mut updated = serde_json::from_slice::<V>(&fs::read(folder.join("a.json"))?)?;
        updated["comments"] =
            json!([{"username":"alex","postedAt":"2022-01-01T00:02:00Z","text":"test"}]);
        fs::write(folder.join("a.json"), updated.to_string())?;
        let report = refresh(None)?;
        assert_ne!(report["folderStamp"], unchanged["folderStamp"]);
        assert_eq!(report["commentsDelta"], 1);
        assert_eq!(report["changed"], 1);
        assert_eq!(report["unchanged"], false);
        refresh(Some(report["token"].as_str().unwrap().into()))?;
        assert_eq!(refresh(None)?["unchanged"], true);
        ON.store(false, SeqCst);
        assert!(library(&dir).is_err());
        assert!(parser::parse_posts(&dir.join(DB)).is_err());
        Ok(())
    }
    #[test]
    #[ignore = "Read-only local reference archive check"]
    fn local_reference() -> Result<()> {
        let dir = PathBuf::from(std::env::var("MORPHE_SAMPLE")?);
        let zip = PathBuf::from(std::env::var("GDPR_SAMPLE")?);
        let tmp = tempfile::tempdir()?;
        let mut archive = zip::ZipArchive::new(fs::File::open(zip)?)?;
        for key in ["posts.json", "memories.json", "friends.json", "user.json"] {
            std::io::copy(
                &mut archive.by_name(key)?,
                &mut fs::File::create(tmp.path().join(key))?,
            )?;
        }
        let s = scan(&dir, Some(tmp.path()), None)?;
        for k in [
            "total",
            "matched",
            "retained",
            "added",
            "missing",
            "duplicates",
            "issues",
            "reactions",
            "comments",
        ] {
            println!("{k} {}", s.info[k]);
        }
        assert_eq!(s.info["total"], 4062);
        assert_eq!(s.info["matched"], 2921);
        assert_eq!(s.info["reactions"], 8842);
        assert_eq!(s.info["comments"], 1653);
        Ok(())
    }
}
