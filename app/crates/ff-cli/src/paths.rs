use std::path::{Path, PathBuf};

use ff_core::{
    paths::{self, AppDirs},
    settings, tools,
    types::{AppSettings, ToolsStatus},
    ProfileRegistry,
};

pub struct CliError {
    pub exit_code: i32,
    pub code: String,
    pub message: String,
    pub file: Option<String>,
}

impl CliError {
    pub fn bad_input(msg: impl Into<String>) -> Self {
        Self {
            exit_code: 2,
            code: "invalid_input".into(),
            message: msg.into(),
            file: None,
        }
    }

    pub fn tools_missing(msg: impl Into<String>) -> Self {
        Self {
            exit_code: 3,
            code: "tools_missing".into(),
            message: msg.into(),
            file: None,
        }
    }

    pub fn from_app_error(err: ff_core::AppError, file: Option<String>) -> Self {
        use ff_core::ErrorCode;
        let exit_code = match err.code {
            ErrorCode::ToolsMissing | ErrorCode::ToolsTooOld => 3,
            ErrorCode::NotAVideo
            | ErrorCode::Unreadable
            | ErrorCode::ProfileInvalid
            | ErrorCode::InvalidSettings => 2,
            ErrorCode::Cancelled => 130,
            _ => 1,
        };
        let code_str = serde_json::to_value(err.code)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "error".into());
        Self {
            exit_code,
            code: code_str,
            message: err.message,
            file,
        }
    }
}

pub struct CliCtx {
    pub dirs: AppDirs,
    pub settings: AppSettings,
    pub registry: ProfileRegistry,
    pub cache_dir: PathBuf,
    pub use_user_settings: bool,
    pub explicit_ffmpeg_dir: Option<PathBuf>,
}

impl CliCtx {
    pub fn load(no_settings: bool, ffmpeg_dir: Option<PathBuf>) -> Self {
        let dirs = paths::app_dirs();
        let (settings, registry) = if no_settings {
            let mut s = AppSettings::default();
            settings::clamp_settings(&mut s, Some(&dirs.video_dir), None);
            (s, ProfileRegistry::new())
        } else {
            let (mut s, _) = settings::load_settings(&dirs.config_dir, Some(&dirs.video_dir))
                .unwrap_or_else(|_| {
                    let mut d = AppSettings::default();
                    settings::clamp_settings(&mut d, Some(&dirs.video_dir), None);
                    (d, false)
                });
            let reg = paths::load_registry_with_flags(&dirs, Some(&s));
            let known: Vec<String> = reg.list_summaries().into_iter().map(|p| p.id).collect();
            settings::clamp_settings(&mut s, Some(&dirs.video_dir), Some(&known));
            (s, reg)
        };

        let cache_dir = paths::effective_cache_dir(&settings, &dirs);
        Self {
            dirs,
            settings,
            registry,
            cache_dir,
            use_user_settings: !no_settings,
            explicit_ffmpeg_dir: ffmpeg_dir,
        }
    }

    pub async fn discover_tools(&self) -> Result<ToolsStatus, CliError> {
        let settings_override = if self.use_user_settings {
            self.settings.ffmpeg_dir_override.as_deref().map(Path::new)
        } else {
            None
        };
        let tools =
            tools::discover_cli(self.explicit_ffmpeg_dir.as_deref(), settings_override).await;
        if !tools.ok {
            let msg = tools
                .problem
                .as_ref()
                .map(|p| match &p.detail {
                    Some(d) => format!("{} ({d})", p.message),
                    None => p.message.clone(),
                })
                .unwrap_or_else(|| "FFmpeg is needed first.".to_string());
            return Err(CliError::tools_missing(msg));
        }
        Ok(tools)
    }
}
