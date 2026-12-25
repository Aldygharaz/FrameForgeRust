//! Runs real FFmpeg. The fallback test needs a machine without a working h264_nvenc.
//! cargo test -p ff-core --test real_ffmpeg -- --ignored

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ff_core::types::*;
use ff_core::{JobManager, ProfileRegistry};

#[tokio::test]
#[ignore]
async fn failing_gpu_encoder_retries_on_cpu() {
    let mut tools = ff_core::tools::discover(None).await;
    assert!(tools.ok, "FFmpeg not found");
    // Pretend the encoder passed its test so the real export has to cope with the failure.
    let nvenc = tools
        .encoders
        .iter_mut()
        .find(|e| e.name == "h264_nvenc")
        .expect("h264_nvenc listed");
    nvenc.smoke_test = SmokeTest::Passed;

    let dir = std::env::temp_dir().join(format!("ff_fallback_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("src.mp4");
    let ffmpeg = tools.ffmpeg_path().unwrap();
    let ok = std::process::Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:d=2",
        ])
        .args(["-c:v", "mpeg4"])
        .arg(&src)
        .status()
        .unwrap();
    assert!(ok.success());

    let media = ff_core::inspect::probe(&tools, &src).await.unwrap();
    let file = ff_core::files::make_file_entry(&src, media);
    let jm = JobManager::new(
        1,
        ffmpeg,
        tools.ffprobe_path().unwrap(),
        dir.join("jobs"),
        Arc::new(|_: &Job| {}),
    );
    let settings = ExportSettings {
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
        output_dir: Some(dir.to_string_lossy().to_string()),
        encoder: EncoderChoice::Named {
            name: "h264_nvenc".into(),
        },
        resolution: ResolutionChoice::Auto,
    };
    let job = jm
        .enqueue_with_tools(
            &file,
            &ProfileRegistry::new(),
            settings,
            Some(&tools),
            None,
            None,
        )
        .await
        .unwrap();

    let mut done: Option<Job> = None;
    for _ in 0..300 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let j = jm.list_jobs().await.into_iter().find(|j| j.id == job.id);
        if let Some(j) = j {
            if matches!(
                j.state,
                JobState::Done | JobState::DoneWithWarnings | JobState::Failed
            ) {
                done = Some(j);
                break;
            }
        }
    }
    let done = done.expect("job finished");
    assert_ne!(done.state, JobState::Failed, "{:?}", done.error);
    let report = done.report.expect("report");
    assert!(PathBuf::from(&report.output_path).exists());
    assert!(
        report.compare.iter().any(|r| r.after == "CPU (fallback)"),
        "{:?}",
        report.compare
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
#[ignore]
async fn blur_preview_renders_frames_and_clip() {
    let tools = ff_core::tools::discover(None).await;
    let paths = ToolPaths {
        ffmpeg: tools.ffmpeg_path().expect("ffmpeg"),
        ffprobe: tools.ffprobe_path().expect("ffprobe"),
        filters: tools.filters.clone(),
    };
    let dir = std::env::temp_dir().join(format!("ff_blur_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("src.mp4");
    let ok = std::process::Command::new(&paths.ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:d=4",
        ])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(&src)
        .status()
        .unwrap();
    assert!(ok.success());

    let media = ff_core::inspect::probe(&tools, &src).await.unwrap();
    let registry = ProfileRegistry::new();
    let settings = ExportSettings {
        profile_id: "tiktok-vertical".into(),
        action: Action::Enhance,
        canvas: Canvas::Ratio9x16,
        fit: Fit::Blur,
        enhance: Some(EnhanceSettings {
            preset: EnhancePreset::CleanUp,
            strength: Strength::Low,
            deblock: false,
            denoise: None,
            sharpen: true,
        }),
        quality: QualityMode::Balanced,
        video_codec: VideoCodecChoice::H264,
        force_cfr: false,
        deinterlace: None,
        audio: AudioChoice::Auto,
        output_dir: None,
        encoder: EncoderChoice::Auto,
        resolution: ResolutionChoice::Auto,
    };
    let samples =
        ff_core::extract_sample_frames(&paths, &src, &dir, "h", &[0.5, 1.5, 2.5, 3.5]).unwrap();
    let res = ff_core::render_preview_sync(
        &paths,
        &src,
        "h",
        &media,
        registry.get_profile("tiktok-vertical").unwrap(),
        &settings,
        &[],
        &samples,
        &dir,
        true,
        4,
        0,
        None,
        |_, _| {},
    )
    .unwrap();

    for f in &res.frames {
        assert!(PathBuf::from(&f.processed_path).exists());
    }
    let clip = res.clip_path.expect("clip rendered");
    assert!(PathBuf::from(&clip).exists());
    assert!(res.estimate.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
