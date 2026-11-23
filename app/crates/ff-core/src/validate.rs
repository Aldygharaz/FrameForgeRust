use std::path::Path;

use crate::error::{AppError, ErrorCode};
use crate::inspect;
use crate::plan::Expected;
use crate::types::{CompareRow, ExportReport, MediaInfo, ValidationCheck, ValidationResult};

pub async fn validate_output(
    tools: &crate::types::ToolsStatus,
    output_path: &Path,
    expected: &Expected,
    source: &MediaInfo,
    encoder_used: &str,
    fell_back_to_cpu: bool,
    filters_applied: Vec<String>,
) -> Result<ExportReport, AppError> {
    if !output_path.exists() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "Output file was not created.",
            Some(output_path.to_string_lossy().to_string()),
        ));
    }

    let meta = std::fs::metadata(output_path).map_err(AppError::from)?;
    let output_size = meta.len();
    if output_size == 0 {
        return Err(AppError::new(
            ErrorCode::Internal,
            "Output file is empty (0 bytes).",
            Some(output_path.to_string_lossy().to_string()),
        ));
    }

    // Probe the output file
    let probed = inspect::probe(tools, output_path).await?;
    let out_video = probed.video.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::NotAVideo,
            "Output file does not contain a video stream.",
            Some(output_path.to_string_lossy().to_string()),
        )
    })?;

    let mut checks = Vec::new();
    let mut hard_failed = false;
    let mut soft_warn = false;

    // 1. Resolution Check (Hard)
    let res_pass = out_video.display_width == expected.target_width
        && out_video.display_height == expected.target_height;
    if !res_pass {
        hard_failed = true;
        checks.push(ValidationCheck {
            id: "resolution".into(),
            label: "Resolution".into(),
            result: ValidationResult::Fail,
            detail: Some(format!(
                "Expected {} × {}, got {} × {}",
                expected.target_width,
                expected.target_height,
                out_video.display_width,
                out_video.display_height
            )),
        });
    } else {
        checks.push(ValidationCheck {
            id: "resolution".into(),
            label: "Resolution".into(),
            result: ValidationResult::Pass,
            detail: Some(format!(
                "{} × {}",
                out_video.display_width, out_video.display_height
            )),
        });
    }

    // 2. Video Codec Check (Hard)
    let out_codec = out_video.codec.to_lowercase();
    let exp_codec = expected.video_codec.to_lowercase();
    let codec_pass = out_codec == exp_codec
        || (exp_codec == "h264" && (out_codec.contains("264") || out_codec == "avc1"))
        || (exp_codec == "hevc" && (out_codec.contains("265") || out_codec == "hvc1"));
    if !codec_pass {
        hard_failed = true;
        checks.push(ValidationCheck {
            id: "video_codec".into(),
            label: "Video Codec".into(),
            result: ValidationResult::Fail,
            detail: Some(format!("Expected {exp_codec}, got {out_codec}")),
        });
    } else {
        checks.push(ValidationCheck {
            id: "video_codec".into(),
            label: "Video Codec".into(),
            result: ValidationResult::Pass,
            detail: Some(out_video.codec.clone()),
        });
    }

    // 3. Audio Presence Check (Hard)
    let out_has_audio = !probed.audio.is_empty();
    if expected.has_audio && !out_has_audio {
        hard_failed = true;
        checks.push(ValidationCheck {
            id: "audio_presence".into(),
            label: "Audio Track".into(),
            result: ValidationResult::Fail,
            detail: Some("Audio expected but missing in output".into()),
        });
    } else {
        checks.push(ValidationCheck {
            id: "audio_presence".into(),
            label: "Audio Track".into(),
            result: ValidationResult::Pass,
            detail: Some(if out_has_audio { "Present" } else { "None" }.into()),
        });
    }

    // 4. Duration Check (Hard: within max(0.5s, 1%))
    let out_dur = probed.duration_s.unwrap_or(0.0);
    let dur_diff = (out_dur - expected.duration_s).abs();
    let allowed_diff = (expected.duration_s * 0.01).max(0.5);
    if expected.duration_s > 0.0 && dur_diff > allowed_diff {
        hard_failed = true;
        checks.push(ValidationCheck {
            id: "duration".into(),
            label: "Duration".into(),
            result: ValidationResult::Fail,
            detail: Some(format!(
                "Duration off by {:.2}s (expected {:.2}s, got {:.2}s)",
                dur_diff, expected.duration_s, out_dur
            )),
        });
    } else {
        checks.push(ValidationCheck {
            id: "duration".into(),
            label: "Duration".into(),
            result: ValidationResult::Pass,
            detail: Some(format!("{out_dur:.2}s")),
        });
    }

    // 5. Pixel Format Check (Soft)
    if let Some(exp_pix) = &expected.pix_fmt {
        let out_pix = out_video.pix_fmt.as_deref().unwrap_or("");
        if out_pix != exp_pix {
            soft_warn = true;
            checks.push(ValidationCheck {
                id: "pix_fmt".into(),
                label: "Pixel Format".into(),
                result: ValidationResult::Warn,
                detail: Some(format!("Expected {exp_pix}, got {out_pix}")),
            });
        } else {
            checks.push(ValidationCheck {
                id: "pix_fmt".into(),
                label: "Pixel Format".into(),
                result: ValidationResult::Pass,
                detail: Some(out_pix.into()),
            });
        }
    }

    // 6. Fast Start Check (Soft)
    if probed.faststart == Some(true) {
        checks.push(ValidationCheck {
            id: "faststart".into(),
            label: "Fast Start".into(),
            result: ValidationResult::Pass,
            detail: Some("moov atom at front".into()),
        });
    } else {
        soft_warn = true;
        checks.push(ValidationCheck {
            id: "faststart".into(),
            label: "Fast Start".into(),
            result: ValidationResult::Warn,
            detail: Some("moov atom not at front".into()),
        });
    }

    if hard_failed {
        let fail_reasons: Vec<String> = checks
            .iter()
            .filter(|c| c.result == ValidationResult::Fail)
            .map(|c| c.detail.clone().unwrap_or_else(|| c.label.clone()))
            .collect();
        return Err(AppError::new(
            ErrorCode::Internal,
            format!("Validation failed: {}", fail_reasons.join("; ")),
            Some(output_path.to_string_lossy().to_string()),
        ));
    }

    // Build In -> Out Compare Rows
    let src_video = source.video.as_ref();
    let src_res = src_video
        .map(|v| format!("{} × {}", v.display_width, v.display_height))
        .unwrap_or_else(|| "—".into());
    let out_res = format!("{} × {}", out_video.display_width, out_video.display_height);

    let src_codec_str = src_video
        .map(|v| v.codec.clone())
        .unwrap_or_else(|| "—".into());
    let out_codec_str = out_video.codec.clone();

    let src_fps = src_video
        .and_then(|v| v.fps_nominal.as_ref().or(v.fps_avg.as_ref()))
        .map(|r| format!("{:.2} fps", r.num as f64 / r.den as f64))
        .unwrap_or_else(|| "—".into());
    let out_fps = out_video
        .fps_nominal
        .as_ref()
        .or(out_video.fps_avg.as_ref())
        .map(|r| format!("{:.2} fps", r.num as f64 / r.den as f64))
        .unwrap_or_else(|| "—".into());

    let src_audio = if source.audio.is_empty() {
        "None".into()
    } else {
        let a = &source.audio[0];
        format!(
            "{} · {}",
            a.codec,
            if a.channels == Some(1) {
                "Mono"
            } else {
                "Stereo"
            }
        )
    };
    let out_audio = if probed.audio.is_empty() {
        "None".into()
    } else {
        let a = &probed.audio[0];
        format!(
            "{} · {}",
            a.codec,
            if a.channels == Some(1) {
                "Mono"
            } else {
                "Stereo"
            }
        )
    };

    let src_size_str = format!("{:.1} MB", source.size_bytes as f64 / 1_000_000.0);
    let out_size_str = format!("{:.1} MB", output_size as f64 / 1_000_000.0);

    let mut compare = vec![
        CompareRow {
            label: "Resolution".into(),
            before: src_res,
            after: out_res,
        },
        CompareRow {
            label: "Codec".into(),
            before: src_codec_str,
            after: out_codec_str,
        },
        CompareRow {
            label: "Frame rate".into(),
            before: src_fps,
            after: out_fps,
        },
        CompareRow {
            label: "Audio".into(),
            before: src_audio,
            after: out_audio,
        },
        CompareRow {
            label: "Size".into(),
            before: src_size_str,
            after: out_size_str,
        },
    ];

    if !filters_applied.is_empty() {
        compare.push(CompareRow {
            label: "Filters".into(),
            before: "None".into(),
            after: filters_applied.join(" · "),
        });
    }

    if fell_back_to_cpu {
        compare.push(CompareRow {
            label: "Encoder".into(),
            before: encoder_used.into(),
            after: "CPU (fallback)".into(),
        });
    }

    // Notes
    let mut notes = Vec::new();
    if let Some(sv) = src_video {
        if sv.display_height < out_video.display_height
            || sv.display_width < out_video.display_width
        {
            notes.push(format!(
                "Scaled {} × {} → {} × {} with a resize. The size now fits the destination, but no real detail was added.",
                sv.display_width, sv.display_height, out_video.display_width, out_video.display_height
            ));
        }
    }

    if fell_back_to_cpu {
        notes.push(format!(
            "The {encoder_used} encoder failed, so this export used the CPU."
        ));
    }

    let _ = soft_warn; // Recorded in checks ValidationResult::Warn

    Ok(ExportReport {
        output_path: output_path.to_string_lossy().to_string(),
        output_size,
        encoder_used: encoder_used.to_string(),
        fell_back_to_cpu,
        compare,
        validation: checks,
        notes,
        filters: filters_applied,
    })
}
