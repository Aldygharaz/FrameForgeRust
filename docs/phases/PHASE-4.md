# PHASE 4 — Standard optimization & export

**Goal:** produce verified, platform-ready files with real progress, safe cancel, and an honest report.
**Read first:** PLAN Phase 4, PRD §8, §11–§14, CONTRACTS §1 (export settings, plan, jobs, report), §2 (`build_plan`, `enqueue_export`, job commands, `save_report`, `reveal_in_folder`), §3 (`job://updated`), ALGORITHMS A10–A14, A16, A17, COOKBOOK §5, §7–§11, UI-SPEC §4.2–§4.7, §6.

UI scope: Action segment (Check / Optimize; Enhance hidden), Canvas tiles + Fit/Crop/Blur + Custom, Advanced disclosure, "What will happen", Export + `Ctrl Enter`, toast, Check → "Save report", the whole Queue screen (rows, report panel, failure panel), rail gold dot.

---

## Step 1 — Plan builder (ff-core/src/plan/) — pure, no I/O

```rust
pub struct BuiltPlan {
    pub summary: PlanSummary,       // what the UI shows
    pub passes: Vec<Vec<String>>,   // ffmpeg argument lists (1 or 2 passes), output = "<final>.ffpart"
    pub expected: Expected,         // what the validator must find (A17)
}
pub fn build(file: &FileEntry, media: &MediaInfo, profile: &ProfileFile, s: &ExportSettings,
             tools: &ToolsStatus, ctx: &PlanCtx /* existing paths, queued names, preview hash */) -> Result<BuiltPlan, AppError>
```
Order inside `build`: target size (A10.1) → copy/encode per stream (A10.2/A10.3) → mode (A10.4) → filter chain (A11) → encoder args (COOKBOOK §9/§10, profile `encoder_hints`, quality table below) → name (A10.6) → bullets (A10.5) → estimate (A12) → settings hash (A10.7) → `needs_preview = enhance.is_some() && preview_hash != settings_hash`.

Quality table (CPU / libx264): Balanced = CRF 20 preset medium · High = CRF 17 preset slow · Small = CRF 24 preset medium. Max-rate cap = profile high-end bitrate × 1.5, bufsize = 2 × maxrate, none when the profile has no bitrate.
HW mapping (tune in this phase, record final values in COOKBOOK §9): NVENC `-cq` 21/18/25, AMF `-qvbr_quality_level` 26/22/30, QSV `-global_quality` 22/19/26.

`build_plan` command: called by the UI on every settings change (debounced 120 ms). Must stay < 10 ms.

## Step 2 — Streaming runner (ff-core/src/exec/run.rs)

```rust
#[derive(Clone, Copy)]
pub struct ProgressTick { pub out_time_s: f64, pub speed: Option<f32>, pub ended: bool }

pub async fn run_streaming(
    ffmpeg: &Path,
    args: &[String],
    cancel: tokio_util::sync::CancellationToken,
    mut on_tick: impl FnMut(ProgressTick) + Send,
) -> Result<(), RunError /* Cancelled | Failed{ code, stderr_tail } */> {
    let mut child = crate::exec::command(ffmpeg).args(args).spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    // stderr -> ring buffer of the last 50 lines (read on its own task so the pipe never fills)
    let tail = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::with_capacity(50)));
    let tail_w = tail.clone();
    let err_task = tokio::spawn(async move {
        let mut lines = tokio::io::BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            let mut t = tail_w.lock().unwrap();
            if t.len() == 50 { t.pop_front(); }
            t.push_back(l);
        }
    });

    // stdout -> `-progress pipe:1` key=value blocks (COOKBOOK §11, ALGORITHMS A13)
    let mut lines = tokio::io::BufReader::new(stdout).lines();
    let mut cur = ProgressTick { out_time_s: 0.0, speed: None, ended: false };
    loop {
        tokio::select! {
            _ = cancel.cancelled() => { let _ = child.kill().await; let _ = err_task.await; return Err(RunError::Cancelled); }
            line = lines.next_line() => match line {
                Ok(Some(l)) => {
                    if let Some(v) = l.strip_prefix("out_time_us=") { if let Ok(us) = v.trim().parse::<i64>() { if us >= 0 { cur.out_time_s = us as f64 / 1e6; } } }
                    else if let Some(v) = l.strip_prefix("speed=") { cur.speed = v.trim().trim_end_matches('x').parse().ok(); }
                    else if let Some(v) = l.strip_prefix("progress=") { cur.ended = v.trim() == "end"; on_tick(ProgressTick { ..cur }); }
                }
                _ => break, // stdout closed
            }
        }
    }
    let status = child.wait().await?;
    let _ = err_task.await;
    if status.success() { Ok(()) } else { Err(RunError::failed(tail)) /* map via ALGORITHMS A14 */ }
}
```
(Uses `tokio::io::AsyncBufReadExt` for `.lines()`. `tokio-util` for `CancellationToken`.)

## Step 3 — Job manager (ff-core/src/jobs/)

```
JobManager { jobs: RwLock<IndexMap<id, Job>>, tx: mpsc::Sender<id> (bounded 256),
             sem: Arc<Semaphore>(max_concurrent), cancels: Mutex<HashMap<id, CancellationToken>>, emit: Arc<dyn Fn(&Job)> }

enqueue(file, settings): plan = build(...); if plan.needs_preview -> Err(PreviewOutdated)
                         job = Queued; reserve output name; insert; emit; tx.send(id)
worker loop (one tokio task): recv id -> acquire permit (owned) -> tokio::spawn(run_job(id, permit))

run_job:
  set Preparing; create cache/jobs/{id}/ ; (2-pass log dir)
  set Encoding; for each pass: run_streaming(..., on_tick -> update progress/speed/eta (A13), emit throttled 250 ms)
     on EncoderFailed with a HW encoder and no fallback yet -> record note, rebuild args with CPU, restart (A16)
  set Validating; report = validate(...) (A17)
  if hard fail -> Failed (keep .ffpart? NO: delete .ffpart, keep nothing) ; else rename .ffpart -> final (tokio::fs::rename)
  Done / DoneWithWarnings ; cleanup cache/jobs/{id}/ ; emit
  on Cancelled -> delete .ffpart, cleanup, state Cancelled, emit
  on other error -> delete .ffpart, cleanup, Failed with AppError (message from UI-SPEC §8 table), emit
cancel(id): Queued -> Cancelled directly; running -> token.cancel()
retry(id): new Job from same file+settings (rebuild plan; output name may get a suffix)
```
All transitions go through one `transition(job, to)` fn that enforces ALGORITHMS A16 (illegal → `debug_assert!` + log).

## Step 4 — Validator (ff-core/src/validate.rs)

Re-probe the `.ffpart` (it's a valid MP4 because we pass `-f mp4`), compare to `expected` per ALGORITHMS A17, build `ValidationCheck` rows with the human labels from UI-SPEC §6.3 and the `CompareRow`s (before = source media, after = output media). Notes: resize upscaling → "Scaled {a} → {b} with a resize. The size now fits {platform}, but no real detail was added."; HW→CPU fallback → "The {encoder} encoder failed, so this export used the CPU."

## Step 5 — Hardware encoders (ff-core/src/hw.rs)

`retest_encoders`: for each HW encoder listed in `tools.encoders`, run COOKBOOK §8 (timeout 20 s) → `SmokeTest::Passed/Failed{reason}`. Run once in the background after startup (not blocking the UI); cache per FFmpeg version in settings. `EncoderChoice::Auto` = CPU. Settings › Performance lists encoders with ✓/✕ and "Re-test".

## Step 6 — Commands

`build_plan`, `enqueue_export`, `list_jobs`, `cancel_job`, `retry_job`, `remove_job`, `clear_finished`, `save_report`, `reveal_in_folder`, `retest_encoders` (CONTRACTS §2). `save_report` writes a plain-text report (sections: Source, Destination, Plan, Validation, Notes, Output) — for `ReportTarget::File` (Check action) it writes specs + compat checks.

## Step 7 — UI

- `ActionSegment` (Check / Optimize; Enhance arrives in Phase 5 — don't render the third segment yet; use a 2-segment control so nothing is dead).
- `CanvasTiles` with glyphs (source-orientation glyph for "Orig."), Fit/Crop/Blur segmented (30 px) when the shape differs, crop % warning from `plan.warnings`, Custom W/H inputs with validation.
- Advanced disclosure (text button "Advanced"): codec (H.264 / HEVC / AV1 — only those whose encoder exists and the profile allows), quality mode, "Constant frame rate", "Deinterlace" (Auto/On/Off), audio (Auto / Copy / AAC + kbps).
- `PlanBox`: bullets, estimate, output name — straight from `PlanSummary`.
- `ExportActions`: Export (+ `Ctrl Enter`), footer "Saved to … · your original is never touched" (click folder → directory picker → `save_settings`). Check action → "Save report" (save dialog `.txt`).
- Toast "Added to queue · View".
- Queue screen per UI-SPEC §6 — rows by state, selection, report panel, failure panel (headline from the error table), `<details>` FFmpeg output, Retry / Change folder / Show in folder (`reveal_in_folder`), Clear finished. Gold dot in the rail while anything is Preparing/Encoding/Validating.

## Tests to write

| Test | Checks |
|---|---|
| `a10_target_*` | keep/no-upscale, ratio from profile dims, custom |
| `a10_copy_decision_*` | all A10.2 branches (sar, interlaced, cfr, codec not allowed, pix_fmt) |
| `a10_bullets_*` | remux / encode / canvas / nothing-to-change texts |
| `a10_name_sanitize`, `a10_name_collision`, `a10_refuse_output_equals_input` | A10.6 |
| `a10_settings_hash_stable` | same settings → same hash; output_dir change → same hash |
| `a11_order_fixed`, `a11_off_is_empty` | A11 |
| `plan_args_snapshot_*` | exact arg vectors for: remux faststart, 9:16→16:9 fit/crop/blur, SD→HD color, VFR→CFR, deinterlace, audio copy vs AAC, 2-pass target size |
| `a13_parse_block`, `a13_eta_after_3s` | progress parser |
| `a14_map_error_table` | stderr samples → codes |
| `a16_transitions` | legal/illegal |
| `a17_validate_*` | hard vs soft mismatches |
| `export_integration_*` (ignored) | PLAN Phase 4 list: remux, fit/crop/blur dims + no stretch, rotated re-encode (no rotation flag), video-only, mono stays mono, interlaced → progressive, cancel at ~20 % (no `.ffpart`, no ffmpeg process), validator catches wrong resolution, **SHA-256 of every input unchanged** |

## Bos manual check
1. Export one of Bos's own videos to TikTok (likely remux) and to YouTube with 16:9 + Blur → open both in a player.
2. Cancel a long export mid-way → row says Cancelled, no partial file in the output folder.
3. Queue report shows in → out and all checks; "Show in folder" highlights the file.
4. Fill a nearly-full USB stick as output (optional) → Failed panel says the drive ran out of space with real numbers.
5. Compare with `docs/design/screens/01-…`, `07-queue-report.png`, `08-queue-failed.png`.

## If it breaks

| Symptom | Fix |
|---|---|
| Progress stuck at 0 % | missing `-progress pipe:1 -nostats`, or reading stderr instead of stdout |
| App hangs on long exports | stderr pipe not drained (must be read on its own task) |
| Output is stretched | missing `force_original_aspect_ratio`/`pad`/`setsar=1` — use COOKBOOK §5 strings verbatim |
| Odd-size encode error (`width not divisible by 2`) | add `force_divisible_by=2` / round to even |
| Rotated output plays sideways | stream copy kept rotation, or re-encode with `-noautorotate` by mistake |
| `.ffpart` left after cancel | delete in every exit path (use a guard struct with `Drop`) |
| Validation fails on duration by a few ms | use tolerance max(0.5 s, 1 %) |

## Done when
All tests pass (incl. ignored integration tests), manual checks possible, HW table values recorded in COOKBOOK, self-review ticked, report written, stop.
