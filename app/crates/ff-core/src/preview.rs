use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{AppError, ErrorCode};
use crate::exec::spawn_child_sync;
use crate::plan::filters::{
    build_canvas_only_filter_graph, build_filter_graph_with_findings, FilterGraph,
};
use crate::plan::hash::compute_settings_hash;
use crate::plan::target::compute_target_size;
use crate::profiles::ProfileFile;
use crate::types::{
    EstimateBasis, ExportSettings, Finding, MediaInfo, PreviewFrame, PreviewResult, SamplePoint,
    SizeEstimate, ToolPaths,
};

/// Select 4 sample indexes for preview rendering:
/// Those with findings first, then spread evenly across the 6 samples.
pub fn select_preview_picks(samples: &[SamplePoint], findings: &[Finding]) -> Vec<usize> {
    let n_samples = samples.len();
    if n_samples == 0 {
        return vec![];
    }
    if n_samples <= 4 {
        return (0..n_samples).collect();
    }

    let mut picks = Vec::with_capacity(4);

    // 1. Add samples referenced by findings
    for f in findings {
        for &idx in &f.sample_indexes {
            let i = idx as usize;
            if i < n_samples && !picks.contains(&i) {
                picks.push(i);
                if picks.len() == 4 {
                    return picks;
                }
            }
        }
    }

    // 2. Spread remaining picks evenly (e.g. 0, 1, 3, 5 or 0, 2, 3, 5)
    let spread_candidates = [0, 1, 3, 5, 2, 4];
    for &idx in &spread_candidates {
        if idx < n_samples && !picks.contains(&idx) {
            picks.push(idx);
            if picks.len() == 4 {
                break;
            }
        }
    }

    picks
}

/// Renders 4 preview frame pairs (original vs processed), plus optional 3s clip and size estimate.
#[allow(clippy::too_many_arguments)]
pub fn render_preview_sync<F>(
    tools: &ToolPaths,
    source_path: &Path,
    source_hash: &str,
    media: &MediaInfo,
    profile: &ProfileFile,
    settings: &ExportSettings,
    findings: &[Finding],
    samples: &[SamplePoint],
    cache_dir: &Path,
    with_clip: bool,
    cancel: Option<Arc<AtomicBool>>,
    mut on_progress: F,
) -> Result<PreviewResult, AppError>
where
    F: FnMut(u32, u32),
{
    let settings_hash = compute_settings_hash(settings, media.size_bytes, 0);
    let preview_dir = cache_dir
        .join("previews")
        .join(source_hash)
        .join(&settings_hash);
    std::fs::create_dir_all(&preview_dir).map_err(|e| AppError {
        code: ErrorCode::Internal,
        message: format!("Failed to create preview cache directory: {e}"),
        detail: Some(preview_dir.to_string_lossy().to_string()),
    })?;

    let video = media.video.as_ref().ok_or_else(|| AppError {
        code: ErrorCode::NotAVideo,
        message: "No video stream found for preview".into(),
        detail: None,
    })?;

    let (tw, th) = compute_target_size(
        video.display_width,
        video.display_height,
        &settings.canvas,
        profile,
    );

    // Build CANVAS_ONLY chain
    let canvas_graph = build_canvas_only_filter_graph(media, (tw, th), &settings.fit, false);
    // Build FULL chain (with enhancement and findings)
    let deinterlace = settings.deinterlace.unwrap_or(false);
    let full_graph = build_filter_graph_with_findings(
        media,
        (tw, th),
        &settings.fit,
        deinterlace,
        settings.enhance.as_ref(),
        findings,
        false,
    );

    let canvas_vf = match &canvas_graph {
        FilterGraph::Vf(vf) => vf.clone(),
        FilterGraph::Complex(c) => c.clone(),
        FilterGraph::None => "".to_string(),
    };

    let full_vf = match &full_graph {
        FilterGraph::Vf(vf) => vf.clone(),
        FilterGraph::Complex(c) => c.clone(),
        FilterGraph::None => "".to_string(),
    };

    // Determine if temporal filters are used
    let has_temporal =
        full_vf.contains("hqdn3d") || full_vf.contains("nlmeans") || full_vf.contains("bwdif");

    let src_str = source_path.to_string_lossy().to_string();
    let picks = select_preview_picks(samples, findings);
    let total_steps = (picks.len() + if with_clip { 1 } else { 0 }) as u32;
    let mut done_steps = 0u32;

    let mut preview_frames = Vec::with_capacity(picks.len());

    for (step_i, &sample_idx) in picks.iter().enumerate() {
        if let Some(c) = &cancel {
            if c.load(Ordering::Relaxed) {
                return Err(AppError {
                    code: ErrorCode::Cancelled,
                    message: "Preview rendering cancelled".into(),
                    detail: None,
                });
            }
        }

        let sample = &samples[sample_idx];
        let t = sample.time_s;

        let orig_path = preview_dir.join(format!("p{step_i}_a.png"));
        let proc_path = preview_dir.join(format!("p{step_i}_b.png"));

        // Render Original (CANVAS_ONLY)
        if !orig_path.exists() {
            let t_str = format!("{:.3}", t);
            let out_str = orig_path.to_string_lossy().to_string();
            let mut args = vec![
                "-hide_banner",
                "-nostdin",
                "-v",
                "error",
                "-ss",
                &t_str,
                "-i",
                &src_str,
                "-frames:v",
                "1",
            ];
            if !canvas_vf.is_empty() {
                args.extend_from_slice(&["-vf", &canvas_vf]);
            }
            args.extend_from_slice(&["-y", &out_str]);

            let _ = spawn_child_sync(&tools.ffmpeg, &args, cancel.clone())?;
        }

        // Render Processed (FULL_CHAIN)
        if !proc_path.exists() {
            let out_str = proc_path.to_string_lossy().to_string();
            let t_str = format!("{:.3}", t);
            let t_lead_str = if t >= 1.0 {
                format!("{:.3}", t - 1.0)
            } else {
                "0".to_string()
            };
            let combined_filter = format!("{},select='gte(t\\,1)'", full_vf);

            let mut args = vec!["-hide_banner", "-nostdin", "-v", "error"];

            if has_temporal && t >= 1.0 {
                // Seek 1s earlier and select frame at t >= 1s
                args.extend_from_slice(&["-ss", &t_lead_str]);
                args.extend_from_slice(&["-i", &src_str]);
                if !full_vf.is_empty() {
                    args.extend_from_slice(&["-vf", &combined_filter, "-frames:v", "1"]);
                } else {
                    args.extend_from_slice(&["-frames:v", "1"]);
                }
            } else {
                args.extend_from_slice(&["-ss", &t_str]);
                args.extend_from_slice(&["-i", &src_str, "-frames:v", "1"]);
                if !full_vf.is_empty() {
                    args.extend_from_slice(&["-vf", &full_vf]);
                }
            }

            args.extend_from_slice(&["-y", &out_str]);

            let _ = spawn_child_sync(&tools.ffmpeg, &args, cancel.clone())?;
        }

        preview_frames.push(PreviewFrame {
            sample_index: sample_idx as u32,
            time_s: t,
            original_path: orig_path.to_string_lossy().to_string(),
            processed_path: proc_path.to_string_lossy().to_string(),
        });

        done_steps += 1;
        on_progress(done_steps, total_steps);
    }

    // Render 3s comparison clip and estimate if requested
    let mut clip_path = None;
    let mut estimate = None;

    if with_clip {
        if let Some(c) = &cancel {
            if c.load(Ordering::Relaxed) {
                return Err(AppError {
                    code: ErrorCode::Cancelled,
                    message: "Preview rendering cancelled".into(),
                    detail: None,
                });
            }
        }

        let clip_file = preview_dir.join("clip.mp4");
        let clip_str = clip_file.to_string_lossy().to_string();
        let clip_t = if !picks.is_empty() {
            samples[picks[0]].time_s
        } else {
            0.0
        };
        let clip_t_str = format!("{:.3}", clip_t);

        // Side-by-side clip (COOKBOOK §12):
        // [0:v]split[a][b];[a]{CANVAS_ONLY_CHAIN}[l];[b]{FULL_CHAIN}[r];[l][r]hstack[v]
        let c_vf = if canvas_vf.is_empty() {
            "null".to_string()
        } else {
            canvas_vf.clone()
        };
        let f_vf = if full_vf.is_empty() {
            "null".to_string()
        } else {
            full_vf.clone()
        };
        let complex_filter = format!("[0:v]split[a][b];[a]{c_vf}[l];[b]{f_vf}[r];[l][r]hstack[v]");

        let clip_args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &clip_t_str,
            "-t",
            "3",
            "-i",
            &src_str,
            "-filter_complex",
            &complex_filter,
            "-map",
            "[v]",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-y",
            &clip_str,
        ];

        if spawn_child_sync(&tools.ffmpeg, &clip_args, cancel.clone()).is_ok() {
            clip_path = Some(clip_str);
        }

        // Processed-only 3-second encode with real export settings for size extrapolation
        let est_file = preview_dir.join("est_3s.mp4");
        let est_str = est_file.to_string_lossy().to_string();
        let mut est_args = vec![
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &clip_t_str,
            "-t",
            "3",
            "-i",
            &src_str,
            "-map",
            "0:v:0",
            "-an",
        ];
        if !full_vf.is_empty() {
            est_args.extend_from_slice(&["-vf", &full_vf]);
        }
        est_args.extend_from_slice(&[
            "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-y",
            &est_str,
        ]);

        if spawn_child_sync(&tools.ffmpeg, &est_args, cancel).is_ok() {
            if let Ok(meta) = std::fs::metadata(&est_file) {
                let clip_bytes = meta.len();
                let dur = media.duration_s.unwrap_or(3.0).max(1.0);
                let bytes_per_s = clip_bytes as f64 / 3.0;
                let audio_bps = media
                    .audio
                    .first()
                    .and_then(|a| a.bitrate)
                    .unwrap_or(192_000) as f64
                    / 8.0;
                let mid = bytes_per_s * dur + audio_bps * dur;
                let low = (mid * 0.75).round() as u64;
                let high = (mid * 1.25).round() as u64;

                estimate = Some(SizeEstimate {
                    low_bytes: low,
                    high_bytes: high,
                    basis: EstimateBasis::PreviewEncode,
                });
            }
        }

        done_steps += 1;
        on_progress(done_steps, total_steps);
    }

    Ok(PreviewResult {
        file_id: "".to_string(), // Filled in by caller
        settings_hash,
        frames: preview_frames,
        clip_path,
        estimate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Confidence;

    #[test]
    fn select_preview_picks_prioritizes_findings() {
        let samples: Vec<SamplePoint> = (0..6)
            .map(|i| SamplePoint {
                index: i,
                time_s: i as f64 * 5.0,
                frame_path: format!("/path/{i}.png"),
            })
            .collect();

        // Sample 2 and 4 have findings
        let findings = vec![
            Finding {
                id: "blur".into(),
                title: "Blur".into(),
                detail: "".into(),
                confidence: Confidence::High,
                sample_indexes: vec![2],
                suggests: None,
            },
            Finding {
                id: "blocking".into(),
                title: "Block".into(),
                detail: "".into(),
                confidence: Confidence::Medium,
                sample_indexes: vec![4],
                suggests: None,
            },
        ];

        let picks = select_preview_picks(&samples, &findings);
        assert_eq!(picks.len(), 4);
        // Findings 2 and 4 must come first
        assert_eq!(picks[0], 2);
        assert_eq!(picks[1], 4);
        // The remaining 2 picks fill from spread candidates
        assert!(picks.contains(&0) || picks.contains(&1));
    }
}
