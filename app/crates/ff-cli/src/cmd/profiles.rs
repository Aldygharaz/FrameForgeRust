use std::path::PathBuf;

use clap::Subcommand;

use crate::{
    out,
    paths::{self, CliCtx, CliError},
};

#[derive(Subcommand)]
pub enum ProfilesCmd {
    /// List available profiles
    List,
    /// Show all rules in a profile
    Show { id: String },
    /// Import a profile JSON into FrameForge's user profile folder
    Import { file: PathBuf },
}

pub fn run(ctx: &mut CliCtx, cmd: ProfilesCmd, json: bool, quiet: bool) -> Result<i32, CliError> {
    match cmd {
        ProfilesCmd::List => {
            let list = ctx.registry.list_summaries();
            if json {
                for p in &list {
                    out::print_json(p);
                }
                return Ok(0);
            }
            if quiet {
                return Ok(0);
            }
            for p in &list {
                let src = if p.is_builtin { "built-in" } else { "imported" };
                let state = if p.enabled { "enabled" } else { "disabled" };
                let pin = if p.pinned { " pinned" } else { "" };
                println!("{:<22} {:<26} {src:<9} {state}{pin}", p.id, p.name);
            }
            Ok(0)
        }
        ProfilesCmd::Show { id } => {
            let detail = ctx
                .registry
                .get_profile_detail(&id)
                .ok_or_else(|| CliError::bad_input(format!("Unknown profile: {id}")))?;
            if json {
                out::print_json(&detail);
                return Ok(0);
            }
            if quiet {
                return Ok(0);
            }
            let src = if detail.summary.is_builtin {
                "built-in"
            } else {
                "imported"
            };
            println!("{} ({})  [{src}]", detail.summary.name, detail.summary.id);
            for rule in &detail.rules {
                println!(
                    "  {:<24} {:<10?} verified={:<5} {:?}: {}",
                    rule.id, rule.status, rule.verified, rule.source_type, rule.value_formatted
                );
            }
            Ok(0)
        }
        ProfilesCmd::Import { file } => {
            let content = std::fs::read_to_string(&file)
                .map_err(|e| CliError::bad_input(format!("Cannot read {}: {e}", file.display())))?;
            let user_dir = ff_core::paths::user_profiles_dir(&ctx.dirs);
            let summary = ctx
                .registry
                .import_profile(&content, Some(&user_dir))
                .map_err(|e| CliError::from_app_error(e, Some(file.display().to_string())))?;
            if json {
                out::print_json(&summary);
            } else if !quiet {
                println!(
                    "Imported profile '{}' ({}) -> {}",
                    summary.name,
                    summary.id,
                    user_dir.display()
                );
            }
            Ok(0)
        }
    }
}

#[allow(dead_code)]
fn _keep_paths_used() {
    let _ = paths::CliError::bad_input("");
}
