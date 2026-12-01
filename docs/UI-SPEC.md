# UI-SPEC — FRAMEFORGE v3 ("quiet luxury", English UI)

This is the build spec for the approved design. It is more exact than LAYOUT.md. When they differ, this file wins; when this file is silent, the reference mockups in `docs/design/reference/` win.

- Tokens: `docs/design/tokens.css` (copy to `app/src/styles/tokens.css`, import once in `main.tsx`).
- Reference markup: `docs/design/reference/Main.dc.html`, `Empty.dc.html`, `Queue.dc.html`. They are a design format, **not** production code. Read them for exact values (sizes, spacing, colors, copy). Re-implement as React + Tailwind components. Do not copy their `<x-dc>`, `<sc-if>`, `<sc-for>` or `DCLogic` constructs.
- Data shown in the mockups (file names, numbers) is sample data. In the app every value comes from Rust (CONTRACTS.md).

Units are CSS px at 100 % Windows scaling. Tauri handles DPI scaling — never multiply by devicePixelRatio yourself.

---

## 0. Global rules

| Rule | Value |
|---|---|
| Body font | Inter 13/1.5, `font-feature-settings: 'tnum' 1, 'cv11' 1` on the root |
| Display font | Inter Tight 300–400, letter-spacing −0.02em |
| Mono font | JetBrains Mono 11–12 px, only for raw technical values (codecs, ratios, sizes in tables, filenames, ffmpeg output) |
| Section label | 11 px, weight 500, uppercase, letter-spacing 0.08em, `--text-muted` |
| Sentence case | Everywhere ("Full specs", "Clear finished"). Only section labels are uppercase (via CSS, not typed in caps) |
| Status color usage | 6 px dot (5 px in dense lists) + short text. Never fill a card/row with a status color. Never color a border with a status color |
| Gold `--gold` | Only: logo, queue-running dot in rail, empty-state "FrameForge" label, step numbers 01/02/03, plan bullets. Nothing else |
| Ivory `--ivory` | Only: primary button, toast, compare handle + line, progress fill, active tab underline, selected sample outline |
| Focus | `outline: 2px solid var(--ivory); outline-offset: 2px` on `:focus-visible` for every interactive element |
| Hover | Interactive rows/buttons without fill: background `--raised` at hover. Filled secondary: `--seg-on`. Primary: `filter: brightness(1.04)` |
| Motion | 120–160 ms ease-out on background, color, transform. Nothing loops except the indeterminate scan bar. Respect `prefers-reduced-motion` |
| Hit size | ≥ 44 px for rail and primary actions; ≥ 26 px only for the compact Fit/100 % toggle and inline text buttons |
| Icons | `lucide-react`, 18 px in rail, 12–14 px inline, stroke 1.6–1.8 |
| Numbers | Use `Intl.NumberFormat('en-US')`. Sizes: `148.6 MB`, `2.31 GB` (1 decimal, base-1000). Bitrate: `20.1 Mbps`, `128 kb/s`. Durations: `0:58`, `4:12`, `1:02:15`; specs table uses `0:58.40` |
| Unknown | The word `Unknown` in `--text-faint`, 12 px, never a dash in data tables (dash only for "not estimated yet" in Estimated size) |

---

## 1. App shell

```
┌ rail 64 ┬──────────────── canvas (radius 16 on the left edge) ────────────────┐
│ bg      │ files 228–248 │ center (flex 999, min 540) │ output 300–336           │
└─────────┴────────────────────────────────────────────────────────────────────┘
```
- Window: default 1360×860, min 1120×720 (`tauri.conf.json` → `width/height/minWidth/minHeight`). Native title bar.
- Root background `--bg`. The canvas area: background `--canvas`, `border-left: 1px solid var(--hairline)`, `border-radius: 16px 0 0 16px`.
- Columns separated by 1 px `--hairline`. Each column scrolls independently (`overflow-y: auto`), the window itself never scrolls.
- No top bar.

### 1.1 Rail
- Width 64, padding 20 top / 16 bottom, items centered, gap 6.
- Logo: 36×36 box, 20 px mark (viewfinder corners + center square) in `--gold`, margin-bottom 22.
- Nav items: 44×44, radius 12, icon 18. States: default color `--text-faint`; hover bg `--raised`; active bg `--raised-2`, icon `--ivory`. Tooltip (native `title`) with the name.
- Order: Check · Queue · Profiles · (spacer) · Settings · About.
- Queue badge: 6 px `--gold` dot at top-right (right 9, top 9) while any job is running. No number.
- Each item is a real `<button>` with `aria-label`; current screen has `aria-current="page"`.

---

## 2. Check screen — Files column

- Padding 24 / 14 / 16. Header row: label `Videos · {count}` + 28×28 add button (radius 8, bg `--raised-2`, plus icon 13). Header padding `0 8px 14px`.
- **File row** (button, full width, radius 12, padding 10, gap 12, align center):
  - Thumb: true orientation. Portrait → 27×48. Landscape → 48×27. Square → 36×36. Radius 5, `object-fit: cover`. Not yet available → 1 px `--line` box.
  - Line 1: file name **without extension**, 13 px 500, ellipsis.
  - Line 2 by state:
    | State | Line 2 |
    |---|---|
    | Probing | "Reading…" muted |
    | Scanning | 2 px track `--line` with fill `--text-muted` at real % + "Scanning · 3 of 6" muted |
    | Ready | "0:58 · 148.6 MB" muted |
    | Error | 6 px `--action` dot + "Not a video file" / "Can't read this file" in `--action`; name in `--text-muted` |
  - Selected: bg `--raised-2`. Hover: bg `--raised`.
  - Right-click or hover shows a remove (x) button 24×24 at the right; also `Delete` key removes the selected file.
- Footer (pinned bottom, padding 0 8): line 1 `6px dot + "FFmpeg 7.1 ready"` (dot `--pass`; missing → `--action` + "FFmpeg not found", clicking opens Settings › Tools). Line 2 "Processed on this PC only" in `--text-faint`, indented 14.

---

## 3. Check screen — Center column

Padding 24 / 32 / 28, vertical gap 22.

### 3.1 Title row
- File name **with extension**, 15 px 500.
- Right: zoom toggle — track `--raised` radius 9 padding 3; two buttons "Fit" / "100%", 26 px tall, padding 0 10, radius 7; selected bg `--seg-on` text `--text`; else transparent `--text-muted`. Keyboard `F` toggles.

### 3.2 Frame viewer
- Height 330 (min 260; grows to 400 when window height ≥ 1000). Radius 14, bg `#060708`, overflow hidden, content centered.
- The frame image keeps its display aspect ratio and fits the height (portrait) or width (landscape). Image is a real PNG/JPEG from Rust (sample frames), shown via `convertFileSrc`.
- 100 % mode: image at native pixel size, draggable to pan (pointer drag), cursor `grab`.
- **Viewfinder corners**: four 14×14 L-shapes, 1 px `#4A4F57`, inset 16.
- Labels (11 px uppercase, letter-spacing 0.08em): top-left inset 40/18 — "Source" (no preview) or "Original" (preview on), `--text-muted`. Top-right — "Result" (Enhance) or "Result · no filters", `--ivory`, only when preview is on.
- Bottom-left: `Sample 2/6 · 0:13` mono 11 muted.
- **Sample strip** (inside viewer, bottom-right inset 40/14): pill bg `rgba(10,11,13,.72)` radius 10 padding 5 gap 5. Six thumbs 20×34 (portrait) or 34×20 (landscape), radius 4, opacity .65; selected opacity 1 + `outline: 1.5px solid var(--ivory); outline-offset: 1px`. Frames used in the current preview get a 3 px ivory dot centered below. Keys `[` `]` step.
- **Compare (preview on)**: processed image stacked on the original, clipped with `clip-path: inset(0 0 0 X%)`. 1 px ivory vertical line at X; round 26 px ivory handle with a ↔ chevron icon (12 px, `#121212`) centered vertically. Drag the handle or use the slider. Arrow keys move 2 %, Shift+Arrow 10 %.
- Under the viewer (only preview on): `<label>` "Compare" muted 12 + `<input type=range>` full width, `accent-color: var(--ivory)`, margin-top −8.

### 3.3 Spec strip
- 6-column grid, `border-top` + `border-bottom` 1 px hairline. Cells padding 14/16, separated by 1 px hairline left borders; first cell padding-left 0.
- Cell = label (11 uppercase muted) / value (Inter Tight 16 400, −0.01em, no wrap) / sub (12 muted, ellipsis).
- Cells and their data (from `MediaInfo`):
  | Label | Value | Sub |
  |---|---|---|
  | Resolution | `display_width × display_height` | Vertical / Horizontal / Square |
  | Aspect | reduced ratio (`9:16`, `16:9`, `4:5`, else `1.85:1`) | "Square pixels" or `SAR 32:27` |
  | Frame rate | `25 fps` (`29.97 fps` keeps 2 decimals when not integer) | Constant / Variable |
  | Video | codec short name (`H.264`, `HEVC`, `AV1`, `VP9`, `ProRes`) | `High · 20.1 Mbps` (`est.` suffix if estimated) |
  | Audio | `AAC` / `Opus` / `None` | `44.1 kHz · Stereo` |
  | Color | `SDR` / `HDR10` / `HLG` | `BT.709 · 8-bit` |
- Any unknown value shows `Unknown` in faint style inside the cell.

### 3.4 Verdict
- Row, space-between, align end, wraps.
- Left (max-width 520): kicker `For {profile.name}` (11 uppercase muted) / headline Inter Tight 26 400 −0.02em / sub 13 muted.
- Headline rules (from `CompatReport`):
  | Condition | Headline | Sub |
  |---|---|---|
  | 0 action, 0 notes | "Ready to upload." | "Every check passed for {profile}." |
  | 0 action, n notes | "Ready to upload, with {n} note(s)." | "Nothing is required. {The note is / The notes are} suggestions." |
  | aspect note on a 16:9 profile with a vertical file | "Uploadable, with {n} notes." | profile-provided `verdict_hint` (e.g. "A vertical video plays with side bars on desktop. Shorts may be the better fit.") |
  | ≥ 1 action needed | "Needs changes before upload." | "{n} required fix(es) for {profile}. Optimize can handle them." |
  | Profile has no verifiable rules (TikTok) | append to sub: "TikTok publishes no official spec for regular uploads. Checks use common conventions." (from profile `verification_notes_short`) |
- Right: three counters, gap 28, right-aligned: number Inter Tight 26 300 (passed `--pass`, notes `--warn`, required `--text`; required turns `--action` when > 0) + label 12 muted ("passed", "notes", "required").

### 3.5 Tabs
- Hairline bottom border, gap 22, margin-top −4. Tabs: "Summary", "Full specs". 38 px tall, no padding, 13 px. Active: text `--text` + 1 px ivory underline (margin-bottom −1). Inactive: `--text-muted`. `role="tablist"`/`tab`/`tabpanel`, arrow keys move between tabs.

### 3.6 Summary tab
Margin-top −8, gap 22.
- **Note row** (grid `18px 1fr auto`, gap 4/12, padding 14/0, bottom hairline):
  - Col 1: 6 px dot (`--warn` for notes, `--action` for action needed), margin-top 7.
  - Row 1: title 13 500 · right: `actual → expected` mono 12 muted, no wrap.
  - Row 2: (empty) · explanation 13 muted · right: source tag 11 uppercase muted ("Official", "Official · unverified", "Community", "App standard").
  - Order: action needed first, then notes in profile rule order, then visual findings.
- **Visual finding row**: same grid; dot is hollow (1 px `--text-muted` ring). Right of row 1: text button "Seen in 4 of 6 samples" (12, `--ivory`, underline offset 3, decoration `#4A4F57`) → selects the first matching sample in the viewer. Right of row 2: confidence ("Low confidence" / "Medium confidence" / "High confidence"). Explanation always starts with what was seen; the first line of the visual section notes "Visual check, not a platform rule." on the first finding.
- **Passed toggle**: text button `● {n} checks passed ⌄` (dot `--pass`, chevron 12 muted, flips when open). Open → wrap of chips: radius 8, bg `--raised`, padding 6/10, 12 px: label muted + value mono.
- **Unpublished line**: 12 muted, from compat `unknown` checks: "Not published by {platform}, so not checked: {labels joined}."
- Empty states: no notes → only the passed toggle (opened by default) and unpublished line. Quality scan still running → a single muted row "Scanning picture quality · 3 of 6" with the 2 px progress track.

### 3.7 Full specs tab
2-column grid, gap 24/40. Groups: File · Video · Audio · Other. Group label (11 uppercase muted, padding-bottom 6). Rows: flex space-between, padding 7/0, bottom hairline; key 13 muted; value mono 12 `--text`. Rotation row reads `90° → 1080 × 1920`. A "Copy all" text button sits at the right of the tab bar only while this tab is active (copies plain text key: value lines).

---

## 4. Check screen — Output column

Padding 24 / 24 / 20, gap 22, flex column; the action buttons stick to the bottom (`margin-top: auto` on the action group).

### 4.1 Destination
- Header: label "Destination" + right text button "All profiles" (12 muted) → Profiles screen.
- Radio list (`role="radiogroup"`), gap 2. Shows the enabled profiles whose `pinned: true` (default pinned: Instagram Reels, TikTok, YouTube Shorts, YouTube). Max 5 rows; others via "All profiles".
- Row (`role="radio"`): flex space-between, gap 12, padding 10/12, radius 10, border 1 px transparent. Left: name 13 500 / context 12 muted ("Organic · 9:16"). Right: status 12 `#C7CBD1` with dot: "Ready" (`--pass`), "1 note" / "N notes" (`--warn`), "N required" (`--action`), "Checking…" (no dot, muted) while compat runs.
- Selected: bg `#1C1F24`, border `#3A3F47`. Hover: bg `--raised`.
- The statuses come from one `check_all_profiles` call per file (CONTRACTS.md), so they are always real. Selecting a row = `check_compat` result already cached → verdict and plan update with no flicker.

### 4.2 Action
- Label "Action". Segmented control: track `--raised` radius 10 padding 3, 3 equal segments "Check" / "Optimize" / "Enhance", each 34 tall radius 8, 12 px; selected bg `--seg-on` text `--text` 500; else transparent `--text-muted`.
- Hint under (12 muted):
  - Check → "Report only. The video is not processed."
  - Optimize → "Fixes only what the destination needs."
  - Enhance → "Cleans the picture first, then optimizes. Preview required."
- Default action: Optimize. If the file is ready with 0 notes → still Optimize, and the plan says "Nothing to change — remux not needed" with Export relabeled "Copy anyway" (secondary style).

### 4.3 Canvas (hidden for Check)
- Header: label "Canvas" + right mono 12 muted target size (`1080 × 1920`, or "set in Advanced" for Custom).
- 6-column grid gap 4. Tile 56 tall, radius 10, bg `--raised`, border 1 px transparent; selected bg `#1C1F24` border `#3A3F47` text `--text`. Inside: ratio glyph (outlined rectangle 1.25 px, radius 2: Orig. 9×16 using the **source** orientation, 16:9 → 16×9, 9:16 → 9×16, 1:1 → 12×12, 4:5 → 11×14, Custom → 12×12 dashed) + label 11 ("Orig.", "16:9", "9:16", "1:1", "4:5", "Custom"). `aria-label` full name ("Keep original 9:16", "Horizontal 16:9", …).
- When the chosen shape differs from the source: line under the grid (12 muted) "Different shape from the source — the frame is kept whole with bars (Fit). Never stretched." plus a compact 3-option control for Fit / Crop / Blur (same segmented style, 30 px tall). Crop adds "Cuts about {n}% of the picture." in `--warn`.
- Custom opens two number inputs (W, H) inline: 40 tall, radius 10, bg `--raised`, border `--line`, mono 12; even numbers 144–4096; invalid → border `--action` + message.

### 4.3b Resolution (hidden for Check) — added 2026-11-29
- Row under the Canvas tiles: label "Resolution" + right mono target size; segmented (30 px) **Auto · HD 1080p · Original**.
- When the plan upscales: muted line "From {from}p. Fits the platform's HD size — a resize can't add real detail." + text button "Add Clean up" when Action isn't Enhance.
- Behavior: PHASE-6C-HD-AND-FIXES.md §2–3.

### 4.4 Clean up (Enhance only)
- Header: label "Clean up" + right "deblock · denoise · sharpen" (12 muted; reflects the actual chain).
- Segmented Low / Medium / High. "Advanced" disclosure (text button) reveals per-step toggles (Deblock, Denoise fast/HQ, Sharpen) — Phase 5.

### 4.5 What will happen (hidden for Check)
- Box: radius 12, bg `--raised`, padding 16, gap 10.
- Label "What will happen". Then 3 bullets (4 px gold dot, 13 px text) generated by Rust `PlanSummary.bullets` — never composed in the frontend. Examples:
  - Remux: "Remux — video and audio copied as is" · "Fast start turned on" · "Picture quality identical to the original"
  - Encode: "Re-encode to H.264, balanced quality" · "Canvas 1920 × 1080, with bars" · "Audio copied, 25 fps kept"
  - Enhance: "Clean up on Low" · "Re-encode to H.264, balanced quality" · "Audio copied, 25 fps kept"
- Divider (1 px `--line`, padding-top 12). Row: "Estimated size" 12 muted ↔ value Inter Tight 18 (`≈ 149 MB`, `≈ 96–132 MB`, or `—` until estimated). Then output filename mono 11 muted, `word-break: break-all`.

### 4.6 Actions (bottom)
- Optional warning line (12 `--warn`): "Preview first — enhancement must be checked on real frames." (Enhance without a current preview).
- **Export** (primary): full width, 48 tall, radius 12, ivory bg, `#121212` text 14 500, flex center gap 12, with key hint `Ctrl ⏎` (mono 11, padding 2/6, radius 5, bg `#E2DCD0`, color `#5B574F`). Disabled: bg `--disabled-bg` text `--text-faint`, hint bg `#1B1E23` color `#6A717B`, `cursor: not-allowed`, `aria-disabled`.
- **Preview** (secondary): 40 tall, radius 12, 1 px `--line`, transparent, 13 px. Label "Preview" → "Preview again" after one exists. While rendering: "Rendering preview… 2 of 4" + disabled.
- Footer line (12 muted, centered): "Saved to {output folder short} · your original is never touched". Click on the folder part opens a folder picker.
- Check action: replaces all of the above with one primary button "Save report".
- `Ctrl Enter` triggers Export when enabled.

### 4.7 Toast
Bottom-center, 28 from bottom, radius 12, ivory bg, `#121212` 13 px, padding 12/16, gap 16: "Added to queue" + underlined link "View". Auto-dismiss 4 s, pauses on hover. `role="status"`.

---

## 5. Empty state (Check with no files)

- Center column replaced by a full-canvas centered stack (gap 44, padding 48/32).
- Drop frame: max-width 760, height 400, radius 20, bg `#0C0E10`, four 28×28 corners (1 px `#3A3F47`, rounded outer corner 6, inset 22). Content centered, gap 18:
  - "FrameForge" 11 uppercase letter-spacing 0.14em `--gold`
  - "Drop a video to begin." Inter Tight 44 300 −0.03em line-height 1.08
  - "See its real specs, how it fits each platform, and get an upload-ready copy — checked again before it's called done." 14 muted, max-width 440
  - Primary button "Choose videos" + `Ctrl O` hint (48 tall, padding 0 22)
  - Formats: "MP4 · MOV · MKV · WEBM · AVI · MPG · 3GP" mono 11 letter-spacing 0.04em faint
- Drag-over (anywhere in the window): corners turn `--ivory`, frame bg `#101215`, headline changes to "Release to add." Leaving restores.
- Steps row (max-width 760, 3 columns, hairline left borders, padding 24): number (Inter Tight 13 gold) / title 13 500 / text 12 muted:
  1. **Check** — "Resolution, frame rate, codec, audio and color — read straight from the file."
  2. **Match** — "YouTube, TikTok, Instagram. Official rules and suggestions kept apart."
  3. **Export** — "A new copy, verified with FFprobe. Remuxed when possible, re-encoded only when needed."
- Footer: lock icon 13 + "Everything runs on this PC. Nothing is uploaded. Your originals are never modified." 12 muted.
- **Tools missing** variant: same frame; headline "FFmpeg is needed first."; sentence states the exact reason ("ffprobe.exe was not found" / "FFmpeg 5.1 is too old — 6.1 or newer is required"); primary "Choose FFmpeg folder"; secondary text button "Where to get it" opens the URL from Settings › Tools. Steps row hidden.

---

## 6. Queue screen

Two columns inside the canvas: list (flex 999, min 560, padding 28/36, gap 28) and detail (380–440, padding 28/28/24, hairline left).

### 6.1 Header
- Left: label "Queue" / headline Inter Tight 26 400: "1 export running" · "{n} exports running" · "Queue is empty" · "All done".
- Right: counters (Inter Tight 22 300 + 12 muted label): waiting · done · failed (failed number `--action` when > 0). Then "Clear finished" (34 tall, radius 10, 1 px `--line`, 12 px) — disabled when nothing is finished.

### 6.2 Job row
Grid `48px 1fr auto`, gap 4/16, padding 18/0, top hairline (last row also bottom hairline). Thumb in true orientation (27×48 / 48×27).
- Row 1: `{name} → {profile}` (name 500, arrow + profile `--text-faint` 400) · right: state.
- Row 2: stage line 12 muted · right: secondary info mono 12 muted.
- By state:
  | State | Right of row 1 | Row 2 left | Row 2 right | Extra |
  |---|---|---|---|---|
  | Queued | "Waiting" 12 muted | plan summary ("Remux · copied as is · 3840 × 2160") | — | "Remove" text button |
  | Preparing | "Preparing" | same | — | indeterminate 2 px bar |
  | Encoding | percent Inter Tight 20 300 | "Encoding · Clean up Low · H.264 · CPU" | `1.9× · about 0:21 left` (ETA only after speed measured) | 2 px track `--line` + ivory fill; "Cancel" outline button 30 tall |
  | Validating | "Checking output" | same | — | full bar |
  | Done | dot `--pass` + "Verified" | "Resize 720 → 1080 · H.264 · 41.8 MB" | relative time "2 min ago" | selectable |
  | Done with notes | dot `--warn` + "Verified with notes" | same | same | selectable |
  | Failed | dot `--action` + "Failed" in `--action` | one-line cause | relative time | selectable |
  | Cancelled | "Cancelled" muted | "Partial file removed" | relative time | "Retry" text button |
- Selected (Done/Failed): bg `--raised`, radius 12, padding 18/16, margin 0 −16, no hairlines. Whole row is a `<button>`.
- Empty queue: centered muted text "Exports you start appear here." + text button "Go to Check".

### 6.3 Detail panel
Default: the most recently finished job. Nothing finished → panel shows "Select a finished export to see its report." centered muted.

**Report (Done):**
- Label `Report · {name}` / headline Inter Tight 24: "Passed all 12 checks." or "Passed 11 of 12 checks." / "Re-inspected with FFprobe after export." 12 muted.
- In → out table: grid `92px 1fr 16px 1fr`, rows padding 9/0 bottom hairline; key 12 muted; before mono 12 muted; arrow `#4A4F57`; after mono 12 `--text`. Rows: Resolution, Codec, Frame rate, Audio, Size (+ Filters when used, Encoder when HW or fallback happened).
- Checks: 2-column grid gap 10/16, each `5px dot + label` 12 `#C7CBD1` (dot color by result).
- Note card (only when there is one): radius 12, bg `--raised`, padding 14/16, 12 `#C7CBD1`. E.g. "Scaled 720 → 1080 with a resize. The size now fits TikTok, but no real detail was added."
- Bottom: "Save report" (outline) + "Show in folder" (primary), 44 tall, 2 columns gap 8.

**Failure (Failed):**
- Label `Failed · {name}` / headline = mapped plain cause (Inter Tight 24), e.g. "The output drive ran out of space." / sub 12 muted: "Stopped at 81%. The partial file was deleted. Your original is safe."
- Facts table (key/value rows, same style), e.g. Needed ≈ 2.4 GB · Free on D: 0.4 GB (`--action`) · Folder D:\Exports.
- `<details>` "FFmpeg output" → `<pre>` mono 11 on `--bg`, radius 8, padding 12, last 20 stderr lines.
- Bottom: context action (outline: "Change folder" / "Choose another encoder" / "Open settings") + primary "Retry".

---

## 7. Profiles, Settings, About (same language, not mocked)

Build these with the same components; no new visual ideas.
- **Profiles:** title "Profiles" (Inter Tight 26). List rows like job rows: name 500 → context muted; right: "v1 · verified Nov 23, 2026" mono 12 muted + toggle (enabled) + pin star (pinned to Destination). Row click → detail panel: rules table (rule · value · status · source) + sources as links (`openUrl`) + verification notes. Header actions: "Import profile", "Export", "Reset built-ins". Invalid imports listed at top as action-colored dot rows with the parse error.
- **Settings:** approved design in `docs/design/screens/09-settings-general.png`, `10-settings-performance.png`, `11-settings-enhancement.png`, `12-settings-tools.png` and `docs/design/reference/Settings.dc.html`. Sub-nav column (title + sub-line per section, 1 px ivory bar on the active one, "Open log folder" and "Reset all settings…" at the bottom); content max-width 720 with kicker, Inter Tight 26 title and a save-status line; **rows, not cards** (grid `1fr auto`, padding 18/0, hairline bottom, label 13/500 + helper 12 muted, control right); controls = segmented, stepper, 36×20 switch, path rows (mono path + Open + Change…), encoder radio list with test status. Behavior and validation: PHASE-6B-SETTINGS.md Steps 3–7.
- **About:** logo + "FrameForge" Inter Tight 26 + version mono; "Video quality checker & optimizer. Not a video editor."; local-only statement; components table (FFmpeg version + license, Tauri, etc.); "View licenses" opens an in-app scroll panel.

---

## 8. Copy deck (all user-facing strings)

Put these in `src/strings.ts` exactly. Dynamic parts use template functions.

```ts
export const S = {
  nav: { check: 'Check', queue: 'Queue', profiles: 'Profiles', settings: 'Settings', about: 'About' },
  files: { header: (n: number) => `Videos · ${n}`, add: 'Add videos', reading: 'Reading…',
    scanning: (d: number, t: number) => `Scanning · ${d} of ${t}`, notVideo: 'Not a video file',
    unreadable: "Can't read this file", toolsReady: (v: string) => `FFmpeg ${v} ready`,
    toolsMissing: 'FFmpeg not found', localOnly: 'Processed on this PC only' },
  viewer: { source: 'Source', original: 'Original', result: 'Result', resultNoFilters: 'Result · no filters',
    sample: (i: number, n: number, t: string) => `Sample ${i}/${n} · ${t}`, compare: 'Compare', fit: 'Fit', full: '100%' },
  strip: { resolution: 'Resolution', aspect: 'Aspect', fps: 'Frame rate', video: 'Video', audio: 'Audio', color: 'Color',
    vertical: 'Vertical', horizontal: 'Horizontal', square: 'Square', squarePixels: 'Square pixels',
    constant: 'Constant', variable: 'Variable', none: 'None', unknown: 'Unknown', est: 'est.' },
  verdict: { for: (p: string) => `For ${p}`, ready: 'Ready to upload.',
    readyNotes: (n: number) => `Ready to upload, with ${n} note${n === 1 ? '' : 's'}.`,
    uploadable: (n: number) => `Uploadable, with ${n} notes.`, needs: 'Needs changes before upload.',
    subAll: (p: string) => `Every check passed for ${p}.`,
    subNotes: (n: number) => `Nothing is required. ${n === 1 ? 'The note is a suggestion.' : 'The notes are suggestions.'}`,
    subNeeds: (n: number, p: string) => `${n} required fix${n === 1 ? '' : 'es'} for ${p}. Optimize can handle them.`,
    passed: 'passed', notes: 'notes', required: 'required' },
  tabs: { summary: 'Summary', specs: 'Full specs', copyAll: 'Copy all' },
  summary: { passed: (n: number) => `${n} checks passed`, seenIn: (a: number, b: number) => `Seen in ${a} of ${b} samples`,
    visualNote: 'Visual check, not a platform rule.', conf: { low: 'Low confidence', medium: 'Medium confidence', high: 'High confidence' },
    unpublished: (p: string, list: string) => `Not published by ${p}, so not checked: ${list}.`,
    src: { official: 'Official', officialUnverified: 'Official · unverified', community: 'Community', app: 'App standard' } },
  output: { destination: 'Destination', allProfiles: 'All profiles', ready: 'Ready',
    notes: (n: number) => `${n} note${n === 1 ? '' : 's'}`, required: (n: number) => `${n} required`, checking: 'Checking…',
    action: 'Action', check: 'Check', optimize: 'Optimize', enhance: 'Enhance',
    hint: { check: 'Report only. The video is not processed.', optimize: 'Fixes only what the destination needs.',
      enhance: 'Cleans the picture first, then optimizes. Preview required.' },
    canvas: 'Canvas', custom: 'Custom', setInAdvanced: 'set in Advanced',
    shapeDiffers: 'Different shape from the source — the frame is kept whole with bars (Fit). Never stretched.',
    cropCuts: (n: number) => `Cuts about ${n}% of the picture.`, fit: 'Fit', crop: 'Crop', blur: 'Blur',
    cleanUp: 'Clean up', low: 'Low', medium: 'Medium', high: 'High',
    plan: 'What will happen', estimate: 'Estimated size',
    previewFirst: 'Preview first — enhancement must be checked on real frames.',
    export: 'Export', preview: 'Preview', previewAgain: 'Preview again',
    rendering: (a: number, b: number) => `Rendering preview… ${a} of ${b}`,
    savedTo: (f: string) => `Saved to ${f} · your original is never touched`,
    saveReport: 'Save report', nothingToChange: 'Nothing to change', copyAnyway: 'Copy anyway' },
  toast: { added: 'Added to queue', view: 'View' },
  empty: { brand: 'FrameForge', title: 'Drop a video to begin.', release: 'Release to add.',
    body: "See its real specs, how it fits each platform, and get an upload-ready copy — checked again before it's called done.",
    choose: 'Choose videos', formats: 'MP4 · MOV · MKV · WEBM · AVI · MPG · 3GP',
    steps: [
      ['Check', 'Resolution, frame rate, codec, audio and color — read straight from the file.'],
      ['Match', 'YouTube, TikTok, Instagram. Official rules and suggestions kept apart.'],
      ['Export', 'A new copy, verified with FFprobe. Remuxed when possible, re-encoded only when needed.'] ],
    local: 'Everything runs on this PC. Nothing is uploaded. Your originals are never modified.',
    toolsTitle: 'FFmpeg is needed first.', chooseFfmpeg: 'Choose FFmpeg folder', whereToGet: 'Where to get it' },
  queue: { title: 'Queue', running: (n: number) => `${n} export${n === 1 ? '' : 's'} running`, emptyTitle: 'Queue is empty',
    allDone: 'All done', waiting: 'waiting', done: 'done', failed: 'failed', clear: 'Clear finished',
    sWaiting: 'Waiting', sPreparing: 'Preparing', sChecking: 'Checking output', sVerified: 'Verified',
    sVerifiedNotes: 'Verified with notes', sFailed: 'Failed', sCancelled: 'Cancelled', partialRemoved: 'Partial file removed',
    cancel: 'Cancel', remove: 'Remove', retry: 'Retry', left: (t: string) => `about ${t} left`,
    emptyBody: 'Exports you start appear here.', goCheck: 'Go to Check',
    pick: 'Select a finished export to see its report.',
    report: (n: string) => `Report · ${n}`, passedAll: (n: number) => `Passed all ${n} checks.`,
    passedSome: (a: number, b: number) => `Passed ${a} of ${b} checks.`, reinspected: 'Re-inspected with FFprobe after export.',
    failedLabel: (n: string) => `Failed · ${n}`, ffmpegOutput: 'FFmpeg output', showInFolder: 'Show in folder', changeFolder: 'Change folder' },
};
```

Error headlines (map from `AppError.code`, CONTRACTS.md §5):
| Code | Headline | Sub |
|---|---|---|
| DiskFull | The output drive ran out of space. | Stopped at {p}%. The partial file was deleted. Your original is safe. |
| PermissionDenied | FrameForge can't write to this folder. | Choose another output folder and retry. |
| EncoderFailed | The {encoder} encoder failed to start. | Retried on CPU: {result}. |
| NotAVideo | This file isn't a video. | It may be renamed or damaged. |
| Unreadable | This file can't be read. | {first ffprobe error line} |
| ToolsMissing | FFmpeg is needed first. | {which file} was not found. |
| ToolsTooOld | FFmpeg {v} is too old. | Version 6.1 or newer is required. |
| Internal | Something went wrong. | {message} — details are in the log. |

---

## 9. Fidelity checklist (run before reporting any UI phase)

Open the app, put a screenshot next to the matching reference, and confirm:
1. Rail 64 px, canvas rounded on the left, no top bar.
2. Only ivory for primary/active, gold only in the allowed spots, status colors only as dots + text.
3. Inter / Inter Tight / JetBrains Mono load offline (unplug network and restart once).
4. Spec strip is one hairline row of 6 cells; verdict headline uses Inter Tight 26.
5. Destination rows show real per-profile statuses.
6. Every string matches §8 exactly (grep for any literal string in components → must be zero).
7. Keyboard: Tab order left → center → right; focus ring visible everywhere; `Ctrl O`, `Ctrl Enter`, `[`, `]`, `F` work.
8. At 1120×720 nothing overlaps; columns scroll, window doesn't.
