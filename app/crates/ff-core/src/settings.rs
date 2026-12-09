use crate::error::{AppError, ErrorCode};
use crate::types::{AppSettings, SettingsPatch};
use std::path::Path;

/// Ensures custom cache directories always live inside a dedicated `FrameForge Cache`
/// subfolder so Clear cache can never wipe an arbitrary user directory (E8 / G7.4).
pub fn normalize_cache_dir(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let sep = if trimmed.contains('\\') {
        '\\'
    } else if trimmed.contains('/') {
        '/'
    } else if cfg!(windows) {
        '\\'
    } else {
        '/'
    };
    let clean = trimmed.trim_end_matches(['\\', '/']);
    let leaf = clean
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    if leaf == "frameforge cache" {
        clean.to_string()
    } else {
        format!("{clean}{sep}FrameForge Cache")
    }
}

/// Clamp numbers and ensure defaults for AppSettings per UI-SPEC and ALGORITHMS.
pub fn clamp_settings(
    settings: &mut AppSettings,
    default_video_dir: Option<&Path>,
    known_profiles: Option<&[String]>,
) {
    if settings.output_dir.trim().is_empty() {
        if let Some(v) = default_video_dir {
            settings.output_dir = v.join("FrameForge").to_string_lossy().to_string();
        }
    }

    settings.max_concurrent_jobs = settings.max_concurrent_jobs.clamp(1, 3);

    let max_cpu = std::thread::available_parallelism()
        .map(|n| n.get() as u16)
        .unwrap_or(16);
    settings.thread_limit = settings.thread_limit.min(max_cpu);

    settings.cache_limit_gb = settings.cache_limit_gb.clamp(1, 100);

    if settings.preview_frames != 2 && settings.preview_frames != 4 && settings.preview_frames != 6
    {
        settings.preview_frames = 4;
    }

    if let Some(known) = known_profiles {
        settings.pinned_profiles.retain(|p| known.contains(p));
        settings.disabled_profiles.retain(|p| known.contains(p));
    }
}

/// Merge a SettingsPatch into current AppSettings.
pub fn merge_patch(current: &AppSettings, patch: &SettingsPatch) -> AppSettings {
    let mut updated = current.clone();

    if let Some(theme) = patch.theme {
        updated.theme = theme;
    }
    if let Some(ref out) = patch.output_dir {
        updated.output_dir = out.clone();
    }
    if let Some(ref cache) = patch.cache_dir {
        updated.cache_dir = cache.clone();
    }
    if let Some(replace) = patch.replace_existing {
        updated.replace_existing = replace;
    }
    if let Some(ref enc) = patch.encoder {
        updated.encoder = enc.clone();
    }
    if let Some(mc) = patch.max_concurrent_jobs {
        updated.max_concurrent_jobs = mc;
    }
    if let Some(tl) = patch.thread_limit {
        updated.thread_limit = tl;
    }
    if let Some(pf) = patch.preview_frames {
        updated.preview_frames = pf;
    }
    if let Some(da) = patch.default_action {
        updated.default_action = da;
    }
    if let Some(ref ov) = patch.ffmpeg_dir_override {
        updated.ffmpeg_dir_override = ov.clone();
    }
    if let Some(ref pp) = patch.pinned_profiles {
        updated.pinned_profiles = pp.clone();
    }
    if let Some(ref dp) = patch.disabled_profiles {
        updated.disabled_profiles = dp.clone();
    }
    if let Some(ref lp) = patch.last_profile_id {
        updated.last_profile_id = lp.clone();
    }
    if let Some(cg) = patch.cache_limit_gb {
        updated.cache_limit_gb = cg;
    }
    if let Some(sv) = patch.settings_version {
        updated.settings_version = sv;
    }

    updated
}

/// Validate settings according to Phase 6B Step 3 rules:
/// - output_dir: writable, not inside cache dir
/// - cache_dir: writable, not output dir or parent/child of output dir
/// - encoder: Named{name} must be a passing smoke-tested encoder if tools is provided
pub fn validate_settings(
    settings: &AppSettings,
    tools: Option<&crate::types::ToolsStatus>,
) -> Result<(), AppError> {
    let out_path = Path::new(&settings.output_dir);
    if !settings.output_dir.trim().is_empty() {
        if let Err(e) = std::fs::create_dir_all(out_path) {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Output directory cannot be created: {e}"),
                Some(settings.output_dir.clone()),
            ));
        }
        let probe = out_path.join(format!(".ff_probe_{}", uuid::Uuid::new_v4()));
        if let Err(e) = std::fs::write(&probe, b"probe") {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Output directory is not writable: {e}"),
                Some(settings.output_dir.clone()),
            ));
        }
        let _ = std::fs::remove_file(&probe);
    }

    if let Some(ref cache_str) = settings.cache_dir {
        if !cache_str.trim().is_empty() {
            let cache_path = Path::new(cache_str);
            if let Err(e) = std::fs::create_dir_all(cache_path) {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    format!("Cache directory cannot be created: {e}"),
                    Some(cache_str.clone()),
                ));
            }
            let probe = cache_path.join(format!(".ff_probe_{}", uuid::Uuid::new_v4()));
            if let Err(e) = std::fs::write(&probe, b"probe") {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    format!("Cache directory is not writable: {e}"),
                    Some(cache_str.clone()),
                ));
            }
            let _ = std::fs::remove_file(&probe);

            // Check relationship between output_dir and cache_dir
            if !settings.output_dir.trim().is_empty() {
                let out_canon =
                    std::fs::canonicalize(out_path).unwrap_or_else(|_| out_path.to_path_buf());
                let cache_canon =
                    std::fs::canonicalize(cache_path).unwrap_or_else(|_| cache_path.to_path_buf());

                if out_canon == cache_canon
                    || out_canon.starts_with(&cache_canon)
                    || cache_canon.starts_with(&out_canon)
                {
                    return Err(AppError::new(
                        ErrorCode::InvalidSettings,
                        "Output folder and cache folder cannot be the same or inside each other.",
                        None,
                    ));
                }
            }
        }
    }

    if let crate::types::EncoderChoice::Named { ref name } = settings.encoder {
        if let Some(t) = tools {
            let is_passed = t.encoders.iter().any(|e| {
                e.name.eq_ignore_ascii_case(name) && e.smoke_test == crate::types::SmokeTest::Passed
            });
            if !is_passed {
                return Err(AppError::new(
                    ErrorCode::InvalidSettings,
                    format!("Encoder '{name}' did not pass the smoke test or is unavailable."),
                    Some(name.clone()),
                ));
            }
        }
    }

    Ok(())
}

/// Load AppSettings from config_dir/settings.json.
/// Returns (settings, corrupt_recovered).
pub fn load_settings(
    config_dir: &Path,
    default_video_dir: Option<&Path>,
) -> Result<(AppSettings, bool), AppError> {
    let settings_file = config_dir.join("settings.json");
    if !settings_file.exists() {
        let mut def = AppSettings::default();
        clamp_settings(&mut def, default_video_dir, None);
        return Ok((def, false));
    }

    let contents = match std::fs::read_to_string(&settings_file) {
        Ok(c) => c,
        Err(e) => {
            return Err(AppError::new(
                ErrorCode::PermissionDenied,
                format!("Failed to read settings file: {e}"),
                Some(settings_file.to_string_lossy().to_string()),
            ));
        }
    };

    match serde_json::from_str::<AppSettings>(&contents) {
        Ok(mut s) => {
            clamp_settings(&mut s, default_video_dir, None);
            Ok((s, false))
        }
        Err(err) => {
            tracing::warn!("Failed to parse settings.json ({err}). Backing up corrupt file.");
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup_file = config_dir.join(format!("settings.corrupt-{ts}.json"));
            let _ = std::fs::rename(&settings_file, &backup_file);

            let mut def = AppSettings::default();
            clamp_settings(&mut def, default_video_dir, None);
            Ok((def, true))
        }
    }
}

/// Save AppSettings to config_dir/settings.json atomically.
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
    let tmp_file = config_dir.join("settings.json.tmp");

    let json = serde_json::to_string_pretty(settings).map_err(|e| {
        AppError::new(
            ErrorCode::InvalidSettings,
            format!("Failed to serialize settings: {e}"),
            None,
        )
    })?;

    std::fs::write(&tmp_file, json).map_err(|e| {
        AppError::new(
            ErrorCode::PermissionDenied,
            format!("Failed to write temporary settings file: {e}"),
            Some(tmp_file.to_string_lossy().to_string()),
        )
    })?;

    // Atomic replace with retry for Windows file locks
    let mut last_err = None;
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        match std::fs::rename(&tmp_file, &settings_file) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
            }
        }
    }

    let _ = std::fs::remove_file(&tmp_file);
    Err(AppError::new(
        ErrorCode::PermissionDenied,
        format!(
            "Failed to atomically commit settings file: {}",
            last_err.map(|e| e.to_string()).unwrap_or_default()
        ),
        Some(settings_file.to_string_lossy().to_string()),
    ))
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

        let s = AppSettings {
            theme: Theme::Light,
            max_concurrent_jobs: 3,
            cache_limit_gb: 5,
            output_dir: "C:\\Exports".into(),
            ..Default::default()
        };

        save_settings(&temp_dir, &s).expect("save_settings");
        let (loaded, _) = load_settings(&temp_dir, None).expect("load_settings");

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

    #[test]
    fn settings_load_missing_fields_defaults() {
        let temp_dir =
            std::env::temp_dir().join(format!("ff_settings_missing_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        // Old JSON without disabled_profiles or settings_version or thread_limit
        let old_json = r#"{
            "theme": "light",
            "output_dir": "C:\\CustomExport",
            "max_concurrent_jobs": 2
        }"#;
        std::fs::write(temp_dir.join("settings.json"), old_json).unwrap();

        let (loaded, corrupt) = load_settings(&temp_dir, None).expect("load old settings");
        assert!(!corrupt);
        assert_eq!(loaded.theme, Theme::Light);
        assert_eq!(loaded.output_dir, "C:\\CustomExport");
        assert_eq!(loaded.max_concurrent_jobs, 2);
        assert_eq!(loaded.preview_frames, 4); // Default
        assert!(loaded.disabled_profiles.is_empty());
        assert_eq!(loaded.settings_version, 1);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn settings_corrupt_file_backed_up() {
        let temp_dir =
            std::env::temp_dir().join(format!("ff_settings_corrupt_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let corrupt_content = "{ this is completely invalid json broken syntax !!!";
        std::fs::write(temp_dir.join("settings.json"), corrupt_content).unwrap();

        let (loaded, corrupt) = load_settings(&temp_dir, None).expect("load corrupt settings");
        assert!(corrupt, "corrupt flag must be true");
        assert_eq!(loaded.preview_frames, 4); // Got defaults

        // Verify backup file exists
        let entries = std::fs::read_dir(&temp_dir).unwrap();
        let mut found_backup = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("settings.corrupt-") && name.ends_with(".json") {
                found_backup = true;
                let backed_content = std::fs::read_to_string(entry.path()).unwrap();
                assert_eq!(backed_content, corrupt_content);
            }
        }
        assert!(found_backup, "Corrupt file must be backed up");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn settings_atomic_save() {
        let temp_dir =
            std::env::temp_dir().join(format!("ff_settings_atomic_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let s = AppSettings {
            thread_limit: 1,
            replace_existing: true,
            ..Default::default()
        };

        save_settings(&temp_dir, &s).expect("atomic save");
        assert!(
            !temp_dir.join("settings.json.tmp").exists(),
            ".tmp file must not remain"
        );
        assert!(
            temp_dir.join("settings.json").exists(),
            "settings.json must exist"
        );

        let (loaded, _) = load_settings(&temp_dir, None).unwrap();
        assert_eq!(loaded.thread_limit, 1);
        assert!(loaded.replace_existing);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn settings_clamp_values() {
        let mut s = AppSettings {
            max_concurrent_jobs: 10,
            cache_limit_gb: 500,
            preview_frames: 5,
            pinned_profiles: vec!["unknown_profile".into(), "youtube-standard".into()],
            ..Default::default()
        };

        clamp_settings(
            &mut s,
            None,
            Some(&["youtube-standard".into(), "tiktok".into()]),
        );

        assert_eq!(s.max_concurrent_jobs, 3);
        assert_eq!(s.cache_limit_gb, 100);
        assert_eq!(s.preview_frames, 4);
        assert_eq!(s.pinned_profiles, vec!["youtube-standard".to_string()]);
    }

    #[test]
    fn update_settings_validates_output_dir() {
        let temp_base =
            std::env::temp_dir().join(format!("ff_settings_val_{}", uuid::Uuid::new_v4()));
        let out_dir = temp_base.join("exports");
        let cache_dir = out_dir.join("cache_inside"); // inside output_dir -> invalid!

        let s = AppSettings {
            output_dir: out_dir.to_string_lossy().to_string(),
            cache_dir: Some(cache_dir.to_string_lossy().to_string()),
            ..Default::default()
        };

        let res = validate_settings(&s, None);
        assert!(res.is_err(), "Cache inside output dir must fail validation");

        let _ = std::fs::remove_dir_all(&temp_base);
    }

    #[test]
    fn update_settings_rejects_failed_encoder() {
        let s = AppSettings {
            encoder: EncoderChoice::Named {
                name: "hevc_nvenc".into(),
            },
            ..Default::default()
        };

        let tools = crate::types::ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: vec![crate::types::EncoderInfo {
                name: "hevc_nvenc".into(),
                kind: crate::types::EncoderKind::Nvenc,
                codec: "hevc".into(),
                smoke_test: crate::types::SmokeTest::Failed {
                    reason: "Driver failure".into(),
                },
            }],
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        let res = validate_settings(&s, Some(&tools));
        assert!(res.is_err(), "Failed smoke test encoder must be rejected");
        assert_eq!(res.unwrap_err().code, ErrorCode::InvalidSettings);
    }

    #[test]
    fn profile_flags_persist() {
        let temp_dir =
            std::env::temp_dir().join(format!("ff_profile_flags_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let s = AppSettings {
            pinned_profiles: vec!["instagram-reels".into()],
            disabled_profiles: vec!["tiktok".into()],
            ..Default::default()
        };
        save_settings(&temp_dir, &s).unwrap();

        let (loaded, _) = load_settings(&temp_dir, None).unwrap();
        assert_eq!(loaded.pinned_profiles, vec!["instagram-reels"]);
        assert_eq!(loaded.disabled_profiles, vec!["tiktok"]);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn normalize_cache_dir_appends_subfolder() {
        assert_eq!(
            normalize_cache_dir("D:\\Temp"),
            "D:\\Temp\\FrameForge Cache"
        );
        assert_eq!(
            normalize_cache_dir("D:\\Temp\\FrameForge Cache"),
            "D:\\Temp\\FrameForge Cache"
        );
        assert_eq!(normalize_cache_dir("D:\\"), "D:\\FrameForge Cache");
        assert_eq!(
            normalize_cache_dir("/var/cache/ff"),
            "/var/cache/ff/FrameForge Cache"
        );
    }
}
