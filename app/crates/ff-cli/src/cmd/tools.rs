use ff_core::types::SmokeTest;

use crate::{
    out,
    paths::{CliCtx, CliError},
};

pub async fn run(ctx: &CliCtx, test_gpu: bool, json: bool, quiet: bool) -> Result<(), CliError> {
    let mut tools = ctx.discover_tools().await?;
    if test_gpu {
        if let Some(ffmpeg) = tools.ffmpeg_path() {
            tools.encoders = ff_core::retest_encoders(&ffmpeg, &tools.encoders).await;
        }
    }

    if json {
        out::print_json(&tools);
        return Ok(());
    }
    if quiet {
        return Ok(());
    }

    if let Some(ff) = &tools.ffmpeg {
        println!("FFmpeg:  {}  ({})", ff.path, ff.version);
    }
    if let Some(fp) = &tools.ffprobe {
        println!("FFprobe: {}  ({})", fp.path, fp.version);
    }
    println!(
        "Filters: {} of 15 ({})",
        tools.filters.len(),
        tools.filters.join(", ")
    );
    println!("Encoders:");
    for enc in &tools.encoders {
        let status = match &enc.smoke_test {
            SmokeTest::Passed => "Passed".to_string(),
            SmokeTest::Failed { reason } => format!("Failed ({reason})"),
            SmokeTest::NotRun => {
                if enc.kind == ff_core::types::EncoderKind::Cpu {
                    "Ready".to_string()
                } else {
                    "Untested (run --test-gpu)".to_string()
                }
            }
        };
        println!(
            "  {:<12} {:<6} {:?}  {status}",
            enc.name, enc.codec, enc.kind
        );
    }

    Ok(())
}
