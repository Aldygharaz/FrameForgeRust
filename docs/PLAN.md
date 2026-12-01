# PLAN — FRAMEFORGE build phases

> **Step-by-step guides live in `docs/phases/PHASE-N.md`.** This file is the overview; when they differ, the phase guide wins. Acceptance matrix: `docs/phases/README.md`.

Rule: **one phase per session.** Read GEMINI.md → PROGRESS.md → GEMINI-PLAYBOOK.md → this phase → every PRD / CONTRACTS / UI-SPEC / COOKBOOK section it references. Finish, test, run the self-review (PLAYBOOK §5), report, stop.

Each UI phase lists **UI scope** = the UI-SPEC sections to build in that phase. Build only those; later sections stay unrendered (no dead controls).

Each phase lists: Goal · Tasks · Automated tests (must run and pass) · Bos manual check (clicks only a human can do) · Exit condition · Acceptance criteria covered (numbers from PRD §18 / v2 §21).

Commands assume PowerShell in `app/`.

---

## Phase 0 — Environment check (no app code)

**Goal:** know exactly what's installed before writing anything.

Tasks:
1. Report versions: `rustc -V`, `cargo -V`, `rustup show`, `node -v`, `npm -v`, `git --version`, `ffmpeg -version` (first line), `ffprobe -version`.
2. Check MSVC build tools exist (`where.exe link.exe` or `rustup show` toolchain is `x86_64-pc-windows-msvc`). Check WebView2 runtime (registry key `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` → `pv`).
3. If ffmpeg is missing or < 6.1: do **not** download it yourself. Tell Bos which build to get (PRD §16) and where to put it (`app/binaries/`). Wait.
4. List what's missing as a checklist for Bos with the official install link for each.
5. Create `docs/PROGRESS.md` entry.

Exit: Bos confirms everything on the list is installed. No code yet.

---

## Phase 1 — Foundation

**Goal:** the app launches and honestly reports whether FFmpeg/FFprobe are available.

Tasks:
1. Scaffold under `app/` with `npm create tauri-app@latest` (React + TypeScript + Vite), then restructure into the Cargo workspace from GEMINI.md §4 (`crates/ff-core`, `src-tauri`). `git init`, `.gitignore` (`target/ node_modules/ dist/ testdata/ binaries/ fixtures/`), first commit.
2. Release profile from PRD §19 in `app/Cargo.toml`. Tailwind v4 + `docs/design/tokens.css` copied to `src/styles/`, fonts via fontsource (Inter, Inter Tight, JetBrains Mono — offline), `lucide-react`, `zustand`, `ts-rs` set up (CONTRACTS.md header). Window config from CONTRACTS §6 (size, min size, `backgroundColor`).
3. App shell per UI-SPEC §1 (rail, canvas, no top bar) + UI primitives in `components/ui/` (Button primary/secondary, Segmented, KbdHint, Dot, LabelCaps, Corners, Toast). Screens without function yet show only their title in Inter Tight 26 — no fake controls.
4. `ff-core::tools`: discovery order (COOKBOOK §1), version parse, encoder + filter list cache. `ff-core::exec`: process spawner with `CREATE_NO_WINDOW` + Job Object (`windows` crate or `win32job`), stdout/stderr readers, timeout, kill.
5. Tauri commands `get_tools_status`, `set_ffmpeg_dir` → Files-column footer status line (UI-SPEC §2) + a minimal Settings › Tools page (real data: paths, versions, configuration flags, filter availability) using UI-SPEC §7 Settings styling.
6. Check screen empty state (UI-SPEC §5) including the **tools-missing variant** with "Choose FFmpeg folder" working (`set_ffmpeg_dir`). Drag-over visual state can wait for Phase 2 (needs the drop handler).
7. `src/strings.ts` created with the full copy deck from UI-SPEC §8 (unused strings are fine).
8. `app/scripts/gen-testmedia.ps1` (COOKBOOK §13) — run it, commit nothing from `testdata/`.
9. Rust `tracing` logging to a rotating file in the app log dir (no file contents, only paths + events).

Automated tests:
- `cargo test -p ff-core` — version parsing (release, git-master, gyan strings), discovery order with a fake dir, exec timeout + kill test (spawn `ffmpeg -f lavfi -i testsrc2 -f null -` and kill after 1 s; assert no `ffmpeg.exe` left via `tasklist`).
- `npm run build` passes, `cargo clippy --workspace -- -D warnings` clean.

Bos manual check: `npm run tauri dev` → window opens dark (no white flash), no console windows flash, empty state looks like the reference `Empty.dc.html`, footer shows FFmpeg version. Rename ffmpeg temporarily → "FFmpeg is needed first." appears with a working "Choose FFmpeg folder".

UI scope: UI-SPEC §0, §1, §5 (empty + tools-missing), §2 footer only (tools status line).

Exit: app launches; diagnostics are real. Covers #1 (partly), #21.

---

## Phase 2 — Import & inspection

**Goal:** real files in, accurate specs out.

Tasks:
1. Drag & drop via Tauri `onDragDropEvent` (whole window, drag-over state from UI-SPEC §5) + Browse via `tauri-plugin-dialog` + `Ctrl O` (PRD §5.1). Commands `add_files`, `remove_file`, `list_files`; event `file://updated` (CONTRACTS).
2. `ff-core::inspect`: typed `MediaInfo` with `Option` fields, rotation, VFR, bit depth, bitrate fallback, HDR flag, faststart box reader (COOKBOOK §2).
3. Thumbnails with cache + asset protocol scope (PRD §5.3).
4. Viewer showing the thumbnail/first sample as "Source" (no strip, no zoom yet), Spec strip, and the Full specs tab with Copy all. Verdict/Summary/Output column are **not rendered yet**.
5. Dev fixtures mode (PLAYBOOK §4): `record_fixtures` ignored test + `npm run dev:fixtures`.
6. UI is **English only**. Keep all user-facing strings in one `src/strings.ts` (no scattered literals) so wording can be polished in one place.
7. Concurrency limit 4 for probing; bad files show "Can't read this file"/"Not a video file" with reason; batch continues.

Automated tests:
- Unit: rational parsing (`30000/1001`, `0/0`), VFR rule, rotation normalization (−90 → 270), bit depth inference, display-size calc with SAR + rotation, faststart reader on crafted byte buffers (moov-first, mdat-first, 64-bit size, truncated).
- Integration (ignored by default, run with `cargo test -p ff-core -- --ignored`): probe every file in `testdata/`; assert key fields (e.g. `rotated90.mp4` → rotation 90 + portrait display size; `anamorphic_480p.mp4` → SAR 32:27; `vfr.mp4` → vfr true; `video_only.mp4` → no audio; `corrupt_truncated.mp4` and `not_a_video.mp4` → error, no panic).

Bos manual check: drag 5 mixed files incl. the corrupt one → all listed, corrupt one shows reason, others show correct specs; compare 2 files against MediaInfo or VLC codec info.

UI scope: UI-SPEC §2 (all), §3.1 (title only, no zoom toggle), §3.2 (single frame, corners, "Source" label), §3.3, §3.5 (Full specs tab only), §3.7.

Exit: real files inspected accurately. Covers #2, #3, #20 (for analysis).

---

## Phase 3 — Platform compatibility

**Goal:** pick a profile, get an evidence-based report.

Tasks:
1. `ff-core::profiles`: load + validate `profiles/*.json` against `_schema.md` rules; bundled + user dir override by `id`/`version`; errors collected, not fatal. Bundle `profiles/` as Tauri resources.
2. `ff-core::compat`: all checks + status mapping (PRD §7.2), community values never above Warning.
3. `check_compat` + `check_all_profiles` + `compat://all` event. Profile JSON already carries `name`, `pinned`, `context_label`, `verdict_hint`, `verification_notes_short` (see `profiles/_schema.md`) — parse and expose them in `ProfileSummary`.
4. UI: Destination list (UI-SPEC §4.1) as the only Output-column section for now, Verdict (§3.4) with all headline rules, Summary tab (§3.6) with note rows, passed toggle and unpublished line (visual finding rows come in Phase 5).
5. Profiles screen (UI-SPEC §7): list, enable, pin, detail panel with rules + sources, import/export/reset.

Automated tests:
- Unit: each status mapping branch; required-vs-recommended; community capped at Warning; unknown media value → Unknown; aspect matching with tolerance (1080×1920 = 9:16, 1080×1350 = 4:5, 720×1280 = 9:16, 1920×1088 ≈ 16:9 within 1 %); "nothing to do" when all pass.
- Profile loader: invalid JSON, missing required keys, duplicate ids, higher user version overrides.
- Snapshot test: compat result for `h264_1080p30_169.mp4` vs YouTube Standard = all Pass except items that profile marks unknown.

Bos manual check: same vertical file → TikTok (mostly pass) vs YouTube Standard (aspect warning) → reasons and source links make sense.

UI scope: UI-SPEC §3.4, §3.5 (both tabs), §3.6 (minus visual rows), §4.1, §7 Profiles.

Exit: evidence-based report. Covers #4, #5, #6, #7.

---

## Phase 4 — Standard optimization & export

**Goal:** produce verified platform-ready files, no editor workflow.

Tasks:
1. Output column (UI-SPEC §4.2, §4.3, §4.5, §4.6, §4.7) without Enhance: Action segment (Enhance segment hidden until Phase 5), Canvas tiles + Fit/Crop/Blur, Custom size, Advanced disclosure (codec, quality mode, CFR, deinterlace, audio), "What will happen" box fed by `build_plan`, Export + `Ctrl Enter`, toast, Check → "Save report".
2. `ff-core::plan`: copy-vs-encode decision (PRD §12.2), filter graphs (COOKBOOK §5, §7), encoder args (COOKBOOK §9/10), naming + collision (PRD §12.3), guardrails enforced here.
3. `ff-core::jobs` + `exec`: queue (concurrency 1 default), progress parsing (COOKBOOK §11), cancel → kill + delete `.ffpart`, temp dir lifecycle.
4. `ff-core::validate` (PRD §14) + rename `.ffpart` → final.
5. `ff-core::hw`: detect + smoke test (COOKBOOK §8); Settings › Performance encoder choice; auto CPU fallback on HW failure.
6. Queue screen (UI-SPEC §6) with real progress, cancel, retry, remove, clear finished, report panel and failure panel, Save report `.txt`, Show in folder. Rail gold dot while running.
7. "Analyze only" → Save report.

Automated tests:
- Unit: plan snapshots (args vectors) for: pass-through remux, faststart-only remux, 16:9→9:16 for each fit policy, SAR normalize, SD→HD color matrix, VFR→CFR, interlaced+bwdif, audio copy vs AAC, collision naming, Windows-illegal filename sanitizing, refuse output == input.
- State machine: every legal transition + illegal ones rejected; cancel from Preparing/Encoding/Validating.
- Integration (ignored): export `h264_1080p30_169.mp4` → YouTube (remux), `h264_1080x1920_30_vertical.mp4` → YouTube Standard with Fit/Crop/Blur (assert 1920×1080, SAR 1, no stretch: compare a known test-pattern pixel region), `rotated90.mp4` re-encode (no rotation in output), `video_only.mp4`, `mono_44k.mp4` (stays mono), `interlaced_1080i.mp4` with deinterlace (output progressive). Cancel `long_10min_720p.mp4` at ~20 % → no `.ffpart` left, no ffmpeg process left. Validator catches a deliberately wrong expected resolution.
- Source untouched: SHA-256 of every input before/after the integration run is identical.

Bos manual check: export one of his own real videos to TikTok and YouTube; open outputs in a player; cancel a long job; check the report.

UI scope: UI-SPEC §4.2–4.7 (no Clean up, no Preview button yet — Export is enabled because no filters exist), §6 (all).

Exit: verified exports. Covers #8–#12, #16–#19.

---

## Phase 5 — Visual quality & enhancement

**Goal:** quality findings + real, optional, previewable enhancement.

Tasks:
1. `ff-core::quality`: sampling + detectors (PRD §6, COOKBOOK §4) → `QualityReport` (CONTRACTS §1), auto-started after probe, progress in the Files row; sample frames saved as PNG for the viewer; unavailable detectors listed.
2. Calibrate thresholds on `noisy/blocky/soft/black_segment/freeze_segment/letterbox` + `h264_1080p30_169` (clean). Record final thresholds as constants with a comment of what they were tested on.
3. `ff-core::enhance`: presets + strengths (PRD §9, COOKBOOK §6) in fixed order; `UpscalerBackend` trait with `NoneBackend` only.
4. Preview (COOKBOOK §12): 4-frame before/after compare in the viewer (UI-SPEC §3.2 compare + slider), Preview button states, 3-second side-by-side clip, size estimate from real encode. Export disabled until preview matches current settings (`settings_hash`).
5. UI: Enhance segment, Clean up control (§4.4), sample strip with preview dots, zoom Fit/100 % with pan, visual finding rows in Summary with "Seen in N of 6 samples" jumping to the frame, `[` `]` `F` shortcuts.
6. Tune strengths by looking at 100 % crops of before/after PNGs; write findings to `docs/TESTING.md` (device, FFmpeg version, files, what you saw).

Automated tests:
- Unit: chain order is always fixed regardless of toggle order; Off produces no filters; Clean Up adds deblock only when blocking finding exists; preview chain == export chain (same builder, assert string equality minus output args).
- Integration (ignored): detectors flag the right test files and do **not** flag the clean file (record any false positives honestly); preview renders 8 PNGs; enhanced export validates.

Bos manual check: run Clean Up on a real noisy phone video, drag the slider at 100 %, watch the 3-s clip for flicker.

UI scope: UI-SPEC §3.1 zoom, §3.2 (all), §3.6 visual rows, §4.2 Enhance, §4.4, §4.6 Preview states.

Exit: enhancement is real, optional, previewable, validated. AI not shown. Covers #13, #14 (as "not shown unless installed"), #15.

---

## Phase 6 — Batch, settings, polish

**Goal:** the full workflow is smooth with many files.

Tasks:
1. Multi-select files → apply profile/settings to selected; create multiple variants from one source.
2. Settings screen complete (PRD §15), persisted JSON, Clear cache with size, thread limit passed to ffmpeg.
3. Copy pass on all English strings (PRD §17); light theme.
4. Error mapping: map common FFmpeg failures (disk full, permission denied, encoder init failed, invalid data) to plain messages; raw stderr in details.
5. Performance: no UI jank with 50 files (virtualize list), events throttled, memory stable during a 10-min export. Write `scripts/measure-ram.ps1` and measure every target in PRD §19; record real numbers in TESTING.md. Anything over budget → fix or explain.
6. Keyboard focus + contrast pass; full UI-SPEC §9 fidelity checklist with screenshots at 1360×860 and 1120×720.
7. Settings screen and About screen exactly per UI-SPEC §7.

Automated tests: settings round-trip; error mapping table; batch of 10 test files × 2 profiles completes with one forced failure (corrupt input) and the rest succeed.

Bos manual check: import 20 files, queue 3 profiles each, switch theme mid-run, UI stays responsive.

Exit: reliable multi-file workflow. Covers #2 (batch), #17, #20.

---

## Phase 7 — Packaging & docs

**Goal:** installable on a clean Windows machine.

Tasks:
1. Sidecars: ffmpeg/ffprobe in `bundle.externalBin`; Bos decides GPL vs LGPL build first (PRD §16).
2. `tauri build` → NSIS installer (`.exe`) as primary; MSI optional.
3. Docs in repo root `docs/`: README.md, BUILD.md, ARCHITECTURE.md, TESTING.md (real results only), CHANGELOG.md, THIRD_PARTY_LICENSES.md (FFmpeg version/URL/SHA-256/license + all crates via `cargo about` or `cargo-license`, npm via `license-checker`).
4. About screen shows the licenses.
5. Release smoke test script `scripts/smoke.ps1` (launch exe, probe a file via a CLI flag or test command if added — optional).

Automated tests: `cargo test --workspace`, `npm run build`, `npm run tauri build` all succeed; installer file exists with size reported; PRD §19 budget re-measured on the installed build.

Bos manual check: install on a second PC or Windows Sandbox (no Rust/Node), run the full flow once.

Exit: install & run without a terminal. Covers #1, #22.

---

## Phase 6B — Settings that actually work (added after review, 2026-11-23)

Guide: `docs/phases/PHASE-6B-SETTINGS.md`. Fixes F1–F14 from the review: load settings at startup, atomic validated saves, bundled FFmpeg used by exports, every setting applied (encoder, threads, replace existing, cache folder + limit, preview frames, default action, profile pins, output folder), Settings screen rebuilt to `docs/design/screens/09–12`. After this phase, rebuild the installer (Phase 7 Step 2) and redo the clean-PC smoke test.

## Phase 6C — HD output that really works + last fixes (added after review, 2026-11-29)

Guide: `docs/phases/PHASE-6C-HD-AND-FIXES.md`. Fix the profile-size key bug (720p never upscaled to 1080p), add a clear "Resolution: Auto / HD 1080p / Original" control, fix 3 fragile tests, clean up ts-rs output, rebuild the installer and smoke-test it on a PC without FFmpeg.

## Phase 8 (v1.1) — AI upscaling, only after v1.0 is stable

1. `RealEsrganNcnnBackend` implementing `UpscalerBackend` (external `realesrgan-ncnn-vulkan.exe`).
2. Model manager: user-chosen dir, consent dialog with size + license + SHA-256 verification, no silent downloads.
3. Self-test (upscale one generated frame) → only then show "AI Upscale" in the dropdown.
4. Pipeline: extract frames (PNG) → upscale → encode with original audio; disk-space check before start; progress per frame; cancel cleans frames.
5. Warnings for faces/text/UI/logos and possible flicker; 3-s clip preview mandatory.
6. Report records model name/version.

---

## Paste-ready kickoff messages for Gemini

Copy one per session.

**Phase 0**
> Baca GEMINI.md, lalu docs/phases/PHASE-0.md. Kerjakan Phase 0 saja: cek environment, jangan tulis kode aplikasi. Laporkan pakai template di docs/GEMINI-PLAYBOOK.md §8 (bahasa Indonesia santai), tulis juga ke docs/PROGRESS.md, lalu berhenti.

**Phase N (1–7)**
> Baca GEMINI.md, docs/PROGRESS.md, docs/GEMINI-PLAYBOOK.md, lalu docs/phases/PHASE-N.md dan semua dokumen di bagian "Read first"-nya (PRD, CONTRACTS, ALGORITHMS, UI-SPEC, COOKBOOK). Ikuti "Session start" di PLAYBOOK, lalu kerjakan langkah PHASE-N.md berurutan. Desain sudah final: samakan persis dengan UI-SPEC dan docs/design/screens. Selesai kalau semua tes di "Tests to write" lulus dan self-review PLAYBOOK §5 tercentang. Jangan mulai fase berikutnya. Laporkan pakai template PLAYBOOK §8, tulis ke docs/PROGRESS.md, lalu berhenti.

**Phase 6B (Settings)**
> Baca GEMINI.md, docs/PROGRESS.md, docs/GEMINI-PLAYBOOK.md, lalu docs/phases/PHASE-6B-SETTINGS.md dan semua dokumen di "Read first"-nya. Mulai dengan membuktikan temuan F1 dan F2 (tes restart dan export tanpa ffmpeg di PATH), lalu kerjakan langkah 1–8 berurutan. Layar Settings harus sama persis dengan docs/design/screens/09–12. Selesai kalau semua tes di bagian 4 lulus, F1–F14 masing-masing sudah diperbaiki + dites (atau dijelaskan kenapa belum), dan self-review PLAYBOOK §5 tercentang. Setelah itu build ulang installer. Laporkan pakai template PLAYBOOK §8, tulis ke docs/PROGRESS.md, lalu berhenti.

**Phase 6C (HD + fixes)**
> Baca GEMINI.md, docs/PROGRESS.md, docs/GEMINI-PLAYBOOK.md, lalu docs/phases/PHASE-6C-HD-AND-FIXES.md. Buktikan dulu temuan H1 (720p ke TikTok 9:16 masih 720×1280) dan H4 (installer lebih tua dari 6B), lalu kerjakan langkah 1–6 berurutan. Jalankan semua cargo dari folder app/. Selesai kalau semua tes di bagian 4 lulus, installer baru sudah dites di PC tanpa FFmpeg, dan self-review PLAYBOOK §5 tercentang. Laporkan pakai template PLAYBOOK §8, tulis ke docs/PROGRESS.md, lalu berhenti.

**Fix round (setelah direview Bos/Claude)**
> Baca docs/PROGRESS.md dan catatan review di bawah. Perbaiki hanya poin-poin ini, jalankan ulang tes fase terkait, update PROGRESS.md, lalu laporkan. Catatan review: <tempel di sini>
