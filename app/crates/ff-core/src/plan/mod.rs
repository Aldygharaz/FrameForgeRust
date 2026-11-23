pub mod args;
pub mod bullets;
pub mod decision;
pub mod estimate;
pub mod filters;
pub mod hash;
pub mod naming;
pub mod target;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::{AppError, ErrorCode};
use crate::profiles::ProfileFile;
use crate::types::{FileEntry, Fit, PlanSummary, ToolsStatus, VideoCodecChoice};

pub struct Expected {
    pub target_width: u32,
    pub target_height: u32,
    pub video_codec: String,
    pub container: String,
    pub pix_fmt: Option<String>,
    pub has_audio: bool,
    pub audio_codec: Option<String>,
    pub is_cfr: bool,
    pub duration_s: f64,
}

pub struct BuiltPlan {
    pub summary: PlanSummary,
    pub passes: Vec<Vec<String>>,
    pub expected: Expected,
}

pub struct PlanCtx<'a> {
    pub reserved_paths: &'a HashSet<PathBuf>,
    pub preview_hash: Option<&'a str>,
    pub temp_jobs_dir: Option<&'a Path>,
}

pub fn build_plan(
    file: &FileEntry,
    profile: &ProfileFile,
    settings: &crate::types::ExportSettings,
    _tools: &ToolsStatus,
    ctx: &PlanCtx,
) -> Result<BuiltPlan, AppError> {
    let media = file.media.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::NotAVideo,
            "Video has not been probed yet.",
            Some(file.id.clone()),
        )
    })?;

    let video = media.video.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::NotAVideo,
            "File contains no video stream.",
            Some(file.id.clone()),
        )
    })?;

    // 1. Target size (A10.1)
    let (tw, th) = target::compute_target_size(
        video.display_width,
        video.display_height,
        &settings.canvas,
        profile,
    );

    // 2. Stream decisions (A10.2 & A10.3 & A10.4)
    let dec = decision::decide_stream_actions(media, profile, settings, (tw, th));

    // 3. Filter graph (A11)
    let filter_graph = filters::build_filter_graph(
        media,
        (tw, th),
        &settings.fit,
        dec.deinterlace_effective,
        settings.enhance.as_ref(),
        dec.color_convert_needed,
    );

    // 4. Output path & name (A10.6)
    let out_dir = if settings.output_dir.trim().is_empty() {
        std::path::PathBuf::from(&file.path)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    } else {
        std::path::PathBuf::from(&settings.output_dir)
    };

    let source_path = Path::new(&file.path);
    let output_path = naming::resolve_output_path(
        &file.name,
        &settings.profile_id,
        tw,
        th,
        &out_dir,
        source_path,
        ctx.reserved_paths,
    );

    let output_name = output_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{}_{tw}x{th}.mp4", file.name,));

    let output_part_path = output_path.with_extension("mp4.ffpart");

    // 5. Build passes args (COOKBOOK §9 / §10)
    let passes = args::build_ffmpeg_args(
        source_path,
        &output_part_path,
        media,
        profile,
        settings,
        &dec,
        &filter_graph,
        ctx.temp_jobs_dir,
    );

    // 6. Bullets (A10.5)
    let bullets = bullets::generate_bullets(
        dec.mode,
        settings,
        media,
        &profile.name,
        (tw, th),
        dec.deinterlace_effective,
        dec.color_convert_needed,
        dec.audio_copy,
        dec.audio_bitrate_kbps,
        dec.nothing_to_change,
    );

    // 7. Warnings (e.g. crop percentage)
    let mut warnings = Vec::new();
    let src_dw = video.display_width;
    let src_dh = video.display_height;
    let shape_differs = (src_dw as f64 / src_dh as f64 - tw as f64 / th as f64).abs() > 0.01;
    if shape_differs && settings.fit == Fit::Crop {
        let src_ratio = src_dw as f64 / src_dh as f64;
        let target_ratio = tw as f64 / th as f64;
        let crop_pct = if src_ratio > target_ratio {
            // Cut width
            let visible_w = src_dh as f64 * target_ratio;
            ((src_dw as f64 - visible_w) / src_dw as f64 * 100.0).round() as u32
        } else {
            // Cut height
            let visible_h = src_dw as f64 / target_ratio;
            ((src_dh as f64 - visible_h) / src_dh as f64 * 100.0).round() as u32
        };
        warnings.push(format!("Cuts about {crop_pct}% of the picture."));
    }

    // 8. Size estimate (A12)
    let estimate = estimate::estimate_size(dec.mode, media, profile, None);

    // 9. Settings hash (A10.7)
    let mtime = 0; // Or file metadata mtime
    let settings_hash = hash::compute_settings_hash(settings, media.size_bytes, mtime);

    let needs_preview =
        settings.enhance.is_some() && ctx.preview_hash.map(|h| h != settings_hash).unwrap_or(true);

    let summary = PlanSummary {
        mode: dec.mode,
        bullets,
        output_path: output_path.to_string_lossy().to_string(),
        output_name,
        target_width: tw,
        target_height: th,
        estimate,
        needs_preview,
        settings_hash,
        warnings,
        nothing_to_change: dec.nothing_to_change,
    };

    let expected_codec = if dec.video_copy {
        video.codec.to_lowercase()
    } else {
        match settings.video_codec {
            VideoCodecChoice::H264 => "h264".into(),
            VideoCodecChoice::Hevc => "hevc".into(),
            VideoCodecChoice::Av1 => "av1".into(),
        }
    };

    let expected_audio_codec = if !media.audio.is_empty() {
        if dec.audio_copy {
            Some(media.audio[0].codec.to_lowercase())
        } else {
            Some("aac".into())
        }
    } else {
        None
    };

    let expected = Expected {
        target_width: tw,
        target_height: th,
        video_codec: expected_codec,
        container: "mp4".into(),
        pix_fmt: Some("yuv420p".into()),
        has_audio: !media.audio.is_empty(),
        audio_codec: expected_audio_codec,
        is_cfr: settings.force_cfr || video.is_vfr == Some(false),
        duration_s: media.duration_s.unwrap_or(0.0),
    };

    Ok(BuiltPlan {
        summary,
        passes,
        expected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::*;

    #[test]
    fn settings_hash_preview_match() {
        let mut media = MediaInfo::default();
        let video = VideoInfo {
            codec: "h264".into(),
            codec_label: "H.264".into(),
            profile: Some("High".into()),
            level: None,
            width: 1920,
            height: 1080,
            display_width: 1920,
            display_height: 1080,
            orientation: Orientation::Horizontal,
            sar: Some(Rational { num: 1, den: 1 }),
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
        };
        media.video = Some(video);
        media.size_bytes = 1_000_000;
        media.duration_s = Some(10.0);

        let file = FileEntry {
            id: "f1".into(),
            path: "test.mp4".into(),
            name: "test.mp4".into(),
            stem: "test".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(media),
            quality: None,
            error: None,
        };

        let registry = crate::profiles::ProfileRegistry::new();
        let profile = registry.get_profile("youtube-standard").unwrap();

        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            ok: true,
            problem: None,
            filters: vec![],
            encoders: vec![],
        };

        let enhance = EnhanceSettings {
            preset: EnhancePreset::CleanUp,
            strength: Strength::Low,
            deblock: false,
            denoise: None,
            sharpen: true,
        };

        let settings = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Enhance,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: Some(enhance),
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: std::env::temp_dir().to_string_lossy().to_string(),
            encoder: EncoderChoice::Auto,
        };

        let reserved = HashSet::new();

        // 1. Without preview -> needs_preview must be true
        let ctx_no_preview = PlanCtx {
            preview_hash: None,
            reserved_paths: &reserved,
            temp_jobs_dir: None,
        };
        let plan_no_preview =
            build_plan(&file, profile, &settings, &tools, &ctx_no_preview).unwrap();
        assert!(plan_no_preview.summary.needs_preview);

        // 2. With wrong preview hash -> needs_preview must be true
        let ctx_wrong_preview = PlanCtx {
            preview_hash: Some("different_hash"),
            reserved_paths: &reserved,
            temp_jobs_dir: None,
        };
        let plan_wrong = build_plan(&file, profile, &settings, &tools, &ctx_wrong_preview).unwrap();
        assert!(plan_wrong.summary.needs_preview);

        // 3. With matching preview hash -> needs_preview must be false
        let matching_hash = plan_no_preview.summary.settings_hash.clone();
        let ctx_matching = PlanCtx {
            preview_hash: Some(&matching_hash),
            reserved_paths: &reserved,
            temp_jobs_dir: None,
        };
        let plan_matched = build_plan(&file, profile, &settings, &tools, &ctx_matching).unwrap();
        assert!(!plan_matched.summary.needs_preview);
    }
}
