# LAYOUT — FRAMEFORGE UI

Feel: a premium pro media utility. Dark, calm, dense with real data, almost no decoration. Think "instrument panel", not "editor". Every element is functional; no marketing copy, no illustrations, no emoji.

---

## 1. Design tokens

Put these in `src/styles/tokens.css` as CSS variables and map them in Tailwind config. Components use tokens only — no raw hex in components.

> **Design direction v3 — "quiet luxury", English UI (approved mockup: claude.ai/artifact/P1hLtYkuyLtup25ZrQwirG).** Near-monochrome. The primary action is **ivory**, not a color. Gold appears only in tiny details (logo, step numbers, plan bullets, queue dot). Hairlines instead of boxes, generous space, verdict first and details later. Where this doc and the mockup disagree, the mockup wins.

### Color (dark, default)
| Token | Value | Use |
|---|---|---|
| `--bg` | `#0A0B0D` | window + icon rail background |
| `--canvas` | `#0F1114` | main content area (rounded 16 px on its left edge, sits beside the rail) |
| `--raised` | `#15181C` | cards, segmented-control track, plan box, selected row |
| `--raised-2` | `#17191D` | active nav item, selected file |
| `--seg-on` | `#2A2E35` | selected segment inside a segmented control |
| `--hairline` | `#1B1E23` | dividers (1 px) |
| `--line` | `#23272D` | outlines on secondary buttons/inputs |
| `--text` | `#ECEDEE` | primary text |
| `--text-muted` | `#8D939C` | labels, secondary (≥ 4.5:1 on canvas) |
| `--text-faint` | `#7D848E` | "Unknown", inactive icons (≥ 4.5:1) |
| `--ivory` | `#EFEAE0` | primary button, slider handle, progress fill, active tab underline, toast |
| `--ivory-ink` | `#121212` | text on ivory |
| `--gold` | `#C9A96E` | brand detail only — never for buttons or status |
| `--pass` | `#5DB88A` | Pass |
| `--warn` | `#E2A64F` | Note / Warning |
| `--action` | `#E5675A` | Action needed / Failed |
| `--disabled` | `#23272D` bg / `#7D848E` text | disabled primary button |

Status colors appear only as 5–6 px dots and short status text — never filled areas or colored borders.

Light theme (Phase 6): bg `#F4F2EE`, canvas `#FFFFFF`, raised `#F3F1EC`, hairline `#E7E3DB`, text `#141414`, muted `#5E636B`, primary button = `#141414` with ivory text.

### Type
- UI font: **Inter** (bundle via `@fontsource-variable/inter`, no CDN — app is offline). Enable `font-feature-settings: 'tnum'`.
- Display font: **Inter Tight** (`@fontsource-variable/inter-tight`) weight 300–400, letter-spacing −0.02em, for verdict headlines (26 px), big counters (22–26 px), spec-strip values (16 px), the empty-state headline (40 px, weight 300).
- Raw technical values: **JetBrains Mono** 11–12 px.
- Scale: 11 (uppercase labels, letter-spacing 0.08em, muted) · 12 (secondary) · 13 (body) · 15 (file title) · 16/18/22/26/40 display.

### Space, shape, motion
- 4 px grid. Center column padding 24×32. Side panels padding 24. Sections separated by 22–28 px of space, not boxes.
- Radius: 8 (segments, small buttons) · 10–12 (cards, buttons, inputs) · 14 (frame viewer) · 16 (canvas edge) · 20 (empty-state drop frame).
- Signature motif: **viewfinder corners** (thin L-shaped corner marks) on the frame viewer and the empty-state drop area — and in the logo.
- Shadows: none in dark; borders do the work.
- Motion: 120–160 ms ease-out for hover/expand only. No bouncing, no shimmer loaders — use a thin indeterminate bar only when duration is truly unknown.
- Icons: `lucide-react`, 16 px, stroke 1.75.

### Window
- Default 1360 × 860, minimum 1120 × 720. Custom title bar is **not** required — use the native frame.

---

## 1b. v3 screen structure (summary of the approved mockup — English UI)

**Check screen, center column top to bottom:** file name + a small **Fit / 100%** zoom toggle → frame viewer (viewfinder corners, labels "Source" / "Original" · "Result", sample strip of 6 frames floating bottom-right inside the viewer, before/after split with a round ivory handle after preview, "Compare" slider under it) → **spec strip** (6 cells in one hairline row: Resolution · Aspect · Frame rate · Video · Audio · Color — label / value / sub-value) → **verdict** for the selected destination (kicker "For Instagram Reels", headline "Ready to upload, with 2 notes.", one-line sub, counters passed / notes / required) → tabs **Summary | Full specs**. Summary lists only notes (title, actual → expected in mono, one-line explanation, source tag "Official" / "App standard") plus visual findings (hollow dot, "Seen in 4 of 6 samples" link jumps to that frame, confidence), then a collapsed "N checks passed" toggle that opens chips, then one muted line naming what that platform doesn't publish.

**Right panel:**
1. **Destination** — a radio list of the enabled profiles, each row showing name, context ("Organic · 9:16") and its own readiness status ("1 note", "2 notes"). This doubles as an at-a-glance "how does this file fit every platform" view; selecting a row re-runs compat and updates the verdict. "All profiles" link opens the full list.
2. **Action** — 3-segment Check / Optimize / Enhance + one-line hint.
3. **Canvas** — 6 tiles with tiny ratio glyphs (Orig., 16:9, 9:16, 1:1, 4:5, Custom), target size at the right of the label.
4. **Clean up** strength (Enhance only).
5. **What will happen** — 3 plain bullets, estimated size, and the exact output filename in mono.
6. Full-width ivory **Export** with a `Ctrl ⏎` key hint, outline **Preview** below, muted line "Saved to Videos\FrameForge · your original is never touched".

**Files column:** compact rows (thumb in true orientation, name without extension, duration · size or one status line). Bottom: "FFmpeg 7.1 ready" + "Processed on this PC only". No top bar.

**Empty state:** viewfinder-cornered drop frame, gold "FRAMEFORGE" label, 44 px light headline "Drop a video to begin.", one sentence, ivory "Choose videos" with `Ctrl O` hint, formats in mono; three steps 01 Check · 02 Match · 03 Export; local-only line.

**Queue:** headline "1 export running" + counters waiting / done / failed; jobs as hairline rows (thumb, name → destination, stage line, big light percent, 2 px ivory progress). Finished and failed rows are selectable; the right panel shows either the **report** ("Passed all 12 checks.", in → out table, 2-column check list, honest note) or the **failure** (plain cause, numbers like needed vs free space, collapsible FFmpeg output, Change folder + Retry).

Keyboard: `Ctrl O` add videos, `Ctrl Enter` export, `[` `]` previous/next sample, `F` toggles Fit/100%.

The ASCII wireframes below are the v1 structure; keep their behavior rules, follow v3 for look, arrangement and copy.

## 2. App shell

```
┌────┬──────────────────────────────────────────────────────────────────────────┐
│ ◆  │  Check                                              FFmpeg 7.1 ● ready   │  ← top bar 48px
│    ├──────────────────────────────────────────────────────────────────────────┤
│ ▣  │                                                                          │
│ ≡  │                         (active screen)                                  │
│ ⌘  │                                                                          │
│    │                                                                          │
│ ⚙  │                                                                          │
│ ⓘ  │                                                                          │
└────┴──────────────────────────────────────────────────────────────────────────┘
 56px icon rail: Check · Queue (badge = running jobs) · Profiles · Settings · About
```
- Rail icons have tooltips; active = accent 2 px left bar + accent icon.
- Top bar right: tools status chip. Click → Settings › Tools. If tools missing: red dot + "FFmpeg not found".

---

## 3. Check screen — empty state

```
┌──────────────────────────────────────────────────────────────────────────┐
│                                                                          │
│              ┌ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┐                 │
│                                                                          │
│              │          Drop videos here                │                │
│                    MP4 · MOV · MKV · WebM · AVI · MPG · 3GP              │
│              │                                          │                │
│                            [ Browse files ]                              │
│              └ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ─ ┘                 │
│                                                                          │
│            Files are processed on this computer. Nothing is uploaded.    │
└──────────────────────────────────────────────────────────────────────────┘
```
- Dashed border `--border`; on drag-over the border becomes `--accent` and the zone brightens slightly.
- The whole window accepts drops on every screen; dropping while on another screen switches to Check.
- Tools-missing state replaces this with one blocker card: reason + [Choose ffmpeg folder].

---

## 4. Check screen — working state (the main screen)

```
┌───────────────────┬──────────────────────────────────────────────┬─────────────────────────┐
│ FILES (3)   [+]   │  clip_final.mp4                    1920×1080 │  OUTPUT                 │
│                   │  ┌────────────────────────────────────────┐  │                         │
│ ┌───────────────┐ │  │                                        │  │  Profile                │
│ │▌[thumb] clip_ │ │  │                                        │  │  [YouTube · Standard ▾] │
│ │  final.mp4    │ │  │          FRAME VIEWER                  │  │                         │
│ │  0:48 · 62 MB │ │  │   (single frame, or before│after       │  │  Action                 │
│ │  ● Needs chg  │ │  │    slider when preview exists)         │  │  ( ) Analyze only       │
│ └───────────────┘ │  │                                        │  │  (•) Optimize           │
│ ┌───────────────┐ │  │                                        │  │  ( ) Enhance + optimize │
│ │ [thumb] b.mov │ │  └────────────────────────────────────────┘  │                         │
│ │  1:12 · 410MB │ │  [▫][▫][▫][▫][▫][▫]  sample frames  ◐ 1/4    │  Canvas                 │
│ │  ◌ scanning…  │ │                                              │  [Keep][16:9][9:16]     │
│ └───────────────┘ │  READINESS  ● Ready with warnings            │  [1:1][4:5][Custom]     │
│ ┌───────────────┐ │  VISUAL     ● Minor issues                   │  Fit  [Fit ▾]           │
│ │ ✕ notes.mp4   │ │                                              │  Size 1920 × 1080       │
│ │ Can't read    │ │  ┌ Specs ─┬ Compatibility ─┬ Visual ─────┐   │                         │
│ └───────────────┘ │  │                                        │   │  Enhancement [Off ▾]   │
│                   │  │   (tab content — see §5)               │   │                         │
│                   │  │                                        │   │  Quality [Balanced ▾]  │
│                   │  │                                        │   │  Codec   H.264 · MP4   │
│                   │  └────────────────────────────────────────┘   │  Audio   Copy (AAC)    │
│                   │                                              │                         │
│                   │  RECOMMENDATION                               │  Folder ~/Videos/Fra… [⋯]│
│                   │  Keep 16:9. Fix faststart with a remux —      │  Est. ≈ 55–75 MB        │
│                   │  no re-encode needed.                         │                         │
│                   │                                              │  [ Preview ]  [ Export ]│
└───────────────────┴──────────────────────────────────────────────┴─────────────────────────┘
   280px                         flexible                                 320px
```

### Left — Files list
- Card: 64×36 thumb, name (truncate middle), duration · size, status line with dot:
  `◌ Reading…` → `◌ Scanning quality…` (thin progress) → `● Ready` / `● Ready with warnings` / `● Needs changes` / `✕ Can't read`.
- Selected card: `--surface-3` + accent left bar.
- Hover shows ✕ remove. Multi-select with Ctrl/Shift for "apply profile to selected" (Phase 6).
- `[+]` opens Browse. Dropping more files appends.

### Center — Inspect
- **Frame viewer**: 16:9 box, letterboxed on `--bg`. Shows the current sample frame. When a preview exists: draggable vertical divider (before left / after right), labels "Original" / "Processed" in the top corners, keyboard ←/→ moves divider, `[` `]` switches frame. Zoom toggle "Fit / 100 %" for pixel-level inspection.
- **Sample strip**: 6 small frames from quality sampling; click to show. When preview exists, the 4 preview frames are marked with an accent dot.
- **Summary**: two lines, Readiness + Visual, each a dot + phrase.
- **Tabs**: Specs · Compatibility · Visual (see §5).
- **Recommendation**: one short paragraph built from findings. Plain language, max 2 sentences.

### Right — Output (action panel)
- Disabled (faint) until a file is selected and probed.
- Profile dropdown grouped by platform; option shows name + small caption ("organic"). Changing it re-runs compat instantly (pure Rust, no ffmpeg).
- Action radio drives which controls show: *Analyze only* hides Canvas/Enhancement/Quality and turns the main button into "Save report". *Optimize* hides Enhancement. *Enhance + optimize* shows all.
- Canvas segmented control. Fit dropdown appears only when aspect differs; Center crop shows inline warning "Cuts ~22 % of the image".
- Size: read-only from profile, editable when Custom (two number inputs, even-only validation).
- Enhancement dropdown: Off · Clean up · Denoise · Sharpen · Resize · Custom; strength chips (Low/Med/High) appear under it. AI Upscale is **not listed** until installed (v1.1).
- Codec/Audio lines are summaries; click opens an inline "Advanced" section (codec, CRF/bitrate, CFR toggle, deinterlace toggle, audio copy/AAC bitrate).
- Est. size: "—" until preview/estimate exists; always says "≈" and "est.".
- Buttons: **Preview** (secondary) required when Enhancement ≠ Off — Export stays disabled with hint "Preview first" until a preview for the current settings exists. **Export** (primary, accent) adds the job to Queue and shows a toast "Added to queue" with [View].

---

## 5. Tab contents

### Specs
Two-column key/value grid, grouped: **File** (container, size, duration, faststart) · **Video** (codec/profile/level, resolution, display aspect, SAR, orientation, rotation, fps nominal/avg + VFR badge, bitrate (+ "est." tag), pix_fmt, bit depth, scan type, color range/primaries/transfer/matrix, HDR) · **Audio** (per stream: codec, sample rate, channels/layout, bitrate) · **Other streams**.
Values in mono font. Unknown values in `--text-faint` "Unknown". Copy-all button top right (copies as plain text).

### Compatibility
```
 ● Pass        Aspect ratio        16:9           expected 16:9            official
 ▲ Warning     Frame rate          25 fps         ≥ 30 fps recommended     official
 ■ Action      Faststart           no             moov at front            official
 ○ Unknown     File size limit     —              not published            —
```
- Row = status chip · label · actual (mono) · expected (mono) · source tag (`official` / `ads spec` / `community` / `app default`).
- Click a row → expands: one-sentence explanation + source link (opens in system browser via `tauri-plugin-opener`) + "verified 2026-11-23".
- Sorted: Action → Warning → Unknown → Pass. Header shows counts.
- Footer: "Profile v1 · verified 2026-11-23 · organic upload".

### Visual
List of findings, each: indicator name, phrase, confidence chip, "seen in 3 of 6 samples" (click → jumps frame viewer to that sample). Unavailable indicators listed at the bottom in faint text with reason. No scores, no gauges.

---

## 6. Queue screen

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ Queue                                         1 running · 2 queued   [Clear finished] │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ clip_final.mp4 → YouTube Standard 1920×1080          Encoding   ███████░░░  68 %     │
│ H.264 CRF 20 · Clean up · CPU (libx264)               1.9× · ~0:42 left    [Cancel]   │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ b.mov → TikTok Vertical 1080×1920                      Queued                [Remove] │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ intro.mp4 → Instagram Reels 1080×1920   ● Done with warnings  58.2 MB                 │
│                                         [Open folder] [Report] [Export again]          │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ x.mkv → YouTube Shorts                  ✕ Failed — encoder error (see details) [Retry]│
└──────────────────────────────────────────────────────────────────────────────────────┘
```
- Progress bar 4 px, accent. ETA only after speed is measured.
- Report opens a side drawer (480 px) with the full final report and validation checklist (same row style as Compatibility) + [Save as .txt].
- Failed rows expand to show the mapped error message and the last 20 lines of FFmpeg stderr (collapsible, mono).

## 7. Profiles screen
Table: enabled toggle · platform · placement · context (organic/ads/api) · version · verified date · source count. Row click → drawer with all rules (value, status, source_type) and source links. Top actions: [Import JSON] [Export] [Reset built-ins]. Invalid imported files listed in a warning banner with the parse error.

## 8. Settings screen
Left sub-nav: General · Performance · Enhancement · Tools. Simple forms, one column, max width 640. Each setting: label, control, one-line helper in muted text. Tools page shows paths, versions, `configuration` flags as chips, detected encoders with ✓/✕ smoke-test result, [Re-test] and [Choose ffmpeg folder].

## 9. About screen
App name, version, short line "Video quality checker & optimizer. Not a video editor.", third-party components list with versions and license names, [View licenses] (opens THIRD_PARTY_LICENSES in an in-app scroll view), local-only privacy statement.

---

## 10. Copy rules

- English only. Strings in `src/strings.ts`. Sentence case everywhere ("Full specs", not "Full Specs").
- Short, factual, no exclamation marks, no hype words ("magic", "AI-powered", "boost").
- Say what's true: "Resize ke 1080p tidak menambah detail asli." · "Upscale AI belum terpasang."

## 11. Accessibility & behavior
- All controls reachable by keyboard; visible focus ring 2 px `--accent`.
- Text contrast ≥ 4.5:1 on its surface.
- Long work never blocks: probing, scanning, preview, export are all async with visible state.
- No modal dialogs except: confirm replacing an existing output, confirm clearing cache, (v1.1) model download consent.
