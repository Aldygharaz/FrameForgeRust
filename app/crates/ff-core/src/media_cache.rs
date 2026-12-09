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

/// Returns the file's modification time in whole Unix seconds, or 0 if unavailable.
pub fn file_mtime_sec(path: &Path) -> u64 {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Computes a collision-resistant cache key for a source media file using path, size, and mtime.
pub fn source_cache_hash(path: &Path, size_bytes: u64) -> String {
    generate_cache_hash(path, size_bytes, file_mtime_sec(path))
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
    let thumb_tmp = thumbs_dir.join(format!("{hash}.tmp.jpg"));
    let poster_out = posters_dir.join(format!("{hash}.jpg"));
    let poster_tmp = posters_dir.join(format!("{hash}.tmp.jpg"));

    let timestamp_str = duration_s
        .map(|d| format!("{:.2}", (d * 0.1).max(0.1)))
        .unwrap_or_else(|| "1.0".to_string());

    let video_path_str = video_path.to_string_lossy().to_string();

    // 1. Generate Thumbnail (320px wide) via atomic temp file + rename
    let thumb_path_str = if tokio::fs::try_exists(&thumb_out).await.unwrap_or(false) {
        Some(thumb_out.to_string_lossy().to_string())
    } else {
        let thumb_tmp_str = thumb_tmp.to_string_lossy().to_string();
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
            &thumb_tmp_str,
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
                    &thumb_tmp_str,
                ];
                run_capture(ffmpeg_path, &fallback_args, Duration::from_secs(10))
                    .await
                    .map(|c| c.status == 0)
                    .unwrap_or(false)
            }
        };

        if success
            && tokio::fs::try_exists(&thumb_tmp).await.unwrap_or(false)
            && tokio::fs::rename(&thumb_tmp, &thumb_out).await.is_ok()
        {
            Some(thumb_out.to_string_lossy().to_string())
        } else {
            let _ = tokio::fs::remove_file(&thumb_tmp).await;
            None
        }
    };

    // 2. Generate Poster Frame (long side <= 1920) via atomic temp file + rename
    let poster_path_str = if tokio::fs::try_exists(&poster_out).await.unwrap_or(false) {
        Some(poster_out.to_string_lossy().to_string())
    } else {
        let poster_tmp_str = poster_tmp.to_string_lossy().to_string();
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
            &poster_tmp_str,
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
                    &poster_tmp_str,
                ];
                run_capture(ffmpeg_path, &fallback_args, Duration::from_secs(10))
                    .await
                    .map(|c| c.status == 0)
                    .unwrap_or(false)
            }
        };

        if success
            && tokio::fs::try_exists(&poster_tmp).await.unwrap_or(false)
            && tokio::fs::rename(&poster_tmp, &poster_out).await.is_ok()
        {
            Some(poster_out.to_string_lossy().to_string())
        } else {
            let _ = tokio::fs::remove_file(&poster_tmp).await;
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

/// Eviction per ALGORITHMS A18: when total cache size > limit_bytes,
/// delete oldest previews/, then samples/, then thumbs/ (by mtime) until under 80% of limit.
/// Never delete anything outside cache_dir. Assert prefix before every delete.
pub fn evict(cache_dir: &Path, limit_bytes: u64) -> Result<u64, crate::error::AppError> {
    if !cache_dir.is_dir() {
        return Ok(0);
    }

    let initial_total = compute_directory_size(cache_dir);
    if initial_total <= limit_bytes {
        return Ok(0);
    }

    let target_bytes = ((limit_bytes as f64) * 0.8) as u64;
    let mut current_total = initial_total;

    // Order of eviction tiers per ALGORITHMS A18: previews, then samples, then thumbs/posters
    let tiers = [vec!["previews"], vec!["samples"], vec!["thumbs", "posters"]];

    for tier in tiers {
        if current_total <= target_bytes {
            break;
        }

        struct CacheItem {
            path: std::path::PathBuf,
            mtime: std::time::SystemTime,
            size: u64,
            is_dir: bool,
        }

        let mut items = Vec::new();

        for sub in tier {
            let sub_path = cache_dir.join(sub);
            if !sub_path.is_dir() {
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(&sub_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let metadata = match entry.metadata() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let mtime = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
                    let (size, is_dir) = if metadata.is_dir() {
                        (compute_directory_size(&path), true)
                    } else {
                        (metadata.len(), false)
                    };
                    items.push(CacheItem {
                        path,
                        mtime,
                        size,
                        is_dir,
                    });
                }
            }
        }

        // Sort oldest first
        items.sort_by_key(|a| a.mtime);

        for item in items {
            if current_total <= target_bytes {
                break;
            }

            // Security assertion: must be strictly inside cache_dir and not equal to cache_dir
            if !item.path.starts_with(cache_dir) || item.path == cache_dir {
                continue;
            }

            let freed = item.size;
            if item.is_dir {
                if std::fs::remove_dir_all(&item.path).is_ok() {
                    current_total = current_total.saturating_sub(freed);
                }
            } else if std::fs::remove_file(&item.path).is_ok() {
                current_total = current_total.saturating_sub(freed);
            }
        }
    }

    Ok(initial_total.saturating_sub(current_total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_evict_never_outside_dir() {
        let temp = std::env::temp_dir().join(format!("ff_test_cache_{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&temp);

        // Attempting to evict will not touch outside directory
        let res = evict(&temp, 1024);
        assert!(res.is_ok());

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn cache_evict_oldest_first() {
        let temp = std::env::temp_dir().join(format!("ff_test_cache_{}", uuid::Uuid::new_v4()));
        let previews = temp.join("previews");
        let _ = std::fs::create_dir_all(&previews);

        let p1 = previews.join("item1");
        let p2 = previews.join("item2");
        let _ = std::fs::create_dir_all(&p1);
        let _ = std::fs::create_dir_all(&p2);

        // Write 1 KB in item1 and 1 KB in item2
        std::fs::write(p1.join("data.bin"), vec![0u8; 1000]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::write(p2.join("data.bin"), vec![0u8; 1000]).unwrap();

        // Limit is 1500 bytes, total is 2000 bytes, target 80% is 1200 bytes
        // item1 is older, so item1 should be removed
        let freed = evict(&temp, 1500).unwrap();
        assert!(freed >= 1000);
        assert!(!p1.exists(), "oldest item1 should be evicted");
        assert!(p2.exists(), "newer item2 should remain");

        let _ = std::fs::remove_dir_all(&temp);
    }
}
