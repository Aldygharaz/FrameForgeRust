use serde_json::Value;

use crate::{
    compat::caps::RawResult,
    types::{DynamicRange, MediaInfo, Scan},
};

const TOL: f64 = 0.01;

pub fn parse_aspect(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if let Some((w, h)) = trimmed.split_once(':') {
        let wf = w.trim().parse::<f64>().ok()?;
        let hf = h.trim().parse::<f64>().ok()?;
        if hf > 0.0 {
            Some(wf / hf)
        } else {
            None
        }
    } else if let Some((w, h)) = trimmed.split_once('/') {
        let wf = w.trim().parse::<f64>().ok()?;
        let hf = h.trim().parse::<f64>().ok()?;
        if hf > 0.0 {
            Some(wf / hf)
        } else {
            None
        }
    } else {
        trimmed.parse::<f64>().ok()
    }
}

pub fn eval_rule(
    rule_id: &str,
    rule_val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    if rule_val.is_null() {
        return (RawResult::Unknown, None, None);
    }

    match rule_id {
        "aspect_range" => eval_aspect_range(rule_val, media),
        "aspect_ratios" => eval_aspect_ratios(rule_val, media),
        "recommended_dimensions" => eval_recommended_dimensions(rule_val, media),
        "min_dimensions" => eval_min_dimensions(rule_val, media),
        "max_dimensions" => eval_max_dimensions(rule_val, media),
        "containers" => eval_containers(rule_val, media),
        "video_codecs" => eval_video_codecs(rule_val, media),
        "video_profile" => eval_video_profile(rule_val, media),
        "pixel_format" => eval_pixel_format(rule_val, media),
        "scan" => eval_scan(rule_val, media),
        "frame_rate" => eval_frame_rate(rule_val, media),
        "cfr_required" => eval_cfr_required(rule_val, media),
        "color_sdr" => eval_color_sdr(rule_val, media),
        "hdr" => eval_hdr(rule_val, media),
        "faststart" => eval_faststart(rule_val, media),
        "audio_codecs" => eval_audio_codecs(rule_val, media),
        "audio_sample_rate" => eval_audio_sample_rate(rule_val, media),
        "audio_channels" => eval_audio_channels(rule_val, media),
        "audio_present" => eval_audio_present(media),
        "max_file_size_mb" => eval_max_file_size_mb(rule_val, media),
        "max_duration_s" => eval_max_duration_s(rule_val, media),
        "min_duration_s" => eval_min_duration_s(rule_val, media),
        _ => (RawResult::Unknown, None, None),
    }
}

fn eval_aspect_range(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    if v.display_height == 0 {
        return (RawResult::Unknown, None, None);
    }
    let r = v.display_width as f64 / v.display_height as f64;
    let actual_str = v.dar_label.clone().unwrap_or_else(|| format!("{r:.2}:1"));

    let min_str = val.get("min").and_then(|v| v.as_str()).unwrap_or("");
    let max_str = val.get("max").and_then(|v| v.as_str()).unwrap_or("");
    let expected_str = format!("{min_str} – {max_str}");

    let min_r = parse_aspect(min_str).unwrap_or(0.0);
    let max_r = parse_aspect(max_str).unwrap_or(f64::MAX);

    let pass = (r >= min_r - TOL) && (r <= max_r + TOL);
    let res = if pass {
        RawResult::Pass
    } else {
        RawResult::Fail
    };
    (res, Some(actual_str), Some(expected_str))
}

fn eval_aspect_ratios(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    if v.display_height == 0 {
        return (RawResult::Unknown, None, None);
    }
    let r = v.display_width as f64 / v.display_height as f64;
    let actual_str = v.dar_label.clone().unwrap_or_else(|| format!("{r:.2}:1"));

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };
    let ratio_strs: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
    let expected_str = ratio_strs.join(" / ");

    let mut pass = false;
    for s in &ratio_strs {
        if let Some(target) = parse_aspect(s) {
            if (r - target).abs() <= TOL {
                pass = true;
                break;
            }
        }
    }

    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_recommended_dimensions(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    if v.display_height == 0 {
        return (RawResult::Unknown, None, None);
    }
    let actual_str = format!("{} × {}", v.display_width, v.display_height);
    let src_short = v.display_width.min(v.display_height);
    let r = v.display_width as f64 / v.display_height as f64;

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let mut matched_entry = None;
    for item in arr {
        if let Some(asp) = item
            .get("aspect")
            .and_then(|x| x.as_str())
            .and_then(parse_aspect)
        {
            if (r - asp).abs() <= TOL {
                matched_entry = Some(item);
                break;
            }
        }
    }

    let target_item = matched_entry.or_else(|| arr.first());
    let Some(target) = target_item else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let tw = target.get("w").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let th = target.get("h").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let target_short = tw.min(th);
    let expected_str = format!("{tw} × {th}");

    let pass = matched_entry.is_some() && (src_short >= target_short);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_min_dimensions(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    let src_short = v.display_width.min(v.display_height);
    let actual_str = format!("{src_short} px");

    let min_short = val.get("short_side").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let expected_str = format!("≥ {min_short} px");

    (
        if src_short >= min_short {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_max_dimensions(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    let src_short = v.display_width.min(v.display_height);
    let actual_str = format!("{src_short} px");

    let max_short = val
        .get("short_side")
        .and_then(|x| x.as_u64())
        .unwrap_or(u64::MAX) as u32;
    let expected_str = format!("≤ {max_short} px");

    (
        if src_short <= max_short {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn normalize_container(media: &MediaInfo) -> String {
    let raw = media.container.as_deref().unwrap_or("").to_lowercase();
    let label = media
        .container_label
        .as_deref()
        .unwrap_or("")
        .to_lowercase();

    if raw.contains("matroska") || label.contains("matroska") {
        "mkv".to_string()
    } else if raw.contains("webm") || label.contains("webm") {
        "webm".to_string()
    } else if label.contains("quicktime") || raw == "mov" {
        "mov".to_string()
    } else if raw.contains("mp4")
        || raw.contains("isom")
        || raw.contains("m4v")
        || label.contains("mp4")
    {
        "mp4".to_string()
    } else if raw.contains("mov") || label.contains("mov") {
        "mov".to_string()
    } else {
        raw
    }
}

fn eval_containers(val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let norm = normalize_container(media);
    let actual_str = if norm.is_empty() {
        "Unknown".to_string()
    } else {
        norm.to_uppercase()
    };

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let allowed: Vec<String> = arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(|s| s.to_lowercase())
        .collect();
    let expected_str = allowed
        .iter()
        .map(|s| s.to_uppercase())
        .collect::<Vec<_>>()
        .join(" / ");

    let pass = allowed.iter().any(|a| a == &norm);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_video_codecs(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    let actual_str = v.codec_label.clone();

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let allowed: Vec<String> = arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(|s| s.to_lowercase())
        .collect();

    let expected_str = arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(|s| {
            if s.eq_ignore_ascii_case("h264") {
                "H.264"
            } else if s.eq_ignore_ascii_case("hevc") {
                "HEVC"
            } else if s.eq_ignore_ascii_case("av1") {
                "AV1"
            } else if s.eq_ignore_ascii_case("vp9") {
                "VP9"
            } else if s.eq_ignore_ascii_case("prores") {
                "ProRes"
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(" / ");

    let src_codec = v.codec.to_lowercase();
    let pass = allowed.iter().any(|a| a == &src_codec);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_video_profile(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    let actual_str = v.profile.clone().unwrap_or_else(|| "Unknown".to_string());

    let Some(obj) = val.as_object() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let src_codec = v.codec.to_lowercase();
    let Some(expected_val) = obj.get(&src_codec).and_then(|x| x.as_str()) else {
        // No profile requirement for this codec -> Pass
        return (RawResult::Pass, Some(actual_str), None);
    };

    let expected_str = expected_val.to_string();
    let actual_lower = actual_str.to_lowercase();
    let expected_lower = expected_str.to_lowercase();

    let pass = if (expected_lower == "high" || expected_lower == "main") && v.bit_depth == Some(10)
    {
        false
    } else {
        actual_lower.contains(&expected_lower)
    };

    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_pixel_format(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };
    let pix = v.pix_fmt.as_deref().unwrap_or("unknown");
    let bd = v.bit_depth.map(|d| format!("{d}-bit")).unwrap_or_default();
    let actual_str = if bd.is_empty() {
        pix.to_string()
    } else {
        format!("{pix} · {bd}")
    };

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };
    let allowed: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
    let expected_str = allowed.join(" / ");

    let pass = allowed.contains(&pix);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_scan(_val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };

    let (pass, actual_str) = match v.scan {
        Scan::Progressive => (true, "progressive".to_string()),
        Scan::InterlacedTff | Scan::InterlacedBff => (false, "interlaced".to_string()),
        Scan::Unknown => {
            return (
                RawResult::Unknown,
                Some("Unknown".to_string()),
                Some("progressive".to_string()),
            )
        }
    };

    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some("progressive".to_string()),
    )
}

fn eval_frame_rate(val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };

    let fps = v
        .fps_nominal
        .as_ref()
        .or(v.fps_avg.as_ref())
        .map(|r| r.as_f64());
    let Some(fps_val) = fps else {
        return (RawResult::Unknown, None, None);
    };

    let actual_str = if (fps_val - fps_val.round()).abs() < 0.005 {
        format!("{} fps", fps_val.round() as i64)
    } else {
        format!("{fps_val:.2} fps")
    };

    let min = val.get("min").and_then(|x| x.as_f64());
    let max = val.get("max").and_then(|x| x.as_f64());

    let pass = (min.is_none() || fps_val >= min.unwrap() - 0.01)
        && (max.is_none() || fps_val <= max.unwrap() + 0.01);

    let expected_str = match (min, max) {
        (Some(mi), Some(ma)) => format!("{}–{} fps", mi, ma),
        (Some(mi), None) => format!("≥ {} fps", mi),
        (None, Some(ma)) => format!("≤ {} fps", ma),
        (None, None) => "as recorded".to_string(),
    };

    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_cfr_required(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let is_req = val.as_bool().unwrap_or(false);
    if !is_req {
        return (RawResult::Pass, None, Some("Constant".to_string()));
    }

    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, Some("Constant".to_string()));
    };

    let Some(is_vfr) = v.is_vfr else {
        return (RawResult::Unknown, None, Some("Constant".to_string()));
    };

    let actual_str = if is_vfr {
        "Variable".to_string()
    } else {
        "Constant".to_string()
    };
    (
        if !is_vfr {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some("Constant".to_string()),
    )
}

fn eval_color_sdr(val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };

    let is_sdr = v.dynamic_range == DynamicRange::Sdr;
    let expected_matrix = val
        .get("matrix")
        .and_then(|x| x.as_str())
        .unwrap_or("bt709");
    let expected_str = "BT.709".to_string();

    let has_any_tags =
        v.color_primaries.is_some() || v.color_transfer.is_some() || v.color_space.is_some();
    if !has_any_tags {
        return (
            RawResult::Fail,
            Some("untagged".to_string()),
            Some(expected_str),
        );
    }

    let actual_matrix = v.color_space.as_deref().unwrap_or("unknown");
    let actual_str = if actual_matrix.contains("709") {
        "BT.709".to_string()
    } else {
        actual_matrix.to_string()
    };

    let pass = is_sdr && actual_matrix.contains(expected_matrix);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_hdr(val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let Some(v) = &media.video else {
        return (RawResult::Unknown, None, None);
    };

    let actual_str = match v.dynamic_range {
        DynamicRange::Sdr => "SDR",
        DynamicRange::Hdr10 => "HDR10",
        DynamicRange::Hlg => "HLG",
        DynamicRange::Unknown => "Unknown",
    }
    .to_string();

    let setting = val.as_str().unwrap_or("supported");
    if setting == "supported" {
        (
            RawResult::Pass,
            Some(actual_str),
            Some("SDR / HDR".to_string()),
        )
    } else {
        let pass = v.dynamic_range == DynamicRange::Sdr;
        (
            if pass {
                RawResult::Pass
            } else {
                RawResult::Fail
            },
            Some(actual_str),
            Some("SDR only".to_string()),
        )
    }
}

fn eval_faststart(_val: &Value, media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let norm = normalize_container(media);
    if norm != "mp4" && norm != "mov" {
        // Faststart only applies to MP4/MOV containers
        return (
            RawResult::Pass,
            Some("N/A".to_string()),
            Some("moov at front".to_string()),
        );
    }

    let is_faststart = media.faststart == Some(true);
    let actual_str = if is_faststart {
        "moov at front".to_string()
    } else {
        "moov at end".to_string()
    };

    (
        if is_faststart {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some("moov at front".to_string()),
    )
}

fn eval_audio_codecs(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    if media.audio.is_empty() {
        return (RawResult::Pass, Some("None".to_string()), None);
    }

    let a = &media.audio[0];
    let actual_str = a.codec_label.clone();

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let allowed: Vec<String> = arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(|s| s.to_lowercase())
        .collect();

    let expected_str = arr
        .iter()
        .filter_map(|x| x.as_str())
        .map(|s| {
            if s.eq_ignore_ascii_case("aac") {
                "AAC"
            } else if s.eq_ignore_ascii_case("opus") {
                "Opus"
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(" / ");

    let src_codec = a.codec.to_lowercase();
    let pass = allowed.iter().any(|x| x == &src_codec);
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_audio_sample_rate(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    if media.audio.is_empty() {
        return (RawResult::Pass, Some("None".to_string()), None);
    }
    let a = &media.audio[0];
    let sr = a.sample_rate.unwrap_or(0);
    let actual_str = if sr >= 1000 {
        format!("{:.1} kHz", sr as f64 / 1000.0)
    } else {
        format!("{sr} Hz")
    };

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let allowed: Vec<u64> = arr.iter().filter_map(|x| x.as_u64()).collect();
    let expected_str = allowed
        .iter()
        .map(|&r| {
            if r >= 1000 {
                format!("{:.1} kHz", r as f64 / 1000.0)
            } else {
                format!("{r} Hz")
            }
        })
        .collect::<Vec<_>>()
        .join(" / ");

    let pass = allowed.contains(&(sr as u64));
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_audio_channels(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    if media.audio.is_empty() {
        return (RawResult::Pass, Some("None".to_string()), None);
    }
    let a = &media.audio[0];
    let ch = a.channels.unwrap_or(0);
    let actual_str = match ch {
        1 => "Mono".to_string(),
        2 => "Stereo".to_string(),
        6 => "5.1".to_string(),
        8 => "7.1".to_string(),
        other => format!("{other} ch"),
    };

    let Some(arr) = val.as_array() else {
        return (RawResult::Unknown, Some(actual_str), None);
    };

    let allowed: Vec<u64> = arr.iter().filter_map(|x| x.as_u64()).collect();
    let expected_str = allowed
        .iter()
        .map(|&c| match c {
            1 => "Mono",
            2 => "Stereo",
            6 => "5.1",
            8 => "7.1",
            _ => "Other",
        })
        .collect::<Vec<_>>()
        .join(" / ");

    let pass = allowed.contains(&(ch as u64));
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_audio_present(media: &MediaInfo) -> (RawResult, Option<String>, Option<String>) {
    let has_audio = !media.audio.is_empty();
    let actual_str = if has_audio {
        media.audio[0].codec_label.clone()
    } else {
        "None".to_string()
    };
    (
        if has_audio {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some("Audio track".to_string()),
    )
}

fn eval_max_file_size_mb(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let limit_mb = val.as_f64().unwrap_or(0.0);
    let size_bytes = media.size_bytes;
    let actual_mb = size_bytes as f64 / 1_000_000.0;
    let actual_str = format!("{actual_mb:.1} MB");
    let expected_str = format!("≤ {limit_mb:.0} MB");

    let pass = actual_mb <= limit_mb;
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_max_duration_s(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let max_dur = val.as_f64().unwrap_or(f64::MAX);
    let dur = media.duration_s.unwrap_or(0.0);
    let actual_str = format_dur(dur);
    let expected_str = format!("≤ {}", format_dur(max_dur));

    let pass = dur <= max_dur;
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn eval_min_duration_s(
    val: &Value,
    media: &MediaInfo,
) -> (RawResult, Option<String>, Option<String>) {
    let min_dur = val.as_f64().unwrap_or(0.0);
    let dur = media.duration_s.unwrap_or(0.0);
    let actual_str = format_dur(dur);
    let expected_str = format!("≥ {}", format_dur(min_dur));

    let pass = dur >= min_dur;
    (
        if pass {
            RawResult::Pass
        } else {
            RawResult::Fail
        },
        Some(actual_str),
        Some(expected_str),
    )
}

fn format_dur(seconds: f64) -> String {
    let total = seconds as u64;
    let mins = total / 60;
    let secs = total % 60;
    format!("{mins}:{secs:02}")
}
