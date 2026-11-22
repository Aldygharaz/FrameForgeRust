# FRAMEFORGE — Product Requirements (v3, Gemini edition)

Revised from Bos's master prompt v2. Same product, tighter scope, concrete decisions where v2 left things open.
Version scope: **v1.0** = Phases 1–7 in PLAN.md. **v1.1** = AI upscaling (Phase 8). Anything not listed here is out of scope.

---

## 1. Product in one line

Drop a video in → see its real specs and quality → pick a platform → see what passes and what doesn't → optionally fix/enhance → export a copy that is re-checked before it's called done.

## 2. Principles (apply to every decision)

| Principle | What it means in code |
|---|---|
| Inspect before modify | No export plan is built before `inspect` has run on that file. |
| Preserve the original | Input files are opened read-only. Output path ≠ input path, always. |
| Don't degrade good footage | If every compat check passes and no enhancement is chosen, the plan is **stream copy** (remux) or "nothing to do". |
| No fake HD | Plain resize is labeled "Resize (Lanczos)". It is never called "enhance" or "HD". |
| Enhancement is opt-in | Default enhancement = Off. The app may *suggest*, never auto-apply. |
| Re-encode only when needed | Copy each stream when it already matches the plan (rules in §7.2). |
| Real processing only | See GEMINI.md hard rule 2. |
| Local only | No network calls except: explicit user-triggered profile import from a file, and (v1.1) explicit model download with consent. No telemetry. |

## 3. Users and main flow

User = content creator on Windows 10/11 x64, not technical. Main flow, all on the **Check** screen:

1. **Import** — drag & drop or Browse, one or many files.
2. **Analyze** — runs automatically on import (probe instantly, quality scan in background).
3. **Pick destination** — Destination list in the Output column, each row showing that platform's readiness (UI-SPEC §4.1).
4. **Read the report** — verdict + Summary / Full specs tabs (UI-SPEC §3).
5. **Pick action** — Analyze only · Optimize for platform · Enhance + optimize.
6. **Preview** (required when enhancement is on) — before/after on real frames from the video.
7. **Export** — goes to Queue.
8. **Verify** — output is re-probed; final report shows pass/warn/fail.

## 4. Screens

Defined visually in LAYOUT.md. Navigation: **Check · Queue · Profiles · Settings · About**.
(v2 called "Profiles" "Presets"; they are the same thing — platform profiles. There are no user "editing presets".)

## 5. Import & inspection

### 5.1 Input
- Accepted extensions: `.mp4 .m4v .mov .mkv .webm .avi .mpg .mpeg .3gp`. Anything else → rejected with a message, still listed so the user sees why.
- Drag & drop uses the **Tauri window drag-drop event** (`getCurrentWebview().onDragDropEvent`), which gives real file paths. Do not use HTML5 `File` objects (no path).
- Browse uses `tauri-plugin-dialog` (multi-select, video filter).
- Duplicate path already in the list → ignore and flash the existing card.
- Max files in list: 100 (keeps UI sane). Probing runs with a concurrency limit of 4.

### 5.2 Probe (instant, < 1 s typical)
Run `ffprobe` with JSON output (exact args in COOKBOOK §2). Parse into `MediaInfo`:

- container: format_name, duration, size, overall bit_rate, `moov` position (faststart yes/no, MP4/MOV only)
- video (first video stream; report count): codec, profile, level, width, height, SAR, DAR, pix_fmt, bit depth (from pix_fmt / `bits_per_raw_sample`), r_frame_rate, avg_frame_rate, VFR flag (r ≠ avg beyond 0.5 %), bit_rate (stream, else estimated from container minus audio — label "estimated"), field_order, color_range, color_primaries, color_transfer, color_space, rotation (side_data displaymatrix or `rotate` tag), HDR flag (transfer `smpte2084` or `arib-std-b67`) + mastering/CLL side data presence
- audio (each stream): codec, profile, sample_rate, channels, channel_layout, bit_rate, duration
- other streams: subtitle/data/attachment count and codecs
- "display size" = width/height after applying rotation and SAR → this is what orientation & aspect checks use

Every field that can be missing is `Option<_>`. The UI shows "Unknown" for `None`.

Unreadable/corrupt file → card shows "Can't read this file" + the first meaningful ffprobe stderr line. One bad file never stops the others.

### 5.3 Thumbnail
One JPEG frame at 10 % of duration (fallback: first frame), 320 px wide, cached in the app cache dir by a hash of path+size+mtime. Shown via Tauri's asset protocol (`convertFileSrc`), with the cache dir added to the asset scope.

## 6. Quality diagnostics

Runs in the background after probe. Must not block the UI or the compat report.

### 6.1 Sampling
Pick **6 segments × 2 s** spread evenly (skip first/last 3 %). For videos < 20 s, analyze the whole file. Use input-side `-ss` seeking per segment. Downscale analysis to max 960 px wide for speed (except blur, which runs at native size up to 1920).

### 6.2 Detectors (all via FFmpeg filters — no custom CV in v1)

| Indicator | Filter | Flag when (starting thresholds — tune with test media, record final values in code constants) |
|---|---|---|
| Blur / soft | `blurdetect` | mean blur above threshold relative to resolution |
| Compression blocking | `blockdetect` | mean block score high |
| Noise | `signalstats` (YDIF temporal + YHIGH-YLOW spread) or `bitplanenoise` | sustained high temporal difference on low-motion frames |
| Under/over exposure | `signalstats` YAVG, YLOW, YHIGH | YAVG < 40 or > 215 (8-bit scale) over most samples |
| Saturation | `signalstats` SATAVG | very low (washed out) or very high |
| Interlacing | `idet` | TFF+BFF frames > 70 % of multi-frame detections |
| Black frames | `blackdetect` | any segment ≥ 0.5 s (report timestamps) |
| Frozen frames | `freezedetect` | any freeze ≥ 2 s |
| Letterbox / pillarbox | `cropdetect` | consistent crop smaller than frame → "black bars detected" |
| Low bitrate | math, no filter | bits-per-pixel = bitrate / (w × h × fps); flag below ~0.05 for H.264 |

Banding detection is **not** in v1 (no reliable FFmpeg-only method). Don't show it.

### 6.3 Presentation
Each finding: title, plain-language explanation, confidence (Low / Medium / High), and which samples triggered it. Never say "bad quality". Say e.g. "Mild compression blocking detected (medium confidence)."

### 6.4 Score
No single 0–100 quality score. Show two separate summaries:
- **Platform readiness:** `Readiness` enum (CONTRACTS) → verdict headline rules in UI-SPEC §3.4.
- **Visual condition:** shown as finding rows in the Summary tab (UI-SPEC §3.6), never as a score.

## 7. Platform profiles & compatibility

### 7.1 Profile files
One JSON file per profile in `profiles/`, schema in `profiles/_schema.md`. Seed files are provided (see that folder). Every value carries:
- `status`: `required` | `recommended` | `optional` | `unknown`
- `source_type`: `official` | `official_ads` | `official_api` | `community` | `app_default`
- profile-level `sources[]`, `last_verified`, `verification_notes`, `context` (`organic` | `ads` | `api`)

Rules:
- Never treat `official_ads` / `official_api` / `community` values as hard requirements for an organic profile. A `community` value can at most produce a **Warning**, never **Action needed**.
- Profiles are loaded at startup from the bundled folder, then from the user profiles dir (user files with the same `id` and higher `version` override). Invalid file → skipped with an error shown in Profiles screen, never a crash.
- Profiles screen: list, enable/disable, view sources & verified date, import JSON file, export, reset built-ins.

### 7.2 Compatibility checks
For each check output `{ id, label, status: Pass|Warning|ActionNeeded|Unknown, rule_kind: required|recommended|..., source_type, actual, expected, message }`.

Checks: aspect ratio · resolution (vs recommended and min) · orientation · frame rate (range/min) · VFR · video codec · container · pixel format / bit depth · color tags (SDR BT.709 expectation where profile says so) · HDR · scan type · SAR · rotation · audio present · audio codec · audio sample rate · audio channels · faststart · file size / duration limits (only if sourced).

Status mapping:
- Value violates a `required` official rule → **ActionNeeded**
- Value misses a `recommended` rule (any source) → **Warning**
- Profile has no reliable value, or media value unknown → **Unknown**
- Otherwise → **Pass**

### 7.3 "Nothing to do"
If no ActionNeeded and the user didn't choose enhancement/resize/orientation change, the recommendation card says so: "This file already fits <profile>. Export not needed — or remux to fix <small things> without re-encoding." (Remux offered only if it fixes something, e.g. faststart.)

## 8. Output formatting

### 8.1 Orientation / canvas
Options: Keep original (default) · 16:9 · 9:16 · 1:1 · 4:5 · Custom W×H (even numbers, 144–4096 each side).
Target size defaults from profile `recommended_dimensions` for that aspect; otherwise computed from source short side, **never upscaled by default** (upscale only if the user picks a bigger target explicitly; then a "resize can't add real detail" note shows).

### 8.2 Fit policy (only when source aspect ≠ target aspect)
1. **Fit** (default) — whole frame visible, pad with black.
2. **Center crop** — fills canvas; warning shows % of image cut off.
3. **Blurred background** — fit foreground over a blurred, cropped copy.
Filter graphs in COOKBOOK §5. Never stretch. Always end with `setsar=1`.

## 9. Enhancement (v1: FFmpeg filters only)

| Preset | Chain (order fixed) | Notes |
|---|---|---|
| Off (default) | — | |
| Clean Up | deblock (if blocking found) → hqdn3d low → cas low | conservative |
| Denoise | hqdn3d (Low/Med/High) or nlmeans (High-quality toggle, slow) | |
| Sharpen | cas (Low/Med/High) | `cas` chosen over `unsharp` for fewer halos |
| Resize | scale lanczos to target | labeled honestly, not "enhance" |
| Custom | user toggles each step, same fixed order | |

Fixed order: deinterlace → denoise/deblock → scale/canvas → sharpen → format/color.
Exact strengths in COOKBOOK §6.

Guardrails (enforced in `plan`, not just UI): no auto-upscale, no auto-sharpen, no fps change by default, no SDR→HDR, no color transform unless needed (HDR→SDR or missing tags) and explained.

### 9.1 Preview (mandatory when any filter is on)
- Take **4 frames** (from the quality sample points) → render original + processed PNG for each at output resolution.
- Show in the before/after compare split in the viewer (UI-SPEC §3.2). User can step through the 4 frames.
- Optional "3-second clip" button: renders a short H.264 proxy of original and processed side by side for motion/flicker check.
- Preview uses the **same filter chain builder** as export. No separate code path.

### 9.2 AI upscaling (v1.1 — Phase 8, not in v1.0)
- `UpscalerBackend` trait exists in v1.0 with only a `None` implementation; the enhancement dropdown does **not** show "AI Upscale" until a backend is installed and passes a self-test.
- Planned backend: `realesrgan-ncnn-vulkan` (external exe, Vulkan). Frame-based: extract frames → upscale → re-encode with original audio. Must show model name, license, download size, required temp disk space estimate (frames as PNG are large: plan ~3–6 MB per 1080p frame), and warn about invented detail on faces/text/UI/logos and possible flicker.
- No model download without explicit consent; verify SHA-256; user chooses model dir.

## 10. Out of scope (do not build)

Timeline · trim/split · multi-clip · transitions · text/subtitle editor · stickers/creative filters/templates · keyframes · audio editing/music/voiceover · multi-layer compositing · manual crop handles/free canvas · uploader/scheduler · cloud processing · "pause" button (unless proven reliable) · pseudo-HDR · frame interpolation.

## 11. Approved honest fallbacks

| If this can't be done reliably | Do this instead |
|---|---|
| Hardware encoder fails smoke test | Hide it, use libx264, show reason in Settings → Performance |
| `zscale` missing (needed for HDR tone-map) | Detect HDR, show warning, block HDR→SDR export with clear message; allow HDR passthrough only with HEVC 10-bit if user chooses |
| A quality detector filter missing in the FFmpeg build | Show that indicator as "Unavailable in this FFmpeg build" |
| Size estimate | Show "≈ X–Y MB (estimate)" from the preview encode's real bitrate; if no preview yet, show a range from profile bitrate guidance |
| ETA | Only show once speed is measured from real `-progress` data; otherwise show percent only |

## 12. Encoding & export

### 12.1 Defaults
- Container MP4 + `-movflags +faststart`. MOV only if user picks it.
- Video: libx264, High profile, `yuv420p`, CRF mode. Quality modes: **Balanced** (CRF 20, preset medium) · **High quality** (CRF 17, slow) · **Smaller file** (CRF 24, medium) · **Custom** (CRF or target bitrate; 2-pass only when a target size is set).
- Cap: `-maxrate` = profile high-end bitrate for that resolution/fps class (if profile has one) × 1.5, `-bufsize` = 2× maxrate. No cap if the profile says "no limit".
- Optional codecs: HEVC (libx265 / hw) and AV1 (libsvtav1 / hw) — shown only if the encoder exists **and** the profile allows them.
- Frame rate: preserve. VFR source → offer "Convert to constant frame rate" (`-fps_mode cfr` at the nearest common rate), off by default unless the profile requires CFR.
- Profile encoder hints (e.g. YouTube: closed GOP, GOP = fps/2, 2 B-frames) applied from profile `encoder_hints`.
- Audio: copy if AAC-LC and sample rate/channels already OK; else AAC (native encoder) at profile bitrate, 48 kHz if profile says so, else keep 44.1/48. Never upmix; never upsample beyond 48 kHz. Mono stays mono.
- SDR output tagged BT.709 (`-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv`) **only** when source is BT.709 or untagged-SD/HD; if source is tagged something else, convert properly (COOKBOOK §7) and say so.
- Rotation: re-encode bakes rotation in (FFmpeg autorotate) and output has no rotation metadata. Stream copy keeps rotation → validator checks it.
- Interlaced → `bwdif` deinterlace (send_frame) when user enables it; suggested automatically if `idet` or field_order says interlaced.

### 12.2 Stream copy decision (per stream)
Video copy allowed only if ALL: no filters, no canvas/scale change, codec + profile allowed by target, pix_fmt allowed, progressive, SAR 1:1, no rotation issue, container supports it. Audio copy if codec/sample rate/channels allowed. Otherwise re-encode that stream only.

### 12.3 Output naming
Template default: `{name}_{profile}_{w}x{h}.mp4` → e.g. `clip_youtube-standard_1920x1080.mp4`. Sanitize for Windows (no `<>:"/\|?*`, no trailing dot/space, no reserved names). Collision → append `_2`, `_3`… unless the user enabled "replace existing" (and even then never the source).

### 12.4 Hardware encoders
Detect from `ffmpeg -encoders` (`h264_nvenc`, `hevc_nvenc`, `av1_nvenc`, `h264_amf`, `hevc_amf`, `av1_amf`, `h264_qsv`, `hevc_qsv`, `av1_qsv`), then smoke-test each with a 1-second lavfi encode (COOKBOOK §8). Only passing encoders are selectable. Default is **CPU (libx264)** for quality; HW is a user choice in Settings. Encode failure on HW → retry once on CPU automatically, note it in the report.

## 13. Queue

- Jobs: one source × one profile × one settings set. Same source can have multiple jobs (variants).
- States: `Queued → Preparing → Encoding → Validating → Done | DoneWithWarnings | Failed | Cancelled`.
- Concurrency: default 1 heavy job (configurable 1–3). Bounded channel.
- Progress from `-progress pipe:1` (`out_time_us` / duration). Speed shown from `speed=`. ETA per §11.
- Cancel: kill process tree via job object, delete partial output and temp files, state `Cancelled`.
- Retry: failed/cancelled job → re-queue with same settings.
- Temp dir per job inside app cache; cleaned on success, failure, and cancel. Cleanup only ever deletes paths inside the app cache dir.

## 14. Post-export validation

Re-probe output. Checks: exists, size > 0, readable, duration within ±0.5 s or ±1 % of expected, video stream present, audio present if expected, resolution/SAR/aspect = plan, codec/container = plan, fps = plan (±0.01), pix_fmt = plan, color tags = plan, audio sample rate/channels = plan, rotation = none (for re-encodes), A/V stream durations within 0.2 s of each other.

Any hard mismatch → `Failed` (keep the file, explain). Soft mismatch → `DoneWithWarnings`. FFmpeg exit code 0 alone never means success.

Final report (shown in Queue, exportable as `.txt` beside the output): source, profile, in/out resolution, codecs, fps, bitrates, audio, filters + strengths, encoder used (and fallback if any), output size, every validation check, warnings, output path.

## 15. Settings (stored as JSON in the app config dir)

- **General:** Theme (Dark default / Light / System) · Default output folder (default: `Videos\FrameForge`) · Cache folder · Replace existing output (off).
- **Performance:** Encoder (Auto=CPU / detected HW list) · Max concurrent jobs · Thread limit (0 = auto) · Preview quality · Clear cache (shows size).
- **Enhancement:** Default preset (Off) · Preview frame count (4) · (v1.1) model dir + downloads.
- **Tools:** detected ffmpeg/ffprobe path + version + build config flags (gpl, zimg, svtav1…), "Choose ffmpeg folder" override.

## 16. FFmpeg dependency decision

- Dev: use ffmpeg/ffprobe on PATH or in `app/binaries/`.
- Release: bundle `ffmpeg.exe` + `ffprobe.exe` as Tauri sidecars (`bundle.externalBin`, names with target triple suffix `-x86_64-pc-windows-msvc`).
- Required build: FFmpeg ≥ 6.1, Windows x64, GPL build with libx264, libx265, libsvtav1, libzimg (e.g. gyan.dev "full" or BtbN `ffmpeg-master-latest-win64-gpl` / release-gpl). Record exact version/URL/SHA-256 in `THIRD_PARTY_LICENSES.md`.
- Licensing note for Bos (not legal advice): a GPL FFmpeg shipped as a separate executable alongside the app is common practice, but it brings GPL obligations (license text, source offer/link). Phase 7 includes writing those notices. If Bos wants to avoid GPL entirely, the alternative is an LGPL build without libx264/libx265 (then H.264 comes from hardware encoders only) — decide before Phase 7.
- Startup: if tools are missing or too old, the Check screen shows a single clear blocker card with the reason and a "Choose ffmpeg folder" button. Nothing else pretends to work.

## 17. Language & copy

The app UI is **English only** (Bos's decision, 2026-11-23). All strings live in `src/strings.ts`. Copy style: short, plain, sentence case, no hype, no exclamation marks. Say what is true. Examples: "Ready to upload, with 2 notes." · "Resize can't add real detail." · "TikTok publishes no official spec for regular uploads." Not: "Oops! Your video needs a glow-up!" Phase reports to Bos stay in Indonesian (GEMINI.md §6).

## 18. Acceptance criteria for v1.0

Same 22 criteria as Bos's v2 prompt §21, minus #14 (AI upscaling moves to v1.1 and is satisfied in v1.0 by: "AI Upscale is not shown unless a backend is installed and working"). Each criterion maps to a phase in PLAN.md; the phase report must show the evidence.

## 19. Performance budget ("ringan")

Bos wants the app light and fast. These are targets to **measure**, not guess. Phase 6 measures them and records real numbers in TESTING.md; Phase 7 re-checks on the installer build.

| Item | Target | How to measure |
|---|---|---|
| App installer size (without FFmpeg) | ≤ 15 MB | size of the NSIS `.exe` minus sidecars |
| FFmpeg sidecars | smallest build that has the encoders/filters we actually use | list them in THIRD_PARTY_LICENSES; don't ship a "full" build "just in case" |
| Cold start → window interactive | ≤ 1.5 s on a mid-range PC | timestamp log from `main()` to first `app://ready` event |
| Idle RAM (FrameForge + its WebView2 processes, 1 file loaded) | ≤ 150 MB | `scripts/measure-ram.ps1`: sum Private Working Set of the app PID and its `msedgewebview2.exe` children |
| UI while exporting | no dropped frames when scrolling the queue; progress ≥ 2 updates/s | manual + event log |
| Frontend JS bundle | ≤ 250 KB gzipped | `vite build` report |
| Probe 1 file | < 1 s typical | log timing |

Rules that keep it light:
- **Rust release profile** in `app/Cargo.toml`: `[profile.release] opt-level = 3, lto = true, codegen-units = 1, strip = true, panic = "abort"`.
- **Frontend:** React + Zustand + lucide (tree-shaken, import icons one by one). No UI kits, no animation libraries, no chart libraries, no moment/lodash. Fonts as variable woff2, latin subset only.
- **No polling.** Everything updates through Tauri events; progress events throttled to ≤ 4/s.
- **Images:** thumbnails JPEG 320 px; sample frames PNG at display size (max 1080 px on the long side for the viewer; full-res only on demand for 100 % zoom). Always passed as file paths via `convertFileSrc`, never base64 over IPC.
- **Lists:** virtualize the file list and queue past 50 rows.
- **Background work:** probing max 4 parallel, quality scan max 2 parallel, heavy exports 1 by default. Scans pause while an export is encoding.
- **Cache:** bounded (default 2 GB, oldest first), cleared from Settings.
- **One window, one WebView.** No hidden extra windows.
