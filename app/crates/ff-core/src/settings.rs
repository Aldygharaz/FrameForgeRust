use crate::error::{AppError, ErrorCode};
use crate::types::AppSettings;
use std::path::Path;

/// Load AppSettings from config_dir/settings.json.
/// If the file does not exist, returns AppSettings::default().
pub fn load_settings(config_dir: &Path) -> Result<AppSettings, AppError> {
    let settings_file = config_dir.join("settings.json");
    if !settings_file.exists() {
        return Ok(AppSettings::default());
    }

    let contents = std::fs::read_to_string(&settings_file).map_err(|e| {
        AppError::new(
            ErrorCode::InvalidSettings,
            format!("Failed to read settings file: {e}"),
            Some(settings_file.to_string_lossy().to_string()),
        )
    })?;

    let settings: AppSettings =
        serde_json::from_str(&contents).unwrap_or_else(|_| AppSettings::default());
    Ok(settings)
}

/// Save AppSettings to config_dir/settings.json.
pub fn save_settings(config_dir: &Path, settings: &AppSettings) -> Result<(), AppError> {
    if !config_dir.exists() {
        std::fs::create_dir_all(config_dir).map_err(|e| {
            AppError::new(
                ErrorCode::PermissionDenied,
                format!("Failed to create config directory: {e}"),
                Some(config_dir.to_string_lossy().to_string()),
            )
        })?;
    }

    let settings_file = config_dir.join("settings.json");
    let json = serde_json::to_string_pretty(settings).map_err(|e| {
        AppError::new(
            ErrorCode::InvalidSettings,
            format!("Failed to serialize settings: {e}"),
            None,
        )
    })?;

    std::fs::write(&settings_file, json).map_err(|e| {
        AppError::new(
            ErrorCode::PermissionDenied,
            format!("Failed to write settings file: {e}"),
            Some(settings_file.to_string_lossy().to_string()),
        )
    })?;

    Ok(())
}

/// Map each ErrorCode to human-readable headline and sub per UI-SPEC §8.
pub fn error_headline(code: ErrorCode) -> (&'static str, &'static str) {
    match code {
        ErrorCode::DiskFull => (
            "The output drive ran out of space.",
            "Stopped early. The partial file was deleted. Your original is safe.",
        ),
        ErrorCode::PermissionDenied => (
            "FrameForge can't write to this folder.",
            "Choose another output folder and retry.",
        ),
        ErrorCode::EncoderFailed => (
            "The encoder failed to start.",
            "Retried on CPU or encoder configuration failed.",
        ),
        ErrorCode::NotAVideo => ("This file isn't a video.", "It may be renamed or damaged."),
        ErrorCode::Unreadable => (
            "This file can't be read.",
            "The file header or streams are unreadable.",
        ),
        ErrorCode::UnsupportedStream => (
            "Unsupported stream format.",
            "The video or audio stream cannot be processed.",
        ),
        ErrorCode::ToolsMissing => (
            "FFmpeg is needed first.",
            "FFmpeg or FFprobe was not found.",
        ),
        ErrorCode::ToolsTooOld => ("FFmpeg is too old.", "Version 6.1 or newer is required."),
        ErrorCode::FilterUnavailable => (
            "A required filter is missing.",
            "This FFmpeg build does not include the needed filter.",
        ),
        ErrorCode::PreviewOutdated => (
            "Preview required first.",
            "Enhancement must be checked on real frames before export.",
        ),
        ErrorCode::InvalidSettings => (
            "Invalid settings configuration.",
            "The settings could not be applied.",
        ),
        ErrorCode::ProfileInvalid => (
            "Invalid destination profile.",
            "The destination profile definition is invalid.",
        ),
        ErrorCode::OutputCollision => (
            "Output file already exists.",
            "An existing export would be overwritten.",
        ),
        ErrorCode::OutputEqualsInput => (
            "Output path equals input path.",
            "FrameForge never overwrites your original files.",
        ),
        ErrorCode::PathTooLong => (
            "File path is too long.",
            "Windows path length limit exceeded.",
        ),
        ErrorCode::Cancelled => (
            "Export cancelled.",
            "The partial file was deleted. Your original is safe.",
        ),
        ErrorCode::Timeout => (
            "The operation timed out.",
            "The process took longer than expected to complete.",
        ),
        ErrorCode::Internal => ("Something went wrong.", "Details are in the log."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Action, EncoderChoice, Theme};

    #[test]
    fn settings_defaults() {
        let s = AppSettings::default();
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.max_concurrent_jobs, 1);
        assert_eq!(s.thread_limit, 0);
        assert_eq!(s.preview_frames, 4);
        assert_eq!(s.default_action, Action::Optimize);
        assert_eq!(s.cache_limit_gb, 2);
        assert!(!s.replace_existing);
        assert_eq!(s.encoder, EncoderChoice::Auto);
        assert!(!s.pinned_profiles.is_empty());
    }

    #[test]
    fn settings_roundtrip() {
        let temp_dir =
            std::env::temp_dir().join(format!("ff_settings_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mut s = AppSettings::default();
        s.theme = Theme::Light;
        s.max_concurrent_jobs = 3;
        s.cache_limit_gb = 5;
        s.output_dir = "C:\\Exports".into();

        save_settings(&temp_dir, &s).expect("save_settings");
        let loaded = load_settings(&temp_dir).expect("load_settings");

        assert_eq!(loaded.theme, Theme::Light);
        assert_eq!(loaded.max_concurrent_jobs, 3);
        assert_eq!(loaded.cache_limit_gb, 5);
        assert_eq!(loaded.output_dir, "C:\\Exports");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn error_headline_mapping() {
        let codes = [
            ErrorCode::ToolsMissing,
            ErrorCode::ToolsTooOld,
            ErrorCode::NotAVideo,
            ErrorCode::Unreadable,
            ErrorCode::UnsupportedStream,
            ErrorCode::PermissionDenied,
            ErrorCode::DiskFull,
            ErrorCode::PathTooLong,
            ErrorCode::OutputCollision,
            ErrorCode::OutputEqualsInput,
            ErrorCode::EncoderFailed,
            ErrorCode::FilterUnavailable,
            ErrorCode::PreviewOutdated,
            ErrorCode::InvalidSettings,
            ErrorCode::ProfileInvalid,
            ErrorCode::Cancelled,
            ErrorCode::Timeout,
            ErrorCode::Internal,
        ];

        for code in codes {
            let (headline, sub) = error_headline(code);
            assert!(
                !headline.is_empty(),
                "Headline for {code:?} must not be empty"
            );
            assert!(!sub.is_empty(), "Sub for {code:?} must not be empty");
            // No raw rust identifier or raw code in headline
            assert!(
                !headline.contains("AppError"),
                "Headline must be plain English"
            );
            assert!(
                !headline.contains("ErrorCode"),
                "Headline must be plain English"
            );
        }
    }
}
