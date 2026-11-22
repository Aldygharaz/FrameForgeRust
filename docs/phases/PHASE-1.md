# PHASE 1 — Foundation

**Goal:** the app launches, looks like the approved design (shell + empty state), and honestly reports whether FFmpeg/FFprobe are available.
**Read first:** GEMINI.md, PLAYBOOK, PLAN Phase 1, CONTRACTS §1 (tools types), §2 (tools commands), §5, §6, UI-SPEC §0, §1, §2 footer, §5, COOKBOOK §1, PRD §16, §19.

> Code below is a skeleton for the parts that are easy to get wrong. APIs are written for Tauri 2 / Tokio 1 / win32job 2 / ts-rs 10 — check the versions you actually installed (`Cargo.lock`, `package-lock.json`) and adapt; note any difference in the report.

---

## Step 1 — Scaffold and restructure (commit after)

```powershell
cd "C:\Users\RDZ\Documents\ProjectAPP\FrameForgeRust(FFR)"
npm create tauri-app@latest app -- --template react-ts --manager npm
cd app
npm install
git init
```

Then reshape into a Cargo workspace:

```
app/
├─ Cargo.toml            ← NEW workspace root (below)
├─ .cargo/config.toml    ← NEW (ts-rs export dir)
├─ crates/ff-core/       ← NEW library crate: cargo new --lib crates/ff-core
├─ src-tauri/            ← from the template (its Cargo.toml becomes a member)
├─ src/                  ← React app from the template
├─ binaries/  scripts/  testdata/  fixtures/
```

`app/Cargo.toml`
```toml
[workspace]
members = ["crates/ff-core", "src-tauri"]
resolver = "2"

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "process", "io-util", "sync", "time", "fs"] }
thiserror = "2"
tracing = "0.1"
uuid = { version = "1", features = ["v4", "serde"] }
ts-rs = "10"
sha2 = "0.10"

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

`app/.cargo/config.toml`
```toml
[env]
TS_RS_EXPORT_DIR = { value = "src/types", relative = true }
```

`crates/ff-core/Cargo.toml`
```toml
[package]
name = "ff-core"
version = "0.1.0"
edition = "2021"

[dependencies]
serde.workspace = true
serde_json.workspace = true
tokio.workspace = true
thiserror.workspace = true
tracing.workspace = true
uuid.workspace = true
ts-rs.workspace = true
sha2.workspace = true

[target.'cfg(windows)'.dependencies]
win32job = "2"
```

`src-tauri/Cargo.toml` — keep the template's `[package]`/`[lib]`/`[build-dependencies]`, set:
```toml
[dependencies]
tauri = { version = "2", features = ["protocol-asset"] }
tauri-plugin-dialog = "2"
tauri-plugin-opener = "2"
ff-core = { path = "../crates/ff-core" }
serde.workspace = true
serde_json.workspace = true
tokio.workspace = true
tracing.workspace = true
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
```
Remove any `[profile.*]` from `src-tauri/Cargo.toml` (profiles live only in the workspace root).

`.gitignore` (append): `target/ node_modules/ dist/ testdata/ binaries/ fixtures/ src/types/*.ts.bak`

Run `cargo check --workspace` and `npm run tauri dev` once — the template window must open. Commit: `phase1: scaffold workspace`.

## Step 2 — Frontend foundation

```powershell
npm i zustand lucide-react @fontsource-variable/inter @fontsource-variable/inter-tight @fontsource-variable/jetbrains-mono
npm i -D tailwindcss @tailwindcss/vite
npm i @tauri-apps/plugin-dialog @tauri-apps/plugin-opener
```

`vite.config.ts` — add the Tailwind plugin next to React (keep the template's Tauri settings: port 1420, `clearScreen: false`, etc.):
```ts
import tailwindcss from '@tailwindcss/vite';
// plugins: [react(), tailwindcss()],
```

`src/styles/index.css`
```css
@import "tailwindcss";
@import "./tokens.css";      /* copied from docs/design/tokens.css */
```

`src/main.tsx` — fonts first, then CSS:
```ts
import '@fontsource-variable/inter';
import '@fontsource-variable/inter-tight';
import '@fontsource-variable/jetbrains-mono';
import './styles/index.css';
```
Delete the template's demo CSS, logos and greet example.

Create `src/strings.ts` with the full copy deck from UI-SPEC §8 (exact text).

## Step 3 — Shell and UI primitives (UI-SPEC §0, §1)

Files: `src/app/Shell.tsx`, `src/app/Rail.tsx`, `src/components/ui/{Button,Segmented,KbdHint,Dot,LabelCaps,Corners,Toast}.tsx`, `src/store/index.ts` (Zustand with `screen` + `tools` for now).

Shell layout (Tailwind, tokens only):
```tsx
<div className="flex h-full bg-bg text-text">
  <Rail />
  <div className="flex min-w-0 flex-1 overflow-hidden rounded-l-[16px] border-l border-hairline bg-canvas">
    {screen === 'check' ? <CheckScreen/> : <ScreenTitle title={...}/>}
  </div>
</div>
```
Primary button = `h-12 rounded-card bg-ivory text-ivory-ink text-[14px] font-medium` + optional `<KbdHint>`; secondary = `h-10 rounded-card border border-line bg-transparent`. Check the PNGs in `docs/design/screens/` while building.

## Step 4 — ff-core: errors, exec, tools

`crates/ff-core/src/lib.rs`
```rust
pub mod error;
pub mod exec;
pub mod tools;
pub mod types;
```

`error.rs` — `AppError` + `ErrorCode` exactly as CONTRACTS §5, `#[derive(Serialize, Deserialize, TS, Debug, Clone, thiserror::Error)]` with `#[error("{message}")]`. Add `From<std::io::Error>` mapping `ErrorKind::NotFound → ToolsMissing` only inside tools discovery (elsewhere `Internal`), `PermissionDenied → PermissionDenied`.

`exec.rs` — the process rules from GEMINI.md (no window, job object, piped output):
```rust
use std::{path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

/// Call once at startup. Every child process (FFmpeg) inherits the job and is
/// killed by Windows if FrameForge exits or crashes.
#[cfg(windows)]
pub fn init_kill_on_close_job() -> Result<(), crate::error::AppError> {
    let job = win32job::Job::create().map_err(internal)?;
    let mut info = job.query_extended_limit_info().map_err(internal)?;
    info.limit_kill_on_job_close();
    job.set_extended_limit_info(&mut info).map_err(internal)?;
    job.assign_current_process().map_err(internal)?;
    // Keep the job handle open for the whole process lifetime.
    // If it were dropped, Windows would kill this process and its children immediately.
    std::mem::forget(job);
    Ok(())
}

pub fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

pub struct Captured { pub status: i32, pub stdout: String, pub stderr: String }

/// Short commands only (-version, -encoders, ffprobe). Long jobs use the streaming runner (Phase 4).
pub async fn run_capture(program: &Path, args: &[&str], timeout: Duration) -> Result<Captured, crate::error::AppError> {
    let child = command(program).args(args).spawn()?;
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(out)) => Ok(Captured {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }),
        Ok(Err(e)) => Err(e.into()),
        Err(_) => Err(crate::error::AppError::timeout()), // child dropped -> kill_on_drop kills it
    }
}
```

`tools.rs`
- `discover(override_dir: Option<&Path>) -> ToolsStatus`: candidates in order: (1) directory of `std::env::current_exe()` → `ffmpeg.exe`/`ffprobe.exe` (release sidecars), (2) `app/binaries/ffmpeg-x86_64-pc-windows-msvc.exe` in dev (resolve via `CARGO_MANIFEST_DIR` at compile time behind `cfg(debug_assertions)`), (3) `override_dir`, (4) every entry of `PATH`. First existing file wins per tool.
- `parse_version(first_line) -> (String, bool /*master*/)`: take token after `ffmpeg version ` / `ffprobe version `. `N-...` or containing `git` → master build. Otherwise strip a leading `n`, read `major.minor`.
- `is_new_enough(v) = master || (major, minor) >= (6, 1)`.
- `list_filters(ffmpeg)`: run `-hide_banner -filters`, keep names from our list (COOKBOOK top). `list_encoders(ffmpeg)`: run `-hide_banner -encoders`, keep `libx264 libx265 libsvtav1 h264_nvenc hevc_nvenc av1_nvenc h264_amf hevc_amf av1_amf h264_qsv hevc_qsv av1_qsv`, `smoke_test: NotRun` for now.
- Cache the status in `AppState` (`tokio::sync::RwLock<Option<ToolsStatus>>`).

## Step 5 — Tauri shell: state, commands, config

`src-tauri/src/lib.rs`
```rust
mod commands;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    ff_core::exec::init_kill_on_close_job().expect("could not create job object");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = state::AppPaths::resolve(app.handle())?; // app.path().app_cache_dir(), app_config_dir(), app_log_dir(), video_dir()
            let guard = state::init_logging(&paths.log_dir);      // tracing-appender daily file
            std::mem::forget(guard);                              // keep the log writer alive
            app.manage(state::AppState::new(paths));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_tools_status,
            commands::set_ffmpeg_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FrameForge");
}
```

`commands.rs`
```rust
#[tauri::command]
pub async fn get_tools_status(state: tauri::State<'_, AppState>, refresh: Option<bool>) -> Result<ToolsStatus, AppError> { ... }

#[tauri::command]
pub async fn set_ffmpeg_dir(app: tauri::AppHandle, state: tauri::State<'_, AppState>, dir: String) -> Result<ToolsStatus, AppError> {
    // validate, save to settings, rediscover, emit "tools://changed"
}
```
Emitting: `use tauri::Emitter; app.emit("tools://changed", &status)?;`

`src-tauri/tauri.conf.json` (merge into the template's file):
```json
{
  "productName": "FrameForge",
  "identifier": "com.frameforge.desktop",
  "app": {
    "windows": [{
      "title": "FrameForge", "width": 1360, "height": 860,
      "minWidth": 1120, "minHeight": 720, "center": true,
      "backgroundColor": "#0A0B0D"
    }],
    "security": {
      "csp": "default-src 'self'; img-src 'self' asset: http://asset.localhost data:; media-src 'self' asset: http://asset.localhost; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src ipc: http://ipc.localhost",
      "assetProtocol": { "enable": true, "scope": ["$APPCACHE/**"] }
    }
  },
  "bundle": { "active": true, "targets": ["nsis"] }
}
```
`src-tauri/capabilities/default.json` → permissions from CONTRACTS §6.

## Step 6 — ts-rs bindings and typed invoke

- Every type in `ff-core/src/types/*.rs` and `error.rs`: `#[derive(TS)] #[ts(export)]`.
- Add a test `export_bindings` in `ff-core/src/types/mod.rs` that references each type (ts-rs exports on `cargo test`). Run `cargo test -p ff-core export_bindings` → files appear in `app/src/types/`.
- `src/lib/tauri.ts`:
```ts
import { invoke } from '@tauri-apps/api/core';
import type { ToolsStatus } from '../types/ToolsStatus';
export const api = {
  getToolsStatus: (refresh = false) => invoke<ToolsStatus>('get_tools_status', { refresh }),
  setFfmpegDir: (dir: string) => invoke<ToolsStatus>('set_ffmpeg_dir', { dir }),
};
```
(Tauri converts camelCase JS arg names to snake_case Rust params by default; keep names identical to avoid confusion.)

## Step 7 — Check screen: empty + tools-missing (UI-SPEC §5)

- `src/screens/check/CheckScreen.tsx` → no files ⇒ `<EmptyState/>`; tools not ok ⇒ tools-missing variant.
- "Choose FFmpeg folder": `open({ directory: true })` from `@tauri-apps/plugin-dialog` → `api.setFfmpegDir(path)`.
- "Choose videos" button is **not rendered yet** in Phase 1 if it can't add files (Phase 2). Instead render the frame, headline, body, formats and steps. Phase 2 adds the button + drop handling. (No dead controls.)
- Files-column footer line (tools status) appears in the working layout from Phase 2; in Phase 1 show the status in Settings › Tools only.
- Minimal Settings › Tools page (UI-SPEC §7 style): ffmpeg path/version, ffprobe path/version, configuration flags as chips, filter list ✓/✕, encoder list (Not run yet), "Choose FFmpeg folder", "Re-scan".

## Step 8 — Test media script

`app/scripts/gen-testmedia.ps1` from COOKBOOK §13. Use the discovered ffmpeg (param `-Ffmpeg <path>`, default `ffmpeg`). Idempotent. Run it once; check `testdata/` has the files; nothing from it is committed.

## Step 9 — Logging

`tracing-subscriber` + `tracing-appender::rolling::daily(log_dir, "frameforge.log")`, level from `RUST_LOG` default `info`. Log: app start (version), tools discovery result (paths, versions), errors. Never log file contents.

---

## Tests to write

| Test | Where | Checks |
|---|---|---|
| `tools_parse_version_release` | ff-core | `ffmpeg version 7.1-full_build-www.gyan.dev` → 7.1, not master |
| `tools_parse_version_master` | ff-core | `ffmpeg version N-117000-g1234` → master |
| `tools_parse_version_n_prefix` | ff-core | `ffmpeg version n6.1.1` → 6.1 |
| `tools_too_old` | ff-core | 5.1 → not ok, `ToolsTooOld` |
| `tools_discovery_order` | ff-core | temp dirs with fake exe files: override beats PATH, exe-dir beats override |
| `exec_timeout_kills` (ignored) | ff-core | spawn `ffmpeg -f lavfi -i testsrc2 -f null -`, 1 s timeout → `Timeout`, then `tasklist` shows no ffmpeg |
| `exec_no_window_flag` | ff-core | unit: `command()` sets creation flags (assert via a small wrapper fn returning the flags) |
| `export_bindings` | ff-core | generates TS files |
| `npm run build` | app | typecheck + bundle |
| `cargo clippy --workspace -- -D warnings` | app | clean |

## Bos manual check
1. `cd app; npm run tauri dev` → dark window (no white flash), no black console windows popping up.
2. Empty state matches `docs/design/screens/06-empty.png` (minus the "Choose videos" button, which comes in Phase 2).
3. Settings › Tools shows real FFmpeg path and version.
4. Rename `ffmpeg.exe` temporarily → restart → "FFmpeg is needed first." with the reason; "Choose FFmpeg folder" fixes it without restarting.

## If it breaks

| Symptom | Likely cause → fix |
|---|---|
| `link.exe not found` | MSVC Build Tools missing (Phase 0) |
| White flash on start | `backgroundColor` missing in window config, or body background not set before React mounts (also set it in `index.html` `<body style="background:#0A0B0D">`) |
| Black console window flashes when probing | a `Command` without `creation_flags(0x0800_0000)` — search for every `Command::new` |
| Tailwind classes do nothing | missing `@tailwindcss/vite` plugin or `@import "tailwindcss"` |
| Fonts look like Arial | fontsource imports missing in `main.tsx`, or font-family names don't match `tokens.css` (`'Inter Variable'`) |
| ts-rs files land in `crates/ff-core/bindings` | `.cargo/config.toml` not picked up — run cargo from `app/`, check `TS_RS_EXPORT_DIR` |
| Odd path errors in build scripts | parentheses in `FrameForgeRust(FFR)` — tell Bos; move `app/` to `C:\dev\frameforge` if confirmed |
| App closes instantly on start | the Job handle was dropped (must be `mem::forget` or stored for the process lifetime) |

## Done when
All tests pass, Bos manual checks 1–4 are possible, self-review (PLAYBOOK §5) ticked, report written, then stop.
