//! Phase 6E regression tests (Claude audit 2026-12-08).
//! Each test reproduces one bug found in the audit. Before the fix they FAIL; after the fix they must PASS.
//! Run from app/:  cargo test -p ff-core --test audit_repro -- --include-ignored --test-threads=1
//! (The #[ignore] ones need FFmpeg on PATH and app/testdata/.)
use ff_core::types::*;
use ff_core::*;
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};

fn td(n: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(n)
}

fn settings(profile: &str, out: &str) -> ExportSettings {
    ExportSettings {
        profile_id: profile.into(),
        action: Action::Optimize,
        canvas: Canvas::Keep,
        fit: Fit::Fit,
        enhance: None,
        quality: QualityMode::Balanced,
        video_codec: VideoCodecChoice::H264,
        force_cfr: false,
        deinterlace: None,
        audio: AudioChoice::Auto,
        output_dir: Some(out.into()),
        encoder: EncoderChoice::Auto,
        resolution: ResolutionChoice::Auto,
    }
}

async fn file_entry(tools: &ToolsStatus, name: &str) -> FileEntry {
    let p = td(name);
    let media = ff_core::inspect::probe(tools, &p).await.expect("probe");
    FileEntry {
        id: name.into(),
        path: p.to_string_lossy().into(),
        name: name.into(),
        stem: name.split('.').next().unwrap().into(),
        size_bytes: media.size_bytes,
        state: FileState::Ready,
        thumb_path: None,
        poster_path: None,
        media: Some(media),
        quality: None,
        error: None,
    }
}

async fn wait_all(jm: &JobManager) -> Vec<Job> {
    for _ in 0..600 {
        let j = jm.list_jobs().await;
        if j.iter().all(|j| {
            matches!(
                j.state,
                JobState::Done
                    | JobState::DoneWithWarnings
                    | JobState::Failed
                    | JobState::Cancelled
            )
        }) {
            return j;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!("timeout");
}

fn mk_jm(tools: &ToolsStatus, tmp: &std::path::Path, s: AppSettings) -> JobManager {
    let jm = JobManager::new(
        s.max_concurrent_jobs as usize,
        tools.ffmpeg_path().unwrap(),
        tools.ffprobe_path().unwrap(),
        tmp.join("jobs"),
        Arc::new(|_j: &Job| {}),
    );
    jm.set_app_settings(s);
    jm
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn bug_user_profile_export_fails() {
    let tools = ff_core::tools::discover(None).await;
    let tmp = std::env::temp_dir().join(format!("ffaudit_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut reg = ProfileRegistry::new();
    let base = serde_json::to_value(reg.get_profile("tiktok-vertical").unwrap()).unwrap();
    let mut v = base.clone();
    v["id"] = "my-client".into();
    v["name"] = "My client".into();
    reg.import_profile(&v.to_string(), None).expect("import");
    let s = AppSettings {
        output_dir: tmp.to_string_lossy().into(),
        ..Default::default()
    };
    let jm = mk_jm(&tools, &tmp, s.clone());
    let f = file_entry(&tools, "h264_720p25.mov").await;
    jm.enqueue_with_preview(
        &f,
        &reg,
        settings("my-client", &tmp.to_string_lossy()),
        None,
        Some(&s),
    )
    .await
    .expect("enqueue ok");
    let jobs = wait_all(&jm).await;
    println!(
        "USER PROFILE JOB: state={:?} err={:?}",
        jobs[0].state,
        jobs[0].error.as_ref().map(|e| e.message.clone())
    );
    assert!(
        matches!(jobs[0].state, JobState::Done | JobState::DoneWithWarnings),
        "export with imported profile must succeed"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn bug_replace_existing_second_job() {
    let tools = ff_core::tools::discover(None).await;
    let tmp = std::env::temp_dir().join(format!("ffaudit_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let reg = ProfileRegistry::new();
    let s = AppSettings {
        output_dir: tmp.to_string_lossy().into(),
        replace_existing: true,
        max_concurrent_jobs: 1,
        ..Default::default()
    };
    let jm = mk_jm(&tools, &tmp, s.clone());
    let f = file_entry(&tools, "h264_720p25.mov").await;
    let a = jm
        .enqueue_with_preview(
            &f,
            &reg,
            settings("tiktok-vertical", &tmp.to_string_lossy()),
            None,
            Some(&s),
        )
        .await
        .unwrap();
    let b = jm
        .enqueue_with_preview(
            &f,
            &reg,
            settings("tiktok-vertical", &tmp.to_string_lossy()),
            None,
            Some(&s),
        )
        .await
        .unwrap();
    println!(
        "A planned {}  B planned {}",
        a.plan.output_path, b.plan.output_path
    );
    let jobs = wait_all(&jm).await;
    for j in &jobs {
        println!(
            "job {} state={:?} err={:?}",
            j.plan.output_name,
            j.state,
            j.error.as_ref().map(|e| e.message.clone())
        );
    }
    for e in std::fs::read_dir(&tmp).unwrap().flatten() {
        println!("  out: {:?}", e.file_name());
    }
    assert!(jobs
        .iter()
        .all(|j| matches!(j.state, JobState::Done | JobState::DoneWithWarnings)));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn bug_named_gpu_encoder_dropped_when_encoders_empty() {
    let real = ff_core::tools::discover(None).await;
    let f = file_entry(&real, "h264_720p25.mov").await;
    let reg = ProfileRegistry::new();
    let profile = reg.get_profile("tiktok-vertical").unwrap();
    let mut s = AppSettings {
        encoder: EncoderChoice::Named {
            name: "h264_nvenc".into(),
        },
        ..Default::default()
    };
    let tmp = std::env::temp_dir().join(format!("ffaudit_gpu_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let mut es = settings("tiktok-vertical", &tmp.to_string_lossy());
    es.canvas = Canvas::Ratio9x16;
    let mut fake_passed = real.clone();
    fake_passed.encoders = vec![EncoderInfo {
        name: "h264_nvenc".into(),
        codec: "h264".into(),
        kind: EncoderKind::Nvenc,
        smoke_test: SmokeTest::Passed,
    }];
    let r = HashSet::new();
    let ctx = PlanCtx {
        reserved_paths: &r,
        preview_hash: None,
        temp_jobs_dir: None,
        app_settings: Some(&s),
    };
    // what the UI plan (commands::build_plan) sees: real encoder list where NVENC passed
    let ui = build_plan(&f, profile, &es, &fake_passed, &ctx).unwrap();
    // what JobManager now plans & stores when tools have been discovered on JobManager
    s.output_dir = tmp.to_string_lossy().into();
    let jm = mk_jm(&real, &tmp, s.clone());
    jm.set_tools(fake_passed);
    let enq = jm
        .enqueue_with_preview(&f, &reg, es, None, Some(&s))
        .await
        .expect("enqueue");
    let job_plan = jm.get_built_plan(&enq.id).await.expect("stored built plan");
    let ui_nv = ui.passes.iter().flatten().any(|a| a.contains("nvenc"));
    let job_nv = job_plan
        .passes
        .iter()
        .flatten()
        .any(|a| a.contains("nvenc"));
    let _ = jm.cancel_job(&enq.id).await;
    let _ = std::fs::remove_dir_all(&tmp);
    println!(
        "UI plan uses nvenc={ui_nv}; job plan uses nvenc={job_nv}; job warnings={:?}",
        job_plan.summary.warnings
    );
    assert!(ui_nv, "UI plan should select h264_nvenc");
    assert_eq!(
        ui_nv, job_nv,
        "job must use the same encoder the UI plan promised"
    );
}

#[test]
fn bug_long_unicode_name_panics() {
    let stem = "Video lucu banget 😂😂 ".repeat(12); // typical downloaded TikTok title
    let out = std::path::Path::new("C:\\Users\\user\\Videos\\FrameForge");
    for extra in 0..27 {
        let s = format!("{}{}", "a".repeat(extra), stem);
        let r = std::panic::catch_unwind(|| {
            ff_core::plan::naming::resolve_output_path(
                &s,
                "tiktok-vertical",
                1080,
                1920,
                out,
                std::path::Path::new("x.mp4"),
                &std::collections::HashSet::new(),
                false,
            )
        });
        assert!(
            r.is_ok(),
            "resolve_output_path must never panic on long Unicode names (offset {extra})"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
#[ignore]
async fn bug_queue_lost_wakeup_stress() {
    let tools = ff_core::tools::discover(None).await;
    let tmp = std::env::temp_dir().join(format!("ffaudit_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();
    let src = tmp.join("src.mov");
    std::fs::copy(td("h264_720p25.mov"), &src).unwrap();
    let media = ff_core::inspect::probe(&tools, &src).await.unwrap();
    let f = FileEntry {
        id: "s".into(),
        path: src.to_string_lossy().into(),
        name: "src".into(),
        stem: "src".into(),
        size_bytes: media.size_bytes,
        state: FileState::Ready,
        thumb_path: None,
        poster_path: None,
        media: Some(media),
        quality: None,
        error: None,
    };
    let reg = ProfileRegistry::new();
    let s = AppSettings {
        output_dir: tmp.to_string_lossy().into(),
        max_concurrent_jobs: 1,
        ..Default::default()
    };
    let jm = mk_jm(&tools, &tmp, s.clone());
    // make every job fail instantly at the probe step so the dispatcher keeps hitting the limit
    std::fs::rename(&src, tmp.join("gone.mov")).ok();
    let n = 3000;
    // enqueue needs plan only (no disk access to source), so it still works
    for _ in 0..n {
        let _ = jm
            .enqueue_with_preview(
                &f,
                &reg,
                settings("tiktok-vertical", &tmp.to_string_lossy()),
                None,
                Some(&s),
            )
            .await;
    }
    let mut last = usize::MAX;
    let mut same = 0;
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let q = jm
            .list_jobs()
            .await
            .iter()
            .filter(|j| j.state == JobState::Queued)
            .count();
        if q == 0 {
            println!("all {n} jobs left the queue, no stall this run");
            break;
        }
        if q == last {
            same += 1;
        } else {
            same = 0;
            last = q;
        }
        if same >= 10 {
            println!("QUEUE STALLED with {q} jobs still Queued and nothing running");
            panic!("stall");
        }
    }
}
