# PHASE 6H — UI crash + UI polish (audit round 3)

> Audit by Claude, 2026-12-12, after Gemini finished 6G.
> New this round: for the first time the **real React UI was run and clicked** (Vite dev server + headless
> Chrome, with the Tauri backend replaced by a mock that returns real engine data made with `frameforge-cli`
> from Bos's 26 test videos). Plus a React hooks lint over `src/`. Findings marked **REPRODUCED** were seen
> in the browser.

Read first: `GEMINI.md` → this file.

## Backend and CLI: all green (6G verified)

- `cargo test --workspace` (186 core + 7 CLI + 2 app), `-- --ignored` 9/9 with real media, `audit_repro` 5/5.
- `cargo clippy --workspace --all-targets -D warnings` and `cargo fmt --check` clean.
- G2 verified: no CLI resource in base config; workspace builds and tests with **no** `frameforge-cli.exe` present.
- G3: 4K → YouTube dry-run = 3840×2160. G4: long emoji name ends with `_tiktok-vertical_1080x1920.mp4`.
  G5: `--json` stderr empty. G6: damaged file → "This file looks damaged or incomplete." exit 2. G7 texts OK.
- G1: lock order in `build_plan` / `build_batch_plan` now settings → tools → profiles. (The test and the
  lock-order comment asked for in G1 were not added; see H9.)

---

## H1 (P0) The whole window goes blank when a file's report arrives — REPRODUCED

`src/screens/check/SummaryTab.tsx:43`: `useState(...)` is called **after** the early return
`if (!profile || !report) return …Checking…`. First render (no report yet) runs 9 hooks, the next render
(report arrived) runs 10 → React throws "Rendered more hooks than during the previous render".
There is no error boundary, so React unmounts everything: **blank dark window**.
It happens every time a file is selected and its report comes back after the first paint (normal flow:
`check_compat` is async), and also when switching to a file whose report is not loaded yet
("Rendered fewer hooks").

Fix: move every hook above the early return:
```tsx
const [passedOpenState, setPassedOpen] = useState<boolean | null>(null);
if (!profile || !report) { return …checking… }
const passedOpen = passedOpenState ?? noteChecks.length === 0;
```
Also reset `passedOpenState` to `null` when `report.profile_id` or the file changes (`key={file.id + profile.id}`
on `<SummaryTab>` in `CheckScreen.tsx:214` is the simplest).

## H2 (P1) Same mistake in CanvasSection (latent today)

`src/screens/check/CanvasSection.tsx:59–61`: three `useState` after `if (exportSettings.action === 'check') return null;`.
Today the parent hides the section in Check mode so it doesn't crash, but any layout change will make it crash
the same way. Move the three `useState` above the early return.

## H3 (P1) No error boundary

Any render error = blank window with no way back. Add `src/app/ErrorBoundary.tsx` around `<Shell/>` in `App.tsx`:
shows "Something went wrong in this screen." + buttons **Reload** (`location.reload()`) and **Open log folder**,
and logs the error + component stack with `console.error` (it ends in the WebView log). Keep the design tokens.

## H4 (P1) Guard so hooks bugs can't come back

1. Add `eslint` 9 + `typescript-eslint` + `eslint-plugin-react-hooks` (devDependencies) and
   `eslint.config.js` with `react-hooks/rules-of-hooks: error`, `react-hooks/exhaustive-deps: warn`.
   Script `"lint": "eslint src"`. Run it in `npm test` (`"test": "eslint src && vitest run"`).
2. Add `@testing-library/react` + `jsdom` and `src/screens/check/SummaryTab.test.tsx`: render `<SummaryTab/>`
   without `report`, then `rerender` with a real `CompatReport` (make one with
   `frameforge-cli check testdata/h264_720p25.mov -p tiktok-vertical --json > src/test/report.json`), expect no throw and the
   verdict text visible. Same for `CanvasSection` switching action `optimize → check → optimize`.

## H5 (P2) Performance page lists CPU encoders as "Hardware accelerated (cpu)" — REPRODUCED

`SettingsScreen.tsx:702` maps **all** `tools.encoders`, including `libx264`, `libx265`, `libsvtav1`
(`kind: cpu`). They show as "Hardware accelerated (cpu) · Untested" and can never be selected.
Filter `enc.kind !== 'cpu'` in that list. If no hardware encoder exists, show one muted line
"No hardware encoder found on this PC."
Also `S.settings.tools.hwLastTested` ("Last tested today…") is shown even when nothing was tested: show it only
when at least one hardware encoder has `smoke_test` Passed/Failed, else "Not tested yet."

## H6 (P2) Profiles: rules table cut off on the right — REPRODUCED

At 1360 px (and worse at the 1120 px minimum) the "Source" column of the rules table is clipped
("SOUI…", "offici…"). Make the table fit: `table-fixed w-full`, give Rule 40 %, Expected 30 %, Status 15 %,
Source 15 %, allow wrapping, or wrap it in `overflow-x-auto`. Also:
- header shows `Schema v1 (v1)` → show `Schema v1` once;
- Source shows the raw id `app_default` → use the same labels as the Summary tab (Official / Community / App default).

## H7 (P2) Spec strip overlaps at the minimum window size — REPRODUCED

At 1120×720 the strip under the viewer overlaps ("1280 × 720" runs into "16:9") and every sub-line is cut
("Horizo…", "Sq…", "Co…", "Hig…", "48 …", "BT.…"). Use `grid grid-cols-6` with `min-w-0` per cell and a
`title` tooltip with the full text; under 1280 px drop the sub-line or switch to 3 columns × 2 rows.

## H8 (P2) Queue: selected row is shifted

The selected job row loses its left padding (thumbnail at x 85 instead of 101, status text touches the column edge).
Use the same padding for selected and normal rows; the selected style should only change background/border.

## H9 (P2) Small things

1. `CheckScreen.tsx:75–101`: plan requests can finish out of order. Fast file switching can show the previous file's
   plan. Keep a request counter (`useRef`) and ignore stale responses.
2. `Viewer.tsx:67` effect dependency warning: depend on `activeSample` (or its index + path) correctly.
3. G1 leftovers: add the lock-order comment at the top of `src-tauri/src/commands.rs`
   ("settings → tools → profiles → compat_cache; never take an earlier lock while holding a later one") and the
   small tokio test from 6G (two tasks, 1000 loops, finishes under a timeout).

## Acceptance

1. `npm run lint` → 0 errors (warnings fixed or justified in a comment).
2. `npm test` → all pass incl. the new SummaryTab and CanvasSection tests.
3. `npm run tauri dev`: add 5 videos, click through them quickly, switch Check/Optimize/Enhance, open every
   Settings section, Profiles, Queue, About, at 1360×860 and at 1120×720 → never a blank window, no clipped table,
   no overlapping text. Take 6 screenshots and put them in `docs/design/screens/after-6H/`.
4. Rust side unchanged and still green (`cargo test --workspace`).
5. `PROGRESS.md`: row `6H | UI crash + polish | ✅ SELESAI`, log in Indonesian (H1–H9).

## Do not

- Don't change the design language, copy (except texts named here) or any Rust logic except H9.3.
