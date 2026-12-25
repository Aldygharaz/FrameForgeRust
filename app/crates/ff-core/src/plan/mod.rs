pub mod args;
pub mod bullets;
pub mod decision;
pub mod estimate;
pub mod filters;
pub mod hash;
pub mod naming;
pub mod target;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use ts_rs::TS;

use crate::error::{AppError, ErrorCode};
use crate::profiles::ProfileFile;
use crate::types::{FileEntry, Fit, PlanMode, PlanSummary, ToolsStatus, VideoCodecChoice};

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct BatchPlanResult {
    pub plans: Vec<PlanSummary>,
    pub skipped: Vec<BatchSkippedFile>,
    pub remux_count: u32,
    pub encode_count: u32,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct BatchSkippedFile {
    pub file_id: String,
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct BuiltPlan {
    pub summary: PlanSummary,
    pub passes: Vec<Vec<String>>,
    /// Set when `passes` uses a GPU encoder: the same export on the CPU.
    pub cpu_fallback: Option<Vec<Vec<String>>>,
    pub expected: Expected,
}

pub struct PlanCtx<'a> {
    pub reserved_paths: &'a HashSet<PathBuf>,
    pub preview_hash: Option<&'a str>,
    pub temp_jobs_dir: Option<&'a Path>,
    pub app_settings: Option<&'a crate::types::AppSettings>,
}

pub fn batch_plan(
    files: &[FileEntry],
    profiles: &[&ProfileFile],
    settings: &crate::types::ExportSettings,
    tools: &ToolsStatus,
    ctx: &PlanCtx,
) -> BatchPlanResult {
    let mut plans = Vec::new();
    let mut skipped = Vec::new();
    let mut remux_count = 0u32;
    let mut encode_count = 0u32;

    for file in files {
        for profile in profiles {
            let mut file_settings = settings.clone();
            file_settings.profile_id = profile.id.clone();

            match build_plan(file, profile, &file_settings, tools, ctx) {
                Ok(built) => {
                    match built.summary.mode {
                        PlanMode::Remux => remux_count += 1,
                        _ => encode_count += 1,
                    }
                    plans.push(built.summary);
                }
                Err(e) => {
                    skipped.push(BatchSkippedFile {
                        file_id: file.id.clone(),
                        file_name: file.name.clone(),
                        reason: e.message,
                    });
                }
            }
        }
    }

    BatchPlanResult {
        plans,
        skipped,
        remux_count,
        encode_count,
    }
}

pub fn build_plan(
    file: &FileEntry,
    profile: &ProfileFile,
    settings: &crate::types::ExportSettings,
    tools: &ToolsStatus,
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

    // The screen keeps the Enhance choices when another action is picked;
    // they only apply to Enhance.
    let mut owned = settings.clone();
    if owned.action != crate::types::Action::Enhance {
        owned.enhance = None;
    }
    let settings = &owned;

    // Validate custom canvas bounds & parity (E16)
    if let crate::types::Canvas::Custom { width, height } = settings.canvas {
        if !(144..=4096).contains(&width)
            || !(144..=4096).contains(&height)
            || width % 2 != 0
            || height % 2 != 0
        {
            return Err(AppError::new(
                ErrorCode::InvalidSettings,
                format!(
                    "Custom canvas size {width}x{height} must use even numbers between 144 and 4096."
                ),
                None,
            ));
        }
    }

    // 1. Target size (A10.1)
    let ((tw, th), upscale) = target::compute_target_size_and_upscale(
        video.display_width,
        video.display_height,
        &settings.canvas,
        profile,
        settings.resolution,
    );

    // 2. Stream decisions (A10.2 & A10.3 & A10.4)
    let dec = decision::decide_stream_actions(media, profile, settings, (tw, th));

    // 3. Filter graph (A11). Same findings as the preview, so both filter alike.
    let findings = file
        .quality
        .as_ref()
        .map(|q| q.findings.as_slice())
        .unwrap_or_default();
    let filter_graph = filters::build_filter_graph_with_findings(
        media,
        (tw, th),
        &settings.fit,
        dec.deinterlace_effective,
        settings.enhance.as_ref(),
        findings,
        dec.color_convert_needed,
    );

    let mut warnings = Vec::new();

    // Resolve encoder from app settings if Auto
    let mut effective_settings = settings.clone();
    if effective_settings.encoder == crate::types::EncoderChoice::Auto {
        if let Some(app_s) = ctx.app_settings {
            match &app_s.encoder {
                crate::types::EncoderChoice::Auto => {
                    effective_settings.encoder = crate::types::EncoderChoice::Cpu;
                }
                other => {
                    effective_settings.encoder = other.clone();
                }
            }
        } else {
            effective_settings.encoder = crate::types::EncoderChoice::Cpu;
        }
    }

    // Verify named encoder. It must produce the chosen codec (same GPU vendor) and pass its test.
    if let crate::types::EncoderChoice::Named { ref name } = effective_settings.encoder {
        let codec = match settings.video_codec {
            VideoCodecChoice::H264 => "h264",
            VideoCodecChoice::Hevc => "hevc",
            VideoCodecChoice::Av1 => "av1",
        };
        let wanted = match name.rsplit_once('_') {
            Some((_, vendor)) => format!("{codec}_{vendor}"),
            None => name.clone(),
        };
        let is_passed = tools
            .encoders
            .iter()
            .any(|e| e.name == wanted && e.smoke_test == crate::types::SmokeTest::Passed);
        effective_settings.encoder = if is_passed {
            crate::types::EncoderChoice::Named { name: wanted }
        } else {
            warnings.push(format!("{wanted} isn't available, using the CPU."));
            crate::types::EncoderChoice::Cpu
        };
    }

    // 4. Output path & name (A10.6)
    let out_dir = if let Some(ref d) = settings.output_dir {
        if !d.trim().is_empty() {
            PathBuf::from(d)
        } else if let Some(app_s) = ctx.app_settings {
            PathBuf::from(&app_s.output_dir)
        } else {
            PathBuf::from(".")
        }
    } else if let Some(app_s) = ctx.app_settings {
        PathBuf::from(&app_s.output_dir)
    } else {
        PathBuf::from(".")
    };

    let source_path = Path::new(&file.path);
    let replace_existing = ctx
        .app_settings
        .map(|s| s.replace_existing)
        .unwrap_or(false);

    let (output_path, replaces_existing) = naming::resolve_output_path(
        &file.stem,
        &settings.profile_id,
        tw,
        th,
        &out_dir,
        source_path,
        ctx.reserved_paths,
        replace_existing,
    );

    let output_name = output_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{}_{tw}x{th}.mp4", file.stem));

    let output_part_path = output_path.with_extension("mp4.ffpart");

    // 5. Build passes args (COOKBOOK §9 / §10)
    let thread_limit = ctx.app_settings.map(|s| s.thread_limit).unwrap_or(0);
    let passes = args::build_ffmpeg_args(
        source_path,
        &output_part_path,
        media,
        profile,
        &effective_settings,
        &dec,
        &filter_graph,
        ctx.temp_jobs_dir,
        thread_limit,
    );
    let uses_gpu = matches!(
        effective_settings.encoder,
        crate::types::EncoderChoice::Named { .. }
    ) && !dec.video_copy;
    let cpu_fallback = uses_gpu.then(|| {
        let mut cpu = effective_settings.clone();
        cpu.encoder = crate::types::EncoderChoice::Cpu;
        args::build_ffmpeg_args(
            source_path,
            &output_part_path,
            media,
            profile,
            &cpu,
            &dec,
            &filter_graph,
            ctx.temp_jobs_dir,
            thread_limit,
        )
    });

    // 6. Bullets (A10.5)
    let bullets = bullets::generate_bullets(
        dec.mode,
        &effective_settings,
        media,
        &profile.name,
        (tw, th),
        dec.deinterlace_effective,
        dec.color_convert_needed,
        dec.audio_copy,
        dec.audio_bitrate_kbps,
        dec.nothing_to_change,
        upscale.as_ref(),
    );

    // 7. Warnings (e.g. crop percentage)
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

    // 9. Settings hash (A10.7 + E7 real mtime)
    let mtime = crate::media_cache::file_mtime_sec(source_path);
    let preview_frames = ctx.app_settings.map(|s| s.preview_frames).unwrap_or(4);
    let settings_hash =
        hash::compute_settings_hash(&effective_settings, media.size_bytes, mtime, preview_frames);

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
        replaces_existing,
        upscale,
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
        cpu_fallback,
        expected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ProfileRegistry;
    use crate::types::*;

    fn dummy_media() -> MediaInfo {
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
        media.container = Some("mp4".into());
        media.video = Some(video);
        media.size_bytes = 1_000_000;
        media.duration_s = Some(10.0);
        media
    }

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
            output_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
            encoder: EncoderChoice::Auto,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();

        // 1. Without preview -> needs_preview must be true
        let ctx_no_preview = PlanCtx {
            preview_hash: None,
            reserved_paths: &reserved,
            temp_jobs_dir: None,
            app_settings: None,
        };
        let plan_no_preview =
            build_plan(&file, profile, &settings, &tools, &ctx_no_preview).unwrap();
        assert!(plan_no_preview.summary.needs_preview);

        // 2. With wrong preview hash -> needs_preview must be true
        let ctx_wrong_preview = PlanCtx {
            preview_hash: Some("different_hash"),
            reserved_paths: &reserved,
            temp_jobs_dir: None,
            app_settings: None,
        };
        let plan_wrong = build_plan(&file, profile, &settings, &tools, &ctx_wrong_preview).unwrap();
        assert!(plan_wrong.summary.needs_preview);

        // 3. With matching preview hash -> needs_preview must be false
        let matching_hash = plan_no_preview.summary.settings_hash.clone();
        let ctx_matching = PlanCtx {
            preview_hash: Some(&matching_hash),
            reserved_paths: &reserved,
            temp_jobs_dir: None,
            app_settings: None,
        };
        let plan_matched = build_plan(&file, profile, &settings, &tools, &ctx_matching).unwrap();
        assert!(!plan_matched.summary.needs_preview);

        // 4. Leftover filter choices are ignored outside Enhance
        let optimize = ExportSettings {
            action: Action::Optimize,
            ..settings.clone()
        };
        let plan_opt = build_plan(&file, profile, &optimize, &tools, &ctx_no_preview).unwrap();
        assert!(!plan_opt.summary.needs_preview);
    }

    #[test]
    fn batch_plan_mixed() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("youtube-standard").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        // File 1 & 2: 1920x1080 16:9 H.264 mp4 (remux for youtube-standard)
        let mut m_match = dummy_media();
        m_match.faststart = Some(true);
        let f1 = FileEntry {
            id: "f1".into(),
            path: "C:\\videos\\f1.mp4".into(),
            name: "f1.mp4".into(),
            stem: "f1".into(),
            size_bytes: 10_000_000,
            state: crate::types::FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(m_match.clone()),
            quality: None,
            error: None,
        };
        let f2 = FileEntry {
            id: "f2".into(),
            path: "C:\\videos\\f2.mp4".into(),
            name: "f2.mp4".into(),
            stem: "f2".into(),
            size_bytes: 15_000_000,
            state: crate::types::FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(m_match),
            quality: None,
            error: None,
        };

        // File 3 & 4: 1080x1920 9:16 vertical (needs encode with canvas padding to 1920x1080)
        let mut m_diff = dummy_media();
        if let Some(v) = m_diff.video.as_mut() {
            v.width = 1080;
            v.height = 1920;
            v.display_width = 1080;
            v.display_height = 1920;
            v.dar_label = Some("9:16".into());
            v.orientation = crate::types::Orientation::Vertical;
        }
        let f3 = FileEntry {
            id: "f3".into(),
            path: "C:\\videos\\f3.mp4".into(),
            name: "f3.mp4".into(),
            stem: "f3".into(),
            size_bytes: 12_000_000,
            state: crate::types::FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(m_diff.clone()),
            quality: None,
            error: None,
        };
        let f4 = FileEntry {
            id: "f4".into(),
            path: "C:\\videos\\f4.mp4".into(),
            name: "f4.mp4".into(),
            stem: "f4".into(),
            size_bytes: 14_000_000,
            state: crate::types::FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(m_diff),
            quality: None,
            error: None,
        };

        let settings = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio16x9,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
            encoder: EncoderChoice::Auto,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };

        let res = batch_plan(&[f1, f2, f3, f4], &[profile], &settings, &tools, &ctx);
        assert_eq!(res.plans.len(), 4);
        assert_eq!(res.remux_count, 2);
        assert_eq!(res.encode_count, 2);
        assert!(res.skipped.is_empty());
    }

    #[test]
    fn batch_one_corrupt_continues() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("youtube-standard").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        let f_valid = FileEntry {
            id: "valid".into(),
            path: "C:\\videos\\valid.mp4".into(),
            name: "valid.mp4".into(),
            stem: "valid".into(),
            size_bytes: 10_000_000,
            state: crate::types::FileState::Ready,
            thumb_path: None,
            poster_path: None,
            media: Some(dummy_media()),
            quality: None,
            error: None,
        };

        let f_corrupt = FileEntry {
            id: "corrupt".into(),
            path: "C:\\videos\\corrupt.mp4".into(),
            name: "corrupt.mp4".into(),
            stem: "corrupt".into(),
            size_bytes: 100,
            state: crate::types::FileState::Error,
            thumb_path: None,
            poster_path: None,
            media: None, // No media info -> corrupt
            quality: None,
            error: None,
        };

        let settings = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio16x9,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
            encoder: EncoderChoice::Auto,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };

        let res = batch_plan(&[f_valid, f_corrupt], &[profile], &settings, &tools, &ctx);
        assert_eq!(res.plans.len(), 1);
        assert_eq!(res.skipped.len(), 1);
        assert_eq!(res.skipped[0].file_id, "corrupt");
    }

    #[test]
    #[ignore = "10 files x 2 profiles batch test"]
    fn batch_one_corrupt_continues_10x2() {
        let registry = ProfileRegistry::new();
        let prof1 = registry.get_profile("youtube-standard").unwrap();
        let prof2 = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        let mut files = Vec::new();
        for i in 0..9 {
            files.push(FileEntry {
                id: format!("valid_{i}"),
                path: format!("C:\\videos\\valid_{i}.mp4"),
                name: format!("valid_{i}.mp4"),
                stem: format!("valid_{i}"),
                size_bytes: 10_000_000 + i * 1_000_000,
                state: crate::types::FileState::Ready,
                thumb_path: None,
                poster_path: None,
                media: Some(dummy_media()),
                quality: None,
                error: None,
            });
        }
        // 10th file is corrupt
        files.push(FileEntry {
            id: "corrupt_10".into(),
            path: "C:\\videos\\corrupt_10.mp4".into(),
            name: "corrupt_10.mp4".into(),
            stem: "corrupt_10".into(),
            size_bytes: 100,
            state: crate::types::FileState::Error,
            thumb_path: None,
            poster_path: None,
            media: None,
            quality: None,
            error: None,
        });

        let settings = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio16x9,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
            encoder: EncoderChoice::Auto,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };

        let res = batch_plan(&files, &[prof1, prof2], &settings, &tools, &ctx);
        // 9 valid files * 2 profiles = 18 plans; 1 corrupt file * 2 profiles = 2 skipped items
        assert_eq!(res.plans.len(), 18);
        assert_eq!(res.skipped.len(), 2);
    }

    #[test]
    fn plan_uses_app_output_dir_when_none() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("youtube-standard").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let file = FileEntry {
            id: "f1".into(),
            path: "C:\\videos\\f1.mp4".into(),
            name: "f1.mp4".into(),
            stem: "f1".into(),
            size_bytes: 1024,
            state: FileState::Ready,
            media: Some(dummy_media()),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };

        let app_settings = AppSettings {
            output_dir: "D:\\AppExportsFolder".into(),
            ..Default::default()
        };

        let export_settings = ExportSettings {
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
            output_dir: None, // None -> resolves to app_settings.output_dir
            encoder: EncoderChoice::Auto,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: Some(&app_settings),
        };

        let plan = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();
        assert!(
            plan.summary.output_path.starts_with("D:\\AppExportsFolder"),
            "Output path {} should start with app settings output_dir",
            plan.summary.output_path
        );
    }

    #[test]
    fn plan_uses_app_encoder_when_auto() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: vec![crate::types::EncoderInfo {
                name: "h264_nvenc".into(),
                kind: crate::types::EncoderKind::Nvenc,
                codec: "h264".into(),
                smoke_test: crate::types::SmokeTest::Passed,
            }],
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let file = FileEntry {
            id: "f1".into(),
            path: "C:\\videos\\f1.mp4".into(),
            name: "f1.mp4".into(),
            stem: "f1".into(),
            size_bytes: 1024,
            state: FileState::Ready,
            media: Some(dummy_media()), // 16:9 -> reencode for tiktok-vertical
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };

        let app_settings = AppSettings {
            encoder: EncoderChoice::Named {
                name: "h264_nvenc".into(),
            },
            ..Default::default()
        };

        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\out".into()),
            encoder: EncoderChoice::Auto, // Auto in export_settings -> resolves to app_settings.encoder
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: Some(&app_settings),
        };

        let plan = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();
        assert!(matches!(
            plan.summary.mode,
            PlanMode::Encode | PlanMode::Mixed
        ));
        // Verify pass args contain h264_nvenc
        let pass_has_nvenc = plan
            .passes
            .iter()
            .any(|pass| pass.iter().any(|arg| arg.contains("h264_nvenc")));
        assert!(
            pass_has_nvenc,
            "Passes must use resolved app encoder h264_nvenc"
        );
    }

    #[test]
    fn plan_threads_flag() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let file = FileEntry {
            id: "f1".into(),
            path: "C:\\videos\\f1.mp4".into(),
            name: "f1.mp4".into(),
            stem: "f1".into(),
            size_bytes: 1024,
            state: FileState::Ready,
            media: Some(dummy_media()),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };

        let app_settings_6 = AppSettings {
            thread_limit: 6,
            ..Default::default()
        };

        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\out".into()),
            encoder: EncoderChoice::Cpu,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx_6 = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: Some(&app_settings_6),
        };

        let plan_6 = build_plan(&file, profile, &export_settings, &tools, &ctx_6).unwrap();
        let has_threads_6 = plan_6
            .passes
            .iter()
            .any(|pass| pass.windows(2).any(|w| w[0] == "-threads" && w[1] == "6"));
        assert!(
            has_threads_6,
            "Plan with thread_limit=6 must include -threads 6"
        );

        // When thread_limit is 0 -> no -threads
        let app_settings_0 = AppSettings {
            thread_limit: 0,
            ..Default::default()
        };
        let ctx_0 = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: Some(&app_settings_0),
        };
        let plan_0 = build_plan(&file, profile, &export_settings, &tools, &ctx_0).unwrap();
        let has_threads_0 = plan_0
            .passes
            .iter()
            .any(|pass| pass.iter().any(|arg| arg == "-threads"));
        assert!(
            !has_threads_0,
            "Plan with thread_limit=0 must NOT include -threads"
        );
    }

    #[test]
    fn plan_upscale_bullet_and_field() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        let mut media = dummy_media();
        if let Some(v) = media.video.as_mut() {
            v.width = 720;
            v.height = 1280;
            v.display_width = 720;
            v.display_height = 1280;
            v.orientation = Orientation::Vertical;
        }

        let file = FileEntry {
            id: "f_720".into(),
            path: "C:\\videos\\f_720.mp4".into(),
            name: "f_720.mp4".into(),
            stem: "f_720".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            media: Some(media),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };

        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\out".into()),
            encoder: EncoderChoice::Cpu,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };

        let plan = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();
        assert_eq!(
            plan.summary.upscale,
            Some(crate::types::Upscale {
                from_short: 720,
                to_short: 1080,
            })
        );
        assert_eq!(plan.summary.target_width, 1080);
        assert_eq!(plan.summary.target_height, 1920);
        assert!(
            plan.summary
                .bullets
                .iter()
                .any(|b| b.contains("Resized 720p → 1080p (Lanczos) — no new detail")),
            "Bullets must contain upscale note: {:?}",
            plan.summary.bullets
        );
    }

    #[test]
    fn plan_chain_order_cleanup_then_scale_then_cas() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };

        let mut media = dummy_media();
        if let Some(v) = media.video.as_mut() {
            v.width = 720;
            v.height = 1280;
            v.display_width = 720;
            v.display_height = 1280;
            v.orientation = Orientation::Vertical;
        }

        let file = FileEntry {
            id: "f_720".into(),
            path: "C:\\videos\\f_720.mp4".into(),
            name: "f_720.mp4".into(),
            stem: "f_720".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            media: Some(media),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };

        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Enhance,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: Some(crate::types::EnhanceSettings {
                preset: crate::types::EnhancePreset::CleanUp,
                strength: crate::types::Strength::Low,
                deblock: false,
                denoise: Some(crate::types::DenoiseKind::Fast),
                sharpen: true,
            }),
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\out".into()),
            encoder: EncoderChoice::Cpu,
            resolution: ResolutionChoice::Auto,
        };

        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };

        let plan = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();
        let vf_arg = plan
            .passes
            .iter()
            .find_map(|pass| {
                pass.windows(2).find_map(|w| {
                    if w[0] == "-vf" {
                        Some(w[1].clone())
                    } else {
                        None
                    }
                })
            })
            .expect("Must have -vf argument");

        let pos_denoise = vf_arg.find("hqdn3d").expect("Must contain denoise");
        let pos_scale = vf_arg.find("scale=").expect("Must contain scale");
        let pos_cas = vf_arg.find("cas=").expect("Must contain cas");

        assert!(
            pos_denoise < pos_scale,
            "Denoise must precede scale: {}",
            vf_arg
        );
        assert!(pos_scale < pos_cas, "Scale must precede cas: {}", vf_arg);
    }

    #[test]
    fn output_name_uses_stem_not_extension() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let file = FileEntry {
            id: "f_clip".into(),
            path: "C:\\videos\\clip.mp4".into(),
            name: "clip.mp4".into(),
            stem: "clip".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            media: Some(dummy_media()),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };
        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\out".into()),
            encoder: EncoderChoice::Cpu,
            resolution: ResolutionChoice::Auto,
        };
        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };
        let plan = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();
        assert_eq!(
            plan.summary.output_name,
            "clip_tiktok-vertical_1080x1920.mp4"
        );
        assert!(!plan.summary.output_name.contains(".mp4_"));
    }

    #[test]
    fn plan_rejects_invalid_custom_canvas() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("youtube-standard").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let file = FileEntry {
            id: "f1".into(),
            path: "C:\\videos\\f1.mp4".into(),
            name: "f1.mp4".into(),
            stem: "f1".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            media: Some(dummy_media()),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };
        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: None,
        };
        for (w, h) in [(1081, 1920), (1080, 1921), (100, 1920), (4098, 1920)] {
            let mut export_settings = ExportSettings {
                profile_id: "youtube-standard".into(),
                action: Action::Optimize,
                canvas: Canvas::Custom {
                    width: w,
                    height: h,
                },
                fit: Fit::Fit,
                enhance: None,
                quality: QualityMode::Balanced,
                video_codec: VideoCodecChoice::H264,
                force_cfr: false,
                deinterlace: None,
                audio: AudioChoice::Auto,
                output_dir: Some("C:\\out".into()),
                encoder: EncoderChoice::Cpu,
                resolution: ResolutionChoice::Auto,
            };
            export_settings.canvas = Canvas::Custom {
                width: w,
                height: h,
            };
            let err = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidSettings);
        }
    }

    #[tokio::test]
    async fn app_and_cli_produce_identical_plan_summary() {
        let registry = ProfileRegistry::new();
        let profile = registry.get_profile("tiktok-vertical").unwrap();
        let tools = ToolsStatus {
            ffmpeg: None,
            ffprobe: None,
            encoders: Vec::new(),
            filters: Vec::new(),
            ok: true,
            problem: None,
        };
        let mut media = dummy_media();
        if let Some(v) = media.video.as_mut() {
            v.width = 720;
            v.height = 1280;
            v.display_width = 720;
            v.display_height = 1280;
            v.orientation = Orientation::Vertical;
        }
        let file = FileEntry {
            id: "f_720".into(),
            path: "C:\\videos\\clip.mov".into(),
            name: "clip.mov".into(),
            stem: "clip".into(),
            size_bytes: 1_000_000,
            state: FileState::Ready,
            media: Some(media),
            quality: None,
            thumb_path: None,
            poster_path: None,
            error: None,
        };
        let tmp = std::env::temp_dir().join(format!("ff_same_plan_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let app_settings = AppSettings {
            output_dir: tmp.to_string_lossy().to_string(),
            ..Default::default()
        };
        let export_settings = ExportSettings {
            profile_id: "tiktok-vertical".into(),
            action: Action::Optimize,
            canvas: Canvas::Ratio9x16,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Cpu,
            resolution: ResolutionChoice::Hd1080,
        };
        let reserved = HashSet::new();
        let ctx = PlanCtx {
            reserved_paths: &reserved,
            preview_hash: None,
            temp_jobs_dir: None,
            app_settings: Some(&app_settings),
        };
        let direct = build_plan(&file, profile, &export_settings, &tools, &ctx).unwrap();

        let jm = crate::JobManager::new(
            1,
            PathBuf::from("ffmpeg"),
            PathBuf::from("ffprobe"),
            tmp.join("jobs"),
            std::sync::Arc::new(|_| {}),
        );
        jm.set_tools(tools);
        jm.set_app_settings(app_settings.clone());
        let job = jm
            .enqueue_with_preview(&file, &registry, export_settings, None, Some(&app_settings))
            .await
            .unwrap();
        let _ = jm.cancel_job(&job.id).await;
        assert_eq!(direct.summary, job.plan);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
