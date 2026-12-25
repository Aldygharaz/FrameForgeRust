use std::path::PathBuf;

use crate::{
    cmd::export::{build_export_settings, run_preview_for_file, ExportFlags},
    out,
    paths::{CliCtx, CliError},
};

pub async fn run(
    ctx: &CliCtx,
    file: PathBuf,
    flags: ExportFlags,
    json: bool,
    quiet: bool,
) -> Result<i32, CliError> {
    if !file.is_file() {
        return Err(CliError::bad_input(format!(
            "File not found: {}",
            file.display()
        )));
    }
    let profile = ctx
        .registry
        .get_profile(&flags.profile)
        .ok_or_else(|| CliError::bad_input(format!("Unknown profile: {}", flags.profile)))?
        .clone();

    let tools = ctx.discover_tools().await?;
    let media = ff_core::inspect::probe(&tools, &file)
        .await
        .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    let export_settings = build_export_settings(&flags, ctx)?;
    let (res, _) =
        run_preview_for_file(ctx, &tools, &file, &media, &profile, &export_settings, true).await?;

    if json {
        out::print_json(&res);
        return Ok(0);
    }
    if quiet {
        return Ok(0);
    }

    println!(
        "Preview ({}) settings_hash={}",
        file.display(),
        res.settings_hash
    );
    for (idx, frame) in res.frames.iter().enumerate() {
        println!(
            "  [{}] {:.2}s  original={}  processed={}",
            idx + 1,
            frame.time_s,
            frame.original_path,
            frame.processed_path
        );
    }

    Ok(0)
}
