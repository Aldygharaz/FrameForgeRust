# FrameForge Release Readiness Check (Windows)

> Measured on Windows 11 x64 (`app.exe` release binary and NSIS installer, Phase 6I, 2026-12-12).

## Summary (B1–B6)

| # | Check | Target / Budget | Measured | Status |
|---|---|---|---|---|
| **B1** | Cold start to first screen | ≤ 1.5 s | `204 ms` (`0.20s`–`0.30s` across 3 trials to MainWindow + WebView2; `573–619 ms` to first DOM paint `"Drop a video to begin."`) | PASS |
| **B2** | Idle RAM (0 files, WebView2 included) | ≤ 150 MB | `98.3 MB` private working set across `7` processes (`app.exe` `8.3 MB` + 6 × `msedgewebview2.exe` `90.0 MB`) | PASS |
| **B3** | Active RAM (20 files loaded + 1 export running) | Report | `1,093.9 MB` private working set across `15` processes (`app.exe` + 6 WebView2 = `136.1 MB`; `ffmpeg.exe` scan + active 4K->1080p `libx264` encode = `956.2 MB`; `conhost.exe` = `1.6 MB`) | REPORT |
| **B4** | Installer size without FFmpeg / with FFmpeg | ≤ 15 MB without FFmpeg | Without FFmpeg: `2.34 MiB` (`2,454,293` bytes); With shared FFmpeg + CLI: `68.49 MiB` (`71,813,083` bytes) | PASS |
| **B5** | Clean-PC smoke test (`PATH` stripped of FFmpeg) | Must pass | Installed to `%LOCALAPPDATA%\FrameForge`; `frameforge-cli tools` detected bundled `ffmpeg.exe` (`15/15` filters); `app.exe` completed `h264_720p25.mov` -> TikTok -> Enhance Low -> 9:16 -> HD 1080p -> Preview -> Export -> Verified `1080×1920` H.264 | PASS |
| **B6** | Uninstall leftovers | Document what stays | Program dir `%LOCALAPPDATA%\FrameForge\` deleted cleanly (`INST_DIR_STILL_EXISTS=False`). User settings & cache remain when silently uninstalled (see details below) | DOCUMENTED |

---

## B6 Uninstall Details

- **Removed completely:** `%LOCALAPPDATA%\FrameForge\` (`app.exe`, `ffmpeg.exe`, `ffprobe.exe`, `frameforge-cli.exe`, all 7 FFmpeg DLLs, `uninstall.exe`).
- **Stays on disk after silent uninstall (`/S`):**
  - `%APPDATA%\com.frameforge.desktop\settings.json` (`547` bytes — user settings, preserved intentionally).
  - `%LOCALAPPDATA%\com.frameforge.desktop\` (`EBWebView`, `jobs`, `logs`, `posters`, `previews`, `samples`, `thumbs` — preserved when NSIS runs silently unless the user chooses to remove app data during interactive uninstall).

---

## B7 Shared FFmpeg Packaging Result

Replaced the two static sidecar executables (`ffmpeg.exe` `231,078,400` bytes + `ffprobe.exe` `230,862,848` bytes = `440.5 MiB` uncompressed) with Gyan.dev shared build `9.1-full_build-www.gyan.dev` (`ffmpeg.exe` `666,624` bytes, `ffprobe.exe` `275,968` bytes, plus 7 shared DLLs shipped via `bundle.resources`: `avcodec-63.dll`, `avdevice-63.dll`, `avfilter-12.dll`, `avformat-63.dll`, `avutil-61.dll`, `swresample-7.dll`, `swscale-10.dll`; `ffplay.exe` omitted).

- **Static installer size (before):** `124.63 MiB` (`130,687,553` bytes)
- **Shared installer size (after):** `68.49 MiB` (`71,813,083` bytes, SHA-256 `D803EEEDA2A884498C4680E2207CFAC1D319B13ED596196FC35A360836131504`)
- **Savings:** **`56.14 MiB` (~45.0 % smaller)** — exceeds the ≥ 30 % reduction threshold, so **shared build is kept**.
- **Verification:** Identical FFmpeg version (`9.1-full_build-www.gyan.dev`), `15 of 15` quality filters detected, encoders (`libx264`, `libx265`, `libsvtav1`, `h264_nvenc`, `h264_amf`, `h264_qsv`, `--enable-libzimg`), and full `cargo test --workspace` green.

---

## B8 Open Decisions for Bos (Before Public Release)

1. **Windows Code Signing Certificate (SmartScreen "Unknown publisher"):**
   - **Option A — Azure Trusted Signing / Artifact Signing:** ~$9.99/month (~$120/year, Basic tier, 5,000 signatures/month), cloud HSM (no USB hardware token), easy CI/CD signing; strict regional/business eligibility verification applies.
   - **Option B — Traditional OV Code Signing Certificate:** ~$150–$450/year (DigiCert, Sectigo, SSL.com, etc.) plus hardware token or cloud-HSM fee ($50–$250+). Available worldwide to registered businesses/individuals.
   - *Note:* Neither grants instant SmartScreen bypass on day 1; Windows SmartScreen reputation builds as signed downloads accumulate.

2. **Auto-Updater (`tauri-plugin-updater`):**
   - Adding automatic updates requires hosting an update manifest (`latest.json`) and signed installer binaries over HTTPS (e.g., GitHub Releases) plus generating/storing a Tauri updater Ed25519 private signing key in CI secrets (public key embedded in `tauri.conf.json`).

3. **FFmpeg GPL v3.0 Notice File in Installer Directory:**
   - Notice text (`app/public/THIRD_PARTY_LICENSES.md`) is already bundled in the frontend and viewable inside **About → View licenses**.
   - However, the NSIS script currently has `!define LICENSE ""`, and no standalone `LICENSE.txt` / `THIRD_PARTY_LICENSES.md` file is copied next to `ffmpeg.exe` in `$INSTDIR`. For strict GPL v3 redistribution hygiene (especially with shared DLLs), decide whether to copy `THIRD_PARTY_LICENSES.md` + the FFmpeg `LICENSE` text file into `$INSTDIR` via `bundle.resources` / `windows.nsis.license`.
