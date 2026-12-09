use std::path::{Path, PathBuf};

use crate::{
    profiles::ProfileRegistry,
    types::{AppSettings, ProfileSummary},
};

pub const APP_IDENTIFIER: &str = "com.frameforge.desktop";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub log_dir: PathBuf,
    pub video_dir: PathBuf,
    pub default_output_dir: PathBuf,
}

/// Resolves FrameForge directories identically to Tauri 2 desktop (`com.frameforge.desktop`).
pub fn app_dirs() -> AppDirs {
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_IDENTIFIER);
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_IDENTIFIER);
    #[cfg(target_os = "macos")]
    let log_dir = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Library")
        .join("Logs")
        .join(APP_IDENTIFIER);
    #[cfg(not(target_os = "macos"))]
    let log_dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_IDENTIFIER)
        .join("logs");

    let video_dir = dirs::video_dir().unwrap_or_else(|| PathBuf::from("."));
    let default_output_dir = video_dir.join("FrameForge");

    AppDirs {
        config_dir,
        cache_dir,
        log_dir,
        video_dir,
        default_output_dir,
    }
}

pub fn effective_cache_dir(settings: &AppSettings, dirs: &AppDirs) -> PathBuf {
    match settings.cache_dir.as_deref() {
        Some(c) if !c.trim().is_empty() => PathBuf::from(c),
        _ => dirs.cache_dir.clone(),
    }
}

/// Loads built-in profiles, optionally merges user profiles and applies enabled/pinned flags.
pub fn load_registry_with_flags(dirs: &AppDirs, settings: Option<&AppSettings>) -> ProfileRegistry {
    let mut reg = ProfileRegistry::new();
    let user_prof_dir = dirs.config_dir.join("profiles");
    let _ = reg.load_user_profiles(&user_prof_dir);

    if let Some(s) = settings {
        let summaries: Vec<ProfileSummary> = reg.list_summaries();
        for p in summaries {
            let is_pinned = s.pinned_profiles.contains(&p.id);
            let is_enabled = !s.disabled_profiles.contains(&p.id);
            let _ = reg.set_profile_flags(&p.id, is_enabled, is_pinned);
        }
    }

    reg
}

/// Convenience for importing a profile file into the standard user profile directory.
pub fn user_profiles_dir(dirs: &AppDirs) -> PathBuf {
    dirs.config_dir.join("profiles")
}

/// Ensures non-empty path components cleanly resolve on caller-provided base dir.
pub fn is_same_dir(a: &Path, b: &Path) -> bool {
    let ca = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let cb = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    ca == cb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_dirs_uses_bundle_identifier() {
        let d = app_dirs();
        assert_eq!(
            d.config_dir.file_name().and_then(|s| s.to_str()),
            Some(APP_IDENTIFIER)
        );
        assert_eq!(
            d.cache_dir.file_name().and_then(|s| s.to_str()),
            Some(APP_IDENTIFIER)
        );
        assert_eq!(d.default_output_dir, d.video_dir.join("FrameForge"));
    }
}
