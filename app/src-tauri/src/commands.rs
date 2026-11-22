use serde::Serialize;
use std::path::PathBuf;
use tauri::Emitter;

use ff_core::{
    error::{AppError, ErrorCode},
    types::{CompatReport, CompatSummary, FileEntry, FileState, ProfileSummary, ToolsStatus},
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
    let mut cache = state.compat_cache.write().await;
    cache.retain(|(f_id, _), _| f_id != &file_id);
    Ok(())
}

#[tauri::command]
pub async fn list_files(state: tauri::State<'_, AppState>) -> Result<Vec<FileEntry>, AppError> {
    Ok(state.files.list_files().await)
}

// ---------------- Profiles & Compat Commands ----------------

#[tauri::command]
pub async fn list_profiles(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ProfileSummary>, AppError> {
    let reg = state.profiles.read().await;
    Ok(reg.list_summaries())
}

#[tauri::command]
pub async fn get_profile(
    state: tauri::State<'_, AppState>,
    profile_id: String,
) -> Result<ff_core::ProfileDetail, AppError> {
    let reg = state.profiles.read().await;
    reg.get_profile_detail(&profile_id).ok_or_else(|| {
        AppError::new(
            ErrorCode::ProfileInvalid,
            "Profile not found.",
            Some(profile_id),
        )
    })
}

#[tauri::command]
pub async fn check_compat(
    state: tauri::State<'_, AppState>,
    file_id: String,
    profile_id: String,
) -> Result<CompatReport, AppError> {
    // Check cache first
    {
        let cache = state.compat_cache.read().await;
        if let Some(rep) = cache.get(&(file_id.clone(), profile_id.clone())) {
            return Ok(rep.clone());
        }
    }

    // Evaluate
    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let media = file.media.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::NotAVideo,
            "Video has not been probed yet.",
            Some(file_id.clone()),
        )
    })?;

    let reg = state.profiles.read().await;
    let profile = reg.get_profile(&profile_id).ok_or_else(|| {
        AppError::new(
            ErrorCode::ProfileInvalid,
            "Profile not found.",
            Some(profile_id.clone()),
        )
    })?;

    let report = ff_core::check_compat(media, file.quality.as_ref(), profile, &file_id);

    // Save to cache
    {
        let mut cache = state.compat_cache.write().await;
        cache.insert((file_id, profile_id), report.clone());
    }

    Ok(report)
}

#[tauri::command]
pub async fn check_all_profiles(
    state: tauri::State<'_, AppState>,
    file_id: String,
) -> Result<Vec<CompatSummary>, AppError> {
    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let media = match file.media.as_ref() {
        Some(m) => m,
        None => return Ok(Vec::new()),
    };

    let reg = state.profiles.read().await;
    let mut summaries = Vec::new();
    let mut cache = state.compat_cache.write().await;

    for summ in reg.list_summaries() {
        if !summ.enabled {
            continue;
        }
        if let Some(prof) = reg.get_profile(&summ.id) {
            let report = ff_core::check_compat(media, file.quality.as_ref(), prof, &file_id);
            summaries.push(ff_core::compat_summary(&report));
            cache.insert((file_id.clone(), summ.id.clone()), report);
        }
    }

    Ok(summaries)
}

#[tauri::command]
pub async fn import_profile(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<ProfileSummary, AppError> {
    let content = std::fs::read_to_string(&path)?;
    let mut reg = state.profiles.write().await;
    let user_prof_dir = state.paths.config_dir.join("profiles");
    let summary = reg.import_profile(&content, Some(&user_prof_dir))?;

    // Invalidate compat cache because profile rules changed
    let mut cache = state.compat_cache.write().await;
    cache.clear();

    Ok(summary)
}

#[tauri::command]
pub async fn export_profile(
    state: tauri::State<'_, AppState>,
    profile_id: String,
    path: String,
) -> Result<(), AppError> {
    let reg = state.profiles.read().await;
    let prof = reg.get_profile(&profile_id).ok_or_else(|| {
        AppError::new(
            ErrorCode::ProfileInvalid,
            "Profile not found.",
            Some(profile_id),
        )
    })?;

    let json = serde_json::to_string_pretty(prof).map_err(AppError::from)?;
    std::fs::write(&path, json)?;
    Ok(())
}

#[tauri::command]
pub async fn set_profile_flags(
    state: tauri::State<'_, AppState>,
    profile_id: String,
    enabled: bool,
    pinned: bool,
) -> Result<ProfileSummary, AppError> {
    let mut reg = state.profiles.write().await;
    let summary = reg.set_profile_flags(&profile_id, enabled, pinned)?;

    // Clear cache for this profile
    let mut cache = state.compat_cache.write().await;
    cache.retain(|(_, p_id), _| p_id != &profile_id);

    Ok(summary)
}

#[tauri::command]
pub async fn reset_profiles(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ProfileSummary>, AppError> {
    let mut reg = state.profiles.write().await;
    let user_prof_dir = state.paths.config_dir.join("profiles");
    let summaries = reg.reset_profiles(Some(&user_prof_dir))?;

    let mut cache = state.compat_cache.write().await;
    cache.clear();

    Ok(summaries)
}

#[derive(Serialize, Clone)]
pub struct CompatAllEventPayload {
    pub file_id: String,
    pub summaries: Vec<CompatSummary>,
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

            entry.media = Some(media.clone());
            entry.thumb_path = thumb;
            entry.poster_path = poster;
            entry.state = FileState::Ready;
            entry.error = None;

            // Auto-check compatibility across all enabled profiles
            let reg = state.profiles.read().await;
            let mut summaries = Vec::new();
            let mut cache = state.compat_cache.write().await;

            for summ in reg.list_summaries() {
                if !summ.enabled {
                    continue;
                }
                if let Some(prof) = reg.get_profile(&summ.id) {
                    let rep = ff_core::check_compat(&media, entry.quality.as_ref(), prof, &file_id);
                    summaries.push(ff_core::compat_summary(&rep));
                    cache.insert((file_id.clone(), summ.id.clone()), rep);
                }
            }

            let _ = app.emit(
                "compat://all",
                &CompatAllEventPayload {
                    file_id: file_id.clone(),
                    summaries,
                },
            );
        }
        Err(e) => {
            entry.state = FileState::Error;
            entry.error = Some(e);
        }
    }

    state.files.update_file(entry.clone()).await;
    let _ = app.emit("files://state_changed", &entry);
}
