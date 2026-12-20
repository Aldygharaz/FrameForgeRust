use crate::error::{AppError, ErrorCode};
use crate::exec::spawn_child_sync;
use crate::types::{SamplePoint, ToolPaths};
use std::path::{Path, PathBuf};

/// Calculate the 6 sample timestamps for quality analysis and frame extraction.
///
/// Rules (A15 & PHASE-5):
/// - If duration is None/Unknown: analyze first 30 s only, points from 30 s, `sampled_only = true`.
/// - If duration < 20 s: 6 points evenly across the duration: t_i = (i + 0.5) * duration / 6.
///   Analysis uses 1 whole-file segment (N=1).
/// - If duration >= 20 s: start = 0.03 * D, end = 0.97 * D,
///   6 points evenly: t_i = start + (i + 0.5) * (end - start) / 6.
pub fn compute_sample_timestamps(duration_s: Option<f64>) -> (Vec<f64>, bool, bool) {
    // Returns (timestamps, is_single_segment_analysis, sampled_only)
    let (d, is_unknown) = match duration_s {
        Some(d) if d > 0.0 => (d, false),
        _ => (30.0, true),
    };

    if is_unknown {
        let start = 0.03 * 30.0;
        let end = 0.97 * 30.0;
        let step = (end - start) / 6.0;
        let ts = (0..6).map(|i| start + (i as f64 + 0.5) * step).collect();
        return (ts, false, true);
    }

    if d < 20.0 {
        let step = d / 6.0;
        let ts = (0..6).map(|i| (i as f64 + 0.5) * step).collect();
        (ts, true, false)
    } else {
        let start = 0.03 * d;
        let end = 0.97 * d;
        let step = (end - start) / 6.0;
        let ts = (0..6).map(|i| start + (i as f64 + 0.5) * step).collect();
        (ts, false, false)
    }
}

/// Extract sample frames (scaled to min(1920, iw)) for viewer sample strip.
pub fn extract_sample_frames(
    tools: &ToolPaths,
    source_path: &Path,
    cache_dir: &Path,
    source_hash: &str,
    timestamps: &[f64],
) -> Result<Vec<SamplePoint>, AppError> {
    let samples_dir = cache_dir.join("samples").join(source_hash);
    std::fs::create_dir_all(&samples_dir).map_err(|e| AppError {
        code: ErrorCode::Internal,
        message: format!("Failed to create samples cache directory: {e}"),
        detail: Some(samples_dir.to_string_lossy().to_string()),
    })?;

    let mut points = Vec::with_capacity(timestamps.len());
    let mut pending = Vec::new();

    for (i, &t) in timestamps.iter().enumerate() {
        let out_path = samples_dir.join(format!("{i}.png"));
        let out_str = out_path.to_string_lossy().to_string();
        if !out_path.exists() {
            pending.push((i, t, out_str.clone()));
        }
        points.push(SamplePoint {
            index: i as u32,
            time_s: (t * 1000.0).round() / 1000.0,
            frame_path: out_str,
        });
    }

    if !pending.is_empty() {
        let pool_size = crate::quality::scan::compute_scan_pool_size(None).min(pending.len());
        let next_idx = std::sync::atomic::AtomicUsize::new(0);
        let src_str = source_path.to_string_lossy().to_string();

        std::thread::scope(|s| {
            for _ in 0..pool_size {
                s.spawn(|| {
                    while let Some((i, t, out_str)) = {
                        let k = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        pending.get(k)
                    } {
                        let t_arg = format!("{:.3}", t);
                        let args = [
                            "-hide_banner",
                            "-nostdin",
                            "-v",
                            "error",
                            "-ss",
                            &t_arg,
                            "-i",
                            &src_str,
                            "-frames:v",
                            "1",
                            "-vf",
                            "scale='min(1920,iw)':-2",
                            "-y",
                            out_str.as_str(),
                        ];
                        if let Err(e) = spawn_child_sync(&tools.ffmpeg, &args, None) {
                            tracing::warn!("Failed to extract sample frame {i} at {t:.2}s: {e}");
                        }
                    }
                });
            }
        });
    }

    Ok(points)
}

/// Extract on-demand 100% full-resolution sample frame.
pub fn extract_full_res_sample(
    tools: &ToolPaths,
    source_path: &Path,
    cache_dir: &Path,
    source_hash: &str,
    index: u32,
    timestamp_s: f64,
) -> Result<PathBuf, AppError> {
    let samples_dir = cache_dir.join("samples").join(source_hash);
    std::fs::create_dir_all(&samples_dir).map_err(|e| AppError {
        code: ErrorCode::Internal,
        message: format!("Failed to create samples cache directory: {e}"),
        detail: Some(samples_dir.to_string_lossy().to_string()),
    })?;

    let out_path = samples_dir.join(format!("{index}_full.png"));
    if !out_path.exists() {
        let args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", timestamp_s),
            "-i",
            &source_path.to_string_lossy(),
            "-frames:v",
            "1",
            "-y",
            &out_path.to_string_lossy(),
        ];

        let _ = spawn_child_sync(&tools.ffmpeg, &args, None)?;
    }

    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_points_long() {
        let (ts, is_single, sampled_only) = compute_sample_timestamps(Some(100.0));
        assert_eq!(ts.len(), 6);
        assert!(!is_single);
        assert!(!sampled_only);

        // start = 3.0, end = 97.0, range = 94.0, step = 94/6 = 15.666...
        // t_0 = 3.0 + 0.5 * 15.666... = 3.0 + 7.833... ≈ 10.833
        // t_5 = 3.0 + 5.5 * 15.666... = 3.0 + 86.166... ≈ 89.166
        assert!((ts[0] - 10.833).abs() < 0.01);
        assert!((ts[5] - 89.166).abs() < 0.01);

        for window in ts.windows(2) {
            assert!(window[1] > window[0]);
        }
    }

    #[test]
    fn sample_points_short() {
        let (ts, is_single, sampled_only) = compute_sample_timestamps(Some(12.0));
        assert_eq!(ts.len(), 6);
        assert!(is_single); // D < 20s uses single segment whole file for analysis
        assert!(!sampled_only);

        // step = 12 / 6 = 2.0
        // t_0 = 0.5 * 2 = 1.0
        // t_5 = 5.5 * 2 = 11.0
        assert!((ts[0] - 1.0).abs() < 0.01);
        assert!((ts[5] - 11.0).abs() < 0.01);
    }

    #[test]
    fn sample_points_unknown() {
        let (ts, is_single, sampled_only) = compute_sample_timestamps(None);
        assert_eq!(ts.len(), 6);
        assert!(!is_single);
        assert!(sampled_only);
    }
}
