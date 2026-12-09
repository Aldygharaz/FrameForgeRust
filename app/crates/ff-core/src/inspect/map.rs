use crate::{
    error::{AppError, ErrorCode},
    inspect::raw::{Probe, RawStream},
    types::{
        AudioInfo, DynamicRange, MediaInfo, Orientation, OtherStream, Rational, Scan, VideoInfo,
    },
};

// ---------------- ALGORITHMS A1–A8 ----------------

pub fn parse_rational(s: &str) -> Option<Rational> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "0/0" || trimmed == "0:0" || trimmed == "N/A" {
        return None;
    }
    let parts = if let Some(p) = trimmed.split_once('/') {
        Some(p)
    } else {
        trimmed.split_once(':')
    };

    if let Some((num_s, den_s)) = parts {
        let num = num_s.trim().parse::<i64>().ok()?;
        let den = den_s.trim().parse::<i64>().ok()?;
        if den == 0 {
            None
        } else {
            Some(Rational::new(num, den))
        }
    } else if let Ok(val) = trimmed.parse::<i64>() {
        Some(Rational::new(val, 1))
    } else {
        None
    }
}

pub fn fps_label(r: &Rational) -> String {
    let f = r.as_f64();
    if (f - f.round()).abs() < 0.005 {
        format!("{} fps", f.round() as i64)
    } else {
        format!("{:.2} fps", f)
    }
}

pub fn normalize_rotation(raw: f64) -> u16 {
    let r = ((raw as i64 % 360) + 360) % 360;
    if r.abs() <= 45 || (r - 360).abs() <= 45 {
        0
    } else if (r - 90).abs() <= 45 {
        90
    } else if (r - 180).abs() <= 45 {
        180
    } else {
        270
    }
}

pub fn calculate_display_size(
    stored_width: u32,
    stored_height: u32,
    sar: Option<&Rational>,
    rotation: u16,
) -> (u32, u32) {
    let mut w = stored_width as f64;
    let h = stored_height as f64;

    if let Some(s) = sar {
        if s.num != s.den && s.den != 0 {
            w = (w * s.num as f64 / s.den as f64 / 2.0).round() * 2.0;
        }
    }

    let (mut dw, mut dh) = (w as u32, h as u32);
    if rotation == 90 || rotation == 270 {
        std::mem::swap(&mut dw, &mut dh);
    }
    (dw, dh)
}

pub fn aspect_label(dw: u32, dh: u32) -> String {
    if dh == 0 {
        return "Unknown".to_string();
    }
    let r = dw as f64 / dh as f64;
    const TOL: f64 = 0.01;

    const KNOWN: &[(f64, f64, &str)] = &[
        (16.0, 9.0, "16:9"),
        (9.0, 16.0, "9:16"),
        (1.0, 1.0, "1:1"),
        (4.0, 5.0, "4:5"),
        (5.0, 4.0, "5:4"),
        (4.0, 3.0, "4:3"),
        (3.0, 4.0, "3:4"),
        (3.0, 2.0, "3:2"),
        (2.0, 3.0, "2:3"),
        (21.0, 9.0, "21:9"),
        (1.91, 1.0, "1.91:1"),
        (2.39, 1.0, "2.39:1"),
        (1.85, 1.0, "1.85:1"),
    ];

    for &(a, b, label) in KNOWN {
        let target = a / b;
        if ((r - target) / target).abs() <= TOL {
            return label.to_string();
        }
    }

    fn gcd(mut a: u32, mut b: u32) -> u32 {
        while b != 0 {
            let t = b;
            b = a % b;
            a = t;
        }
        if a == 0 {
            1
        } else {
            a
        }
    }

    let g = gcd(dw, dh);
    let (x, y) = (dw / g, dh / g);
    if x <= 50 && y <= 50 {
        return format!("{x}:{y}");
    }

    if r >= 1.0 {
        format!("{r:.2}:1")
    } else {
        format!("1:{:.2}", 1.0 / r)
    }
}

pub fn orientation(dw: u32, dh: u32) -> Orientation {
    if dh == 0 {
        return Orientation::Square;
    }
    let r = dw as f64 / dh as f64;
    if r > 1.02 {
        Orientation::Horizontal
    } else if r < 0.98 {
        Orientation::Vertical
    } else {
        Orientation::Square
    }
}

pub fn is_vfr(nominal: Option<&Rational>, avg: Option<&Rational>) -> Option<bool> {
    match (nominal, avg) {
        (Some(n), Some(a)) => {
            let nf = n.as_f64();
            let af = a.as_f64();
            if nf <= 0.0 || af <= 0.0 {
                None
            } else {
                Some(((nf - af) / nf).abs() > 0.005)
            }
        }
        _ => None,
    }
}

pub fn bit_depth(raw_sample: Option<&str>, pix_fmt: Option<&str>) -> (Option<u8>, bool) {
    if let Some(s) = raw_sample {
        if let Ok(n) = s.parse::<u8>() {
            if [8, 10, 12, 16].contains(&n) {
                return (Some(n), false);
            }
        }
    }
    if let Some(pf) = pix_fmt {
        if pf.contains("p10") || pf.ends_with("10le") || pf.ends_with("10be") {
            (Some(10), true)
        } else if pf.contains("p12") {
            (Some(12), true)
        } else {
            (Some(8), true)
        }
    } else {
        (None, false)
    }
}

pub fn codec_label(codec_name: &str) -> String {
    let lower = codec_name.to_lowercase();
    match lower.as_str() {
        "h264" => "H.264".to_string(),
        "hevc" => "HEVC".to_string(),
        "av1" => "AV1".to_string(),
        "vp9" => "VP9".to_string(),
        "vp8" => "VP8".to_string(),
        "prores" => "ProRes".to_string(),
        "mpeg4" => "MPEG-4".to_string(),
        "mpeg2video" => "MPEG-2".to_string(),
        "aac" => "AAC".to_string(),
        "opus" => "Opus".to_string(),
        "mp3" => "MP3".to_string(),
        "ac3" => "AC-3".to_string(),
        "eac3" => "E-AC-3".to_string(),
        _ if lower.starts_with("pcm_") => "PCM".to_string(),
        _ => codec_name.to_uppercase(),
    }
}

pub fn dynamic_range(transfer: Option<&str>, primaries: Option<&str>) -> DynamicRange {
    match transfer {
        Some("smpte2084") => DynamicRange::Hdr10,
        Some("arib-std-b67") => DynamicRange::Hlg,
        Some("bt709") | Some("bt470bg") | Some("smpte170m") | Some("iec61966-2-1") => {
            DynamicRange::Sdr
        }
        Some(_) => DynamicRange::Sdr,
        None => {
            if primaries == Some("bt2020") {
                DynamicRange::Unknown
            } else {
                DynamicRange::Sdr
            }
        }
    }
}

pub fn scan(field_order: Option<&str>) -> Scan {
    match field_order {
        Some("progressive") => Scan::Progressive,
        Some("tt") | Some("tb") => Scan::InterlacedTff,
        Some("bb") | Some("bt") => Scan::InterlacedBff,
        _ => Scan::Unknown,
    }
}

// ---------------- PROBE MAPPING ----------------

pub fn map_probe(
    probe: Probe,
    size_bytes: u64,
    faststart: Option<bool>,
    file_ext: Option<&str>,
) -> Result<MediaInfo, AppError> {
    let format = probe.format.ok_or_else(|| {
        AppError::new(
            ErrorCode::NotAVideo,
            "This file isn't a video.",
            Some("No format found in ffprobe output.".to_string()),
        )
    })?;

    // Filter out attached picture streams (cover art)
    let video_streams: Vec<&RawStream> = probe
        .streams
        .iter()
        .filter(|s| {
            let is_video = s.codec_type.as_deref() == Some("video");
            let is_attached_pic = s.disposition.get("attached_pic").copied() == Some(1);
            is_video && !is_attached_pic
        })
        .collect();

    if video_streams.is_empty() {
        return Err(AppError::new(
            ErrorCode::NotAVideo,
            "This file isn't a video.",
            Some("No video stream found.".to_string()),
        ));
    }

    let raw_v = video_streams[0];
    let width = raw_v.width.unwrap_or(0);
    let height = raw_v.height.unwrap_or(0);

    let sar = raw_v
        .sample_aspect_ratio
        .as_deref()
        .and_then(parse_rational);

    // Rotation from side data or tags
    let mut rot_val = 0.0;
    for side in &raw_v.side_data_list {
        if side.get("side_data_type").and_then(|v| v.as_str()) == Some("Display Matrix") {
            if let Some(r) = side.get("rotation").and_then(|v| v.as_f64()) {
                rot_val = r;
                break;
            }
        }
    }
    if rot_val == 0.0 {
        if let Some(tag_rot) = raw_v.tags.get("rotate").and_then(|s| s.parse::<f64>().ok()) {
            rot_val = tag_rot;
        }
    }
    let rotation = normalize_rotation(rot_val);

    let (display_width, display_height) =
        calculate_display_size(width, height, sar.as_ref(), rotation);
    let orient = orientation(display_width, display_height);
    let dar_label = Some(aspect_label(display_width, display_height));

    let fps_nominal = raw_v.r_frame_rate.as_deref().and_then(parse_rational);
    let fps_avg = raw_v.avg_frame_rate.as_deref().and_then(parse_rational);
    let vfr = is_vfr(fps_nominal.as_ref(), fps_avg.as_ref());

    let (bit_depth_val, bit_depth_inferred) = bit_depth(
        raw_v.bits_per_raw_sample.as_deref(),
        raw_v.pix_fmt.as_deref(),
    );

    // Audio streams
    let mut audio_streams = Vec::new();
    let mut total_audio_bitrate: u64 = 0;
    let mut has_audio_bitrates = true;

    for s in probe
        .streams
        .iter()
        .filter(|s| s.codec_type.as_deref() == Some("audio"))
    {
        let abr = s.bit_rate.as_deref().and_then(|v| v.parse::<u64>().ok());
        if let Some(b) = abr {
            total_audio_bitrate = total_audio_bitrate.saturating_add(b);
        } else {
            has_audio_bitrates = false;
        }

        let codec = s
            .codec_name
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        let a_info = AudioInfo {
            index: s.index,
            codec_label: codec_label(&codec),
            codec,
            profile: s.profile.clone(),
            sample_rate: s.sample_rate.as_deref().and_then(|v| v.parse::<u32>().ok()),
            channels: s.channels,
            channel_layout: s.channel_layout.clone(),
            bitrate: abr,
            duration_s: s.duration.as_deref().and_then(|v| v.parse::<f64>().ok()),
            language: s.tags.get("language").cloned(),
        };
        audio_streams.push(a_info);
    }

    // Other streams (subtitles, data)
    let other_streams: Vec<OtherStream> = probe
        .streams
        .iter()
        .filter(|s| {
            let t = s.codec_type.as_deref().unwrap_or("");
            t != "video" && t != "audio"
        })
        .map(|s| OtherStream {
            index: s.index,
            kind: s.codec_type.clone().unwrap_or_else(|| "other".to_string()),
            codec: s.codec_name.clone(),
        })
        .collect();

    // Video bitrate with fallback
    let format_bitrate = format
        .bit_rate
        .as_deref()
        .and_then(|v| v.parse::<u64>().ok());
    let mut video_bitrate = raw_v
        .bit_rate
        .as_deref()
        .and_then(|v| v.parse::<u64>().ok());
    let mut bitrate_estimated = false;

    if video_bitrate.is_none() {
        if let Some(fbr) = format_bitrate {
            if has_audio_bitrates || !audio_streams.is_empty() {
                if fbr > total_audio_bitrate {
                    video_bitrate = Some(fbr - total_audio_bitrate);
                    bitrate_estimated = true;
                }
            } else {
                video_bitrate = Some(fbr);
                bitrate_estimated = true;
            }
        }
    }

    // Level formatting
    let level_str = raw_v.level.map(|lvl| {
        let codec = raw_v.codec_name.as_deref().unwrap_or("");
        if codec == "h264" {
            format!("{:.1}", lvl as f64 / 10.0)
        } else if codec == "hevc" {
            format!("{:.1}", lvl as f64 / 30.0)
        } else {
            lvl.to_string()
        }
    });

    let v_codec = raw_v
        .codec_name
        .clone()
        .unwrap_or_else(|| "unknown".to_string());
    let video_info = VideoInfo {
        codec_label: codec_label(&v_codec),
        codec: v_codec,
        profile: raw_v.profile.clone(),
        level: level_str,
        width,
        height,
        display_width,
        display_height,
        orientation: orient,
        sar,
        dar_label,
        pix_fmt: raw_v.pix_fmt.clone(),
        bit_depth: bit_depth_val,
        bit_depth_inferred,
        fps_nominal,
        fps_avg,
        is_vfr: vfr,
        bitrate: video_bitrate,
        bitrate_estimated,
        scan: scan(raw_v.field_order.as_deref()),
        color_range: raw_v.color_range.clone(),
        color_primaries: raw_v.color_primaries.clone(),
        color_transfer: raw_v.color_transfer.clone(),
        color_space: raw_v.color_space.clone(),
        dynamic_range: dynamic_range(
            raw_v.color_transfer.as_deref(),
            raw_v.color_primaries.as_deref(),
        ),
        rotation,
    };

    // Container labeling
    let raw_fmt_name = format.format_name.as_deref().unwrap_or("");
    let container_label = if raw_fmt_name.contains("mov,mp4")
        || raw_fmt_name.contains("mp4")
        || raw_fmt_name.contains("mov")
    {
        let major_brand = format.tags.get("major_brand").map(|s| s.trim());
        match major_brand {
            Some("qt  ") => Some("MOV (qt)".to_string()),
            Some(brand) if !brand.is_empty() => Some(format!("MP4 ({brand})")),
            _ => {
                if file_ext == Some("mov") {
                    Some("MOV".to_string())
                } else {
                    Some("MP4".to_string())
                }
            }
        }
    } else if raw_fmt_name.contains("matroska,webm") || raw_fmt_name.contains("matroska") {
        if file_ext == Some("webm") {
            Some("WebM".to_string())
        } else {
            Some("MKV".to_string())
        }
    } else if raw_fmt_name.contains("avi") {
        Some("AVI".to_string())
    } else {
        Some(raw_fmt_name.to_uppercase())
    };

    let duration_s = format
        .duration
        .as_deref()
        .and_then(|v| v.parse::<f64>().ok())
        .or_else(|| {
            raw_v
                .duration
                .as_deref()
                .and_then(|v| v.parse::<f64>().ok())
        });

    Ok(MediaInfo {
        container: format.format_name,
        container_label,
        duration_s,
        size_bytes,
        overall_bitrate: format_bitrate,
        faststart,
        video_stream_count: video_streams.len() as u32,
        video: Some(video_info),
        audio: audio_streams,
        other_streams,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a1_rational_parse() {
        assert_eq!(
            parse_rational("30000/1001"),
            Some(Rational::new(30000, 1001))
        );
        assert_eq!(parse_rational("0/0"), None);
        assert_eq!(parse_rational(""), None);
        assert_eq!(parse_rational("N/A"), None);
        assert_eq!(parse_rational("25"), Some(Rational::new(25, 1)));
    }

    #[test]
    fn a1_fps_format() {
        assert_eq!(fps_label(&Rational::new(25, 1)), "25 fps");
        assert_eq!(fps_label(&Rational::new(30, 1)), "30 fps");
        assert_eq!(fps_label(&Rational::new(30000, 1001)), "29.97 fps");
        assert_eq!(fps_label(&Rational::new(24000, 1001)), "23.98 fps");
    }

    #[test]
    fn a2_display_size_sar() {
        // anamorphic 720x480 with SAR 32:27 -> 854x480
        let sar = Rational::new(32, 27);
        let (dw, dh) = calculate_display_size(720, 480, Some(&sar), 0);
        assert_eq!((dw, dh), (854, 480));
    }

    #[test]
    fn a2_display_size_rotation() {
        assert_eq!(normalize_rotation(-90.0), 270);
        assert_eq!(normalize_rotation(270.0), 270);
        assert_eq!(normalize_rotation(90.0), 90);
        assert_eq!(normalize_rotation(180.0), 180);
        assert_eq!(normalize_rotation(0.0), 0);

        // 1920x1080 with rotation 90 -> 1080x1920
        let (dw, dh) = calculate_display_size(1920, 1080, None, 90);
        assert_eq!((dw, dh), (1080, 1920));

        // 1920x1080 with rotation 270 -> 1080x1920
        let (dw, dh) = calculate_display_size(1920, 1080, None, 270);
        assert_eq!((dw, dh), (1080, 1920));
    }

    #[test]
    fn a3_aspect_known() {
        assert_eq!(aspect_label(1080, 1920), "9:16");
        assert_eq!(aspect_label(1920, 1088), "16:9");
        assert_eq!(aspect_label(1080, 1350), "4:5");
        assert_eq!(aspect_label(1998, 1080), "1.85:1");
        assert_eq!(aspect_label(1000, 1001), "1:1");
    }

    #[test]
    fn a3_aspect_fallback() {
        // Ratio that simplifies under <= 50
        assert_eq!(aspect_label(640, 360), "16:9");
        assert_eq!(aspect_label(720, 576), "5:4");
    }

    #[test]
    fn a4_orientation() {
        assert_eq!(orientation(1920, 1080), Orientation::Horizontal);
        assert_eq!(orientation(1080, 1920), Orientation::Vertical);
        assert_eq!(orientation(1000, 1000), Orientation::Square);
    }

    #[test]
    fn a5_vfr() {
        let nominal = Rational::new(30, 1);
        let avg_cfr = Rational::new(30, 1);
        assert_eq!(is_vfr(Some(&nominal), Some(&avg_cfr)), Some(false));

        let avg_vfr = Rational::new(28, 1); // > 0.5% diff
        assert_eq!(is_vfr(Some(&nominal), Some(&avg_vfr)), Some(true));

        assert_eq!(is_vfr(None, Some(&avg_cfr)), None);
    }

    #[test]
    fn a6_bit_depth() {
        assert_eq!(
            bit_depth(Some("10"), Some("yuv420p10le")),
            (Some(10), false)
        );
        assert_eq!(bit_depth(None, Some("yuv420p10le")), (Some(10), true));
        assert_eq!(bit_depth(None, Some("yuv420p")), (Some(8), true));
        assert_eq!(bit_depth(None, None), (None, false));
    }

    #[test]
    fn a7_codec_label() {
        assert_eq!(codec_label("h264"), "H.264");
        assert_eq!(codec_label("hevc"), "HEVC");
        assert_eq!(codec_label("av1"), "AV1");
        assert_eq!(codec_label("vp9"), "VP9");
        assert_eq!(codec_label("prores"), "ProRes");
        assert_eq!(codec_label("aac"), "AAC");
        assert_eq!(codec_label("pcm_s16le"), "PCM");
    }

    #[test]
    fn a8_dynamic_range() {
        assert_eq!(dynamic_range(Some("smpte2084"), None), DynamicRange::Hdr10);
        assert_eq!(dynamic_range(Some("arib-std-b67"), None), DynamicRange::Hlg);
        assert_eq!(dynamic_range(Some("bt709"), None), DynamicRange::Sdr);
        assert_eq!(dynamic_range(None, Some("bt2020")), DynamicRange::Unknown);
        assert_eq!(dynamic_range(None, None), DynamicRange::Sdr);
    }

    #[test]
    fn a8_scan() {
        assert_eq!(scan(Some("progressive")), Scan::Progressive);
        assert_eq!(scan(Some("tt")), Scan::InterlacedTff);
        assert_eq!(scan(Some("bb")), Scan::InterlacedBff);
        assert_eq!(scan(None), Scan::Unknown);
    }

    #[test]
    fn map_skips_cover_art() {
        let mut streams = Vec::new();
        // Stream 0: attached pic (album cover)
        let mut disp = std::collections::HashMap::new();
        disp.insert("attached_pic".to_string(), 1);
        streams.push(RawStream {
            index: 0,
            codec_type: Some("video".to_string()),
            codec_name: Some("mjpeg".to_string()),
            profile: None,
            level: None,
            width: Some(500),
            height: Some(500),
            sample_aspect_ratio: None,
            display_aspect_ratio: None,
            pix_fmt: Some("yuvj420p".to_string()),
            bits_per_raw_sample: None,
            r_frame_rate: None,
            avg_frame_rate: None,
            bit_rate: None,
            field_order: None,
            color_range: None,
            color_space: None,
            color_transfer: None,
            color_primaries: None,
            sample_rate: None,
            channels: None,
            channel_layout: None,
            duration: None,
            tags: Default::default(),
            disposition: disp,
            side_data_list: Vec::new(),
        });
        // Stream 1: audio
        streams.push(RawStream {
            index: 1,
            codec_type: Some("audio".to_string()),
            codec_name: Some("mp3".to_string()),
            profile: None,
            level: None,
            width: None,
            height: None,
            sample_aspect_ratio: None,
            display_aspect_ratio: None,
            pix_fmt: None,
            bits_per_raw_sample: None,
            r_frame_rate: None,
            avg_frame_rate: None,
            bit_rate: Some("192000".to_string()),
            field_order: None,
            color_range: None,
            color_space: None,
            color_transfer: None,
            color_primaries: None,
            sample_rate: Some("44100".to_string()),
            channels: Some(2),
            channel_layout: Some("stereo".to_string()),
            duration: Some("180.0".to_string()),
            tags: Default::default(),
            disposition: Default::default(),
            side_data_list: Vec::new(),
        });

        let probe = Probe {
            format: Some(crate::inspect::raw::RawFormat {
                format_name: Some("mp3".to_string()),
                format_long_name: None,
                duration: Some("180.0".to_string()),
                size: Some("4000000".to_string()),
                bit_rate: Some("192000".to_string()),
                tags: Default::default(),
            }),
            streams,
        };

        // Because cover art was skipped and there is no other video stream, it should error as NotAVideo!
        let res = map_probe(probe, 4000000, None, Some("mp3"));
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().code, ErrorCode::NotAVideo);
    }

    #[test]
    fn map_no_video_is_not_a_video() {
        let probe = Probe {
            format: Some(crate::inspect::raw::RawFormat {
                format_name: Some("mp3".to_string()),
                format_long_name: None,
                duration: Some("10.0".to_string()),
                size: Some("1000".to_string()),
                bit_rate: None,
                tags: Default::default(),
            }),
            streams: Vec::new(),
        };
        let res = map_probe(probe, 1000, None, Some("mp3"));
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().code, ErrorCode::NotAVideo);
    }

    #[test]
    fn map_bitrate_fallback_estimated() {
        let streams = vec![
            // Video stream with NO bit_rate
            RawStream {
                index: 0,
                codec_type: Some("video".to_string()),
                codec_name: Some("h264".to_string()),
                profile: Some("High".to_string()),
                level: Some(40),
                width: Some(1920),
                height: Some(1080),
                sample_aspect_ratio: None,
                display_aspect_ratio: None,
                pix_fmt: Some("yuv420p".to_string()),
                bits_per_raw_sample: Some("8".to_string()),
                r_frame_rate: Some("30/1".to_string()),
                avg_frame_rate: Some("30/1".to_string()),
                bit_rate: None, // Missing
                field_order: Some("progressive".to_string()),
                color_range: None,
                color_space: None,
                color_transfer: None,
                color_primaries: None,
                sample_rate: None,
                channels: None,
                channel_layout: None,
                duration: Some("10.0".to_string()),
                tags: Default::default(),
                disposition: Default::default(),
                side_data_list: Vec::new(),
            },
            // Audio stream with 128k bit_rate
            RawStream {
                index: 1,
                codec_type: Some("audio".to_string()),
                codec_name: Some("aac".to_string()),
                profile: None,
                level: None,
                width: None,
                height: None,
                sample_aspect_ratio: None,
                display_aspect_ratio: None,
                pix_fmt: None,
                bits_per_raw_sample: None,
                r_frame_rate: None,
                avg_frame_rate: None,
                bit_rate: Some("128000".to_string()),
                field_order: None,
                color_range: None,
                color_space: None,
                color_transfer: None,
                color_primaries: None,
                sample_rate: Some("48000".to_string()),
                channels: Some(2),
                channel_layout: Some("stereo".to_string()),
                duration: Some("10.0".to_string()),
                tags: Default::default(),
                disposition: Default::default(),
                side_data_list: Vec::new(),
            },
        ];

        let probe = Probe {
            format: Some(crate::inspect::raw::RawFormat {
                format_name: Some("matroska,webm".to_string()),
                format_long_name: None,
                duration: Some("10.0".to_string()),
                size: Some("1000000".to_string()),
                bit_rate: Some("1000000".to_string()), // 1 Mbps format bitrate
                tags: Default::default(),
            }),
            streams,
        };

        let media = map_probe(probe, 1000000, None, Some("mkv")).unwrap();
        let video = media.video.unwrap();
        assert_eq!(video.bitrate, Some(1000000 - 128000));
        assert!(video.bitrate_estimated);
    }
}
