use super::decision::Decision;
use super::filters::FilterGraph;
use crate::profiles::ProfileFile;
use crate::types::{
    EncoderChoice, ExportSettings, MediaInfo, PlanMode, QualityMode, VideoCodecChoice,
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
                        profile,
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
                FilterGraph::Complex(graph) => {
                    pass.push("-filter_complex".into());
                    pass.push(graph.clone());
                    pass.push("-map".into());
                    pass.push("[v]".into());
                    pass.push("-map".into());
                    pass.push("0:a:0?".into());
                }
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
            append_encoder_args(&mut pass, settings, profile);

            // CFR mode
            if settings.force_cfr {
                let fps = media
                    .video
                    .as_ref()
                    .and_then(|v| v.fps_nominal.as_ref().or(v.fps_avg.as_ref()))
                    .map(|r| r.num as f64 / r.den as f64)
                    .unwrap_or(30.0);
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

fn append_encoder_args(pass: &mut Vec<String>, settings: &ExportSettings, profile: &ProfileFile) {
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
                    "-profile:v".into(),
                    "high".into(),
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
                    "-profile:v".into(),
                    "high".into(),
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
                    "-profile:v".into(),
                    "high".into(),
                    "-pix_fmt".into(),
                    "nv12".into(),
                ]);
            } else {
                // Generic fallback
                pass.extend(["-c:v".into(), name.clone()]);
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
        let gop_frames = (gop_s * 30.0).round() as u32;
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
    _profile: &ProfileFile,
    _settings: &ExportSettings,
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

    let mut pass1 = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-y".into(),
        "-i".into(),
        input_str.to_string(),
    ];
    if let FilterGraph::Vf(vf) = filter_graph {
        pass1.push("-vf".into());
        pass1.push(vf.clone());
    }
    if thread_limit > 0 {
        pass1.push("-threads".into());
        pass1.push(thread_limit.to_string());
    }
    pass1.extend([
        "-c:v".into(),
        "libx264".into(),
        "-b:v".into(),
        format!("{vbr_kbps}k"),
        "-pass".into(),
        "1".into(),
        "-passlogfile".into(),
        passlog.clone(),
        "-an".into(),
        "-f".into(),
        "null".into(),
        "-".into(),
    ]);

    let mut pass2 = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-loglevel".into(),
        "error".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-nostats".into(),
        "-y".into(),
        "-i".into(),
        input_str.to_string(),
    ];
    if let FilterGraph::Vf(vf) = filter_graph {
        pass2.push("-vf".into());
        pass2.push(vf.clone());
    }
    if thread_limit > 0 {
        pass2.push("-threads".into());
        pass2.push(thread_limit.to_string());
    }
    pass2.extend([
        "-c:v".into(),
        "libx264".into(),
        "-b:v".into(),
        format!("{vbr_kbps}k"),
        "-pass".into(),
        "2".into(),
        "-passlogfile".into(),
        passlog,
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        format!("{}k", decision.audio_bitrate_kbps),
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
        output_str.to_string(),
    ]);

    vec![pass1, pass2]
}
