//! Publish completed exports without relying on a filename check made before rendering.
use anyhow::{bail, ensure, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Listener};

#[derive(Clone, Serialize)]
pub struct Prompt {
    id: String,
    pub kind: &'static str,
    pub path: PathBuf,
    pub conflicts: Vec<PathBuf>,
    pub unchanged: usize,
    pub new: usize,
}

impl Prompt {
    pub fn new(kind: &'static str, path: &Path) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            path: path.into(),
            conflicts: vec![],
            unchanged: 0,
            new: 0,
        }
    }

    pub fn ask(self, app: &AppHandle) -> Result<String> {
        let (send, receive) = mpsc::sync_channel(1);
        let event = format!("export-answer-{}", self.id);
        let listener = app.once(event, move |e| {
            let _ = send.send(serde_json::from_str::<String>(e.payload()).unwrap_or_default());
        });
        let answer = app
            .emit("export-question", &self)
            .ok()
            .and_then(|_| receive.recv_timeout(Duration::from_secs(1800)).ok());
        app.unlisten(listener);
        match answer.as_deref() {
            Some("keep" | "replace" | "again" | "open") => Ok(answer.unwrap()),
            _ => bail!(crate::job_output::CANCELLED),
        }
    }
}

pub fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

// Treat .pvt packages as one output, including their internal names and metadata.
fn snapshot(path: &Path) -> Result<Option<String>> {
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    if meta.is_file() {
        return digest(path).map(Some);
    }
    ensure!(
        meta.is_dir(),
        "Cannot replace a link or special file: {}",
        path.display()
    );
    let mut hash = Sha256::new();
    for entry in walkdir::WalkDir::new(path).sort_by_file_name().min_depth(1) {
        let entry = entry?;
        let name = entry
            .path()
            .strip_prefix(path)?
            .as_os_str()
            .as_encoded_bytes();
        hash.update(name.len().to_le_bytes());
        hash.update(name);
        if entry.file_type().is_file() {
            hash.update(digest(entry.path())?);
        } else {
            ensure!(
                entry.file_type().is_dir(),
                "Cannot replace a package containing links"
            );
        }
    }
    Ok(Some(format!("dir:{:x}", hash.finalize())))
}

fn numbered(path: &Path, index: usize) -> PathBuf {
    if index == 1 {
        return path.into();
    }
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!("_{index}"));
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    path.with_file_name(name)
}

// Hard links make the common same-volume case atomic. FAT and some network
// drives need an exclusive create instead. Never open a destination for truncation.
fn install(source: &Path, target: &Path) -> Result<()> {
    if source.is_dir() {
        fs::create_dir(target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            install(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else if fs::hard_link(source, target).is_err() {
        let mut from = fs::File::open(source)?;
        let mut to = fs::File::create_new(target)?;
        io::copy(&mut from, &mut to)?;
        to.sync_all()?;
        if let Ok(time) = from.metadata()?.modified() {
            let _ = to.set_modified(time);
        }
    }
    Ok(())
}

#[derive(Default, Debug)]
pub struct Published {
    pub paths: HashMap<PathBuf, PathBuf>,
    pub unchanged: usize,
    pub written: usize,
}

struct Group {
    sources: Vec<PathBuf>,
    targets: Vec<PathBuf>,
    previous: Vec<Option<String>>,
}

fn collect(source: &Path, target: &Path, groups: &mut Vec<Group>) -> Result<()> {
    if source.is_dir() && source.extension().is_none_or(|ext| ext != "pvt") {
        if let Ok(meta) = target.symlink_metadata() {
            ensure!(
                meta.is_dir(),
                "Choose a regular output folder: {}",
                target.display()
            );
        }
        let mut entries = fs::read_dir(source)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "mov") && path.with_extension("jpg").is_file()
            {
                continue;
            }
            collect(&path, &target.join(entry.file_name()), groups)?;
        }
    } else {
        let mut sources = vec![source.to_owned()];
        let mut targets = vec![target.to_owned()];
        if source.extension().is_some_and(|ext| ext == "jpg")
            && source.with_extension("mov").is_file()
        {
            sources.push(source.with_extension("mov"));
            targets.push(target.with_extension("mov"));
        }
        groups.push(Group {
            sources,
            targets,
            previous: vec![],
        });
    }
    Ok(())
}

pub fn publish(
    source: &Path,
    target: &Path,
    automatic_video: bool,
    ask: impl FnOnce(Prompt) -> Result<String>,
) -> Result<Published> {
    let mut groups = vec![];
    collect(source, target, &mut groups)?;
    let mut reserved: HashSet<_> = groups
        .iter()
        .flat_map(|g| g.targets.iter().cloned())
        .collect();
    let mut report = Published::default();
    let mut prompt = Prompt::new("conflict", target);
    let mut pending = vec![];
    for mut group in groups {
        if !automatic_video {
            group.previous = group
                .targets
                .iter()
                .map(|p| snapshot(p))
                .collect::<Result<_>>()?;
            if group.previous.iter().any(Option::is_some) {
                for (src, dst) in group.sources.iter().zip(&group.targets) {
                    if let Ok(meta) = dst.symlink_metadata() {
                        ensure!(
                            src.is_dir() == meta.is_dir(),
                            "File and folder names conflict at {}",
                            dst.display()
                        );
                    }
                }
                let current = group
                    .sources
                    .iter()
                    .map(|p| snapshot(p))
                    .collect::<Result<Vec<_>>>()?;
                // Also reuse an earlier Keep both copy on subsequent exports.
                let mut matched = None;
                for n in 1.. {
                    let candidates = group
                        .targets
                        .iter()
                        .map(|p| numbered(p, n))
                        .collect::<Vec<_>>();
                    if n > 1 && candidates.iter().any(|p| reserved.contains(p)) {
                        continue;
                    }
                    let previous = if n == 1 {
                        group.previous.clone()
                    } else {
                        candidates
                            .iter()
                            .map(|p| snapshot(p))
                            .collect::<Result<Vec<_>>>()?
                    };
                    if previous.iter().all(Option::is_none) {
                        break;
                    }
                    if previous == current {
                        matched = Some(candidates);
                        break;
                    }
                }
                if let Some(paths) = matched {
                    report.paths.extend(group.sources.into_iter().zip(paths));
                    report.unchanged += 1;
                    continue;
                }
                // A Live Photo is a single choice, but both names must be visible.
                prompt.conflicts.extend(group.targets.iter().zip(&group.previous)
                    .filter(|(_, old)| old.is_some()).map(|(path, _)| path.clone()));
            }
        }
        pending.push(group);
    }
    prompt.unchanged = report.unchanged;
    prompt.new = pending.iter().filter(|group| group.previous.iter().all(Option::is_none)).count();
    let replace = !prompt.conflicts.is_empty() && ask(prompt)? == "replace";
    for group in pending {
        let conflict = group.previous.iter().any(Option::is_some);
        let paths = if automatic_video || (conflict && !replace) {
            let first = if automatic_video { 1 } else { 2 };
            let mut n = first;
            loop {
                let paths = group
                    .targets
                    .iter()
                    .map(|p| numbered(p, n))
                    .collect::<Vec<_>>();
                if paths.iter().all(|p| {
                    (n == 1 || !reserved.contains(p))
                        && p.symlink_metadata()
                            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
                }) {
                    break paths;
                }
                n += 1;
                ensure!(n < 100000, "Cannot find an available output filename");
            }
        } else {
            group.targets.clone()
        };
        reserved.extend(paths.iter().cloned());
        for path in &paths {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
        }
        if replace && conflict {
            // Confirm the actual moved entries still match the approved snapshot.
            // A concurrent change must never be removed with the staging folder.
            let mut backups = Vec::new();
            let result = (|| -> Result<()> {
                for (path, old) in paths.iter().zip(&group.previous) {
                    ensure!(
                        snapshot(path)? == *old,
                        "File changed during confirmation: {}",
                        path.display()
                    );
                    if old.is_none() {
                        continue;
                    }
                    let backup = source
                        .parent()
                        .unwrap()
                        .join(format!("backup-{}", uuid::Uuid::new_v4()));
                    fs::rename(path, &backup)?;
                    backups.push((backup.clone(), path));
                    ensure!(
                        snapshot(&backup)? == *old,
                        "File changed during replacement: {}",
                        path.display()
                    );
                }
                for (src, dst) in group.sources.iter().zip(&paths) {
                    install(src, dst)?;
                }
                Ok(())
            })();
            if let Err(error) = result {
                for (backup, original) in backups {
                    // Leave a recovery copy in staging if the name was reclaimed.
                    let _ = install(&backup, original);
                }
                return Err(error);
            }
        } else {
            for (src, dst) in group.sources.iter().zip(&paths) {
                install(src, dst)?;
            }
        }
        report.paths.extend(group.sources.into_iter().zip(paths));
        report.written += 1;
    }
    Ok(report)
}
pub fn remember_video(cache: &Path, video: &Path) -> Result<()> {
    fs::create_dir_all(cache.parent().unwrap())?;
    fs::write(cache, serde_json::to_vec(&(video, digest(video)?))?)?;
    Ok(())
}

pub fn matching_video(cache: &Path, destination: &Path) -> Option<PathBuf> {
    let (path, expected): (PathBuf, String) =
        serde_json::from_slice(&fs::read(cache).ok()?).ok()?;
    if path.parent() != destination.parent()
        || path.extension() != destination.extension()
        || !path.symlink_metadata().ok()?.is_file()
    {
        return None;
    }
    (digest(&path).ok()? == expected).then_some(path)
}

// Receipts are optional. A missing source, changed setting or edited output
// falls through to normal rendering and the final byte comparison.
pub struct Receipt(PathBuf);

impl Receipt {
    pub fn for_inputs(
        app: &AppHandle,
        settings: impl Serialize,
        files: impl Iterator<Item = PathBuf>,
        cancelled: impl Fn() -> bool,
    ) -> Option<Self> {
        use tauri::Manager;
        let mut hash = Sha256::new();
        hash.update(env!("CARGO_PKG_VERSION"));
        hash.update(serde_json::to_vec(&settings).ok()?);
        for file in files {
            if cancelled() {
                return None;
            }
            hash.update(digest(&file).ok()?);
        }
        Some(Self(
            app.path()
                .app_local_data_dir()
                .ok()?
                .join("photo-exports")
                .join(format!("{:x}.json", hash.finalize())),
        ))
    }

    pub fn verified<T: serde::de::DeserializeOwned>(
        &self,
        cancelled: impl Fn() -> bool,
    ) -> Option<T> {
        let (result, outputs): (T, Vec<(PathBuf, String)>) =
            serde_json::from_slice(&fs::read(&self.0).ok()?).ok()?;
        if outputs.is_empty() {
            return None;
        }
        for (path, expected) in outputs {
            if cancelled() || snapshot(&path).ok()?? != expected {
                return None;
            }
        }
        Some(result)
    }

    pub fn save(
        &self,
        result: &impl Serialize,
        paths: impl Iterator<Item = PathBuf>,
    ) -> Result<()> {
        let mut outputs = Vec::new();
        for path in paths {
            let Some(hash) = snapshot(&path)? else {
                return Ok(());
            };
            outputs.push((path, hash));
        }
        if !outputs.is_empty() {
            fs::create_dir_all(self.0.parent().unwrap())?;
            fs::write(&self.0, serde_json::to_vec(&(result, outputs))?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let stage = root.path().join("job/output");
        let dest = root.path().join("photos");
        fs::create_dir_all(&stage).unwrap();
        fs::create_dir(&dest).unwrap();
        (root, stage, dest)
    }

    #[test]
    fn receipts_reject_missing_or_changed_outputs() -> Result<()> {
        let (root, _, dest) = setup();
        let cache = Receipt(root.path().join("receipt.json"));
        let path = dest.join("photo.jpg");
        fs::write(&path, "before")?;
        cache.save(&42, [path.clone()].into_iter())?;
        assert_eq!(cache.verified::<usize>(|| false), Some(42));
        assert_eq!(cache.verified::<usize>(|| true), None);
        fs::write(&path, "edited")?;
        assert_eq!(cache.verified::<usize>(|| false), None);
        fs::remove_file(path)?;
        assert_eq!(cache.verified::<usize>(|| false), None);
        Ok(())
    }

    #[test]
    fn mixed_batch_only_prompts_for_different_outputs_and_reuses_copies() -> Result<()> {
        let (_root, stage, dest) = setup();
        for name in ["a.jpg", "b.jpg", "c.jpg"] {
            fs::write(stage.join(name), name)?;
        }
        fs::write(dest.join("a.jpg"), "a.jpg")?;
        fs::write(dest.join("b.jpg"), "edited")?;
        let result = publish(&stage, &dest, false, |q| {
            assert_eq!(q.conflicts, [dest.join("b.jpg")]);
            assert_eq!((q.new, q.unchanged), (1, 1));
            Ok("keep".into())
        })?;
        assert_eq!((result.written, result.unchanged), (2, 1));
        assert_eq!(fs::read(dest.join("b.jpg"))?, b"edited");
        assert_eq!(fs::read(dest.join("b_2.jpg"))?, b"b.jpg");
        let second = publish(&stage, &dest, false, |_| panic!("unexpected prompt"))?;
        assert_eq!((second.written, second.unchanged), (0, 3));
        Ok(())
    }

    #[test]
    fn no_overwrite_on_cancel_or_change_after_prompt() -> Result<()> {
        let (_root, stage, dest) = setup();
        let existing = dest.join("file.zip");
        let next = stage.join("file.zip");
        fs::write(&existing, "old")?;
        fs::write(&next, "new")?;
        assert!(publish(&next, &existing, false, |_| bail!("cancel")).is_err());
        assert_eq!(fs::read(&existing)?, b"old");
        assert!(publish(&next, &existing, false, |_| {
            fs::write(&existing, "edited after prompt")?;
            Ok("replace".into())
        })
        .is_err());
        assert_eq!(fs::read(&existing)?, b"edited after prompt");
        publish(&next, &existing, false, |_| Ok("replace".into()))?;
        assert_eq!(fs::read(existing)?, b"new");
        Ok(())
    }

    #[test]
    fn new_file_created_during_confirmation_is_never_replaced() -> Result<()> {
        let (_root, stage, dest) = setup();
        fs::write(stage.join("a.jpg"), "staged")?;
        fs::write(stage.join("b.jpg"), "different")?;
        fs::write(dest.join("b.jpg"), "original")?;
        assert!(publish(&stage, &dest, false, |_| {
            fs::write(dest.join("a.jpg"), "unrelated")?;
            Ok("replace".into())
        })
        .is_err());
        assert_eq!(fs::read(dest.join("a.jpg"))?, b"unrelated");
        Ok(())
    }

    #[test]
    fn pairs_and_packages_get_consistent_suffixes() -> Result<()> {
        let (_root, stage, dest) = setup();
        for p in [&stage, &dest] {
            fs::create_dir(p.join("photo.pvt"))?;
            fs::write(p.join("photo.pvt/info"), p.to_string_lossy().as_bytes())?;
            fs::write(p.join("photo.jpg"), "same")?;
            fs::write(p.join("photo.mov"), p.to_string_lossy().as_bytes())?;
        }
        fs::write(dest.join("photo_2.mov"), "reserved")?;
        let result = publish(&stage, &dest, false, |q| {
            assert_eq!(q.conflicts.len(), 3);
            assert!(q.conflicts.contains(&dest.join("photo.mov")));
            Ok("keep".into())
        })?;
        assert_eq!(result.written, 2);
        for name in ["photo_3.jpg", "photo_3.mov", "photo_2.pvt/info"] {
            assert!(dest.join(name).exists());
        }
        assert_eq!(fs::read(dest.join("photo_2.mov"))?, b"reserved");
        Ok(())
    }

    #[test]
    fn automatic_video_uses_next_free_name_and_detects_external_edits() -> Result<()> {
        let (root, stage, dest) = setup();
        let video = stage.join("recap.mp4");
        let target = dest.join("recap.mp4");
        fs::write(&video, "render")?;
        fs::write(&target, "original")?;
        fs::write(dest.join("recap_2.mp4"), "earlier")?;
        let result = publish(&video, &target, true, |_| {
            panic!("automatic names do not replace")
        })?;
        let actual = &result.paths[&video];
        assert_eq!(actual, &dest.join("recap_3.mp4"));
        assert_eq!(fs::read(&target)?, b"original");
        let cache = root.path().join("receipt");
        remember_video(&cache, actual)?;
        assert_eq!(matching_video(&cache, &target).as_ref(), Some(actual));
        fs::write(actual, "edited")?;
        assert!(matching_video(&cache, &target).is_none());
        Ok(())
    }
}
