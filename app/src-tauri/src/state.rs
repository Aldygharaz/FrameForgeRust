use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::Emitter;
use tauri::Manager;
use tokio::sync::RwLock;

use ff_core::{
    types::{AppSettings, CompatReport, Job, ToolsStatus},
    FileRegistry, JobManager, ProfileRegistry,
};

#[allow(dead_code)]
pub struct AppPaths {
    pub cache_dir: PathBuf,
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
    pub video_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve<R: tauri::Runtime>(
        app: &tauri::AppHandle<R>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let cache_dir = app.path().app_cache_dir()?;
        let config_dir = app.path().app_config_dir()?;
        let log_dir = app.path().app_log_dir()?;
        let video_dir = app
            .path()
            .video_dir()
            .unwrap_or_else(|_| PathBuf::from("."));

        std::fs::create_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&config_dir)?;
        std::fs::create_dir_all(&log_dir)?;

        Ok(Self {
            cache_dir,
            config_dir,
            log_dir,
            video_dir,
        })
    }
}

pub fn init_logging(log_dir: &Path) -> tracing_appender::non_blocking::WorkerGuard {
    let file_appender = tracing_appender::rolling::daily(log_dir, "frameforge.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_writer(non_blocking)
        .finish();

    tracing::subscriber::set_global_default(subscriber).ok();
    guard
}

#[derive(Clone)]
pub struct AppState {
    pub paths: Arc<AppPaths>,
    pub tools: Arc<RwLock<Option<ToolsStatus>>>,
    pub ffmpeg_dir_override: Arc<RwLock<Option<PathBuf>>>,
    pub files: Arc<FileRegistry>,
    pub profiles: Arc<RwLock<ProfileRegistry>>,
    pub compat_cache: Arc<RwLock<HashMap<(String, String), CompatReport>>>,
    pub jobs: Arc<JobManager>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub scan_semaphore: Arc<tokio::sync::Semaphore>,
    pub preview_cancellations: Arc<RwLock<HashMap<String, Arc<std::sync::atomic::AtomicBool>>>>,
    pub preview_hashes: Arc<RwLock<HashMap<String, String>>>,
    pub corrupt_recovered: Arc<std::sync::atomic::AtomicBool>,
    pub initial_cache_dir: PathBuf,
}

impl AppState {
    pub fn new<R: tauri::Runtime>(app: tauri::AppHandle<R>, paths: AppPaths) -> Self {
        let (mut loaded_settings, corrupt_recovered) =
            ff_core::settings::load_settings(&paths.config_dir, Some(&paths.video_dir))
                .unwrap_or_else(|_| (AppSettings::default(), false));

        // Restore ffmpeg override from settings
        let ffmpeg_override = loaded_settings
            .ffmpeg_dir_override
            .as_ref()
            .map(PathBuf::from);

        // Effective cache dir
        let effective_cache_dir = if let Some(ref c) = loaded_settings.cache_dir {
            PathBuf::from(c)
        } else {
            paths.cache_dir.clone()
        };
        let _ = std::fs::create_dir_all(&effective_cache_dir);
        let cache_jobs_dir = effective_cache_dir.join("jobs");
        let _ = std::fs::create_dir_all(&cache_jobs_dir);

        // Asset protocol scope for custom cache dir
        if loaded_settings.cache_dir.is_some() {
            if let Err(e) = app
                .asset_protocol_scope()
                .allow_directory(&effective_cache_dir, true)
            {
                tracing::warn!("Failed to allow custom cache dir in asset protocol scope: {e}");
            }
        }

        // Evict cache at startup per ALGORITHMS A18
        let limit_bytes = (loaded_settings.cache_limit_gb as u64) * 1024 * 1024 * 1024;
        let _ = ff_core::media_cache::evict(&effective_cache_dir, limit_bytes);

        // Initial tool paths from sidecar/override/PATH
        let initial_ffmpeg =
            ff_core::tools::find_tool("ffmpeg", ffmpeg_override.as_deref()).unwrap_or_default();
        let initial_ffprobe =
            ff_core::tools::find_tool("ffprobe", ffmpeg_override.as_deref()).unwrap_or_default();

        let mut profiles = ProfileRegistry::new();
        let user_prof_dir = paths.config_dir.join("profiles");
        let _ = profiles.load_user_profiles(&user_prof_dir);

        // Apply loaded pinned & disabled profile flags to profile registry
        let all_summaries = profiles.list_summaries();
        for p in &all_summaries {
            let is_pinned = loaded_settings.pinned_profiles.contains(&p.id);
            let is_enabled = !loaded_settings.disabled_profiles.contains(&p.id);
            let _ = profiles.set_profile_flags(&p.id, is_enabled, is_pinned);
        }

        // Clamp settings with known profile IDs
        let known_ids: Vec<String> = all_summaries.into_iter().map(|p| p.id).collect();
        ff_core::settings::clamp_settings(
            &mut loaded_settings,
            Some(&paths.video_dir),
            Some(&known_ids),
        );

        let app_handle = app.clone();
        let emit_job = Arc::new(move |job: &Job| {
            let _ = app_handle.emit("job://updated", job);
        });

        let job_manager = Arc::new(JobManager::new(
            loaded_settings.max_concurrent_jobs as usize,
            initial_ffmpeg,
            initial_ffprobe,
            cache_jobs_dir,
            emit_job,
        ));
        job_manager.set_app_settings(loaded_settings.clone());

        // Start worker dispatcher safely in Tauri's async runtime
        let jm_init = job_manager.clone();
        tauri::async_runtime::spawn(async move {
            jm_init.ensure_worker_started();
        });

        Self {
            paths: Arc::new(paths),
            tools: Arc::new(RwLock::new(None)),
            ffmpeg_dir_override: Arc::new(RwLock::new(ffmpeg_override)),
            files: Arc::new(FileRegistry::new()),
            profiles: Arc::new(RwLock::new(profiles)),
            compat_cache: Arc::new(RwLock::new(HashMap::new())),
            jobs: job_manager,
            settings: Arc::new(RwLock::new(loaded_settings)),
            scan_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            preview_cancellations: Arc::new(RwLock::new(HashMap::new())),
            preview_hashes: Arc::new(RwLock::new(HashMap::new())),
            corrupt_recovered: Arc::new(std::sync::atomic::AtomicBool::new(corrupt_recovered)),
            initial_cache_dir: effective_cache_dir,
        }
    }
}
