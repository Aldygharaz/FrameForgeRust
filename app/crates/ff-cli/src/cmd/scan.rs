use std::path::PathBuf;

use crate::{
    out,
    paths::{CliCtx, CliError},
};

pub async fn run(ctx: &CliCtx, file: PathBuf, json: bool, quiet: bool) -> Result<i32, CliError> {
    let tools = ctx.discover_tools().await?;
    if !file.is_file() {
        return Err(CliError::bad_input(format!(
            "File not found: {}",
            file.display()
        )));
    }
    let tool_paths = out::tools_to_paths(&tools)
        .ok_or_else(|| CliError::tools_missing("FFmpeg or FFprobe not found."))?;

    let media = ff_core::inspect::probe(&tools, &file)
        .await
        .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    let (timestamps, _, _) = ff_core::compute_sample_timestamps(media.duration_s);
    let source_hash = ff_core::media_cache::source_cache_hash(&file, media.size_bytes);
    let samples = ff_core::extract_sample_frames(
        &tool_paths,
        &file,
        &ctx.cache_dir,
        &source_hash,
        &timestamps,
    )
    .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    let file_for_scan = file.clone();
    let media_for_scan = media.clone();
    let report = tokio::task::spawn_blocking(move || {
        ff_core::run_quality_scan(
            &tool_paths,
            &file_for_scan,
            &media_for_scan,
            &samples,
            None,
            |_, _| {},
        )
    })
    .await
    .map_err(|e| CliError::from_app_error(ff_core::AppError::internal(e), None))?
    .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    if json {
        out::print_json(&report);
        return Ok(0);
    }
    if quiet {
        return Ok(0);
    }

    let name = file
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file.display().to_string());
    println!("{name}  visual scan:");
    if report.findings.is_empty() {
        println!("  No visual issues detected.");
    } else {
        for f in &report.findings {
            let conf = match f.confidence {
                ff_core::types::Confidence::Low => "low",
                ff_core::types::Confidence::Medium => "medium",
                ff_core::types::Confidence::High => "high",
            };
            println!("  {} (confidence: {conf}): {}", f.title, f.detail);
        }
    }
    if !report.unavailable.is_empty() {
        println!("  Unavailable checks:");
        for u in &report.unavailable {
            println!("    - {}: {}", u.id, u.reason);
        }
    }

    Ok(0)
}
