# PHASE 6I — Faster quality scan + release readiness

> Planned by Claude, 2026-12-12. Do this **after 6H**. Numbers below were measured on a small 2-core Linux
> test machine with FFmpeg 6.1; Bos's PC will be faster, but the ratios hold. Always measure before/after on Bos's PC.

Read first: `GEMINI.md` → this file → `quality/scan.rs`, `quality/sample.rs`, `quality/tests.rs`.

## Part A — Quality scan is the slowest thing in the app

Measured: visual scan of a **60 s 1080p** clip = **40 s**; a 5 s 1080p high-bitrate clip = 39 s.
Breakdown for the 60 s clip:

| Step | Now | Note |
|---|---|---|
| 6 segments × 2 s, one after another, `blurdetect` at up to 1920 px | 6 × 3.7 s ≈ 22 s | `blurdetect` alone is ~55 % of a segment |
| Same segment without `blurdetect` | 1.7 s | |
| Same segment with everything at 960 px wide | 1.4 s | |
| 6 segments, 2 at a time (2 cores) | 17.4 s | more gain with more cores |
| Black/freeze pass (decodes the **whole** video, scale 320) | 8.3 s | decode-bound; `fps=5` doesn't help (8.0 s) |

### A1 Run segments in parallel
`run_quality_scan` runs the 6 segment FFmpeg processes one by one. Run them with a small pool:
`min(max(cores/2, 1), 3)` at a time (respect `thread_limit` from Settings). Keep progress events in order
(done count), keep cancel working for all running processes.

### A2 Analyse at 960 px wide, then recalibrate
Change the segment chain to `scale='min(960\,iw)':-2` (cropdetect values must be scaled back ×(iw/960) before
use). **`blurdetect` and noise values change with size**, so:
1. run `quality_testdata_calibration` before the change and save the per-file metric table;
2. change to 960 px;
3. re-tune `quality/thresholds.rs` so every test file keeps the **same findings** as before
   (`soft.mp4` blur, `noisy.mp4` noise, `letterbox.mp4` bars, `interlaced_1080i.mp4` interlace, no false findings on
   `h264_1080p30_169.mp4`). The calibration test must pass unchanged.

### A3 Faster black/freeze pass
This pass is decode-bound. Add `-hwaccel auto` before `-i` for this pass only (falls back to software by itself;
if FFmpeg exits non-zero with hwaccel, retry once without it). Keep the >10 min rule but sample
3 × 20 s windows (start, middle, end) instead of only the first 30 s, so long videos are checked in the middle too.

### A4 Target
On Bos's PC: 60 s 1080p clip scan ≤ 8 s, 10 s clip ≤ 3 s. Same findings on all 26 test files.
Report before/after times for `h264_1080p30_169.mp4`, `noisy.mp4`, `h264_2160p30.mp4` and a 60 s clip
(`ffmpeg -f concat` of `h264_1080p30_169.mp4` ×6).

## Part B — Release readiness (Windows, on Bos's PC)

These were never measured on Windows. Do them, write the numbers in `docs/RELEASE-CHECK.md`.

| # | Check | Budget (PRD §19) |
|---|---|---|
| B1 | Cold start to first screen (stopwatch or `measure-ram.ps1` timestamp) | ≤ 1.5 s |
| B2 | Idle RAM, app open with 0 files (`scripts/measure-ram.ps1`, WebView2 processes included) | ≤ 150 MB |
| B3 | RAM with 20 files loaded and 1 export running | report |
| B4 | Installer size, and size without FFmpeg | ≤ 15 MB without FFmpeg |
| B5 | Clean-PC smoke test (no FFmpeg on PATH, fresh Windows user or VM): install → add 720p clip → TikTok → 9:16 → HD → Clean up Low → Preview → Export → Verified 1080×1920; `frameforge-cli tools` from the install folder shows the bundled FFmpeg | must pass |
| B6 | Uninstall leaves no files in Program/AppData except user settings (document what stays) | report |

### B7 Make the installer smaller
`ffmpeg.exe` and `ffprobe.exe` are full static builds, **231 MB each**, so the same libraries ship twice
(installer now ~125 MB). Try a **shared** FFmpeg build (`ffmpeg.exe` + `ffprobe.exe` + one set of DLLs). Ship the
DLLs via `bundle.resources` next to the exe. Requirements: same version line, same filters list
(`frameforge-cli tools` must show 15/15 quality checks and libx264/libx265/libsvtav1/libzimg), all tests green.
Report installer size before/after. If it isn't at least 30 % smaller, keep the static build and say so.

### B8 Decisions for Bos (don't do, just list in RELEASE-CHECK.md)
- Code signing certificate (removes the SmartScreen "unknown publisher" warning) — cost and options.
- Auto-update (Tauri updater plugin) — needs a place to host updates and a signing key.
- FFmpeg GPL notice: already in About → View licenses; confirm the license text file is in the installer.

## Acceptance
1. All existing tests green, calibration test unchanged and passing.
2. Scan timings before/after reported (A4).
3. `docs/RELEASE-CHECK.md` filled with B1–B6 numbers, B7 result, B8 list.
4. `PROGRESS.md`: row `6I | Faster scan + release check | ✅ SELESAI`, log in Indonesian.

## Part C — Leftovers from the 6H check (Claude, 2026-12-12, small)

6H is verified: lint 0 problems, 23/23 frontend tests, the blank-window crash is gone (checked by clicking the
real UI in a browser with fast file switching at 1360×860 and 1120×720, no errors), error boundary in place,
encoder list, queue row, spec strip and lock-order test all OK. Four small things left:

- **C1 The SummaryTab test can't catch the old bug.** `SummaryTab.test.tsx` gives the rerender a new `key`, so React
  makes a fresh component and the hooks-order bug never shows. With the old buggy SummaryTab the test still passes
  (only ESLint catches it). Do the first `rerender` **without** a `key` (same instance: `report` undefined → defined),
  keep the second one with a key. Check: put the old early-return `useState` back for a moment → the test must fail.
- **C2 Profiles table at 1120 px:** the "Verified" column is still cut and the `recommended` badge overlaps the Source
  text. Let Status/Source/Verified shrink (`whitespace-nowrap` only on the badge, `min-w-0` + wrap on Source) or hide
  the Verified column under 1280 px (show it as a ✓ after the source).
- **C3 Raw JSON in Expected value:** "Video profile" shows `{"h264":"high"}`. Format objects as `H.264: High`
  (one line per key), never print raw JSON in the UI.
- **C4** `ErrorBoundary.tsx` Reload button uses `text-[#0A0B0D]` → use the token `text-ivory-ink`.
