mod cmd;
mod out;
mod paths;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use cmd::{export::ExportFlags, profiles::ProfilesCmd};
use paths::{CliCtx, CliError};

#[derive(Parser)]
#[command(
    name = "frameforge-cli",
    version,
    about = "Check and optimize videos for YouTube, TikTok and Instagram"
)]
struct Cli {
    /// Emit machine-readable JSON Lines (one JSON object per line)
    #[arg(long, global = true)]
    json: bool,

    /// Only print errors
    #[arg(long, short = 'q', global = true)]
    quiet: bool,

    /// Folder containing ffmpeg and ffprobe executables
    #[arg(long, global = true)]
    ffmpeg_dir: Option<PathBuf>,

    /// Ignore FrameForge saved settings and user profile overrides
    #[arg(long, global = true)]
    no_settings: bool,

    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show detected FFmpeg / FFprobe paths, filters, and encoders
    Tools {
        /// Run real hardware encoder smoke tests
        #[arg(long)]
        test_gpu: bool,
    },
    /// Inspect and manage platform destination profiles
    Profiles {
        #[command(subcommand)]
        sub: ProfilesCmd,
    },
    /// Show full technical specs for a video file
    Inspect { file: PathBuf },
    /// Check one or more videos or folders against destination profiles
    Check {
        /// Video files or folders
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Recurse into subfolders
        #[arg(long, short = 'r')]
        recursive: bool,

        /// Destination profile id or "all" for all enabled profiles
        #[arg(long, short = 'p', default_value = "all")]
        profile: String,

        /// Also run the visual quality scan
        #[arg(long)]
        scan: bool,

        /// Save compatibility report text to file
        #[arg(long)]
        report: Option<PathBuf>,
    },
    /// Run visual quality scan (blur, noise, blocking, interlace, black/freeze, letterbox)
    Scan { file: PathBuf },
    /// Render before/after preview frames for the given export options
    Preview {
        file: PathBuf,
        #[command(flatten)]
        flags: ExportFlags,
    },
    /// Plan, encode, validate, and write upload-ready copies
    Export {
        /// Video files or folders
        #[arg(required = true)]
        inputs: Vec<PathBuf>,

        /// Recurse into subfolders
        #[arg(long, short = 'r')]
        recursive: bool,

        #[command(flatten)]
        flags: ExportFlags,

        /// Max concurrent export jobs (1-3)
        #[arg(long, short = 'j')]
        jobs: Option<u8>,

        /// Print the export plan and exit without writing video files
        #[arg(long)]
        dry_run: bool,

        /// Skip preview frame rendering for enhanced exports (prints a warning)
        #[arg(long)]
        no_preview: bool,
    },
}

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    if let Err(e) = ff_core::exec::init_kill_on_close_job() {
        eprintln!("Warning: could not initialize process job object: {e}");
    }

    let cli = Cli::parse();
    let json = cli.json;
    let quiet = cli.quiet;
    let mut ctx = CliCtx::load(cli.no_settings, cli.ffmpeg_dir);

    let res: Result<i32, CliError> = match cli.cmd {
        Command::Tools { test_gpu } => cmd::tools::run(&ctx, test_gpu, json, quiet)
            .await
            .map(|()| 0),
        Command::Profiles { sub } => cmd::profiles::run(&mut ctx, sub, json, quiet),
        Command::Inspect { file } => cmd::inspect::run(&ctx, file, json, quiet).await,
        Command::Check {
            inputs,
            recursive,
            profile,
            scan,
            report,
        } => cmd::check::run(&ctx, inputs, recursive, profile, scan, report, json, quiet).await,
        Command::Scan { file } => cmd::scan::run(&ctx, file, json, quiet).await,
        Command::Preview { file, flags } => cmd::preview::run(&ctx, file, flags, json, quiet).await,
        Command::Export {
            inputs,
            recursive,
            flags,
            jobs,
            dry_run,
            no_preview,
        } => {
            cmd::export::run(
                &ctx, inputs, recursive, flags, jobs, dry_run, no_preview, json, quiet,
            )
            .await
        }
    };

    match res {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            out::print_error(json, err.file.as_deref(), &err.code, &err.message);
            std::process::exit(err.exit_code);
        }
    }
}
