use std::io::{self, Write};

use serde::Serialize;

use ff_core::types::{Job, JobState, PlanSummary, Readiness, ToolPaths, ToolsStatus};

pub fn print_json<T: Serialize>(val: &T) {
    if let Ok(line) = serde_json::to_string(val) {
        println!("{line}");
    }
}

pub fn print_error(json: bool, file: Option<&str>, code: &str, message: &str) {
    if json {
        let payload = serde_json::json!({
            "event": "error",
            "file": file,
            "code": code,
            "message": message,
        });
        eprintln!("{payload}");
    } else if let Some(f) = file {
        eprintln!("{f}: {message}");
    } else {
        eprintln!("Error: {message}");
    }
}

pub fn print_warning(json: bool, quiet: bool, message: &str) {
    if !json && !quiet {
        eprintln!("Warning: {message}");
    }
}

pub fn readiness_label(r: Readiness) -> &'static str {
    match r {
        Readiness::Ready => "Ready",
        Readiness::ReadyWithNotes => "Ready, notes",
        Readiness::Uploadable => "Uploadable",
        Readiness::NeedsChanges => "Needs changes",
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_eta(secs: u32) -> String {
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

pub fn print_progress_line(index: usize, total: usize, source_name: &str, job: &Job) {
    let pct = job
        .progress
        .map(|p| format!("{:.0}%", (p * 100.0).clamp(0.0, 100.0)))
        .unwrap_or_else(|| "0%".into());
    let speed = job
        .speed
        .map(|s| format!("{s:.1}x"))
        .unwrap_or_else(|| "-.-x".into());
    let eta = job
        .eta_s
        .map(|s| format!("ETA {}", format_eta(s)))
        .unwrap_or_else(|| "ETA --:--".into());
    print!(
        "\r[{index}/{total}] {source_name} -> {}   {} {pct}  {speed}  {eta}    ",
        job.plan.output_name, job.stage_line
    );
    let _ = io::stdout().flush();
}

pub fn clear_progress_line() {
    print!("\r{}\r", " ".repeat(100));
    let _ = io::stdout().flush();
}

pub fn print_plan_summary(plan: &PlanSummary) {
    println!(
        "Plan: {}  ({}x{})",
        plan.output_path, plan.target_width, plan.target_height
    );
    for b in &plan.bullets {
        println!("  - {b}");
    }
    if let Some(est) = &plan.estimate {
        let basis = match est.basis {
            ff_core::types::EstimateBasis::SourceSize => "source size",
            ff_core::types::EstimateBasis::PreviewEncode => "measured",
            ff_core::types::EstimateBasis::ProfileBitrate => "rate control",
        };
        println!(
            "  Estimated size: {} - {} ({basis})",
            format_bytes(est.low_bytes),
            format_bytes(est.high_bytes)
        );
    }
    for w in &plan.warnings {
        println!("  Note: {w}");
    }
}

pub fn print_job_result(job: &Job) {
    let status = match job.state {
        JobState::Done => "Verified",
        JobState::DoneWithWarnings => "Verified with notes",
        JobState::Failed => {
            let msg = job
                .error
                .as_ref()
                .map(|e| e.message.as_str())
                .unwrap_or("Export failed");
            println!("Failed: {msg}  {}", job.source_path);
            return;
        }
        JobState::Cancelled => "Cancelled",
        _ => "Unknown",
    };
    let size_part = job
        .report
        .as_ref()
        .map(|r| format!(" ({})", format_bytes(r.output_size)))
        .unwrap_or_default();
    println!("{status:<20} {}{size_part}", job.plan.output_path);
}

pub fn tools_to_paths(tools: &ToolsStatus) -> Option<ToolPaths> {
    Some(ToolPaths {
        ffmpeg: tools.ffmpeg_path()?,
        ffprobe: tools.ffprobe_path()?,
        filters: tools.filters.clone(),
    })
}
