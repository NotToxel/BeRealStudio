use tauri::{AppHandle, State};

use crate::{
    pipeline::{
        types::{FontInfo, OfflineGeoDbStatus},
        video_ops::detect_ffmpeg,
    },
    recapper::{
        font_resolver::list_system_fonts as get_system_fonts,
        geocoder::{check_offline_geodb_status, delete_offline_geodb_file, download_offline_geodb_stream},
    },
    state::AppState,
};

#[tauri::command]
pub async fn check_ffmpeg() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        detect_ffmpeg()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| error.to_string())
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn check_exiftool() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        crate::pipeline::exif_writer::detect_exiftool()
            .map(|path| path.to_string_lossy().into_owned())
            .ok_or_else(|| "ExifTool not found in PATH or standard directories".to_string())
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn check_hardware_acceleration() -> Result<crate::pipeline::types::HardwareAccelerationInfo, String> {
    tauri::async_runtime::spawn_blocking(probe_video_encoder)
        .await
        .map_err(|error| error.to_string())
}

fn probe_video_encoder() -> crate::pipeline::types::HardwareAccelerationInfo {
    let parallel_threads = rayon::current_num_threads();

    let ffmpeg_res = detect_ffmpeg();
    let (encoder_name, is_gpu) = match ffmpeg_res {
        Ok(ffmpeg_path) => {
            let (_, name) = crate::recapper::video_encoder::detect_best_encoder(&ffmpeg_path);
            let is_gpu = name.contains("GPU");
            (name.to_string(), is_gpu)
        }
        Err(_) => ("FFmpeg not detected".to_string(), false),
    };

    crate::pipeline::types::HardwareAccelerationInfo {
        gpu_name: if is_gpu { "NVIDIA GeForce / Hardware Accelerated GPU".to_string() } else { "Multi-Core CPU".to_string() },
        encoder_name,
        is_gpu_accelerated: is_gpu,
        cpu_cores: parallel_threads,
        parallel_threads,
    }
}

#[tauri::command]
pub async fn list_system_fonts() -> Result<Vec<FontInfo>, String> {
    Ok(get_system_fonts())
}

pub use crate::pipeline::timezone::TimezoneOption;

#[tauri::command]
pub fn list_common_timezones() -> Vec<TimezoneOption> {
    crate::pipeline::timezone::get_common_timezones()
}

#[tauri::command]
pub async fn cancel_job(
    job_id: String,
    delete_files: Option<bool>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    use crate::state::Cancellation;
    let cancellation = if delete_files.unwrap_or(false) {
        Cancellation::DiscardOutput
    } else {
        Cancellation::KeepOutput
    };
    Ok(state.cancel_job(&job_id, cancellation))
}

#[tauri::command]
pub async fn list_active_jobs(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(state.list_active_jobs())
}

#[tauri::command]
pub async fn check_offline_geodb(app: AppHandle) -> Result<OfflineGeoDbStatus, String> {
    Ok(check_offline_geodb_status(&app))
}

#[tauri::command]
pub async fn download_offline_geodb(app: AppHandle) -> Result<(), String> {
    download_offline_geodb_stream(app).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_offline_geodb(app: AppHandle) -> Result<OfflineGeoDbStatus, String> {
    delete_offline_geodb_file(&app).map_err(|e| e.to_string())?;
    Ok(check_offline_geodb_status(&app))
}

#[tauri::command]
pub async fn analyze_audio(path: String, buckets: Option<usize>) -> Result<crate::recapper::audio::AudioAnalysis, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::recapper::audio::analyze_audio(std::path::Path::new(&path), buckets.unwrap_or(120))
            .map_err(|error| error.to_string())
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_file(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("File does not exist: {}", path));
    }
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let clean_path = path.replace('/', "\\");
        let _ = Command::new("explorer")
            .arg(&clean_path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let _ = Command::new("open").arg(&path).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let _ = Command::new("xdg-open").arg(&path).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tauri::command]
pub async fn show_in_folder(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let clean_path = path.replace('/', "\\");
        let p_clean = std::path::Path::new(&clean_path);

        if p_clean.is_file() {
            let select_arg = format!("/select,{}", clean_path);
            let _ = Command::new("explorer")
                .arg(&select_arg)
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if p_clean.is_dir() {
            let _ = Command::new("explorer")
                .arg(&clean_path)
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if let Some(parent) = p_clean.parent() {
            if parent.exists() {
                let _ = Command::new("explorer")
                    .arg(parent.to_string_lossy().as_ref())
                    .spawn()
                    .map_err(|e| e.to_string())?;
            } else {
                let _ = Command::new("explorer")
                    .arg(&clean_path)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
        } else {
            let _ = Command::new("explorer")
                .arg(&clean_path)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let p = std::path::Path::new(&path);
        if p.is_file() {
            let _ = Command::new("open").args(["-R", &path]).spawn().map_err(|e| e.to_string())?;
        } else {
            let _ = Command::new("open").arg(&path).spawn().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let p = std::path::Path::new(&path);
        let target = if p.is_file() { p.parent().unwrap_or(p) } else { p };
        let _ = Command::new("xdg-open").arg(target).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub use crate::pipeline::types::DestinationStatus;

#[tauri::command]
pub async fn check_destination_status(path: String) -> Result<DestinationStatus, String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Ok(DestinationStatus {
            exists: false,
            is_directory: false,
            is_file: false,
            file_count: 0,
        });
    }

    if p.is_file() {
        return Ok(DestinationStatus {
            exists: true,
            is_directory: false,
            is_file: true,
            file_count: 1,
        });
    }

    // For directories (Toolkit export):
    // Check if BeReal Studio subfolders or generated files already exist in this destination directory.
    let mut conflicting_count = 0;
    let target_subdirs = ["singles", "combined", "combined_reversed"];
    for sub in &target_subdirs {
        let sub_dir = p.join(sub);
        if sub_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&sub_dir) {
                conflicting_count += entries.flatten().filter(|e| e.path().is_file()).count();
            }
        }
    }

    // Also check root of target folder for BeReal post naming patterns (e.g. YYYY-MM-DD... or *_combined.*)
    if let Ok(entries) = std::fs::read_dir(p) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_file() {
                let name = entry_path.file_name().unwrap_or_default().to_string_lossy();
                if name.contains("_combined")
                    || name.contains("_primary")
                    || name.contains("_secondary")
                    || name.contains("_bts")
                {
                    conflicting_count += 1;
                }
            }
        }
    }

    Ok(DestinationStatus {
        exists: conflicting_count > 0,
        is_directory: true,
        is_file: false,
        file_count: conflicting_count,
    })
}

