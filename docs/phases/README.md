# Phase guides

One file per phase. Each session: read GEMINI.md → PROGRESS.md → GEMINI-PLAYBOOK.md → **the current PHASE-N.md** → the docs it lists under "Read first". PLAN.md is the overview; these files are the step-by-step.

| Phase | Guide | Ends with |
|---|---|---|
| 0 | PHASE-0.md | environment checklist, Bos installs what's missing |
| 1 | PHASE-1.md | app launches, shell + empty state, real FFmpeg diagnostics |
| 2 | PHASE-2.md | import + accurate specs + Full specs tab |
| 3 | PHASE-3.md | destinations with readiness, verdict, Summary, Profiles screen |
| 4 | PHASE-4.md | verified exports, queue, report/failure panels |
| 5 | PHASE-5.md | quality findings, enhancement, preview compare |
| 6 | PHASE-6.md | batch, settings, light theme, performance numbers |
| 7 | PHASE-7.md | installer, docs, licenses, clean-PC test |
| 6C | PHASE-6C-HD-AND-FIXES.md | review fix: profile sizes bug (720p→1080p), Resolution control, fragile tests, rebuilt installer |
| 6B | PHASE-6B-SETTINGS.md | review fix: settings loaded, saved, validated and applied; bundled FFmpeg for exports; Settings screen to design |

## Acceptance matrix (v1.0)

Criteria numbers from Bos's master prompt v2 §21 / PRD §18. "Evidence" is what the phase report must show.

| # | Criterion | Phase | Evidence |
|---|---|---|---|
| 1 | Windows app launches | 1, 7 | Bos manual check; clean-PC test |
| 2 | Drag & drop one or many files | 2, 6 | manual check; batch test |
| 3 | FFprobe metadata shown accurately | 2 | `probe_testdata_all` + Bos compares with MediaInfo/VLC |
| 4 | Choose TikTok / YouTube / Instagram / Custom | 3 | Destination list + Profiles screen |
| 5 | Official vs recommended vs unknown distinguished | 3 | `a9_caps`, source tags in Summary |
| 6 | Compat report from real metadata + profile data | 3 | `compat_testdata_expectations` |
| 7 | Can recommend no changes | 3, 4 | "Ready to upload." + `nothing_to_change` plan test |
| 8 | Keep / horizontal / vertical / square / portrait / custom | 4 | Canvas tiles + plan tests |
| 9 | Never stretches | 4 | fit/crop/blur integration tests (dims + SAR 1 + pattern check) |
| 10 | Exports real MP4/H.264 | 4 | export integration tests |
| 11 | Audio preserved | 4 | mono/stereo/video-only tests |
| 12 | Remux/stream copy when safe | 4 | remux plan + integration test |
| 13 | Real denoise/sharpen/deblock | 5 | enhanced export validates; before/after PNGs differ |
| 14 | AI only when installed and working | 5 | AI not listed (NoneBackend) |
| 15 | Preview before expensive enhancement | 5 | Export blocked until hash matches (test) |
| 16 | HW encoder detection + CPU fallback | 4 | smoke tests + fallback path test |
| 17 | Real progress + safe cancel | 4 | progress parser tests + cancel integration test |
| 18 | Every export re-checked with FFprobe | 4 | validator tests |
| 19 | Original untouched | 4 | SHA-256 before/after in integration run |
| 20 | UI responsive | 2, 6 | async everywhere; 20-file batch manual check |
| 21 | No placeholder primary controls | every UI phase | self-review grep + UI scope rule |
| 22 | Installable on Windows | 7 | installer + clean-PC test |
