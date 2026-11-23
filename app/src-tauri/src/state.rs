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
}

impl AppState {
    pub fn new<R: tauri::Runtime>(app: tauri::AppHandle<R>, paths: AppPaths) -> Self {
        let mut profiles = ProfileRegistry::new();
        let user_prof_dir = paths.config_dir.join("profiles");
        let _ = profiles.load_user_profiles(&user_prof_dir);

        let app_handle = app.clone();
        let emit_job = Arc::new(move |job: &Job| {
            let _ = app_handle.emit("job://updated", job);
        });

        let default_output_dir = paths.video_dir.join("FrameForge");
        let _ = std::fs::create_dir_all(&default_output_dir);
        let default_settings = AppSettings {
            output_dir: default_output_dir.to_string_lossy().to_string(),
            ..Default::default()
        };

        let cache_jobs_dir = paths.cache_dir.join("jobs");
        let _ = std::fs::create_dir_all(&cache_jobs_dir);

        // FFmpeg paths from sidecar or PATH
        let ffmpeg_path = PathBuf::from("ffmpeg");
        let ffprobe_path = PathBuf::from("ffprobe");

        let job_manager = Arc::new(JobManager::new(
            default_settings.max_concurrent_jobs as usize,
            ffmpeg_path,
            ffprobe_path,
            cache_jobs_dir,
            emit_job,
        ));

        // Start worker dispatcher safely in Tauri's async runtime
        let jm_init = job_manager.clone();
        tauri::async_runtime::spawn(async move {
            jm_init.ensure_worker_started();
        });

        Self {
            paths: Arc::new(paths),
            tools: Arc::new(RwLock::new(None)),
            ffmpeg_dir_override: Arc::new(RwLock::new(None)),
            files: Arc::new(FileRegistry::new()),
            profiles: Arc::new(RwLock::new(profiles)),
            compat_cache: Arc::new(RwLock::new(HashMap::new())),
            jobs: job_manager,
            settings: Arc::new(RwLock::new(default_settings)),
            scan_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            preview_cancellations: Arc::new(RwLock::new(HashMap::new())),
            preview_hashes: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}
