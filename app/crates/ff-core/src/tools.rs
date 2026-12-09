use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    error::{AppError, ErrorCode},
    exec::run_capture,
    types::{EncoderInfo, EncoderKind, SmokeTest, ToolInfo, ToolsStatus},
};

const REQUIRED_MIN_VERSION: (u32, u32) = (6, 1);

pub const TARGET_FILTERS: &[&str] = &[
    "blurdetect",
    "blockdetect",
    "signalstats",
    "idet",
    "cropdetect",
    "blackdetect",
    "freezedetect",
    "bwdif",
    "hqdn3d",
    "nlmeans",
    "deblock",
    "cas",
    "zscale",
    "tonemap",
    "gblur",
];

pub const TARGET_ENCODERS: &[(&str, EncoderKind, &str)] = &[
    ("libx264", EncoderKind::Cpu, "h264"),
    ("libx265", EncoderKind::Cpu, "hevc"),
    ("libsvtav1", EncoderKind::Cpu, "av1"),
    ("h264_nvenc", EncoderKind::Nvenc, "h264"),
    ("hevc_nvenc", EncoderKind::Nvenc, "hevc"),
    ("av1_nvenc", EncoderKind::Nvenc, "av1"),
    ("h264_amf", EncoderKind::Amf, "h264"),
    ("hevc_amf", EncoderKind::Amf, "hevc"),
    ("av1_amf", EncoderKind::Amf, "av1"),
    ("h264_qsv", EncoderKind::Qsv, "h264"),
    ("hevc_qsv", EncoderKind::Qsv, "hevc"),
    ("av1_qsv", EncoderKind::Qsv, "av1"),
];

/// Parses version string from the first line of ffmpeg/ffprobe -version output.
/// Returns (version_token, is_master_build).
pub fn parse_version(first_line: &str) -> (String, bool) {
    let lower = first_line.to_lowercase();
    let prefix = if lower.contains("ffmpeg version ") {
        "ffmpeg version "
    } else if lower.contains("ffprobe version ") {
        "ffprobe version "
    } else {
        ""
    };

    let remainder = if !prefix.is_empty() {
        first_line.split(prefix).nth(1).unwrap_or("").trim_start()
    } else {
        first_line.trim_start()
    };

    let token = remainder
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();

    let is_master = token.starts_with("N-") || token.to_lowercase().contains("git");
    (token, is_master)
}

/// Checks whether a parsed version string is >= (6, 1) or is a master build.
pub fn is_new_enough(version_token: &str, is_master: bool) -> bool {
    if is_master {
        return true;
    }

    let clean = version_token.strip_prefix('n').unwrap_or(version_token);
    let mut parts = clean.split('.');

    let major = match parts.next().and_then(|s| s.parse::<u32>().ok()) {
        Some(m) => m,
        None => return false,
    };

    let minor = parts
        .next()
        .and_then(|s| {
            // strip any suffix like -full_build...
            let num_str = s.split(|c: char| !c.is_ascii_digit()).next().unwrap_or("");
            num_str.parse::<u32>().ok()
        })
        .unwrap_or(0);

    (major, minor) >= REQUIRED_MIN_VERSION
}

pub fn parse_configuration(output: &str) -> String {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(config) = trimmed.strip_prefix("configuration:") {
            return config.trim().to_string();
        }
    }
    String::new()
}

pub async fn inspect_tool(path: &Path) -> Result<ToolInfo, AppError> {
    let captured = run_capture(path, &["-hide_banner", "-version"], Duration::from_secs(5)).await?;
    let first_line = captured.stdout.lines().next().unwrap_or("").to_string();
    let (version, is_master) = parse_version(&first_line);
    let configuration = parse_configuration(&captured.stdout);

    Ok(ToolInfo {
        path: path.to_string_lossy().to_string(),
        version,
        is_master_build: is_master,
        configuration,
    })
}

pub async fn list_filters(ffmpeg_path: &Path) -> Vec<String> {
    let Ok(captured) = run_capture(
        ffmpeg_path,
        &["-hide_banner", "-filters"],
        Duration::from_secs(5),
    )
    .await
    else {
        return Vec::new();
    };

    let mut found = Vec::new();
    for target in TARGET_FILTERS {
        for line in captured.stdout.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 2 && tokens[1] == *target {
                found.push((*target).to_string());
                break;
            }
        }
    }
    found
}

pub async fn list_encoders(ffmpeg_path: &Path) -> Vec<EncoderInfo> {
    let Ok(captured) = run_capture(
        ffmpeg_path,
        &["-hide_banner", "-encoders"],
        Duration::from_secs(5),
    )
    .await
    else {
        return Vec::new();
    };

    let mut found = Vec::new();
    for (name, kind, codec) in TARGET_ENCODERS {
        for line in captured.stdout.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 2 && tokens[1] == *name {
                found.push(EncoderInfo {
                    name: (*name).to_string(),
                    kind: *kind,
                    codec: (*codec).to_string(),
                    smoke_test: SmokeTest::NotRun,
                });
                break;
            }
        }
    }
    found
}

/// Finds the executable for a given tool according to discovery order.
pub fn find_tool_with_env(
    tool_name: &str,
    exe_dir: Option<&Path>,
    manifest_dir: Option<&Path>,
    override_dir: Option<&Path>,
    path_var: Option<&str>,
) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) && !tool_name.ends_with(".exe") {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    // 1. Next to current exe (release sidecars)
    if let Some(dir) = exe_dir {
        let candidate = dir.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // 2. Dev sidecars: app/binaries/ffmpeg-x86_64-pc-windows-msvc.exe
    if let Some(dir) = manifest_dir {
        let sidecar_name = format!("{tool_name}-x86_64-pc-windows-msvc.exe");
        let candidate = dir.join("binaries").join(&sidecar_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        let candidate_root = dir.join("..").join("binaries").join(&sidecar_name);
        if candidate_root.is_file() {
            return Some(candidate_root);
        }
    }

    // 3. Override dir from settings
    if let Some(dir) = override_dir {
        let candidate = dir.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // 4. PATH entries
    if let Some(paths) = path_var {
        for p in std::env::split_paths(paths) {
            let candidate = p.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn find_tool(tool_name: &str, override_dir: Option<&Path>) -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let manifest_dir = option_env!("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let path_var = std::env::var("PATH").ok();

    find_tool_with_env(
        tool_name,
        exe_dir.as_deref(),
        manifest_dir.as_deref(),
        override_dir,
        path_var.as_deref(),
    )
}

/// CLI lookup order per Phase 6F §5:
/// `--ffmpeg-dir` -> settings `ffmpeg_dir_override` -> next to exe -> dev sidecar -> PATH.
pub fn find_tool_cli(
    tool_name: &str,
    explicit_dir: Option<&Path>,
    settings_override_dir: Option<&Path>,
) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) && !tool_name.ends_with(".exe") {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    if let Some(dir) = explicit_dir {
        let candidate = dir.join(&exe_name);
        return candidate.is_file().then_some(candidate);
    }

    if let Some(dir) = settings_override_dir {
        let candidate = dir.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    find_tool(tool_name, None)
}

pub async fn discover_cli(
    explicit_dir: Option<&Path>,
    settings_override_dir: Option<&Path>,
) -> ToolsStatus {
    let ffmpeg_path = find_tool_cli("ffmpeg", explicit_dir, settings_override_dir);
    let ffprobe_path = find_tool_cli("ffprobe", explicit_dir, settings_override_dir);
    discover_from_paths(ffmpeg_path, ffprobe_path).await
}

pub async fn discover(override_dir: Option<&Path>) -> ToolsStatus {
    let ffmpeg_path = find_tool("ffmpeg", override_dir);
    let ffprobe_path = find_tool("ffprobe", override_dir);
    discover_from_paths(ffmpeg_path, ffprobe_path).await
}

async fn discover_from_paths(
    ffmpeg_path: Option<PathBuf>,
    ffprobe_path: Option<PathBuf>,
) -> ToolsStatus {
    let (ffmpeg_info, ffprobe_info) = tokio::join!(
        async {
            match ffmpeg_path.as_deref() {
                Some(p) => inspect_tool(p).await.ok(),
                None => None,
            }
        },
        async {
            match ffprobe_path.as_deref() {
                Some(p) => inspect_tool(p).await.ok(),
                None => None,
            }
        }
    );

    let (ok, problem) = match (&ffmpeg_info, &ffprobe_info) {
        (Some(ffmpeg), Some(ffprobe)) => {
            let ffmpeg_ok = is_new_enough(&ffmpeg.version, ffmpeg.is_master_build);
            let ffprobe_ok = is_new_enough(&ffprobe.version, ffprobe.is_master_build);

            if !ffmpeg_ok {
                (
                    false,
                    Some(AppError::new(
                        ErrorCode::ToolsTooOld,
                        format!("FFmpeg {} is too old.", ffmpeg.version),
                        Some("Version 6.1 or newer is required.".to_string()),
                    )),
                )
            } else if !ffprobe_ok {
                (
                    false,
                    Some(AppError::new(
                        ErrorCode::ToolsTooOld,
                        format!("FFprobe {} is too old.", ffprobe.version),
                        Some("Version 6.1 or newer is required.".to_string()),
                    )),
                )
            } else {
                (true, None)
            }
        }
        (None, None) => (
            false,
            Some(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first.",
                Some("ffmpeg and ffprobe were not found.".to_string()),
            )),
        ),
        (None, Some(_)) => (
            false,
            Some(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first.",
                Some("ffmpeg was not found.".to_string()),
            )),
        ),
        (Some(_), None) => (
            false,
            Some(AppError::new(
                ErrorCode::ToolsMissing,
                "FFmpeg is needed first.",
                Some("ffprobe was not found.".to_string()),
            )),
        ),
    };

    let (filters, encoders) = if let Some(ref info) = ffmpeg_info {
        let p = Path::new(&info.path);
        tokio::join!(list_filters(p), list_encoders(p))
    } else {
        (Vec::new(), Vec::new())
    };

    ToolsStatus {
        ffmpeg: ffmpeg_info,
        ffprobe: ffprobe_info,
        ok,
        problem,
        filters,
        encoders,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_parse_version_release() {
        let line = "ffmpeg version 7.1-full_build-www.gyan.dev Copyright (c) 2000-2024";
        let (v, is_master) = parse_version(line);
        assert_eq!(v, "7.1-full_build-www.gyan.dev");
        assert!(!is_master);
        assert!(is_new_enough(&v, is_master));
    }

    #[test]
    fn tools_parse_version_master() {
        let line = "ffmpeg version N-117000-g1234 Copyright (c) 2000-2024";
        let (v, is_master) = parse_version(line);
        assert_eq!(v, "N-117000-g1234");
        assert!(is_master);
        assert!(is_new_enough(&v, is_master));
    }

    #[test]
    fn tools_parse_version_n_prefix() {
        let line = "ffmpeg version n6.1.1 Copyright (c) 2000-2023";
        let (v, is_master) = parse_version(line);
        assert_eq!(v, "n6.1.1");
        assert!(!is_master);
        assert!(is_new_enough(&v, is_master));
    }

    #[test]
    fn tools_too_old() {
        let (v, is_master) = ("5.1".to_string(), false);
        assert!(!is_new_enough(&v, is_master));
    }

    #[test]
    fn tools_discovery_order() {
        let temp = std::env::temp_dir().join(format!("ff_test_order_{}", std::process::id()));
        let dir_exe = temp.join("exe");
        let dir_manifest = temp.join("manifest");
        let dir_override = temp.join("override");
        let dir_path = temp.join("path");

        let _ = std::fs::create_dir_all(&dir_exe);
        let _ = std::fs::create_dir_all(dir_manifest.join("binaries"));
        let _ = std::fs::create_dir_all(&dir_override);
        let _ = std::fs::create_dir_all(&dir_path);

        let exe_file = if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        };
        let sidecar_file = "ffmpeg-x86_64-pc-windows-msvc.exe";

        // Create files in all locations
        let _ = std::fs::write(dir_exe.join(exe_file), b"");
        let _ = std::fs::write(dir_manifest.join("binaries").join(sidecar_file), b"");
        let _ = std::fs::write(dir_override.join(exe_file), b"");
        let _ = std::fs::write(dir_path.join(exe_file), b"");

        let path_str = dir_path.to_string_lossy().to_string();

        // 1. Exe dir beats all
        let res1 = find_tool_with_env(
            "ffmpeg",
            Some(&dir_exe),
            Some(&dir_manifest),
            Some(&dir_override),
            Some(&path_str),
        );
        assert_eq!(res1, Some(dir_exe.join(exe_file)));

        // 2. Dev sidecar beats override
        let res2 = find_tool_with_env(
            "ffmpeg",
            None,
            Some(&dir_manifest),
            Some(&dir_override),
            Some(&path_str),
        );
        assert_eq!(res2, Some(dir_manifest.join("binaries").join(sidecar_file)));

        // 3. Override beats PATH
        let res3 = find_tool_with_env("ffmpeg", None, None, Some(&dir_override), Some(&path_str));
        assert_eq!(res3, Some(dir_override.join(exe_file)));

        // 4. PATH is used when no other matches
        let res4 = find_tool_with_env("ffmpeg", None, None, None, Some(&path_str));
        assert_eq!(res4, Some(dir_path.join(exe_file)));

        let _ = std::fs::remove_dir_all(&temp);
    }
}
