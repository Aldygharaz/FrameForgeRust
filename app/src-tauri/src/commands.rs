use std::path::PathBuf;
use tauri::Emitter;

use ff_core::{
    error::{AppError, ErrorCode},
    types::{FileEntry, FileState, ToolsStatus},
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

    app.emit("tools://changed", &status)
        .map_err(AppError::internal)?;

    Ok(status)
}

#[tauri::command]
pub async fn add_files(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<FileEntry>, AppError> {
    let entries = state.files.add_paths(&paths).await?;

    for entry in &entries {
        if entry.state == FileState::Probing {
            let app_handle = app.clone();
            let file_id = entry.id.clone();
            let file_path = PathBuf::from(&entry.path);
            let state_clone = (*state).clone();

            tokio::spawn(async move {
                probe_task(app_handle, state_clone, file_id, file_path).await;
            });
        }
    }

    Ok(entries)
}

#[tauri::command]
pub async fn remove_file(
    state: tauri::State<'_, AppState>,
    file_id: String,
) -> Result<(), AppError> {
    state.files.remove_file(&file_id).await;
    Ok(())
}

#[tauri::command]
pub async fn list_files(state: tauri::State<'_, AppState>) -> Result<Vec<FileEntry>, AppError> {
    Ok(state.files.list_files().await)
}

async fn probe_task(app: tauri::AppHandle, state: AppState, file_id: String, file_path: PathBuf) {
    let permit = match state.files.probe_semaphore.acquire().await {
        Ok(p) => p,
        Err(_) => return,
    };

    let token = state.files.get_token(&file_id).await;
    if let Some(ref t) = token {
        if t.is_cancelled() {
            return;
        }
    }

    let tools = {
        let lock = state.tools.read().await;
        lock.clone().unwrap_or_else(|| ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            ok: false,
            problem: None,
            filters: Vec::new(),
            encoders: Vec::new(),
        })
    };

    let probe_res = ff_core::inspect::probe(&tools, &file_path).await;

    drop(permit);

    if let Some(ref t) = token {
        if t.is_cancelled() {
            return;
        }
    }

    let mut entry = match state.files.get_file(&file_id).await {
        Some(e) => e,
        None => return,
    };

    match probe_res {
        Ok(media) => {
            let duration = media.duration_s;
            let (thumb, poster) = ff_core::media_cache::generate_thumb_and_poster(
                &tools,
                &file_path,
                duration,
                &state.paths.cache_dir,
            )
            .await;

            entry.media = Some(media);
            entry.thumb_path = thumb;
            entry.poster_path = poster;
            entry.state = FileState::Ready;
            entry.error = None;
        }
        Err(e) => {
            entry.state = FileState::Error;
            entry.error = Some(e);
        }
    }

    state.files.update_file(entry.clone()).await;
    let _ = app.emit("file://updated", &entry);
}
