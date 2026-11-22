# PHASE 3 — Platform compatibility

**Goal:** pick a destination and get an evidence-based verdict; see every pinned platform's readiness at a glance.
**Read first:** PLAN Phase 3, PRD §7, `profiles/_schema.md` + all `profiles/*.json`, CONTRACTS §1 (profiles & compat), §2 (`list_profiles`, `check_compat`, `check_all_profiles`, profile commands), §3 (`compat://all`), ALGORITHMS A9, UI-SPEC §3.4–§3.6, §4.1, §7 Profiles.

UI scope: Output column appears with **only the Destination list**; Verdict; tabs Summary + Full specs; Summary with note rows, passed toggle + chips, unpublished line (no visual-finding rows yet); Profiles screen.

---

## Step 1 — Profile model and loader (ff-core/src/profiles/)

`model.rs` — mirror the JSON:
```rust
#[derive(Deserialize, Clone)]
pub struct ProfileFile {
    pub schema: u32, pub id: String, pub version: u32, pub enabled: bool, pub pinned: bool,
    pub platform: String, pub placement: String, pub name: String, pub context_label: String,
    pub context: Context,                       // organic | ads | api
    pub last_verified: Option<String>,
    #[serde(default)] pub sources: Vec<Source>,
    #[serde(default)] pub verification_notes: String,
    pub verification_notes_short: Option<String>,
    pub verdict_hint: Option<String>,
    pub rules: indexmap::IndexMap<String, Rule>, // keep file order (needed for check ordering) — or serde_json::Map with preserve_order
    #[serde(default)] pub encoder_hints: EncoderHints,
}
#[derive(Deserialize, Clone)]
pub struct Rule { pub value: serde_json::Value, pub status: RuleStatus, pub source_type: SourceType,
                  #[serde(default = "yes")] pub verified: bool, pub note: Option<String> }
```
Order matters: use `indexmap` (with serde feature) or `serde_json` with `preserve_order`. Pick one, justify it.

`builtin.rs` — embed built-ins at compile time so dev/release never lose them:
```rust
pub const BUILTIN: &[(&str, &str)] = &[
    ("youtube-standard", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../profiles/youtube-standard.json"))),
    // … one line per file in /profiles (CARGO_MANIFEST_DIR = app/crates/ff-core → ../../../ = project root)
];
```

`registry.rs`
```
load():
  profiles = parse each BUILTIN (a broken built-in is a bug -> test fails)
  for file in user_profiles_dir/*.json:
     parse + validate; on error push LoadError{file, message} and continue
     if id exists and version > existing.version: replace (is_builtin = false)
     elif id new: add
  apply user flags from settings (enabled/pinned overrides)
validate(p): schema == 1; id kebab-case; context valid; every rule.status/source_type valid;
             numbers where numbers are expected (min/max/dimensions); aspect strings parse.
```
User profiles dir: `app_config_dir/profiles/`. Import = validate → copy there. Reset = delete the user dir files (only inside that dir) and clear flags.

## Step 2 — Compat engine (ff-core/src/compat/)

- `evaluate.rs` — one function per rule id from ALGORITHMS A9.2, each returning `(Raw, actual: Option<String>, expected: Option<String>)` where `Raw = Pass | Fail | Unknown`.
- `caps.rs` — A9.1 exactly. Unit-test every branch.
- `explain.rs` — explanation templates (A9.6). Prefer the rule's `note` when present.
- `mod.rs`
```rust
pub fn check(media: &MediaInfo, quality: Option<&QualityReport>, p: &ProfileFile) -> CompatReport {
    // for (id, rule) in p.rules (file order) -> Check
    // add implicit `audio_present` when the profile has any audio_* rule
    // sort by status group (A9.3), stable
    // counts, readiness (A9.4), unpublished (A9.5), verdict_hint
}
pub fn summary(r: &CompatReport) -> CompatSummary
```
Pure, synchronous, no I/O. Target < 5 ms per profile.

## Step 3 — Commands and events

- `list_profiles`, `check_compat(file_id, profile_id)`, `check_all_profiles(file_id)`, `import_profile`, `export_profile`, `set_profile_flags`, `reset_profiles` (CONTRACTS §2).
- Cache `CompatReport` per `(file_id, profile_id)`; invalidate when the file's media/quality changes or profiles reload.
- After a successful probe (Phase 2 `probe_task`), run `check_all_profiles` for enabled profiles and emit `compat://all`.

## Step 4 — UI

- **Destination list** (UI-SPEC §4.1): pinned + enabled profiles, max 5, statuses from `compatAll[fileId]`, "Checking…" until present. Default selection: first pinned profile, or the last one the user chose (`AppSettings.last_profile_id`, already in CONTRACTS).
- **Verdict** (UI-SPEC §3.4): headline rules table; TikTok-style `verification_notes_short` appended to the sub-line; counters.
- **Summary tab** (UI-SPEC §3.6): `NoteRow` for ActionNeeded + Warning checks; source tag mapping: official+verified → "Official", official+!verified → "Official · unverified", community → "Community", app_default → "App standard", official_ads/official_api never appear in organic profiles. Passed toggle with chips (`label` + `actual`). Unpublished line.
- **Profiles screen** (UI-SPEC §7): list, enable switch, pin star (max 5 pinned → disable the star with a tooltip), detail panel with rules table (rule · value · status · source) and source links via `openUrl` from `@tauri-apps/plugin-opener`, import/export (dialog), reset (confirm dialog — one of the allowed modals).

## Tests to write

| Test | Checks |
|---|---|
| `builtin_profiles_parse` | every embedded JSON parses + validates |
| `a9_caps` (table-driven) | required/recommended × official/community/app × verified true/false × organic |
| `a9_aspect_range`, `a9_aspect_ratios`, `a9_recommended_dimensions`, `a9_min_dimensions`, `a9_frame_rate`, `a9_color_sdr_untagged`, `a9_faststart_na_for_mkv`, `a9_audio_present_missing`, … | one per rule id in A9.2 |
| `a9_order` | ActionNeeded → Warning → Unknown → Pass, stable inside groups |
| `a9_readiness` | Ready / ReadyWithNotes / Uploadable (vertical on youtube-standard) / NeedsChanges (synthetic required rule) |
| `a9_unpublished_only_null_rules` | media-missing Unknown is not listed as unpublished |
| `loader_user_override_higher_version`, `loader_invalid_file_collected`, `loader_duplicate_ids` | registry |
| `compat_testdata_expectations` (ignored) | `h264_1080x1920_30_vertical.mp4`: reels = ReadyWithNotes (faststart only if the test file lacks faststart — record actual), tiktok ≤ 1 note, youtube-standard = Uploadable; `vp9_480p24.webm` on reels: frame-rate + resolution notes |

## Bos manual check
1. Drop a vertical video → Destination shows a status for Reels, TikTok, Shorts, YouTube within a second.
2. Click each destination → verdict, counters and notes change instantly. YouTube says "Uploadable, with N notes." and the side-bars hint.
3. Notes show the source tag; "N checks passed" opens chips; the unpublished line names what the platform doesn't publish.
4. Profiles screen: open TikTok → sources and verification notes visible; links open in the browser; unpin/pin changes the Destination list.
5. Compare with `docs/design/screens/01-check-optimize.png` and `03-check-destination-youtube.png` (Action/Canvas/Plan parts come in Phase 4).

## If it breaks

| Symptom | Fix |
|---|---|
| Notes appear in random order | rules map lost file order — use IndexMap / preserve_order |
| TikTok shows "Action needed" | community values must cap at Warning (A9.1) |
| Verdict flickers when switching destination | fetch all reports once per file and read from the cache; don't clear the UI before the new report arrives |
| Built-in profiles missing in release build | not embedded; don't read them from a relative path at runtime |

## Done when
All tests pass, manual checks possible, self-review ticked, report written, stop.
