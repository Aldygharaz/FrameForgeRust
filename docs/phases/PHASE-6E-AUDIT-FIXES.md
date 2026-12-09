# PHASE 6E — Full audit fixes (crash, export runner, cache, build)

> Full audit by Claude, 2026-12-08, on the code as of Phase 6D.
> Method: built and ran everything on a separate Linux machine with FFmpeg 6.1 and Bos's real
> `app/testdata/` (26 videos): `cargo test` (all), `cargo clippy --workspace` incl. the Tauri crate,
> `npm ci` + `npm run build` + `vitest`, then read every Rust file in `ff-core` and `src-tauri`, and the
> main React files. Bugs marked **REPRODUCED** fail a real test in `crates/ff-core/tests/audit_repro.rs`
> (added with this file). The others are confirmed by reading the code (file and line given).

Read first: `GEMINI.md` → this file → `crates/ff-core/tests/audit_repro.rs`.

## What is already good (don't touch)

- 178/178 unit tests and **9/9 integration tests pass with real media**, including probe of all 26 test
  files and the 720p → HD 1080×1920 export.
- `cargo clippy --workspace -- -D warnings` is clean (core + Tauri crate), `cargo fmt --check` is clean.
- Frontend: `tsc` clean, 21/21 vitest, JS 108 KB gz (budget 250), token guard works.
- CSP, capabilities, Job Object kill-on-close and `.ffpart` + validate-then-rename are all correct in design.

---

## P0 — app crash

### E1 (P0) Long file name with emoji / non-Latin letters crashes the whole app — REPRODUCED

`plan/naming.rs:56` cuts the name with `&base[..max_base_len]`. That slices **bytes**. If the cut lands inside
an emoji or any non-ASCII letter, Rust panics. Release builds use `panic = "abort"` (Cargo.toml), so the
whole app closes. `resolve_output_path` runs on every plan build, i.e. as soon as Bos clicks the video.
Typical trigger: a downloaded TikTok whose title has emoji, saved in a normal Videos folder.

Fix: cut on a char boundary.
```rust
let mut cut = max_base_len.min(base.len());
while cut > 0 && !base.is_char_boundary(cut) { cut -= 1; }
let base_truncated = if base.len() > max_base_len && max_base_len > 10 { &base[..cut] } else { &base };
```
Also trim a trailing `_`/space after the cut. Test: `bug_long_unicode_name_panics` must pass.

---

## P1 — features that don't work

### E2 (P1) Export with an imported profile always fails "Profile not found" — REPRODUCED

`jobs/mod.rs:513` inside `run_job`: `let reg = ProfileRegistry::new();` creates a **new registry with built-in
profiles only**. Every profile Bos imports (Profiles → Import) passes the plan, gets queued, then fails.

### E3 (P1) GPU encoder is never used in the real export — REPRODUCED

`run_job` (`jobs/mod.rs:483–500`) and `enqueue_with_preview` (`jobs/mod.rs:313–331`) build a fake
`ToolsStatus` with `encoders: Vec::new()`. `build_plan` (`plan/mod.rs:170–178`) then says
"h264_nvenc isn't available, using the CPU" and switches to libx264. The UI plan (which uses the real tool list)
promises NVENC, the job silently uses CPU.

**One fix for E2 + E3 + E6:** do not rebuild the plan inside `run_job`.
1. In `enqueue_with_preview`, build the plan with the **real** `ToolsStatus` (pass it in from the command,
   like `commands::build_plan` does) and the real registry that the command already holds.
2. Store the full `BuiltPlan` (passes + expected + output paths) next to the job:
   `plans: Arc<Mutex<HashMap<String, BuiltPlan>>>` in `JobManager`.
3. `run_job` takes that stored plan. It only probes the source for validation. No `ProfileRegistry::new()`,
   no second `build_plan`.
4. `retry_job` builds a fresh plan the same way as enqueue.

### E4 (P1) GPU test results are forgotten at every launch

`tools.rs:169` sets every hardware encoder to `SmokeTest::NotRun` and nothing runs the test automatically.
After a restart the saved GPU choice is "Untested" again and falls back to CPU.
Fix: after `discover()` at startup, run `retest_encoders` **in the background** (don't block the first screen),
then emit `tools://changed`. Optional: cache the result in settings keyed by the ffmpeg path + version, and
re-test only when that changes.

### E5 (P1) "Clear cache…" refuses forever after the first preview

`commands.rs:1370` inserts into `preview_cancellations`, but nothing ever removes it. `clear_cache`
(`commands.rs:1003`) refuses while the map is not empty → after one preview, Clear cache always says
"Wait for the preview to finish." until the app restarts.
Fix: at the end of the spawned preview task (every branch: ok, error, cancelled, join error) remove the entry,
**only if it is still the same Arc** (`Arc::ptr_eq`), so a newer preview for the same file isn't removed.

### E6 (P1) Replace existing ON + the same video queued twice → second export fails and leaves junk — REPRODUCED

Job B is planned as `name_2.mp4`, but `run_job` rebuilds the plan with an empty reserved list, so B's ffmpeg writes
`name.mp4.ffpart` (A's name) while B validates `name_2.mp4.ffpart` → "Output file was not created.", and a stray
`name.mp4.ffpart` stays in Bos's output folder. Fixed by the "one fix" under E3 (use the stored plan).
Also in `run_job` success branch (`jobs/mod.rs:702`): when `replace_existing` is OFF and `final_output` already
exists, do **not** delete it — fail with a clear error instead.

### E7 (P1) Same file name = same cache → wrong frames shown

Samples and previews are cached under the file **stem**: `commands.rs:1178` (`source_hash = file.stem`),
`commands.rs:1377`, `quality/sample.rs:50` reuses `samples/<stem>/<i>.png` if it exists. Two different videos named
`video.mp4`, `final.mp4`, `download.mp4` (very common) show **the first video's frames** in the sample strip and
before/after — even weeks later, because the cache is on disk.
Fix: use `media_cache::generate_cache_hash(path, size, mtime)` (already exists) as `source_hash` everywhere
(scan, preview, full-res sample). Also put the real mtime into `compute_settings_hash` (`plan/mod.rs:271` uses `0`).

### E8 (P1) Custom cache folder is only half applied

Thumbnails (`commands.rs:1076`), samples (`commands.rs:1177`), previews (`commands.rs:1378`) and full-res samples
(`commands.rs:1519`) always use `state.paths.cache_dir` (the default). Size, eviction and Clear cache use the custom
folder. Result: with a custom folder, previews still fill the default drive and are never evicted.
Fix: add `AppState::effective_cache_dir()` = the folder chosen at startup (`initial_cache_dir`) and use it in all
four places.
Safety in the same change: when the user picks a custom cache folder, store `<picked>\FrameForge Cache` (create it)
instead of the picked folder itself, so Clear cache can never delete a user folder that happens to be named
`jobs`, `previews`, `samples`, `thumbs` or `posters`.

### E9 (P1) Clean checkout can't build: `vitest` missing from package.json — REPRODUCED

`npm ci` installs no vitest, so `tsc` fails on the 5 test files → `npm run build` and `npm run tauri build` fail on
any fresh PC. Fix: `npm i -D vitest` (commit package.json + package-lock.json), and exclude `**/*.test.ts` from the
app `tsconfig` build (or add `"types": ["vitest/globals"]` only for tests).

---

## P2 — wrong but not blocking

### E10 Output file name keeps the source extension — REPRODUCED
`plan/mod.rs:203` passes `&file.name` (e.g. `clip.mp4`) to `resolve_output_path(stem, …)` →
`clip.mp4_tiktok-vertical_1080x1920.mp4`. Pass `&file.stem`. Update tests that expect the old name.

### E11 Clear cache can break a running "target size" export
`clear_cache_dir` deletes `jobs/`, which holds the 2-pass log of a running export (`plan/args.rs:395`).
Fix: refuse Clear cache while any job is Preparing/Encoding/Validating, or never delete `jobs/<id>` of active jobs.

### E12 Reset all settings doesn't reset pinned/hidden profiles until restart
`reset_settings` (`commands.rs:~956`) clears the lists in settings but doesn't apply them to the registry.
Apply flags like `update_settings` does, and emit an event so the Profiles screen reloads.

### E13 Settings can lose a change on fast clicks
`update_settings` reads `current`, works, then writes. Two quick clicks both start from the same `current`.
Hold `state.settings.write()` for the whole read-merge-validate-save-write sequence.

### E14 Performance
1. `build_settings_state` walks the whole cache folder **on every Settings click and every get_settings**, on the
   async thread, and `set_profile_flags` does it while holding the profiles write lock. Move
   `compute_directory_size` to `spawn_blocking`, and cache the number (refresh after preview/clear/evict).
2. `App.tsx:8`, `Shell.tsx:14`, `Rail.tsx:7`, `useTauriEvents.ts:29` use `useStore()` with no selector →
   the whole app re-renders on every store change (job progress = 4×/s per job). Use selectors,
   e.g. `const screen = useStore(s => s.screen)`, or `useShallow`.
3. Startup: `App.tsx` and `useTauriEvents` both call `getToolsStatus` and `getSettings`. Call once.
   In `tools::discover`, run `-version` (ffmpeg, ffprobe), `-filters`, `-encoders` concurrently (`tokio::join!`).
4. Startup `evict` (`state.rs`) walks the cache synchronously before the window shows. Run it in the background.
5. Fonts: only import the Latin subset (`@fontsource-variable/inter/wght.css` with latin only or
   `inter/latin-wght.css`), the app is English only. Saves ~500 KB in `dist`.

### E15 Logs and crash file
`tracing_appender::rolling::daily` never deletes old logs → keep the last 7 (`RollingFileAppender::builder().max_log_files(7)`).
`main.rs` panic hook also writes `crash.log` into the current working directory. Remove that line, keep the
LOCALAPPDATA one.

### E16 Small hardening (do if time allows)
- `jobs/mod.rs:208–221`: the dispatcher waits with `notify.notified()` after checking the counter. Tokio documents
  this pattern can miss a wake-up. I could **not** trigger it (45 000 jobs in stress runs), but make it safe:
  create `let n = notify.notified(); tokio::pin!(n); n.as_mut().enable();` before re-checking, or replace the
  counter with a `tokio::sync::Semaphore`.
- `exec.rs spawn_child_sync`: with a cancel flag it polls `try_wait` without reading stdout/stderr. If FFmpeg writes
  more than the pipe buffer it blocks forever. Today only previews (`-v error`) use that path, so it doesn't happen,
  but read both pipes in threads like `wait_with_output` does.
- `run_job` never removes its entry from `cancels` → remove it at every exit.
- Backend: reject `Canvas::Custom` with odd or out-of-range sizes (UI already checks).
- Thumbnail/poster: write to `*.tmp` then rename, so a killed FFmpeg can't leave a broken cached jpg.

---

## Acceptance (report each)

1. `cargo test -p ff-core --test audit_repro -- --include-ignored --test-threads=1` → **5/5 pass**
   (they fail before the fix: 4 fail today).
2. `cargo test --workspace` and `cargo test -p ff-core -- --ignored` → all pass.
3. `cargo clippy --workspace -- -D warnings`, `cargo fmt --all -- --check` clean.
4. On a **fresh clone**: `cd app; npm ci; npm run build; npm test` all pass.
5. Manual in `npm run tauri dev`:
   - Rename a test video to 150+ characters with emoji, add it → no crash, output name is cut cleanly.
   - Import a profile (copy of TikTok with new id), export with it → Verified.
   - Settings → Tools → Test again → if NVENC passes, choose it, export → Queue detail shows `h264_nvenc`.
     Restart the app → GPU still tested (background) and still used.
   - Preview any file, then Settings → Clear cache → works.
   - Two different videos both named `video.mp4` in two folders → each shows its own frames.
   - Replace existing ON, export the same video twice → both Verified, no `.ffpart` left.
   - Output name is `clip_tiktok-vertical_1080x1920.mp4` (no `.mp4_` in the middle).
6. Rebuild the installer, report size and SHA256.
7. Update `docs/PROGRESS.md`: row `6E | Full audit fixes | ✅ SELESAI`, log in Indonesian listing E1–E16.

## Do not

- Don't change the UI design, copy, profiles, or the HD/enhance filter chains.
- Don't weaken or delete any test in `audit_repro.rs`. If a test needs a small API change, keep its meaning.
