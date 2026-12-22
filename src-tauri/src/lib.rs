pub mod commands;
pub mod pipeline;
pub mod recapper;
pub mod state;
mod updates;
mod export_output;
mod job_output;
mod ort_session;
mod photo_search;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let mut builder = tauri::Builder::default();
    if cfg!(debug_assertions) && std::env::args_os().skip(1).any(|arg| arg == "--developer") {
        builder = builder.plugin(
            tauri::plugin::Builder::<_>::new("studio-developer")
                .js_init_script(
                    "Object.defineProperty(window, '__STUDIO_DEVELOPER__', { value: true });",
                )
                .build(),
        );
    }
    let startup = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::PendingUpdate::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            if let Ok(root) = app.path().resource_dir() {
                let _ = recapper::beat_sync::MODELS.set(root.join("models/beat-this"));
            }
            commands::morphe::setup(app.handle())?;
            Ok(())
        })
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::photos::inspect_photo_paths,
            commands::photos::scan_photo_orientations,
            commands::photos::cancel_orientation_scan,
            commands::photos::orientation_model_status,
            commands::network::cancel_transfer,
            commands::photos::download_orientation_model,
            commands::photos::render_photo_preview,
            commands::photo_search::prepare_photo_search,
            commands::photo_search::photo_search_status,
            commands::photo_search::cancel_photo_search_index,
            commands::photo_search::search_photo_content,
            commands::morphe::morphe_setting,
            commands::morphe::is_morphe_folder,
            commands::morphe::import_morphe,
            commands::morphe::metadata_changed,
            commands::morphe::list_morphe_libraries,
            commands::morphe::remove_studio_archive,
            commands::morphe::morphe_cache,
            commands::morphe::profile_history,
            commands::morphe::export_realmoji,
            commands::morphe::download_morphe_image,
            commands::archive::scan_archive,
            commands::archive::extract_zip,
            commands::explorer::load_explorer_memories,
            commands::explorer::read_media_file_data_url,
            commands::explorer::export_single_memory,
            commands::explorer::export_selected_memories,
            commands::explorer::export_selected_memories_zip,
            commands::toolkit::start_toolkit,
            commands::toolkit::cancel_toolkit,
            commands::recapper::suggest_recap_photos,
            commands::recapper::preview_beat_plan,
            commands::recapper::start_recapper,
            commands::recapper::render_recap_overlays,
            commands::recapper::cancel_recapper,
            commands::recapper::scan_recap_folder,
            commands::recapper::scan_recap_selection,
            commands::settings::load_settings,
            commands::settings::save_settings,
            commands::settings::reset_settings,
            commands::settings::load_activity_history,
            commands::settings::save_activity_history,
            commands::settings::clear_activity_history,
            commands::system::check_ffmpeg,
            updates::check_for_updates,
            updates::download_update,
            updates::install_update,
            updates::discard_update,
            commands::system::check_exiftool,
            commands::system::list_system_fonts,
            commands::system::list_common_timezones,
            commands::system::cancel_job,
            commands::system::list_active_jobs,
            job_output::list_interrupted_jobs,
            commands::system::check_offline_geodb,
            commands::system::download_offline_geodb,
            commands::system::delete_offline_geodb,
            commands::system::analyze_audio,
            commands::system::show_in_folder,
            commands::system::open_file,
            commands::system::check_destination_status,
            commands::system::check_hardware_acceleration,
            commands::debug::export_debug_log,
            commands::debug::get_debug_logs,
            commands::debug::clear_debug_logs,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = startup {
        log::error!("Could not start BeReal Studio: {error:#}");
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        rfd::MessageDialog::new()
            .set_title("BeReal Studio could not start")
            .set_level(rfd::MessageLevel::Error)
            .set_description(format!("Close and reopen the app. If the problem continues, update or reinstall BeReal Studio.\n\n{error}"))
            .show();
    }
}
