use super::decision::Decision;
use super::filters::FilterGraph;
use crate::profiles::ProfileFile;
use crate::types::{
    DynamicRange, EncoderChoice, ExportSettings, MediaInfo, PlanMode, QualityMode, VideoCodecChoice,
};
use std::path::Path;

#[allow(clippy::too_many_arguments)]
pub fn build_ffmpeg_args(
    input_path: &Path,
    output_part_path: &Path,
    media: &MediaInfo,
    profile: &ProfileFile,
    settings: &ExportSettings,
    decision: &Decision,
    filter_graph: &FilterGraph,
    temp_pass_dir: Option<&Path>,
    thread_limit: u16,
) -> Vec<Vec<String>> {
    let input_str = input_path.to_string_lossy().to_string();
    let output_str = output_part_path.to_string_lossy().to_string();
    let filter_graph = &tag_bt709(media, filter_graph);

    match decision.mode {
        PlanMode::Remux => {
            let pass = vec![
                "-hide_banner".into(),
                "-nostdin".into(),
                "-loglevel".into(),
                "error".into(),
                "-progress".into(),
                "pipe:1".into(),
                "-nostats".into(),
                "-y".into(),
                "-i".into(),
                input_str,
                "-map".into(),
                "0:v:0".into(),
                "-map".into(),
                "0:a:0?".into(),
                "-c".into(),
                "copy".into(),
                "-map_metadata".into(),
                "0".into(),
                "-movflags".into(),
                "+faststart".into(),
                "-f".into(),
                "mp4".into(),
                output_str,
            ];
            vec![pass]
        }
        PlanMode::Mixed if decision.video_copy => {
            let mut pass = vec![
                "-hide_banner".into(),
                "-nostdin".into(),
                "-loglevel".into(),
                "error".into(),
                "-progress".into(),
                "pipe:1".into(),
                "-nostats".into(),
                "-y".into(),
                "-i".into(),
                input_str,
                "-map".into(),
                "0:v:0".into(),
                "-map".into(),
                "0:a:0?".into(),
                "-c:v".into(),
                "copy".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                format!("{}k", decision.audio_bitrate_kbps),
            ];
            if let Some(ar) = decision.audio_sample_rate {
                pass.push("-ar".into());
                pass.push(ar.to_string());
            }
            pass.extend([
                "-map_metadata".into(),
                "0".into(),
                "-movflags".into(),
                "+faststart".into(),
                "-f".into(),
                "mp4".into(),
                output_str,
            ]);
            vec![pass]
        }
        PlanMode::Mixed | PlanMode::Encode => {
            // Check if 2-pass target size is chosen
            if let QualityMode::TargetSize { megabytes } = settings.quality {
                if let Some(tmp_dir) = temp_pass_dir {
                    return build_two_pass_args(
                        &input_str,
                        &output_str,
                        tmp_dir,
                        megabytes,
                        media,
                        settings,
                        decision,
                        filter_graph,
                        thread_limit,
                    );
                }
            }

            // Standard single pass encode
            let mut pass = vec![
                "-hide_banner".into(),
                "-nostdin".into(),
                "-loglevel".into(),
                "error".into(),
                "-progress".into(),
                "pipe:1".into(),
                "-nostats".into(),
                "-y".into(),
                "-i".into(),
                input_str,
            ];

            // Filter mapping
            match filter_graph {
                FilterGraph::Vf(vf) => {
                    pass.push("-map".into());
                    pass.push("0:v:0".into());
                    pass.push("-map".into());
                    pass.push("0:a:0?".into());
                    pass.push("-vf".into());
                    pass.push(vf.clone());
                }
                FilterGraph::None => {
                    pass.push("-map".into());
                    pass.push("0:v:0".into());
                    pass.push("-map".into());
                    pass.push("0:a:0?".into());
                }
            }

            pass.push("-map_metadata".into());
            pass.push("0".into());
            pass.push("-map_chapters".into());
            pass.push("-1".into());

            // Encoder choice and settings
            append_encoder_args(&mut pass, settings, profile, source_fps(media));

            // CFR mode
            if settings.force_cfr {
                let fps = source_fps(media);
                pass.push("-fps_mode".into());
                pass.push("cfr".into());
                pass.push("-r".into());
                pass.push(format!("{fps:.2}"));
            }

            // Color tags (BT.709)
            pass.extend([
                "-colorspace".into(),
                "bt709".into(),
                "-color_primaries".into(),
                "bt709".into(),
                "-color_trc".into(),
                "bt709".into(),
                "-color_range".into(),
                "tv".into(),
            ]);

            // Audio args
            if decision.audio_copy {
                pass.push("-c:a".into());
                pass.push("copy".into());
            } else if !media.audio.is_empty() {
                pass.push("-c:a".into());
                pass.push("aac".into());
                pass.push("-b:a".into());
                pass.push(format!("{}k", decision.audio_bitrate_kbps));
                if let Some(ar) = decision.audio_sample_rate {
                    pass.push("-ar".into());
                    pass.push(ar.to_string());
                }
            }

            if thread_limit > 0 {
                pass.push("-threads".into());
                pass.push(thread_limit.to_string());
            }

            pass.extend([
                "-movflags".into(),
                "+faststart".into(),
                "-f".into(),
                "mp4".into(),
                output_str,
            ]);

            vec![pass]
        }
    }
}

/// FFmpeg takes the colour tags of the filtered frames over the `-color_*` output
/// options, so set them on the frames. Sources tagged otherwise (and not converted
/// by the HDR tone map) keep their own tags.
fn tag_bt709(media: &MediaInfo, graph: &FilterGraph) -> FilterGraph {
    let bt709 = media.video.as_ref().is_some_and(|v| {
        matches!(v.dynamic_range, DynamicRange::Hdr10 | DynamicRange::Hlg)
            || [&v.color_primaries, &v.color_transfer, &v.color_space]
                .iter()
                .all(|tag| matches!(tag.as_deref(), None | Some("bt709") | Some("unknown")))
    });
    if !bt709 {
        return graph.clone();
    }
    const TAGS: &str = "setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv";
    match graph {
        FilterGraph::Vf(vf) => FilterGraph::Vf(format!("{vf},{TAGS}")),
        FilterGraph::None => FilterGraph::Vf(TAGS.into()),
    }
}

fn append_encoder_args(
    pass: &mut Vec<String>,
    settings: &ExportSettings,
    profile: &ProfileFile,
    fps: f64,
) {
    let (crf, preset) = match settings.quality {
        QualityMode::Balanced => (20, "medium"),
        QualityMode::High => (17, "slow"),
        QualityMode::Small => (24, "medium"),
        QualityMode::CustomCrf { crf } => (crf, "medium"),
        QualityMode::TargetSize { .. } => (20, "medium"),
    };

    match &settings.encoder {
        EncoderChoice::Auto | EncoderChoice::Cpu => match settings.video_codec {
            VideoCodecChoice::H264 => {
                pass.extend([
                    "-c:v".into(),
                    "libx264".into(),
                    "-preset".into(),
                    preset.into(),
                    "-crf".into(),
                    crf.to_string(),
                    "-profile:v".into(),
                    "high".into(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                ]);
            }
            VideoCodecChoice::Hevc => {
                pass.extend([
                    "-c:v".into(),
                    "libx265".into(),
                    "-preset".into(),
                    preset.into(),
                    "-crf".into(),
                    (crf + 2).to_string(),
                    "-tag:v".into(),
                    "hvc1".into(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                ]);
            }
            VideoCodecChoice::Av1 => {
                pass.extend([
                    "-c:v".into(),
                    "libsvtav1".into(),
                    "-preset".into(),
                    "6".into(),
                    "-crf".into(),
                    (crf + 10).to_string(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                ]);
            }
        },
        EncoderChoice::Named { name } => {
            if name.contains("nvenc") {
                let cq = match settings.quality {
                    QualityMode::Balanced => 21,
                    QualityMode::High => 18,
                    QualityMode::Small => 25,
                    QualityMode::CustomCrf { crf } => crf,
                    QualityMode::TargetSize { .. } => 21,
                };
                pass.extend([
                    "-c:v".into(),
                    name.clone(),
                    "-preset".into(),
                    "p5".into(),
                    "-tune".into(),
                    "hq".into(),
                    "-rc".into(),
                    "vbr".into(),
                    "-cq".into(),
                    cq.to_string(),
                    "-b:v".into(),
                    "0".into(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                ]);
            } else if name.contains("amf") {
                let q = match settings.quality {
                    QualityMode::Balanced => 26,
                    QualityMode::High => 22,
                    QualityMode::Small => 30,
                    QualityMode::CustomCrf { crf } => crf,
                    QualityMode::TargetSize { .. } => 26,
                };
                pass.extend([
                    "-c:v".into(),
                    name.clone(),
                    "-quality".into(),
                    "quality".into(),
                    "-rc".into(),
                    "qvbr".into(),
                    "-qvbr_quality_level".into(),
                    q.to_string(),
                    "-pix_fmt".into(),
                    "yuv420p".into(),
                ]);
            } else if name.contains("qsv") {
                let q = match settings.quality {
                    QualityMode::Balanced => 22,
                    QualityMode::High => 19,
                    QualityMode::Small => 26,
                    QualityMode::CustomCrf { crf } => crf,
                    QualityMode::TargetSize { .. } => 22,
                };
                pass.extend([
                    "-c:v".into(),
                    name.clone(),
                    "-preset".into(),
                    "slower".into(),
                    "-global_quality".into(),
                    q.to_string(),
                    "-pix_fmt".into(),
                    "nv12".into(),
                ]);
            } else {
                // Generic fallback
                pass.extend(["-c:v".into(), name.clone()]);
            }

            // "high" is an H.264 profile; HEVC and AV1 encoders reject it.
            if name.starts_with("h264_") {
                pass.extend(["-profile:v".into(), "high".into()]);
            } else if name.starts_with("hevc_") {
                pass.extend(["-tag:v".into(), "hvc1".into()]);
            }
        }
    }

    // Profile hints (GOP, closed GOP, bframes)
    if let Some(closed) = profile.encoder_hints.closed_gop {
        if closed {
            pass.push("-flags".into());
            pass.push("+cgop".into());
        }
    }

    if let Some(gop_s) = profile.encoder_hints.gop_seconds {
        let gop_frames = (gop_s * fps).round() as u32;
        pass.extend([
            "-g".into(),
            gop_frames.to_string(),
            "-keyint_min".into(),
            gop_frames.to_string(),
            "-sc_threshold".into(),
            "0".into(),
        ]);
    }

    if let Some(bf) = profile.encoder_hints.bframes {
        pass.push("-bf".into());
        pass.push(bf.to_string());
    }
}

#[allow(clippy::too_many_arguments)]
fn build_two_pass_args(
    input_str: &str,
    output_str: &str,
    tmp_dir: &Path,
    target_mb: u32,
    media: &MediaInfo,
    settings: &ExportSettings,
    decision: &Decision,
    filter_graph: &FilterGraph,
    thread_limit: u16,
) -> Vec<Vec<String>> {
    let duration = media.duration_s.unwrap_or(10.0);
    let target_bits = target_mb as f64 * 8.0 * 1_000_000.0;
    let audio_kbps = if decision.audio_copy {
        192.0
    } else {
        decision.audio_bitrate_kbps as f64
    };
    let audio_bits = audio_kbps * 1000.0 * duration;
    let video_bits = (target_bits - audio_bits).max(300_000.0 * duration);
    let vbr_kbps = ((video_bits / duration) / 1000.0).round() as u32;

    let passlog = tmp_dir.join("pass2").to_string_lossy().to_string();

    let mut video: Vec<String> = Vec::new();
    if let FilterGraph::Vf(vf) = filter_graph {
        video.extend(["-vf".into(), vf.clone()]);
    }
    if thread_limit > 0 {
        video.extend(["-threads".into(), thread_limit.to_string()]);
    }
    let encoder = match settings.video_codec {
        VideoCodecChoice::H264 => "libx264",
        VideoCodecChoice::Hevc => "libx265",
        VideoCodecChoice::Av1 => "libsvtav1",
    };
    video.extend([
        "-c:v".into(),
        encoder.into(),
        "-b:v".into(),
        format!("{vbr_kbps}k"),
        "-pix_fmt".into(),
        "yuv420p".into(),
    ]);
    if settings.video_codec == VideoCodecChoice::Hevc {
        video.extend(["-tag:v".into(), "hvc1".into()]);
    }
    if settings.force_cfr {
        let fps = source_fps(media);
        video.extend([
            "-fps_mode".into(),
            "cfr".into(),
            "-r".into(),
            format!("{fps:.2}"),
        ]);
    }

    let start: Vec<String> = [
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-progress",
        "pipe:1",
        "-nostats",
        "-y",
        "-i",
        input_str,
        "-map",
        "0:v:0",
    ]
    .map(String::from)
    .to_vec();

    let mut pass1 = start.clone();
    pass1.extend(video.clone());
    pass1.extend([
        "-pass".into(),
        "1".into(),
        "-passlogfile".into(),
        passlog.clone(),
        "-an".into(),
        "-f".into(),
        "null".into(),
        "-".into(),
    ]);

    let mut pass2 = start;
    pass2.extend(["-map".into(), "0:a:0?".into()]);
    pass2.extend(video);
    pass2.extend([
        "-pass".into(),
        "2".into(),
        "-passlogfile".into(),
        passlog,
        "-colorspace".into(),
        "bt709".into(),
        "-color_primaries".into(),
        "bt709".into(),
        "-color_trc".into(),
        "bt709".into(),
        "-color_range".into(),
        "tv".into(),
    ]);
    if decision.audio_copy {
        pass2.extend(["-c:a".into(), "copy".into()]);
    } else if !media.audio.is_empty() {
        pass2.extend([
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            format!("{}k", decision.audio_bitrate_kbps),
        ]);
        if let Some(ar) = decision.audio_sample_rate {
            pass2.extend(["-ar".into(), ar.to_string()]);
        }
    }
    pass2.extend([
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
        output_str.to_string(),
    ]);

    vec![pass1, pass2]
}

fn source_fps(media: &MediaInfo) -> f64 {
    media
        .video
        .as_ref()
        .and_then(|v| v.fps_nominal.as_ref().or(v.fps_avg.as_ref()))
        .map(|r| r.num as f64 / r.den as f64)
        .unwrap_or(30.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h264_profile_only_goes_to_h264_encoders() {
        let registry = crate::profiles::ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        for (name, is_h264) in [
            ("h264_nvenc", true),
            ("hevc_nvenc", false),
            ("av1_amf", false),
        ] {
            let settings = ExportSettings {
                profile_id: "tiktok-vertical".into(),
                action: crate::types::Action::Optimize,
                canvas: crate::types::Canvas::Keep,
                fit: crate::types::Fit::Fit,
                enhance: None,
                quality: QualityMode::Balanced,
                video_codec: VideoCodecChoice::H264,
                force_cfr: false,
                deinterlace: None,
                audio: crate::types::AudioChoice::Auto,
                output_dir: None,
                encoder: EncoderChoice::Named { name: name.into() },
                resolution: crate::types::ResolutionChoice::Auto,
            };
            let mut args = Vec::new();
            append_encoder_args(&mut args, &settings, profile, 30.0);
            assert_eq!(args.iter().any(|a| a == "high"), is_h264, "{name}");
        }
    }
}
