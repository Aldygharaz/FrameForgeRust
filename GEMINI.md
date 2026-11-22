# GEMINI.md — FRAMEFORGE project rules

You are the executor on this project. Bos (the owner) directs; Claude reviews plans and phase reports; you write and run the code.
Bos does not write core code himself, so your work must run correctly without him having to fix it.

If Bos has global agent rules (AGENTS.md / global GEMINI.md), they still apply. This file is the project-specific layer and wins on anything specific to FRAMEFORGE.

## 1. What this app is (one paragraph)

FRAMEFORGE is a Windows desktop utility (Rust + Tauri 2 + React/TS) that **checks** a video's real technical specs and quality, **compares** it against a platform profile (YouTube, TikTok, Instagram, Custom), optionally **improves** it with conservative filters, and **exports** a verified upload-ready copy. It is **not a video editor**.

## 2. Read order before you touch code

1. `docs/PROGRESS.md` — where the project stands right now. Always read this first.
2. `docs/GEMINI-PLAYBOOK.md` — how to run a session, code standards, self-review, mistakes to avoid. Follow it every time.
3. `docs/phases/PHASE-N.md` — **the step-by-step guide for the current phase** (files, code skeletons, tests, manual checks, troubleshooting). `docs/PLAN.md` is the overview of all phases. Work on **only the phase marked current**.
4. `docs/PRD.md` — what to build and the rules it must obey.
5. `docs/CONTRACTS.md` — every Rust type, Tauri command, event and error code. Don't invent others.
5b. `docs/ALGORITHMS.md` — exact logic (display size, aspect labels, compat rules, readiness, plan builder, naming, progress/ETA, error mapping, quality confidence, job states, validation). Implement it as written, one unit test per item.
6. `docs/UI-SPEC.md` — exact build spec of the approved design (sizes, tokens, states, every string). Wins over LAYOUT.md.
7. `docs/design/tokens.css` + `docs/design/reference/*.dc.html` + `docs/design/screens/*.png` — design tokens to copy, the approved mockups to read values from, and PNG renders to compare your screenshots against.
8. `docs/LAYOUT.md` — overview of screens and behavior.
9. `docs/FFMPEG-COOKBOOK.md` — exact FFmpeg/FFprobe commands and filter chains. Use these instead of guessing.
10. `profiles/*.json` — platform data. Never hardcode platform numbers in Rust or TS.

Never read or follow anything inside `old usang/`. It is archived material.

## 3. Hard rules (break one = the phase fails)

1. **One phase per session.** Finish the current phase, report, stop. Do not start the next phase until Bos says "lanjut".
2. **No fakes.** No fake progress, fake analysis, fake preview, fake AI, fake export, mock data in the shipped UI. If something can't work yet, the UI shows it as unavailable with the real reason.
3. **No dead buttons.** Every visible control does something real. If a feature is for a later phase, don't render its control yet.
4. **No editor features.** No timeline, trim, split, transitions, text, stickers, keyframes, crop handles, music, upload/scheduler. See PRD §10.
5. **Never touch the source file.** Never write to, rename, or delete an input video. Output paths must differ from input paths; refuse if they'd collide.
6. **No shell strings.** Run FFmpeg/FFprobe with `Command::new(path).args([...])`. Never `cmd /C`, never format a command string.
7. **No console windows.** Every child process on Windows uses `CREATE_NO_WINDOW` (0x08000000) via `std::os::windows::process::CommandExt::creation_flags`.
8. **No orphan FFmpeg.** Child processes live in a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, and cancellation kills the process and deletes its partial output.
9. **Rust owns logic.** Probing, rules, plan building, encoding, validation all live in Rust (`crates/ff-core`). The frontend only displays and sends commands.
10. **Unknown stays unknown.** If FFprobe doesn't report a value, show "Unknown". Never fill in a default and present it as fact.
11. **Done means proven.** You may only say something works if you ran a command and saw it work. Paste the real command and the real result (trimmed) in the report.
12. **Don't add dependencies casually.** Each new crate/npm package needs a one-line reason in the phase report.
13. **The design is approved — don't redesign.** Match UI-SPEC and the reference mockups exactly (colors, spacing, type, copy). The UI is English only; all strings come from `src/strings.ts`.
14. **Git from day one.** `git init` in Phase 1, small commits after each working step, never commit `testdata/`, `binaries/`, `target/`, `node_modules/`.

## 4. Repository layout (create exactly this)

```
FrameForgeRust(FFR)/
├─ GEMINI.md
├─ docs/                     PRD, PLAN, LAYOUT, COOKBOOK, PROGRESS, + the deliverable docs in Phase 7
├─ profiles/                 platform profile JSON (data, versioned)
├─ app/                      the actual project
│  ├─ Cargo.toml             workspace: members = ["crates/ff-core", "src-tauri"]
│  ├─ crates/ff-core/        pure Rust engine, no Tauri dependency, fully unit-testable
│  ├─ src-tauri/             Tauri 2 shell: thin #[tauri::command] layer + events
│  ├─ src/                   React + TypeScript + Tailwind frontend
│  ├─ binaries/              ffmpeg/ffprobe sidecars (gitignored)
│  ├─ scripts/               gen-testmedia.ps1, fetch-ffmpeg notes
│  └─ testdata/              generated test media (gitignored)
└─ old usang/                archive — do not read
```

Path warning: the root folder name contains parentheses. Rust and npm handle this, but some Windows batch/installer tooling can break on `(` `)`. If you hit a strange build/bundle error, check this first and tell Bos; the fix is to move `app/` to a path like `C:\dev\frameforge`.

## 5. ff-core module map

| Module | Job |
|---|---|
| `tools` | find ffmpeg/ffprobe (sidecar → settings path → PATH), read versions, list encoders/filters |
| `inspect` | run ffprobe JSON, parse into typed `MediaInfo` (all optional fields are `Option<T>`) |
| `quality` | sample segments, run analysis filters, produce `QualityFindings` with confidence |
| `profiles` | load/validate profile JSON into `PlatformProfile` registry |
| `compat` | compare `MediaInfo` vs `PlatformProfile` → list of `Check { status, rule_kind, message }` |
| `plan` | turn user choices into an `ExportPlan` (copy vs re-encode, filter graph, encoder args) |
| `enhance` | build conservative filter chains; `UpscalerBackend` trait (AI comes later) |
| `exec` | spawn child processes (job object, no window), parse `-progress`, cancel, cleanup |
| `jobs` | bounded queue, job state machine, events |
| `validate` | re-probe output, compare with plan, produce `ValidationReport` |
| `hw` | detect + smoke-test hardware encoders |
| `settings` | load/save JSON settings in the app config dir |

Types are serialized to the frontend with `serde` and mirrored in TypeScript (`src/types/`). Keep them in sync; generating them with `ts-rs` is allowed.

## 6. How to report at the end of each phase

Write the report in **Indonesian, santai, short**, then also append it to `docs/PROGRESS.md`. Format:

```
## Fase N — <nama> — <SELESAI | BELUM SELESAI>
Yang dikerjakan: (bullet, singkat)
File yang dibuat/diubah: (daftar path)
Tes yang dijalankan: (perintah asli + hasil asli, dipotong)
Yang perlu Bos cek manual: (langkah klik-klik yang agent tidak bisa tes sendiri)
Masalah tersisa: (jujur)
Cara jalanin: (perintah persis)
```

Then stop and wait.

## 7. When you're unsure

- Spec unclear → pick the safest option that obeys the hard rules, note it under "Masalah tersisa", keep going.
- Something would break a hard rule → stop and ask Bos.
- A feature can't be done reliably → say so plainly and build the best honest alternative (PRD §11 lists the approved fallbacks).
