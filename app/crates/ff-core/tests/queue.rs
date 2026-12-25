//! The export queue without FFmpeg: the tool paths point nowhere.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ff_core::types::*;
use ff_core::{JobManager, ProfileRegistry};

#[tokio::test]
async fn queued_job_can_be_cancelled_and_a_broken_one_fails() {
    let dir = std::env::temp_dir().join(format!("ff_queue_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let media = MediaInfo {
        video: Some(VideoInfo {
            codec: "h264".into(),
            codec_label: "H.264".into(),
            profile: None,
            level: None,
            width: 640,
            height: 360,
            display_width: 640,
            display_height: 360,
            orientation: Orientation::Horizontal,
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
        duration_s: Some(2.0),
        ..Default::default()
    };
    let file = ff_core::files::make_file_entry(Path::new("missing.mp4"), media);
    let jobs = JobManager::new(
        1,
        dir.join("no-ffmpeg"),
        dir.join("no-ffprobe"),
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
        encoder: EncoderChoice::Auto,
        resolution: ResolutionChoice::Auto,
    };
    let profiles = ProfileRegistry::new();
    let first = jobs
        .enqueue(&file, &profiles, settings.clone())
        .await
        .unwrap();
    let second = jobs.enqueue(&file, &profiles, settings).await.unwrap();
    assert_ne!(first.plan.output_path, second.plan.output_path);
    jobs.cancel_job(&second.id).await.unwrap();

    let mut states = Vec::new();
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        states = jobs.list_jobs().await.iter().map(|j| j.state).collect();
        if states[0] == JobState::Failed {
            break;
        }
    }
    assert_eq!(states, [JobState::Failed, JobState::Cancelled]);
    let _ = std::fs::remove_dir_all(&dir);
}
