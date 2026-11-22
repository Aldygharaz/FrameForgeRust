# PHASE 6 — Batch, settings, polish, performance

**Goal:** the whole workflow is smooth with many files, every screen is finished, and the app meets the performance budget with measured numbers.
**Read first:** PLAN Phase 6, PRD §13, §15, §19, CONTRACTS (settings), UI-SPEC §7, §9, PLAYBOOK §4.

---

## Step 1 — Batch

- Files column: Ctrl/Shift multi-select. When > 1 file is selected, the Output column shows "{n} videos selected" (Inter Tight 18) + Destination + Action + Canvas + plan summary per file as a compact list ("3 remux · 1 encode"), and Export queues one job per file. Files that would fail planning are listed with the reason and skipped.
- Variants: in the Destination list, `Shift`+click toggles extra destinations (checkbox look, same row style); Export then queues one job per (file × destination). The plan box lists each output name.
- Queue keeps working with 1–3 concurrent jobs (setting). A corrupt input in the batch fails alone.

## Step 2 — Settings screen (UI-SPEC §7)

Sections and controls (all persisted via `save_settings`, applied immediately):
- **General:** Theme (Dark / Light / System), Output folder, Replace existing outputs (toggle, off), Cache folder.
- **Performance:** Encoder (Auto = CPU / each passing HW encoder), Max concurrent exports (1–3), CPU thread limit (0 = auto → `-threads` omitted), Cache limit (GB), "Clear cache ({size})" with confirm.
- **Enhancement:** Default action (Optimize), Preview frames (4).
- **Tools:** paths, versions, configuration chips, filters ✓/✕, encoders with smoke-test results, "Re-test encoders", "Choose FFmpeg folder".

## Step 3 — Light theme

`data-theme` on `<html>` from settings (System → `matchMedia('(prefers-color-scheme: dark)')` + listener). Tokens already define light values. Check contrast of muted/faint text on light canvas (≥ 4.5:1). Primary button becomes ink with ivory text.

## Step 4 — About screen (UI-SPEC §7)

Version from `getVersion()` (`@tauri-apps/api/app`), FFmpeg version, component list with licenses (from THIRD_PARTY_LICENSES draft), local-only statement.

## Step 5 — Errors everywhere

Every `AppError` the UI can receive maps to UI-SPEC §8 headlines. Add a global error toast for command failures that don't belong to a file/job ("Couldn't save settings." + detail in log). No raw Rust/FFmpeg text in headlines.

## Step 6 — Keyboard and accessibility pass

Shortcuts: `Ctrl O`, `Ctrl Enter`, `Delete`, `[` `]`, `F`, `Ctrl 1–5` switch screens (Check, Queue, Profiles, Settings, About). Focus order left → center → right; visible focus ring on everything; radiogroup/tablist arrow-key behavior; every icon button has `aria-label`.

## Step 7 — Performance budget (PRD §19)

`app/scripts/measure-ram.ps1` — sums private working set of FrameForge and all descendants (WebView2 included):
```powershell
param([string]$Name = "FrameForge")
$all = Get-CimInstance Win32_Process
$root = $all | Where-Object { $_.Name -like "$Name*.exe" } | Select-Object -First 1
if (-not $root) { throw "FrameForge is not running" }
$ids = New-Object System.Collections.Generic.List[int]
$queue = New-Object System.Collections.Generic.Queue[int]
$queue.Enqueue([int]$root.ProcessId)
while ($queue.Count -gt 0) {
  $id = $queue.Dequeue(); $ids.Add($id)
  $all | Where-Object { $_.ParentProcessId -eq $id } | ForEach-Object { $queue.Enqueue([int]$_.ProcessId) }
}
$perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains [int]$_.IDProcess }
$mb = [math]::Round((($perf | Measure-Object WorkingSetPrivate -Sum).Sum) / 1MB, 1)
"$Name process tree: $($ids.Count) processes, private working set $mb MB"
```
Measure and record in `docs/TESTING.md` (device, Windows version, numbers):
- idle with 1 file loaded (target ≤ 150 MB, excluding FFmpeg),
- during a 10-minute export (app tree only; FFmpeg listed separately),
- cold start → interactive (log timestamps, target ≤ 1.5 s),
- `vite build` gzipped JS size (≤ 250 KB),
- probe time per file.
Over budget → find the cause (devtools memory snapshot, React Profiler, oversized images over IPC) and fix, or explain precisely why not.

## Step 8 — Fidelity pass

Run UI-SPEC §9 on every screen; take screenshots at 1360×860 and 1120×720 and list remaining differences vs `docs/design/screens/` in the report.

## Tests to write
`settings_roundtrip`, `settings_defaults`, `error_headline_mapping` (every ErrorCode has a headline), `batch_plan_mixed`, `batch_one_corrupt_continues` (ignored, 10 files × 2 profiles), vitest for theme resolution and shortcut handling.

## Bos manual check
Import 20 files, queue 3 destinations each, switch theme mid-run, scroll the queue — UI stays smooth; numbers from measure-ram.ps1 reported.

## Done when
All tests pass, performance numbers recorded (honestly, even if over budget), fidelity differences listed, self-review ticked, report written, stop.
