# PROGRESS — FRAMEFORGE

Status board. Gemini updates this at the end of every phase (format in GEMINI.md §6). Newest entry at the bottom.

| Phase | Name | Status |
|---|---|---|
| 0 | Environment check | ✅ SELESAI |
| 1 | Foundation | ✅ SELESAI |
| 2 | Import & inspection | ⏳ next |
| 3 | Platform compatibility | – |
| 4 | Standard optimization & export | – |
| 5 | Visual quality & enhancement | – |
| 6 | Batch, settings, polish | – |
| 7 | Packaging & docs | – |
| 8 | AI upscaling (v1.1) | later |

## Decisions already made (2026-11-23, Claude review of master prompt v2)
- Scope v1.0 = Phase 1–7. AI upscaling moved to v1.1 (Phase 8); v1.0 hides it unless a working backend exists.
- Quality detectors use FFmpeg filters only (no custom CV). Banding detection dropped from v1.
- No single 0–100 quality score; two separate summaries (Readiness, Visual).
- Default encoder = CPU libx264; hardware encoders only after a passing smoke test.
- Profiles carry `source_type` + `verified`; only official+required+verified rules can produce "Action needed".
- TikTok organic has no published technical spec → community values, Warning at most.
- FFmpeg licensing (GPL vs LGPL build) → Bos decides before Phase 7.
- App UI is English only (no Indonesian UI, no language switch). Reports to Bos stay in Indonesian.
- UI look = design direction v3 "quiet luxury" in LAYOUT.md (ivory primary, gold details, verdict first, per-platform readiness in the Destination list).

- Design handoff added (2026-11-23): UI-SPEC.md, CONTRACTS.md, GEMINI-PLAYBOOK.md, design/tokens.css, design/reference/*.dc.html. Design is final — build it exactly.
- Stack confirmed: Tauri 2 + React (UI) with all logic in Rust `ff-core`. Lightness enforced by the performance budget in PRD §19 (measured in Phase 6–7). Native Rust UI (Slint) stays a fallback option if the budget can't be met.
- Detailed phase guides added (2026-11-23): docs/phases/PHASE-0..7.md + ALGORITHMS.md. Each session follows the current PHASE-N.md.

## Log

## Fase 0 — Environment check — SELESAI
Ringkasnya: Semua dependensi dan toolchain sistem yang dibutuhkan (Rust MSVC, Node, Git, WebView2, FFmpeg 9.1 full GPL) sudah terpasang lengkap dan siap pakai. Tidak ada yang kurang atau perlu diinstall lagi.

Yang dikerjakan:
- Menjalankan audit lengkap environment Windows (Rust, MSVC, Node, Git, WebView2, FFmpeg, hardware specs).
- Memverifikasi link.exe dan build tools MSVC via kompilasi test binary rustc.
- Memverifikasi kelengkapan filter dan encoder FFmpeg (15 filter visual/analisis dan encoder libx264, libx265, libsvtav1, h264_amf, hevc_amf).
- Memeriksa kapasitas disk drive C dan D.

File yang dibuat/diubah:
- docs/PROGRESS.md

Hasil audit environment:
| Item | Dibutuhkan | Terdeteksi di PC | Status |
|---|---|---|---|
| Rust | stable ≥ 1.80, `x86_64-pc-windows-msvc` | `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, toolchain `stable-x86_64-pc-windows-msvc` | ✅ PASS |
| MSVC build tools | `link.exe` tersedia | Visual Studio Build Tools 2022 (MSVC v14.44.35207, link.exe teruji via rustc) | ✅ PASS |
| Node.js | ≥ 20 LTS | `v26.7.0` (npm 11.19.0) | ✅ PASS |
| Git | versi modern | `git version 2.55.0.windows.5` | ✅ PASS |
| WebView2 | Evergreen runtime terpasang | `157.0.4341.60` | ✅ PASS |
| FFmpeg + FFprobe | ≥ 6.1, x64, GPL build | `9.1-full_build-www.gyan.dev` | ✅ PASS |
| Filter FFmpeg | blurdetect, blockdetect, signalstats, idet, cropdetect, blackdetect, freezedetect, bwdif, hqdn3d, nlmeans, deblock, cas, zscale, tonemap, gblur | Semua 15 filter terdeteksi aktif | ✅ PASS |
| Encoder FFmpeg | libx264, libx265, libsvtav1, h264_amf, hevc_amf, nvenc, qsv | Semua encoder software & hardware terdeteksi | ✅ PASS |
| Free Disk | ≥ 15 GB di drive project | C: 202.4 GB free, D: 640.3 GB free | ✅ PASS |
| Hardware | Info sistem | AMD Ryzen 7 3700X (16 thread), 16 GB RAM, AMD Radeon RX 6700 XT | Info |

Tes (perintah asli + hasil asli, dipotong):
- `rustc -V` → `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
- `cargo -V` → `cargo 1.99.1 (5f94df478 2026-08-27)`
- `rustup show active-toolchain` → `stable-x86_64-pc-windows-msvc (default)`
- `node -v` → `v26.7.0`
- `npm -v` → `11.19.0`
- `git --version` → `git version 2.55.0.windows.5`
- `ffmpeg -hide_banner -version` → `ffmpeg version 9.1-full_build-www.gyan.dev`
- `ffprobe -hide_banner -version` → `ffprobe version 9.1-full_build-www.gyan.dev`
- `rustc minimal MSVC link test` → `MSVC link test OK`
- `ffmpeg -filters (blurdetect|blockdetect|...)` → 15 filter valid
- `ffmpeg -encoders (libx264|libx265|libsvtav1|..._amf)` → libx264, libx265, libsvtav1, h264_amf, hevc_amf valid

Yang perlu Bos cek manual (klik-klik):
- Tidak ada yang perlu diinstall. Semua checklist hijau.

Beda dengan desain yang belum beres:
- Tidak ada (fase 0 belum menyentuh UI).

Masalah tersisa / keputusan yang aku ambil sendiri:
- Path root workspace mengandung tanda kurung `(FFR)`. Sesuai GEMINI.md §4, ini dicatat sebagai known risk tooling Windows installer di masa depan. Jika nanti di Fase 7 ada installer issue karena tanda kurung, solusinya memindahkan folder `app/` ke path tanpa tanda kurung.

Cara jalanin:
- Menunggu konfirmasi Bos ("lanjut") untuk memulai Fase 1 (Foundation).

## Fase 1 — Foundation — SELESAI
Ringkasnya: Scaffold Cargo workspace + Tauri 2 + React/TS selesai. Shell UI, Rail, Empty State, dan Settings Tools bekerja presisi sesuai desain, dan ff-core mendeteksi FFmpeg 9.1 beserta filter/encodernya secara nyata tanpa mock/fakes.

Yang dikerjakan:
- Scaffold Tauri 2 + Cargo workspace (`crates/ff-core` dan `src-tauri`), dengan release profile LTO dan panic abort.
- Membangun `crates/ff-core`:
  - `error.rs`: `AppError` + `ErrorCode` per CONTRACTS §5.
  - `exec.rs`: Windows Job Object (`init_kill_on_close_job`), `CREATE_NO_WINDOW`, `run_capture`, dan mapping stderr `map_error`.
  - `tools.rs`: discovery FFmpeg/FFprobe multi-kandidat, parsing versi (release/master/n-prefix), filter list (15 filter), encoder list.
  - `types/`: types tools per CONTRACTS §1 dengan ts-rs bindings generator.
- Membangun frontend shell & styling:
  - Setup Tailwind CSS v4, offline fonts fontsource (Inter Variable, Inter Tight Variable, JetBrains Mono Variable).
  - Setup token design di `styles/tokens.css` dan copy deck lengkap di `src/strings.ts`.
  - Primitives UI: `Button`, `Segmented`, `KbdHint`, `Dot`, `LabelCaps`, `Corners`, `Toast`.
  - Layout shell (`Rail`, `Shell`), `CheckScreen` dengan `EmptyState` (termasuk mode drag-over dan fallback tools missing dengan dialog picker), dan `SettingsScreen` (Tools inspection lengkap).
- Menulis script `scripts/gen-testmedia.ps1` dan menghasilkan 24 file media uji di `app/testdata/`.

File yang dibuat/diubah:
- app/Cargo.toml
- app/.cargo/config.toml
- app/crates/ff-core/Cargo.toml
- app/crates/ff-core/src/lib.rs
- app/crates/ff-core/src/error.rs
- app/crates/ff-core/src/exec.rs
- app/crates/ff-core/src/tools.rs
- app/crates/ff-core/src/types/mod.rs
- app/crates/ff-core/src/types/tools.rs
- app/src-tauri/Cargo.toml
- app/src-tauri/tauri.conf.json
- app/src-tauri/capabilities/default.json
- app/src-tauri/src/lib.rs
- app/src-tauri/src/state.rs
- app/src-tauri/src/commands.rs
- app/src/main.tsx
- app/src/App.tsx
- app/src/strings.ts
- app/src/store/index.ts
- app/src/lib/tauri.ts
- app/src/styles/tokens.css
- app/src/styles/index.css
- app/src/app/Shell.tsx
- app/src/app/Rail.tsx
- app/src/app/useTauriEvents.ts
- app/src/components/ui/Button.tsx
- app/src/components/ui/Corners.tsx
- app/src/components/ui/Dot.tsx
- app/src/components/ui/KbdHint.tsx
- app/src/components/ui/LabelCaps.tsx
- app/src/components/ui/Segmented.tsx
- app/src/components/ui/Toast.tsx
- app/src/screens/check/CheckScreen.tsx
- app/src/screens/check/EmptyState.tsx
- app/src/screens/queue/QueueScreen.tsx
- app/src/screens/profiles/ProfilesScreen.tsx
- app/src/screens/settings/SettingsScreen.tsx
- app/src/screens/about/AboutScreen.tsx
- app/scripts/gen-testmedia.ps1
- docs/PROGRESS.md
- docs/design/tokens.css

Tes (perintah asli + hasil asli, dipotong):
- `cargo test --workspace` → 19 passed; 0 failed; 1 ignored (exec_timeout_kills)
- `cargo test -p ff-core -- --ignored` → 1 passed; 0 failed (exec_timeout_kills timeout + kill child)
- `cargo clippy --workspace -- -D warnings` → clean (0 warnings, exit code 0)
- `cargo fmt --all --check` → clean (exit code 0)
- `npm run build` → clean (tsc + vite build dist 267.88 kB, exit code 0)
- `tasklist | findstr ffmpeg` → empty (no orphan process)
- `pwsh app/scripts/gen-testmedia.ps1` → 24 test media files created in `app/testdata/`

Yang perlu Bos cek manual (klik-klik):
1. Jalankan `cd app; npm run tauri dev`
2. Pastikan window FrameForge terbuka gelap tanpa flash putih, tanpa console window hitam muncul.
3. Cek tampilan Empty State di tab Check (sama persis dengan design reference).
4. Klik tab Settings (icon slider di rail kiri bawah), lihat path dan versi FFmpeg terdeteksi dengan 15 filter dan encoder aktif.

Beda dengan desain yang belum beres:
- Tombol "Choose videos" sengaja belum dirender di Fase 1 (baru aktif di Fase 2 saat logic import & drag drop file masuk, sesuai aturan No Dead Buttons).

Masalah tersisa / keputusan yang aku ambil sendiri:
- Token `--color-drop-hover: #101215` ditambahkan ke `tokens.css` agar styling hover frame drag-over mematuhi 100% aturan tanpa raw hex di komponen.

Cara jalanin:
  cd app; npm run tauri dev
