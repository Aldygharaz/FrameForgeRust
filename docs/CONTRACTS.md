# CONTRACTS — Rust ⇄ frontend

The single source of truth for types, Tauri commands, events and errors. Do not invent other commands or change shapes without updating this file in the same phase (and saying so in the report).

- Rust types live in `crates/ff-core/src/types/` and derive `Serialize, Deserialize, Clone, Debug` + `ts_rs::TS` with `#[ts(export, export_to = "../../src/types/")]`.
- Generate TS with `cargo test -p ff-core export_bindings` (ts-rs generates on test). Never hand-edit files in `src/types/`.
- Field names: `snake_case` in Rust, keep `snake_case` over the wire (`#[serde(rename_all = "snake_case")]` on enums). Frontend uses the generated names as-is.
- All IDs are `String` (UUID v4 via `uuid` crate).
- Times in seconds as `f64`; sizes in bytes as `u64`; bitrates in bits/s as `u64`.

---

## 1. Core types

```rust
// ---------- tools ----------
pub struct ToolsStatus {
    pub ffmpeg: Option<ToolInfo>,
    pub ffprobe: Option<ToolInfo>,
    pub ok: bool,                       // both present and >= 6.1
    pub problem: Option<AppError>,      // ToolsMissing / ToolsTooOld when !ok
    pub filters: Vec<String>,           // the subset we care about that exists (COOKBOOK top list)
    pub encoders: Vec<EncoderInfo>,
}
pub struct ToolInfo { pub path: String, pub version: String, pub is_master_build: bool, pub configuration: String }
pub struct EncoderInfo { pub name: String, pub kind: EncoderKind, pub codec: String, pub smoke_test: SmokeTest }
pub enum EncoderKind { Cpu, Nvenc, Amf, Qsv }
pub enum SmokeTest { NotRun, Passed, Failed { reason: String } }

// ---------- files & media ----------
pub struct FileEntry {
    pub id: String,
    pub path: String,
    pub name: String,                   // with extension
    pub stem: String,                   // without extension (shown in Files column)
    pub size_bytes: u64,
    pub state: FileState,
    pub thumb_path: Option<String>,     // absolute path in app cache, use convertFileSrc
    pub poster_path: Option<String>,    // viewer frame (long side ≤ 1920) until quality samples exist
    pub media: Option<MediaInfo>,
    pub quality: Option<QualityReport>,
    pub error: Option<AppError>,
}
pub enum FileState { Probing, Scanning { done: u32, total: u32 }, Ready, Error }

pub struct MediaInfo {
    pub container: Option<String>,      // "mp4", "mov", "matroska", ...
    pub container_label: Option<String>,// "MP4 (isom)"
    pub duration_s: Option<f64>,
    pub size_bytes: u64,
    pub overall_bitrate: Option<u64>,
    pub faststart: Option<bool>,        // None for non-MP4/MOV or not determinable
    pub video_stream_count: u32,
    pub video: Option<VideoInfo>,
    pub audio: Vec<AudioInfo>,
    pub other_streams: Vec<OtherStream>,
}
pub struct VideoInfo {
    pub codec: String,                  // ffprobe codec_name
    pub codec_label: String,            // "H.264", "HEVC", "AV1", "VP9", "ProRes", else upper(codec)
    pub profile: Option<String>,        // "High"
    pub level: Option<String>,          // "4.0"
    pub width: u32, pub height: u32,    // stored
    pub display_width: u32, pub display_height: u32, // after SAR + rotation
    pub orientation: Orientation,
    pub sar: Option<Rational>,
    pub dar_label: Option<String>,      // "9:16", "16:9", "1.85:1"
    pub pix_fmt: Option<String>,
    pub bit_depth: Option<u8>,
    pub bit_depth_inferred: bool,
    pub fps_nominal: Option<Rational>,  // r_frame_rate
    pub fps_avg: Option<Rational>,      // avg_frame_rate
    pub is_vfr: Option<bool>,
    pub bitrate: Option<u64>,
    pub bitrate_estimated: bool,
    pub scan: Scan,
    pub color_range: Option<String>, pub color_primaries: Option<String>,
    pub color_transfer: Option<String>, pub color_space: Option<String>,
    pub dynamic_range: DynamicRange,
    pub rotation: u16,                  // 0 | 90 | 180 | 270
}
pub struct Rational { pub num: i64, pub den: i64 }          // helper fns: as_f64(), reduced()
pub enum Orientation { Vertical, Horizontal, Square }
pub enum Scan { Progressive, InterlacedTff, InterlacedBff, Unknown }
pub enum DynamicRange { Sdr, Hdr10, Hlg, Unknown }
pub struct AudioInfo { pub index: u32, pub codec: String, pub codec_label: String, pub profile: Option<String>,
    pub sample_rate: Option<u32>, pub channels: Option<u32>, pub channel_layout: Option<String>,
    pub bitrate: Option<u64>, pub duration_s: Option<f64>, pub language: Option<String> }
pub struct OtherStream { pub index: u32, pub kind: String, pub codec: Option<String> }

// ---------- quality ----------
pub struct QualityReport {
    pub samples: Vec<SamplePoint>,      // always 6 unless the video is shorter than 20 s
    pub findings: Vec<Finding>,
    pub clear: Vec<String>,             // indicators checked and not found ("blur", "blocking", ...)
    pub unavailable: Vec<UnavailableIndicator>,
    pub sampled_only: bool,             // black/freeze ran on samples, not whole file
}
pub struct SamplePoint { pub index: u32, pub time_s: f64, pub frame_path: String }   // full-res PNG for the viewer
pub struct Finding { pub id: String, pub title: String, pub detail: String,
    pub confidence: Confidence, pub sample_indexes: Vec<u32>, pub suggests: Option<String> } // e.g. "clean_up_low"
pub enum Confidence { Low, Medium, High }
pub struct UnavailableIndicator { pub id: String, pub reason: String }

// ---------- profiles & compat ----------
pub struct ProfileSummary { pub id: String, pub version: u32, pub name: String, pub platform: String,
    pub placement: String, pub context: String, pub context_label: String, // "Organic · 9:16"
    pub enabled: bool, pub pinned: bool, pub last_verified: Option<String>,
    pub sources: Vec<Source>, pub verification_notes: String, pub verification_notes_short: Option<String>,
    pub verdict_hint: Option<String>,
    pub is_builtin: bool }
pub struct Source { pub title: String, pub url: String }

pub struct CompatReport {
    pub file_id: String,
    pub profile_id: String,
    pub readiness: Readiness,
    pub counts: CompatCounts,
    pub checks: Vec<Check>,             // ordered: ActionNeeded, Warning, Unknown, Pass
    pub verdict_hint: Option<String>,
    pub unpublished: Vec<String>,       // labels of checks that are Unknown because the platform doesn't publish them
}
pub enum Readiness { Ready, ReadyWithNotes, Uploadable, NeedsChanges }
pub struct CompatCounts { pub pass: u32, pub warning: u32, pub action: u32, pub unknown: u32 }
pub struct Check {
    pub id: String, pub label: String,
    pub status: CheckStatus,
    pub actual: Option<String>, pub expected: Option<String>,   // already formatted for display
    pub rule_status: RuleStatus, pub source_type: SourceType, pub verified: bool,
    pub explanation: String,
}
pub enum CheckStatus { Pass, Warning, ActionNeeded, Unknown }   // UI calls Warning a "note"
pub enum RuleStatus { Required, Recommended, Optional, Unknown }
pub enum SourceType { Official, OfficialAds, OfficialApi, Community, AppDefault }
pub struct CompatSummary { pub profile_id: String, pub readiness: Readiness, pub counts: CompatCounts }

// ---------- export settings & plan ----------
pub struct ExportSettings {
    pub profile_id: String,
    pub action: Action,
    pub canvas: Canvas,
    pub fit: Fit,
    pub enhance: Option<EnhanceSettings>,      // Some only when action == Enhance
    pub quality: QualityMode,
    pub video_codec: VideoCodecChoice,
    pub force_cfr: bool,
    pub deinterlace: Option<bool>,             // None = auto (on if interlaced detected)
    pub audio: AudioChoice,
    pub output_dir: String,
    pub encoder: EncoderChoice,
    pub resolution: ResolutionChoice,
}
pub enum ResolutionChoice { Auto, Hd1080, Original }
pub struct Upscale { pub from_short: u32, pub to_short: u32 }
pub enum Action { Check, Optimize, Enhance }
pub enum Canvas { Keep, Ratio16x9, Ratio9x16, Ratio1x1, Ratio4x5, Custom { width: u32, height: u32 } }
pub enum Fit { Fit, Crop, Blur }
pub struct EnhanceSettings { pub preset: EnhancePreset, pub strength: Strength,
    pub deblock: bool, pub denoise: Option<DenoiseKind>, pub sharpen: bool }
pub enum EnhancePreset { CleanUp, Denoise, Sharpen, Resize, Custom }
pub enum Strength { Low, Medium, High }
pub enum DenoiseKind { Fast, HighQuality }
pub enum QualityMode { Balanced, High, Small, CustomCrf { crf: u8 }, TargetSize { megabytes: u32 } }
pub enum VideoCodecChoice { H264, Hevc, Av1 }
pub enum AudioChoice { Auto, Copy, Aac { kbps: u32, sample_rate: Option<u32> } }
pub enum EncoderChoice { Auto, Cpu, Named { name: String } }

pub struct PlanSummary {
    pub mode: PlanMode,
    pub bullets: Vec<String>,                   // exactly what "What will happen" shows (max 3)
    pub output_path: String,                    // final path (not the .ffpart)
    pub output_name: String,
    pub target_width: u32, pub target_height: u32,
    pub estimate: Option<SizeEstimate>,
    pub needs_preview: bool,                    // true when any filter is on and no matching preview exists
    pub settings_hash: String,                  // used to match previews to settings
    pub warnings: Vec<String>,                  // e.g. "Cuts about 22% of the picture."
    pub nothing_to_change: bool,
    pub upscale: Option<Upscale>,
}
pub enum PlanMode { Remux, Encode, Mixed }      // Mixed = video copy + audio encode (or reverse)
pub struct SizeEstimate { pub low_bytes: u64, pub high_bytes: u64, pub basis: EstimateBasis }
pub enum EstimateBasis { SourceSize, PreviewEncode, ProfileBitrate }

// ---------- preview ----------
pub struct PreviewResult {
    pub file_id: String, pub settings_hash: String,
    pub frames: Vec<PreviewFrame>,              // 4
    pub clip_path: Option<String>,              // side-by-side 3 s mp4 when requested
    pub estimate: Option<SizeEstimate>,
}
pub struct PreviewFrame { pub sample_index: u32, pub time_s: f64, pub original_path: String, pub processed_path: String }

// ---------- jobs ----------
pub struct Job {
    pub id: String, pub file_id: String, pub source_path: String, pub source_stem: String,
    pub thumb_path: Option<String>, pub profile_id: String, pub profile_name: String,
    pub settings: ExportSettings, pub plan: PlanSummary,
    pub state: JobState,
    pub progress: Option<f32>,                  // 0.0–1.0, None when unknown
    pub speed: Option<f32>,                     // x realtime
    pub eta_s: Option<u32>,                     // only after >= 3 s of real progress data
    pub stage_line: String,                     // "Encoding · Clean up Low · H.264 · CPU"
    pub created_at: String, pub finished_at: Option<String>,   // RFC 3339
    pub report: Option<ExportReport>,
    pub error: Option<AppError>,
}
pub enum JobState { Queued, Preparing, Encoding, Validating, Done, DoneWithWarnings, Failed, Cancelled }

pub struct ExportReport {
    pub output_path: String, pub output_size: u64,
    pub encoder_used: String, pub fell_back_to_cpu: bool,
    pub compare: Vec<CompareRow>,               // Resolution, Codec, Frame rate, Audio, Size (+ Filters, Encoder)
    pub validation: Vec<ValidationCheck>,
    pub notes: Vec<String>,                     // honest notes ("no real detail was added")
    pub filters: Vec<String>,                   // human labels with strengths
}
pub struct CompareRow { pub label: String, pub before: String, pub after: String }
pub struct ValidationCheck { pub id: String, pub label: String, pub result: ValidationResult, pub detail: Option<String> }
pub enum ValidationResult { Pass, Warn, Fail }

// ---------- settings ----------
pub struct AppSettings {
    pub theme: Theme,                           // Dark | Light | System
    pub output_dir: String,                     // default: <Videos>/FrameForge
    pub cache_dir: Option<String>,              // None = app cache dir
    pub replace_existing: bool,
    pub encoder: EncoderChoice,
    pub max_concurrent_jobs: u8,                // 1–3, default 1
    pub thread_limit: u16,                      // 0 = auto
    pub preview_frames: u8,                     // 2, 4, 6, default 4
    pub default_action: Action,                 // check, optimize, enhance (default: optimize)
    pub ffmpeg_dir_override: Option<String>,
    pub pinned_profiles: Vec<String>,
    pub disabled_profiles: Vec<String>,
    pub last_profile_id: Option<String>,        // Destination remembered between sessions
    pub cache_limit_gb: u16,                    // default 2
    pub settings_version: u32,                  // default 1
}
pub struct SettingsPatch {
    pub theme: Option<Theme>,
    pub output_dir: Option<String>,
    pub cache_dir: Option<Option<String>>,
    pub replace_existing: Option<bool>,
    pub encoder: Option<EncoderChoice>,
    pub max_concurrent_jobs: Option<u8>,
    pub thread_limit: Option<u16>,
    pub preview_frames: Option<u8>,
    pub default_action: Option<Action>,
    pub ffmpeg_dir_override: Option<Option<String>>,
    pub pinned_profiles: Option<Vec<String>>,
    pub disabled_profiles: Option<Vec<String>>,
    pub last_profile_id: Option<Option<String>>,
    pub cache_limit_gb: Option<u16>,
    pub settings_version: Option<u32>,
}
pub struct SettingsState {
    pub settings: AppSettings,
    pub cpu_threads: u16,
    pub cache_bytes: u64,
    pub output_free_bytes: Option<u64>,
    pub restart_needed: bool,
    pub tools_source: ToolsSource,
    pub corrupt_recovered: bool,
}
pub enum ToolsSource { Bundled, Custom, Path }
pub enum Theme { Dark, Light, System }
```

## 2. Tauri commands

All commands are `async`, return `Result<T, AppError>`, and never block the main thread (heavy work is spawned on Tokio; the command returns quickly and progress comes via events).

| Command | Args | Returns | Notes |
|---|---|---|---|
| `get_tools_status` | — | `ToolsStatus` | cached; `refresh: bool` optional arg re-runs detection |
| `set_ffmpeg_dir` | `dir: String` | `ToolsStatus` | validates, saves to settings |
| `retest_encoders` | — | `Vec<EncoderInfo>` | runs smoke tests (COOKBOOK §8) |
| `add_files` | `paths: Vec<String>` | `Vec<FileEntry>` | returns entries in `Probing`; dedupes by canonical path; rejects unsupported extensions as `Error` entries |
| `remove_file` | `file_id` | `()` | cancels its scan; never deletes the file |
| `list_files` | — | `Vec<FileEntry>` | for reload |
| `start_quality_scan` | `file_id` | `()` | normally auto-started after probe; exposed for retry |
| `list_profiles` | — | `Vec<ProfileSummary>` | |
| `check_compat` | `file_id, profile_id` | `CompatReport` | pure Rust, < 5 ms, no ffmpeg |
| `check_all_profiles` | `file_id` | `Vec<CompatSummary>` | feeds the Destination list |
| `build_plan` | `file_id, settings: ExportSettings` | `PlanSummary` | pure Rust; call on every settings change (debounce 120 ms) |
| `render_preview` | `file_id, settings, with_clip: bool` | `()` | result via `preview://ready`; progress via `preview://progress` |
| `enqueue_export` | `file_id, settings` | `Job` | refuses if `plan.needs_preview` |
| `list_jobs` | — | `Vec<Job>` | |
| `cancel_job` | `job_id` | `()` | kills process tree, deletes `.ffpart` |
| `retry_job` | `job_id` | `Job` | new job id, same settings |
| `remove_job` | `job_id` | `()` | only Queued/finished |
| `clear_finished` | — | `()` | |
| `save_report` | `target: ReportTarget, path: String` | `()` | `ReportTarget::File{file_id, profile_id}` (Check action) or `::Job{job_id}`; writes .txt |
| `reveal_in_folder` | `path` | `()` | uses `tauri-plugin-opener` `reveal_item_in_dir` |
| `get_settings` | — | `SettingsState` | returns settings, cpu_threads, cache_bytes, output_free_bytes, tools_source |
| `update_settings` | `patch: SettingsPatch` | `SettingsState` | clamps, validates, saves atomically, applies to JobManager |
| `reset_settings` | — | `SettingsState` | resets to defaults while preserving discovered tools |
| `reset_ffmpeg_dir` | — | `ToolsStatus` | removes ffmpeg_dir_override and returns to bundled tools |
| `open_log_folder` | — | `()` | opens log directory via opener |
| `relaunch` | — | `()` | restarts Tauri process |
| `import_profile` | `path` | `ProfileSummary` | validates against schema |
| `export_profile` | `profile_id, path` | `()` | |
| `set_profile_flags` | `profile_id, enabled: bool, pinned: bool` | `ProfileSummary` | |
| `reset_profiles` | — | `Vec<ProfileSummary>` | removes user overrides |
| `cache_size` / `clear_cache` | — | `u64` / `u64` (freed) | only touches the app cache dir |

## 3. Events (Rust → frontend)

Emit with `app.emit(name, payload)` (`use tauri::Emitter;`). Throttle progress events to ≤ 4/s per item.

| Event | Payload | When |
|---|---|---|
| `file://updated` | `FileEntry` | any change to a file (probe done, scan progress, thumbnail ready, error) |
| `compat://all` | `{ file_id, summaries: Vec<CompatSummary> }` | after probe completes (auto-runs `check_all_profiles`) |
| `preview://progress` | `{ file_id, done: u32, total: u32 }` | per rendered frame |
| `preview://ready` | `PreviewResult` | preview finished |
| `preview://failed` | `{ file_id, error: AppError }` | |
| `job://updated` | `Job` | any job change, progress included |
| `tools://changed` | `ToolsStatus` | after set_ffmpeg_dir / retest |

Frontend: one `useTauriEvents()` hook registers all listeners once at app start and writes into the Zustand store. Components never call `listen` themselves.

## 4. Frontend state (Zustand)

```ts
type Screen = 'check' | 'queue' | 'profiles' | 'settings' | 'about';
interface Store {
  screen: Screen;
  tools: ToolsStatus | null;
  files: Record<string, FileEntry>; fileOrder: string[]; selectedFileId: string | null;
  profiles: ProfileSummary[];
  compatAll: Record<string, CompatSummary[]>;            // by file_id
  compat: Record<string, CompatReport>;                  // key `${fileId}:${profileId}`
  settingsByFile: Record<string, ExportSettings>;        // per-file UI choices
  plan: Record<string, PlanSummary>;                     // by file_id (latest)
  previews: Record<string, PreviewResult>;               // by file_id (latest)
  viewer: { sampleIndex: number; zoom: 'fit' | 'full'; split: number };
  jobs: Record<string, Job>; jobOrder: string[]; selectedJobId: string | null;
  appSettings: AppSettings | null;
  toast: { text: string; action?: { label: string; screen: Screen } } | null;
}
```
- Selecting a destination: set `settingsByFile[id].profile_id`, fetch `check_compat` if not cached, call `build_plan`.
- Preview is "current" only when `previews[id].settings_hash === plan[id].settings_hash`.

## 5. Errors

```rust
pub struct AppError { pub code: ErrorCode, pub message: String, pub detail: Option<String> }
pub enum ErrorCode {
    ToolsMissing, ToolsTooOld, NotAVideo, Unreadable, UnsupportedStream,
    PermissionDenied, DiskFull, PathTooLong, OutputCollision, OutputEqualsInput,
    EncoderFailed, FilterUnavailable, PreviewOutdated, InvalidSettings,
    ProfileInvalid, Cancelled, Timeout, Internal,
}
```
- `message` = one plain English sentence (UI-SPEC §8 table). `detail` = raw stderr tail or OS error.
- Map FFmpeg stderr → code in `ff-core::exec::map_error` with a table test: `No space left on device` → DiskFull; `Permission denied` → PermissionDenied; `Invalid data found when processing input` → NotAVideo/Unreadable; `Unknown encoder` / `Cannot load nvcuda.dll` / `Error while opening encoder` → EncoderFailed; `No such filter` → FilterUnavailable.
- Rust `?` conversions: implement `From<std::io::Error>` (kind → code), `From<serde_json::Error>` → ProfileInvalid/Internal.

## 6. Tauri configuration essentials (Tauri 2)

- Plugins: `tauri-plugin-dialog`, `tauri-plugin-opener`. (No shell plugin needed — we spawn processes ourselves.)
- `src-tauri/capabilities/default.json` permissions: `core:default`, `core:event:default`, `core:webview:default` (drag-drop), `dialog:default`, `opener:default`, `opener:allow-reveal-item-in-dir`, `opener:allow-open-url`.
- Asset protocol for thumbnails/frames/preview clip: Cargo feature `tauri = { features = ["protocol-asset"] }` and in `tauri.conf.json` → `app.security.assetProtocol = { "enable": true, "scope": ["$APPCACHE/**"] }`. Frontend: `convertFileSrc(path)`. Add `asset:` and `http://asset.localhost` to the CSP `img-src` and `media-src`.
- Drag & drop: `getCurrentWebview().onDragDropEvent(e => ...)` with `e.payload.type` in `enter | over | drop | leave`; `drop` has `paths`. Do not set `dragDropEnabled: false`.
- Sidecars (Phase 7): `bundle.externalBin: ["binaries/ffmpeg", "binaries/ffprobe"]` with files named `ffmpeg-x86_64-pc-windows-msvc.exe` / `ffprobe-x86_64-pc-windows-msvc.exe`. At runtime resolve `current_exe().parent()/ffmpeg.exe` first. Verify this path in Phase 1 with a dev build and record the finding in COOKBOOK §1.
- Window: `width 1360, height 860, minWidth 1120, minHeight 720, title "FrameForge"`, `backgroundColor "#0A0B0D"` (no white flash).

> Tauri 2 APIs move. Before using any plugin/API, check its current docs (v2.tauri.app / docs.rs) and match the installed version in `Cargo.lock` / `package-lock.json`. If an API here differs from the installed version, follow the installed version and note it in the phase report.
