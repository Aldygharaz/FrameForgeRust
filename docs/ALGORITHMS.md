# ALGORITHMS — exact logic for FRAMEFORGE

Pseudocode for every rule that would otherwise be guessed. Implement these in `ff-core` exactly, with a unit test per numbered item (test names suggested in brackets). If a rule turns out wrong on real media, change it here and in code together, and say so in the phase report.

Notation: `≈` means "within tolerance". Default ratio tolerance `TOL = 0.01` (1 %).

---

## A1. Rationals and frame rate  [`a1_rational_parse`, `a1_fps_format`]

```
parse_rational("30000/1001") -> Some(Rational{30000,1001})
parse_rational("0/0") | "" | "N/A" -> None
parse_rational("25") -> Some(25/1)
as_f64 = num / den (den != 0)

fps_label(r):
  f = r.as_f64()
  if |f - round(f)| < 0.005: return "{round(f)} fps"        // 25 fps, 30 fps
  return "{f:.2} fps"                                         // 29.97 fps, 23.98 fps
```

## A2. Display size  [`a2_display_size_sar`, `a2_display_size_rotation`]

```
w, h = stored width, height
if sar present and sar != 1:1:
    w = round_even(w * sar.num / sar.den)        // anamorphic 720x480 @ 32:27 -> 854x480
if rotation in {90, 270}: swap(w, h)
display_width, display_height = w, h
round_even(x) = 2 * round(x / 2)
```
Rotation normalization: `rot = ((raw % 360) + 360) % 360`, then snap to nearest of {0, 90, 180, 270}. ffprobe Display Matrix `rotation: -90` → 270... **but** note: ffprobe reports the matrix rotation counter-clockwise; a phone portrait video commonly shows `-90`. Either sign means "swap width/height". Store the normalized value; only 90/270 swap.

## A3. Aspect label  [`a3_aspect_known`, `a3_aspect_fallback`]

```
KNOWN = [(16,9),(9,16),(1,1),(4,5),(5,4),(4,3),(3,4),(3,2),(2,3),(21,9),(1.91,1),(2.39,1),(1.85,1)]
r = dw / dh
for (a,b) in KNOWN: if |r - a/b| / (a/b) <= TOL: return "{a}:{b}"      // floats print as 1.91:1
g = gcd(dw, dh); (x,y) = (dw/g, dh/g)
if x <= 50 and y <= 50: return "{x}:{y}"
return r >= 1 ? "{r:.2}:1" : "1:{(1/r):.2}"
```
Examples: 1080×1920 → 9:16 · 1920×1088 → 16:9 · 1080×1350 → 4:5 · 1998×1080 → 1.85:1 · 1000×1001 → 1:1.

## A4. Orientation  [`a4_orientation`]

```
r = dw / dh
r > 1.02 -> Horizontal ; r < 0.98 -> Vertical ; else Square
```

## A5. Variable frame rate  [`a5_vfr`]

```
if nominal is None or avg is None: None
else Some( |nominal - avg| / nominal > 0.005 )
```

## A6. Bit depth  [`a6_bit_depth`]

```
if bits_per_raw_sample parses to n in {8,10,12,16}: (n, inferred=false)
elif pix_fmt contains "p10" or ends "10le"/"10be": (10, true)
elif contains "p12": (12, true)
elif pix_fmt is Some: (8, true)
else (None)
```

## A7. Codec labels  [`a7_codec_label`]

| codec_name | label |
|---|---|
| h264 | H.264 |
| hevc | HEVC |
| av1 | AV1 |
| vp9 | VP9 |
| vp8 | VP8 |
| prores | ProRes |
| mpeg4 | MPEG-4 |
| mpeg2video | MPEG-2 |
| aac | AAC |
| opus | Opus |
| mp3 | MP3 |
| ac3 / eac3 | AC-3 / E-AC-3 |
| pcm_* | PCM |
| other | uppercase(codec_name) |

## A8. Dynamic range & scan  [`a8_dynamic_range`, `a8_scan`]

```
transfer == "smpte2084" -> Hdr10 ; "arib-std-b67" -> Hlg
transfer in {"bt709","bt470bg","smpte170m","iec61966-2-1",...} or None with primaries not bt2020 -> Sdr
primaries == "bt2020" and transfer None -> Unknown
field_order: "progressive" -> Progressive ; "tt"|"tb" -> InterlacedTff ; "bb"|"bt" -> InterlacedBff ; None/"unknown" -> Unknown
(after quality scan: if idet says interlaced > 70 %, upgrade Unknown -> InterlacedTff/Bff by majority)
```

## A9. Compat engine  [`a9_*` one test per rule id, plus `a9_caps`, `a9_order`, `a9_readiness`]

### A9.1 Capping (applies to every rule)
```
raw = evaluate(rule, media)                 // Pass | Fail | Unknown
if rule.value is null or rule.status == unknown: return Unknown
if raw == Unknown: return Unknown
if raw == Pass: return Pass
// raw == Fail:
if rule.status == required and rule.source_type == official and rule.verified and profile.context == organic:
    return ActionNeeded
return Warning
```

### A9.2 Rule evaluation (media field missing → Unknown)
| rule id | Pass when | actual shown | expected shown |
|---|---|---|---|
| `aspect_range` | `r_min - TOL ≤ r ≤ r_max + TOL` where r = dw/dh, ratios parsed ("9:16" → 0.5625, "1.91:1" → 1.91) | aspect label | "9:16 – 1.91:1" |
| `aspect_ratios` | r ≈ any listed ratio | aspect label | list joined " / " |
| `recommended_dimensions` | there is an entry with the same aspect (≈) **and** source short side ≥ entry short side | "1080 × 1920" | "1080 × 1920" (entry for source aspect, else first entry) |
| `min_dimensions` | short side ≥ value | "1080 px" | "≥ 720 px" |
| `max_dimensions` | short side ≤ value | | "≤ 1080 px" |
| `containers` | normalized container in list (mp4/m4v/mov from `major_brand`: `qt  ` → mov, else mp4; matroska → mkv; webm) | "MP4" | "MP4 / MOV" |
| `video_codecs` | codec in list | "H.264" | "H.264" |
| `video_profile` | profile for that codec equals (case-insensitive) or is "High 10"/"Main 10" when value is High/Main and bit depth 10 → Fail | "High" | "High" |
| `pixel_format` | pix_fmt in list | "yuv420p · 8-bit" | "yuv420p" |
| `scan` | Progressive (Unknown scan → Unknown) | "progressive" | "progressive" |
| `frame_rate` | (min is null or fps ≥ min − 0.01) and (max is null or fps ≤ max + 0.01) | "25 fps" | "≥ 30 fps" / "≤ 60 fps" / "as recorded" |
| `cfr_required` | value false, or is_vfr == Some(false) | "Constant"/"Variable" | "Constant" |
| `color_sdr` | dynamic range Sdr and every present tag equals expected; **untagged** → Fail with explanation "No color tags; most platforms assume BT.709. Optimize can tag it." | "BT.709" / "untagged" | "BT.709" |
| `hdr` | value "supported" → Pass for any; "not_supported" → Pass only when Sdr | "SDR"/"HDR10" | "SDR only" |
| `faststart` | media.faststart == Some(true); container not MP4/MOV → Pass (not applicable) | "moov at end"/"on" | "moov at front" |
| `audio_codecs` | no audio → handled by `audio_present`; else first audio codec in list | "AAC" | "AAC / Opus" |
| `audio_sample_rate` | rate in list | "44.1 kHz" | "48 kHz" |
| `audio_channels` | channels in list | "Stereo" | "Mono / Stereo / 5.1" |
| `audio_present` (implicit when the profile has any audio rule) | audio stream exists → Pass; none → Warning (never ActionNeeded) | "None" | "Audio track" |
| `max_file_size_mb` | size ≤ value | "148.6 MB" | "≤ 500 MB" |
| `max_duration_s` / `min_duration_s` | duration within | "0:58" | "≤ 3:00" |

Unknown rule ids: skip with a `tracing::warn!`.

### A9.3 Order
`ActionNeeded` → `Warning` → `Unknown` → `Pass`; inside each group, keep the profile's rule order.

### A9.4 Readiness
```
if counts.action > 0: NeedsChanges
elif any Warning check with id in {"aspect_ratios","aspect_range"} and profile.verdict_hint is Some: Uploadable
elif counts.warning > 0: ReadyWithNotes
else: Ready
```

### A9.5 Unpublished line
`unpublished = labels of checks whose status is Unknown because rule.value is null` (not those Unknown because the media value is missing). Labels lower-case, joined with ", ".

### A9.6 Explanation texts
Each rule id has a template in `compat/explain.rs`. Templates are plain English, one sentence, and may use: platform name, actual, expected. Use the profile rule `note` when present instead of the template. Examples:
- frame_rate Warning: "{platform} suggests at least {min} fps. FrameForge never changes fps on its own."
- faststart Warning: "Playback can start late. Fixed with a remux — no re-encode."
- recommended_dimensions Warning: "Below the {expected} recommendation. Resize can't add real detail."

## A10. Plan builder  [`a10_*`]

### A10.1 Target size & upscale
```
target_shape = canvas shape (Orig. = source shape)
match resolution:
  Auto     -> existing rule (profile recommended_dimensions entry for ratio tiles; never upscale on Orig.)
  Hd1080   -> short = 1080 ; dims = shape × short, rounded to even
  Original -> short = src_short ; dims = shape × short, rounded to even
upscale = if target_short > src_short { Some(Upscale { from_short: src_short, to_short: target_short }) } else { None }
```
- When `upscale` is Some: plan bullet "Resized {from}p → {to}p (Lanczos) — no new detail"; validation note: "Scaled … but no real detail was added."
- When `upscale` is Some and Clean up is on: filter chain order is deblock/denoise → scale (Lanczos) → `cas` sharpen (A11 order).

### A10.2 Video: copy or encode
```
needs_filters = enhance.is_some() or deinterlace_effective or sar != 1:1
             or target != (dw, dh) or color_convert_needed or (rotation != 0 and container change needs it)
codec_ok   = profile.video_codecs is null or contains src codec   (null -> use app default H.264)
profile_ok = video_profile rule passes or is absent
pix_ok     = pixel_format rule passes or is absent
cfr_ok     = !force_cfr and !(cfr_required and is_vfr == Some(true))
video_copy = !needs_filters and codec_ok and profile_ok and pix_ok and cfr_ok
```
`deinterlace_effective = settings.deinterlace.unwrap_or(scan is Interlaced*)`.
`color_convert_needed` = HDR source with SDR target, or SD (≤ 576 lines) source scaled to ≥ 720 lines, or full-range source.

### A10.3 Audio: copy or encode
```
if no audio: none
match settings.audio:
  Copy -> copy (warn if profile audio rules fail)
  Aac{..} -> encode
  Auto -> copy if (codec in profile.audio_codecs or rule absent) and (sample_rate rule passes or absent) and (channels rule passes or absent)
          else encode AAC: bitrate = profile audio_bitrate for channel layout or 192k stereo / 128k mono;
                           sample_rate = encoder_hints.audio_sample_rate if profile rule recommends it, else keep (44.1/48)
```

### A10.4 Mode
`Remux` if video_copy and audio copy (or none); `Mixed` if exactly one is copied; `Encode` otherwise.
`nothing_to_change` = Remux and media.faststart != Some(false) and container already MP4 and action == Optimize.

### A10.5 Bullets (max 3, in this priority)
1. Remux → "Remux — video and audio copied as is"; Enhance → "Clean up on {Low|Medium|High}"; Encode → "Re-encode to {H.264|HEVC|AV1}, {balanced|high|small-file} quality"
2. Canvas change → "Canvas {W × H}, with bars|cropped|blurred background"; else faststart fix → "Fast start turned on"; else deinterlace → "Deinterlaced"; else color convert → "Color converted to BT.709"
3. Remux → "Picture quality identical to the original"; else audio → "Audio copied" / "Audio to AAC {kbps} kb/s" + ", {fps} fps kept" (or ", converted to constant {fps} fps")
Nothing to change → single bullet "Nothing to change — this file already fits {platform}".

### A10.6 Output name  [`a10_name_sanitize`, `a10_name_collision`]
```
base = "{stem}_{profile_id}_{W}x{H}"          // Custom: "{stem}_custom_{W}x{H}"
base = replace chars <>:"/\|?* and control chars with "_" ; trim trailing dots/spaces
if upper(base) in {CON,PRN,AUX,NUL,COM1..9,LPT1..9}: base = "_" + base
truncate base so full path ≤ 240 chars
path = output_dir / (base + ".mp4")
if canonical(path) == canonical(source): append "_out"
while exists(path) or exists(path + ".ffpart") or reserved by another queued job: base += "_2", "_3", ...
```

### A10.7 Settings hash  [`a10_settings_hash_stable`]
SHA-256 of canonical JSON (sorted keys) of: `profile_id, canvas, fit, enhance, quality, video_codec, force_cfr, deinterlace` + file `size_bytes` + file mtime. Not `output_dir`, not `encoder` (picture is the same). Previews are valid only when hashes match.

## A11. Filter chain assembly  [`a11_order_fixed`, `a11_off_is_empty`]

```
chain = []
if deinterlace_effective: chain += bwdif
if enhance.deblock (or CleanUp and blocking finding): chain += deblock(strength)
if enhance.denoise: chain += hqdn3d|nlmeans(strength)
if sar != 1: chain += "scale=iw*sar:ih,setsar=1"
chain += canvas graph (COOKBOOK §5) when target != src or fit != none   // Blur makes it a -filter_complex
if enhance.sharpen: chain += cas(strength)
chain += color conversion (COOKBOOK §7) when needed
chain += "format=yuv420p" when encoding H.264 8-bit and source isn't already yuv420p
empty chain + no other reason -> no -vf at all
```
Order is fixed regardless of the order the user toggled things. Preview uses the same function.

## A12. Size estimate  [`a12_estimate`]

```
Remux:            low = high = source size (± audio change) ; basis SourceSize
After preview:    bytes_per_s = clip_bytes / 3 ; mid = bytes_per_s * duration + audio_bitrate/8 * duration
                  low = mid * 0.75 ; high = mid * 1.25 ; basis PreviewEncode
Otherwise:        use profile video_bitrate_kbps for target class (std/high fps) -> mid ; low = mid * 0.6 ; high = mid * 1.2 ; basis ProfileBitrate
                  if no profile bitrate -> None ("—")
Display: "≈ X MB" if high/low < 1.1 else "≈ X–Y MB" (1 decimal under 10 MB, else integer; GB above 1000 MB)
```

## A13. Progress, speed, ETA  [`a13_parse_block`, `a13_eta_after_3s`]

```
on each block from -progress:
  t = out_time_us / 1e6 (ignore negative / N/A)
  progress = clamp(t / duration, 0, 0.999)        // 1.0 only after validation passes
  speed = parse "1.73x" -> 1.73 ; "N/A" -> None
  ema_speed = ema_speed ? 0.3*speed + 0.7*ema_speed : speed
  if elapsed_since_start >= 3s and ema_speed > 0:
      eta = (duration - t) / ema_speed
emit at most every 250 ms
2-pass: progress = pass==1 ? p/2 : 0.5 + p/2
```
ETA label: `m:ss` under an hour, else `h:mm:ss`; prefix "about".

## A14. Error mapping  [`a14_map_error_table`]

Scan stderr tail (last 50 lines) case-insensitively; first match wins:

| Pattern | Code |
|---|---|
| `No space left on device` / OS error 112 | DiskFull |
| `Permission denied` / OS error 5 | PermissionDenied |
| `File name too long` / OS error 206 | PathTooLong |
| `Invalid data found when processing input` (on input) | NotAVideo (probe) / Unreadable (later) |
| `moov atom not found` | Unreadable |
| `Unknown encoder` / `Encoder not found` | EncoderFailed |
| `Cannot load nvcuda.dll` / `No NVENC capable devices` / `OpenEncodeSessionEx failed` / `AMF` init error / `MFX` init error | EncoderFailed |
| `No such filter` | FilterUnavailable |
| exit by our kill | Cancelled |
| timeout | Timeout |
| anything else, exit ≠ 0 | Internal (detail = tail) |

## A15. Quality findings  [`a15_confidence`, `a15_thresholds`]

```
per indicator, per sample: flagged = metric beyond threshold (COOKBOOK §4 / PRD §6.2 starting values, tuned in Phase 5)
n = flagged samples, N = analyzed samples
if n == 0: add to clear[]
elif n == 1 and metric not extreme (≥ 1.5× threshold): add to clear[]     // one odd frame is noise
else: finding with confidence = High if n ≥ 4 (or n == N), Medium if n in 2..3, Low if n == 1 (extreme only)
title/detail from templates; "seen in n of N samples"
black/freeze: report as finding with timestamps when any segment found (confidence High; they're exact detectors)
```

## A16. Job state machine  [`a16_transitions`]

```
Queued     -> Preparing | Cancelled
Preparing  -> Encoding | Failed | Cancelled
Encoding   -> Validating | Failed | Cancelled
Validating -> Done | DoneWithWarnings | Failed
Done/DoneWithWarnings/Failed/Cancelled -> (terminal; retry creates a NEW job)
any other transition -> error (bug)
HW fallback: Encoding --(EncoderFailed on HW)--> Preparing (encoder = CPU, note recorded) -> Encoding   // once only
```

## A17. Validation  [`a17_validate_*`]

Hard (→ Failed): file missing/empty/unreadable; no video stream; resolution ≠ plan; codec ≠ plan; container ≠ plan; duration off by > max(0.5 s, 1 %); audio expected but missing.
Soft (→ DoneWithWarnings): fps off by > 0.01; pix_fmt ≠ plan; color tags ≠ plan; sample rate/channels ≠ plan; rotation metadata present after re-encode; A/V duration diff > 0.2 s; size outside estimate range by > 50 % (info only).
Every check produces a `ValidationCheck` row with a human label (UI-SPEC §6.3 list).

## A18. Cache

```
cache_dir/
  thumbs/{hash}.jpg            hash = sha256(canonical path + size + mtime)[..16]
  samples/{hash}/{i}.png
  previews/{hash}/{settings_hash}/p{i}_a.png, p{i}_b.png, clip.mp4
  jobs/{job_id}/               temp (2-pass logs) — removed when the job ends
Eviction: when total > limit (default 2 GB), delete oldest previews/, then samples/, then thumbs/ (by mtime) until under 80 % of limit.
Never delete anything outside cache_dir. Assert prefix before every delete.
```
