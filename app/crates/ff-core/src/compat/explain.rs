use crate::{profiles::model::Rule, types::CheckStatus};

pub fn rule_label(rule_id: &str) -> String {
    match rule_id {
        "aspect_range" => "Aspect range",
        "aspect_ratios" => "Aspect ratio",
        "recommended_dimensions" => "Resolution",
        "min_dimensions" => "Minimum size",
        "max_dimensions" => "Maximum size",
        "containers" => "Container",
        "video_codecs" => "Video codec",
        "video_profile" => "Video profile",
        "pixel_format" => "Pixel format",
        "scan" => "Scan type",
        "frame_rate" => "Frame rate",
        "cfr_required" => "Frame rate mode",
        "color_sdr" => "Color space",
        "hdr" => "HDR support",
        "faststart" => "Fast start",
        "audio_codecs" => "Audio codec",
        "audio_sample_rate" => "Audio sample rate",
        "audio_channels" => "Audio channels",
        "audio_present" => "Audio track",
        "max_file_size_mb" => "File size",
        "max_duration_s" => "Maximum duration",
        "min_duration_s" => "Minimum duration",
        other => other,
    }
    .to_string()
}

pub fn explain_check(
    rule_id: &str,
    status: CheckStatus,
    rule: &Rule,
    platform: &str,
    actual: Option<&str>,
    expected: Option<&str>,
) -> String {
    if let Some(note) = &rule.note {
        if !note.trim().is_empty() {
            return note.clone();
        }
    }

    let actual_str = actual.unwrap_or("Unknown");
    let expected_str = expected.unwrap_or("Unknown");

    match status {
        CheckStatus::Pass => format!("Matches {platform}'s requirement ({actual_str})."),
        CheckStatus::ActionNeeded => match rule_id {
            "aspect_range" | "aspect_ratios" => {
                format!("{platform} requires an aspect ratio of {expected_str}. Source is {actual_str}.")
            }
            "containers" => {
                format!("{platform} requires {expected_str} format. Current is {actual_str}.")
            }
            "video_codecs" => {
                format!("{platform} requires {expected_str}. Source uses {actual_str}.")
            }
            "min_dimensions" => {
                format!("Resolution is too low ({actual_str}). {platform} requires {expected_str}.")
            }
            "max_file_size_mb" => {
                format!("File exceeds the {expected_str} limit. Current size is {actual_str}.")
            }
            "max_duration_s" => {
                format!("Video exceeds {platform}'s duration limit of {expected_str}.")
            }
            "scan" => format!(
                "{platform} requires progressive video. Interlaced video will show artifacts."
            ),
            _ => format!("{platform} requires {expected_str}. Found {actual_str}."),
        },
        CheckStatus::Warning => match rule_id {
            "frame_rate" => {
                format!("{platform} suggests {expected_str}. FrameForge preserves source frame rate ({actual_str}).")
            }
            "faststart" => {
                "Playback can start late on the web. Fixed with a remux — no re-encode.".to_string()
            }
            "recommended_dimensions" => {
                format!("Below the {expected_str} recommendation ({actual_str}). Resize cannot add detail.")
            }
            "color_sdr" => {
                if actual_str.contains("untagged") {
                    "No color tags; most platforms assume BT.709. Optimize can tag it.".to_string()
                } else {
                    format!("{platform} recommends {expected_str} color tags.")
                }
            }
            "audio_present" => "No audio track found in this video.".to_string(),
            "aspect_ratios" | "aspect_range" => {
                format!("{platform} is optimized for {expected_str}. Vertical or differently shaped video may show bars.")
            }
            _ => format!("Recommended: {expected_str} (current: {actual_str})."),
        },
        CheckStatus::Unknown => {
            format!(
                "{platform} does not publish an official rule for {}.",
                rule_label(rule_id)
            )
        }
    }
}
