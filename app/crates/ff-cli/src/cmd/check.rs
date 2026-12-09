use std::path::PathBuf;

use ff_core::types::Readiness;

use crate::{
    out,
    paths::{CliCtx, CliError},
};

#[allow(clippy::too_many_arguments)]
pub async fn run(
    ctx: &CliCtx,
    inputs: Vec<PathBuf>,
    recursive: bool,
    profile: String,
    scan: bool,
    report_path: Option<PathBuf>,
    json: bool,
    quiet: bool,
) -> Result<i32, CliError> {
    let tools = ctx.discover_tools().await?;
    let files = ff_core::files::expand_video_inputs(&inputs, recursive)
        .map_err(|e| CliError::from_app_error(e, None))?;
    if files.is_empty() {
        return Err(CliError::bad_input("No video files found."));
    }

    let profile_ids: Vec<String> = if profile == "all" {
        let enabled: Vec<String> = ctx
            .registry
            .list_summaries()
            .into_iter()
            .filter(|p| p.enabled)
            .map(|p| p.id)
            .collect();
        if enabled.is_empty() {
            return Err(CliError::bad_input("No enabled profiles available."));
        }
        enabled
    } else {
        if ctx.registry.get_profile(&profile).is_none() {
            return Err(CliError::bad_input(format!("Unknown profile: {profile}")));
        }
        vec![profile]
    };

    let tool_paths = out::tools_to_paths(&tools);
    let mut exit_code = 0i32;
    let mut report_sections = Vec::new();

    for f in &files {
        let mut media = match ff_core::inspect::probe(&tools, f).await {
            Ok(m) => m,
            Err(e) => {
                out::print_error(json, Some(&f.to_string_lossy()), "not_a_video", &e.message);
                exit_code = 2;
                continue;
            }
        };

        let quality = if scan {
            if let Some(ref tp) = tool_paths {
                let (timestamps, _, _) = ff_core::compute_sample_timestamps(media.duration_s);
                let hash = ff_core::media_cache::source_cache_hash(f, media.size_bytes);
                let samples =
                    ff_core::extract_sample_frames(tp, f, &ctx.cache_dir, &hash, &timestamps)
                        .map_err(|e| CliError::from_app_error(e, Some(f.display().to_string())))?;

                let tp_c = tp.clone();
                let f_c = f.clone();
                let m_c = media.clone();
                let rep = tokio::task::spawn_blocking(move || {
                    ff_core::run_quality_scan(&tp_c, &f_c, &m_c, &samples, None, |_, _| {})
                })
                .await
                .map_err(|e| CliError::from_app_error(ff_core::AppError::internal(e), None))?
                .map_err(|e| CliError::from_app_error(e, Some(f.display().to_string())))?;

                // Upgrade interlaced scan like the app does
                if rep.findings.iter().any(|x| x.id == "interlacing") {
                    if let Some(v) = media.video.as_mut() {
                        if matches!(
                            v.scan,
                            ff_core::types::Scan::Progressive | ff_core::types::Scan::Unknown
                        ) {
                            v.scan = ff_core::types::Scan::InterlacedTff;
                        }
                    }
                }
                Some(rep)
            } else {
                None
            }
        } else {
            None
        };

        let file_entry = ff_core::files::make_file_entry(f, media.clone());
        if !json && !quiet {
            let v = media.video.as_ref();
            let dw = v.map(|v| v.display_width).unwrap_or(0);
            let dh = v.map(|v| v.display_height).unwrap_or(0);
            let dur = media
                .duration_s
                .map(|d| format!("{d:.1}s"))
                .unwrap_or_else(|| "?s".into());
            println!("{}  {dw}x{dh}  {dur}", file_entry.name);
        }

        for id in &profile_ids {
            let prof = ctx
                .registry
                .get_profile(id)
                .ok_or_else(|| CliError::bad_input(format!("Unknown profile: {id}")))?;
            let r = ff_core::check_compat(&media, quality.as_ref(), prof, &file_entry.id);
            if r.readiness == Readiness::NeedsChanges && exit_code == 0 {
                exit_code = 1;
            }
            if report_path.is_some() {
                report_sections.push(ff_core::report::format_compat_report(
                    &file_entry,
                    &prof.name,
                    Some(&r),
                ));
            }
            if json {
                out::print_json(&r);
            } else if !quiet {
                println!(
                    "  {:<26} {:<14} {} passed · {} notes · {} required",
                    prof.name,
                    out::readiness_label(r.readiness),
                    r.counts.pass,
                    r.counts.warning,
                    r.counts.action
                );
            }
        }
    }

    if let Some(out_file) = report_path {
        std::fs::write(&out_file, report_sections.join("\n\n"))
            .map_err(|e| CliError::from_app_error(ff_core::AppError::from(e), None))?;
    }

    Ok(exit_code)
}
