use serde::Serialize;
use std::path::PathBuf;
use tauri::Emitter;

// Global lock acquisition order: settings -> tools -> profiles -> compat_cache;
// never take an earlier lock while holding a later one (G1 / H9.3).
// Always clone and drop each guard before taking another lock whenever possible.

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

    let configured_cache_dir = if let Some(ref c) = settings.cache_dir {
        PathBuf::from(c)
    } else {
        state.paths.cache_dir.clone()
    };

    let cache_bytes = state.get_or_compute_cache_bytes().await;
    let output_path = PathBuf::from(&settings.output_dir);
    let output_free_bytes = get_free_disk_space(&output_path);

    let restart_needed = state.initial_cache_dir != configured_cache_dir;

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

fn spawn_background_encoder_retest(app: tauri::AppHandle, state: AppState, status: ToolsStatus) {
    use ff_core::types::{EncoderKind, SmokeTest};
    use std::sync::atomic::Ordering;

    if !status.ok {
        return;
    }
    let has_untested_hw = status
        .encoders
        .iter()
        .any(|e| e.kind != EncoderKind::Cpu && e.smoke_test == SmokeTest::NotRun);
    if !has_untested_hw {
        return;
    }
    let Some(ffmpeg_path) = status.ffmpeg_path() else {
        return;
    };
    if state
        .retest_running
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let encoders = status.encoders.clone();
    tauri::async_runtime::spawn(async move {
        let tested = ff_core::retest_encoders(&ffmpeg_path, &encoders).await;
        let updated_status = {
            let mut lock = state.tools.write().await;
            if let Some(t) = lock.as_mut() {
                if t.ffmpeg_path().as_ref() == Some(&ffmpeg_path) {
                    t.encoders = tested;
                    Some(t.clone())
                } else {
                    None
                }
            } else {
                None
            }
        };
        state.retest_running.store(false, Ordering::Release);
        if let Some(updated) = updated_status {
            state.jobs.set_tools(updated.clone());
            let _ = app.emit("tools://changed", &updated);
        }
    });
}

#[tauri::command]
pub async fn get_tools_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    refresh: Option<bool>,
) -> Result<ToolsStatus, AppError> {
    let mut should_retest = false;
    let status = {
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
            state.jobs.set_tools(status.clone());
            should_retest = true;
            *lock = Some(status);
        }
        lock.as_ref().unwrap().clone()
    };

    if should_retest {
        spawn_background_encoder_retest(app, (*state).clone(), status.clone());
    }

    Ok(status)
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
    state.jobs.set_tools(status.clone());

    {
        let mut lock = state.tools.write().await;
        *lock = Some(status.clone());
    }

    app.emit("tools://changed", &status)
        .map_err(AppError::internal)?;
    spawn_background_encoder_retest(app, (*state).clone(), status.clone());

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
    state.jobs.set_tools(status.clone());

    {
        let mut lock = state.tools.write().await;
        *lock = Some(status.clone());
    }

    app.emit("tools://changed", &status)
        .map_err(AppError::internal)?;
    spawn_background_encoder_retest(app, (*state).clone(), status.clone());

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
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    file_id: String,
) -> Result<(), AppError> {
    state.files.remove_file(&file_id).await;
    state.preview_hashes.write().await.remove(&file_id);
    let mut cache = state.compat_cache.write().await;
    cache.retain(|(f_id, _), _| f_id != &file_id);
    let _ = app.emit("files://removed", &file_id);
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
    // Follow strict lock order: settings -> profiles -> compat_cache (E13/E14)
    let (summary, new_settings) = {
        let mut s_guard = state.settings.write().await;
        let mut reg = state.profiles.write().await;
        let summary = reg.set_profile_flags(&profile_id, enabled, pinned)?;

        {
            let mut cache = state.compat_cache.write().await;
            cache.retain(|(_, p_id), _| p_id != &profile_id);
        }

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
        (summary, s_guard.clone())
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

    let prev_hash = state.preview_hashes.read().await.get(&file_id).cloned();
    let app_settings = state.settings.read().await.clone();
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

    let profile = {
        let reg = state.profiles.read().await;
        reg.get_profile(&settings.profile_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::ProfileInvalid,
                    "Profile not found.",
                    Some(settings.profile_id.clone()),
                )
            })?
    };

    let reserved = std::collections::HashSet::new();
    let plan_ctx = ff_core::plan::PlanCtx {
        reserved_paths: &reserved,
        preview_hash: prev_hash.as_deref(),
        temp_jobs_dir: None,
        app_settings: Some(&app_settings),
    };

    let built = ff_core::build_plan(&file, &profile, &settings, &tools, &plan_ctx)?;
    Ok(built.summary)
}

#[tauri::command]
pub async fn enqueue_export(
    state: tauri::State<'_, AppState>,
    file_id: String,
    settings: ff_core::types::ExportSettings,
) -> Result<ff_core::types::Job, AppError> {
    let tools = {
        let lock = state.tools.read().await;
        let t = lock.clone();
        let ok = t.as_ref().map(|t| t.ok).unwrap_or(false);
        if !ok {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first. FFmpeg or FFprobe was not found.",
                None,
            ));
        }
        t
    };

    let file = state.files.get_file(&file_id).await.ok_or_else(|| {
        AppError::new(
            ErrorCode::Unreadable,
            "File not found.",
            Some(file_id.clone()),
        )
    })?;

    let prev_hash = state.preview_hashes.read().await.get(&file_id).cloned();
    let app_settings = state.settings.read().await.clone();
    let reg = state.profiles.read().await;
    state
        .jobs
        .enqueue_with_tools(
            &file,
            &reg,
            settings,
            tools.as_ref(),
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

    let app_settings = state.settings.read().await.clone();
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

    let profiles = {
        let reg = state.profiles.read().await;
        let mut out = Vec::new();
        for pid in profile_ids {
            if let Some(p) = reg.get_profile(&pid) {
                out.push(p.clone());
            }
        }
        out
    };

    let reserved = std::collections::HashSet::new();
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
    let tools = {
        let lock = state.tools.read().await;
        let t = lock.clone();
        let ok = t.as_ref().map(|t| t.ok).unwrap_or(false);
        if !ok {
            return Err(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first. FFmpeg or FFprobe was not found.",
                None,
            ));
        }
        t
    };

    let mut jobs = Vec::new();
    let mut last_error = None;
    let app_settings = state.settings.read().await.clone();
    let reg = state.profiles.read().await;
    let preview_hashes = state.preview_hashes.read().await;

    for file_id in file_ids {
        let file = match state.files.get_file(&file_id).await {
            Some(f) => f,
            None => continue,
        };
        let prev_hash = preview_hashes.get(&file_id).cloned();

        for profile_id in &profile_ids {
            let mut s = settings.clone();
            s.profile_id = profile_id.clone();
            match state
                .jobs
                .enqueue_with_tools(
                    &file,
                    &reg,
                    s,
                    tools.as_ref(),
                    prev_hash.as_deref(),
                    Some(&app_settings),
                )
                .await
            {
                Ok(j) => jobs.push(j),
                Err(e) => last_error = Some(e),
            }
        }
    }

    match last_error {
        Some(e) if jobs.is_empty() => Err(e),
        _ => Ok(jobs),
    }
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
                Some(old_job.file_id.clone()),
            )
        })?;

    let tools = state.tools.read().await.clone();
    let prev_hash = state
        .preview_hashes
        .read()
        .await
        .get(&old_job.file_id)
        .cloned();
    let app_settings = state.settings.read().await.clone();
    let reg = state.profiles.read().await;
    state
        .jobs
        .enqueue_with_tools(
            &file,
            &reg,
            old_job.settings,
            tools.as_ref(),
            prev_hash.as_deref(),
            Some(&app_settings),
        )
        .await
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

            ff_core::report::format_compat_report(&file, &profile.name, report.as_ref())
        }
        ReportTarget::Job { job_id } => {
            let guard = state.jobs.jobs.read().await;
            let job = guard
                .get(&job_id)
                .ok_or_else(|| AppError::new(ErrorCode::Internal, "Job not found", Some(job_id)))?;

            ff_core::report::format_job_report(job)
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
    app: tauri::AppHandle,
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
    let updated_status = {
        let mut lock = state.tools.write().await;
        if let Some(t) = lock.as_mut() {
            t.encoders = tested.clone();
            Some(t.clone())
        } else {
            None
        }
    };
    if let Some(updated) = updated_status {
        state.jobs.set_tools(updated.clone());
        let _ = app.emit("tools://changed", &updated);
    }
    Ok(tested)
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Result<SettingsState, AppError> {
    let current = state.settings.read().await.clone();
    Ok(build_settings_state(&current, &state).await)
}

#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<SettingsState, AppError> {
    let tools_lock = state.tools.read().await.clone();

    // Hold settings write lock for the entire read-merge-clamp-validate-save-write sequence (E13)
    let (updated, cache_limit_changed, new_limit_bytes) = {
        let mut s_guard = state.settings.write().await;
        let mut prof_guard = state.profiles.write().await;
        let summaries = prof_guard.list_summaries();
        let known_ids: Vec<String> = summaries.iter().map(|p| p.id.clone()).collect();

        let mut updated = ff_core::settings::merge_patch(&s_guard, &patch);
        if let Some(Some(ref raw_cache)) = patch.cache_dir {
            let norm = ff_core::settings::normalize_cache_dir(raw_cache);
            updated.cache_dir = if norm.is_empty() { None } else { Some(norm) };
        }
        ff_core::settings::clamp_settings(
            &mut updated,
            Some(&state.paths.video_dir),
            Some(&known_ids),
        );

        ff_core::settings::validate_settings(&updated, tools_lock.as_ref())?;

        state
            .jobs
            .set_max_concurrent(updated.max_concurrent_jobs as usize);
        state.jobs.set_app_settings(updated.clone());

        for p in &summaries {
            let is_pinned = updated.pinned_profiles.contains(&p.id);
            let is_enabled = !updated.disabled_profiles.contains(&p.id);
            let _ = prof_guard.set_profile_flags(&p.id, is_enabled, is_pinned);
        }

        ff_core::settings::save_settings(&state.paths.config_dir, &updated)?;
        let limit_changed = updated.cache_limit_gb != s_guard.cache_limit_gb;
        let limit_bytes = (updated.cache_limit_gb as u64) * 1024 * 1024 * 1024;
        *s_guard = updated.clone();
        (updated, limit_changed, limit_bytes)
    };

    if cache_limit_changed {
        let evict_dir = state.effective_cache_dir();
        if let Ok(sz) = tokio::task::spawn_blocking(move || {
            let _ = ff_core::media_cache::evict(&evict_dir, new_limit_bytes);
            ff_core::media_cache::compute_directory_size(&evict_dir)
        })
        .await
        {
            state
                .cached_cache_bytes
                .store(sz, std::sync::atomic::Ordering::Relaxed);
            state
                .cached_cache_ready
                .store(true, std::sync::atomic::Ordering::Release);
        }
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

    let (def, updated_summaries) = {
        let mut s_guard = state.settings.write().await;
        let mut prof_guard = state.profiles.write().await;
        let summaries = prof_guard.list_summaries();
        let known_ids: Vec<String> = summaries.iter().map(|p| p.id.clone()).collect();

        let mut def = AppSettings {
            output_dir: default_output_dir.to_string_lossy().to_string(),
            ffmpeg_dir_override: current_override
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            ..Default::default()
        };
        ff_core::settings::clamp_settings(&mut def, Some(&state.paths.video_dir), Some(&known_ids));

        // Reset pinned/hidden flags on live profile registry too (E12)
        for p in &summaries {
            let _ = prof_guard.set_profile_flags(&p.id, true, false);
        }
        let updated_summaries = prof_guard.list_summaries();
        state.compat_cache.write().await.clear();

        state
            .jobs
            .set_max_concurrent(def.max_concurrent_jobs as usize);
        state.jobs.set_app_settings(def.clone());

        ff_core::settings::save_settings(&state.paths.config_dir, &def)?;
        *s_guard = def.clone();
        (def, updated_summaries)
    };

    let _ = app.emit("profiles://changed", &updated_summaries);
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
pub async fn get_cli_path() -> Result<String, AppError> {
    let exe_name = if cfg!(windows) {
        "frameforge-cli.exe"
    } else {
        "frameforge-cli"
    };
    let cli_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(exe_name)))
        .unwrap_or_else(|| PathBuf::from(exe_name));
    Ok(cli_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cache_size(state: tauri::State<'_, AppState>) -> Result<u64, AppError> {
    let cache_dir = state.effective_cache_dir();
    let sz = tokio::task::spawn_blocking(move || {
        Ok::<u64, AppError>(ff_core::media_cache::compute_directory_size(&cache_dir))
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string(), None))??;
    state
        .cached_cache_bytes
        .store(sz, std::sync::atomic::Ordering::Relaxed);
    state
        .cached_cache_ready
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(sz)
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

    // Refuse while any export job is actively writing to cache/jobs (E11)
    let active_export = state.jobs.list_jobs().await.into_iter().any(|j| {
        matches!(
            j.state,
            ff_core::types::JobState::Preparing
                | ff_core::types::JobState::Encoding
                | ff_core::types::JobState::Validating
        )
    });
    if active_export {
        return Err(AppError::new(
            ErrorCode::Internal,
            "Wait for running exports to finish before clearing the cache.",
            None,
        ));
    }

    let cache_dir = state.effective_cache_dir();
    let freed =
        tokio::task::spawn_blocking(move || ff_core::media_cache::clear_cache_dir(&cache_dir))
            .await
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string(), None))??;
    state
        .cached_cache_bytes
        .store(0, std::sync::atomic::Ordering::Relaxed);
    state
        .cached_cache_ready
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(freed)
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

    // Files can arrive before the startup detection has finished; wait for it
    // (or run it) instead of failing them with "FFmpeg is needed first".
    let tools = {
        let mut lock = state.tools.write().await;
        if lock.is_none() {
            let override_dir = state.ffmpeg_dir_override.read().await.clone();
            let found = ff_core::tools::discover(override_dir.as_deref()).await;
            state.jobs.set_tools(found.clone());
            *lock = Some(found);
        }
        lock.clone().expect("set above")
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
            let cache_dir = state.effective_cache_dir();
            let (thumb, poster) = ff_core::media_cache::generate_thumb_and_poster(
                &tools, &file_path, duration, &cache_dir,
            )
            .await;
            state.spawn_refresh_cache_size();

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

    let thread_limit = {
        let s = state.settings.read().await;
        s.thread_limit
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
    let cache_dir = state.effective_cache_dir();
    let source_hash = ff_core::media_cache::source_cache_hash(&source_path, media.size_bytes);

    // 1. Calculate sample points & extract sample frames
    let (timestamps, _, _) = ff_core::compute_sample_timestamps(media.duration_s);
    // FFmpeg is waited on, so keep it off the async threads.
    let extracted = {
        let (tools, source, cache, hash, times) = (
            tool_paths.clone(),
            source_path.clone(),
            cache_dir.clone(),
            source_hash.clone(),
            timestamps.clone(),
        );
        tokio::task::spawn_blocking(move || {
            ff_core::extract_sample_frames(&tools, &source, &cache, &hash, &times)
        })
        .await
        .map_err(AppError::internal)
        .and_then(|r| r)
    };
    let samples = match extracted {
        Ok(s) => {
            state.spawn_refresh_cache_size();
            s
        }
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
        ff_core::run_quality_scan_with_threads(
            &tool_paths,
            &source_path,
            &media,
            &samples,
            Some(thread_limit as u32),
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

    if !matches!(scan_res, Ok(Ok(_))) {
        // A failed scan must not leave the file stuck on "Scanning".
        tracing::warn!(
            "Quality scan failed for {file_id}: {:?}",
            scan_res.as_ref().map(|r| r.as_ref().err())
        );
        if let Some(mut f) = state.files.get_file(&file_id).await {
            f.state = FileState::Ready;
            state.files.update_file(f.clone()).await;
            let _ = app.emit("files://state_changed", &f);
            let _ = app.emit("file://updated", &f);
        }
    }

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
            cache.retain(|(f_id, _), _| f_id != &file_id);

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
    let source_hash = ff_core::media_cache::source_cache_hash(&source_path, media.size_bytes);
    let cache_dir = state.effective_cache_dir();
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
    let preview_cancellations = state.preview_cancellations.clone();
    let state_for_cache = (*state).clone();

    let (preview_frames, thread_limit, cache_limit_bytes) = {
        let s_guard = state.settings.read().await;
        (
            s_guard.preview_frames,
            s_guard.thread_limit,
            (s_guard.cache_limit_gb as u64) * 1024 * 1024 * 1024,
        )
    };

    tauri::async_runtime::spawn(async move {
        let app_prog = app_handle.clone();
        let f_id_prog = f_id.clone();

        let cancel_run = cancel.clone();
        let render_dir = cache_dir.clone();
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
                &render_dir,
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

        let evict_dir = cache_dir.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let _ = ff_core::media_cache::evict(&evict_dir, cache_limit_bytes);
        })
        .await;
        state_for_cache.spawn_refresh_cache_size();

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

        // Remove cancellation entry only if this Arc is still the active entry for f_id (E5)
        {
            let mut map = preview_cancellations.write().await;
            if let Some(existing) = map.get(&f_id) {
                if std::sync::Arc::ptr_eq(existing, &cancel) {
                    map.remove(&f_id);
                }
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
    let cache_dir = state.effective_cache_dir();
    let size_bytes = file
        .media
        .as_ref()
        .map(|m| m.size_bytes)
        .unwrap_or(file.size_bytes);
    let source_hash = ff_core::media_cache::source_cache_hash(&source_path, size_bytes);

    let time_s = sample.time_s;
    let full_path = tokio::task::spawn_blocking(move || {
        ff_core::extract_full_res_sample(
            &tool_paths,
            &source_path,
            &cache_dir,
            &source_hash,
            index,
            time_s,
        )
    })
    .await
    .map_err(AppError::internal)??;

    Ok(full_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::RwLock;

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn g1_settings_and_plan_lock_order_never_deadlocks() {
        let settings = Arc::new(RwLock::new(ff_core::types::AppSettings::default()));
        let profiles = Arc::new(RwLock::new(ff_core::ProfileRegistry::new()));

        let s1 = settings.clone();
        let p1 = profiles.clone();
        let writer = tokio::spawn(async move {
            for i in 0..1000u16 {
                let mut sg = s1.write().await;
                let mut pg = p1.write().await;
                sg.thread_limit = i % 8;
                let _ = pg.set_profile_flags("youtube-standard", true, i % 2 == 0);
            }
        });

        let s2 = settings.clone();
        let p2 = profiles.clone();
        let planner = tokio::spawn(async move {
            for _ in 0..1000u16 {
                // build_plan / build_batch_plan sequence: clone settings & drop BEFORE locking profiles
                let _cloned_settings = { s2.read().await.clone() };
                let _cloned_profile = { p2.read().await.get_profile("youtube-standard").cloned() };
            }
        });

        let res = tokio::time::timeout(Duration::from_secs(5), async {
            writer.await.expect("writer task");
            planner.await.expect("planner task");
        })
        .await;
        assert!(
            res.is_ok(),
            "settings + profiles lock sequences must finish without deadlock"
        );
    }
}
