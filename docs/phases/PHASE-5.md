# PHASE 5 — Visual quality & enhancement

**Goal:** real quality findings from sampled frames, conservative optional enhancement, mandatory before/after preview, validated enhanced exports. AI stays hidden.
**Read first:** PLAN Phase 5, PRD §6, §9, CONTRACTS §1 (quality, enhance, preview), §2 (`start_quality_scan`, `render_preview`), §3 (`preview://*`), ALGORITHMS A11, A12, A15, COOKBOOK §4, §6, §12, UI-SPEC §3.1 (zoom), §3.2 (all), §3.6 (visual rows), §4.2 (Enhance), §4.4, §4.6 (Preview states).

---

## Step 1 — Sampling and frames (ff-core/src/quality/sample.rs)

```
duration D (unknown -> analyze first 30 s only, sampled_only = true)
if D < 20 s: one segment = whole file (N = 1 analysis, but still extract up to 6 frames evenly)
else: start = 0.03·D, end = 0.97·D, 6 points evenly: t_i = start + (i + 0.5)·(end - start)/6
frame for viewer: ffmpeg -ss t_i -i IN -frames:v 1 -vf "scale=<long side ≤ 1080, even>" -y cache/samples/{hash}/{i}.png
full-res frame only on demand when the user switches to 100 % (cache/samples/{hash}/{i}_full.png)
```

## Step 2 — Detectors (ff-core/src/quality/scan.rs)

- Per segment run COOKBOOK §4.1 (drop filters missing from this build → `unavailable`).
- Parse **stdout** metadata lines (`lavfi.signalstats.YAVG=73.2`, `lavfi.blur=…`, `lavfi.block=…`, `lavfi.cropdetect.w=…`) into per-frame maps → per-segment means.
- Parse **stderr** summaries (`Multi frame detection: TFF: 3 BFF: 0 Progressive: 45 Undetermined: 2`, `blur mean:`, `block mean:`).
- Black/freeze per COOKBOOK §4.2 (whole file ≤ 10 min, else segments → `sampled_only`).
- Bits-per-pixel heuristic from media (COOKBOOK §4.3).
- Build findings per ALGORITHMS A15. Starting thresholds live in `quality/thresholds.rs` as named constants with a doc comment saying which test files they were tuned on.
- Progress: `FileState::Scanning{done,total}` emitted after each segment. Concurrency: max 2 files scanning; pause new scans while any export is Encoding (PRD §19).
- Auto-start after probe (Phase 2 `probe_task`). `start_quality_scan` re-runs on demand.
- When interlacing is detected, upgrade `VideoInfo.scan` (ALGORITHMS A8) and re-run compat for that file (emit `compat://all`).

## Step 3 — Calibrate on test media

Run the scan on `noisy`, `blocky`, `soft`, `black_segment`, `freeze_segment`, `letterbox`, `interlaced_1080i` and the clean `h264_1080p30_169`. Target: each degraded file flags its own indicator; the clean file flags **nothing**. Adjust thresholds; write a table of measured means per file into `docs/TESTING.md` (real numbers). If one indicator can't separate clean from degraded reliably, mark it unavailable rather than shipping a noisy detector.

## Step 4 — Enhancement chain (ff-core/src/enhance/)

- Presets → steps (PRD §9): CleanUp = deblock (only if a blocking finding exists) + hqdn3d Low + cas Low; Denoise = hqdn3d/nlmeans by strength; Sharpen = cas by strength; Resize = lanczos only; Custom = user toggles.
- Strength strings from COOKBOOK §6; one function `enhance_filters(settings, findings) -> Vec<String>` used by the plan's chain assembly (ALGORITHMS A11).
- `UpscalerBackend` trait + `NoneBackend { available: false }`. The UI never lists "AI Upscale" while only `NoneBackend` exists.

## Step 5 — Preview (ff-core/src/preview.rs + `render_preview`)

```
render_preview(file_id, settings, with_clip):
  plan = build(...)                     // same builder as export
  picks = 4 sample indexes: those with findings first, then spread (e.g. 0, 1, 3, 5)
  for each pick (emit preview://progress after each):
     original  = COOKBOOK §12 with CANVAS_ONLY chain   -> previews/{hash}/{settings_hash}/p{i}_a.png
     processed = COOKBOOK §12 with FULL chain           -> p{i}_b.png   (temporal filters: seek 1 s earlier + select)
  if with_clip: 3-s side-by-side clip (COOKBOOK §12) and a 3-s processed-only encode with the real export settings -> estimate (A12)
  emit preview://ready PreviewResult{settings_hash, frames, clip_path, estimate}
cancellation: a newer render_preview for the same file cancels the older one
```

## Step 6 — UI

- Action segment gets **Enhance** (3 segments now). Clean up control with Low/Medium/High; "Advanced" disclosure with per-step toggles.
- Viewer: sample strip (6 thumbs from `quality.samples`), keyboard `[` `]`; Fit / 100 % toggle (`F`) with drag-to-pan at 100 % (loads `_full.png` lazily); compare split when `previews[id].settings_hash === plan[id].settings_hash` (handle drag + arrow keys + the "Compare" range input); labels Original / Result.
- Preview button states: "Preview" → "Rendering preview… 2 of 4" (disabled) → "Preview again". Export disabled + warning line while Enhance has no current preview.
- Summary tab: visual finding rows (hollow dot, "Seen in N of 6 samples" jumps the viewer to the first flagged sample, confidence), "Visual check, not a platform rule." on the first one; scanning row while `FileState::Scanning`.
- Optional "Play 3-second comparison" text button under the compare slider when `clip_path` exists → plays in a `<video>` overlay inside the viewer (H.264 MP4; `convertFileSrc`).

## Tests to write

| Test | Checks |
|---|---|
| `sample_points_long`, `sample_points_short` | A15 sampling rules |
| `parse_signalstats_lines`, `parse_idet_summary`, `parse_blackdetect`, `parse_freezedetect` | parsers with captured real output strings |
| `a15_confidence`, `a15_single_frame_ignored` | finding rules |
| `enhance_cleanup_deblock_only_with_finding` | preset logic |
| `a11_preview_chain_equals_export_chain` | same builder, strings equal (minus output args) |
| `settings_hash_preview_match` | Export blocked until hashes match |
| `quality_testdata_calibration` (ignored) | each degraded file flags its indicator; clean file flags none (record any false positive honestly in TESTING.md) |
| `preview_renders_8_pngs` (ignored) | files exist, sizes > 0, original ≠ processed bytes when a filter is on |
| `enhanced_export_validates` (ignored) | Clean up export passes validation |

## Bos manual check
1. Drop a dark, noisy phone video → Summary shows "Light noise…" with "Seen in N of 6"; clicking jumps the viewer.
2. Choose Enhance → Export is disabled until Preview; Preview renders 4 frames; drag the compare handle at 100 % — skin and text shouldn't look plastic or haloed.
3. Play the 3-second comparison — no flicker.
4. Export enhanced → Queue report lists the filters and passes validation.
5. Compare with `docs/design/screens/02-check-enhance-preview.png`.

## If it breaks

| Symptom | Fix |
|---|---|
| Clean file flagged noisy/blurry | thresholds too tight — recalibrate; prefer fewer, reliable findings |
| Preview and export look different | two code paths — preview must call the same chain builder |
| Preview frame for hqdn3d/nlmeans looks unfiltered | temporal filters need preceding frames (seek earlier + select) |
| 100 % view blurry | showing the ≤1080 sample instead of the full-res frame |
| UI stutters during scan | scans not limited, or events not throttled |

## Done when
All tests pass, calibration table in TESTING.md, manual checks possible, self-review ticked, report written, stop.
