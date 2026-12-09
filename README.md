# FrameForge

> **Video Technical Inspector, Platform Compliance Checker & Conservative Exporter for Windows**

FrameForge is a Windows desktop utility built with **Rust**, **Tauri 2**, and **React 19** (`TypeScript` + `Tailwind CSS v4`) that inspects a video's real technical streams and visual quality, evaluates compatibility against target platform specifications (**YouTube**, **TikTok**, **Instagram**, or **Custom**), optionally applies conservative restoration filters with split-screen preview, and exports a verified copy checked again with `ffprobe`.

FrameForge is **not** a video editor — it does not provide timelines, cutting, transitions, stickers, captions, music overlays, or upload automation. Everything runs 100% locally on your Windows PC without network calls, logins, or telemetry.

---

## Visual Overview

### 1. Inspection, Destination Compliance & Export Plan
Probe stream codecs, display dimensions (accounting for SAR/rotation), chroma subsampling, bit depth, dynamic range, frame rate stability (VFR/CFR), audio tracks, and MP4 `faststart` layout, then compare against platform profiles.

![FrameForge Check and Optimize Screen](docs/design/screens/01-check-optimize.png)

### 2. Visual Quality Diagnostics & Split-Screen Preview
Samples multiple segments across the clip using FFmpeg filters (`signalstats`, `blurdetect`, `idet`, `cropdetect`, `blackdetect`, `freezedetect`), previews 4 real frames and a 3-second side-by-side clip before re-encoding, and estimates the output file size.

![FrameForge Enhance and Preview Screen](docs/design/screens/02-check-enhance-preview.png)

### 3. Bounded Batch Queue & Post-Export Re-Validation
Runs concurrent exports up to your configured job limit and re-probes every finished file with `ffprobe` to verify output resolution, codec, duration, pixel format, SAR (`1:1`), and audio presence before marking it `Verified`.

![FrameForge Queue Validation Report](docs/design/screens/07-queue-report.png)

### 4. Preferences, Hardware Encoders & Tool Diagnostics
Supports Dark / Light / System themes, custom output and cache folders, cache quota pruning, hardware encoder smoke-testing (`NVENC`, `QSV`, `AMF`), CPU thread throttling, default actions, and live FFmpeg filter inspection.

| General Settings | Performance & Encoders |
|---|---|
| ![General Settings](docs/design/screens/09-settings-general.png) | ![Performance Settings](docs/design/screens/10-settings-performance.png) |

---

## What FrameForge Does & Does Not Do

### Key Capabilities
- **Stream & Container Inspection (`ffprobe`):** Reads exact codec, profile, pixel format, bit depth, nominal/average FPS, VFR status, SDR/HDR transfer characteristics, SAR/DAR, rotation metadata, audio channels/sample rate, and MP4 `moov`-before-`mdat` (`faststart`) atom placement. Missing fields remain `Unknown`.
- **8 Built-In Platform Profiles (`profiles/*.json`):**
  - `youtube-standard` — YouTube Standard
  - `youtube-shorts` — YouTube Shorts
  - `tiktok-vertical` — TikTok Vertical
  - `instagram-reels` — Instagram Reels
  - `instagram-stories` — Instagram Stories
  - `instagram-feed-square` — Instagram Feed Square
  - `instagram-feed-portrait` — Instagram Feed Portrait
  - `custom` — Custom user profile rules
  - Distinguishes official requirements (`Action needed`), recommendations/community specs (`Warning` / note), and unpublished/unknown limits.
- **Lossless Remux vs. Re-Encode Plan Builder:** Copies video/audio streams untouched (`Remux`) whenever container, codec, pixel format, SAR, and canvas already comply; otherwise builds an explicit `ExportPlan` with size estimation (`SourceSize`, `PreviewEncode`, or `ProfileBitrate`) and transparent 3-bullet action explanations.
- **Canvas, Aspect Adaptation & Resolution Control:** Supports `Orig.`, `16:9`, `9:16`, `1:1`, `4:5`, and `Custom` (`144`–`4096` even dimensions), with `Fit` (letterbox/pillarbox), `Crop`, or `Blur` background fill. Includes explicit **Resolution** selection (`Auto`, `HD 1080p`, `Original`) and displays Lanczos upscale notices when enlarging smaller sources (e.g., `720p -> 1080p`).
- **Conservative Restoration (`Clean Up`):** Optional deblock (`deblock`), denoise (`hqdn3d` / `nlmeans`), deinterlace (`bwdif`), BT.709 color conversion, and sharpen (`cas`) ordered consistently between preview and final export. Requires frame preview verification before exporting with filters enabled.
- **Batch Processing & Verification:** Multi-select files (`Ctrl` / `Shift`) and multiple platform destinations, track `-progress pipe:1` speed/ETA metrics, and review side-by-side input/output `CompareRow` reports.

### Non-Goals
- No non-linear editing timeline, clip trimming, cutting, splits, transitions, text overlays, keyframes, or audio mixing.
- No account authentication, social media uploading, scheduling, or cloud storage.
- No unverified fake AI upscaling claims or unbacked progress bars (`100%` of progress comes from FFmpeg `-progress`).

---

## Architecture & Process Safety

FrameForge separates domain logic from the desktop shell and presentation UI:

```text
FrameForgeRust(FFR)/
├─ profiles/                  Versioned platform spec JSON files + schema guide
├─ docs/                      PRD, architecture, contracts, algorithms, design specs & changelog
└─ app/
   ├─ Cargo.toml              Cargo workspace root (opt-level = 3, LTO, panic = abort)
   ├─ package.json            React 19 + TypeScript + Vite 8 + Tailwind CSS v4
   ├─ crates/ff-core/         Pure Rust core engine (no Tauri/WebView dependency)
   ├─ src-tauri/              Tauri 2 IPC command layer, dialogs, tracing logs & sidecar bundling
   └─ src/                    React 19 + Zustand frontend + ts-rs generated bindings (src/types/)
```

### Core Rust Modules (`app/crates/ff-core`)
- `tools`: Sidecar-first FFmpeg/FFprobe discovery (`sidecar -> settings override -> PATH`), version parsing, build flags, and filter inventory.
- `inspect`: Structured `MediaInfo` mapping and binary MP4 `faststart` box scanner.
- `quality`: Timestamp sampling and multi-segment FFmpeg quality analysis with confidence scoring.
- `profiles` & `compat`: JSON registry, `parse_dims` dimension parser, compatibility rule evaluator, and readiness verdict engine.
- `plan`: Target dimension/upscale resolver, remux/re-encode decision logic, filtergraph builder (`bwdif -> deblock -> denoise -> SAR/canvas scale -> cas -> color`), filename sanitizer, settings hash, and size estimator.
- `hw`, `exec`, `jobs`, `validate`, `settings`: Encoder smoke-testing (`h264_nvenc`, `h264_qsv`, `h264_amf`, etc.), bounded queue state machine, output verification, and atomic JSON preferences persistence.

### Windows Security & Non-Destructive Guarantees
- **Read-Only Source Videos:** Input files are never modified, renamed, or overwritten. Output path collision against the source path is explicitly rejected.
- **Zero Shell Strings:** Child processes run via direct argument arrays (`Command::new(path).args([...])`), never `cmd /C`.
- **No Console Flash:** Every Windows child process uses `CREATE_NO_WINDOW` (`0x08000000`).
- **Process Tree Cleanup:** FFmpeg/FFprobe child processes are assigned to a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, and job cancellation kills active processes and deletes temporary `.ffpart` outputs.

---

## Measured Benchmarks (PRD §19)

Measured on Windows 11 Pro 64-bit (`docs/TESTING.md` & Vite production build):
- **Process Tree Memory (idle with loaded clip):** `96.9 MB` private working set (target `<= 150 MB`)
- **Cold Startup to Interactive:** `1.07 s` (target `<= 1.5 s`)
- **Frontend JS Bundle (production build):** `109.35 kB` gzip (`387.76 kB` raw; target `<= 250 kB` gzip)
- **Media Probe Latency:** `77.2 ms` on 1080p MP4 reference clip

---

## Development Setup & Build (Windows)

### Prerequisites
- **Rust:** Stable `x86_64-pc-windows-msvc` (`1.80+`) + MSVC C++ Build Tools
- **Node.js:** `20 LTS` or newer + `npm`
- **FFmpeg & FFprobe Sidecars (64-bit Windows, Gyan.dev GPL full build recommended):**
  Place sidecar executables inside `app/src-tauri/binaries/` (gitignored):
  - `app/src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe`
  - `app/src-tauri/binaries/ffprobe-x86_64-pc-windows-msvc.exe`

> **Workspace Path Note:** If third-party Windows installer tools have issues with parentheses in `FrameForgeRust(FFR)`, move or clone into a path without parentheses (e.g. `C:\dev\FrameForgeRust`).

### Commands (run from `app/`)

```powershell
cd app

# 1. Install frontend packages
npm install

# 2. Run desktop app in dev mode
npm run tauri dev

# 3. Run pure unit tests & frontend Vitest suite
cargo test --workspace
npm test -- --run

# 4. Run full integration tests (requires FFmpeg + generated testdata via scripts/gen-testmedia.ps1)
cargo test -p ff-core -- --ignored

# 5. Regenerate TypeScript bindings from Rust types (ts-rs)
cargo test export_bindings

# 6. Format, lint, and typecheck/bundle frontend
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
npm run build

# 7. Build standalone Windows NSIS installer (with frameforge-cli.exe bundled)
npm run build:app
```

Generated NSIS installer output: `app/target/release/bundle/nsis/FrameForge_0.1.0_x64-setup.exe`.

---

## Command line (`frameforge-cli.exe`)

The installer includes `frameforge-cli.exe` beside `FrameForge.exe` in your install folder (you can copy its exact path from the **About** screen inside the app). The CLI shares the exact same `ff-core` inspection, compatibility, enhancement, planning, and verification engine, as well as your saved app settings and imported profiles:

```powershell
frameforge-cli check "D:\Clips" -p all
frameforge-cli check video.mp4 -p tiktok-vertical --scan --report report.txt
frameforge-cli export "D:\Clips" -p tiktok-vertical --canvas 9x16 --resolution hd --cleanup low -o "D:\Upload"
frameforge-cli export video.mp4 -p youtube-standard --quality size:50 --dry-run
frameforge-cli check "D:\Clips" -p instagram-reels --json > result.jsonl
```

---

## Documentation Index

- [Architecture & Data Flow](docs/ARCHITECTURE.md)
- [Product Requirements (PRD)](docs/PRD.md)
- [IPC & Data Contracts](docs/CONTRACTS.md)
- [Core Algorithms Reference](docs/ALGORITHMS.md)
- [FFmpeg Command Cookbook](docs/FFMPEG-COOKBOOK.md)
- [UI Specification](docs/UI-SPEC.md)
- [Testing & Calibration](docs/TESTING.md)
- [Build Guide](docs/BUILD.md)
- [Profile Maintenance Guide](docs/HOW-TO-UPDATE-PROFILES.md)
- [Progress Log](docs/PROGRESS.md)
- [Changelog](docs/CHANGELOG.md)

---

## License & Third-Party Notices

FrameForge's application source code is licensed under the **MIT License**.  
Bundled external `ffmpeg.exe` / `ffprobe.exe` sidecar builds (e.g., Gyan.dev full builds enabling `libx264`/`libx265`) are distributed as separate executables under **GPL-3.0-or-later**. Full component attributions and hashes are listed in [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md).
