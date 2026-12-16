use crate::pipeline::video_ops::{bounded_output, bounded_output_until};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use img_parts::{jpeg::Jpeg, ImageEXIF};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

use crate::pipeline::types::Location;

const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Helper to create a Command that does NOT pop up a command prompt window on Windows.
pub fn silent_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Detect ExifTool executable in PATH, application bundle, or common system paths.
pub fn detect_exiftool() -> Option<PathBuf> {
    // 1. Query system PATH for absolute binary location
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = bounded_output(silent_command("where.exe").arg("exiftool"), 10) {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if let Some(first_line) = stdout.lines().next() {
                    let p = PathBuf::from(first_line.trim());
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = bounded_output(silent_command("which").arg("exiftool"), 10) {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if let Some(first_line) = stdout.lines().next() {
                    let p = PathBuf::from(first_line.trim());
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }

    // 2. Check known standard Windows installation directories
    #[cfg(target_os = "windows")]
    {
        let mut candidates = vec![
            PathBuf::from("C:\\Program Files\\exiftool\\exiftool.exe"),
            PathBuf::from("C:\\Program Files (x86)\\exiftool\\exiftool.exe"),
            PathBuf::from("C:\\exiftool\\exiftool.exe"),
            PathBuf::from("C:\\Windows\\exiftool.exe"),
        ];
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local_app_data).join("Programs\\exiftool\\exiftool.exe"));
        }
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            candidates.push(PathBuf::from(user_profile).join("scoop\\shims\\exiftool.exe"));
        }
        for p in candidates {
            if p.exists() {
                return Some(p);
            }
        }
    }
    // 3. Check known Unix / macOS paths
    #[cfg(not(target_os = "windows"))]
    {
        let candidates = [
            "/usr/local/bin/exiftool",
            "/opt/homebrew/bin/exiftool",
            "/usr/bin/exiftool",
        ];
        for c in candidates {
            let p = PathBuf::from(c);
            if p.exists() {
                return Some(p);
            }
        }
    }

    // 4. Fallback check if directly runnable via PATH
    if let Ok(output) = bounded_output(silent_command("exiftool").arg("-ver"), 10) {
        if output.status.success() {
            return Some(PathBuf::from("exiftool"));
        }
    }

    None
}

/// Batch extract GPS coordinates (lat, lon) for a list of image files using ExifTool in a single process.
pub fn extract_gps_batch(
    exiftool_path: &Path,
    paths: &[PathBuf],
    is_cancelled: impl Fn() -> bool,
) -> std::collections::HashMap<PathBuf, (f64, f64)> {
    let mut map = std::collections::HashMap::new();
    if paths.is_empty() || is_cancelled() {
        return map;
    }

    let temp_file = std::env::temp_dir().join(format!("bereal_gps_{}.args", uuid::Uuid::new_v4()));
    let file_content = paths
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("\n");

    if std::fs::write(&temp_file, file_content).is_err() {
        return map;
    }

    let output = bounded_output_until(silent_command(exiftool_path)
        .arg("-@")
        .arg(&temp_file)
        .arg("-GPSLatitude")
        .arg("-GPSLongitude")
        .arg("-n")
        .arg("-j")
        .arg("-q"), 60, is_cancelled);

    let _ = std::fs::remove_file(&temp_file);

    if let Ok(out) = output {
        if out.status.success() {
            if let Ok(json_arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) {
                for item in json_arr {
                    if let (Some(src), Some(lat), Some(lon)) = (
                        item["SourceFile"].as_str(),
                        item["GPSLatitude"].as_f64(),
                        item["GPSLongitude"].as_f64(),
                    ) {
                        map.insert(PathBuf::from(src), (lat, lon));
                    }
                }
            }
        }
    }

    map
}

/// Write comprehensive metadata using ExifTool with 100% Windows Explorer, macOS, and Cloud Photo parity.
pub fn write_metadata_exiftool(
    exiftool_path: &Path,
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    is_video: bool,
    apple_asset_id: Option<&str>,
) -> Result<()> {
    write_metadata_exiftool_with_options(
        exiftool_path,
        path,
        datetime,
        location,
        caption,
        ExifToolOptions { is_video, apple_asset_id, adjust_timezone: true, fallback_timezone: None },
    )
}

pub struct ExifToolOptions<'a> {
    pub is_video: bool,
    pub apple_asset_id: Option<&'a str>,
    pub adjust_timezone: bool,
    pub fallback_timezone: Option<&'a str>,
}

pub fn write_metadata_exiftool_with_options(
    exiftool_path: &Path,
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    options: ExifToolOptions<'_>,
) -> Result<()> {
    let ExifToolOptions { is_video, apple_asset_id, adjust_timezone, fallback_timezone } = options;
    let mut cmd = silent_command(exiftool_path);
    cmd.args(exiftool_metadata_args(datetime, location, caption, is_video, apple_asset_id, adjust_timezone, fallback_timezone));
    cmd.arg(path);

    let output = bounded_output(&mut cmd, 30).with_context(|| format!("Failed to run ExifTool on {}", path.display()))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        log::warn!("ExifTool note on {}: {}", path.display(), err);
    }

    // Explicitly synchronize filesystem creation/modification timestamps
    let ft = filetime::FileTime::from_unix_time(datetime.timestamp(), 0);
    let _ = filetime::set_file_times(path, ft, ft);

    Ok(())
}

fn exiftool_metadata_args(
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    is_video: bool,
    apple_asset_id: Option<&str>,
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> Vec<String> {
    let localized = crate::pipeline::timezone::localize_post_time_with_fallback(datetime, location, adjust_timezone, fallback_timezone);
    let date_str = &localized.exif_date_str;
    let date_sub_str = &localized.exif_date_sub_str;
    let tz_str = &localized.offset_str;

    let mut args = Vec::new();
    let mut arg = |value: &str| args.push(value.to_owned());
    arg("-overwrite_original");
    arg("-m");
    arg(&format!("-AllDates={}", date_str));
    arg(&format!("-DateTimeOriginal={}", date_sub_str));
    arg(&format!("-CreateDate={}", date_sub_str));
    arg(&format!("-ModifyDate={}", date_sub_str));
    arg(&format!("-OffsetTime={}", tz_str));
    arg(&format!("-OffsetTimeOriginal={}", tz_str));
    arg(&format!("-OffsetTimeDigitized={}", tz_str));
    arg(&format!("-FileCreateDate={}", date_str));
    arg(&format!("-FileModifyDate={}", date_str));

    if is_video {
        arg(&format!("-QuickTime:CreateDate={}", date_str));
        arg(&format!("-QuickTime:ModifyDate={}", date_str));
        arg(&format!("-TrackCreateDate={}", date_str));
        arg(&format!("-MediaCreateDate={}", date_str));
    }

    if let Some(asset_id) = apple_asset_id {
        if is_video {
            arg(&format!("-ContentIdentifier={}", asset_id));
            arg(&format!("-Keys:ContentIdentifier={}", asset_id));
        } else {
            arg(&format!("-ContentIdentifier={}", asset_id));
            arg(&format!("-MakerApple:ContentIdentifier={}", asset_id));
        }
    }

    if let Some(loc) = location {
        let lat = loc.latitude;
        let lon = loc.longitude;
        let lat_ref = if lat >= 0.0 { "N" } else { "S" };
        let lon_ref = if lon >= 0.0 { "E" } else { "W" };
        arg(&format!("-GPSLatitude={}", lat.abs()));
        arg(&format!("-GPSLatitudeRef={}", lat_ref));
        arg(&format!("-GPSLongitude={}", lon.abs()));
        arg(&format!("-GPSLongitudeRef={}", lon_ref));
        arg(&format!("-GPSPosition={}, {}", lat, lon));
    }

    if let Some(c) = caption {
        if !c.trim().is_empty() {
            arg(&format!("-ImageDescription={}", c));
            arg(&format!("-Caption-Abstract={}", c));
            arg(&format!("-Description={}", c));
            arg(&format!("-Title={}", c));
            arg(&format!("-XPComment={}", c));
            arg(&format!("-XPSubject={}", c));
            arg(&format!("-UserComment={}", c));
        }
    }
    arg("-Source=BeReal app");
    arg("-Software=BeReal Studio");
    arg("-CreatorTool=BeReal Studio");
    arg("-OriginatingProgram=BeReal Studio");

    args
}

pub(crate) struct MetadataWrite {
    pub path: PathBuf,
    pub datetime: DateTime<Utc>,
    pub location: Option<Location>,
    pub caption: Option<String>,
    pub is_video: bool,
    pub capture_timezone: Option<String>,
}

/// Each ExifTool -execute block retains that file's own metadata. Reuse one
/// process for the whole chunk, with the direct path for arguments that cannot
/// be represented in an argfile and for failed batches.
pub(crate) fn write_metadata_batch(
    exiftool_path: &Path,
    writes: &[MetadataWrite],
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> Vec<String> {
    use std::io::Write;
    let mut pending = Vec::with_capacity(writes.len());
    let mut args = Vec::new();
    let mut direct = Vec::new();

    for write in writes {
        let block = exiftool_metadata_args(
            &write.datetime, write.location.as_ref(), write.caption.as_deref(),
            write.is_video, None, adjust_timezone, write.capture_timezone.as_deref().or(fallback_timezone),
        );
        let path = std::path::absolute(&write.path).ok();
        let path = path.as_deref().and_then(Path::to_str);
        if let Some(path) = path.filter(|path| !path.contains(['\r', '\n']) && block.iter().all(|arg| !arg.contains(['\r', '\n']))) {
            for arg in block {
                args.extend_from_slice(arg.as_bytes());
                args.push(b'\n');
            }
            let _ = writeln!(args, "-charset\nfilename=UTF8\n{path}\n-execute");
            pending.push(write);
        } else {
            direct.push(write);
        }
    }

    if !pending.is_empty() {
        let argfile = std::env::temp_dir().join(format!("bereal_metadata_{}.args", uuid::Uuid::new_v4()));
        let output = (|| {
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&argfile)?;
            file.write_all(&args)?;
            drop(file);
            bounded_output(silent_command(exiftool_path).arg("-@").arg(&argfile), 60)
        })();
        let _ = std::fs::remove_file(&argfile);
        if output.is_ok_and(|output| output.status.success()
            && String::from_utf8_lossy(&output.stdout).matches("1 image files updated").count() == pending.len())
        {
            for write in pending {
                let time = filetime::FileTime::from_unix_time(write.datetime.timestamp(), 0);
                let _ = filetime::set_file_times(&write.path, time, time);
            }
        } else {
            direct.extend(pending);
        }
    }

    direct.into_iter().filter_map(|write| {
        write_metadata_exiftool_with_options(
            exiftool_path, &write.path, &write.datetime, write.location.as_ref(),
            write.caption.as_deref(),
            ExifToolOptions {
                is_video: write.is_video, apple_asset_id: None, adjust_timezone,
                fallback_timezone: write.capture_timezone.as_deref().or(fallback_timezone),
            },
        ).err().map(|err| format!("EXIF write error for {}: {err}", write.path.display()))
    }).collect()
}

/// Write combined EXIF and IPTC metadata to a file in-place and synchronize filesystem timestamps.
pub fn write_metadata(
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
) -> Result<()> {
    write_metadata_full(path, datetime, location, caption, None, true, None)
}

/// Write combined EXIF (with optional Apple MakerNote asset identifier) and IPTC metadata in-place.
pub fn write_metadata_with_apple_id(
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    apple_asset_id: Option<&str>,
    fallback_timezone: Option<&str>,
) -> Result<()> {
    write_metadata_full(path, datetime, location, caption, apple_asset_id, true, fallback_timezone)
}

/// Write full metadata with explicit adjust_timezone parameter and optional fallback timezone.
pub fn write_metadata_full(
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    apple_asset_id: Option<&str>,
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> Result<()> {
    // ExifTool cannot create an Apple MakerNote in a normal JPEG.
    if apple_asset_id.is_none() {
        if let Some(exiftool) = detect_exiftool() {
            let is_video = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("mov"));
            return write_metadata_exiftool_with_options(
                &exiftool, path, datetime, location, caption,
                ExifToolOptions { is_video, apple_asset_id: None, adjust_timezone, fallback_timezone },
            );
        }
    }

    write_native_metadata(path, datetime, location, caption, apple_asset_id, adjust_timezone, fallback_timezone)
}

pub(crate) fn write_native_metadata(
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    caption: Option<&str>,
    apple_asset_id: Option<&str>,
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> Result<()> {
    let is_video = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("mov"));
    if is_video {
        let ft = filetime::FileTime::from_unix_time(datetime.timestamp(), 0);
        let _ = filetime::set_file_times(path, ft, ft);
        return Ok(());
    }

    let data = std::fs::read(path)
        .with_context(|| format!("Cannot read {}", path.display()))?;
    let mut jpeg = Jpeg::from_bytes(data.into())
        .with_context(|| "Not a valid JPEG file")?;

    // 1. Build and set EXIF APP1 (with Apple MakerNote if asset ID provided)
    let dimensions = image::image_dimensions(path).ok();
    let exif_bytes = build_exif_bytes_with_dimensions(datetime, location, caption, apple_asset_id, dimensions, adjust_timezone, fallback_timezone);
    jpeg.set_exif(Some(exif_bytes.into()));

    // 2. Build and inject IPTC APP13
    let iptc_bytes = build_iptc_bytes(caption, "BeReal app", "BeReal Studio");
    let segments = jpeg.segments_mut();
    segments.retain(|s| s.marker() != img_parts::jpeg::markers::APP13);
    let app13 = img_parts::jpeg::JpegSegment::new_with_contents(
        img_parts::jpeg::markers::APP13,
        iptc_bytes.into(),
    );
    let insert_pos = segments
        .iter()
        .position(|s| s.marker() == img_parts::jpeg::markers::APP1)
        .map(|i| i + 1)
        .unwrap_or(1);
    segments.insert(insert_pos, app13);

    // 3. Write out modified JPEG
    let out = std::fs::File::create(path)
        .with_context(|| format!("Cannot write {}", path.display()))?;
    jpeg.encoder().write_to(out)?;

    // 4. Synchronize filesystem creation & modification timestamps
    let ft = filetime::FileTime::from_unix_time(datetime.timestamp(), 0);
    let _ = filetime::set_file_times(path, ft, ft);

    Ok(())
}

/// Write EXIF metadata (date, GPS, description) to a JPEG file in-place.
pub fn write_exif(
    path: &Path,
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    description: Option<&str>,
) -> Result<()> {
    let data = std::fs::read(path)
        .with_context(|| format!("Cannot read {}", path.display()))?;
    let mut jpeg = Jpeg::from_bytes(data.into())
        .with_context(|| "Not a valid JPEG file")?;

    let exif_bytes = build_exif_bytes(datetime, location, description);
    jpeg.set_exif(Some(exif_bytes.into()));

    let out = std::fs::File::create(path)
        .with_context(|| format!("Cannot write {}", path.display()))?;
    jpeg.encoder().write_to(out)?;

    let ft = filetime::FileTime::from_unix_time(datetime.timestamp(), 0);
    let _ = filetime::set_file_times(path, ft, ft);

    Ok(())
}

/// Write IPTC metadata (caption, source info) to a JPEG file in-place.
pub fn write_iptc(path: &Path, caption: Option<&str>, source: &str, program: &str) -> Result<()> {
    let iptc_bytes = build_iptc_bytes(caption, source, program);

    let data = std::fs::read(path)
        .with_context(|| format!("Cannot read {}", path.display()))?;
    let mut jpeg = Jpeg::from_bytes(data.into())
        .with_context(|| "Not a valid JPEG")?;

    let segments = jpeg.segments_mut();
    segments.retain(|s| s.marker() != img_parts::jpeg::markers::APP13);
    let app13 = img_parts::jpeg::JpegSegment::new_with_contents(
        img_parts::jpeg::markers::APP13,
        iptc_bytes.into(),
    );
    let insert_pos = segments
        .iter()
        .position(|s| s.marker() == img_parts::jpeg::markers::APP1)
        .map(|i| i + 1)
        .unwrap_or(1);
    segments.insert(insert_pos, app13);

    let out = std::fs::File::create(path)?;
    jpeg.encoder().write_to(out)?;
    Ok(())
}

/// Build an IPTC-IIM APP13 segment payload.
/// Format: "Photoshop 3.0\0" + 8BIM resource block + IPTC records
fn build_iptc_bytes(caption: Option<&str>, source: &str, program: &str) -> Vec<u8> {
    let mut iptc_records: Vec<u8> = Vec::new();

    // Each IPTC record: 0x1C + dataset_num + record_num + length (2 bytes BE) + data
    let mut write_record = |dataset: u8, record: u8, data: &[u8]| {
        let safe_data = if data.len() > 65530 { &data[..65530] } else { data };
        iptc_records.push(0x1C);
        iptc_records.push(dataset);
        iptc_records.push(record);
        let len = safe_data.len() as u16;
        iptc_records.extend_from_slice(&len.to_be_bytes());
        iptc_records.extend_from_slice(safe_data);
    };

    if let Some(cap) = caption {
        if !cap.is_empty() {
            write_record(2, 120, cap.as_bytes()); // Caption/Abstract
        }
    }
    if !source.is_empty() {
        write_record(2, 115, source.as_bytes()); // Source
    }
    if !program.is_empty() {
        write_record(2, 65, program.as_bytes()); // Originating Program
    }

    // Wrap in 8BIM IPTC resource block
    let mut block: Vec<u8> = Vec::new();
    block.extend_from_slice(b"8BIM");
    block.extend_from_slice(&0x0404u16.to_be_bytes()); // IPTC-NAA resource
    block.extend_from_slice(b"\0\0"); // Pascal string (empty)
    let records_len = iptc_records.len() as u32;
    block.extend_from_slice(&records_len.to_be_bytes());
    block.extend_from_slice(&iptc_records);
    if !iptc_records.len().is_multiple_of(2) {
        block.push(0); // Pad to even
    }

    // Full APP13 payload
    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(b"Photoshop 3.0\0");
    payload.extend(block);
    payload
}

// ─── Compliant EXIF TIFF Builder ─────────────────────────────────────────────

struct TiffEntry {
    tag: u16,
    typ: u16, // 2 = ASCII, 4 = LONG, 5 = RATIONAL, 7 = UNDEFINED
    data: Vec<u8>,
}

struct ExifWriter {
    ifd0_entries: Vec<TiffEntry>,
    exif_entries: Vec<TiffEntry>,
    gps_lat: Option<(char, u32, u32, u32, u32, u32, u32)>, // (ref, deg_n, deg_d, min_n, min_d, sec_n, sec_d)
    gps_lon: Option<(char, u32, u32, u32, u32, u32, u32)>,
}

impl ExifWriter {
    fn new() -> Self {
        Self {
            ifd0_entries: Vec::new(),
            exif_entries: Vec::new(),
            gps_lat: None,
            gps_lon: None,
        }
    }

    fn add_ascii_ifd0(&mut self, tag: u16, value: &str) {
        let mut data = value.as_bytes().to_vec();
        data.push(0);
        self.ifd0_entries.push(TiffEntry { tag, typ: 2, data });
    }

    fn add_ascii_exif(&mut self, tag: u16, value: &str) {
        let mut data = value.as_bytes().to_vec();
        data.push(0);
        self.exif_entries.push(TiffEntry { tag, typ: 2, data });
    }

    fn add_short_ifd0(&mut self, tag: u16, value: u16) {
        self.ifd0_entries.push(TiffEntry { tag, typ: 3, data: value.to_le_bytes().to_vec() });
    }

    fn add_short_exif(&mut self, tag: u16, value: u16) {
        self.exif_entries.push(TiffEntry { tag, typ: 3, data: value.to_le_bytes().to_vec() });
    }

    fn add_long_exif(&mut self, tag: u16, value: u32) {
        self.exif_entries.push(TiffEntry { tag, typ: 4, data: value.to_le_bytes().to_vec() });
    }

    fn add_undefined_exif(&mut self, tag: u16, data: &[u8]) {
        self.exif_entries.push(TiffEntry { tag, typ: 7, data: data.to_vec() });
    }

    fn add_resolution(&mut self) {
        let dpi = [72u32.to_le_bytes(), 1u32.to_le_bytes()].concat();
        self.ifd0_entries.push(TiffEntry { tag: 0x011A, typ: 5, data: dpi.clone() });
        self.ifd0_entries.push(TiffEntry { tag: 0x011B, typ: 5, data: dpi });
        self.add_short_ifd0(0x0128, 2);
        self.add_short_ifd0(0x0213, 1);
    }

    fn add_user_comment(&mut self, text: &str) {
        let mut data = Vec::with_capacity(8 + text.len());
        data.extend_from_slice(b"ASCII\0\0\0");
        data.extend_from_slice(text.as_bytes());
        self.exif_entries.push(TiffEntry { tag: 0x9286, typ: 7, data });
    }

    fn add_apple_maker_note(&mut self, asset_id: &str) {
        // Apple MakerNotes have a 14-byte header and a big-endian IFD.
        // The IFD value offsets start at the beginning of this blob.
        let mut maker_note = b"Apple iOS\0\0\x01MM".to_vec();
        let num_entries = 1u16;
        maker_note.extend_from_slice(&num_entries.to_be_bytes());

        let tag = 0x0011u16; // 17: ContentIdentifier
        let typ = 2u16;      // ASCII
        let count = (asset_id.len() + 1) as u32;
        let val_or_offset = 32u32; // 14-byte header + 2-byte count + 12-byte entry + 4-byte next IFD
        maker_note.extend_from_slice(&tag.to_be_bytes());
        maker_note.extend_from_slice(&typ.to_be_bytes());
        maker_note.extend_from_slice(&count.to_be_bytes());
        maker_note.extend_from_slice(&val_or_offset.to_be_bytes());
        maker_note.extend_from_slice(&0u32.to_be_bytes()); // Next IFD = 0
        maker_note.extend_from_slice(asset_id.as_bytes());
        maker_note.push(0); // null-terminated

        self.exif_entries.push(TiffEntry {
            tag: 0x927C, // MakerNote tag in EXIF IFD
            typ: 7,      // UNDEFINED
            data: maker_note,
        });
    }

    fn add_gps(&mut self, lat: f64, lon: f64) {
        let lat_ref = if lat >= 0.0 { 'N' } else { 'S' };
        let lon_ref = if lon >= 0.0 { 'E' } else { 'W' };

        let to_dms = |coord: f64| -> (u32, u32, u32, u32, u32, u32) {
            let abs = coord.abs();
            let deg = abs.floor() as u32;
            let min_float = (abs - deg as f64) * 60.0;
            let min = min_float.floor() as u32;
            let sec_float = (min_float - min as f64) * 60.0;
            let sec = (sec_float * 1000.0).round() as u32;
            (deg, 1, min, 1, sec, 1000)
        };

        let (ld, ld_d, lm, lm_d, ls, ls_d) = to_dms(lat);
        self.gps_lat = Some((lat_ref, ld, ld_d, lm, lm_d, ls, ls_d));

        let (od, od_d, om, om_d, os, os_d) = to_dms(lon);
        self.gps_lon = Some((lon_ref, od, od_d, om, om_d, os, os_d));
    }

    fn build(&mut self) -> Vec<u8> {
        // Standard software identifier
        self.add_ascii_ifd0(0x0131, "BeReal Studio");

        // Sort entries by tag ID ascending (TIFF standard compliance)
        self.ifd0_entries.sort_by_key(|e| e.tag);
        self.exif_entries.sort_by_key(|e| e.tag);

        let mut buf = Vec::new();
        // 1. TIFF Header (Little-Endian "II")
        buf.extend_from_slice(b"II");
        buf.extend_from_slice(&42u16.to_le_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes()); // IFD0 starts at offset 8

        let has_gps = self.gps_lat.is_some() && self.gps_lon.is_some();

        // 2. Count entries for IFD0
        // Entries in IFD0 = user entries + ExifIFDPointer (0x8769) + optional GPSInfoIFDPointer (0x8825)
        let ifd0_count = (self.ifd0_entries.len() + 1 + if has_gps { 1 } else { 0 }) as u16;

        // Size calculation for offsets
        let ifd0_size = 2 + (ifd0_count as u32 * 12) + 4;
        let exif_sub_ifd_offset = 8 + ifd0_size;
        let exif_sub_ifd_count = self.exif_entries.len() as u16;
        let exif_sub_ifd_size = 2 + (exif_sub_ifd_count as u32 * 12) + 4;
        let gps_ifd_offset = exif_sub_ifd_offset + exif_sub_ifd_size;
        let gps_ifd_count = if has_gps { 5u16 } else { 0u16 };
        let gps_ifd_size = if has_gps { 2 + (gps_ifd_count as u32 * 12) + 4 } else { 0u32 };

        let mut data_offset = if has_gps {
            gps_ifd_offset + gps_ifd_size
        } else {
            exif_sub_ifd_offset + exif_sub_ifd_size
        };

        let mut data_pool = Vec::new();

        // Helper to encode a single 12-byte TIFF entry
        let mut encode_entry = |tag: u16, typ: u16, data: &[u8]| -> [u8; 12] {
            let mut entry = [0u8; 12];
            entry[0..2].copy_from_slice(&tag.to_le_bytes());
            entry[2..4].copy_from_slice(&typ.to_le_bytes());

            let count = match typ {
                2 | 7 => data.len() as u32,
                3 => (data.len() / 2) as u32,
                4 => (data.len() / 4) as u32,
                5 => (data.len() / 8) as u32,
                _ => data.len() as u32,
            };
            entry[4..8].copy_from_slice(&count.to_le_bytes());

            if data.len() <= 4 {
                entry[8..8 + data.len()].copy_from_slice(data);
            } else {
                // TIFF values longer than four bytes must start at an even offset.
                if data_offset % 2 != 0 {
                    data_pool.push(0);
                    data_offset += 1;
                }
                let offset = data_offset;
                entry[8..12].copy_from_slice(&offset.to_le_bytes());
                data_offset += data.len() as u32;
                data_pool.extend_from_slice(data);
            }
            entry
        };

        // Write IFD0
        buf.extend_from_slice(&ifd0_count.to_le_bytes());
        for entry in &self.ifd0_entries {
            buf.extend_from_slice(&encode_entry(entry.tag, entry.typ, &entry.data));
        }
        // ExifIFD pointer (0x8769)
        buf.extend_from_slice(&encode_entry(0x8769, 4, &exif_sub_ifd_offset.to_le_bytes()));
        if has_gps {
            // GPSInfo pointer (0x8825)
            buf.extend_from_slice(&encode_entry(0x8825, 4, &gps_ifd_offset.to_le_bytes()));
        }
        buf.extend_from_slice(&0u32.to_le_bytes()); // Next IFD = 0

        // Write ExifSubIFD
        buf.extend_from_slice(&exif_sub_ifd_count.to_le_bytes());
        for entry in &self.exif_entries {
            buf.extend_from_slice(&encode_entry(entry.tag, entry.typ, &entry.data));
        }
        buf.extend_from_slice(&0u32.to_le_bytes()); // Next IFD = 0

        // Write GPS IFD (if available)
        if let (Some((lat_ref, ld, ld_d, lm, lm_d, ls, ls_d)), Some((lon_ref, od, od_d, om, om_d, os, os_d))) =
            (self.gps_lat, self.gps_lon)
        {
            buf.extend_from_slice(&gps_ifd_count.to_le_bytes());
            buf.extend_from_slice(&encode_entry(0x0000, 1, &[2, 3, 0, 0])); // GPSVersionID
            // GPSLatitudeRef (0x0001)
            let lat_ref_bytes = [lat_ref as u8, 0];
            buf.extend_from_slice(&encode_entry(0x0001, 2, &lat_ref_bytes));

            // GPSLatitude (0x0002) - 3 Rationals (24 bytes)
            let mut lat_bytes = Vec::with_capacity(24);
            lat_bytes.extend_from_slice(&ld.to_le_bytes());
            lat_bytes.extend_from_slice(&ld_d.to_le_bytes());
            lat_bytes.extend_from_slice(&lm.to_le_bytes());
            lat_bytes.extend_from_slice(&lm_d.to_le_bytes());
            lat_bytes.extend_from_slice(&ls.to_le_bytes());
            lat_bytes.extend_from_slice(&ls_d.to_le_bytes());
            buf.extend_from_slice(&encode_entry(0x0002, 5, &lat_bytes));

            // GPSLongitudeRef (0x0003)
            let lon_ref_bytes = [lon_ref as u8, 0];
            buf.extend_from_slice(&encode_entry(0x0003, 2, &lon_ref_bytes));

            // GPSLongitude (0x0004) - 3 Rationals (24 bytes)
            let mut lon_bytes = Vec::with_capacity(24);
            lon_bytes.extend_from_slice(&od.to_le_bytes());
            lon_bytes.extend_from_slice(&od_d.to_le_bytes());
            lon_bytes.extend_from_slice(&om.to_le_bytes());
            lon_bytes.extend_from_slice(&om_d.to_le_bytes());
            lon_bytes.extend_from_slice(&os.to_le_bytes());
            lon_bytes.extend_from_slice(&os_d.to_le_bytes());
            buf.extend_from_slice(&encode_entry(0x0004, 5, &lon_bytes));

            buf.extend_from_slice(&0u32.to_le_bytes()); // Next IFD = 0
        }

        // Append Data Pool
        buf.extend_from_slice(&data_pool);
        buf
    }
}

fn build_exif_bytes(
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    description: Option<&str>,
) -> Vec<u8> {
    build_exif_bytes_with_apple_id(datetime, location, description, None)
}

fn build_exif_bytes_with_apple_id(
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    description: Option<&str>,
    apple_asset_id: Option<&str>,
) -> Vec<u8> {
    build_exif_bytes_with_dimensions(datetime, location, description, apple_asset_id, None, true, None)
}

fn build_exif_bytes_with_dimensions(
    datetime: &DateTime<Utc>,
    location: Option<&Location>,
    description: Option<&str>,
    apple_asset_id: Option<&str>,
    dimensions: Option<(u32, u32)>,
    adjust_timezone: bool,
    fallback_timezone: Option<&str>,
) -> Vec<u8> {
    let mut writer = ExifWriter::new();
    let localized = crate::pipeline::timezone::localize_post_time_with_fallback(datetime, location, adjust_timezone, fallback_timezone);
    let date_str = &localized.exif_date_str;
    let offset_str = &localized.offset_str;

    // Standard EXIF Date Tags (written with local capture time)
    writer.add_ascii_ifd0(0x0132, date_str); // DateTime
    writer.add_ascii_exif(0x9003, date_str); // DateTimeOriginal
    writer.add_ascii_exif(0x9004, date_str); // CreateDate
    // Standard EXIF 2.31 Timezone Offset Tags
    writer.add_ascii_exif(0x9010, offset_str); // OffsetTime
    writer.add_ascii_exif(0x9011, offset_str); // OffsetTimeOriginal
    writer.add_ascii_exif(0x9012, offset_str); // OffsetTimeDigitized
    writer.add_resolution();
    writer.add_undefined_exif(0x9000, b"0232"); // ExifVersion
    writer.add_undefined_exif(0x9101, &[1, 2, 3, 0]); // ComponentsConfiguration
    writer.add_undefined_exif(0xA000, b"0100"); // FlashpixVersion
    writer.add_short_exif(0xA001, 1); // sRGB
    if let Some((width, height)) = dimensions {
        writer.add_long_exif(0xA002, width);
        writer.add_long_exif(0xA003, height);
    }

    // Captions & Descriptions
    if let Some(desc) = description {
        if !desc.is_empty() {
            writer.add_ascii_ifd0(0x010E, desc); // ImageDescription
            writer.add_user_comment(desc);       // UserComment
        }
    }

    // Geocoded Coordinates
    if let Some(loc) = location {
        if loc.latitude.is_finite() && loc.longitude.is_finite() {
            writer.add_gps(loc.latitude.clamp(-90.0, 90.0), loc.longitude.clamp(-180.0, 180.0));
        }
    }

    // Apple MakerNote Asset Identifier
    if let Some(asset_id) = apple_asset_id {
        if !asset_id.is_empty() {
            writer.add_apple_maker_note(asset_id);
        }
    }

    // img-parts adds the APP1 "Exif\0\0" identifier in Jpeg::set_exif.
    writer.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_build_iptc_has_photoshop_header() {
        let bytes = build_iptc_bytes(Some("Test caption"), "BeReal app", "BeReal Studio");
        assert!(bytes.starts_with(b"Photoshop 3.0\0"));
    }

    #[test]
    fn test_build_exif_has_header_and_tags() {
        let dt = Utc.with_ymd_and_hms(2024, 3, 15, 12, 0, 0).unwrap();
        let loc = Location { latitude: 48.8566, longitude: 2.3522 };
        let bytes = build_exif_bytes(&dt, Some(&loc), Some("Sunset in Paris"));
        assert!(bytes.starts_with(b"II*\0"));
        assert!(bytes.len() > 100);
    }

    #[test]
    fn test_build_exif_includes_bst_timezone_offset_tags() {
        // London during summer: June 18, 2024 at 12:00:00 UTC -> 13:00:00 BST (+01:00)
        let dt = Utc.with_ymd_and_hms(2024, 6, 18, 12, 0, 0).unwrap();
        let loc = Location { latitude: 51.5074, longitude: -0.1278 };
        let bytes = build_exif_bytes(&dt, Some(&loc), Some("London summer"));
        let bytes_str = String::from_utf8_lossy(&bytes);
        assert!(bytes_str.contains("2024:06:18 13:00:00"), "DateTimeOriginal should be 13:00 BST");
        assert!(bytes_str.contains("+01:00"), "OffsetTime should be +01:00 for BST");
    }

    #[test]
    fn test_build_exif_with_apple_maker_note() {
        let dt = Utc.with_ymd_and_hms(2024, 3, 15, 12, 0, 0).unwrap();
        let uuid_str = "C09DCB26-D321-4254-9F68-2E2E7FA16155";
        let bytes = build_exif_bytes_with_apple_id(&dt, None, None, Some(uuid_str));
        assert!(bytes.starts_with(b"II*\0"));
        let start = bytes.windows(10).position(|w| w == b"Apple iOS\0").unwrap();
        let note = &bytes[start..];
        assert_eq!(&note[10..14], b"\0\x01MM");
        assert_eq!(&note[14..16], &1u16.to_be_bytes());
        assert_eq!(&note[16..18], &0x0011u16.to_be_bytes());
        assert_eq!(&note[18..20], &2u16.to_be_bytes());
        let offset = u32::from_be_bytes(note[24..28].try_into().unwrap()) as usize;
        assert_eq!(offset, 32);
        assert_eq!(&note[offset..offset + uuid_str.len()], uuid_str.as_bytes());
    }

    #[test]
    fn test_live_photo_jpeg_identifier_is_readable_by_exiftool() {
        let Some(exiftool) = detect_exiftool() else { return };
        let path = std::env::temp_dir().join(format!("bereal-live-{}.jpg", uuid::Uuid::new_v4()));
        let image = image::RgbImage::new(2, 2);
        image.save(&path).unwrap();
        let dt = Utc.with_ymd_and_hms(2024, 3, 15, 12, 0, 0).unwrap();
        let id = "C09DCB26-D321-4254-9F68-2E2E7FA16155";
        write_metadata_with_apple_id(&path, &dt, None, None, Some(id), None).unwrap();
        let output = std::process::Command::new(exiftool)
            .args(["-s3", "-MediaGroupUUID"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), id, "{}", path.display());
        let _ = std::fs::remove_file(&path);
    }
}
