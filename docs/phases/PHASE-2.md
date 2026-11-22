# PHASE 2 — Import & inspection

**Goal:** real files in (drag & drop, picker, `Ctrl O`), accurate specs out, shown exactly like the design.
**Read first:** PLAN Phase 2, PRD §5, CONTRACTS §1 (files & media), §2 (`add_files`, `remove_file`, `list_files`), §3 (`file://updated`), ALGORITHMS A1–A8, COOKBOOK §2–§3, UI-SPEC §2, §3.1–§3.3, §3.5, §3.7, §5 (drop states), PLAYBOOK §4 (fixtures).

UI scope: Files column (all states), title row (no zoom toggle), viewer with one poster frame + corners + "Source" label (no sample strip), spec strip, tabs with **Full specs only** (Summary arrives in Phase 3), drag-over state on the empty screen, "Choose videos" button. The Output column is not rendered yet — the center column takes the space.

---

## Step 1 — Types (ff-core/src/types/media.rs)

Implement `FileEntry`, `FileState`, `MediaInfo`, `VideoInfo`, `AudioInfo`, `OtherStream`, `Rational`, `Orientation`, `Scan`, `DynamicRange` exactly as CONTRACTS §1. Regenerate TS (`cargo test -p ff-core export_bindings`).

## Step 2 — ffprobe parsing (ff-core/src/inspect/)

`inspect/raw.rs` — serde mirror of ffprobe JSON. **ffprobe returns most numbers as strings**; keep them `Option<String>` and parse in mapping.
```rust
#[derive(Deserialize)]
pub struct Probe { pub format: Option<RawFormat>, #[serde(default)] pub streams: Vec<RawStream> }

#[derive(Deserialize)]
pub struct RawFormat {
    pub format_name: Option<String>, pub format_long_name: Option<String>,
    pub duration: Option<String>, pub size: Option<String>, pub bit_rate: Option<String>,
    #[serde(default)] pub tags: std::collections::HashMap<String, String>,   // major_brand lives here
}

#[derive(Deserialize)]
pub struct RawStream {
    pub index: u32, pub codec_type: Option<String>, pub codec_name: Option<String>,
    pub profile: Option<String>, pub level: Option<i64>,
    pub width: Option<u32>, pub height: Option<u32>,
    pub sample_aspect_ratio: Option<String>, pub display_aspect_ratio: Option<String>,
    pub pix_fmt: Option<String>, pub bits_per_raw_sample: Option<String>,
    pub r_frame_rate: Option<String>, pub avg_frame_rate: Option<String>,
    pub bit_rate: Option<String>, pub field_order: Option<String>,
    pub color_range: Option<String>, pub color_space: Option<String>,
    pub color_transfer: Option<String>, pub color_primaries: Option<String>,
    pub sample_rate: Option<String>, pub channels: Option<u32>, pub channel_layout: Option<String>,
    pub duration: Option<String>,
    #[serde(default)] pub tags: std::collections::HashMap<String, String>,
    #[serde(default)] pub disposition: std::collections::HashMap<String, i64>,
    #[serde(default)] pub side_data_list: Vec<serde_json::Value>,
}
```

`inspect/map.rs` — `fn map(probe: Probe, size_bytes: u64, faststart: Option<bool>) -> Result<MediaInfo, AppError>`:
- **Skip cover art:** a video stream with `disposition.attached_pic == 1` is album art, not video. Don't count it.
- No real video stream → `AppError{ code: NotAVideo }`.
- Level: H.264 `40` → "4.0" (÷10); HEVC `120` → "4.0" (÷30); AV1/VP9 → `None` unless obvious.
- Rotation: first `side_data_list[*]` with `side_data_type == "Display Matrix"` → `rotation` (number); else `tags.rotate`. Normalize (ALGORITHMS A2).
- Bitrate fallback, VFR, bit depth, labels, dynamic range, scan → ALGORITHMS A1–A8.
- Container label: `format_name` "mov,mp4,m4a,3gp,3g2,mj2" + `major_brand` (`isom`, `mp42`, `qt  `) → "MP4 (isom)" / "MOV (qt)"; "matroska,webm" → by extension / doc type: `.webm` → "WebM" else "MKV".
- `language` from audio `tags.language`.

`inspect/faststart.rs` — no ffmpeg needed:
```rust
use std::{fs::File, io::{Read, Seek, SeekFrom}, path::Path};

/// Some(true) = moov before mdat, Some(false) = mdat first, None = unknown / not ISO-BMFF.
pub fn mp4_faststart(path: &Path) -> std::io::Result<Option<bool>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let mut pos = 0u64;
    for _ in 0..64 {                                   // top-level boxes only, bounded
        if pos + 8 > len { return Ok(None); }
        f.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h)?;
        let mut size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let mut header = 8u64;
        if size == 1 {
            let mut ext = [0u8; 8];
            f.read_exact(&mut ext)?;
            size = u64::from_be_bytes(ext);
            header = 16;
        } else if size == 0 {
            size = len - pos;
        }
        match &h[4..8] {
            b"moov" => return Ok(Some(true)),
            b"mdat" => return Ok(Some(false)),
            _ => {}
        }
        if size < header { return Ok(None); }
        pos = pos.saturating_add(size);
    }
    Ok(None)
}
```
Only call it for mp4/mov/m4v/3gp containers.

`inspect/mod.rs` — `pub async fn probe(tools, path) -> Result<MediaInfo, AppError>`: run COOKBOOK §2 command via `exec::run_capture` (timeout 20 s), parse JSON, run HDR side-data probe only when transfer is PQ/HLG, call faststart in `spawn_blocking`, map. Non-zero exit → map stderr (ALGORITHMS A14: "Invalid data found" → NotAVideo).

## Step 3 — Thumbnails and poster frames (ff-core/src/media_cache.rs)

- Hash: `sha256(canonical_path + size + mtime)` first 16 hex chars.
- Thumb: COOKBOOK §3 → `cache/thumbs/{hash}.jpg` (320 px wide).
- Poster for the viewer (until Phase 5 samples exist): same timestamp, `-vf scale='if(gt(iw,ih),min(1920,iw),-2)':'if(gt(iw,ih),-2,min(1920,ih))'` → `cache/posters/{hash}.jpg` with `-q:v 3`. (Simpler acceptable alternative: scale so the long side is ≤ 1920.)
- Skip regeneration when the file exists.
- `FileEntry.thumb_path` = thumb, `FileEntry.poster_path` = poster (both already in CONTRACTS).

## Step 4 — File registry + commands (src-tauri + ff-core/src/files.rs)

```
add_files(paths):
  for p in paths:
    canon = canonicalize(p) (error -> entry with Unreadable)
    if canon already in registry: skip (frontend flashes the existing row)
    ext not in [mp4 m4v mov mkv webm avi mpg mpeg 3gp] -> entry state Error, code NotAVideo, message "Not a video file"
    else entry state Probing
    insert, emit file://updated
    spawn probe_task(entry.id)          // tokio::spawn, limited by Semaphore(4)
  return entries

probe_task(id):
  permit = semaphore.acquire()
  media = probe(path) -> on error: state Error, error = e, emit, return
  thumbs/poster -> set paths
  state = Ready, emit file://updated
  (Phase 3 adds: run check_all_profiles, emit compat://all)
  (Phase 5 adds: start quality scan)
```
`remove_file(id)`: remove from registry (and cancel its tasks via a per-file `CancellationToken` from `tokio-util` — justify the dependency in the report).
Registry: `RwLock<Vec<FileEntry>>` keeps order; max 100 entries (beyond → return `InvalidSettings` "Up to 100 videos at a time.").

## Step 5 — Frontend: import

`src/app/useDragDrop.ts`
```ts
import { getCurrentWebview } from '@tauri-apps/api/webview';
export function useDragDrop(onPaths: (paths: string[]) => void, setDragging: (v: boolean) => void) {
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === 'enter' || p.type === 'over') setDragging(true);
      else if (p.type === 'leave') setDragging(false);
      else if (p.type === 'drop') { setDragging(false); onPaths(p.paths); }
    }).then((fn) => { unlisten = fn; });
    return () => unlisten?.();
  }, []);
}
```
- Mount once in `Shell`. Dropping on any screen switches to Check.
- `Ctrl O` and "Choose videos" / "+": `open({ multiple: true, filters: [{ name: 'Video', extensions: ['mp4','m4v','mov','mkv','webm','avi','mpg','mpeg','3gp'] }] })`.
- `useTauriEvents()` listens to `file://updated` → upsert into store; `list_files` on startup.
- Selecting a file: click row; first added file auto-selects when nothing is selected. `Delete` removes selected.

## Step 6 — Frontend: inspect UI

- `FilesColumn` + `FileRow` exactly per UI-SPEC §2 (orientation-aware thumb sizes, all states).
- `Viewer` with `poster_path` via `convertFileSrc`, corners, "Source" label, `Sample —` label hidden until Phase 5 (don't show a fake sample index).
- `SpecStrip` (UI-SPEC §3.3) — formatting helpers in `src/lib/format.ts`: `formatBytes`, `formatDuration`, `formatBitrate`, `formatSampleRate`, `channelsLabel`. Add `vitest` (dev dependency, justify) and unit-test these helpers.
- Tabs component with only "Full specs" active for now (render the tab bar so the layout matches; the Summary tab button is not rendered until Phase 3).
- `SpecsTab` + "Copy all" → `navigator.clipboard.writeText(lines)`.

## Step 7 — Fixtures mode (PLAYBOOK §4)

- Rust ignored test `record_fixtures` (in src-tauri or ff-core integration tests): probes every `testdata/` file through the real pipeline, copies thumbs/posters into `app/fixtures/media/`, writes `app/fixtures/files.json` (array of `FileEntry` with paths rewritten to `/media/<name>`).
- `vite.config.ts`: `export default defineConfig(({ mode }) => ({ ..., publicDir: mode === 'fixtures' ? 'fixtures' : 'public' }))`; `package.json` script `"dev:fixtures": "vite --mode fixtures"`; `.env.fixtures` → `VITE_FIXTURES=1`.
- `src/lib/tauri.ts`: when `import.meta.env.DEV && import.meta.env.VITE_FIXTURES === '1'`, methods read `/files.json`; `convertFileSrc` is bypassed for `/media/...` paths. Visible "FIXTURES" chip (top-right, `--warn` text). Never active in `npm run build`.

---

## Tests to write

| Test | Checks |
|---|---|
| `a1_rational_parse`, `a1_fps_format` | ALGORITHMS A1 |
| `a2_display_size_sar`, `a2_display_size_rotation` | A2 incl. −90 and 270 |
| `a3_aspect_known`, `a3_aspect_fallback` | A3 examples table |
| `a4_orientation`, `a5_vfr`, `a6_bit_depth`, `a7_codec_label`, `a8_dynamic_range`, `a8_scan` | A4–A8 |
| `faststart_moov_first`, `faststart_mdat_first`, `faststart_64bit_size`, `faststart_truncated`, `faststart_not_mp4` | crafted byte buffers written to temp files |
| `map_skips_cover_art` | JSON fixture with an `attached_pic` stream |
| `map_no_video_is_not_a_video` | audio-only JSON |
| `map_bitrate_fallback_estimated` | MKV-like JSON without stream bit_rate |
| `probe_testdata_all` (ignored) | every testdata file: expected fields (see PLAN Phase 2 list); corrupt + not_a_video → errors, no panic |
| `add_files_dedupes`, `add_files_rejects_extension`, `add_files_limit_100` | registry |
| `format.test.ts` (vitest) | bytes/duration/bitrate formatting incl. `Unknown` |

## Bos manual check
1. Drag 5 files incl. `testdata/corrupt_truncated.mp4` and `not_a_video.mp4` → all listed; bad ones show the reason; others go Reading… → Ready.
2. Compare `testdata/rotated90.mp4` and one of Bos's own phone videos with MediaInfo or VLC → resolution shows portrait, rotation 90°, fps and codec match.
3. Screen matches `docs/design/screens/04-check-full-specs.png` for the left and center columns (the Output column comes later).
4. `Ctrl O`, "+", Delete key work.

## If it breaks

| Symptom | Fix |
|---|---|
| Drop does nothing | listening with HTML5 `ondrop` instead of `onDragDropEvent`, or `dragDropEnabled` set false |
| Thumbnail broken image | asset protocol not enabled / scope doesn't include the cache dir / CSP lacks `asset:` and `http://asset.localhost` |
| MP3 cover art shown as "video" | `attached_pic` not skipped |
| Portrait phone video shows 1920×1080 | rotation not applied to display size |
| UI freezes on 20 files | probing not limited/async, or each event re-renders the whole list (memoize rows) |
| `Invalid data` on a valid MKV | probe timeout too short on a slow drive (raise to 20 s) or path not passed as a separate arg |

## Done when
All tests pass, manual checks possible, self-review ticked, report written, stop.
