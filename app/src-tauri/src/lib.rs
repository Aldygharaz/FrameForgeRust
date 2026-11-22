mod commands;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    ff_core::exec::init_kill_on_close_job().expect("could not create job object");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = state::AppPaths::resolve(app.handle())?;
            let guard = state::init_logging(&paths.log_dir);
            std::mem::forget(guard);
            tracing::info!("FrameForge starting up");
            app.manage(state::AppState::new(paths));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_tools_status,
            commands::set_ffmpeg_dir,
            commands::add_files,
            commands::remove_file,
            commands::list_files,
            commands::list_profiles,
            commands::get_profile,
            commands::check_compat,
            commands::check_all_profiles,
            commands::import_profile,
            commands::export_profile,
            commands::set_profile_flags,
            commands::reset_profiles,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FrameForge");
}
