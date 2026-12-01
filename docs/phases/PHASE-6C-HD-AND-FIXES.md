# PHASE 6C — HD output that really works + last fixes before release

**Why:** Review on 2026-11-29 (Claude built `ff-core` and ran its tests against real FFmpeg on separate test media). The engine is in good shape — 164/165 unit tests and 7/8 integration tests passed there, and the two failures are test problems, not app bugs. But one real bug blocks the main thing Bos wants (**making videos HD for upload**), and the installer is older than the Phase 6B fixes.
**Read first:** this file, GEMINI.md, PLAYBOOK, ALGORITHMS A10.1, UI-SPEC §4.3, CONTRACTS (`ExportSettings`, `PlanSummary`).

---

## 0. Findings (reproduce each one first and paste the output in the report)

| # | Severity | Finding | Evidence |
|---|---|---|---|
| H1 | **P0** | **720p never becomes 1080p.** `plan/target.rs::compute_target_size` reads `item.get("width")` / `item.get("height")`, but every profile JSON stores `recommended_dimensions` as `{"aspect","w","h"}`. The profile size is never found, so the fallback keeps the source's short side. Result: 720×1280 → TikTok 9:16 stays **720×1280**; 1280×720 → YouTube 16:9 stays **1280×720**. The compat engine (`compat/evaluate.rs`) reads `"w"`/`"h"` correctly, so checks and exports disagree. | Probe test: `compute_target_size(720,1280,Ratio9x16,tiktok)` → `(720, 1280)`; `(1280,720,Ratio16x9,youtube)` → `(1280, 720)` |
| H2 | P1 | Same key mismatch in `profiles/registry.rs` (rule value display uses `"width"`/`"height"`), so the Profiles screen shows raw JSON instead of "1080 × 1920". | `registry.rs` ~line 395 |
| H3 | P1 | There is **no way to ask for HD on purpose.** With Canvas "Orig." the app (correctly) never upscales; with a ratio tile it would use the profile size only once H1 is fixed; the only manual route is Custom W×H. Bos's main use case ("make it HD for upload") needs one clear control. | UI review |
| H4 | P1 | The installer (`FrameForge_0.1.0_x64-setup.exe`) was built **before** Phase 6B (file time older than the 6B commits). It still has the old bugs (exports using `ffmpeg` from PATH, settings not loading). | `target/release/bundle/nsis` timestamp |
| H5 | P2 | `settings::tests::settings_atomic_save` sets `thread_limit = 4` and expects 4 back, but `clamp_settings` caps it at the machine's CPU count → fails on a 2-core machine. Test depends on hardware. | Failed on a 2-core runner: left 2, right 4 |
| H6 | P2 | `inspect::tests::probe_testdata_all` asserts `faststart == Some(true)` for `h264_1080p30_169.mp4`, which is only true if the generator added `+faststart`. Test depends on how the media was made. | Failed with media made without `-movflags +faststart` |
| H7 | P2 | Integration tests silently **skip** ("testdata directory not found, skipping") and still count as passed when `testdata/` is missing. | `inspect/mod.rs`, `quality/tests.rs` |
| H8 | P2 | ts-rs wrote a second copy of the bindings to `crates/ff-core/bindings/` (cargo was run with `--manifest-path` from the project root, so `app/.cargo/config.toml` wasn't read). `src/types/` is currently in sync, but the stray folder will drift. | folder exists, newer timestamps |
| H9 | P2 | PROGRESS.md status table still shows 6B as "current". | PROGRESS.md |

## 1. What "HD" means in FrameForge (keep the product honest)

- FrameForge v1 makes a video **HD-sized** (1080p) with a high-quality resize (Lanczos), optionally after **Clean up** (deblock → denoise → resize → light sharpen — this order already exists in ALGORITHMS A11). This makes uploads look cleaner and lets the platform keep a 1080p version, but it **does not invent real detail**. The UI and report must say so.
- Real detail reconstruction is **AI upscaling (Phase 8, v1.1)** — not in this phase.

## 2. Contract change

```rust
// ExportSettings — new field, #[serde(default)]
pub resolution: ResolutionChoice,
pub enum ResolutionChoice { Auto, Hd1080, Original }   // default Auto
// PlanSummary — new field
pub upscale: Option<Upscale>,
pub struct Upscale { pub from_short: u32, pub to_short: u32 }
```
- **Auto** = today's rules: ratio tile → profile `recommended_dimensions`; "Orig." canvas → never upscale.
- **HD 1080p** = target short side exactly 1080 for the chosen canvas shape (1920×1080, 1080×1920, 1080×1080, 1080×1350): a 720p source is **upscaled**, a 4K source is downscaled to 1080p.
- **Original** = keep source pixel size even if the profile recommends something else (only shape changes add bars/crop at source scale).
Add both to CONTRACTS.md, regenerate TS from `app/` (see Step 6).

## 3. Steps

### Step 1 — Fix H1/H2 (one shared helper)
- New `profiles::dims::parse_dims(value) -> Option<(u32,u32)>` that accepts `{"w","h"}` **and** `{"width","height"}`. Use it in `plan/target.rs`, `compat/evaluate.rs` and `profiles/registry.rs`. No other place may read these keys directly (`git grep -n '"width"\|"w"' crates/ff-core/src` → only the helper).
- Tests with the **real built-in profiles** (not hand-made JSON): 720×1280 + 9:16 + tiktok → 1080×1920; 1280×720 + 16:9 + youtube-standard → 1920×1080; 720×1280 + Orig. + Auto → 720×1280 (no upscale); 3840×2160 + 16:9 + youtube-standard + Auto → 1920×1080.

### Step 2 — Resolution choice in the plan (ALGORITHMS A10.1, update the doc too)
```
target_shape = canvas shape (Orig. = source shape)
match resolution:
  Auto     -> existing rule (profile dims for ratio tiles; never upscale on Orig.)
  Hd1080   -> short = 1080 ; dims = shape × short, even
  Original -> short = src_short ; dims = shape × short, even
upscale = if target_short > src_short { Some(Upscale{from_short: src_short, to_short: target_short}) } else { None }
```
- When `upscale` is Some: plan bullet "Resized {from}p → {to}p (Lanczos) — no new detail"; validation note already exists ("Scaled … but no real detail was added").
- When `upscale` is Some **and** Clean up is on: the chain must be denoise/deblock → scale → `cas` (already A11 order). Add a test asserting this exact order in the args.
- Settings hash includes `resolution` (preview must refresh).

### Step 3 — UI: one clear "Resolution" control (UI-SPEC §4.3)
Under the Canvas tiles, same style as other segmented controls (30 px tall):
```
Resolution            [ Auto ][ HD 1080p ][ Original ]
```
- Right of the label: the resulting size in mono (`1080 × 1920`).
- When the plan has `upscale`: one muted line "From {from}p. Fits the platform's HD size — a resize can't add real detail." When Clean up is off, add a text button "Add Clean up" that switches Action to Enhance (preview still required).
- Hidden for Action = Check. Strings go in `src/strings.ts`.
- Profiles screen shows recommended sizes as "1080 × 1920" (H2).

### Step 4 — Test fixes (H5–H7)
- H5: in `settings_atomic_save` use `let n = available_parallelism().min(4)` and assert `n` (or set 1).
- H6: generator adds `-movflags +faststart` to `h264_1080p30_169.mp4`; the test asserts `faststart.is_some()` and checks the value matches what `mp4_faststart` reads.
- H7: when `testdata/` is missing, ignored integration tests must **fail** with "run scripts/gen-testmedia.ps1 first", not pass silently.
- Add `export_720p_to_hd_1080_integration` (ignored): make a 720×1280 noisy clip, plan with TikTok + 9:16 + HD 1080p + Clean up Low → export → validate: output 1080×1920, SAR 1:1, H.264, audio kept, report contains the "no real detail" note.

### Step 5 — Housekeeping (H8, H9)
- Delete `crates/ff-core/bindings/`, add it to `.gitignore`. Always run cargo **from `app/`** (`cd app; cargo test --workspace`) so `.cargo/config.toml` applies — update BUILD.md and the PLAYBOOK command sheet if they use `--manifest-path`.
- Update the PROGRESS.md status table (6B done, 6C current).

### Step 6 — Rebuild and re-test the installer (H4)
- `cd app; npm run tauri build` → new installer.
- Clean-PC smoke test (Windows Sandbox is fine) with **FFmpeg not on PATH**: install, drop a 720p phone clip, TikTok + 9:16 + HD 1080p + Enhance (Clean up Low) → Preview → Export → Verified, output is 1080×1920. Record installer size + SHA-256 + result in TESTING.md.

## 4. Tests to write (all must pass from `app/`)

| Test | Checks |
|---|---|
| `dims_parse_both_key_styles` | helper accepts w/h and width/height, rejects junk |
| `target_720p_tiktok_9x16_is_1080x1920` | H1 with built-in profile |
| `target_720p_youtube_16x9_is_1920x1080` | H1 |
| `target_orig_auto_never_upscales` | |
| `target_hd1080_upscales_orig_720p` | 1280×720 + Orig. + Hd1080 → 1920×1080 |
| `target_original_keeps_size` | |
| `plan_upscale_bullet_and_field` | bullet text + `PlanSummary.upscale` |
| `plan_chain_order_cleanup_then_scale_then_cas` | arg string order |
| `settings_hash_includes_resolution` | |
| `registry_dims_display` | "1080 × 1920" |
| `export_720p_to_hd_1080_integration` (ignored) | Step 4 |

## 5. Bos manual check
1. Drop a 720p video → TikTok → tile 9:16 → plan says 1080 × 1920 with the "no new detail" line.
2. Resolution "HD 1080p" on a 720p landscape clip with "Orig." → 1920 × 1080.
3. Enhance → Clean up Low → Preview → Export → Queue report: Resolution 720 × 1280 → 1080 × 1920, Verified.
4. Profiles → TikTok → recommended size shows "1080 × 1920".
5. New installer works on a PC without FFmpeg installed.

## Done when
H1–H9 fixed or explained, all tests green from `app/`, new installer built and smoke-tested, report written (Indonesian), stop.
