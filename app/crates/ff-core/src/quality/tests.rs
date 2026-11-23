use crate::inspect::probe;
use crate::jobs::JobManager;
use crate::preview::render_preview_sync;
use crate::profiles::ProfileRegistry;
use crate::quality::sample::extract_sample_frames;
use crate::quality::scan::run_quality_scan;
use crate::types::{
    Action, Canvas, EncoderChoice, EnhancePreset, EnhanceSettings, ExportSettings, FileEntry, Fit,
    JobState, QualityMode, Strength, ToolPaths, VideoCodecChoice,
};
use std::path::PathBuf;
use std::sync::Arc;

fn get_testdata_dir() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.join("..").join("..").join("testdata")
}

#[tokio::test]
#[ignore]
async fn quality_testdata_calibration() {
    let tools_status = crate::tools::discover(None).await;
    assert!(tools_status.ok, "FFmpeg/FFprobe needed");

    let tool_paths = ToolPaths {
        ffmpeg: tools_status.ffmpeg_path().unwrap(),
        ffprobe: tools_status.ffprobe_path().unwrap(),
        filters: tools_status.filters.clone(),
    };

    let testdata = get_testdata_dir();
    if !testdata.is_dir() {
        eprintln!("testdata directory not found, skipping");
        return;
    }

    let cache_dir = std::env::temp_dir().join(format!("ff_calib_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&cache_dir).unwrap();

    // 1. Clean Reference File
    let clean_path = testdata.join("h264_1080p30_169.mp4");
    if clean_path.is_file() {
        let media = probe(&tools_status, &clean_path)
            .await
            .expect("probe clean");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &clean_path, &cache_dir, "clean", &ts)
            .expect("samples clean");
        let report = run_quality_scan(&tool_paths, &clean_path, &media, &samples, None, |_, _| {})
            .expect("scan clean");
        eprintln!("CLEAN findings: {:?}", report.findings);
        assert!(
            report.findings.is_empty(),
            "Clean reference file must have 0 findings, got: {:?}",
            report.findings
        );
    }

    // 2. Noisy file
    let noisy_path = testdata.join("noisy.mp4");
    if noisy_path.is_file() {
        eprintln!("--- NOISY ---");
        let media = probe(&tools_status, &noisy_path)
            .await
            .expect("probe noisy");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &noisy_path, &cache_dir, "noisy", &ts)
            .expect("samples noisy");
        let report = run_quality_scan(&tool_paths, &noisy_path, &media, &samples, None, |_, _| {})
            .expect("scan noisy");
        eprintln!("NOISY findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "noise"),
            "Noisy file must flag noise"
        );
    }

    // 3. Blocky file
    let blocky_path = testdata.join("blocky.mp4");
    if blocky_path.is_file() {
        eprintln!("--- BLOCKY ---");
        let media = probe(&tools_status, &blocky_path)
            .await
            .expect("probe blocky");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &blocky_path, &cache_dir, "blocky", &ts)
            .expect("samples blocky");
        let report = run_quality_scan(&tool_paths, &blocky_path, &media, &samples, None, |_, _| {})
            .expect("scan blocky");
        eprintln!("BLOCKY findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "low_bitrate"),
            "Blocky file must flag low_bitrate"
        );
    }

    // 4. Soft file
    let soft_path = testdata.join("soft.mp4");
    if soft_path.is_file() {
        eprintln!("--- SOFT ---");
        let media = probe(&tools_status, &soft_path).await.expect("probe soft");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &soft_path, &cache_dir, "soft", &ts)
            .expect("samples soft");
        let report = run_quality_scan(&tool_paths, &soft_path, &media, &samples, None, |_, _| {})
            .expect("scan soft");
        eprintln!("SOFT findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "blur"),
            "Soft file must flag blur"
        );
    }

    // 5. Black segment
    let black_path = testdata.join("black_segment.mp4");
    if black_path.is_file() {
        eprintln!("--- BLACK ---");
        let media = probe(&tools_status, &black_path)
            .await
            .expect("probe black");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &black_path, &cache_dir, "black", &ts)
            .expect("samples black");
        let report = run_quality_scan(&tool_paths, &black_path, &media, &samples, None, |_, _| {})
            .expect("scan black");
        eprintln!("BLACK findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "black_frames"),
            "Black segment file must flag black_frames"
        );
    }

    // 6. Freeze segment
    let freeze_path = testdata.join("freeze_segment.mp4");
    if freeze_path.is_file() {
        eprintln!("--- FREEZE ---");
        let media = probe(&tools_status, &freeze_path)
            .await
            .expect("probe freeze");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &freeze_path, &cache_dir, "freeze", &ts)
            .expect("samples freeze");
        let report = run_quality_scan(&tool_paths, &freeze_path, &media, &samples, None, |_, _| {})
            .expect("scan freeze");
        eprintln!("FREEZE findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "frozen_frames"),
            "Freeze segment file must flag frozen_frames"
        );
    }

    // 7. Interlaced
    let inter_path = testdata.join("interlaced_1080i.mp4");
    if inter_path.is_file() {
        eprintln!("--- INTERLACED ---");
        let media = probe(&tools_status, &inter_path)
            .await
            .expect("probe inter");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples = extract_sample_frames(&tool_paths, &inter_path, &cache_dir, "inter", &ts)
            .expect("samples inter");
        let report = run_quality_scan(&tool_paths, &inter_path, &media, &samples, None, |_, _| {})
            .expect("scan inter");
        eprintln!("INTERLACED findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "interlacing"),
            "Interlaced file must flag interlacing"
        );
    }

    // 8. Letterbox
    let letterbox_path = testdata.join("letterbox.mp4");
    if letterbox_path.is_file() {
        eprintln!("--- LETTERBOX ---");
        let media = probe(&tools_status, &letterbox_path)
            .await
            .expect("probe letterbox");
        let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
        let samples =
            extract_sample_frames(&tool_paths, &letterbox_path, &cache_dir, "letterbox", &ts)
                .expect("samples letterbox");
        let report = run_quality_scan(
            &tool_paths,
            &letterbox_path,
            &media,
            &samples,
            None,
            |_, _| {},
        )
        .expect("scan letterbox");
        eprintln!("LETTERBOX findings: {:?}", report.findings);
        assert!(
            report.findings.iter().any(|f| f.id == "letterbox"),
            "Letterbox file must flag letterbox"
        );
    }
}

#[tokio::test]
#[ignore]
async fn preview_renders_8_pngs() {
    let tools_status = crate::tools::discover(None).await;
    assert!(tools_status.ok, "FFmpeg needed");
    let tool_paths = ToolPaths {
        ffmpeg: tools_status.ffmpeg_path().unwrap(),
        ffprobe: tools_status.ffprobe_path().unwrap(),
        filters: tools_status.filters.clone(),
    };

    let testdata = get_testdata_dir();
    let video_path = testdata.join("h264_1080p30_169.mp4");
    if !video_path.is_file() {
        return;
    }

    let cache_dir = std::env::temp_dir().join(format!("ff_prev_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&cache_dir).unwrap();

    let media = probe(&tools_status, &video_path).await.expect("probe");
    let (ts, _, _) = crate::compute_sample_timestamps(media.duration_s);
    let samples = extract_sample_frames(&tool_paths, &video_path, &cache_dir, "preview_test", &ts)
        .expect("extract samples");

    let registry = ProfileRegistry::new();
    let profile = registry.get_profile("youtube-standard").unwrap();

    let enhance = EnhanceSettings {
        preset: EnhancePreset::CleanUp,
        strength: Strength::Medium,
        deblock: true,
        denoise: Some(crate::types::DenoiseKind::Fast),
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
        audio: crate::types::AudioChoice::Auto,
        output_dir: Some(std::env::temp_dir().to_string_lossy().to_string()),
        encoder: crate::types::EncoderChoice::Auto,
    };

    let result = render_preview_sync(
        &tool_paths,
        &video_path,
        "preview_test",
        &media,
        profile,
        &settings,
        &[],
        &samples,
        &cache_dir,
        true,
        4,
        0,
        None,
        |done, total| {
            println!("Preview progress: {done}/{total}");
        },
    )
    .expect("render preview sync");

    // 4 sample picks -> 4 original + 4 processed = 8 frames
    assert_eq!(result.frames.len(), 4);
    for (i, frame) in result.frames.iter().enumerate() {
        let orig = std::path::PathBuf::from(&frame.original_path);
        let proc = std::path::PathBuf::from(&frame.processed_path);

        assert!(orig.exists(), "Original frame {i} exists");
        assert!(proc.exists(), "Processed frame {i} exists");

        let orig_size = std::fs::metadata(&orig).unwrap().len();
        let proc_size = std::fs::metadata(&proc).unwrap().len();

        assert!(orig_size > 0, "Original frame {i} size > 0");
        assert!(proc_size > 0, "Processed frame {i} size > 0");

        // When enhancement filters (hqdn3d, cas, deblock) are active,
        // original bytes ≠ processed bytes
        assert_ne!(
            orig_size, proc_size,
            "Enhanced processed image bytes must differ from original"
        );
    }

    assert!(
        result.clip_path.is_some(),
        "3s clip path should be generated"
    );
    assert!(result.estimate.is_some(), "Size estimate should be present");
}

#[tokio::test]
#[ignore]
async fn enhanced_export_validates() {
    let tools_status = crate::tools::discover(None).await;
    assert!(tools_status.ok, "FFmpeg needed");
    let tool_paths = ToolPaths {
        ffmpeg: tools_status.ffmpeg_path().unwrap(),
        ffprobe: tools_status.ffprobe_path().unwrap(),
        filters: tools_status.filters.clone(),
    };

    let testdata = get_testdata_dir();
    let video_path = testdata.join("h264_1080p30_169.mp4");
    if !video_path.is_file() {
        return;
    }

    let out_dir = std::env::temp_dir().join(format!("ff_enh_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&out_dir).unwrap();

    let media = probe(&tools_status, &video_path).await.expect("probe");
    let registry = ProfileRegistry::new();

    let enhance = EnhanceSettings {
        preset: EnhancePreset::CleanUp,
        strength: Strength::Low,
        deblock: true,
        denoise: Some(crate::types::DenoiseKind::Fast),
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
        audio: crate::types::AudioChoice::Auto,
        output_dir: Some(out_dir.to_string_lossy().to_string()),
        encoder: EncoderChoice::Cpu,
    };

    let jm = JobManager::new(
        1,
        tool_paths.ffmpeg.clone(),
        tool_paths.ffprobe.clone(),
        out_dir.join("cache"),
        Arc::new(|_| {}),
    );
    jm.ensure_worker_started();

    let file_entry = FileEntry {
        id: "f1".into(),
        path: video_path.to_string_lossy().to_string(),
        name: "clean.mp4".into(),
        stem: "clean".into(),
        size_bytes: media.size_bytes,
        state: crate::types::FileState::Ready,
        thumb_path: None,
        poster_path: None,
        media: Some(media),
        quality: None,
        error: None,
    };

    let hash = crate::plan::hash::compute_settings_hash(&settings, file_entry.size_bytes, 0, 4);
    let job = jm
        .enqueue_with_preview(&file_entry, &registry, settings, Some(&hash), None)
        .await
        .expect("enqueue");
    let job_id = job.id;

    let start = std::time::Instant::now();
    let mut final_state = None;
    while start.elapsed().as_secs() < 30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        let guard = jm.jobs.read().await;
        if let Some(j) = guard.get(&job_id) {
            match &j.state {
                JobState::Done
                | JobState::DoneWithWarnings { .. }
                | JobState::Failed { .. }
                | JobState::Cancelled => {
                    final_state = Some(j.state.clone());
                    break;
                }
                _ => {}
            }
        }
    }

    assert!(
        matches!(
            final_state,
            Some(JobState::Done) | Some(JobState::DoneWithWarnings { .. })
        ),
        "Enhanced export should succeed and validate, got: {:?}",
        final_state
    );
}
