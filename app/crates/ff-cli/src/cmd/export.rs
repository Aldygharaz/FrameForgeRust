use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use clap::Args;

use ff_core::{
    plan::{hash::compute_settings_hash, PlanCtx},
    types::{
        Action, AudioChoice, Canvas, EncoderChoice, EnhancePreset, EnhanceSettings, ExportSettings,
        Fit, Job, JobState, QualityMode, ResolutionChoice, Strength, VideoCodecChoice,
    },
    JobManager,
};

use crate::{
    out,
    paths::{CliCtx, CliError},
};

#[derive(Args, Clone, Debug)]
pub struct ExportFlags {
    /// Destination profile id (e.g. tiktok-vertical, youtube-standard)
    #[arg(long, short = 'p')]
    pub profile: String,

    /// Optimize, or enhance with cleanup filters [default: optimize]
    #[arg(long, value_parser = ["optimize", "enhance"])]
    pub action: Option<String>,

    /// Output aspect/dimensions: keep | 16x9 | 9x16 | 1x1 | 4x5 | WxH (even, 144-4096)
    #[arg(long, default_value = "keep")]
    pub canvas: String,

    /// Fit mode when canvas shape differs: fit | crop | blur
    #[arg(long, default_value = "fit", value_parser = ["fit", "crop", "blur"])]
    pub fit: String,

    /// Target resolution choice: auto | hd | original
    #[arg(long, default_value = "auto", value_parser = ["auto", "hd", "original"])]
    pub resolution: String,

    /// Clean-up strength: off | low | medium | high
    #[arg(long, value_parser = ["off", "low", "medium", "high"])]
    pub cleanup: Option<String>,

    /// Quality mode: balanced | high | small | crf:<0-51> | size:<MB>
    #[arg(long, default_value = "balanced")]
    pub quality: String,

    /// Video codec: h264 | hevc | av1
    #[arg(long, default_value = "h264", value_parser = ["h264", "hevc", "av1"])]
    pub codec: String,

    /// Audio choice: auto | copy | aac:<kbps>
    #[arg(long, default_value = "auto")]
    pub audio: String,

    /// Encoder: auto | cpu | <encoder name>
    #[arg(long)]
    pub encoder: Option<String>,

    /// Apply deinterlacing filter
    #[arg(long)]
    pub deinterlace: bool,

    /// Force constant frame rate output
    #[arg(long)]
    pub cfr: bool,

    /// Output folder (defaults to FrameForge settings output folder)
    #[arg(long, short = 'o')]
    pub out: Option<PathBuf>,

    /// Replace existing exported file with the same output name (never replaces the source)
    #[arg(long)]
    pub replace: bool,
}

pub fn parse_canvas(raw: &str) -> Result<Canvas, CliError> {
    match raw.to_ascii_lowercase().as_str() {
        "keep" => Ok(Canvas::Keep),
        "16x9" => Ok(Canvas::Ratio16x9),
        "9x16" => Ok(Canvas::Ratio9x16),
        "1x1" => Ok(Canvas::Ratio1x1),
        "4x5" => Ok(Canvas::Ratio4x5),
        other => {
            let (w_str, h_str) = other.split_once('x').ok_or_else(|| {
                CliError::bad_input(format!(
                    "Invalid --canvas '{raw}'. Use keep, 16x9, 9x16, 1x1, 4x5, or WxH."
                ))
            })?;
            let w: u32 = w_str
                .parse()
                .map_err(|_| CliError::bad_input(format!("Invalid --canvas width in '{raw}'.")))?;
            let h: u32 = h_str
                .parse()
                .map_err(|_| CliError::bad_input(format!("Invalid --canvas height in '{raw}'.")))?;
            if !(144..=4096).contains(&w)
                || !(144..=4096).contains(&h)
                || !w.is_multiple_of(2)
                || !h.is_multiple_of(2)
            {
                return Err(CliError::bad_input(format!(
                    "Custom canvas size {w}x{h} must use even numbers between 144 and 4096."
                )));
            }
            Ok(Canvas::Custom {
                width: w,
                height: h,
            })
        }
    }
}

pub fn parse_quality(raw: &str) -> Result<QualityMode, CliError> {
    let lower = raw.to_ascii_lowercase();
    match lower.as_str() {
        "balanced" => Ok(QualityMode::Balanced),
        "high" => Ok(QualityMode::High),
        "small" => Ok(QualityMode::Small),
        _ if lower.starts_with("crf:") => {
            let v: u8 = lower[4..].parse().map_err(|_| {
                CliError::bad_input(format!("Invalid CRF value in '--quality {raw}'."))
            })?;
            if v > 51 {
                return Err(CliError::bad_input("CRF must be between 0 and 51."));
            }
            Ok(QualityMode::CustomCrf { crf: v })
        }
        _ if lower.starts_with("size:") => {
            let mb: u32 = lower[5..].parse().map_err(|_| {
                CliError::bad_input(format!("Invalid target size in '--quality {raw}'."))
            })?;
            if mb == 0 {
                return Err(CliError::bad_input("Target size MB must be > 0."));
            }
            Ok(QualityMode::TargetSize { megabytes: mb })
        }
        _ => Err(CliError::bad_input(format!(
            "Invalid --quality '{raw}'. Use balanced, high, small, crf:<0-51>, or size:<MB>."
        ))),
    }
}

pub fn parse_audio(raw: &str) -> Result<AudioChoice, CliError> {
    let lower = raw.to_ascii_lowercase();
    match lower.as_str() {
        "auto" => Ok(AudioChoice::Auto),
        "copy" => Ok(AudioChoice::Copy),
        _ if lower.starts_with("aac:") => {
            let kbps: u32 = lower[4..]
                .parse()
                .map_err(|_| CliError::bad_input(format!("Invalid bitrate in '--audio {raw}'.")))?;
            if !(32..=512).contains(&kbps) {
                return Err(CliError::bad_input(
                    "AAC bitrate must be between 32 and 512 kbps.",
                ));
            }
            Ok(AudioChoice::Aac {
                kbps,
                sample_rate: None,
            })
        }
        _ => Err(CliError::bad_input(format!(
            "Invalid --audio '{raw}'. Use auto, copy, or aac:<kbps>."
        ))),
    }
}

pub fn build_export_settings(
    flags: &ExportFlags,
    ctx: &CliCtx,
) -> Result<ExportSettings, CliError> {
    let canvas = parse_canvas(&flags.canvas)?;
    let quality = parse_quality(&flags.quality)?;
    let audio = parse_audio(&flags.audio)?;

    let fit = match flags.fit.as_str() {
        "fit" => Fit::Fit,
        "crop" => Fit::Crop,
        "blur" => Fit::Blur,
        _ => unreachable!(),
    };

    let resolution = match flags.resolution.as_str() {
        "auto" => ResolutionChoice::Auto,
        "hd" => ResolutionChoice::Hd1080,
        "original" => ResolutionChoice::Original,
        _ => unreachable!(),
    };

    let video_codec = match flags.codec.as_str() {
        "h264" => VideoCodecChoice::H264,
        "hevc" => VideoCodecChoice::Hevc,
        "av1" => VideoCodecChoice::Av1,
        _ => unreachable!(),
    };

    let cleanup_strength = match flags.cleanup.as_deref() {
        None => None,
        Some("off") => None,
        Some("low") => Some(Strength::Low),
        Some("medium") => Some(Strength::Medium),
        Some("high") => Some(Strength::High),
        Some(_) => unreachable!(),
    };

    let action_explicit = flags.action.as_deref();
    let (action, enhance) = match (action_explicit, cleanup_strength) {
        (_, Some(strength)) => (
            Action::Enhance,
            Some(EnhanceSettings {
                preset: EnhancePreset::CleanUp,
                strength,
                deblock: false,
                denoise: None,
                sharpen: false,
            }),
        ),
        (Some("enhance"), None) => (
            Action::Enhance,
            Some(EnhanceSettings {
                preset: EnhancePreset::CleanUp,
                strength: Strength::Low,
                deblock: false,
                denoise: None,
                sharpen: false,
            }),
        ),
        _ => (Action::Optimize, None),
    };

    let encoder = match flags.encoder.as_deref() {
        Some(raw) => match raw.to_ascii_lowercase().as_str() {
            "auto" => ctx.settings.encoder.clone(),
            "cpu" => EncoderChoice::Cpu,
            _ => EncoderChoice::Named {
                name: raw.to_string(),
            },
        },
        None => ctx.settings.encoder.clone(),
    };
    let resolved_encoder = match encoder {
        EncoderChoice::Auto => EncoderChoice::Cpu,
        other => other,
    };

    let output_dir = flags
        .out
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|| Some(ctx.settings.output_dir.clone()));

    Ok(ExportSettings {
        profile_id: flags.profile.clone(),
        action,
        canvas,
        fit,
        enhance,
        quality,
        video_codec,
        force_cfr: flags.cfr,
        deinterlace: if flags.deinterlace { Some(true) } else { None },
        audio,
        output_dir,
        encoder: resolved_encoder,
        resolution,
    })
}

pub async fn run_preview_for_file(
    ctx: &CliCtx,
    tools: &ff_core::types::ToolsStatus,
    file: &Path,
    media: &ff_core::types::MediaInfo,
    profile: &ff_core::profiles::ProfileFile,
    export_settings: &ExportSettings,
    run_scan: bool,
) -> Result<
    (
        ff_core::types::PreviewResult,
        Option<ff_core::types::QualityReport>,
    ),
    CliError,
> {
    let tool_paths = out::tools_to_paths(tools)
        .ok_or_else(|| CliError::tools_missing("FFmpeg or FFprobe not found."))?;
    let source_hash = ff_core::media_cache::source_cache_hash(file, media.size_bytes);
    let (timestamps, _, _) = ff_core::compute_sample_timestamps(media.duration_s);
    let samples = ff_core::extract_sample_frames(
        &tool_paths,
        file,
        &ctx.cache_dir,
        &source_hash,
        &timestamps,
    )
    .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    let quality = if run_scan {
        let tp_c = tool_paths.clone();
        let f_c = file.to_path_buf();
        let m_c = media.clone();
        let s_c = samples.clone();
        let rep = tokio::task::spawn_blocking(move || {
            ff_core::run_quality_scan(&tp_c, &f_c, &m_c, &s_c, None, |_, _| {})
        })
        .await
        .map_err(|e| CliError::from_app_error(ff_core::AppError::internal(e), None))?
        .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;
        Some(rep)
    } else {
        None
    };
    let findings = quality
        .as_ref()
        .map(|q| q.findings.clone())
        .unwrap_or_default();

    let f_c = file.to_path_buf();
    let m_c = media.clone();
    let p_c = profile.clone();
    let es_c = export_settings.clone();
    let c_dir = ctx.cache_dir.clone();
    let pf = ctx.settings.preview_frames;
    let tl = ctx.settings.thread_limit;

    let preview = tokio::task::spawn_blocking(move || {
        ff_core::render_preview_sync(
            &tool_paths,
            &f_c,
            &source_hash,
            &m_c,
            &p_c,
            &es_c,
            &findings,
            &samples,
            &c_dir,
            false,
            pf,
            tl,
            None,
            |_, _| {},
        )
    })
    .await
    .map_err(|e| CliError::from_app_error(ff_core::AppError::internal(e), None))?
    .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;
    Ok((preview, quality))
}

#[allow(clippy::too_many_arguments)]
pub async fn run(
    ctx: &CliCtx,
    inputs: Vec<PathBuf>,
    recursive: bool,
    flags: ExportFlags,
    jobs: Option<u8>,
    dry_run: bool,
    no_preview: bool,
    json: bool,
    quiet: bool,
) -> Result<i32, CliError> {
    let profile = ctx
        .registry
        .get_profile(&flags.profile)
        .ok_or_else(|| CliError::bad_input(format!("Unknown profile: {}", flags.profile)))?
        .clone();

    let export_settings = build_export_settings(&flags, ctx)?;
    let mut app_settings = ctx.settings.clone();
    if flags.replace {
        app_settings.replace_existing = true;
    }
    if let Some(j) = jobs {
        if !(1..=3).contains(&j) {
            return Err(CliError::bad_input("--jobs must be between 1 and 3."));
        }
        app_settings.max_concurrent_jobs = j;
    }
    if let Some(ref out_dir) = flags.out {
        app_settings.output_dir = out_dir.to_string_lossy().to_string();
    }

    let mut tools = ctx.discover_tools().await?;
    // If a named GPU encoder is selected, test hardware encoders first so build_plan sees real pass/fail
    if matches!(export_settings.encoder, EncoderChoice::Named { .. }) {
        if let Some(ff) = tools.ffmpeg_path() {
            tools.encoders = ff_core::retest_encoders(&ff, &tools.encoders).await;
        }
    }

    let files = ff_core::files::expand_video_inputs(&inputs, recursive)
        .map_err(|e| CliError::from_app_error(e, None))?;
    if files.is_empty() {
        return Err(CliError::bad_input("No video files found."));
    }

    // Dry-run path: plan only, write nothing
    if dry_run {
        let mut reserved = HashSet::new();
        let mut exit_code = 0;
        for f in &files {
            let media = match ff_core::inspect::probe(&tools, f).await {
                Ok(m) => m,
                Err(e) => {
                    out::print_error(json, Some(&f.to_string_lossy()), "not_a_video", &e.message);
                    exit_code = 2;
                    continue;
                }
            };
            let entry = ff_core::files::make_file_entry(f, media.clone());
            let hash = if export_settings.enhance.is_some() {
                let mtime = ff_core::media_cache::file_mtime_sec(f);
                Some(compute_settings_hash(
                    &export_settings,
                    media.size_bytes,
                    mtime,
                    app_settings.preview_frames,
                ))
            } else {
                None
            };
            let plan_ctx = PlanCtx {
                reserved_paths: &reserved,
                preview_hash: hash.as_deref(),
                temp_jobs_dir: None,
                app_settings: Some(&app_settings),
            };
            match ff_core::build_plan(&entry, &profile, &export_settings, &tools, &plan_ctx) {
                Ok(built) => {
                    reserved.insert(PathBuf::from(&built.summary.output_path));
                    if json {
                        out::print_json(&built.summary);
                    } else if !quiet {
                        out::print_plan_summary(&built.summary);
                    }
                }
                Err(e) => {
                    out::print_error(json, Some(&f.to_string_lossy()), "plan_failed", &e.message);
                    exit_code = 2;
                }
            }
        }
        return Ok(exit_code);
    }

    // Ensure output directory exists when writing real exports
    let out_dir_path = Path::new(&app_settings.output_dir);
    if !app_settings.output_dir.trim().is_empty() {
        std::fs::create_dir_all(out_dir_path)
            .map_err(|e| CliError::from_app_error(ff_core::AppError::from(e), None))?;
    }
    let cache_jobs_dir = ctx.cache_dir.join("jobs");
    let _ = std::fs::create_dir_all(&cache_jobs_dir);

    let total_files = files.len();
    let job_file_names = Arc::new(std::sync::Mutex::new(
        HashMap::<String, (usize, String)>::new(),
    ));
    let names_for_emit = job_file_names.clone();
    let is_json = json;
    let is_quiet = quiet;

    let emit: ff_core::jobs::JobEmitter = Arc::new(move |job: &Job| {
        if matches!(
            job.state,
            JobState::Preparing | JobState::Encoding | JobState::Validating
        ) {
            if is_json {
                let payload = serde_json::json!({
                    "event": "progress",
                    "job_id": job.id,
                    "file": job.source_path,
                    "stage": job.stage_line,
                    "progress": job.progress,
                    "speed": job.speed,
                    "eta_s": job.eta_s,
                });
                out::print_json(&payload);
            } else if !is_quiet {
                let (idx, src) = names_for_emit
                    .lock()
                    .ok()
                    .and_then(|m| m.get(&job.id).cloned())
                    .unwrap_or_else(|| (1, job.source_stem.clone()));
                out::print_progress_line(idx, total_files, &src, job);
            }
        } else if matches!(
            job.state,
            JobState::Done | JobState::DoneWithWarnings | JobState::Failed | JobState::Cancelled
        ) && is_json
        {
            let payload = serde_json::json!({
                "event": "done",
                "job": job,
            });
            out::print_json(&payload);
        }
    });

    let jm = Arc::new(JobManager::new(
        app_settings.max_concurrent_jobs as usize,
        tools.ffmpeg_path().unwrap(),
        tools.ffprobe_path().unwrap(),
        cache_jobs_dir,
        emit,
    ));
    jm.set_app_settings(app_settings.clone());
    jm.set_tools(tools.clone());

    let mut bad_input = false;
    let mut queued_ids = Vec::new();

    for (idx, f) in files.iter().enumerate() {
        let media = match ff_core::inspect::probe(&tools, f).await {
            Ok(m) => m,
            Err(e) => {
                out::print_error(json, Some(&f.to_string_lossy()), "not_a_video", &e.message);
                bad_input = true;
                continue;
            }
        };

        let mut entry = ff_core::files::make_file_entry(f, media.clone());
        let preview_hash = if export_settings.enhance.is_some() {
            if no_preview {
                out::print_warning(json, quiet, "skipping preview check (--no-preview).");
                let mtime = ff_core::media_cache::file_mtime_sec(f);
                Some(compute_settings_hash(
                    &export_settings,
                    media.size_bytes,
                    mtime,
                    app_settings.preview_frames,
                ))
            } else {
                let (res, quality) =
                    run_preview_for_file(ctx, &tools, f, &media, &profile, &export_settings, true)
                        .await?;
                if !json && !quiet {
                    println!("Preview frames for {}:", entry.name);
                    for (idx, pf) in res.frames.iter().enumerate() {
                        println!(
                            "  [{}] {:.2}s  {} -> {}",
                            idx + 1,
                            pf.time_s,
                            pf.original_path,
                            pf.processed_path
                        );
                    }
                }
                // Export with the same findings the preview used.
                entry.quality = quality;
                Some(res.settings_hash)
            }
        } else {
            None
        };

        match jm
            .enqueue_with_tools(
                &entry,
                &ctx.registry,
                export_settings.clone(),
                Some(&tools),
                preview_hash.as_deref(),
                Some(&app_settings),
            )
            .await
        {
            Ok(job) => {
                if let Ok(mut map) = job_file_names.lock() {
                    map.insert(job.id.clone(), (idx + 1, entry.name.clone()));
                }
                queued_ids.push(job.id);
            }
            Err(e) => {
                out::print_error(
                    json,
                    Some(&f.to_string_lossy()),
                    "enqueue_failed",
                    &e.message,
                );
                bad_input = true;
            }
        }
    }

    if queued_ids.is_empty() {
        return Ok(if bad_input { 2 } else { 0 });
    }

    // Ctrl+C watcher: cancel all active jobs cleanly, exit 130 (second Ctrl+C forces exit at once)
    let cancelled = Arc::new(AtomicBool::new(false));
    let jm_ctrl = jm.clone();
    let cancelled_ctrl = cancelled.clone();
    let is_json_ctrl = json;
    tokio::spawn(async move {
        let mut first_done = false;
        loop {
            #[cfg(windows)]
            let sig = async {
                let mut brk = tokio::signal::windows::ctrl_break().ok();
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {},
                    _ = async {
                        if let Some(ref mut b) = brk {
                            let _ = b.recv().await;
                        } else {
                            std::future::pending::<()>().await;
                        }
                    } => {},
                }
            };
            #[cfg(not(windows))]
            let sig = tokio::signal::ctrl_c();

            let _ = sig.await;
            if first_done {
                std::process::exit(130);
            }
            first_done = true;
            cancelled_ctrl.store(true, Ordering::SeqCst);
            if !is_json_ctrl {
                out::clear_progress_line();
                eprintln!("Cancelling active exports...");
            }
            let current_jobs = jm_ctrl.list_jobs().await;
            for j in current_jobs {
                if matches!(
                    j.state,
                    JobState::Queued
                        | JobState::Preparing
                        | JobState::Encoding
                        | JobState::Validating
                ) {
                    let _ = jm_ctrl.cancel_job(&j.id).await;
                }
            }
        }
    });

    // Wait for all jobs to reach terminal states
    loop {
        let current = jm.list_jobs().await;
        let all_terminal = current.iter().all(|j| {
            matches!(
                j.state,
                JobState::Done
                    | JobState::DoneWithWarnings
                    | JobState::Failed
                    | JobState::Cancelled
            )
        });
        if all_terminal {
            break;
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }

    if !json && !quiet {
        out::clear_progress_line();
    }

    if cancelled.load(Ordering::SeqCst) {
        if !json && !quiet {
            println!("Cancelled");
        }
        return Ok(130);
    }

    let final_jobs = jm.list_jobs().await;
    let mut ok_count = 0usize;
    let mut fail_count = 0usize;
    let mut total_bytes = 0u64;

    for j in &final_jobs {
        if !json && !quiet {
            out::print_job_result(j);
        }
        match j.state {
            JobState::Done | JobState::DoneWithWarnings => {
                ok_count += 1;
                if let Some(ref r) = j.report {
                    total_bytes += r.output_size;
                }
            }
            JobState::Failed => {
                fail_count += 1;
            }
            JobState::Cancelled => {
                fail_count += 1;
            }
            _ => {}
        }
    }

    if !json && !quiet {
        println!(
            "{ok_count} exported · {fail_count} failed · {} total",
            out::format_bytes(total_bytes)
        );
    }

    if fail_count > 0 {
        Ok(1)
    } else if bad_input {
        Ok(2)
    } else {
        Ok(0)
    }
}
