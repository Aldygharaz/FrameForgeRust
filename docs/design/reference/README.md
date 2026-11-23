# Reference mockups (approved by Bos, 2026-11-23)

- `Main.dc.html` — Check screen, working state
- `Empty.dc.html` — Check screen, no files
- `Queue.dc.html` — Queue + report/failure panel
- `Settings.dc.html` — Settings (General / Performance / Enhancement / Tools)

These files are in a design-canvas format (`<x-dc>`, `<sc-if>`, `<sc-for>`, `class Component extends DCLogic`).
They do **not** run outside the design tool and are **not** production code.

Use them only to read exact values: sizes, spacing, colors, radii, font sizes, copy, and the behavior in `renderVals()`
(e.g. how the Destination list, Action segments, Canvas tiles and preview split react).
Re-implement everything in React + TypeScript + Tailwind using `docs/design/tokens.css` and `docs/UI-SPEC.md`.

The sample data inside (file names, numbers, profile statuses) is illustrative. In the app all of it comes from Rust.
Live mockup (Bos's account): https://claude.ai/artifact/P1hLtYkuyLtup25ZrQwirG
PNG renders of every screen/state are in `docs/design/screens/` for side-by-side visual checks.
