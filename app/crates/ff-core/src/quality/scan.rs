use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{AppError, ErrorCode};
use crate::exec::spawn_child_sync;
use crate::quality::sample::compute_sample_timestamps;
use crate::quality::thresholds::*;
use crate::types::{
    Confidence, Finding, MediaInfo, QualityReport, SamplePoint, ToolPaths, UnavailableIndicator,
};

#[derive(Debug, Default, Clone)]
pub struct SegmentMetrics {
    pub y_avg: Option<f64>,
    pub y_dif: Option<f64>,
    pub blur: Option<f64>,
    pub block: Option<f64>,
    pub crop_w: Option<u32>,
    pub crop_h: Option<u32>,
    pub idet_tff: u64,
    pub idet_bff: u64,
    pub idet_progressive: u64,
    pub idet_undetermined: u64,
}

#[derive(Debug, Default, Clone)]
pub struct BlackInterval {
    pub start: f64,
    pub end: f64,
    pub duration: f64,
}

#[derive(Debug, Default, Clone)]
pub struct FreezeInterval {
    pub start: f64,
    pub end: f64,
    pub duration: f64,
}

/// Parse stdout metadata lines from `metadata=mode=print:file=-`
pub fn parse_signalstats_lines(stdout: &str) -> SegmentMetrics {
    let mut metrics = SegmentMetrics::default();
    let mut y_avgs = Vec::new();
    let mut y_difs = Vec::new();
    let mut blurs = Vec::new();
    let mut blocks = Vec::new();
    let mut crop_ws = Vec::new();
    let mut crop_hs = Vec::new();

    for line in stdout.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("lavfi.signalstats.YAVG=") {
            if let Ok(v) = val.parse::<f64>() {
                y_avgs.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.signalstats.YDIF=") {
            if let Ok(v) = val.parse::<f64>() {
                y_difs.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.blur=") {
            if let Ok(v) = val.parse::<f64>() {
                blurs.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.blur.blur=") {
            if let Ok(v) = val.parse::<f64>() {
                blurs.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.block=") {
            if let Ok(v) = val.parse::<f64>() {
                blocks.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.cropdetect.w=") {
            if let Ok(v) = val.parse::<u32>() {
                crop_ws.push(v);
            }
        } else if let Some(val) = line.strip_prefix("lavfi.cropdetect.h=") {
            if let Ok(v) = val.parse::<u32>() {
                crop_hs.push(v);
            }
        }
    }

    if !y_avgs.is_empty() {
        metrics.y_avg = Some(y_avgs.iter().sum::<f64>() / y_avgs.len() as f64);
    }
    if !y_difs.is_empty() {
        metrics.y_dif = Some(y_difs.iter().sum::<f64>() / y_difs.len() as f64);
    }
    if !blurs.is_empty() {
        metrics.blur = Some(blurs.iter().sum::<f64>() / blurs.len() as f64);
    }
    if !blocks.is_empty() {
        metrics.block = Some(blocks.iter().sum::<f64>() / blocks.len() as f64);
    }
    if !crop_ws.is_empty() {
        metrics.crop_w = Some(*crop_ws.last().unwrap());
    }
    if !crop_hs.is_empty() {
        metrics.crop_h = Some(*crop_hs.last().unwrap());
    }

    metrics
}

/// Parse stderr for idet summary and fallback blur/block means.
pub fn parse_idet_summary(stderr: &str) -> (u64, u64, u64, u64, Option<f64>, Option<f64>) {
    let mut tff = 0;
    let mut bff = 0;
    let mut prog = 0;
    let mut undet = 0;
    let mut blur_mean = None;
    let mut block_mean = None;

    for line in stderr.lines() {
        if line.contains("Multi frame detection:") {
            // E.g.: Multi frame detection: TFF: 3 BFF: 0 Progressive: 45 Undetermined: 2
            let parts: Vec<&str> = line.split_whitespace().collect();
            for i in 0..parts.len() {
                if parts[i] == "TFF:" && i + 1 < parts.len() {
                    tff = parts[i + 1].parse().unwrap_or(0);
                } else if parts[i] == "BFF:" && i + 1 < parts.len() {
                    bff = parts[i + 1].parse().unwrap_or(0);
                } else if parts[i] == "Progressive:" && i + 1 < parts.len() {
                    prog = parts[i + 1].parse().unwrap_or(0);
                } else if parts[i] == "Undetermined:" && i + 1 < parts.len() {
                    undet = parts[i + 1].parse().unwrap_or(0);
                }
            }
        }
        if let Some(pos) = line.find("blur mean:") {
            let rest = &line[pos + 10..].trim();
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(v) = token.parse::<f64>() {
                    blur_mean = Some(v);
                }
            }
        }
        if let Some(pos) = line.find("block mean:") {
            let rest = &line[pos + 11..].trim();
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(v) = token.parse::<f64>() {
                    block_mean = Some(v);
                }
            }
        }
    }

    (tff, bff, prog, undet, blur_mean, block_mean)
}

/// Parse blackdetect output from stderr
pub fn parse_blackdetect(stderr: &str) -> Vec<BlackInterval> {
    let mut intervals = Vec::new();
    for line in stderr.lines() {
        if line.contains("black_start:") {
            let mut start = None;
            let mut end = None;
            let mut dur = None;

            let tokens: Vec<&str> = line.split_whitespace().collect();
            for i in 0..tokens.len() {
                let token = tokens[i];
                if let Some(pos) = token.find("black_start:") {
                    let val = &token[pos + "black_start:".len()..];
                    start = if val.is_empty() && i + 1 < tokens.len() {
                        tokens[i + 1].parse::<f64>().ok()
                    } else {
                        val.parse::<f64>().ok()
                    };
                } else if let Some(pos) = token.find("black_end:") {
                    let val = &token[pos + "black_end:".len()..];
                    end = if val.is_empty() && i + 1 < tokens.len() {
                        tokens[i + 1].parse::<f64>().ok()
                    } else {
                        val.parse::<f64>().ok()
                    };
                } else if let Some(pos) = token.find("black_duration:") {
                    let val = &token[pos + "black_duration:".len()..];
                    dur = if val.is_empty() && i + 1 < tokens.len() {
                        tokens[i + 1].parse::<f64>().ok()
                    } else {
                        val.parse::<f64>().ok()
                    };
                }
            }
            if let (Some(s), Some(e), Some(d)) = (start, end, dur) {
                if d >= BLACK_MIN_DURATION_S {
                    intervals.push(BlackInterval {
                        start: s,
                        end: e,
                        duration: d,
                    });
                }
            }
        }
    }
    intervals
}

/// Parse freezedetect output from stderr
pub fn parse_freezedetect(stderr: &str) -> Vec<FreezeInterval> {
    let mut intervals = Vec::new();
    let mut current_start = None;

    for line in stderr.lines() {
        if line.contains("freeze_start:") || line.contains("freeze_duration:") {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            for i in 0..tokens.len() {
                let token = tokens[i];
                if let Some(pos) = token.find("freeze_start:") {
                    let val = &token[pos + "freeze_start:".len()..];
                    current_start = if val.is_empty() && i + 1 < tokens.len() {
                        tokens[i + 1].parse::<f64>().ok()
                    } else {
                        val.parse::<f64>().ok()
                    };
                } else if let Some(pos) = token.find("freeze_duration:") {
                    let val = &token[pos + "freeze_duration:".len()..];
                    let dur = if val.is_empty() && i + 1 < tokens.len() {
                        tokens[i + 1].parse::<f64>().ok()
                    } else {
                        val.parse::<f64>().ok()
                    };
                    if let (Some(s), Some(d)) = (current_start.take(), dur) {
                        if d >= FREEZE_MIN_DURATION_S {
                            intervals.push(FreezeInterval {
                                start: s,
                                end: s + d,
                                duration: d,
                            });
                        }
                    }
                }
            }
        }
    }
    intervals
}

/// Evaluate an indicator across N samples according to ALGORITHMS A15.
///
/// Rules:
/// - flagged = metric beyond threshold
/// - n = flagged samples, N = total analyzed samples
/// - if n == 0: clear
/// - elif n == 1 and max_metric < 1.5 * threshold: clear (one odd frame is noise)
/// - else: finding with confidence:
///     - High: n >= 4 or n == N
///     - Medium: n in 2..3
///     - Low: n == 1 (extreme only, >= 1.5 * threshold)
pub fn evaluate_indicator(
    id: &str,
    title: &str,
    detail_template: &str,
    suggests: Option<&str>,
    values: &[Option<f64>],
    threshold: f64,
    extreme_factor: f64,
) -> Option<Finding> {
    let total_samples = values.len() as u32;
    if total_samples == 0 {
        return None;
    }

    let mut flagged_indexes = Vec::new();
    let mut max_val = 0.0f64;

    for (idx, val_opt) in values.iter().enumerate() {
        if let Some(val) = *val_opt {
            if val >= threshold {
                flagged_indexes.push(idx as u32);
                if val > max_val {
                    max_val = val;
                }
            }
        }
    }

    let n = flagged_indexes.len() as u32;
    if n == 0 {
        return None;
    }

    let is_extreme = max_val >= threshold * extreme_factor;
    if n == 1 && !is_extreme {
        // Single frame that is not extreme is treated as noise -> clear
        return None;
    }

    let confidence = if n >= 4 || n == total_samples {
        Confidence::High
    } else if n >= 2 {
        Confidence::Medium
    } else {
        Confidence::Low
    };

    let detail = detail_template
        .replace("{n}", &n.to_string())
        .replace("{N}", &total_samples.to_string());

    Some(Finding {
        id: id.to_string(),
        title: title.to_string(),
        detail,
        confidence,
        sample_indexes: flagged_indexes,
        suggests: suggests.map(|s| s.to_string()),
    })
}

/// Run full quality scan on a video file.
/// Emits progress after each segment via on_progress(done, total).
pub fn run_quality_scan<F>(
    tools: &ToolPaths,
    source_path: &Path,
    media: &MediaInfo,
    samples: &[SamplePoint],
    cancel: Option<Arc<AtomicBool>>,
    mut on_progress: F,
) -> Result<QualityReport, AppError>
where
    F: FnMut(u32, u32),
{
    let duration = media.duration_s;
    let (timestamps, is_single_segment, sampled_only) = compute_sample_timestamps(duration);

    let mut clear = Vec::new();
    let mut findings = Vec::new();
    let mut unavailable = Vec::new();

    // Check filter availability
    let has_idet = tools.has_filter("idet");
    let has_blur = tools.has_filter("blurdetect");
    // FFmpeg's blockdetect measures 8x8 block boundary contrast. On sharp synthetic or graphic content,
    // it yields false positives (clean reference scores > 110 due to sharp test lines).
    // Per PHASE-5 Step 3 ("If one indicator can't separate clean from degraded reliably, mark it
    // unavailable rather than shipping a noisy detector"), we mark blockdetect unavailable and
    // evaluate compression artifact risks reliably via Bits-Per-Pixel (bpp) analysis.
    let has_block = false;
    let has_signalstats = tools.has_filter("signalstats");
    let has_cropdetect = tools.has_filter("cropdetect");
    let has_blackdetect = tools.has_filter("blackdetect");
    let has_freezedetect = tools.has_filter("freezedetect");

    if !has_idet {
        unavailable.push(UnavailableIndicator {
            id: "interlacing".into(),
            reason: "FFmpeg filter 'idet' not found in this build".into(),
        });
    }
    if !has_blur {
        unavailable.push(UnavailableIndicator {
            id: "blur".into(),
            reason: "FFmpeg filter 'blurdetect' not found in this build".into(),
        });
    }
    unavailable.push(UnavailableIndicator {
        id: "blocking".into(),
        reason: "Blockdetect filter marked unavailable per Phase 5 calibration; compression artifacts evaluated via Bits-Per-Pixel heuristic".into(),
    });
    if !has_signalstats {
        unavailable.push(UnavailableIndicator {
            id: "noise".into(),
            reason: "FFmpeg filter 'signalstats' not found in this build".into(),
        });
    }

    // Build filter list for segment scan
    let mut filter_chain = Vec::new();
    if has_idet {
        filter_chain.push("idet".to_string());
    }
    filter_chain.push("scale='min(1920\\,iw)':-2".to_string());
    if has_cropdetect {
        filter_chain.push("cropdetect=round=2:reset=0".to_string());
    }
    if has_blur {
        filter_chain.push("blurdetect".to_string());
    }
    if has_block {
        filter_chain.push("blockdetect".to_string());
    }
    if has_signalstats {
        filter_chain.push("signalstats".to_string());
    }
    filter_chain.push("metadata=mode=print:file=-".to_string());

    let vf_str = filter_chain.join(",");

    let src_str = source_path.to_string_lossy().to_string();
    let scan_timestamps: Vec<Option<f64>> = if is_single_segment {
        vec![None]
    } else {
        timestamps.iter().map(|&t| Some(t)).collect()
    };
    let total_steps = (scan_timestamps.len() + 1) as u32; // segments + black/freeze pass
    let mut done_steps = 0u32;

    let mut segment_metrics = Vec::new();

    for (i, t_opt) in scan_timestamps.iter().enumerate() {
        if let Some(c) = &cancel {
            if c.load(Ordering::Relaxed) {
                return Err(AppError {
                    code: ErrorCode::Cancelled,
                    message: "Quality scan cancelled".into(),
                    detail: None,
                });
            }
        }

        let mut args = vec!["-hide_banner", "-nostdin", "-nostats", "-loglevel", "info"];

        let t_str;
        if let Some(t) = t_opt {
            t_str = format!("{:.3}", t);
            args.extend_from_slice(&["-ss", &t_str, "-t", "2"]);
        }

        args.extend_from_slice(&[
            "-i", &src_str, "-map", "0:v:0", "-an", "-sn", "-dn", "-vf", &vf_str, "-f", "null", "-",
        ]);

        let child_res = spawn_child_sync(&tools.ffmpeg, &args, cancel.clone());
        if let Ok(output) = child_res {
            let mut m = parse_signalstats_lines(&output.stdout);
            let (tff, bff, prog, undet, blur_mean, block_mean) = parse_idet_summary(&output.stderr);
            m.idet_tff = tff;
            m.idet_bff = bff;
            m.idet_progressive = prog;
            m.idet_undetermined = undet;

            if m.blur.is_none() {
                m.blur = blur_mean;
            }
            if m.block.is_none() {
                m.block = block_mean;
            }
            tracing::debug!(
                "[METRICS] segment {}: y_dif={:?}, blur={:?}, block={:?}",
                i,
                m.y_dif,
                m.blur,
                m.block
            );
            segment_metrics.push(m);
        } else {
            segment_metrics.push(SegmentMetrics::default());
        }

        done_steps += 1;
        on_progress(done_steps, total_steps);
    }

    // 2. Black & Freeze scan
    let mut black_intervals = Vec::new();
    let mut freeze_intervals = Vec::new();

    if has_blackdetect || has_freezedetect {
        let mut bf_filters = vec!["scale=320:-2".to_string()];
        if has_blackdetect {
            bf_filters.push("blackdetect=d=0.5:pix_th=0.10".into());
        }
        if has_freezedetect {
            bf_filters.push("freezedetect=n=-60dB:d=2".into());
        }
        let bf_chain = bf_filters.join(",");

        let is_long = duration.unwrap_or(0.0) > 600.0; // > 10 min
        let mut bf_args = vec!["-hide_banner", "-nostdin", "-nostats", "-loglevel", "info"];

        let bf_t_str;
        if is_long {
            // run on first 30s as sampled
            bf_t_str = "30".to_string();
            bf_args.extend_from_slice(&["-t", &bf_t_str]);
        }

        bf_args.extend_from_slice(&[
            "-i", &src_str, "-map", "0:v:0", "-an", "-sn", "-dn", "-vf", &bf_chain, "-f", "null",
            "-",
        ]);

        if let Ok(output) = spawn_child_sync(&tools.ffmpeg, &bf_args, cancel) {
            if has_blackdetect {
                black_intervals = parse_blackdetect(&output.stderr);
            }
            if has_freezedetect {
                freeze_intervals = parse_freezedetect(&output.stderr);
            }
        }
    }

    done_steps += 1;
    on_progress(done_steps, total_steps);

    // Evaluate Noise
    if has_signalstats {
        let y_difs: Vec<Option<f64>> = segment_metrics.iter().map(|m| m.y_dif).collect();
        if let Some(f) = evaluate_indicator(
            "noise",
            "Noise detected",
            "High frame-to-frame variance seen in {n} of {N} samples.",
            Some("clean_up_low"),
            &y_difs,
            NOISE_THRESHOLD_YDIF,
            NOISE_EXTREME_FACTOR,
        ) {
            findings.push(f);
        } else {
            clear.push("noise".to_string());
        }
    }

    // Evaluate Blur
    if has_blur {
        let blurs: Vec<Option<f64>> = segment_metrics.iter().map(|m| m.blur).collect();
        if let Some(f) = evaluate_indicator(
            "blur",
            "Slight blur detected",
            "Soft or blurry picture seen in {n} of {N} samples.",
            Some("clean_up_low"),
            &blurs,
            BLUR_THRESHOLD,
            BLUR_EXTREME_FACTOR,
        ) {
            findings.push(f);
        } else {
            clear.push("blur".to_string());
        }
    }

    // Evaluate Blocking / Compression artifacts
    if has_block {
        let blocks: Vec<Option<f64>> = segment_metrics.iter().map(|m| m.block).collect();
        if let Some(f) = evaluate_indicator(
            "blocking",
            "Compression artifacts",
            "Macroblocking or compression artifacts seen in {n} of {N} samples.",
            Some("clean_up_low"),
            &blocks,
            BLOCK_THRESHOLD,
            BLOCK_EXTREME_FACTOR,
        ) {
            findings.push(f);
        } else {
            clear.push("blocking".to_string());
        }
    }

    // Evaluate Interlacing
    if has_idet {
        let mut total_tff = 0u64;
        let mut total_bff = 0u64;
        let mut total_prog = 0u64;
        let mut interlaced_samples = Vec::new();

        for (idx, m) in segment_metrics.iter().enumerate() {
            total_tff += m.idet_tff;
            total_bff += m.idet_bff;
            total_prog += m.idet_progressive;
            let dominant_segment = m.idet_tff.max(m.idet_bff);
            let total_valid = m.idet_tff + m.idet_bff + m.idet_progressive;
            if total_valid > 10
                && (dominant_segment as f64 / total_valid as f64) > INTERLACED_RATIO_THRESHOLD
            {
                interlaced_samples.push(idx as u32);
            }
        }

        let dominant_total = total_tff.max(total_bff);
        let valid_total = total_tff + total_bff + total_prog;
        if valid_total > 10
            && (dominant_total as f64 / valid_total as f64) > INTERLACED_RATIO_THRESHOLD
        {
            let conf = if interlaced_samples.len() >= 4 || is_single_segment {
                Confidence::High
            } else {
                Confidence::Medium
            };
            findings.push(Finding {
                id: "interlacing".into(),
                title: "Interlaced frames detected".into(),
                detail: format!(
                    "Field lines detected in {} of {} samples.",
                    interlaced_samples.len(),
                    segment_metrics.len()
                ),
                confidence: conf,
                sample_indexes: interlaced_samples,
                suggests: Some("deinterlace".into()),
            });
        } else {
            clear.push("interlacing".into());
        }
    }

    // Evaluate Black segments
    if !black_intervals.is_empty() {
        let total_black_dur: f64 = black_intervals.iter().map(|b| b.duration).sum();
        findings.push(Finding {
            id: "black_frames".into(),
            title: "Black frames detected".into(),
            detail: format!(
                "{} black segment(s) totaling {:.1}s.",
                black_intervals.len(),
                total_black_dur
            ),
            confidence: Confidence::High,
            sample_indexes: vec![0],
            suggests: None,
        });
    } else if has_blackdetect {
        clear.push("black_frames".into());
    }

    // Evaluate Frozen segments
    if !freeze_intervals.is_empty() {
        let total_freeze_dur: f64 = freeze_intervals.iter().map(|f| f.duration).sum();
        findings.push(Finding {
            id: "frozen_frames".into(),
            title: "Frozen frames detected".into(),
            detail: format!(
                "{} frozen segment(s) totaling {:.1}s.",
                freeze_intervals.len(),
                total_freeze_dur
            ),
            confidence: Confidence::High,
            sample_indexes: vec![0],
            suggests: None,
        });
    } else if has_freezedetect {
        clear.push("frozen_frames".into());
    }

    // Evaluate Bits-Per-Pixel (bpp)
    if let Some(video) = &media.video {
        if let (Some(bitrate), Some(fps_rat)) = (video.bitrate, &video.fps_avg) {
            let fps = fps_rat.as_f64();
            if fps > 0.0 && video.width > 0 && video.height > 0 {
                let bpp = bitrate as f64 / (video.width as f64 * video.height as f64 * fps);
                let is_modern = video.codec.contains("hevc") || video.codec.contains("av1");
                let mult = if is_modern {
                    BPP_HEVC_AV1_MULTIPLIER
                } else {
                    1.0
                };
                let low_th = BPP_H264_LOW * mult;
                let very_low_th = BPP_H264_VERY_LOW * mult;

                if bpp < very_low_th {
                    findings.push(Finding {
                        id: "low_bitrate".into(),
                        title: "Very low bitrate".into(),
                        detail: format!(
                            "Calculated {:.3} bits-per-pixel (heuristic). High risk of compression artifacts.",
                            bpp
                        ),
                        confidence: Confidence::High,
                        sample_indexes: vec![0],
                        suggests: Some("clean_up_low".into()),
                    });
                } else if bpp < low_th {
                    findings.push(Finding {
                        id: "low_bitrate".into(),
                        title: "Low bitrate".into(),
                        detail: format!(
                            "Calculated {:.3} bits-per-pixel (heuristic). May show softness or slight blocking.",
                            bpp
                        ),
                        confidence: Confidence::Medium,
                        sample_indexes: vec![0],
                        suggests: Some("clean_up_low".into()),
                    });
                } else {
                    clear.push("bitrate".into());
                }
            }
        }
    }

    // Letterbox / Padding check from cropdetect
    if has_cropdetect {
        if let Some(video) = &media.video {
            let mut letterbox_samples = Vec::new();
            for (idx, m) in segment_metrics.iter().enumerate() {
                if let Some(ch) = m.crop_h {
                    if (ch as f64 / video.height as f64) < LETTERBOX_CROP_RATIO {
                        letterbox_samples.push(idx as u32);
                    }
                }
            }
            if letterbox_samples.len() >= 2 || (is_single_segment && !letterbox_samples.is_empty())
            {
                let conf = if letterbox_samples.len() >= 4 || is_single_segment {
                    Confidence::High
                } else {
                    Confidence::Medium
                };
                findings.push(Finding {
                    id: "letterbox".into(),
                    title: "Letterbox padding detected".into(),
                    detail: format!(
                        "Black bars detected in {} of {} samples.",
                        letterbox_samples.len(),
                        segment_metrics.len()
                    ),
                    confidence: conf,
                    sample_indexes: letterbox_samples,
                    suggests: None,
                });
            } else {
                clear.push("letterbox".into());
            }
        }
    }

    Ok(QualityReport {
        samples: samples.to_vec(),
        findings,
        clear,
        unavailable,
        sampled_only: sampled_only || (duration.unwrap_or(0.0) > 600.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_signalstats_lines_test() {
        let sample = "\
frame:0    pts:0       pts_time:0
lavfi.signalstats.YAVG=73.200000
lavfi.signalstats.YDIF=1.234567
lavfi.blur=0.456789
lavfi.block=0.052000
lavfi.cropdetect.w=1920
lavfi.cropdetect.h=800
frame:1    pts:1       pts_time:0.033
lavfi.signalstats.YAVG=75.400000
lavfi.signalstats.YDIF=1.500000
lavfi.blur=0.460000
lavfi.block=0.054000
";
        let m = parse_signalstats_lines(sample);
        assert!((m.y_avg.unwrap() - 74.3).abs() < 0.01);
        assert!((m.y_dif.unwrap() - 1.367).abs() < 0.01);
        assert!((m.blur.unwrap() - 0.458).abs() < 0.01);
        assert!((m.block.unwrap() - 0.053).abs() < 0.001);
        assert_eq!(m.crop_w, Some(1920));
        assert_eq!(m.crop_h, Some(800));
    }

    #[test]
    fn parse_idet_summary_test() {
        let sample = "\
[Parsed_idet_0 @ 0000021e10398000] Multi frame detection: TFF: 3 BFF: 0 Progressive: 45 Undetermined: 2
[Parsed_blurdetect_3 @ 0000021e10399000] blur mean: 0.234567
[Parsed_blockdetect_4 @ 0000021e1039a000] block mean: 0.012345
";
        let (tff, bff, prog, undet, blur, block) = parse_idet_summary(sample);
        assert_eq!(tff, 3);
        assert_eq!(bff, 0);
        assert_eq!(prog, 45);
        assert_eq!(undet, 2);
        assert!((blur.unwrap() - 0.234567).abs() < 0.0001);
        assert!((block.unwrap() - 0.012345).abs() < 0.0001);
    }

    #[test]
    fn parse_blackdetect_test() {
        let sample = "\
[blackdetect @ 0000021e1039b000] black_start:4.000 black_end:6.000 black_duration:2.000
[blackdetect @ 0000021e1039b000] black_start:8.500 black_end:8.700 black_duration:0.200
";
        let intervals = parse_blackdetect(sample);
        // 0.2s duration is below BLACK_MIN_DURATION_S (0.5s), so only the 2.0s interval is returned
        assert_eq!(intervals.len(), 1);
        assert!((intervals[0].start - 4.0).abs() < 0.01);
        assert!((intervals[0].duration - 2.0).abs() < 0.01);
    }

    #[test]
    fn parse_freezedetect_test() {
        let sample = "\
[freezedetect @ 0000021e1039c000] freeze_start: 3.003
[freezedetect @ 0000021e1039c000] freeze_duration: 3.003
[freezedetect @ 0000021e1039c000] freeze_end: 6.006
";
        let intervals = parse_freezedetect(sample);
        assert_eq!(intervals.len(), 1);
        assert!((intervals[0].start - 3.003).abs() < 0.01);
        assert!((intervals[0].duration - 3.003).abs() < 0.01);
    }

    #[test]
    fn a15_confidence() {
        let th = 0.04;
        let extreme_factor = 1.5;

        // 4 of 6 samples flagged -> High confidence
        let values_high = vec![
            Some(0.05),
            Some(0.05),
            Some(0.05),
            Some(0.05),
            Some(0.01),
            Some(0.01),
        ];
        let f_high = evaluate_indicator(
            "blocking",
            "Blockiness",
            "Seen in {n} of {N}",
            None,
            &values_high,
            th,
            extreme_factor,
        )
        .unwrap();
        assert_eq!(f_high.confidence, Confidence::High);
        assert_eq!(f_high.sample_indexes, vec![0, 1, 2, 3]);

        // 2 of 6 samples flagged -> Medium confidence
        let values_med = vec![
            Some(0.05),
            Some(0.05),
            Some(0.01),
            Some(0.01),
            Some(0.01),
            Some(0.01),
        ];
        let f_med = evaluate_indicator(
            "blocking",
            "Blockiness",
            "Seen in {n} of {N}",
            None,
            &values_med,
            th,
            extreme_factor,
        )
        .unwrap();
        assert_eq!(f_med.confidence, Confidence::Medium);
        assert_eq!(f_med.sample_indexes, vec![0, 1]);

        // 1 of 6 flagged but extreme (>= 0.06) -> Low confidence finding
        let values_extreme = vec![
            Some(0.07),
            Some(0.01),
            Some(0.01),
            Some(0.01),
            Some(0.01),
            Some(0.01),
        ];
        let f_low = evaluate_indicator(
            "blocking",
            "Blockiness",
            "Seen in {n} of {N}",
            None,
            &values_extreme,
            th,
            extreme_factor,
        )
        .unwrap();
        assert_eq!(f_low.confidence, Confidence::Low);
        assert_eq!(f_low.sample_indexes, vec![0]);
    }

    #[test]
    fn a15_single_frame_ignored() {
        let th = 0.04;
        let extreme_factor = 1.5;

        // 1 of 6 flagged with 0.045 (< 0.04 * 1.5 = 0.06) -> Not extreme -> ignored (None)
        let values_noise = vec![
            Some(0.045),
            Some(0.01),
            Some(0.01),
            Some(0.01),
            Some(0.01),
            Some(0.01),
        ];
        let f_none = evaluate_indicator(
            "blocking",
            "Blockiness",
            "Seen in {n} of {N}",
            None,
            &values_noise,
            th,
            extreme_factor,
        );
        assert!(f_none.is_none());
    }
}
