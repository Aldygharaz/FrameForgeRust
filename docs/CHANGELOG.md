# FrameForge Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.1.0] - 2026-11-23

### Initial Release (v1.0 Milestone)

FrameForge 0.1.0 is the first complete production release, implementing all core requirements across Phases 1 through 7.

### Features by Development Phase:

#### Phase 1 — Project Foundation, Tool Interrogation & Safe Process Execution
- Cargo workspace configuration (`crates/ff-core`, `app/src-tauri`, React frontend).
- External binary discovery mechanism (bundled sidecar -> custom user path -> system PATH).
- Hardware acceleration detector querying NVENC, Intel QSV, and AMD AMF encoders.
- Process executor with Windows Job Object containment (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) and hidden console execution (`CREATE_NO_WINDOW`).
- Safe execution guarantees: read-only input handling, strict output collision rejection, and automatic cleanup of partial files upon cancellation.

#### Phase 2 — Inspection, Profile Registry & Compatibility Engine
- Deep technical metadata probing via `ffprobe` JSON parsing into strongly typed `MediaInfo`.
- Platform profile registry supporting versioned JSON schemas (YouTube 1080p/4K, TikTok, Instagram Reels/Stories/Feed, Custom).
- Compatibility engine comparing media metadata against platform profiles with severity capping (Required/Official/Verified rules).
- Two-tier verdict calculation ("Uploadable as-is" vs "Action needed" vs "Warning").

#### Phase 3 — Export Planning & Encoding Pipeline
- Deterministic `ExportPlan` synthesis distinguishing stream copy (remux) from required re-encoding.
- Hardware-accelerated and software encoder pipeline (`h264_nvenc`, `hevc_nvenc`, `h264_qsv`, `h264_amf`, `libx264`, `libx265`).
- Automatic aspect ratio adaptation (Letterbox / Pillarbox padding).
- Thread-safe `JobManager` worker loop with real-time FFmpeg `-progress` stream parsing, calculating current FPS, speed multiplier, elapsed time, and dynamic ETA.
- Automated post-export validation (`validate_output`) re-probing the exported file and comparing against plan expectations.

#### Phase 4 — Core UI Experience & Visual Design
- Complete React 19 UI following the approved design system (tokens, type scales, surface tiers).
- Left Rail navigation with live status indicator (`FFmpeg ready` / missing tool status).
- Files column supporting single and multi-selection, file drag-and-drop, and remove actions.
- Check Screen featuring collapsible Technical Specs drawer, Destination selector, and Plan Summary card with action buttons.
- Real-time Queue drawer displaying active jobs, progress bars, cancellation triggers, and export logs.

#### Phase 5 — Quality Indicator Engine & Conservative Enhancement
- Multi-segment heuristic sampling engine detecting:
  - High-frequency video noise (`signalstats` YDIF).
  - Image blur (`blurdetect`).
  - Interlacing artifacts (`idet` field dominance).
  - Black frame intervals (`blackdetect`).
  - Frozen frame intervals (`freezedetect`).
  - Active letterbox/pillarbox padding detection (`cropdetect`).
  - Low bitrate compression risk assessment (Bits-Per-Pixel).
- Conservative enhancement filter graphs:
  - Clean Up (adaptive deblock, denoise, and unsharp masking).
  - Broadcast Conformance (`scale=in_range=auto:out_range=limited`).
  - De-interlace (`yadif=mode=send_frame:parity=auto`).
- Instant Enhancement Preview rendering 4 split-screen sample picks and generating a 3-second comparison video clip with export size estimation.

#### Phase 6 — Batch Operations, Concurrency & Polishing
- Multi-file batch queueing with `Ctrl` + `Shift` multi-selection.
- Dynamic job concurrency control (1 to 4 parallel jobs) with `ActiveJobGuard`.
- Complete Settings modal (General, Performance, Enhancement, and Tools management).
- System-reactive dark and light themes with live `prefers-color-scheme` listener.
- Full desktop keyboard shortcuts (`Ctrl 1–5`, `Ctrl O`, `Ctrl Enter`, `Delete`, `[`, `]`, `F`).
- Comprehensive performance validation meeting all PRD §19 budgets:
  - Private working set: 96.9 MB (Budget: <= 150 MB).
  - Cold startup latency: 1.07s (Budget: <= 1.5s).
  - Production frontend bundle: 106.45 kB gzip (Budget: <= 250 kB).
  - Probe latency: 77.2 ms/file.

#### Phase 7 — Packaging, Installer & Documentation
- Bundled FFmpeg & FFprobe 64-bit binaries as native Tauri sidecars.
- Standalone NSIS Windows installer (`currentUser` mode, start menu shortcut, custom app icon).
- Complete technical documentation suite (`README.md`, `BUILD.md`, `ARCHITECTURE.md`, `TESTING.md`, `HOW-TO-UPDATE-PROFILES.md`, `THIRD_PARTY_LICENSES.md`).
- Integrated third-party license inspector in the About screen.
