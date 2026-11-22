# PHASE 7 — Packaging & docs

**Goal:** a Windows installer that runs on a clean PC without a terminal, with honest docs and complete license notices.
**Read first:** PLAN Phase 7, PRD §16, §17, §19, CONTRACTS §6 (sidecars), COOKBOOK §1.

**Before starting, ask Bos** (the only blocking question in this phase): GPL FFmpeg build (libx264 included) or LGPL build (no libx264/x265; H.264 only via hardware encoders)? Write his answer in PROGRESS.md.

---

## Step 1 — Sidecars

- Put the chosen `ffmpeg.exe` / `ffprobe.exe` in `app/src-tauri/binaries/` named `ffmpeg-x86_64-pc-windows-msvc.exe` and `ffprobe-x86_64-pc-windows-msvc.exe` (Tauri requires the target-triple suffix in the source folder).
- `tauri.conf.json` → `"bundle": { "externalBin": ["binaries/ffmpeg", "binaries/ffprobe"] }`.
- At runtime, tools discovery step (1) finds them next to `FrameForge.exe` (Tauri strips the suffix when bundling). Verify on the installed build and update COOKBOOK §1 with what you saw.
- Record version, download URL and SHA-256 of both binaries.

## Step 2 — Installer

- `bundle.targets: ["nsis"]`, `bundle.windows.nsis`: per-user install (no admin), start-menu shortcut, `installMode: "currentUser"`.
- WebView2: `bundle.windows.webviewInstallMode` = `downloadBootstrapper` (default) — Windows 11 already has it; keep the default unless Bos needs offline installs (`offlineInstaller` adds ~150 MB).
- Icons: generate from a 1024×1024 PNG of the logo mark (viewfinder corners + center square, gold on `#0A0B0D`) with `npm run tauri icon <png>`. Draw the PNG from the logo SVG in UI-SPEC §1.1 (Rail logo).
- Version `0.1.0` in `tauri.conf.json` + `Cargo.toml` + `package.json` (keep in sync).
- `npm run tauri build` → installer under `src-tauri/target/release/bundle/nsis/`.

## Step 3 — Docs (in `docs/`, English, plain)

| File | Content |
|---|---|
| README.md | what FrameForge is / is not, screenshots from `docs/design/screens/`, install, first run, privacy (local only) |
| BUILD.md | prerequisites, `npm install`, `npm run tauri dev`, getting FFmpeg into `binaries/`, `npm run tauri build`, troubleshooting (incl. the parentheses-in-path note) |
| ARCHITECTURE.md | module map (ff-core vs src-tauri vs UI), data flow (probe → compat → plan → job → validate), events, why Tauri + React (PRD §19), how to swap the UI later |
| TESTING.md | how to run unit/integration tests, gen-testmedia, calibration table (Phase 5), performance numbers (Phase 6), results of the clean-PC smoke test — real numbers only |
| CHANGELOG.md | 0.1.0 entry listing features per phase |
| THIRD_PARTY_LICENSES.md | FFmpeg (version, build, URL, SHA-256, GPL/LGPL text + source offer/link), Tauri, all Rust crates (`cargo install cargo-about` → generate) and npm packages (`npx license-checker --production --summary`), fonts (Inter, Inter Tight, JetBrains Mono — OFL), lucide (ISC) |
| HOW-TO-UPDATE-PROFILES.md | editing/importing profile JSON, schema, `verified`/`source_type` meaning, bump `version` |

About screen → "View licenses" shows THIRD_PARTY_LICENSES.md (bundle it as a resource and render as plain preformatted text).

## Step 4 — Clean-PC smoke test (Bos does this; you prepare the checklist)

Use Windows Sandbox (Windows Pro) or a second PC without Rust/Node:
1. Run the installer (no admin prompt expected).
2. Launch from Start menu → dark window, empty state, footer "FFmpeg x.y ready".
3. Drop a phone video → specs, destinations, verdict.
4. Optimize to TikTok → Queue → Verified → Show in folder.
5. Enhance + Preview + Export → Verified.
6. Uninstall → app folder removed; Videos\FrameForge outputs remain.
Write results into TESTING.md.

## Tests
`cargo test --workspace`, `cargo test -p ff-core -- --ignored`, `npm run build`, `npm run tauri build` all green; installer size reported (app vs sidecars); PRD §19 budget re-measured on the installed build.

## Done when
Installer works on the clean machine (per Bos's result), docs complete and honest, licenses complete, self-review ticked, report written, stop. v1.0 is done; Phase 8 (AI) only on Bos's go.
