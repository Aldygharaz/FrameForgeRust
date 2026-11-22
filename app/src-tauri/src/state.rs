use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::Manager;
use tokio::sync::RwLock;

use ff_core::{
    types::{CompatReport, ToolsStatus},
    FileRegistry, ProfileRegistry,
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
}

impl AppState {
    pub fn new(paths: AppPaths) -> Self {
        let mut profiles = ProfileRegistry::new();
        let user_prof_dir = paths.config_dir.join("profiles");
        let _ = profiles.load_user_profiles(&user_prof_dir);

        Self {
            paths: Arc::new(paths),
            tools: Arc::new(RwLock::new(None)),
            ffmpeg_dir_override: Arc::new(RwLock::new(None)),
            files: Arc::new(FileRegistry::new()),
            profiles: Arc::new(RwLock::new(profiles)),
            compat_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}
