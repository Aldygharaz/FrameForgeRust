# PHASE 6D — Settings screen: make it look and behave like the design

> Review by Claude, 2026-12-02. Bos sees the Settings screen "empty": rows, switches,
> selected options and the cache bar don't show, and the sub-nav looks broken.
> This phase fixes **only `app/src/screens/settings/SettingsScreen.tsx`** (plus 2 strings
> and 1 test). No Rust changes. No new features.

Read first: `GEMINI.md` → this file → `docs/design/reference/Settings.dc.html` →
`docs/design/screens/09–12*.png` → `app/src/styles/tokens.css`.

---

## 1. Root cause (confirmed by reading the code)

`SettingsScreen.tsx` uses **colour class names that don't exist in our tokens**.
Tailwind v4 only creates a class when a matching `--color-*` token exists in `@theme`.
Unknown classes produce **no CSS at all**, silently.

The tokens in `tokens.css` are: `bg, canvas, raised, raised-2, selected, seg-on, hairline,
line, line-strong, text, text-soft, text-muted, text-faint, glyph-off, ivory, ivory-ink,
gold, pass, warn, action`.

SettingsScreen.tsx instead uses `text-text-primary`, `bg-bg-elevated`, `border-border`,
`bg-accent`, `text-status-pass`, … — **161 invalid uses, all in this one file**
(every other screen is correct: Queue, About, Rail, Check use `bg-raised`, `border-line`, `text-text`…).

What Bos sees because of that:

| Symptom on screen | Cause |
|---|---|
| Selected option in Theme / Exports / Cache limit / Default action / Preview frames looks the same as the others → "nothing is selected" | `bg-bg-elevated` doesn't exist |
| Replace-existing switch is invisible (no track, no colour when on) | `bg-accent`, `bg-bg-elevated` don't exist |
| Encoder radio: no ring colour, no selected dot | `border-accent`, `bg-accent` don't exist |
| Cache usage bar is invisible | `bg-border` track and `bg-accent` fill don't exist |
| Borders are bright white instead of hairlines (looks like thick outlines) | `border-border` doesn't exist, so Tailwind v4 falls back to `currentColor` (white text colour) |
| Sub-nav: active item has no background, hover does nothing, the left bar is missing | `bg-bg-elevated`, `bg-bg-base/40`, `bg-accent` don't exist |
| Danger buttons in the modals have no red | `bg-status-fail` doesn't exist |
| Status dots (FFmpeg OK, filters, "All changes saved") have no colour | `bg-status-pass/fail` don't exist |

Second problem (G2): if `get_settings` fails, the screen stays forever on the text
"All changes saved..." with nothing else, because `loading || !currentSettings` is never resolved
and there is no error state.

---

## 2. Findings and fixes

### G1 (P0) — Replace every invalid class with a real token

Use this table. Do it by hand or with search-and-replace **in this file only**, then read the
file once top to bottom.

| Invalid class | Replace with | Where / note |
|---|---|---|
| `text-text-primary` | `text-text` | everywhere |
| `text-text-secondary` | `text-text-soft` | everywhere |
| `text-text-muted` | keep | already valid |
| `bg-bg-base` | `bg-bg` | segmented-control tracks, threads stepper |
| `bg-bg-surface` (screen wrapper) | `bg-canvas` | the outer `div` |
| `bg-bg-surface` (buttons, modal card) | `bg-raised` | "Change…", "Test again", modal card |
| `bg-bg-surface/30`, `bg-bg-surface` in encoder rows | `bg-transparent` | encoder rows not selected |
| `bg-bg-elevated` on a **segment button** when selected | `bg-seg-on` | Theme, Exports, Cache limit, Default action, Preview frames |
| `bg-bg-elevated` on the **sub-nav active item** | `bg-raised` | |
| `bg-bg-elevated/70` on a **selected encoder row** | `bg-selected` | |
| `hover:bg-bg-elevated`, `hover:bg-bg-elevated/40`, `hover:bg-bg-base/40` | `hover:bg-raised` | |
| `bg-bg-elevated` on build-feature chips (present) | `bg-raised` | |
| `bg-bg-base` on build-feature chips (absent) | `bg-transparent border border-hairline` | |
| `border-border` on **row dividers** (`border-b`) and the aside (`border-r`, `border-l`) | `border-hairline` | |
| `border-border` on **buttons, segment tracks, modal card** | `border-line` | |
| `border-border` on an encoder row not selected | `border-transparent` | |
| `border-accent` on a selected encoder row | `border-line-strong` | |
| radio ring `border-accent` / `border-border` | `border-ivory` / `border-glyph-off` | use `border-[1.5px]` |
| radio dot `bg-accent` | `bg-ivory` | |
| sub-nav left bar `bg-accent`, `w-[2px]` | `bg-ivory`, `w-px` | 1 px, as in the design |
| switch track | on: `bg-line-strong`, off: `bg-seg-on` | see G3 |
| switch knob `bg-white` | on: `bg-ivory`, off: `bg-text-faint` | see G3 |
| cache bar track `bg-border` | `bg-line` | |
| cache bar fill `bg-accent` | `bg-ivory` | |
| `text-status-pass`, `bg-status-pass` | `text-pass`, `bg-pass` | |
| `text-status-fail`, `bg-status-fail`, `hover:text-status-fail` | `text-action`, `bg-action`, `hover:text-action` | |
| `hover:bg-status-fail/90` | `hover:bg-action/90` | |
| `text-white` on the danger button | `text-ivory-ink` | |
| saving dot `bg-accent animate-pulse` | `bg-gold animate-pulse` | gold = small detail, allowed |
| `font-display` | keep | valid (`--font-display`) |

**Done when:** this command prints nothing (run from `app/`):

```
rg -n "text-text-primary|text-text-secondary|bg-bg-|border-border|bg-accent|border-accent|text-accent|status-(pass|fail|warn)|bg-white|bg-border" src
```

### G2 (P0) — Loading and error states

Right now: loading text = "All changes saved...", and a failed load shows that text forever.

1. Add a `loadError: string | null` state.
2. In `fetchState`'s `catch`, set `loadError` to the message (keep the toast).
3. Render order:
   - `loading` → centred muted text **"Loading settings…"** (`S.settings.loading`).
   - `!loading && !currentSettings` → centred block: title "Couldn't load settings" (`S.settings.loadFailed`),
     the error in `font-mono text-small text-text-muted`, and a button **"Try again"** that sets
     `loading=true`, clears the error and calls `fetchState()`.
   - otherwise → the normal screen.
4. Add to `strings.ts` under `settings`: `loading: 'Loading settings…'`, `loadFailed: "Couldn't load settings"`,
   `tryAgain: 'Try again'`, `savedJustNow: 'Saved just now'`. Replace the hard-coded
   `'Saved just now'` in `commitPatch` with `S.settings.savedJustNow`.
5. The error-dot check `savedStatus.includes('Error')` never matches ("Couldn't save — …").
   Use a separate `saveError: boolean` state instead.

### G3 (P1) — Controls exactly like the design

Values come from `Settings.dc.html` (lines ~209–248). Use tokens, not hex.

- **Segmented control** (Theme, Exports, Cache limit, Default action, Preview frames):
  track `p-1 rounded-[10px] bg-bg border border-line`; button `h-8 rounded-[8px] text-small`;
  selected `bg-seg-on text-text font-medium`; not selected `bg-transparent text-text-muted hover:text-text`.
  Add `role="radiogroup"` + `aria-label` on the track and `role="radio" aria-checked` on each button.
- **Switch** (Replace existing): track `w-9 h-5 rounded-[10px]`, on `bg-line-strong`, off `bg-seg-on`;
  knob `w-3.5 h-3.5 rounded-full absolute top-[3px]`, on `left-[19px] bg-ivory`, off `left-[3px] bg-text-faint`,
  `transition-[left] duration-[140ms]`. Add `aria-label="Replace existing exports"`.
- **Encoder radio rows**: `flex items-center gap-3 px-3 py-2.5 rounded-[10px] border`;
  selected `border-line-strong bg-selected`; not selected `border-transparent hover:bg-raised`;
  disabled `text-text-faint cursor-not-allowed` (not `opacity-50`) and `aria-disabled="true"`.
  Ring `w-3.5 h-3.5 rounded-full border-[1.5px]`, dot `w-1.5 h-1.5 rounded-full bg-ivory`.
- **Rows**: divider `border-b border-hairline`, padding `py-[18px]`, title `text-body font-medium text-text`,
  help line `text-small text-text-muted`, paths `font-mono text-small text-text-soft selectable`.
- **Secondary buttons** ("Change…", "Open", "Re-scan", "Test again"): `h-[34px] px-3.5 rounded-[8px] border border-line bg-transparent text-text-soft hover:text-text hover:bg-raised`.

### G4 (P1) — Sub-nav (same items as the previous message)

- Item: `relative flex flex-col gap-px text-left px-3 py-2.5 rounded-[10px] border-0`.
- Active: `bg-raised text-text` + left bar `absolute left-0 top-3 bottom-3 w-px bg-ivory` + `aria-current="page"`.
- Not active: `bg-transparent text-text-soft hover:bg-raised hover:text-text`.
- Sub-line: `text-small text-text-muted` ("Theme, folders", "Encoder, speed, cache", "Defaults, preview", "FFmpeg, diagnostics").
- Focus: rely on the global `:focus-visible` in tokens.css. Do **not** add any `focus:` ring class.
  Add `focus:outline-none focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2`
  only if WebView2 still shows a ring on mouse click.
- Aside: `border-r border-hairline`, width 220–240 px.

### G5 (P2) — Small correctness fixes in the same file

1. Tools tab, filter list: `tools?.filters?.includes(filt) ?? true` shows **green when unknown**.
   Use `?? false`, and if `tools` is null show the muted text "Checking tools…" instead of the grid.
2. Move the 15-name filter list and the 8 build flags to two `const` arrays at the top (they are written twice).
3. Thread stepper: `−` from Auto (0) must stay disabled; `+` from Auto should go to 1. Keep as is, but show
   `Auto` with `text-text` and numbers in `font-mono`.
4. `cacheLimitGb = currentSettings.cache_limit_gb || 2` → `?? 2`.

### G6 (P1) — Guard so this never comes back

Add `app/src/lib/tokens.test.ts` (vitest):

- read `src/styles/tokens.css`, collect all `--color-<name>` names;
- read every `.tsx` under `src/`, find classes matching
  `(bg|text|border|ring|outline|fill|stroke|from|to)-([a-z0-9-]+)` (strip `hover:`, `/NN` opacity);
- allow Tailwind built-ins: `transparent, current, white, black, inherit` and non-colour utilities
  (`text-left|center|right|xs|sm|base|lg|xl|2xl`, `text-[...]`, `border-0|2|b|t|l|r|x|y`, `border-[...]`, `bg-[...]`);
- also allow token **size** names used as `text-label|small|body|title|...` (from `--text-*`);
- fail the test listing `file:line class` for anything else.

---

## 3. Acceptance (all must be true, report each one)

1. `rg` command in G1 prints nothing.
2. `npm run test` → all pass, including the new `tokens.test.ts`.
3. `npm run build` → no TypeScript errors; JS ≤ 250 KB gz (PRD §19).
4. In `npm run tauri dev`, each section matches `docs/design/screens/09–12`:
   - Exactly **one** sub-nav item looks selected; the sub-lines are visible; clicking with the mouse shows no white ring; Tab shows the ivory ring.
   - Every segmented control shows its current value highlighted.
   - The Replace switch is visible in both states and moves.
   - The CPU encoder row shows the ivory ring + dot when selected; untested GPU rows look disabled.
   - The cache bar is visible with a fill.
   - Row dividers are thin and dark, not white.
   - Light theme: switch Theme → Light, every control is still visible.
5. Stop the backend from answering (e.g. temporarily throw in `get_settings`): the screen shows
   "Couldn't load settings" + "Try again"; remove the throw, press Try again → screen loads.
6. Rebuild the installer (`npm run tauri build`), report size and SHA256.
7. Update `docs/PROGRESS.md`: row `6D | Settings screen looks like the design | ✅ SELESAI` and a log entry in Indonesian, listing G1–G6.

## 4. Do not

- Don't touch Rust, other screens, tokens.css, or the design files.
- Don't add new token names to make the old class names work. Fix the classes.
- Don't change copy except the 4 new strings in G2.
