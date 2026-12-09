# PHASE 6G — Audit round 2 (after 6E + 6F)

> Full re-audit by Claude, 2026-12-09, of the code after Gemini finished 6E (audit fixes) and 6F (CLI).
> Same method as 6E: built and ran everything on a separate Linux machine with FFmpeg 6.1 and Bos's
> 26 real test videos, then read the changed Rust and React code. Each finding says how it was confirmed.

Read first: `GEMINI.md` → this file.

## Result of the checks (all green)

- `cargo test --workspace`: 182 core + 7 CLI + 1 Tauri tests pass. `cargo test -p ff-core -- --ignored`: 9/9 with real media.
- `audit_repro.rs`: **5/5 pass** (the 4 bugs from 6E are really fixed). Tests were reformatted, not weakened.
- `cargo clippy --workspace -- -D warnings` clean (library + app code). `cargo fmt --check` clean.
- Fresh frontend: `npm ci && npm run build && npm test` → OK, 21/21. JS 108 KB gz. `dist` now 568 KB (fonts Latin only).
- CLI tried by hand: `tools`, `profiles list`, `check <folder>`, HD export (720p → 1080×1920 h264, SAR 1:1, Verified),
  `--json` (every line valid JSON), Ctrl+C (exit 130, no `.ffpart`, no temp left), bad input (exit 2),
  long emoji file name (no crash), two different `video.mp4` in two folders (own cache each).
- 6E fixes checked in code: stored plans (no 2nd `build_plan`), real tools in jobs, background GPU test,
  preview map cleanup, cache key with path+size+mtime, effective cache dir everywhere, Clear-cache guard,
  reset applies profile flags, settings lock, cached cache size, store selectors, concurrent tool discovery,
  log rotation, dispatcher wake-up fix, pipe reader threads, odd custom size rejected, thumbnail tmp+rename.

---

## G1 (P1) Possible freeze: lock order inverted between Settings and plan building

E13 made `update_settings` hold `settings.write()` and then take `profiles.write()`
(`commands.rs:906–907`). `set_profile_flags` (`:465`) and `reset_settings` (`:962`) do the same order.
But `build_plan` (`:525`) and `build_batch_plan` (`:618`) take `profiles.read()` **first** and, while still
holding it, take `settings.read()` (there is an `.await` on `preview_hashes` in between).

tokio `RwLock` is fair: a waiting writer blocks new readers. So:
1. `build_plan` holds `profiles.read`, 2. user clicks in Settings → `update_settings` holds `settings.write`
and waits for `profiles.write`, 3. `build_plan` asks for `settings.read` → waits for step 2 → **both wait forever**.
After that every command that touches settings or profiles hangs: the app looks frozen.
The window is small, but it happens exactly when Bos changes a setting while the Check screen re-plans.

Fix (pick one order for the whole file: **settings → profiles → compat_cache**):
- In `build_plan` and `build_batch_plan`, read and clone `app_settings` **before** `state.profiles.read()`.
- Better everywhere: clone what you need and drop the guard before taking the next lock. Add a comment at the top
  of `commands.rs` with the lock order.
- Add a test (tokio, 2 tasks looping 1000× on `update_settings`-like and `build_plan`-like lock sequences on a fake
  state) that finishes under a timeout.

## G2 (P1) Fresh clone can't build the Tauri app (CLI resource) — REPRODUCED

`tauri.conf.json → bundle.resources` points at `../target/release/frameforge-cli.exe`. Tauri's build script
checks that file on **every** build, also debug. On a fresh clone (or after `cargo clean`):
`cargo test --workspace`, `cargo clippy --workspace` and `npm run tauri dev` fail with
"resource path `../target/release/frameforge-cli.exe` doesn't exist". Bos's PC only works because an old release CLI is there.

Fix: keep `resources` out of the base config. Create `src-tauri/tauri.release.conf.json` with only the
`bundle.resources` entry, and add an npm script:
`"build:app": "cargo build -p ff-cli --release && tauri build --config src-tauri/tauri.release.conf.json"`.
Put back `beforeBuildCommand: "npm run build"`. Update README to use `npm run build:app`.
Acceptance: after `cargo clean`, `cargo test --workspace` and `npm run tauri dev` work, and
`npm run build:app` still puts `frameforge-cli.exe` in the installer.

## G3 (P1) 4K (and 1440p) to YouTube is downscaled to 1080p by default — REPRODUCED

`plan/target.rs:44–68` (`ResolutionChoice::Auto`) takes the **first** `recommended_dimensions` entry with the right
aspect, which is 1920×1080. The YouTube profile itself says "1440p/2160p only when the source supports it".
Dry-run of `h264_2160p30.mp4 -p youtube-standard` → re-encode to **1920×1080**. Bos loses his 4K on YouTube.

Fix: in Auto, among the matching entries pick the **largest one whose short side ≤ source short side**
(never upscale in Auto). If none fits (source smaller than all), keep the current behaviour.
Tests: 2160p → youtube-standard = 3840×2160; 1440p → 2560×1440; 1080p → 1920×1080; 720p Keep → 1280×720;
TikTok (only 1080×1920 listed) unchanged.

## G4 (P2) Long names: cutting removes part of the resolution suffix — REPRODUCED

`naming.rs` cuts the **whole** base `"<stem>_<profile>_<WxH>"`. With a long emoji title the CLI wrote
`…nga_tiktok-vertical_1080x192.mp4` (1920 became 192). Cut only the **stem** part, then append
`_<profile>_<WxH>`. Test: long stem → name always ends with `_tiktok-vertical_1080x1920`.

## G5 (P2) Debug print left in the quality scan

`quality/scan.rs:441` `eprintln!("[METRICS] segment …")` prints on every scan. In the CLI it shows in normal output,
and in `--json` mode it breaks the rule "stderr empty except fatal errors". Change to `tracing::debug!`.

## G6 (P2) Damaged files say "Something went wrong."

`testdata/corrupt_truncated.mp4`: ffprobe says `error reading header` / `End of file`, which `exec.rs:175 map_error`
doesn't know, so app and CLI show the generic text. Add: `error reading header`, `end of file`,
`invalid argument` (on open) → `ErrorCode::Unreadable`, message "This file looks damaged or incomplete."
Test with `corrupt_truncated.mp4` in app (FileRow) and CLI (exit 2).

## G7 (P2) Small things

1. `crates/ff-cli/src/cmd/export.rs:608` `sig.await;` → `let _ = sig.await;` (non-Windows clippy fails with `-D warnings`).
2. CLI `scan` prints `[High] Slight blur detected` — `High` is the confidence, it reads like severity.
   Print `Slight blur detected (confidence: high)`.
3. CLI `preview` lists frames as `[0] [1] [3] [5]` (sample indexes). Number them 1..N and show the timestamp.
4. `cache_dir` safety ("FrameForge Cache" subfolder) is only in `SettingsScreen.tsx:278`. Also enforce it in
   `update_settings` (backend), so nothing else can set a bare user folder as cache.
5. `preview_hashes` entries are never removed when a file is removed (`remove_file`). Remove them there.
6. `AboutScreen.tsx:98`, `EmptyState.tsx:17`, `QueueScreen.tsx:11` still use `useStore()` with no selector. Use selectors.

## Acceptance (report each)

1. New tests for G1, G3, G4, G6 added and passing. `audit_repro.rs` still 5/5.
2. `cargo clean` then `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`
   (fix the 4 `field_reassign_with_default` lints in `audit_repro.rs` without changing what the tests check),
   `cargo fmt --all -- --check` → all green.
3. Fresh clone: `npm ci && npm run build && npm test` and `npm run tauri dev` start.
4. `npm run build:app` → installer contains `frameforge-cli.exe`; report size + SHA256.
5. CLI: `export h264_2160p30.mp4 -p youtube-standard --dry-run` shows 3840×2160.
6. Update `docs/PROGRESS.md`: row `6G | Audit round 2 fixes | ✅ SELESAI`, log in Indonesian (G1–G7).

## Do not

- Don't change UI design, copy (except G6/G7 texts), profiles JSON, or the HD/enhance filter chains.
- Don't weaken any existing test.
