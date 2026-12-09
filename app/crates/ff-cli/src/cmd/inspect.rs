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

    let media = ff_core::inspect::probe(&tools, &file)
        .await
        .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;

    if json {
        out::print_json(&media);
        return Ok(0);
    }
    if quiet {
        return Ok(0);
    }

    let name = file
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file.display().to_string());
    let dur = media
        .duration_s
        .map(|d| format!("{d:.2}s"))
        .unwrap_or_else(|| "Unknown".into());
    println!(
        "{name}  {}  {dur}  {}",
        media.container.as_deref().unwrap_or("Unknown"),
        out::format_bytes(media.size_bytes)
    );
    println!(
        "  Faststart: {}",
        match media.faststart {
            Some(true) => "Yes (moov at front)",
            Some(false) => "No",
            None => "Unknown / N/A",
        }
    );

    if let Some(v) = &media.video {
        let fps = v
            .fps_nominal
            .as_ref()
            .or(v.fps_avg.as_ref())
            .map(|r| format!("{:.2} fps", r.num as f64 / r.den.max(1) as f64))
            .unwrap_or_else(|| "Unknown".into());
        println!(
            "  Video:     {} ({})  {}x{} (display {}x{}, DAR {})",
            v.codec,
            v.profile.as_deref().unwrap_or("Unknown"),
            v.width,
            v.height,
            v.display_width,
            v.display_height,
            v.dar_label.as_deref().unwrap_or("Unknown")
        );
        println!(
            "             {fps} ({:?})  {}  {}  {}-bit  {:?}  {:?}",
            v.is_vfr,
            v.pix_fmt.as_deref().unwrap_or("Unknown"),
            v.bitrate
                .map(|b| format!("{} kbps", b / 1000))
                .unwrap_or_else(|| "Unknown bitrate".into()),
            v.bit_depth.unwrap_or(8),
            v.dynamic_range,
            v.scan
        );
    }
    if let Some(a) = media.audio.first() {
        println!(
            "  Audio:     {}  {} Hz  {} ch  {}",
            a.codec,
            a.sample_rate
                .map(|r| r.to_string())
                .unwrap_or_else(|| "Unknown".into()),
            a.channels
                .map(|c| c.to_string())
                .unwrap_or_else(|| "Unknown".into()),
            a.bitrate
                .map(|b| format!("{} kbps", b / 1000))
                .unwrap_or_else(|| "Unknown".into())
        );
    } else {
        println!("  Audio:     None");
    }

    Ok(0)
}
