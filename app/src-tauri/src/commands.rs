use std::path::PathBuf;

use ff_core::{
    error::{AppError, ErrorCode},
    types::ToolsStatus,
};

use crate::state::AppState;

#[tauri::command]
pub async fn get_tools_status(
    state: tauri::State<'_, AppState>,
    refresh: Option<bool>,
) -> Result<ToolsStatus, AppError> {
    let mut lock = state.tools.write().await;
    if lock.is_none() || refresh.unwrap_or(false) {
        let override_dir = state.ffmpeg_dir_override.read().await;
        let status = ff_core::tools::discover(override_dir.as_deref()).await;
        tracing::info!(
            ok = status.ok,
            ffmpeg = ?status.ffmpeg.as_ref().map(|f| &f.path),
            ffprobe = ?status.ffprobe.as_ref().map(|f| &f.path),
            "tools discovered"
        );
        *lock = Some(status);
    }
    Ok(lock.as_ref().unwrap().clone())
}

#[tauri::command]
pub async fn set_ffmpeg_dir(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    dir: String,
) -> Result<ToolsStatus, AppError> {
    let path = PathBuf::from(&dir);
    if !path.is_dir() {
        return Err(AppError::new(
            ErrorCode::InvalidSettings,
            "The specified folder does not exist.",
            Some(dir),
        ));
    }

    {
        let mut override_lock = state.ffmpeg_dir_override.write().await;
        *override_lock = Some(path.clone());
    }

    let status = ff_core::tools::discover(Some(&path)).await;

    {
        let mut lock = state.tools.write().await;
        *lock = Some(status.clone());
    }

    use tauri::Emitter;
    app.emit("tools://changed", &status)
        .map_err(AppError::internal)?;

    Ok(status)
}
