use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};

use crate::{exec::run_capture, types::ToolsStatus};

pub fn generate_cache_hash(path: &Path, size_bytes: u64, mtime_sec: u64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.to_string_lossy().as_bytes());
    hasher.update(size_bytes.to_le_bytes());
    hasher.update(mtime_sec.to_le_bytes());
    let hex = format!("{:x}", hasher.finalize());
    hex[..16].to_string()
}

pub async fn generate_thumb_and_poster(
    tools: &ToolsStatus,
    video_path: &Path,
    duration_s: Option<f64>,
    cache_dir: &Path,
) -> (Option<String>, Option<String>) {
    let Some(ffmpeg) = tools.ffmpeg.as_ref() else {
        return (None, None);
    };
    let ffmpeg_path = Path::new(&ffmpeg.path);

    let metadata = match tokio::fs::metadata(video_path).await {
        Ok(m) => m,
        Err(_) => return (None, None),
    };

    let size_bytes = metadata.len();
    let mtime_sec = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let hash = generate_cache_hash(video_path, size_bytes, mtime_sec);

    let thumbs_dir = cache_dir.join("thumbs");
    let posters_dir = cache_dir.join("posters");
    let _ = tokio::fs::create_dir_all(&thumbs_dir).await;
    let _ = tokio::fs::create_dir_all(&posters_dir).await;

    let thumb_out = thumbs_dir.join(format!("{hash}.jpg"));
    let poster_out = posters_dir.join(format!("{hash}.jpg"));

    let timestamp_str = duration_s
        .map(|d| format!("{:.2}", (d * 0.1).max(0.1)))
        .unwrap_or_else(|| "1.0".to_string());

    let video_path_str = video_path.to_string_lossy().to_string();

    // 1. Generate Thumbnail (320px wide)
    let thumb_path_str = if tokio::fs::try_exists(&thumb_out).await.unwrap_or(false) {
        Some(thumb_out.to_string_lossy().to_string())
    } else {
        let thumb_out_str = thumb_out.to_string_lossy().to_string();
        let thumb_args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &timestamp_str,
            "-i",
            &video_path_str,
            "-frames:v",
            "1",
            "-vf",
            "scale=320:-2",
            "-q:v",
            "4",
            "-y",
            &thumb_out_str,
        ];
        let res = run_capture(ffmpeg_path, &thumb_args, Duration::from_secs(10)).await;
        let success = match res {
            Ok(cap) if cap.status == 0 => true,
            _ => {
                // Retry without -ss
                let fallback_args = [
                    "-hide_banner",
                    "-nostdin",
                    "-v",
                    "error",
                    "-i",
                    &video_path_str,
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale=320:-2",
                    "-q:v",
                    "4",
                    "-y",
                    &thumb_out_str,
                ];
                run_capture(ffmpeg_path, &fallback_args, Duration::from_secs(10))
                    .await
                    .map(|c| c.status == 0)
                    .unwrap_or(false)
            }
        };

        if success && tokio::fs::try_exists(&thumb_out).await.unwrap_or(false) {
            Some(thumb_out.to_string_lossy().to_string())
        } else {
            None
        }
    };

    // 2. Generate Poster Frame (long side <= 1920)
    let poster_path_str = if tokio::fs::try_exists(&poster_out).await.unwrap_or(false) {
        Some(poster_out.to_string_lossy().to_string())
    } else {
        let poster_out_str = poster_out.to_string_lossy().to_string();
        let poster_args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &timestamp_str,
            "-i",
            &video_path_str,
            "-frames:v",
            "1",
            "-vf",
            "scale='if(gt(iw,ih),min(1920,iw),-2)':'if(gt(iw,ih),-2,min(1920,ih))'",
            "-q:v",
            "3",
            "-y",
            &poster_out_str,
        ];
        let res = run_capture(ffmpeg_path, &poster_args, Duration::from_secs(10)).await;
        let success = match res {
            Ok(cap) if cap.status == 0 => true,
            _ => {
                let fallback_args = [
                    "-hide_banner",
                    "-nostdin",
                    "-v",
                    "error",
                    "-i",
                    &video_path_str,
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale='if(gt(iw,ih),min(1920,iw),-2)':'if(gt(iw,ih),-2,min(1920,ih))'",
                    "-q:v",
                    "3",
                    "-y",
                    &poster_out_str,
                ];
                run_capture(ffmpeg_path, &fallback_args, Duration::from_secs(10))
                    .await
                    .map(|c| c.status == 0)
                    .unwrap_or(false)
            }
        };

        if success && tokio::fs::try_exists(&poster_out).await.unwrap_or(false) {
            Some(poster_out.to_string_lossy().to_string())
        } else {
            None
        }
    };

    (thumb_path_str, poster_path_str)
}

/// Recursively compute the total size in bytes of all files in a directory.
pub fn compute_directory_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                total += entry.metadata().map(|m| m.len()).unwrap_or(0);
            } else if path.is_dir() {
                total += compute_directory_size(&path);
            }
        }
    }
    total
}

/// Clear cache files (previews, samples, thumbs, posters, jobs) inside cache_dir.
/// Asserts all deleted paths stay strictly inside cache_dir. Returns total bytes freed.
pub fn clear_cache_dir(cache_dir: &Path) -> Result<u64, crate::error::AppError> {
    let initial_size = compute_directory_size(cache_dir);
    let subdirs = ["thumbs", "posters", "samples", "previews", "jobs"];
    for sub in subdirs {
        let sub_path = cache_dir.join(sub);
        if sub_path.starts_with(cache_dir) && sub_path.is_dir() {
            let _ = std::fs::remove_dir_all(&sub_path);
            let _ = std::fs::create_dir_all(&sub_path);
        }
    }
    let remaining_size = compute_directory_size(cache_dir);
    Ok(initial_size.saturating_sub(remaining_size))
}
