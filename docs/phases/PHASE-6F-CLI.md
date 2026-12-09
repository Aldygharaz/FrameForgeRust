# PHASE 6F — FrameForge CLI (`frameforge-cli.exe`)

> Requested by Bos 2026-12-08. Written by Claude. **Do this after Phase 6E is done** (6E changes
> `JobManager::enqueue_*` and the cache key; the CLI must use the fixed versions).
> A working prototype of `check` was built and run against `app/testdata/` while writing this guide
> (binary 1.2 MB, release). Its code is in the appendix as the starting point.

Read first: `GEMINI.md` → `PHASE-6E-AUDIT-FIXES.md` (must be ✅) → this file.

## 1. Goal

Same engine as the app, from a terminal, so Bos can:
- check a whole folder in one command before uploading,
- batch-export many videos with one line (or from a .bat / Task Scheduler / another tool),
- get machine-readable JSON for scripts and AI agents.

**Rules**
- All logic stays in `ff-core`. The CLI only parses flags, calls `ff-core`, and prints. No FFmpeg argument
  building in the CLI.
- Results must be **identical** to the app for the same file + settings (same plan, same output name,
  same validation). If the CLI needs something the app does differently, move it into `ff-core` and use it from both.
- English only (like the app UI).
- No new heavy dependencies: `clap` (derive) only. Progress is a plain one-line `\r` printer, no `indicatif`.

## 2. Crate and binary

```
app/crates/ff-cli/
  Cargo.toml          # [[bin]] name = "frameforge-cli"
  src/main.rs         # clap definitions + dispatch only
  src/cmd/{tools,profiles,inspect,check,scan,preview,export}.rs
  src/out.rs          # human printer + JSON printer (one place)
  src/paths.rs        # config/cache dirs (see §5)
  tests/cli.rs        # integration tests (see §8)
```
Add `"crates/ff-cli"` to `[workspace] members` in `app/Cargo.toml`.
Deps: `ff-core` (path), `clap = { version = "4", features = ["derive"] }`, `tokio` (workspace),
`serde_json` (workspace), `serde` (workspace). Dev-deps for tests: none needed, use `std::process::Command`
with `env!("CARGO_BIN_EXE_frameforge-cli")`.

## 3. Commands

Global flags (all commands): `--json` (machine output), `--quiet` (errors only), `--ffmpeg-dir <DIR>`,
`--no-settings` (ignore the app's saved settings, use defaults).

Inputs: every command that takes files also accepts folders. A folder expands to the video files directly inside it
(`ff_core::files::SUPPORTED_EXTENSIONS`), add `--recursive` / `-r` to go into subfolders. Sort by name.

| Command | What it does | Main flags |
|---|---|---|
| `tools` | FFmpeg / FFprobe path + version, filters available, encoders | `--test-gpu` runs `retest_encoders` and prints Passed/Failed |
| `profiles list` | id, name, enabled, pinned, source (built-in / imported) | |
| `profiles show <id>` | all rules of a profile with status / source / verified | |
| `profiles import <file.json>` | same as the app's Import (writes to the app's user profile folder) | |
| `inspect <file>` | full specs (the app's "Full specs" tab) | |
| `check <inputs…>` | verdict per destination | `-p, --profile <id\|all>` (default: `all` enabled), `--scan` (also run the visual quality scan), `--report <file.txt>` (same text as the app's Save report) |
| `scan <file>` | visual quality findings only (blur, noise, blocking, interlace, black/freeze, letterbox) | |
| `preview <file>` | renders before/after frames for the given export flags and prints the PNG paths | same flags as `export` |
| `export <inputs…>` | plan → encode → validate → rename, like the app's Export | see §3.1 |

### 3.1 `export` flags (map 1:1 to `ExportSettings`)

| Flag | Values | Default |
|---|---|---|
| `-p, --profile` | profile id (required) | — |
| `--action` | `optimize` \| `enhance` | `optimize` |
| `--canvas` | `keep` \| `16x9` \| `9x16` \| `1x1` \| `4x5` \| `WxH` (even, 144–4096) | `keep` |
| `--fit` | `fit` \| `crop` \| `blur` | `fit` |
| `--resolution` | `auto` \| `hd` (= `Hd1080`) \| `original` | `auto` |
| `--cleanup` | `off` \| `low` \| `medium` \| `high` — sets `EnhanceSettings { preset: CleanUp, strength, … }` exactly like the app's "Add Clean up" (`ActionSegment.tsx` / `CanvasSection.tsx`) | `off` (or `low` when `--action enhance`) |
| `--quality` | `balanced` \| `high` \| `small` \| `crf:<0-51>` \| `size:<MB>` | `balanced` |
| `--codec` | `h264` \| `hevc` \| `av1` | `h264` |
| `--audio` | `auto` \| `copy` \| `aac:<kbps>` | `auto` |
| `--encoder` | `auto` \| `cpu` \| encoder name (e.g. `h264_nvenc`) | from app settings |
| `--deinterlace` / `--cfr` | switches | off |
| `-o, --out <DIR>` | output folder | app's output folder |
| `--replace` | allow replacing an existing export (never the source) | app setting |
| `-j, --jobs <1-3>` | exports at the same time | app setting |
| `--dry-run` | print the plan (bullets, output name, target size, encoder, estimate) and exit, write nothing | |

**Enhance rule.** The app requires a preview before an enhanced export. The CLI does the same automatically:
for `--action enhance` / `--cleanup` it runs the preview step first (same function as the app, frames go to the
app cache), prints where the before/after PNGs are, then passes the matching preview hash to the plan.
`--no-preview` skips that step and prints a one-line warning. Never bypass the hash check silently.

**HD example (Bos's main use):**
```
frameforge-cli export "D:\Clips" -p tiktok-vertical --canvas 9x16 --resolution hd --cleanup low -o "D:\Upload"
```

## 4. Output

Human (default), one block per file:
```
h264_720p25.mov  1280x720  5.0s
  TikTok                     Ready, notes   10 passed · 4 notes · 0 required
```
Export progress line (overwritten with `\r`, one line per running job):
```
[1/3] clip.mp4 → clip_tiktok-vertical_1080x1920.mp4   Encoding 42%  2.1x  ETA 0:12
```
End of export, per file: `Verified` / `Verified with notes` / `Failed: <message>` and the output path,
then a summary line `3 exported · 0 failed · 18.4 MB total`.

`--json`: **one JSON object per line** (JSON Lines), never mixed with human text. Use the existing ts-rs types:
`CompatReport` for check, `MediaInfo` for inspect, `QualityReport` for scan, `PlanSummary` for dry-run, and for export
`{"event":"progress",…}` / `{"event":"done","job":<Job>}`. Errors: `{"event":"error","file":…,"code":…,"message":…}`.
Human output goes to stdout, warnings/errors to stderr. In `--json` mode stderr stays empty except for fatal errors.

## 5. Settings, profiles, cache: shared with the app

The CLI reads the **same** files the app writes, so defaults match what Bos set in Settings:
- config dir = Tauri `app_config_dir()` for identifier `com.frameforge.desktop`
  (Windows: `%APPDATA%\com.frameforge.desktop`), settings via `ff_core::settings::load_settings`,
  user profiles from `<config>\profiles` (`ProfileRegistry::load_user_profiles`), then apply pinned/disabled.
- cache dir = the custom cache folder from settings, else Tauri `app_cache_dir()`
  (Windows: `%LOCALAPPDATA%\com.frameforge.desktop`).
- output dir = settings `output_dir`, else `<Videos>\FrameForge`.

Put this path logic in **one** function in `ff-core` (e.g. `ff_core::paths::app_dirs()`), use it from the CLI, and
add a test in `src-tauri` (or a manual check in the report) that it returns the same folders Tauri resolves.
The CLI **never writes settings**. Only `profiles import` writes (into the user profile folder, like the app).

FFmpeg lookup: `--ffmpeg-dir` → settings `ffmpeg_dir_override` → next to `frameforge-cli.exe` (installed build has
`ffmpeg.exe` there) → PATH. If not found: clear message + exit code 3.

## 6. Exit codes

| Code | Meaning |
|---|---|
| 0 | everything ready / all exports Verified (notes allowed) |
| 1 | `check`: at least one file "Needs changes" · `export`: at least one export Failed |
| 2 | bad input: unknown profile, bad flag value, file not found, not a video |
| 3 | FFmpeg / FFprobe missing or too old |
| 130 | cancelled with Ctrl+C |

**Ctrl+C:** catch it (`tokio::signal::ctrl_c`), cancel every running job through `JobManager::cancel_job`
(so `.ffpart` and temp files are removed), print `Cancelled`, exit 130. A second Ctrl+C exits at once.

## 7. Packaging

- `tauri.conf.json` → `build.beforeBuildCommand`: `npm run build && cargo build -p ff-cli --release`.
- Ship it next to the app: `bundle.resources` → `{ "../target/release/frameforge-cli.exe": "frameforge-cli.exe" }`
  so the installer puts it in the install folder beside `FrameForge.exe`, `ffmpeg.exe`, `ffprobe.exe`
  (that's how the CLI finds FFmpeg). Check the real install folder after installing.
- Don't change the user's PATH from the installer. Add one line in About:
  "Command line: `<install folder>\frameforge-cli.exe` · Copy path" (button copies the path).
- README: a "Command line" section with the 5 examples in §9.
- Size check: CLI release binary should stay under ~3 MB.

## 8. Tests (crates/ff-cli/tests/cli.rs, use app/testdata)

1. `check testdata/h264_1080x1920_30_vertical.mp4 -p tiktok-vertical` → exit 0, output contains "TikTok".
2. `check … --json` → every stdout line parses as JSON with `readiness`.
3. `check testdata/not_a_video.mp4` → exit 2. `check x.mp4 -p nope` → exit 2.
4. `check testdata/` (folder) → one block per video file, skips non-video files.
5. `export testdata/h264_720p25.mov -p tiktok-vertical --canvas 9x16 --resolution hd -o <tmp>` → exit 0,
   output probes as 1080×1920 h264, name has no `.mov_` in it, no `.ffpart` left.
6. `export … --dry-run -o <tmp>` → exit 0 and `<tmp>` stays empty.
7. `export … --cleanup low` → runs preview automatically, exit 0, report says Verified.
8. Same file + settings in app and CLI → same `PlanSummary` (unit test in ff-core comparing the two call paths).
9. Ctrl+C test: start an export of `h264_2160p30.mp4`, send Ctrl+C after 1 s (on Windows use
   `GenerateConsoleCtrlEvent` or test `cancel_all()` directly) → exit 130, no `.ffpart`.

## 9. Examples for README

```
frameforge-cli check "D:\Clips" -p all
frameforge-cli check video.mp4 -p tiktok-vertical --scan --report report.txt
frameforge-cli export "D:\Clips" -p tiktok-vertical --canvas 9x16 --resolution hd --cleanup low -o "D:\Upload"
frameforge-cli export video.mp4 -p youtube-standard --quality size:50 --dry-run
frameforge-cli check "D:\Clips" -p instagram-reels --json > result.jsonl
```

## 10. Acceptance (report each)

1. `cargo test -p ff-cli` → all tests in §8 pass. `cargo test --workspace` still all green (incl. `audit_repro`).
2. `cargo clippy --workspace -- -D warnings`, `cargo fmt --all -- --check` clean.
3. CLI release size reported (target ≤ 3 MB).
4. Installer rebuilt: `frameforge-cli.exe` is in the install folder, and from a new terminal
   `"<install folder>\frameforge-cli.exe" tools` shows the bundled FFmpeg (on a PC with no FFmpeg on PATH).
5. Bos's HD command in §3.1 on a 720p clip → `Verified`, 1080×1920.
6. Update `docs/PROGRESS.md`: row `6F | Command line (frameforge-cli) | ✅ SELESAI` + log in Indonesian.

## Do not

- Don't put encoding or plan logic in the CLI.
- Don't change the GUI except the one About line in §7.
- Don't make the CLI write settings.

---

## Appendix — prototype (`check` only), compiled and run against testdata

```rust
use clap::{Parser, Subcommand};
use ff_core::types::*;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "frameforge-cli", version, about = "Check and optimize videos for TikTok, Reels and YouTube")]
struct Cli { #[arg(long, global = true)] json: bool, #[command(subcommand)] cmd: Cmd }

#[derive(Subcommand)]
enum Cmd {
    /// Check one or more videos against a destination
    Check { files: Vec<PathBuf>, #[arg(long, short, default_value = "all")] profile: String },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let tools = ff_core::tools::discover(None).await;
    if !tools.ok { eprintln!("FFmpeg not found or too old."); std::process::exit(3); }
    let reg = ff_core::ProfileRegistry::new(); // real CLI: load user profiles + flags (§5)
    let mut worst = 0;
    match cli.cmd {
        Cmd::Check { files, profile } => {
            for f in files {
                let media = match ff_core::inspect::probe(&tools, &f).await {
                    Ok(m) => m,
                    Err(e) => { eprintln!("{}: {}", f.display(), e.message); worst = 2; continue; }
                };
                let ids: Vec<String> = if profile == "all" {
                    reg.list_summaries().into_iter().filter(|p| p.enabled).map(|p| p.id).collect()
                } else { vec![profile.clone()] };
                let v = media.video.as_ref();
                if !cli.json {
                    println!("{}  {}x{}  {:.1}s", f.file_name().unwrap().to_string_lossy(),
                        v.map(|v| v.display_width).unwrap_or(0), v.map(|v| v.display_height).unwrap_or(0),
                        media.duration_s.unwrap_or(0.0));
                }
                for id in ids {
                    let Some(p) = reg.get_profile(&id) else { eprintln!("unknown profile {id}"); std::process::exit(2) };
                    let r = ff_core::check_compat(&media, None, p, "cli");
                    if r.readiness == Readiness::NeedsChanges { worst = worst.max(1); }
                    if cli.json { println!("{}", serde_json::to_string(&r).unwrap()); continue; }
                    let label = match r.readiness {
                        Readiness::Ready => "Ready", Readiness::ReadyWithNotes => "Ready, notes",
                        Readiness::Uploadable => "Uploadable", Readiness::NeedsChanges => "Needs changes",
                    };
                    println!("  {:<26} {:<14} {} passed · {} notes · {} required",
                        p.name, label, r.counts.pass, r.counts.warning, r.counts.action);
                }
            }
        }
    }
    std::process::exit(worst);
}
```

Real output of the prototype on Bos's test files:
```
h264_720p25.mov  1280x720  5.0s
  YouTube                    Ready, notes   12 passed · 3 notes · 0 required
  TikTok                     Ready, notes   10 passed · 4 notes · 0 required
  …
h264_1080x1920_30_vertical.mp4  1080x1920  10.0s
  YouTube                    Uploadable     12 passed · 3 notes · 0 required
  TikTok                     Ready, notes   13 passed · 1 notes · 0 required
  …
testdata/not_a_video.mp4: This file isn't a video.      (exit 2)
```
