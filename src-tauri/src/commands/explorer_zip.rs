use crate::commands::archive::zip_relative_path;
use crate::pipeline::{
    image_ops::compose_pip,
    parser,
    types::{MediaAsset, PipCorner},
};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Write},
    ops::Range,
    path::Path,
    sync::Arc,
};
use tauri::ipc::Channel;
use zip::ZipArchive;

type Archive = ZipArchive<BufReader<File>>;

#[derive(Serialize)]
pub struct Preview {
    photo: String,
    date: String,
}

fn open(input: &Path) -> Result<Archive> {
    Ok(ZipArchive::new(BufReader::with_capacity(
        512 * 1024,
        File::open(input)?,
    ))?)
}

pub(super) fn extract(
    input: &Path,
    destination: &Path,
    preview: Option<Channel<Preview>>,
) -> Result<()> {
    let source = input.metadata()?;
    let archive = open(input)?;
    let count = archive.len();
    let staging = tempfile::Builder::new()
        .prefix("extract-")
        .tempdir_in(destination.parent().unwrap_or(Path::new(".")))?;
    // Only send rendered JPEGs. The staging directory can disappear at any time.
    let importing = Arc::new(());
    if let Some(channel) = preview {
        let active = Arc::downgrade(&importing);
        let path = input.to_owned();
        tauri::async_runtime::spawn_blocking(move || {
            if let Ok(mut reader) = open(&path) {
                let _ = previews(
                    &mut reader,
                    || active.strong_count() > 0,
                    |item| channel.send(item).is_ok(),
                );
            }
        });
    }

    // Contiguous ranges keep each reader sequential. Avoid parallel writers for
    // aliases such as Photos/a and photos\A on case-insensitive filesystems.
    let mut names = HashSet::new();
    let parallel = count >= 96
        && archive
            .file_names()
            .filter_map(zip_relative_path)
            .all(|path| {
                names.insert(
                    path.components()
                        .collect::<std::path::PathBuf>()
                        .to_string_lossy()
                        .to_lowercase(),
                )
            });
    drop(names);
    if parallel {
        let third = count / 3;
        let dir = staging.path();
        std::thread::scope(|scope| -> Result<()> {
            let first = scope.spawn(|| unpack(open(input)?, dir, 0..third));
            let second = scope.spawn(|| unpack(open(input)?, dir, third..2 * third));
            unpack(archive, dir, 2 * third..count)?;
            for worker in [first, second] {
                worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Archive worker stopped"))??;
            }
            Ok(())
        })?;
    } else {
        unpack(archive, staging.path(), 0..count)?;
    }
    drop(importing);
    let current = input.metadata()?;
    ensure!(
        source.len() == current.len() && source.modified()? == current.modified()?,
        "The ZIP changed during extraction. Please reopen it."
    );
    // Publish only a complete extraction. Another import can win this race.
    match fs::rename(staging.path(), destination) {
        Ok(()) => Ok(()),
        Err(_) if destination.is_dir() => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn unpack(mut archive: Archive, staging: &Path, indices: Range<usize>) -> Result<()> {
    let mut dirs = HashSet::new();
    for index in indices {
        let mut entry = archive.by_index(index)?;
        let Some(relative) = zip_relative_path(entry.name()) else {
            continue;
        };
        let path = staging.join(relative);
        let dir = if entry.is_dir() {
            path.as_path()
        } else {
            path.parent().unwrap_or(staging)
        };
        if !dirs.contains(dir) {
            fs::create_dir_all(dir)?;
            dirs.insert(dir.to_owned());
        }
        if !entry.is_dir() {
            let mut writer = BufWriter::with_capacity(128 * 1024, File::create(path)?);
            std::io::copy(&mut entry, &mut writer)?;
            writer.flush()?;
        }
    }
    Ok(())
}

// Optional, bounded work on an independent reader. Missing or malformed preview
// media must never prevent the full import or delay publishing its cache.
fn previews(
    archive: &mut Archive,
    active: impl Fn() -> bool,
    mut send: impl FnMut(Preview) -> bool,
) -> Result<()> {
    let mut files = HashMap::new();
    for (index, name) in archive.file_names().enumerate() {
        if let Some(path) = zip_relative_path(name) {
            if let Some(file) = path.file_name() {
                files.insert(file.to_string_lossy().to_lowercase(), index);
            }
        }
    }
    const MAX_JSON: u64 = 16 * 1024 * 1024;
    let mut posts = Vec::new();
    for name in ["memories.json", "posts.json"] {
        if !active() {
            return Ok(());
        }
        let Some(&index) = files.get(name) else {
            continue;
        };
        let mut bytes = Vec::new();
        archive
            .by_index(index)?
            .take(MAX_JSON + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX_JSON, "Preview metadata too large");
        posts = super::parse_post_bytes(&bytes)?;
        if !posts.is_empty() {
            break;
        }
    }
    posts.sort_unstable_by(|a, b| b.0.taken_at.cmp(&a.0.taken_at));
    let mut load = |asset: &MediaAsset| {
        if !active() || asset.is_video() {
            return None;
        }
        let raw = asset.path.trim_start_matches('/').replace('\\', "/");
        let path = zip_relative_path(&raw)?;
        let name = path.file_name()?.to_str()?.to_lowercase();
        let index = archive
            .index_for_name(&raw)
            .or_else(|| files.get(&name).copied())?;
        parser::read_preview_image(archive.by_index(index).ok()?)
    };
    let mut sent = 0;
    for (post, _) in posts.into_iter().take(16) {
        if !active() {
            break;
        }
        let Some(mut image) = [post.primary.as_ref(), post.primary_placeholder.as_ref()]
            .into_iter()
            .flatten()
            .find_map(&mut load)
        else {
            continue;
        };
        if let Some(inset) = [post.secondary.as_ref(), post.secondary_placeholder.as_ref()]
            .into_iter()
            .flatten()
            .find_map(&mut load)
        {
            let Ok(pair) = compose_pip(image, inset, PipCorner::TopLeft) else {
                continue;
            };
            image = pair;
        }
        let Some(photo) = parser::preview_jpeg(&image) else {
            continue;
        };
        let date = post
            .date
            .as_deref()
            .and_then(|date| date.get(..10))
            .and_then(|day| chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
            .or_else(|| parser::parse_taken_at(&post.taken_at).map(|dt| dt.date_naive()))
            .map(|day| day.format("%-d %b %Y").to_string())
            .unwrap_or_default();
        if !active() || !send(Preview { photo, date }) {
            break;
        }
        sent += 1;
        if sent == 4 {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::write::SimpleFileOptions;

    #[test]
    #[ignore = "local disk benchmark for a fresh ZIP import"]
    fn time_first_preview_and_extraction() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("archive.zip");
        let mut zip = zip::ZipWriter::new(File::create(&input)?);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let image = image::RgbImage::from_fn(600, 800, |x, y| {
            image::Rgb([(x * y) as u8, (x + y) as u8, (x ^ y) as u8])
        });
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Jpeg)?;
        let mut posts = vec![];
        for i in 0..300 {
            for side in ["front", "back"] {
                zip.start_file(format!("Photos/{i}-{side}.jpg"), options)?;
                zip.write_all(bytes.get_ref())?;
            }
            posts.push(serde_json::json!({
                "takenAt":"2025-08-24T14:00:00Z",
                "primary":{"path":format!("Photos/{i}-back.jpg"),"mediaType":"image"},
                "secondary":{"path":format!("Photos/{i}-front.jpg"),"mediaType":"image"}
            }));
        }
        zip.start_file("memories.json", options)?;
        serde_json::to_writer(&mut zip, &posts)?;
        zip.finish()?;
        println!("ZIP bytes: {}", input.metadata()?.len());
        for parallel in [false, true, true, false, false, true] {
            let output = tempfile::tempdir_in(dir.path())?;
            let start = std::time::Instant::now();
            if parallel {
                let (tx, rx) = std::sync::mpsc::channel();
                let channel = Channel::new(move |_| {
                    let _ = tx.send(start.elapsed());
                    Ok(())
                });
                extract(&input, &output.path().join("extracted"), Some(channel))?;
                println!(
                    "parallel {:?}, first preview {:?}",
                    start.elapsed(),
                    rx.try_recv()
                );
            } else {
                unpack(open(&input)?, output.path(), 0..601)?;
                println!("serial {:?}", start.elapsed());
            }
        }
        Ok(())
    }

    #[test]
    fn previews_are_newest_first_and_bounded() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("photos.zip");
        let mut zip = zip::ZipWriter::new(File::create(&input)?);
        let options = SimpleFileOptions::default();
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(60, 80).write_to(&mut png, image::ImageFormat::Png)?;
        let mut posts = vec![];
        for day in 1..=6 {
            let name = format!("photo{day}.png");
            zip.start_file(format!("Export/Photos/{name}"), options)?;
            if day == 6 {
                zip.write_all(b"corrupt")?
            } else {
                zip.write_all(png.get_ref())?
            }
            posts.push(serde_json::json!({
                "takenAt":format!("2025-08-{day:02}T14:00:00Z"),
                "primary":{"path":format!("Photos/{name}"),"mediaType":"image"},
                "secondary":{"path":"Photos/photo1.png","mediaType":"image"}
            }));
        }
        zip.start_file("Export/MeMoRiEs.JSON", options)?;
        serde_json::to_writer(&mut zip, &serde_json::json!({"memories":posts}))?;
        zip.finish()?;
        let mut results = vec![];
        previews(
            &mut open(&input)?,
            || true,
            |p| {
                results.push(p);
                true
            },
        )?;
        assert_eq!(results.len(), 4);
        assert_eq!(results[0].date, "5 Aug 2025");
        assert!(results
            .iter()
            .all(|p| p.photo.starts_with("data:image/jpeg;base64,")));
        previews(&mut open(&input)?, || false, |_| panic!("left import"))?;
        Ok(())
    }

    #[test]
    fn failed_extraction_does_not_publish_partial_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("broken.zip");
        let mut zip = zip::ZipWriter::new(File::create(&input)?);
        for name in ["first.jpg", "Photos", "Photos/second.jpg"] {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(b"photo")?;
        }
        zip.finish()?;
        let dest = dir.path().join("out");
        assert!(extract(&input, &dest, None).is_err());
        assert!(!dest.exists());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn parallel_ranges_extract_every_file_and_skip_unsafe_names() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("archive.zip");
        let mut zip = zip::ZipWriter::new(File::create(&input)?);
        let options = SimpleFileOptions::default();
        for i in 0..101 {
            zip.start_file(format!("Photos/{i}.jpg"), options)?;
            write!(zip, "{i}")?;
        }
        zip.start_file("../outside", options)?;
        zip.write_all(b"invalid")?;
        zip.finish()?;
        let dest = dir.path().join("out");
        extract(&input, &dest, None)?;
        for i in 0..101 {
            assert_eq!(
                fs::read_to_string(dest.join(format!("Photos/{i}.jpg")))?,
                i.to_string()
            );
        }
        assert!(!dir.path().join("outside").exists());
        Ok(())
    }
}
