use crate::types::{
    ExportSettings, Fit, MediaInfo, PlanMode, QualityMode, Strength, VideoCodecChoice,
};

#[allow(clippy::too_many_arguments)]
pub fn generate_bullets(
    mode: PlanMode,
    settings: &ExportSettings,
    media: &MediaInfo,
    platform_name: &str,
    target_dims: (u32, u32),
    deinterlace: bool,
    color_convert: bool,
    audio_copy: bool,
    audio_kbps: u32,
    nothing_to_change: bool,
    upscale: Option<&crate::types::Upscale>,
) -> Vec<String> {
    if nothing_to_change {
        return vec![format!(
            "Nothing to change — this file already fits {platform_name}"
        )];
    }

    let mut bullets = Vec::with_capacity(3);

    // Bullet 1: Primary action
    if mode == PlanMode::Remux {
        bullets.push("Remux — video and audio copied as is".into());
    } else if let Some(enh) = &settings.enhance {
        let str_label = match enh.strength {
            Strength::Low => "Low",
            Strength::Medium => "Medium",
            Strength::High => "High",
        };
        bullets.push(format!("Clean up on {str_label}"));
    } else {
        let codec_label = match settings.video_codec {
            VideoCodecChoice::H264 => "H.264",
            VideoCodecChoice::Hevc => "HEVC",
            VideoCodecChoice::Av1 => "AV1",
        };
        let quality_label = match settings.quality {
            QualityMode::Balanced => "balanced",
            QualityMode::High => "high",
            QualityMode::Small => "small-file",
            QualityMode::CustomCrf { crf } => &format!("CRF {crf}"),
            QualityMode::TargetSize { megabytes } => &format!("{megabytes} MB target"),
        };
        bullets.push(format!(
            "Re-encode to {codec_label}, {quality_label} quality"
        ));
    }

    // Bullet 2: Canvas, upscale, or secondary fix
    let video = media.video.as_ref();
    let src_dw = video.map(|v| v.display_width).unwrap_or(0);
    let src_dh = video.map(|v| v.display_height).unwrap_or(0);
    let shape_differs =
        (src_dw as f64 / src_dh as f64 - target_dims.0 as f64 / target_dims.1 as f64).abs() > 0.01;
    let dims_differ = (src_dw, src_dh) != target_dims;

    if mode != PlanMode::Remux && (shape_differs || dims_differ) && src_dw > 0 && src_dh > 0 {
        if let Some(u) = upscale {
            if shape_differs {
                let suffix = match settings.fit {
                    Fit::Fit => ", with bars",
                    Fit::Crop => ", cropped",
                    Fit::Blur => ", blurred background",
                };
                bullets.push(format!(
                    "Canvas {} × {}{suffix}",
                    target_dims.0, target_dims.1
                ));
            }
            bullets.push(format!(
                "Resized {}p → {}p (Lanczos) — no new detail",
                u.from_short, u.to_short
            ));
        } else {
            let suffix = if shape_differs {
                match settings.fit {
                    Fit::Fit => ", with bars",
                    Fit::Crop => ", cropped",
                    Fit::Blur => ", blurred background",
                }
            } else {
                ""
            };
            bullets.push(format!(
                "Canvas {} × {}{suffix}",
                target_dims.0, target_dims.1
            ));
        }
    } else if media.faststart == Some(false) {
        bullets.push("Fast start turned on".into());
    } else if deinterlace {
        bullets.push("Deinterlaced".into());
    } else if color_convert {
        bullets.push("Color converted to BT.709".into());
    }

    // Bullet 3: Quality / Audio / FPS
    if mode == PlanMode::Remux {
        bullets.push("Picture quality identical to the original".into());
    } else {
        let fps_str = video
            .and_then(|v| v.fps_nominal.as_ref().or(v.fps_avg.as_ref()))
            .map(|r| {
                let f = r.num as f64 / r.den as f64;
                if (f - f.round()).abs() < 0.005 {
                    format!("{:.0} fps", f.round())
                } else {
                    format!("{f:.2} fps")
                }
            })
            .unwrap_or_else(|| "fps".into());

        let fps_suffix = if settings.force_cfr {
            format!(", converted to constant {fps_str}")
        } else {
            format!(", {fps_str} kept")
        };

        if audio_copy || media.audio.is_empty() {
            bullets.push(format!("Audio copied{fps_suffix}"));
        } else {
            bullets.push(format!("Audio to AAC {audio_kbps} kb/s{fps_suffix}"));
        }
    }

    bullets.truncate(3);
    bullets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Action, Canvas, EncoderChoice, QualityMode, VideoCodecChoice};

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
            audio: crate::types::AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        }
    }

    #[test]
    fn a10_bullets_remux() {
        let s = dummy_settings();
        let m = MediaInfo::default();
        let bullets = generate_bullets(
            PlanMode::Remux,
            &s,
            &m,
            "YouTube",
            (1920, 1080),
            false,
            false,
            true,
            0,
            false,
            None,
        );
        assert_eq!(bullets[0], "Remux — video and audio copied as is");
        assert_eq!(bullets[1], "Picture quality identical to the original");
    }

    #[test]
    fn a10_bullets_nothing_to_change() {
        let s = dummy_settings();
        let m = MediaInfo::default();
        let bullets = generate_bullets(
            PlanMode::Remux,
            &s,
            &m,
            "YouTube",
            (1920, 1080),
            false,
            false,
            true,
            0,
            true,
            None,
        );
        assert_eq!(bullets.len(), 1);
        assert!(bullets[0].starts_with("Nothing to change"));
    }

    fn dummy_video(w: u32, h: u32) -> crate::types::VideoInfo {
        crate::types::VideoInfo {
            codec: "h264".into(),
            codec_label: "H.264".into(),
            profile: None,
            level: None,
            width: w,
            height: h,
            display_width: w,
            display_height: h,
            orientation: if w > h {
                crate::types::Orientation::Horizontal
            } else {
                crate::types::Orientation::Vertical
            },
            sar: None,
            dar_label: None,
            pix_fmt: None,
            bit_depth: None,
            bit_depth_inferred: false,
            fps_nominal: None,
            fps_avg: None,
            is_vfr: None,
            bitrate: None,
            bitrate_estimated: false,
            scan: crate::types::Scan::Progressive,
            color_range: None,
            color_primaries: None,
            color_transfer: None,
            color_space: None,
            dynamic_range: crate::types::DynamicRange::Sdr,
            rotation: 0,
        }
    }

    #[test]
    fn a10_bullets_upscale() {
        let s = dummy_settings();
        let m = MediaInfo {
            video: Some(dummy_video(720, 1280)),
            ..Default::default()
        };
        let up = crate::types::Upscale {
            from_short: 720,
            to_short: 1080,
        };
        let bullets = generate_bullets(
            PlanMode::Encode,
            &s,
            &m,
            "TikTok",
            (1080, 1920),
            false,
            false,
            true,
            0,
            false,
            Some(&up),
        );
        assert!(bullets
            .iter()
            .any(|b| b == "Resized 720p → 1080p (Lanczos) — no new detail"));
    }
}
