# PHASE 6B — Settings that actually work

**Why this phase exists:** Phases 1–7 are reported done, but a code review on 2026-11-23 found that most settings are **saved but never used**, settings are **not loaded on startup**, and exports use `ffmpeg` from PATH instead of the bundled sidecar. This phase fixes that and rebuilds the Settings screen to the approved design.
**Read first:** this file, GEMINI.md, PLAYBOOK, CONTRACTS (AppSettings, ExportSettings, commands), ALGORITHMS A10.6 + A18, UI-SPEC §0 + §7, `docs/design/screens/09-…12-settings-*.png`, `docs/design/reference/Settings.dc.html`.

---

## 0. What the review found (evidence — check each one yourself first)

| # | Severity | Finding | Where |
|---|---|---|---|
| F1 | **P0** | Settings are never loaded at startup. `AppState::new` builds `AppSettings::default()`; `ff_core::settings::load_settings` is never called. Every setting resets on restart. | `src-tauri/src/state.rs` (`default_settings`) |
| F2 | **P0** | `JobManager` is created with `PathBuf::from("ffmpeg")` / `"ffprobe"` and never updated. Exports depend on PATH — on a clean PC with only the bundled sidecar, **exports fail** (probe/preview use the discovered paths, so this hides until export). | `state.rs` (`ffmpeg_path`), `ff-core/src/jobs/mod.rs` (`ffmpeg_path` fields) |
| F3 | P0 | `save_settings` swallows write errors (`let _ = std::fs::write`), writes non-atomically, validates nothing, and doesn't notify other parts of the app. A corrupt `settings.json` is silently replaced by defaults (`unwrap_or_else(default)`), losing everything. | `commands.rs::save_settings`, `ff-core/src/settings.rs::load_settings` |
| F4 | P0 | FFmpeg folder override lives only in memory (`ffmpeg_dir_override`), not in settings. Lost on restart. | `commands.rs::set_ffmpeg_dir` |
| F5 | P1 | `encoder` setting is never copied into exports (store keeps `encoder: auto`; plan treats Auto as CPU). Choosing NVENC in Settings does nothing. | `src/store/index.ts` (`setAppSettings` copies only `output_dir`) |
| F6 | P1 | `thread_limit` is never passed to FFmpeg. | `plan/args.rs` (no `-threads`) |
| F7 | P1 | `replace_existing` is never read; naming always adds `_2`. | `plan/naming.rs` |
| F8 | P1 | `cache_dir` is never used (always `paths.cache_dir`); the asset-protocol scope only covers `$APPCACHE`, so a custom cache would also break thumbnails. | `state.rs`, `tauri.conf.json` |
| F9 | P1 | `cache_limit_gb` has no eviction anywhere. | `media_cache.rs` |
| F10 | P1 | `preview_frames` is shown as a fixed "4 frames" label; preview always picks 4. | `SettingsScreen.tsx`, `preview.rs::select_preview_picks` |
| F11 | P1 | `default_action` is saved but new files still start on Optimize. | `store/index.ts` (`defaultExportSettings.action`) |
| F12 | P1 | Profile enable/pin and `last_profile_id` are in-memory only (`set_profile_flags` doesn't persist). | `commands.rs::set_profile_flags` |
| F13 | P1 | Changing the output folder in Settings doesn't affect the current file's export (store copies `output_dir` only when the export setting is empty). | `store/index.ts` |
| F14 | P2 | Settings UI uses boxed cards per row and saves on every keystroke for number inputs; differs from the design language. | `SettingsScreen.tsx` |

Start the phase by reproducing F1 and F2 (restart test; export with ffmpeg removed from PATH) and paste the result in the report.

## 1. Rules for this phase

- **Rust owns settings.** The frontend displays and sends patches; Rust validates, saves, applies, and broadcasts.
- **Every setting has a visible effect** that a test or a manual step proves. A setting that can't be made to work is removed from the UI and listed under "Masalah tersisa".
- **Exports resolve settings in Rust at plan time.** The frontend never copies app settings into `ExportSettings` (removes F5/F13 class of bugs).

## 2. Contract changes (update CONTRACTS.md in this phase)

```rust
// AppSettings — add, all with #[serde(default)] at struct level so old files still load
pub struct AppSettings {
    // existing fields …
    pub disabled_profiles: Vec<String>,     // profiles the user switched off
    pub settings_version: u32,              // 1
}
// ExportSettings
pub output_dir: Option<String>,             // None = use AppSettings.output_dir (was String)
pub encoder: EncoderChoice,                 // Auto = use AppSettings.encoder
// New
pub struct SettingsPatch { /* every AppSettings field as Option<T> */ }
pub struct SettingsState { pub settings: AppSettings, pub cpu_threads: u16, pub cache_bytes: u64,
                           pub output_free_bytes: Option<u64>, pub restart_needed: bool,
                           pub tools_source: ToolsSource }   // Bundled | Custom | Path
pub enum ToolsSource { Bundled, Custom, Path }
```
Commands (replace `get_settings` / `save_settings`):
| Command | Args | Returns | Notes |
|---|---|---|---|
| `get_settings` | — | `SettingsState` | |
| `update_settings` | `patch: SettingsPatch` | `SettingsState` | validate → apply → save atomically → emit `settings://changed` |
| `reset_settings` | — | `SettingsState` | keeps nothing except `ffmpeg_dir_override` if the bundled one is missing |
| `reset_ffmpeg_dir` | — | `ToolsStatus` | back to bundled/PATH discovery |
| `open_log_folder` | — | `()` | opener plugin |
| `relaunch` | — | `()` | `app.restart()` — used after changing the cache folder |
Event: `settings://changed` → `SettingsState`.

## 3. Steps

### Step 1 — Load, save, migrate (F1, F3)
- `#[serde(default)]` on `AppSettings` (struct-level) so missing/new fields take defaults instead of failing the whole file.
- `load_settings`: missing file → defaults; parse error → rename the bad file to `settings.corrupt-<timestamp>.json`, log a warning, use defaults, and set a flag so the UI shows a toast "Settings were reset because the file was damaged." once.
- After load: fill `output_dir` with `<Videos>/FrameForge` if empty; clamp numbers (`max_concurrent_jobs` 1–3, `thread_limit` 0–cpu, `cache_limit_gb` 1–100, `preview_frames` ∈ {2,4,6}); drop unknown profile ids.
- `save_settings`: write `settings.json.tmp` then `std::fs::rename` over `settings.json` (atomic on the same volume). Return errors as `AppError` (PermissionDenied etc.).
- `AppState::new` loads settings **before** creating the JobManager and before tool discovery.

### Step 2 — FFmpeg paths everywhere (F2, F4)
- Persist the override in `AppSettings.ffmpeg_dir_override`; restore it at startup before discovery.
- `JobManager::set_tool_paths(ffmpeg, ffprobe)` (behind a `RwLock`), called after every discovery (`get_tools_status(refresh)`, `set_ffmpeg_dir`, `reset_ffmpeg_dir`, startup). Remove the `"ffmpeg"` literals.
- `enqueue_export` refuses with `ToolsMissing` when tools aren't ok.
- Tools source: Bundled when the path's parent is `current_exe().parent()`, Custom when it's the override, else Path.

### Step 3 — `update_settings` pipeline
```
update_settings(patch):
  new = current.merge(patch)
  validate(new):
    output_dir: exists or can be created; write+delete a probe file inside; not inside cache dir
    cache_dir: same checks; must not be the output dir or a parent/child of it
    encoder: Named{name} must be a passing smoke-tested encoder, else InvalidSettings
    numbers in range (Step 1)
  apply(old, new):
    max_concurrent_jobs -> jobs.set_max_concurrent
    encoder/thread_limit -> nothing to push (read at plan time) but invalidate cached plans
    cache_limit_gb -> run eviction now (Step 6)
    cache_dir changed -> restart_needed = true (applied on next launch)
    disabled/pinned profiles -> profile registry flags + clear compat cache + re-emit compat://all for loaded files
  save atomically; emit settings://changed; return SettingsState
```
`set_profile_flags` becomes a thin wrapper that calls `update_settings` with the new `pinned_profiles` / `disabled_profiles` lists (F12). Selecting a destination in Check calls `update_settings({ last_profile_id })` (debounced).

### Step 4 — Settings flow into exports (F5, F6, F7, F11, F13)
- `plan::build` reads `&AppSettings` (pass it in): `output_dir = settings.output_dir` when `ExportSettings.output_dir` is None; `encoder = settings.encoder` when `ExportSettings.encoder` is Auto, and Auto in AppSettings = CPU (libx264); if the chosen HW encoder no longer passes, fall back to CPU and add the plan warning "{encoder} isn't available, using the CPU."
- `-threads {n}` in every encode pass when `thread_limit > 0` (and `x264-params threads={n}` is NOT needed; `-threads` is enough for libx264). Preview and quality scans also get `-threads` when set.
- Naming (ALGORITHMS A10.6) gets `replace_existing`: when true and the final path exists, keep the name (still never equal to the source, never a file reserved by another queued job) and set `PlanSummary.replaces_existing = Some(path)`. Export then asks once: modal "Replace {name}?" — "Replace" / "Keep both". The job writes `.ffpart` and renames over the old file only after validation passes.
- Frontend: remove every copy of app settings into `exportSettings` (`setAppSettings` must not touch `exportSettings`). New files start with `action = appSettings.default_action` (Enhance still needs a preview). The output-folder line in ExportActions shows the resolved folder from `PlanSummary.output_path`.

### Step 5 — Preview frames (F10)
`select_preview_picks(samples, findings, count)` with count ∈ {2,4,6} (6 = all samples). `render_preview` reads `settings.preview_frames`. Settings hash must include `preview_frames` so a changed count invalidates the old preview.

### Step 6 — Cache folder and limit (F8, F9)
- Effective cache dir = `settings.cache_dir` (if valid) else app cache. Resolve once at startup; changing it sets `restart_needed` and the UI shows "Restart to use the new folder" + **Restart now** (`relaunch`).
- At startup, when the cache dir isn't under `$APPCACHE`, allow it for the asset protocol: `app.asset_protocol_scope().allow_directory(&dir, true)`.
- Eviction per ALGORITHMS A18 (`media_cache::evict(dir, limit_bytes)`): run at startup, after each preview, after each quality scan, and when the limit changes. Never delete outside the cache dir, never delete files of a job that's running.
- `cache_size` returns the size of the effective dir; `clear_cache` refuses while a preview is rendering (message "Wait for the preview to finish.").

### Step 7 — Settings screen to the approved design (F14)
Build exactly from `docs/design/screens/09–12` and `reference/Settings.dc.html`:
- Sub-nav column 220–240: label "Settings", four items (title + sub-line), active = `--raised` bg + 1 px ivory left bar; bottom: "Open log folder", "Reset all settings…" (confirm modal).
- Content max-width 720: kicker + Inter Tight 26 title + right status "All changes saved" / "Saving…" / "Couldn't save — {reason}" (dot pass/muted/action).
- **Rows, not cards:** grid `1fr auto`, padding 18/0, hairline bottom; label 13/500, helper 12 muted; control right. No bordered boxes.
- Controls: segmented (Theme, Exports at the same time 1/2/3, Cache limit 1/2/5/10 GB, Default action, Preview frames 2/4/6), stepper for CPU threads ("Auto" or "N of {cpu}"), switch (36×20) for Replace existing, path rows (mono path + "Open" text button + "Change…" outline), encoder radio list (name · sub · status Passed test / Failed test / Not available / Default; disabled rows can't be selected), cache usage bar + "Clear cache…".
- Tools page: FFmpeg version + source (bundled/custom/PATH) + paths, "Re-scan", "Use another FFmpeg…", "Use bundled FFmpeg" (only when source ≠ bundled and a bundled one exists), build feature chips, quality-check filter list with dots, "Hardware encoders · last tested …" + "Test again".
- Enhancement page shows "AI upscaling · Not available" as text (no control).
- Number/text inputs commit on blur or Enter; segmented/switch/radio commit immediately. Every commit = one `update_settings` call; the store takes the returned `SettingsState` (no optimistic divergence).
- Copy: add all strings to `src/strings.ts` (`S.settings.*`) exactly as in the reference.

### Step 8 — Startup wiring in the frontend
`App.tsx`: `get_settings` before first render of Check (show nothing but the dark background until it arrives — max one frame); listen to `settings://changed`; apply theme from it; show the one-time "settings were reset" toast if flagged.

## 4. Tests to write

| Test | Checks |
|---|---|
| `settings_load_missing_fields_defaults` | old JSON without new fields loads, keeps existing values |
| `settings_corrupt_file_backed_up` | garbage JSON → backup file exists, defaults returned, flag set |
| `settings_atomic_save` | `.tmp` not left behind; content round-trips |
| `settings_clamp_values` | out-of-range numbers clamped; unknown profile ids dropped |
| `update_settings_validates_output_dir` | non-writable / inside cache → InvalidSettings |
| `update_settings_rejects_failed_encoder` | Named encoder without Passed smoke test → error |
| `jobs_use_discovered_tool_paths` | JobManager paths change after `set_tool_paths`; no `"ffmpeg"` literal left (`git grep -n "PathBuf::from(\"ffmpeg\")"` empty) |
| `plan_uses_app_output_dir_when_none` / `plan_uses_app_encoder_when_auto` | Step 4 |
| `plan_threads_flag` | `-threads 6` present when limit 6, absent when 0 |
| `naming_replace_existing` | keeps name when on; still refuses source path and queued names |
| `preview_picks_count_2_4_6` | Step 5 |
| `settings_hash_includes_preview_frames` | |
| `cache_evict_oldest_first`, `cache_evict_never_outside_dir` | A18 |
| `profile_flags_persist` | pin/disable survive a reload of settings + registry |
| vitest `settingsStore.test.ts` | store uses the returned SettingsState; `setAppSettings` no longer mutates exportSettings |
| integration (ignored) `export_with_bundled_only` | PATH without ffmpeg (set `PATH` for the test process to a temp dir) + tools pointing at testdata copy of ffmpeg → export Verified |

## 5. Bos manual check (each must survive a restart)

1. Change theme to Light, close the app, open it → still Light.
2. Change output folder → export a file → it lands in the new folder; restart → folder kept.
3. Turn on "Replace existing exports", export the same file twice → second time asks "Replace … ?", no `_2` file.
4. Choose NVENC (if it passed) → export → Queue report says the encoder was NVENC. Set CPU threads to 4 → Task Manager shows ffmpeg using less CPU.
5. Preview frames 6 → preview shows 6 dots in the sample strip.
6. Default action Enhance → add a new video → Enhance is pre-selected.
7. Unpin TikTok in Profiles → restart → still unpinned.
8. Rename/remove ffmpeg from PATH (keep the bundled one) → export still works.
9. Change cache folder → "Restart now" → thumbnails still show; Cache limit 1 GB → usage stays under it.
10. Screens match `docs/design/screens/09–12`.

## 6. If it breaks

| Symptom | Fix |
|---|---|
| Settings reset after every restart | `load_settings` not called in `AppState::new`, or the file is written to a different dir than it's read from |
| Thumbnails blank after moving cache | asset scope not extended (`allow_directory`) |
| HW encoder chosen but report says CPU | plan didn't resolve `EncoderChoice::Auto` from AppSettings, or smoke test result not loaded at startup |
| Save works but other screens don't update | missing `settings://changed` listener in `useTauriEvents` |
| `rename` fails on Windows | the target is open in another process — retry 3× with 50 ms delay, then return the error |

## Done when
F1–F14 each have a fix + test or are explicitly listed as not done with the reason; all tests green; manual checks 1–10 possible; CONTRACTS.md and UI-SPEC §7 updated; self-review ticked; report written (Indonesian), stop.
