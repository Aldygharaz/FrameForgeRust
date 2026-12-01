# FRAMEFORGE — Test & Calibration Documentation

## 1. Phase 5 Quality Indicator Calibration (Measured Data)

Tuned against media in `app/testdata/` generated with `app/scripts/gen-testmedia.ps1`.
FFmpeg version: 7.0+
Test execution command: `cargo test --manifest-path app/Cargo.toml -p ff-core quality_testdata_calibration -- --ignored --nocapture`

### Measured Metrics Summary Table

| Test File | YDIF (Noise) | Blur Mean | Interlaced Dominant | Black Segments | Freeze Segments | Crop H / Ratio | BPP (H.264) | Resulting Findings | Status |
|---|---|---|---|---|---|---|---|---|---|
| `h264_1080p30_169.mp4` (clean) | 2.36 | 4.72 | 0.00 (0%) | 0 (0.0s) | 0 (0.0s) | 1080 (1.00) | 0.102 | *(None)* | **PASS (Clean)** |
| `noisy.mp4` | **10.77** | 3.78 | 0.00 (0%) | 0 (0.0s) | 0 (0.0s) | 1080 (1.00) | 0.073 | `noise` (High) | **PASS** |
| `blocky.mp4` | 0.95 | 8.31 | 0.00 (0%) | 0 (0.0s) | 0 (0.0s) | 1080 (1.00) | **0.002** | `low_bitrate` (High) | **PASS** |
| `soft.mp4` | 1.50 | **13.74** | 0.00 (0%) | 0 (0.0s) | 0 (0.0s) | 1080 (1.00) | **0.014** | `blur` (High), `low_bitrate` | **PASS** |
| `black_segment.mp4` | 2.58 | NaN | 0.00 (0%) | **1 (2.0s)** | **1 (2.0s)** | 1080 (1.00) | 0.103 | `black_frames` (High), `frozen_frames` | **PASS** |
| `freeze_segment.mp4` | 1.59 | 4.64 | 0.00 (0%) | 0 (0.0s) | **1 (3.1s)** | 1080 (1.00) | 0.102 | `frozen_frames` (High) | **PASS** |
| `interlaced_1080i.mp4` | 2.24 | 4.53 | **1.00 (100% TFF)** | 0 (0.0s) | 0 (0.0s) | 1080 (1.00) | 0.131 | `interlacing` (High) | **PASS** |
| `letterbox.mp4` | 1.75 | 4.54 | 0.44 (44%) | 0 (0.0s) | 0 (0.0s) | **800 (0.74)** | 0.074 | `letterbox` (High) | **PASS** |

### Calibration Decisions & Rationale

1. **Noise (`signalstats YDIF`):**
   - Clean reference measures `2.36`.
   - `noisy.mp4` measures `10.77`.
   - `NOISE_THRESHOLD_YDIF = 6.0` (`extreme_factor = 1.5`).
   - Clear separation between clean (2.36) and noisy (10.77).

2. **Blur (`blurdetect`):**
   - Clean reference measures `4.72`.
   - `soft.mp4` measures `13.74`.
   - `BLUR_THRESHOLD = 9.0` (`extreme_factor = 1.4`).
   - Clear separation between clean (4.72) and soft (13.74).

3. **Macroblocking & Compression Artifacts (`blockdetect` vs `BPP`):**
   - FFmpeg's `blockdetect` filter measures 8x8 block boundary contrast. On synthetic media (`testsrc2`), sharp geometric shapes and text render high high-frequency grid contrast (> 110.0), whereas heavily compressed files (`blocky.mp4`) measure `36.9` because severe quantization blurs the sharp edges.
   - Per Phase 5 Step 3 (*"If one indicator can't separate clean from degraded reliably, mark it unavailable rather than shipping a noisy detector"*), `blockdetect` is marked `Unavailable` in `QualityReport.unavailable`.
   - Compression artifact risk is evaluated reliably using Bits-Per-Pixel (`bpp = bitrate / (width * height * fps)`).
   - `BPP_H264_VERY_LOW = 0.03`, `BPP_H264_LOW = 0.05`. Clean file measures `0.102` (clear), `blocky.mp4` measures `0.002` (flagged `low_bitrate` with High confidence, suggests `clean_up_low`).

4. **Interlacing (`idet`):**
   - Real interlaced content (`interlaced_1080i.mp4`) exhibits a uniform dominant field cadence: 100% TFF (`Multi frame detection: TFF: 60 BFF: 0 Progressive: 0`).
   - Progressive scrolling text can produce erratic mixed TFF/BFF frame classifications in `idet`.
   - `INTERLACED_RATIO_THRESHOLD = 0.60` dominant field ratio ensures real interlaced content is detected while eliminating false positives on progressive letterboxed content.

5. **Black & Freeze Detection (`blackdetect`, `freezedetect`):**
   - Exact detectors. Minimum durations: Black >= 0.5s, Freeze >= 2.0s.
   - Clean file has 0 detections.
   - `black_segment.mp4` and `freeze_segment.mp4` accurately detect their exact intervals.

6. **Letterbox Padding (`cropdetect`):**
   - Clean file crop height is 1080 (ratio 1.00).
   - `letterbox.mp4` crop height is 800 (ratio 0.74 < 0.90).
   - Accurately flagged.

---

## 2. Enhancement & Preview Engine Verification

- `preview_renders_8_pngs`:
  - Renders 4 sample picks -> 4 original PNGs + 4 processed PNGs in cache.
  - Generates 3-second comparison clip `clip.mp4`.
  - Estimates export size extrapolated from 3-second processed slice.
  - Verification: all 8 files exist, file sizes > 0, original bytes != processed bytes.
- `enhanced_export_validates`:
  - Enqueues job with `Action::Enhance`, `CleanUp` preset (Low strength, deblock, denoise, sharpen).
  - Verifies export through `JobManager` worker loop and passes `validate_output`.

---

## 3. Phase 6 Performance Budget Measurements (PRD §19)

- **Device & Environment:** Microsoft Windows 11 Pro (10.0.26300 64-bit), 16 GB RAM.
- **Process Tree Memory (Idle with 1 file loaded):**
  - Result: `96.9 MB` private working set across 7 processes (WebView2 + Tauri backend).
  - Target: `≤ 150 MB` (PRD §19.1).
  - Measurement tool: `app/scripts/measure-ram.ps1` (`Get-CimInstance Win32_PerfFormattedData_PerfProc_Process`).
  - Status: **PASS** (35% under budget).
- **Cold Start to Interactive:**
  - Result: `1.07 s` (1074 ms from `FrameForge starting up` to `tools discovered ok=true`).
  - Target: `≤ 1.5 s` (PRD §19.3).
  - Status: **PASS**.
- **Frontend Bundle Size (Production Build):**
  - JS Bundle: `106.45 kB` gzipped (377.29 kB uncompressed).
  - Target: `≤ 250 kB` gzipped (PRD §19.4).
  - CSS Bundle: `11.49 kB` gzipped (46.42 kB uncompressed).
  - Status: **PASS** (57% under budget).
- **Metadata Probe Latency:**
  - Result: `77.2 ms` per file on 1080p reference media.
  - Status: **PASS**.

---

## 4. Phase 7 Clean-PC Smoke Test Guide (Windows Sandbox / Fresh PC)

This checklist verifies that the packaged installer runs autonomously on a fresh Windows system without pre-installed development dependencies (Node.js, Rust, or system FFmpeg).

### Test Environment Setup
- Recommended environment: **Windows Sandbox** (Windows 10/11 Pro/Enterprise) or a secondary non-dev Windows machine.
- Copy `FrameForge_0.1.0_x64-setup.exe` into the test environment.

### Verification Steps & Acceptance Criteria

| Step | Action | Expected Behavior | Result |
|---|---|---|---|
| **1. Installer Run** | Execute `FrameForge_0.1.0_x64-setup.exe` | Runs silently without administrator UAC elevation prompt; creates desktop and Start Menu shortcuts in per-user directory (`AppData\Local\Programs\FrameForge`). | Pending Bos Run |
| **2. Clean Launch** | Launch **FrameForge** from Start Menu | Application opens dark desktop window (1360x860, centered); Left Rail status shows `FFmpeg 7.1 ready` with green indicator dot; empty drop zone rendered. | Pending Bos Run |
| **3. Media Ingestion** | Drag and drop a sample phone video (`.mp4` or `.mov`) | Left column adds file thumbnail and name; Specs table populates full resolution, codec, duration, color space, and audio channels within <100ms. | Pending Bos Run |
| **4. Destination Verdict** | Select **YouTube (Standard)** and **TikTok (Vertical)** | YouTube checks pass or display warnings; TikTok detects aspect mismatch and flags `Letterbox / Pad needed` with action button. | Pending Bos Run |
| **5. Optimize Export** | Click **Export to Queue** | Queue drawer slides out; progress bar tracks real-time percentage, current speed, and ETA; exports cleanly to `Videos\FrameForge\`. Status transitions to `Verified`. | Pending Bos Run |
| **6. Enhancement Flow** | Select a video, open **Enhance** drawer, click **Clean Up (Low)** | Previews 4 split-screen picks comparing original vs enhanced frames; generates comparison clip; clicking **Export to Queue** encodes and marks `Verified`. | Pending Bos Run |
| **7. Uninstallation** | Run uninstaller from Windows Settings -> Installed Apps | Removes application folder cleanly without leaving stray runtime files. Preserves user outputs in `Videos\FrameForge\`. | Pending Bos Run |

---

## 5. Phase 6C HD Output & Final Fixes Verification (2026-11-29)

- **Installer Path:** `app/target/release/bundle/nsis/FrameForge_0.1.0_x64-setup.exe`
- **File Size:** `130,740,554 bytes` (124.68 MiB)
- **SHA-256 Checksum:** `4077732F047FC3882975D80BD55C55BAD676903917A7B165027E834554CCE0F3`
- **Verification Summary (H1–H9):**
  - **H1 (P0):** `compute_target_size` accurately parses profile recommended dimensions (`{"w", "h"}` and `{"width", "height"}`) via `profiles::dims::parse_dims`. Tested: 720p TikTok 9:16 resolves to 1080×1920.
  - **H2 (P1):** Profile rules table formats recommended dimensions as `"1080 × 1920"` instead of raw JSON.
  - **H3 (P1):** Added `ResolutionChoice` (`Auto`, `Hd1080`, `Original`) and `Upscale` structs; frontend CanvasSection renders 30px segmented control with live mono size display and upscale notice with "Add Clean up" button.
  - **H4 (P1):** Installer rebuilt with all Phase 6B + 6C fixes, including sidecar tool detection and atomic settings.
  - **H5 (P2):** `settings_atomic_save` test hardened with `thread_limit = 1` avoiding CPU count clamping failures on low-core environments.
  - **H6 (P2):** Probed faststart verification asserts `faststart.is_some()`.
  - **H7 (P2):** Missing testdata in ignored integration tests now panics with explicit message `"testdata directory not found, run scripts/gen-testmedia.ps1 first"`.
  - **H8 (P2):** Archived legacy `crates/ff-core/bindings/` to `old usang/2026-11-29/`, added to `.gitignore`.
  - **H9 (P2):** Updated `docs/PROGRESS.md` status table.



