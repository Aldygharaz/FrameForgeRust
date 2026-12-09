use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use ff_core::{
    types::{
        Action, AudioChoice, Canvas, EncoderChoice, ExportSettings, Fit, JobState, QualityMode,
        ResolutionChoice, VideoCodecChoice,
    },
    JobManager, ProfileRegistry,
};

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_frameforge-cli")
}

fn testdata(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name)
}

fn temp_dir(prefix: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("{prefix}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn cli_check_single_vertical_mp4() {
    let out = Command::new(cli_bin())
        .args([
            "--no-settings",
            "check",
            testdata("h264_1080x1920_30_vertical.mp4").to_str().unwrap(),
            "-p",
            "tiktok-vertical",
        ])
        .output()
        .expect("run frameforge-cli");
    assert!(
        out.status.success(),
        "expected exit 0, got {:?}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("TikTok"), "stdout: {stdout}");
}

#[test]
fn cli_check_json_lines() {
    let out = Command::new(cli_bin())
        .args([
            "--no-settings",
            "--json",
            "check",
            testdata("h264_1080x1920_30_vertical.mp4").to_str().unwrap(),
            "-p",
            "tiktok-vertical",
        ])
        .output()
        .expect("run frameforge-cli");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert!(!lines.is_empty());
    for line in lines {
        let v: serde_json::Value = serde_json::from_str(line).expect("valid json line");
        assert!(v.get("readiness").is_some(), "missing readiness in {line}");
    }
}

#[test]
fn cli_check_bad_inputs_return_2() {
    let bad_file = Command::new(cli_bin())
        .args([
            "--no-settings",
            "check",
            testdata("not_a_video.mp4").to_str().unwrap(),
        ])
        .output()
        .expect("run frameforge-cli");
    assert_eq!(bad_file.status.code(), Some(2));

    let bad_profile = Command::new(cli_bin())
        .args([
            "--no-settings",
            "check",
            testdata("h264_1080x1920_30_vertical.mp4").to_str().unwrap(),
            "-p",
            "nope",
        ])
        .output()
        .expect("run frameforge-cli");
    assert_eq!(bad_profile.status.code(), Some(2));

    let corrupt = testdata("corrupt_truncated.mp4");
    if corrupt.is_file() {
        let corrupt_out = Command::new(cli_bin())
            .args(["--no-settings", "check", corrupt.to_str().unwrap()])
            .output()
            .expect("run frameforge-cli on corrupt");
        assert_eq!(corrupt_out.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&corrupt_out.stderr);
        assert!(
            stderr.contains("This file looks damaged or incomplete."),
            "unexpected stderr for corrupt file: {stderr}"
        );
    }
}

#[test]
fn cli_check_folder_skips_non_video() {
    let dir = temp_dir("ffcli_folder");
    std::fs::copy(
        testdata("h264_1080x1920_30_vertical.mp4"),
        dir.join("a_clip.mp4"),
    )
    .unwrap();
    std::fs::copy(testdata("h264_720p25.mov"), dir.join("b_clip.mov")).unwrap();
    std::fs::write(dir.join("notes.txt"), b"ignore me").unwrap();

    let out = Command::new(cli_bin())
        .args([
            "--no-settings",
            "check",
            dir.to_str().unwrap(),
            "-p",
            "tiktok-vertical",
        ])
        .output()
        .expect("run frameforge-cli");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a_clip.mp4"), "stdout: {stdout}");
    assert!(stdout.contains("b_clip.mov"), "stdout: {stdout}");
    assert!(!stdout.contains("notes.txt"), "stdout: {stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_export_hd_and_dry_run() {
    let dry_dir = temp_dir("ffcli_dry");
    let dry = Command::new(cli_bin())
        .args([
            "--no-settings",
            "export",
            testdata("h264_720p25.mov").to_str().unwrap(),
            "-p",
            "tiktok-vertical",
            "--canvas",
            "9x16",
            "--resolution",
            "hd",
            "--dry-run",
            "-o",
            dry_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run dry-run");
    assert!(
        dry.status.success(),
        "dry stderr: {}",
        String::from_utf8_lossy(&dry.stderr)
    );
    assert_eq!(
        std::fs::read_dir(&dry_dir).unwrap().count(),
        0,
        "dry-run must leave output dir empty"
    );
    let _ = std::fs::remove_dir_all(&dry_dir);

    let out_dir = temp_dir("ffcli_hd");
    let exp = Command::new(cli_bin())
        .args([
            "--no-settings",
            "export",
            testdata("h264_720p25.mov").to_str().unwrap(),
            "-p",
            "tiktok-vertical",
            "--canvas",
            "9x16",
            "--resolution",
            "hd",
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run hd export");
    let stdout = String::from_utf8_lossy(&exp.stdout);
    assert!(
        exp.status.success(),
        "hd export failed: {}\nstderr: {}",
        stdout,
        String::from_utf8_lossy(&exp.stderr)
    );

    let expected_name = "h264_720p25_tiktok-vertical_1080x1920.mp4";
    let exported = out_dir.join(expected_name);
    assert!(exported.is_file(), "missing {}", exported.display());
    assert!(!exported.to_string_lossy().contains(".mov_"));
    let leftover_ffpart = std::fs::read_dir(&out_dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".ffpart"));
    assert!(!leftover_ffpart, "no .ffpart may remain");

    // Verify real probed dimensions & codec
    let rt = tokio::runtime::Runtime::new().unwrap();
    let probe = rt.block_on(async {
        let tools = ff_core::tools::discover(None).await;
        ff_core::inspect::probe(&tools, &exported).await.unwrap()
    });
    let v = probe.video.unwrap();
    assert_eq!((v.display_width, v.display_height), (1080, 1920));
    assert!(v.codec.to_lowercase().contains("264"));
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn cli_export_cleanup_auto_preview() {
    let out_dir = temp_dir("ffcli_cleanup");
    let exp = Command::new(cli_bin())
        .args([
            "--no-settings",
            "export",
            testdata("h264_720p25.mov").to_str().unwrap(),
            "-p",
            "tiktok-vertical",
            "--canvas",
            "9x16",
            "--resolution",
            "hd",
            "--cleanup",
            "low",
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("run cleanup export");
    let stdout = String::from_utf8_lossy(&exp.stdout);
    assert!(
        exp.status.success(),
        "cleanup export failed: {stdout}\nstderr: {}",
        String::from_utf8_lossy(&exp.stderr)
    );
    assert!(
        stdout.contains("Preview frames"),
        "should run preview: {stdout}"
    );
    assert!(
        stdout.contains("Verified"),
        "should print Verified: {stdout}"
    );
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_4k_export_removes_ffpart() {
    let src = testdata("h264_2160p30.mp4");
    if !src.is_file() {
        return;
    }
    let out_dir = temp_dir("ffcli_cancel4k");
    let tools = ff_core::tools::discover(None).await;
    let media = ff_core::inspect::probe(&tools, &src).await.unwrap();
    let entry = ff_core::files::make_file_entry(&src, media);
    let reg = ProfileRegistry::new();
    let jm = JobManager::new(
        1,
        tools.ffmpeg_path().unwrap(),
        tools.ffprobe_path().unwrap(),
        out_dir.join("jobs"),
        Arc::new(|_| {}),
    );
    jm.set_tools(tools);
    let es = ExportSettings {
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
        output_dir: Some(out_dir.to_string_lossy().to_string()),
        encoder: EncoderChoice::Cpu,
        resolution: ResolutionChoice::Auto,
    };
    let job = jm.enqueue(&entry, &reg, es).await.unwrap();
    tokio::time::sleep(Duration::from_millis(800)).await;
    jm.cancel_job(&job.id).await.unwrap();

    for _ in 0..50 {
        let jobs = jm.list_jobs().await;
        if jobs[0].state == JobState::Cancelled {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let jobs = jm.list_jobs().await;
    assert_eq!(jobs[0].state, JobState::Cancelled);
    let has_ffpart = std::fs::read_dir(&out_dir).unwrap().flatten().any(|e| {
        Path::new(&e.file_name())
            .extension()
            .and_then(|s| s.to_str())
            == Some("ffpart")
    });
    assert!(!has_ffpart, "cancelled job must clean up .ffpart");
    let _ = std::fs::remove_dir_all(&out_dir);
}
