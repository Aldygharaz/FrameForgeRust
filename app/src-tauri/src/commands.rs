use serde::Serialize;
use std::path::PathBuf;
use tauri::Emitter;

use ff_core::{
    error::{AppError, ErrorCode},
    types::{
        AppSettings, CompatReport, CompatSummary, FileEntry, FileState, ProfileSummary,
        SettingsPatch, SettingsState, ToolsSource, ToolsStatus,
    },
};

use crate::state::AppState;

#[cfg(windows)]
fn get_free_disk_space(dir: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let check_dir = if dir.exists() {
        dir.to_path_buf()
    } else {
        dir.ancestors()
            .find(|p| p.exists())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| dir.to_path_buf())
    };

    let mut wide: Vec<u16> = check_dir.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut free_bytes_available: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free_bytes: u64 = 0;
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }
    let success = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_bytes_available,
            &mut total_bytes,
            &mut total_free_bytes,
        )
    };
    if success != 0 {
        Some(free_bytes_available)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn get_free_disk_space(_dir: &std::path::Path) -> Option<u64> {
    None
}

fn determine_tools_source(
    tools: &Option<ToolsStatus>,
    override_dir: &Option<PathBuf>,
) -> ToolsSource {
    if override_dir.is_some() {
        return ToolsSource::Custom;
    }
    if let Some(ref t) = tools {
        if let Some(ref ff) = t.ffmpeg {
            let ff_path = PathBuf::from(&ff.path);
            if let Ok(exe) = std::env::current_exe() {
                if let Some(exe_dir) = exe.parent() {
                    if let Some(ff_parent) = ff_path.parent() {
                        if ff_parent == exe_dir || ff_parent == exe_dir.join("binaries") {
                            return ToolsSource::Bundled;
                        }
                    }
                }
            }
        }
    }
    ToolsSource::Path
}

async fn build_settings_state(settings: &AppSettings, state: &AppState) -> SettingsState {
    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get() as u16)
        .unwrap_or(16);

    let effective_cache_dir = if let Some(ref c) = settings.cache_dir {
        PathBuf::from(c)
    } else {
        state.paths.cache_dir.clone()
    };

    let cache_bytes = ff_core::media_cache::compute_directory_size(&effective_cache_dir);
    let output_path = PathBuf::from(&settings.output_dir);
    let output_free_bytes = get_free_disk_space(&output_path);

    let restart_needed = state.initial_cache_dir != effective_cache_dir;

    let tools_lock = state.tools.read().await.clone();
    let override_lock = state.ffmpeg_dir_override.read().await.clone();
    let tools_source = determine_tools_source(&tools_lock, &override_lock);

    let corrupt_recovered = state
        .corrupt_recovered
        .swap(false, std::sync::atomic::Ordering::SeqCst);

    SettingsState {
        settings: settings.clone(),
        cpu_threads,
        cache_bytes,
        output_free_bytes,
        restart_needed,
        tools_source,
        corrupt_recovered,
    }
}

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
        if let (Some(f), Some(p)) = (status.ffmpeg_path(), status.ffprobe_path()) {
            state.jobs.set_tool_paths(f, p);
        }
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

    {
        let mut s_guard = state.settings.write().await;
        s_guard.ffmpeg_dir_override = Some(dir.clone());
        state.jobs.set_app_settings(s_guard.clone());
        let _ = ff_core::settings::save_settings(&state.paths.config_dir, &s_guard);
    }

    let status = ff_core::tools::discover(Some(&path)).await;
    if let (Some(f), Some(p)) = (status.ffmpeg_path(), status.ffprobe_path()) {
        state.jobs.set_tool_paths(f, p);
    }

    {
        let mut lock = state.tools.write().await;
        *lock = Some(status.clone());
    }

    app.emit("tools://changed", &status)
        .map_err(AppError::internal)?;

    Ok(status)
}

#[tauri::command]
pub async fn reset_ffmpeg_dir(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ToolsStatus, AppError> {
    {
        let mut override_lock = state.ffmpeg_dir_override.write().await;
        *override_lock = None;
    }

    {
        let mut s_guard = state.settings.write().await;
        s_guard.ffmpeg_dir_override = None;
        state.jobs.set_app_settings(s_guard.clone());
        let _ = ff_core::settings::save_settings(&state.paths.config_dir, &s_guard);
    }

    let status = ff_core::tools::discover(None).await;
    if let (Some(f), Some(p)) = (status.ffmpeg_path(), status.ffprobe_path()) {
        state.jobs.set_tool_paths(f, p);
    }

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

            tauri::async_runtime::spawn(async move {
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
    app: tauri::AppHandle,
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

    // Update settings with new pinned/disabled lists and persist
    let new_settings = {
        let mut s_guard = state.settings.write().await;
        if pinned {
            if !s_guard.pinned_profiles.contains(&profile_id) {
                s_guard.pinned_profiles.push(profile_id.clone());
            }
        } else {
            s_guard.pinned_profiles.retain(|p| p != &profile_id);
        }

        if !enabled {
            if !s_guard.disabled_profiles.contains(&profile_id) {
                s_guard.disabled_profiles.push(profile_id.clone());
            }
        } else {
            s_guard.disabled_profiles.retain(|p| p != &profile_id);
        }
        let _ = ff_core::settings::save_settings(&state.paths.config_dir, &s_guard);
        s_guard.clone()
    };

    let new_state = build_settings_state(&new_settings, &state).await;
    let _ = app.emit("settings://changed", &new_state);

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

// ---------------- Export & Job Commands ----------------

#[tauri::command]
pub async fn build_plan(
    state: tauri::State<'_, AppState>,
    file_id: String,
    settings: ff_core::types::ExportSettings,
) -> Result<ff_core::types::PlanSummary, AppError> {
    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let reg = state.profiles.read().await;
    let profile = reg.get_profile(&settings.profile_id).ok_or_else(|| {
        AppError::new(
            ErrorCode::ProfileInvalid,
            "Profile not found.",
            Some(settings.profile_id.clone()),
        )
    })?;

    let prev_hash = state.preview_hashes.read().await.get(&file_id).cloned();
    let reserved = std::collections::HashSet::new();
    let app_settings = state.settings.read().await.clone();
    let plan_ctx = ff_core::plan::PlanCtx {
        reserved_paths: &reserved,
        preview_hash: prev_hash.as_deref(),
        temp_jobs_dir: None,
        app_settings: Some(&app_settings),
    };

    let tools = {
        let lock = state.tools.read().await;
        lock.clone().unwrap_or_else(|| ff_core::types::ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        })
    };

    let built = ff_core::build_plan(&file, profile, &settings, &tools, &plan_ctx)?;
    Ok(built.summary)
}

#[tauri::command]
pub async fn enqueue_export(
    state: tauri::State<'_, AppState>,
    file_id: String,
    settings: ff_core::types::ExportSettings,
) -> Result<ff_core::types::Job, AppError> {
    // Refuse if tools are not ok per Phase 6B Step 2
    {
        let lock = state.tools.read().await;
        let ok = lock.as_ref().map(|t| t.ok).unwrap_or(false);
        if !ok {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first. FFmpeg or FFprobe was not found.",
                None,
            ));
        }
    }

    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let prev_hash = state.preview_hashes.read().await.get(&file_id).cloned();
    let reg = state.profiles.read().await;
    let app_settings = state.settings.read().await.clone();
    state
        .jobs
        .enqueue_with_preview(
            &file,
            &reg,
            settings,
            prev_hash.as_deref(),
            Some(&app_settings),
        )
        .await
}

#[tauri::command]
pub async fn build_batch_plan(
    state: tauri::State<'_, AppState>,
    file_ids: Vec<String>,
    profile_ids: Vec<String>,
    settings: ff_core::types::ExportSettings,
) -> Result<ff_core::plan::BatchPlanResult, AppError> {
    let mut files = Vec::new();
    for fid in file_ids {
        if let Some(f) = state.files.get_file(&fid).await {
            files.push(f);
        }
    }

    let reg = state.profiles.read().await;
    let mut profiles = Vec::new();
    for pid in profile_ids {
        if let Some(p) = reg.get_profile(&pid) {
            profiles.push(p.clone());
        }
    }

    let tools = {
        let lock = state.tools.read().await;
        lock.clone().unwrap_or_else(|| ff_core::types::ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        })
    };

    let reserved = std::collections::HashSet::new();
    let app_settings = state.settings.read().await.clone();
    let ctx = ff_core::plan::PlanCtx {
        reserved_paths: &reserved,
        preview_hash: None,
        temp_jobs_dir: None,
        app_settings: Some(&app_settings),
    };

    let profile_refs: Vec<&ff_core::profiles::ProfileFile> = profiles.iter().collect();
    Ok(ff_core::plan::batch_plan(
        &files,
        &profile_refs,
        &settings,
        &tools,
        &ctx,
    ))
}

#[tauri::command]
pub async fn enqueue_batch_export(
    state: tauri::State<'_, AppState>,
    file_ids: Vec<String>,
    profile_ids: Vec<String>,
    settings: ff_core::types::ExportSettings,
) -> Result<Vec<ff_core::types::Job>, AppError> {
    // Refuse if tools are not ok per Phase 6B Step 2
    {
        let lock = state.tools.read().await;
        let ok = lock.as_ref().map(|t| t.ok).unwrap_or(false);
        if !ok {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first. FFmpeg or FFprobe was not found.",
                None,
            ));
        }
    }

    let mut jobs = Vec::new();
    let reg = state.profiles.read().await;
    let preview_hashes = state.preview_hashes.read().await;
    let app_settings = state.settings.read().await.clone();

    for file_id in file_ids {
        let file = match state.files.get_file(&file_id).await {
            Some(f) => f,
            None => continue,
        };
        let prev_hash = preview_hashes.get(&file_id).cloned();

        for profile_id in &profile_ids {
            let mut s = settings.clone();
            s.profile_id = profile_id.clone();
            if let Ok(j) = state
                .jobs
                .enqueue_with_preview(&file, &reg, s, prev_hash.as_deref(), Some(&app_settings))
                .await
            {
                jobs.push(j);
            }
        }
    }

    Ok(jobs)
}

#[tauri::command]
pub async fn list_jobs(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ff_core::types::Job>, AppError> {
    Ok(state.jobs.list_jobs().await)
}

#[tauri::command]
pub async fn cancel_job(state: tauri::State<'_, AppState>, job_id: String) -> Result<(), AppError> {
    state.jobs.cancel_job(&job_id).await
}

#[tauri::command]
pub async fn retry_job(
    state: tauri::State<'_, AppState>,
    job_id: String,
) -> Result<ff_core::types::Job, AppError> {
    let old_job = {
        let guard = state.jobs.jobs.read().await;
        guard.get(&job_id).cloned().ok_or_else(|| {
            AppError::new(ErrorCode::Internal, "Job not found", Some(job_id.clone()))
        })?
    };

    let file = state
        .files
        .get_file(&old_job.file_id)
        .await
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::Unreadable,
                "Source file not found",
                Some(old_job.file_id),
            )
        })?;

    let reg = state.profiles.read().await;
    state.jobs.enqueue(&file, &reg, old_job.settings).await
}

#[tauri::command]
pub async fn remove_job(state: tauri::State<'_, AppState>, job_id: String) -> Result<(), AppError> {
    state.jobs.remove_job(&job_id).await
}

#[tauri::command]
pub async fn clear_finished(state: tauri::State<'_, AppState>) -> Result<(), AppError> {
    state.jobs.clear_finished().await
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReportTarget {
    File { file_id: String, profile_id: String },
    Job { job_id: String },
}

#[tauri::command]
pub async fn save_report(
    state: tauri::State<'_, AppState>,
    target: ReportTarget,
    path: String,
) -> Result<(), AppError> {
    let content = match target {
        ReportTarget::File {
            file_id,
            profile_id,
        } => {
            let file = state.files.get_file(&file_id).await.ok_or_else(|| {
                AppError::new(
                    ErrorCode::Unreadable,
                    "File not found",
                    Some(file_id.clone()),
                )
            })?;
            let reg = state.profiles.read().await;
            let profile = reg.get_profile(&profile_id).ok_or_else(|| {
                AppError::new(
                    ErrorCode::ProfileInvalid,
                    "Profile not found",
                    Some(profile_id.clone()),
                )
            })?;
            let report = {
                let cache = state.compat_cache.read().await;
                cache.get(&(file_id.clone(), profile_id.clone())).cloned()
            };

            let mut txt = format!(
                "FRAMEFORGE INSPECTION & COMPATIBILITY REPORT\n\
                 ==========================================\n\n\
                 File: {}\n\
                 Path: {}\n\
                 Size: {} bytes\n\
                 Destination: {}\n\n",
                file.name, file.path, file.size_bytes, profile.name
            );

            if let Some(rep) = report {
                txt.push_str(&format!("Readiness: {:?}\n\nCHECKS:\n", rep.readiness));
                for c in &rep.checks {
                    let comp = match (&c.actual, &c.expected) {
                        (Some(a), Some(e)) => format!(" ({} -> {})", a, e),
                        (Some(a), None) => format!(" ({})", a),
                        _ => String::new(),
                    };
                    txt.push_str(&format!(
                        "- [{:?}] {}{}: {}\n",
                        c.status, c.label, comp, c.explanation
                    ));
                }
            }
            txt
        }
        ReportTarget::Job { job_id } => {
            let guard = state.jobs.jobs.read().await;
            let job = guard
                .get(&job_id)
                .ok_or_else(|| AppError::new(ErrorCode::Internal, "Job not found", Some(job_id)))?;

            let mut txt = format!(
                "FRAMEFORGE EXPORT REPORT\n\
                 ========================\n\n\
                 Job ID: {}\n\
                 Source: {}\n\
                 Output: {}\n\
                 Destination: {}\n\
                 State: {:?}\n\
                 Created: {}\n",
                job.id,
                job.source_path,
                job.plan.output_path,
                job.profile_name,
                job.state,
                job.created_at
            );

            if let Some(r) = &job.report {
                txt.push_str("\nCOMPARE:\n");
                for row in &r.compare {
                    txt.push_str(&format!(
                        "- {}: {} -> {}\n",
                        row.label, row.before, row.after
                    ));
                }
                txt.push_str("\nVALIDATION CHECKS:\n");
                for val in &r.validation {
                    txt.push_str(&format!(
                        "- [{:?}] {}: {}\n",
                        val.result,
                        val.label,
                        val.detail.as_deref().unwrap_or("Pass")
                    ));
                }
                if !r.notes.is_empty() {
                    txt.push_str("\nNOTES:\n");
                    for n in &r.notes {
                        txt.push_str(&format!("- {}\n", n));
                    }
                }
            }
            txt
        }
    };

    std::fs::write(&path, content).map_err(AppError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn reveal_in_folder(path: String) -> Result<(), AppError> {
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(AppError::internal)
}

#[tauri::command]
pub async fn retest_encoders(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ff_core::types::EncoderInfo>, AppError> {
    let (ffmpeg_path, current_encoders) = {
        let lock = state.tools.read().await;
        let t = lock.as_ref().ok_or_else(|| {
            AppError::new(ErrorCode::ToolsMissing, "Tools not detected yet.", None)
        })?;
        let ff_path = t
            .ffmpeg
            .as_ref()
            .map(|f| PathBuf::from(&f.path))
            .ok_or_else(|| {
                AppError::new(ErrorCode::ToolsMissing, "FFmpeg path not found.", None)
            })?;
        (ff_path, t.encoders.clone())
    };

    let tested = ff_core::retest_encoders(&ffmpeg_path, &current_encoders).await;
    {
        let mut lock = state.tools.write().await;
        if let Some(t) = lock.as_mut() {
            t.encoders = tested.clone();
        }
    }
    Ok(tested)
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Result<SettingsState, AppError> {
    let guard = state.settings.read().await;
    Ok(build_settings_state(&guard, &state).await)
}

#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<SettingsState, AppError> {
    let tools_lock = state.tools.read().await.clone();
    let known_ids: Vec<String> = {
        let prof_lock = state.profiles.read().await;
        prof_lock
            .list_summaries()
            .iter()
            .map(|p| p.id.clone())
            .collect()
    };

    let current = state.settings.read().await.clone();
    let mut updated = ff_core::settings::merge_patch(&current, &patch);
    ff_core::settings::clamp_settings(&mut updated, Some(&state.paths.video_dir), Some(&known_ids));

    // Validate per Phase 6B Step 3
    ff_core::settings::validate_settings(&updated, tools_lock.as_ref())?;

    // Apply concurrency to jobs manager
    state
        .jobs
        .set_max_concurrent(updated.max_concurrent_jobs as usize);
    state.jobs.set_app_settings(updated.clone());

    // Cache limit eviction if changed
    if updated.cache_limit_gb != current.cache_limit_gb {
        let effective_cache_dir = if let Some(ref c) = updated.cache_dir {
            PathBuf::from(c)
        } else {
            state.paths.cache_dir.clone()
        };
        let limit_bytes = (updated.cache_limit_gb as u64) * 1024 * 1024 * 1024;
        let _ = ff_core::media_cache::evict(&effective_cache_dir, limit_bytes);
    }

    // Apply profile flags to registry
    {
        let mut prof_guard = state.profiles.write().await;
        let summaries = prof_guard.list_summaries();
        for p in &summaries {
            let is_pinned = updated.pinned_profiles.contains(&p.id);
            let is_enabled = !updated.disabled_profiles.contains(&p.id);
            let _ = prof_guard.set_profile_flags(&p.id, is_enabled, is_pinned);
        }
    }

    // Save atomically
    ff_core::settings::save_settings(&state.paths.config_dir, &updated)?;

    {
        let mut s_guard = state.settings.write().await;
        *s_guard = updated.clone();
    }

    let new_state = build_settings_state(&updated, &state).await;
    let _ = app.emit("settings://changed", &new_state);

    Ok(new_state)
}

#[tauri::command]
pub async fn reset_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<SettingsState, AppError> {
    let current_override = state.ffmpeg_dir_override.read().await.clone();
    let default_output_dir = state.paths.video_dir.join("FrameForge");
    let mut def = AppSettings {
        output_dir: default_output_dir.to_string_lossy().to_string(),
        ffmpeg_dir_override: current_override
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        ..Default::default()
    };

    let known_ids: Vec<String> = {
        let prof_lock = state.profiles.read().await;
        prof_lock
            .list_summaries()
            .iter()
            .map(|p| p.id.clone())
            .collect()
    };
    ff_core::settings::clamp_settings(&mut def, Some(&state.paths.video_dir), Some(&known_ids));

    state
        .jobs
        .set_max_concurrent(def.max_concurrent_jobs as usize);
    state.jobs.set_app_settings(def.clone());

    ff_core::settings::save_settings(&state.paths.config_dir, &def)?;
    {
        let mut s_guard = state.settings.write().await;
        *s_guard = def.clone();
    }

    let new_state = build_settings_state(&def, &state).await;
    let _ = app.emit("settings://changed", &new_state);

    Ok(new_state)
}

#[tauri::command]
pub async fn open_log_folder(state: tauri::State<'_, AppState>) -> Result<(), AppError> {
    tauri_plugin_opener::reveal_item_in_dir(&state.paths.log_dir).map_err(AppError::internal)
}

#[tauri::command]
pub async fn relaunch(app: tauri::AppHandle) -> Result<(), AppError> {
    app.restart();
}

#[tauri::command]
pub async fn cache_size(state: tauri::State<'_, AppState>) -> Result<u64, AppError> {
    let settings = state.settings.read().await;
    let cache_dir = if let Some(ref c) = settings.cache_dir {
        PathBuf::from(c)
    } else {
        state.paths.cache_dir.clone()
    };
    tokio::task::spawn_blocking(move || {
        Ok(ff_core::media_cache::compute_directory_size(&cache_dir))
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string(), None))?
}

#[tauri::command]
pub async fn clear_cache(state: tauri::State<'_, AppState>) -> Result<u64, AppError> {
    // Refuse while a preview is rendering per Phase 6B Step 6
    let active_previews = state.preview_cancellations.read().await;
    if !active_previews.is_empty() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "Wait for the preview to finish.",
            None,
        ));
    }
    drop(active_previews);

    let settings = state.settings.read().await;
    let cache_dir = if let Some(ref c) = settings.cache_dir {
        PathBuf::from(c)
    } else {
        state.paths.cache_dir.clone()
    };
    tokio::task::spawn_blocking(move || ff_core::media_cache::clear_cache_dir(&cache_dir))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string(), None))?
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
    let _ = app.emit("file://updated", &entry);

    // Auto-start quality scan if probing succeeded
    if entry.error.is_none() && entry.media.is_some() {
        let app_scan = app.clone();
        let state_scan = state.clone();
        let fid_scan = file_id.clone();
        tauri::async_runtime::spawn(async move {
            scan_task(app_scan, state_scan, fid_scan).await;
        });
    }
}

pub async fn scan_task(app: tauri::AppHandle, state: AppState, file_id: String) {
    let permit = match state.scan_semaphore.acquire().await {
        Ok(p) => p,
        Err(_) => return,
    };

    // Pause if an export is currently encoding (PRD §19)
    while state
        .jobs
        .list_jobs()
        .await
        .iter()
        .any(|j| j.state == ff_core::types::JobState::Encoding)
    {
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
    }

    let file = match state.files.get_file(&file_id).await {
        Some(f) => f,
        None => return,
    };

    let media = match file.media.as_ref() {
        Some(m) => m.clone(),
        None => return,
    };

    let tools_status = {
        let lock = state.tools.read().await;
        match lock.clone() {
            Some(t) => t,
            None => return,
        }
    };

    let tool_paths = match (tools_status.ffmpeg_path(), tools_status.ffprobe_path()) {
        (Some(ffmpeg), Some(ffprobe)) => ff_core::types::ToolPaths {
            ffmpeg,
            ffprobe,
            filters: tools_status.filters.clone(),
        },
        _ => return,
    };

    let source_path = PathBuf::from(&file.path);
    let cache_dir = state.paths.cache_dir.clone();
    let source_hash = file.stem.clone();

    // 1. Calculate sample points & extract sample frames
    let (timestamps, _, _) = ff_core::compute_sample_timestamps(media.duration_s);
    let samples = match ff_core::extract_sample_frames(
        &tool_paths,
        &source_path,
        &cache_dir,
        &source_hash,
        &timestamps,
    ) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("Failed to extract sample frames: {e}");
            return;
        }
    };

    // Emit scanning state
    let total_steps = (timestamps.len() + 1) as u32;
    let mut updated_file = file.clone();
    updated_file.state = FileState::Scanning {
        done: 0,
        total: total_steps,
    };
    state.files.update_file(updated_file.clone()).await;
    let _ = app.emit("files://state_changed", &updated_file);
    let _ = app.emit("file://updated", &updated_file);

    let app_for_prog = app.clone();
    let file_id_for_prog = file_id.clone();
    let state_files = state.files.clone();

    let scan_res = tokio::task::spawn_blocking(move || {
        ff_core::run_quality_scan(
            &tool_paths,
            &source_path,
            &media,
            &samples,
            None,
            move |done, total| {
                let app_p = app_for_prog.clone();
                let f_id_p = file_id_for_prog.clone();
                let sf = state_files.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(mut f) = sf.get_file(&f_id_p).await {
                        f.state = FileState::Scanning { done, total };
                        sf.update_file(f.clone()).await;
                        let _ = app_p.emit("files://state_changed", &f);
                        let _ = app_p.emit("file://updated", &f);
                    }
                });
            },
        )
    })
    .await;

    drop(permit);

    if let Ok(Ok(report)) = scan_res {
        let mut final_file = match state.files.get_file(&file_id).await {
            Some(f) => f,
            None => return,
        };

        // If interlaced detected, upgrade VideoInfo.scan (A8) and re-run compat
        let has_interlaced = report.findings.iter().any(|f| f.id == "interlacing");
        if has_interlaced {
            if let Some(ref mut video) = final_file.media.as_mut().and_then(|m| m.video.as_mut()) {
                if video.scan == ff_core::types::Scan::Progressive
                    || video.scan == ff_core::types::Scan::Unknown
                {
                    video.scan = ff_core::types::Scan::InterlacedTff;
                }
            }
        }

        final_file.quality = Some(report);
        final_file.state = FileState::Ready;
        state.files.update_file(final_file.clone()).await;

        let _ = app.emit("files://state_changed", &final_file);
        let _ = app.emit("file://updated", &final_file);

        // Re-evaluate compat across all profiles
        if let Some(ref media) = final_file.media {
            let reg = state.profiles.read().await;
            let mut summaries = Vec::new();
            let mut cache = state.compat_cache.write().await;

            for summ in reg.list_summaries() {
                if !summ.enabled {
                    continue;
                }
                if let Some(prof) = reg.get_profile(&summ.id) {
                    let rep =
                        ff_core::check_compat(media, final_file.quality.as_ref(), prof, &file_id);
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
    }
}

#[tauri::command]
pub async fn start_quality_scan(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    file_id: String,
) -> Result<(), AppError> {
    let app_clone = app.clone();
    let state_clone = (*state).clone();
    tauri::async_runtime::spawn(async move {
        scan_task(app_clone, state_clone, file_id).await;
    });
    Ok(())
}

#[tauri::command]
pub async fn render_preview(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    file_id: String,
    settings: ff_core::types::ExportSettings,
    with_clip: bool,
) -> Result<(), AppError> {
    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let media = file
        .media
        .as_ref()
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotAVideo,
                "Video not probed yet.",
                Some(file_id.clone()),
            )
        })?
        .clone();

    let reg = state.profiles.read().await;
    let profile = reg
        .get_profile(&settings.profile_id)
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::ProfileInvalid,
                "Profile not found.",
                Some(settings.profile_id.clone()),
            )
        })?
        .clone();
    drop(reg);

    let tools_status = {
        let lock = state.tools.read().await;
        lock.clone()
            .ok_or_else(|| AppError::new(ErrorCode::ToolsMissing, "Tools not detected.", None))?
    };

    let tool_paths = match (tools_status.ffmpeg_path(), tools_status.ffprobe_path()) {
        (Some(ffmpeg), Some(ffprobe)) => ff_core::types::ToolPaths {
            ffmpeg,
            ffprobe,
            filters: tools_status.filters.clone(),
        },
        _ => {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg path not found",
                None,
            ))
        }
    };

    // Cancellation: cancel previous preview for this file_id
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let mut map = state.preview_cancellations.write().await;
        if let Some(old_cancel) = map.insert(file_id.clone(), cancel.clone()) {
            old_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    let source_path = PathBuf::from(&file.path);
    let source_hash = file.stem.clone();
    let cache_dir = state.paths.cache_dir.clone();
    let findings = file
        .quality
        .as_ref()
        .map(|q| q.findings.clone())
        .unwrap_or_default();
    let samples = file
        .quality
        .as_ref()
        .map(|q| q.samples.clone())
        .unwrap_or_default();

    let app_handle = app.clone();
    let f_id = file_id.clone();
    let preview_hashes = state.preview_hashes.clone();

    let (preview_frames, thread_limit, effective_cache_dir, cache_limit_bytes) = {
        let s_guard = state.settings.read().await;
        let c_dir = if let Some(ref c) = s_guard.cache_dir {
            PathBuf::from(c)
        } else {
            state.paths.cache_dir.clone()
        };
        (
            s_guard.preview_frames,
            s_guard.thread_limit,
            c_dir,
            (s_guard.cache_limit_gb as u64) * 1024 * 1024 * 1024,
        )
    };

    tauri::async_runtime::spawn(async move {
        let app_prog = app_handle.clone();
        let f_id_prog = f_id.clone();

        let cancel_run = cancel.clone();
        let res = tokio::task::spawn_blocking(move || {
            ff_core::render_preview_sync(
                &tool_paths,
                &source_path,
                &source_hash,
                &media,
                &profile,
                &settings,
                &findings,
                &samples,
                &cache_dir,
                with_clip,
                preview_frames,
                thread_limit,
                Some(cancel_run),
                |done, total| {
                    let _ = app_prog.emit(
                        "preview://progress",
                        &serde_json::json!({
                            "file_id": f_id_prog,
                            "done": done,
                            "total": total,
                        }),
                    );
                },
            )
        })
        .await;

        let _ = ff_core::media_cache::evict(&effective_cache_dir, cache_limit_bytes);

        match res {
            Ok(Ok(mut preview_result)) => {
                preview_result.file_id = f_id.clone();
                preview_hashes
                    .write()
                    .await
                    .insert(f_id.clone(), preview_result.settings_hash.clone());
                let _ = app_handle.emit("preview://ready", &preview_result);
            }
            Ok(Err(e)) => {
                if e.code != ErrorCode::Cancelled {
                    let _ = app_handle.emit(
                        "preview://failed",
                        &serde_json::json!({
                            "file_id": f_id,
                            "error": e,
                        }),
                    );
                }
            }
            Err(join_err) => {
                tracing::error!("Preview blocking task panicked: {join_err}");
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn get_full_res_sample(
    state: tauri::State<'_, AppState>,
    file_id: String,
    index: u32,
) -> Result<String, AppError> {
    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;
    let quality = file
        .quality
        .as_ref()
        .ok_or_else(|| AppError::new(ErrorCode::Internal, "Quality scan not run yet.", None))?;
    let sample = quality
        .samples
        .iter()
        .find(|s| s.index == index)
        .ok_or_else(|| AppError::new(ErrorCode::Internal, "Sample index not found", None))?;

    let tools_status = {
        let lock = state.tools.read().await;
        lock.clone()
            .ok_or_else(|| AppError::new(ErrorCode::ToolsMissing, "Tools not detected.", None))?
    };

    let tool_paths = match (tools_status.ffmpeg_path(), tools_status.ffprobe_path()) {
        (Some(ffmpeg), Some(ffprobe)) => ff_core::types::ToolPaths {
            ffmpeg,
            ffprobe,
            filters: tools_status.filters.clone(),
        },
        _ => {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg path not found",
                None,
            ))
        }
    };

    let source_path = PathBuf::from(&file.path);
    let cache_dir = state.paths.cache_dir.clone();
    let source_hash = file.stem.clone();

    let full_path = ff_core::extract_full_res_sample(
        &tool_paths,
        &source_path,
        &cache_dir,
        &source_hash,
        index,
        sample.time_s,
    )?;

    Ok(full_path.to_string_lossy().to_string())
}
