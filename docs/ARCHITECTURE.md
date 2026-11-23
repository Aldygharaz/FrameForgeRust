# FrameForge Architecture & System Design

This document details the architectural boundaries, module hierarchy, data flow, process execution models, and technology decisions behind FrameForge.

---

## 1. High-Level Architectural Layers

FrameForge is structured into three strictly decoupled layers:

```
┌────────────────────────────────────────────────────────┐
│               Frontend Layer (React 19)                │
│    UI Screens, Zustand Store, Tailwind CSS, Keyboard   │
└───────────────────────────▲────────────────────────────┘
                            │ Tauri IPC (Commands & Events)
┌───────────────────────────▼────────────────────────────┐
│              Tauri Shell Layer (src-tauri)             │
│    Thin Bridge (State, IPC handlers, File Dialogs)     │
└───────────────────────────▲────────────────────────────┘
                            │ Rust Internal API
┌───────────────────────────▼────────────────────────────┐
│            Domain Core Engine (crates/ff-core)         │
│  Inspection, Quality, Profiles, Compat, Planning, Jobs │
└───────────────────────────▲────────────────────────────┘
                            │ Process Execution (Windows Job Object)
┌───────────────────────────▼────────────────────────────┐
│            Child Processes (FFmpeg / FFprobe)          │
│        Zero Console Window, Auto-Kill on Exit          │
└────────────────────────────────────────────────────────┘
```

### Layer Separation Principles:
1. **Domain Isolation (`crates/ff-core`):**
   - Pure Rust library crate with zero Tauri or WebView dependencies.
   - Fully testable via standard `cargo test` in terminal and headless CI environments.
   - Encapsulates all domain algorithms: media probe parsing, quality heuristic analysis, platform profile validation, export plan synthesis, child process job management, and post-export verification.
2. **Thin Desktop Shell (`app/src-tauri`):**
   - Acts strictly as an adapter between Tauri 2 IPC and `ff-core`.
   - Manages desktop lifecycle, window creation, native file open/save dialogs, app paths, and event broadcasting.
   - Contains minimal business logic (<400 lines of glue code).
3. **Reactive Presentation Layer (`app/src`):**
   - Built with React 19, TypeScript, Zustand, and Tailwind CSS.
   - Pure presentation and user intent dispatching. Never synthesizes FFmpeg flags, never parses raw ffprobe stdout, and never computes compliance logic.

---

## 2. Core Engine Module Map (`crates/ff-core`)

| Module | Responsibility | Key Types / Functions |
|---|---|---|
| `tools` | Binary discovery (Sidecar -> Settings -> PATH), version interrogation, and encoder probing | `ToolRegistry`, `ToolInfo`, `find_tool_with_env` |
| `inspect` | FFprobe JSON execution and transformation into strongly typed metadata | `MediaInfo`, `VideoStream`, `AudioStream`, `probe_file` |
| `quality` | Multi-sample heuristic extraction (noise, blur, blockiness, interlacing, freeze/black frames, letterbox) | `QualityReport`, `QualityFinding`, `sample_quality` |
| `profiles` | JSON profile loader, validation, and in-memory registry | `PlatformProfile`, `ProfileRegistry`, `ProfileFile` |
| `compat` | Rule evaluation comparing `MediaInfo` against `PlatformProfile` | `CompatibilityReport`, `Check`, `RuleKind`, `Status` |
| `plan` | Transformation of media info, profile rules, and user choices into executable export instructions | `ExportPlan`, `VideoAction`, `AudioAction`, `build_export_plan` |
| `enhance` | Preset synthesis (Clean Up, Broadcast Conformance, De-interlace), filter graph construction, and preview clip generation | `EnhancePreset`, `EnhanceOptions`, `build_enhance_filtergraph` |
| `exec` | Process spawning, Windows Job Object containment, `-progress` stream parsing, and cancellation cleanup | `SpawnOptions`, `JobObject`, `run_ffmpeg_progress` |
| `jobs` | Thread-safe bounded priority queue, worker loop, concurrency limiter, state machine, and event emission | `JobManager`, `JobItem`, `JobState`, `JobEvent` |
| `validate` | Post-export verification (re-probe output and compare against plan expectations) | `ValidationReport`, `validate_output` |
| `hw` | Hardware acceleration discovery and smoke testing (NVENC, QSV, AMF) | `HwCapabilities`, `smoke_test_encoder` |
| `settings` | User preferences persistence in `%APPDATA%\FrameForge\settings.json` | `Settings`, `load_settings`, `save_settings` |

---

## 3. End-to-End Data Flow

```mermaid
flowchart TD
    A["Input File (.mp4/.mov)"] --> B["ff-core::inspect (ffprobe)"]
    B --> C["MediaInfo"]
    C --> D["ff-core::compat (Profile vs Media)"]
    C --> E["ff-core::quality (Heuristic Sampling)"]
    D --> F["CompatibilityReport"]
    E --> G["QualityReport"]
    F & G --> H["UI Review & Action Selection"]
    H --> I["ff-core::plan::build_export_plan"]
    I --> J["ExportPlan (Streams, Filters, Args)"]
    J --> K["ff-core::jobs::JobManager"]
    K --> L["Worker Thread Spawns Child FFmpeg"]
    L --> M["Windows Job Object (CREATE_NO_WINDOW)"]
    M --> N["Real-time Progress Event Stream -> UI"]
    L --> O["Export Finished (.mp4)"]
    O --> P["ff-core::validate (Re-probe & Verify)"]
    P --> Q["ValidationReport -> Final Status"]
```

---

## 4. Child Process Safety & Isolation on Windows

1. **Windows Job Object (`win32job`):**
   - Every FFmpeg and FFprobe child process is assigned to an isolated Windows Job Object with the `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` flag enabled.
   - If FrameForge crashes, hangs, or is forcefully terminated via Task Manager, the operating system kernel immediately and automatically terminates all child encoding processes.
2. **Hidden Execution (`CREATE_NO_WINDOW`):**
   - Child processes are spawned with `creation_flags(0x08000000)` (`CREATE_NO_WINDOW`) via `std::os::windows::process::CommandExt`.
   - No command-line console or terminal flashes appear for the user at any point.
3. **Safe Cancellation & Cleanup:**
   - When a job is cancelled by the user, the execution thread terminates the process tree and immediately deletes incomplete or partial output files to prevent corrupt media from lingering on disk.
4. **Non-Destructive Guarantee:**
   - Input files are opened strictly in read-only mode.
   - FrameForge forbids writing output to the same path as the input file, preventing accidental data loss.

---

## 5. Technology Selection Rationale (PRD §19)

### Why Rust + Tauri 2 + React 19?
- **Resource Footprint:** Unlike Electron (which routinely consumes 400MB–800MB RAM even when idle), FrameForge consumes only **~96MB** Private Working Set across its entire process tree.
- **Instant Startup:** The application cold starts in **~1.07 seconds** to fully interactive, well beneath our 1.5s budget.
- **Robust Concurrency:** Rust's memory safety and Tokio's asynchronous primitives allow high-performance background execution without thread starvation or race conditions.
- **Zero-Drift Contracts:** Rust types in `ff-core` are synchronized to TypeScript definitions in `src/types/` using `ts-rs`, ensuring type safety across the IPC boundary.

### Swapping the UI Layer
Because `crates/ff-core` is an independent Rust domain library with zero ties to Tauri or React:
- A command-line CLI tool (`ff-cli`) can be created in less than 200 lines of code.
- A future native Windows UI (e.g., Slint, egui, or native WinUI 3) can directly consume `ff-core` without altering any media processing logic.
