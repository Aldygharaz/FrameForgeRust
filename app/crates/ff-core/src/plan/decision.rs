use crate::profiles::ProfileFile;
use crate::types::{Action, AudioChoice, DynamicRange, ExportSettings, MediaInfo, PlanMode, Scan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub video_copy: bool,
    pub audio_copy: bool,
    pub mode: PlanMode,
    pub deinterlace_effective: bool,
    pub color_convert_needed: bool,
    pub needs_filters: bool,
    pub nothing_to_change: bool,
    pub audio_bitrate_kbps: u32,
    pub audio_sample_rate: Option<u32>,
}

pub fn decide_stream_actions(
    media: &MediaInfo,
    profile: &ProfileFile,
    settings: &ExportSettings,
    target_dims: (u32, u32),
) -> Decision {
    let video = media.video.as_ref();
    let dw = video.map(|v| v.display_width).unwrap_or(0);
    let dh = video.map(|v| v.display_height).unwrap_or(0);
    let scan = video.map(|v| v.scan).unwrap_or(Scan::Progressive);

    let is_interlaced = matches!(scan, Scan::InterlacedTff | Scan::InterlacedBff);
    let deinterlace_effective = settings.deinterlace.unwrap_or(is_interlaced);

    let sar_non_square = video
        .and_then(|v| v.sar.as_ref())
        .map(|s| s.num != s.den)
        .unwrap_or(false);

    let target_differs = (dw, dh) != target_dims;

    let is_hdr = video
        .map(|v| v.dynamic_range == DynamicRange::Hdr10 || v.dynamic_range == DynamicRange::Hlg)
        .unwrap_or(false);

    let is_sd_to_hd = dh <= 576 && target_dims.1 >= 720;
    let is_full_range = video
        .and_then(|v| v.color_range.as_deref())
        .map(|r| r == "pc")
        .unwrap_or(false);

    let color_convert_needed = is_hdr || is_sd_to_hd || is_full_range;
    let rotation = video.map(|v| v.rotation).unwrap_or(0);
    let rotation_needs_reencode = rotation != 0 && settings.canvas != crate::types::Canvas::Keep;

    let needs_filters = settings.enhance.is_some()
        || deinterlace_effective
        || sar_non_square
        || target_differs
        || color_convert_needed
        || rotation_needs_reencode;

    // Check codec compatibility
    let src_codec = video.map(|v| v.codec.to_lowercase()).unwrap_or_default();
    let codec_ok = if let Some(rule) = profile.rules.get("video_codecs") {
        if let Some(arr) = rule.value.as_array() {
            let allowed: Vec<String> = arr
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                .collect();
            allowed.iter().any(|c| {
                *c == src_codec
                    || (*c == "h264" && src_codec.contains("264"))
                    || (*c == "hevc" && (src_codec.contains("265") || src_codec == "hevc"))
            })
        } else {
            true
        }
    } else {
        true
    };

    // Pixel format rule
    let pix_ok = if let Some(rule) = profile.rules.get("pixel_format") {
        if let Some(arr) = rule.value.as_array() {
            let src_pix = video.and_then(|v| v.pix_fmt.as_deref()).unwrap_or("");
            arr.iter().any(|x| x.as_str() == Some(src_pix))
        } else {
            true
        }
    } else {
        true
    };

    // CFR rule
    let is_vfr = video.and_then(|v| v.is_vfr).unwrap_or(false);
    let cfr_required = profile
        .rules
        .get("cfr_required")
        .and_then(|r| r.value.as_bool())
        .unwrap_or(false);
    let cfr_ok = !settings.force_cfr && !(cfr_required && is_vfr);

    let video_copy = !needs_filters && codec_ok && pix_ok && cfr_ok;

    // Audio decision
    let has_audio = !media.audio.is_empty();
    let (audio_copy, audio_bitrate_kbps, audio_sample_rate) = if !has_audio {
        (true, 0, None)
    } else {
        match &settings.audio {
            AudioChoice::Copy => (true, 0, None),
            AudioChoice::Aac { kbps, sample_rate } => (false, *kbps, *sample_rate),
            AudioChoice::Auto => {
                let first_a = &media.audio[0];
                let a_codec = first_a.codec.to_lowercase();
                let codec_allowed = if let Some(rule) = profile.rules.get("audio_codecs") {
                    if let Some(arr) = rule.value.as_array() {
                        arr.iter().any(|x| {
                            x.as_str()
                                .map(|s| s.to_lowercase() == a_codec)
                                .unwrap_or(false)
                        })
                    } else {
                        true
                    }
                } else {
                    true
                };

                let ch = first_a.channels.unwrap_or(2);
                let channels_allowed = if let Some(rule) = profile.rules.get("audio_channels") {
                    if let Some(arr) = rule.value.as_array() {
                        arr.iter().any(|x| x.as_u64() == Some(ch as u64))
                    } else {
                        true
                    }
                } else {
                    true
                };

                let sr = first_a.sample_rate.unwrap_or(48000);
                let sr_allowed = if let Some(rule) = profile.rules.get("audio_sample_rate") {
                    if let Some(arr) = rule.value.as_array() {
                        arr.iter().any(|x| x.as_u64() == Some(sr as u64))
                    } else {
                        true
                    }
                } else {
                    true
                };

                if codec_allowed && channels_allowed && sr_allowed {
                    (true, 0, None)
                } else {
                    let default_kbps = if ch == 1 { 128 } else { 192 };
                    let target_sr = profile.encoder_hints.audio_sample_rate;
                    (false, default_kbps, target_sr)
                }
            }
        }
    };

    let mode = if video_copy && audio_copy {
        PlanMode::Remux
    } else if video_copy || audio_copy {
        PlanMode::Mixed
    } else {
        PlanMode::Encode
    };

    let container_is_mp4 = media
        .container
        .as_deref()
        .map(|c| c.contains("mp4") || c.contains("mov"))
        .unwrap_or(false);
    let faststart_ok = media.faststart != Some(false);

    let nothing_to_change = mode == PlanMode::Remux
        && faststart_ok
        && container_is_mp4
        && settings.action == Action::Optimize;

    Decision {
        video_copy,
        audio_copy,
        mode,
        deinterlace_effective,
        color_convert_needed,
        needs_filters,
        nothing_to_change,
        audio_bitrate_kbps,
        audio_sample_rate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ProfileRegistry;
    use crate::types::{Canvas, EncoderChoice, Fit, QualityMode, VideoCodecChoice, VideoInfo};

    fn dummy_settings() -> ExportSettings {
        ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        }
    }

    #[test]
    fn a10_copy_decision_remux_when_matching() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        let media = MediaInfo {
            container: Some("mp4".into()),
            faststart: Some(true),
            video: Some(VideoInfo {
                codec: "h264".into(),
                codec_label: "H.264".into(),
                profile: Some("High".into()),
                level: None,
                width: 1920,
                height: 1080,
                display_width: 1920,
                display_height: 1080,
                orientation: crate::types::Orientation::Horizontal,
                sar: None,
                dar_label: None,
                pix_fmt: Some("yuv420p".into()),
                bit_depth: Some(8),
                bit_depth_inferred: false,
                fps_nominal: None,
                fps_avg: None,
                is_vfr: Some(false),
                bitrate: None,
                bitrate_estimated: false,
                scan: Scan::Progressive,
                color_range: None,
                color_primaries: None,
                color_transfer: None,
                color_space: None,
                dynamic_range: DynamicRange::Sdr,
                rotation: 0,
            }),
            ..Default::default()
        };

        let s = dummy_settings();
        let d = decide_stream_actions(&media, yt, &s, (1920, 1080));
        assert!(d.video_copy);
        assert_eq!(d.mode, PlanMode::Remux);
        assert!(d.nothing_to_change);
    }

    #[test]
    fn a10_copy_decision_reencode_when_sar_anamorphic() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        let media = MediaInfo {
            video: Some(VideoInfo {
                codec: "h264".into(),
                codec_label: "H.264".into(),
                profile: Some("High".into()),
                level: None,
                width: 720,
                height: 480,
                display_width: 854,
                display_height: 480,
                orientation: crate::types::Orientation::Horizontal,
                sar: Some(crate::types::Rational { num: 32, den: 27 }),
                dar_label: None,
                pix_fmt: Some("yuv420p".into()),
                bit_depth: Some(8),
                bit_depth_inferred: false,
                fps_nominal: None,
                fps_avg: None,
                is_vfr: Some(false),
                bitrate: None,
                bitrate_estimated: false,
                scan: Scan::Progressive,
                color_range: None,
                color_primaries: None,
                color_transfer: None,
                color_space: None,
                dynamic_range: DynamicRange::Sdr,
                rotation: 0,
            }),
            ..Default::default()
        };

        let s = dummy_settings();
        let d = decide_stream_actions(&media, yt, &s, (854, 480));
        assert!(!d.video_copy); // sar != 1:1 requires filter chain setsar=1
        assert_ne!(d.mode, PlanMode::Remux);
    }
}
