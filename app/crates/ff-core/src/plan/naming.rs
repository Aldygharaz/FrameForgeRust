use std::collections::HashSet;
use std::path::{Path, PathBuf};

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn sanitize_component(s: &str) -> String {
    let mut sanitized = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
            sanitized.push('_');
        } else {
            sanitized.push(c);
        }
    }
    sanitized
}

pub fn sanitize_base_name(stem: &str, profile_id: &str, width: u32, height: u32) -> String {
    let raw = if profile_id == "custom" {
        format!("{stem}_custom_{width}x{height}")
    } else {
        format!("{stem}_{profile_id}_{width}x{height}")
    };

    let mut trimmed = sanitize_component(&raw)
        .trim_end_matches(['.', ' '])
        .to_string();
    if WINDOWS_RESERVED
        .iter()
        .any(|&res| res.eq_ignore_ascii_case(&trimmed))
    {
        trimmed = format!("_{trimmed}");
    }

    if trimmed.is_empty() {
        trimmed = "video".into();
    }

    trimmed
}

#[allow(clippy::too_many_arguments)]
pub fn resolve_output_path(
    stem: &str,
    profile_id: &str,
    width: u32,
    height: u32,
    output_dir: &Path,
    source_path: &Path,
    reserved_paths: &HashSet<PathBuf>,
    replace_existing: bool,
) -> (PathBuf, Option<String>) {
    let suffix_raw = if profile_id == "custom" {
        format!("_custom_{width}x{height}")
    } else {
        format!("_{profile_id}_{width}x{height}")
    };
    let suffix = sanitize_component(&suffix_raw)
        .trim_end_matches(['.', ' '])
        .to_string();
    let stem_clean = sanitize_component(stem)
        .trim_end_matches(['.', ' '])
        .to_string();

    // Ensure full path stays <= 240 chars by truncating ONLY the stem on a char boundary so suffix stays intact (G4)
    let max_base_len = 240usize.saturating_sub(output_dir.as_os_str().len() + 10);
    let max_stem_len = max_base_len.saturating_sub(suffix.len());
    let stem_truncated = if stem_clean.len() > max_stem_len && max_stem_len > 0 {
        let mut cut = max_stem_len.min(stem_clean.len());
        while cut > 0 && !stem_clean.is_char_boundary(cut) {
            cut -= 1;
        }
        let trimmed = stem_clean[..cut].trim_end_matches(['_', ' ', '.']);
        if trimmed.is_empty() {
            "video"
        } else {
            trimmed
        }
    } else if stem_clean.is_empty() {
        "video"
    } else {
        stem_clean.as_str()
    };

    let mut candidate_stem = format!("{stem_truncated}{suffix}");
    if WINDOWS_RESERVED
        .iter()
        .any(|&res| res.eq_ignore_ascii_case(&candidate_stem))
    {
        candidate_stem = format!("_{candidate_stem}");
    }

    // Check collision with source path
    let mut candidate_path = output_dir.join(format!("{candidate_stem}.mp4"));
    if candidate_path == source_path
        || (source_path.exists()
            && candidate_path.exists()
            && std::fs::canonicalize(&candidate_path).ok()
                == std::fs::canonicalize(source_path).ok())
    {
        candidate_stem = format!("{candidate_stem}_out");
        candidate_path = output_dir.join(format!("{candidate_stem}.mp4"));
    }

    if replace_existing {
        // If reserved by an active job or has an active .ffpart, cannot overwrite safely
        if !reserved_paths.contains(&candidate_path)
            && !candidate_path.with_extension("mp4.ffpart").exists()
        {
            let replaces = if candidate_path.exists() {
                Some(candidate_path.to_string_lossy().to_string())
            } else {
                None
            };
            return (candidate_path, replaces);
        }
    }

    // Resolve collision with existing files or reserved paths
    let mut counter = 2;
    while candidate_path.exists()
        || candidate_path.with_extension("mp4.ffpart").exists()
        || reserved_paths.contains(&candidate_path)
    {
        let new_stem = format!("{candidate_stem}_{counter}");
        candidate_path = output_dir.join(format!("{new_stem}.mp4"));
        counter += 1;
    }

    (candidate_path, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a10_name_sanitize() {
        let name = sanitize_base_name("my<video>:test?", "youtube-standard", 1920, 1080);
        assert_eq!(name, "my_video__test__youtube-standard_1920x1080");

        // Windows reserved name
        let con_name = sanitize_base_name("con", "custom", 1280, 720);
        assert_eq!(con_name, "con_custom_1280x720"); // Not exact "CON" alone, so safe

        let exact_con = sanitize_base_name("CON", "", 0, 0);
        // raw is CON__0x0 -> safe
        assert!(!exact_con.contains(':'));
    }

    #[test]
    fn a10_refuse_output_equals_input() {
        let temp_dir = std::env::temp_dir();
        let src = temp_dir.join("test_file.mp4");
        let reserved = HashSet::new();

        // Suppose output would produce test_file.mp4
        let (resolved, _) =
            resolve_output_path("test_file", "", 0, 0, &temp_dir, &src, &reserved, false);
        assert_ne!(resolved, src);
        assert!(resolved.to_string_lossy().contains("test_file_"));
    }

    #[test]
    fn a10_name_collision() {
        let temp_dir = std::env::temp_dir().join(format!("ff_test_col_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let src = temp_dir.join("source.mp4");
        let existing = temp_dir.join("vid_yt_1080x1920.mp4");
        std::fs::write(&existing, b"dummy").unwrap();

        let reserved = HashSet::new();
        let (resolved, _) =
            resolve_output_path("vid", "yt", 1080, 1920, &temp_dir, &src, &reserved, false);
        assert_eq!(resolved, temp_dir.join("vid_yt_1080x1920_2.mp4"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn naming_replace_existing() {
        let temp_dir = std::env::temp_dir().join(format!("ff_test_rep_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let src = temp_dir.join("source.mp4");
        let existing = temp_dir.join("vid_yt_1080x1920.mp4");
        std::fs::write(&existing, b"dummy").unwrap();

        let reserved = HashSet::new();
        // With replace_existing = true and unreserved, keeps the original path
        let (resolved, replaces) =
            resolve_output_path("vid", "yt", 1080, 1920, &temp_dir, &src, &reserved, true);
        assert_eq!(resolved, existing);
        assert_eq!(replaces, Some(existing.to_string_lossy().to_string()));

        // But if the existing path is reserved by an active job, still increments to _2
        let mut reserved_active = HashSet::new();
        reserved_active.insert(existing.clone());
        let (resolved_res, replaces_res) = resolve_output_path(
            "vid",
            "yt",
            1080,
            1920,
            &temp_dir,
            &src,
            &reserved_active,
            true,
        );
        assert_eq!(resolved_res, temp_dir.join("vid_yt_1080x1920_2.mp4"));
        assert_eq!(replaces_res, None);

        // Also refuses source path even if replace_existing is true
        let (resolved_src, _) =
            resolve_output_path("source", "", 0, 0, &temp_dir, &src, &reserved, true);
        assert_ne!(resolved_src, src);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn long_stem_preserves_full_resolution_suffix() {
        let long_stem = "Video lucu banget 😂😂😂 ".repeat(12);
        let out_dir = Path::new("C:\\Users\\user\\Videos\\FrameForge");
        let (resolved, _) = resolve_output_path(
            &long_stem,
            "tiktok-vertical",
            1080,
            1920,
            out_dir,
            Path::new("x.mp4"),
            &HashSet::new(),
            false,
        );
        let name = resolved.file_name().unwrap().to_string_lossy();
        assert!(
            name.ends_with("_tiktok-vertical_1080x1920.mp4"),
            "suffix was cut: {name}"
        );
    }
}
