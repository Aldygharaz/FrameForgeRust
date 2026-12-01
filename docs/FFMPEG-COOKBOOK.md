# FFMPEG-COOKBOOK — exact commands for FRAMEFORGE

Use these as the source of truth. They are written as argument lists; in Rust pass each token as a separate `.arg()`. Placeholders look like `{W}`, `{IN}`. Never build these through a shell.

Minimum FFmpeg: 6.1. At startup, read `ffmpeg -hide_banner -filters` and `-encoders` once and cache which of these exist: `blurdetect blockdetect signalstats idet cropdetect blackdetect freezedetect bwdif hqdn3d nlmeans deblock cas zscale tonemap gblur`. Any feature whose filter is missing is shown as unavailable (PRD §11).

Every child process: `CREATE_NO_WINDOW`, assigned to the app's Job Object, stdin null, stdout/stderr piped and read on separate tasks (never let a pipe fill up and block).

---

## 1. Tool discovery

Order: sidecar next to the exe (`ffmpeg-x86_64-pc-windows-msvc.exe` in dev, `ffmpeg.exe` placed directly next to `FrameForge.exe` by Tauri in NSIS bundle release) → Settings override folder → `PATH`.

In the installed NSIS build (`AppData\Local\Programs\FrameForge\`), Tauri strips the target-triple suffix and packages `ffmpeg.exe` and `ffprobe.exe` directly adjacent to `FrameForge.exe`. Discovery step (1) resolves both binaries instantly with zero external dependencies.

```
{FFMPEG} -hide_banner -version
{FFPROBE} -hide_banner -version
{FFMPEG} -hide_banner -encoders
{FFMPEG} -hide_banner -filters
```
Parse version from the first line (`ffmpeg version 7.1-full_build-www.gyan.dev ...` or `N-xxxxx-g...` for master builds — treat master builds as ≥ 6.1). Keep the `configuration:` line for the Diagnostics panel.

## 2. Probe

```
{FFPROBE} -v error -print_format json -show_format -show_streams -show_chapters {IN}
```

HDR mastering / content light level (only if transfer is `smpte2084` or `arib-std-b67`):
```
{FFPROBE} -v error -print_format json -select_streams v:0 -read_intervals %+#1 -show_frames -show_entries frame=side_data_list {IN}
```

Rotation: look in `streams[v].side_data_list[]` for `side_data_type == "Display Matrix"` → `rotation` (degrees, may be negative), else `streams[v].tags.rotate`. Normalize to 0/90/180/270.

VFR: parse `r_frame_rate` and `avg_frame_rate` as rationals; VFR if both valid and differ by > 0.5 %. `0/0` = unknown.

Bit depth: from `bits_per_raw_sample` if present, else infer from `pix_fmt` (`*10le` → 10, `*12le` → 12, else 8). Mark inferred values as inferred.

Video bitrate fallback: if stream `bit_rate` missing (common in MKV/WebM), estimate = format bit_rate − sum(audio bit_rate). Flag `estimated = true`. If format bit_rate also missing → `None`.

Faststart (MP4/MOV/M4V only) — do this in Rust, no ffmpeg: read top-level boxes from the file start (`u32 size` + 4-char type; size 1 → next `u64` is the size; size 0 → box runs to EOF). Stop at the first `moov` or `mdat`. `moov` first → faststart = true. Read at most the first 64 MB of headers; if neither found → `None`.

## 3. Thumbnail

```
{FFMPEG} -hide_banner -nostdin -v error -ss {T} -i {IN} -frames:v 1 -vf scale=320:-2 -q:v 4 -y {CACHE}/thumb_{HASH}.jpg
```
`{T}` = 10 % of duration. If it fails, retry without `-ss`.

## 4. Quality analysis

### 4.1 Per-segment scan (run for each of the 6 sample points)
```
{FFMPEG} -hide_banner -nostdin -nostats -loglevel info
  -ss {T} -t 2 -i {IN}
  -map 0:v:0 -an -sn -dn
  -vf idet,scale='min(1920,iw)':-2,cropdetect=round=2:reset=0,blurdetect,blockdetect,signalstats,metadata=mode=print:file=-
  -f null -
```
- **stdout** = per-frame metadata lines (`lavfi.signalstats.YAVG=…`, `lavfi.blur=…`, `lavfi.block=…`, `lavfi.cropdetect.w=…`). Average per segment.
- **stderr** = filter summaries: `[Parsed_idet_0 …] Multi frame detection: TFF: n BFF: n Progressive: n Undetermined: n`, `blur mean: x`, `block mean: x`.
- Note the comma inside `min(1920,iw)` must be escaped for the filter parser: pass the literal string `scale='min(1920\,iw)':-2`. Test this exact token on Windows.
- Drop any filter from the chain that the build doesn't have, and mark that indicator unavailable.

### 4.2 Black / freeze scan
Duration ≤ 10 min → whole file at low res. Longer → run only on the sample segments and label results "sampled".
```
{FFMPEG} -hide_banner -nostdin -nostats -loglevel info -i {IN} -map 0:v:0 -an -sn -dn
  -vf scale=320:-2,blackdetect=d=0.5:pix_th=0.10,freezedetect=n=-60dB:d=2
  -f null -
```
Parse stderr: `black_start:… black_end:… black_duration:…` and `lavfi.freezedetect.freeze_start/…_end/…_duration`.
This pass reports progress (`-progress pipe:1`) and is cancellable like any job.

### 4.3 Bits per pixel
`bpp = video_bitrate / (width * height * fps)`. Starting flags for H.264: < 0.05 low, < 0.03 very low. HEVC/AV1: multiply thresholds by 0.6. Label as a heuristic.

## 5. Canvas / fit filter graphs

Normalize first if SAR ≠ 1:1: prepend `scale=iw*sar:ih,setsar=1`.
Rotation is applied automatically by FFmpeg on decode (autorotate) — do not add `transpose` yourself.

**Same aspect, just resize**
```
scale={W}:{H}:flags=lanczos,setsar=1
```

**Fit (pad)**
```
scale={W}:{H}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos,pad={W}:{H}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1
```

**Center crop**
```
scale={W}:{H}:force_original_aspect_ratio=increase:flags=lanczos,crop={W}:{H},setsar=1
```
Cut-off % for the warning = `1 - (src_display_area_visible / scaled_area)`; compute in Rust from dimensions.

**Blurred background** (use `-filter_complex`, map `[v]`)
```
[0:v]split=2[bgsrc][fgsrc];
[bgsrc]scale={W}:{H}:force_original_aspect_ratio=increase,crop={W}:{H},scale=iw/4:-2,gblur=sigma=12,scale={W}:{H},eq=brightness=-0.05[bg];
[fgsrc]scale={W}:{H}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos[fg];
[bg][fg]overlay=(W-w)/2:(H-h)/2,setsar=1[v]
```
(Inside `overlay`, `W/H/w/h` are FFmpeg variables, not placeholders. The blur runs at ¼ size for speed.)

## 6. Enhancement filters

Fixed order inside one chain: **deinterlace → deblock → denoise → canvas/scale (§5) → sharpen → format/color (§7)**.

| Step | Low | Medium | High |
|---|---|---|---|
| Deinterlace | `bwdif=mode=send_frame:parity=auto:deint=all` | — | — |
| Deblock | `deblock=filter=weak:block=8` | `deblock=filter=strong:block=8` | same as Medium |
| Denoise (fast) | `hqdn3d=1.5:1.5:3:3` | `hqdn3d=3:3:6:6` | `hqdn3d=5:4:9:7` |
| Denoise (HQ, slow) | `nlmeans=s=1.5:p=7:r=9` | `nlmeans=s=3:p=7:r=11` | `nlmeans=s=5:p=7:r=15` |
| Sharpen | `cas=strength=0.3` | `cas=strength=0.5` | `cas=strength=0.7` |
| Resize | `scale={W}:{H}:flags=lanczos` | | |

Clean Up preset = `deblock weak (only if blocking finding exists) → hqdn3d Low → cas Low`.

These strengths are starting values. In Phase 5, render before/after on `testdata/` noisy/blocky/soft clips at 100 % zoom; if halos or plastic skin appear, lower the value and record the final numbers here.

## 7. Color

**SDR output tags (BT.709 sources, or untagged HD sources)**
```
-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv
```

**SD source (BT.601 / untagged ≤ 576 lines) going to HD output** — convert the matrix during scaling:
append to the last `scale=` → `:in_color_matrix=bt601:out_color_matrix=bt709:out_range=tv`, then tag as BT.709.

**Full-range input** → add `:in_range=pc:out_range=tv` to scale.

**HDR → SDR tone map** (only if `zscale` and `tonemap` exist; warn the user it changes the look)
```
zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p
```
Without `zscale` → block HDR→SDR export (PRD §11).

## 8. Hardware encoder smoke test

For each HW encoder listed by `-encoders`:
```
{FFMPEG} -hide_banner -nostdin -v error -f lavfi -i testsrc2=size=1280x720:rate=30 -t 1 -c:v {ENCODER} -f null -
```
Exit 0 within 20 s → usable. Cache result per FFmpeg version + GPU driver session; re-test from Settings button.

## 9. Encode (re-encode path)

Write to a temp name next to the final output: `{OUT}.ffpart`, with `-f mp4` (the extension doesn't tell FFmpeg the format). Rename to `{OUT}` only after validation passes or warns. On fail/cancel, delete `{OUT}.ffpart`.

```
{FFMPEG} -hide_banner -nostdin -loglevel error -progress pipe:1 -nostats -y
  -i {IN}
  -map 0:v:0 -map 0:a:0?
  -map_metadata 0 -map_chapters -1
  -vf {CHAIN}                     (or -filter_complex {GRAPH} -map [v] -map 0:a:0?)
  -c:v libx264 -preset {PRESET} -crf {CRF} -profile:v high -pix_fmt yuv420p
  [-maxrate {MAXRATE} -bufsize {BUFSIZE}]
  [-g {GOP} -keyint_min {GOP} -sc_threshold 0 -bf 2 -flags +cgop]     (profile encoder_hints, e.g. YouTube)
  [-fps_mode cfr -r {FPS}]                                         (only when CFR conversion chosen)
  {COLOR_TAGS}
  -c:a aac -b:a {ABR} -ar {AR}        (or -c:a copy)
  [-threads {N}]
  -movflags +faststart
  -f mp4 {OUT}.ffpart
```
- Only one of `-vf` / `-filter_complex`.
- Video-only source: `-map 0:a:0?` simply maps nothing; validator then expects no audio.
- After the first real-file test, confirm the output has **no** rotation side data. If it still does on this FFmpeg version, add `-metadata:s:v:0 rotate=0` and re-test; record the finding here.

**HW variants** (replace the `-c:v … -profile:v high` block):
- NVENC: `-c:v h264_nvenc -preset p5 -tune hq -rc vbr -cq {CQ} -b:v 0 -profile:v high -pix_fmt yuv420p`
- AMF: `-c:v h264_amf -quality quality -rc qvbr -qvbr_quality_level {Q} -profile:v high -pix_fmt yuv420p`
- QSV: `-c:v h264_qsv -preset slower -global_quality {Q} -profile:v high -pix_fmt nv12`
Map Balanced/HQ/Small to CQ/Q values in one table in `plan.rs`; validate on test media in Phase 4.

**HEVC (optional)**: `-c:v libx265 -preset medium -crf {CRF+2} -tag:v hvc1 -pix_fmt yuv420p` (`yuv420p10le` only for HDR passthrough).
**AV1 (optional)**: `-c:v libsvtav1 -preset 6 -crf {CRF+10} -pix_fmt yuv420p` (svt-av1 CRF scale differs; tune once on test media).

**2-pass target size** (only when the user sets a target size/bitrate):
```
pass 1: … -c:v libx264 -b:v {VBR} -pass 1 -passlogfile {TMP}/pass -an -f null -
pass 2: … -c:v libx264 -b:v {VBR} -pass 2 -passlogfile {TMP}/pass -c:a aac -b:a {ABR} -movflags +faststart -f mp4 {OUT}.ffpart
```
`{VBR} = (target_bytes*8 / duration) - audio_bitrate`, floor at 300k; refuse with a message if the target is impossible.

## 10. Remux (stream copy path)

```
{FFMPEG} -hide_banner -nostdin -loglevel error -progress pipe:1 -nostats -y
  -i {IN} -map 0:v:0 -map 0:a:0? -c copy -map_metadata 0 -movflags +faststart -f mp4 {OUT}.ffpart
```
Mixed: video copy + audio re-encode → `-c:v copy -c:a aac -b:a {ABR} -ar {AR}`.
Never `-map 0` (subtitle/data streams can break MP4 muxing).

## 11. Progress parsing (`-progress pipe:1`)

stdout emits blocks of `key=value` lines ending with `progress=continue` or `progress=end`. Use:
- `out_time_us` (microseconds; ignore `out_time_ms`, it is also microseconds on many builds) → percent = out_time_us / (duration_s × 1e6)
- `speed=1.73x` → speed; `N/A` → unknown
- `progress=end` → encoder finished (still run validation)
Emit a Tauri event at most every 250 ms per job.
For 2-pass, pass 1 = 0–50 %, pass 2 = 50–100 %.

## 12. Preview rendering

Frames: for each of the 4 preview timestamps `{T}`:
```
original:  {FFMPEG} -hide_banner -nostdin -v error -ss {T} -i {IN} -frames:v 1 -vf {CANVAS_ONLY_CHAIN} -y {TMP}/p{i}_a.png
processed: {FFMPEG} -hide_banner -nostdin -v error -ss {T} -i {IN} -frames:v 1 -vf {FULL_CHAIN}        -y {TMP}/p{i}_b.png
```
`{CANVAS_ONLY_CHAIN}` = same canvas/scale as export without enhancement, so the comparison is apples to apples.
Temporal filters (hqdn3d temporal part, nlmeans, bwdif) need neighbor frames: for those, seek 1 s earlier and use `-ss {T-1} -i {IN} -vf {FULL_CHAIN},select='gte(t\,1)' -frames:v 1`.

3-second clip (side-by-side, for flicker check):
```
{FFMPEG} -hide_banner -nostdin -v error -ss {T} -t 3 -i {IN}
  -filter_complex [0:v]split[a][b];[a]{CANVAS_ONLY_CHAIN}[l];[b]{FULL_CHAIN}[r];[l][r]hstack[v]
  -map [v] -an -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -movflags +faststart -y {TMP}/clip.mp4
```
Played in the webview with `<video>` (H.264 MP4 plays in WebView2).
Size estimate: encode the 3-s clip of the processed side alone with the real export settings, measure bytes → extrapolate × duration/3, show as a range ±25 %.

## 13. Test media generator (`app/scripts/gen-testmedia.ps1`)

Generate everything from FFmpeg's built-in sources — no downloads. Output to `app/testdata/`. Base pieces:
`-f lavfi -i testsrc2=s={W}x{H}:r={FPS}:d={DUR}` and `-f lavfi -i sine=f=440:sample_rate={AR}:d={DUR}`.

| File | How |
|---|---|
| `h264_1080p30_169.mp4` | 1920×1080, 30, libx264 yuv420p, AAC 48k stereo, 10 s |
| `h264_1080x1920_30_vertical.mp4` | 1080×1920, 30 |
| `h264_720p25.mov` | 1280×720, 25, MOV |
| `vp9_480p24.webm` | 854×480, 24, libvpx-vp9 + libopus |
| `hevc_1440p60.mkv` | 2560×1440, 60, libx265 |
| `h264_2160p30.mp4` | 3840×2160, 30, 5 s |
| `av1_1080p30.mkv` | libsvtav1 (skip if encoder missing) |
| `h264_1080x1080_square.mp4` | 1:1 |
| `h264_1080x1350_45.mp4` | 4:5 |
| `h264_50fps.mp4` | 1920×1080, 50 |
| `vfr.mp4` | testsrc2 r=30, `-vf select='not(between(mod(n\,90)\,30\,59))+not(mod(n\,2))'` `-fps_mode vfr` |
| `interlaced_1080i.mp4` | testsrc2 r=60 → `-vf tinterlace=mode=interleave_top` + `-flags +ildct+ilme -x264opts tff=1` |
| `rotated90.mp4` | copy of 1080p with rotation metadata: `-display_rotation 90` as an input option before `-i` with `-c copy` (FFmpeg 7+), else `-metadata:s:v:0 rotate=90` |
| `anamorphic_480p.mp4` | `scale=720:480,setsar=32/27` |
| `hdr_pq_tagged.mkv` | libx265 `yuv420p10le` + `-color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc` (tags only; enough for detection) |
| `noisy.mp4` | 1080p + `noise=alls=30:allf=t+u` |
| `blocky.mp4` | 1080p at `-b:v 150k` |
| `soft.mp4` | 1080p + `gblur=sigma=4` |
| `black_segment.mp4` | `drawbox=c=black:t=fill:enable='between(t,4,6)'` |
| `freeze_segment.mp4` | `freezeframes` needs two inputs: `-filter_complex "[0:v]split[a][b];[a][b]freezeframes=first=90:last=180:replace=89[v]" -map "[v]" -map 1:a` |
| `letterbox.mp4` | `scale=1920:800,pad=1920:1080:0:140` |
| `video_only.mp4` | no audio input |
| `mono_44k.mp4` | sine `sample_rate=44100`, `-ac 1` |
| `long_10min_720p.mp4` | 1280×720, 600 s, `-preset ultrafast` (for cancel/progress tests) |
| `corrupt_truncated.mp4` | copy of 1080p cut to the first 40 % of bytes (PowerShell byte copy) |
| `not_a_video.mp4` | a text file renamed |

The script must be idempotent (skip files that exist) and print which optional files were skipped and why.
