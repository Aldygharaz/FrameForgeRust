use std::path::{Path, PathBuf};
use tauri::Manager;
use tokio::sync::RwLock;

use ff_core::types::ToolsStatus;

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

#[allow(dead_code)]
pub struct AppState {
    pub paths: AppPaths,
    pub tools: RwLock<Option<ToolsStatus>>,
    pub ffmpeg_dir_override: RwLock<Option<PathBuf>>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Self {
        Self {
            paths,
            tools: RwLock::new(None),
            ffmpeg_dir_override: RwLock::new(None),
        }
    }
}
