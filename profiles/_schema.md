# Profile schema (v1)

One JSON file per profile. `ff-core::profiles` must reject files that break these rules (collect the error, skip the file, never crash).

```jsonc
{
  "schema": 1,
  "id": "youtube-standard",            // unique, kebab-case, used in output names
  "version": 1,                        // bump when values change; higher user version overrides bundled
  "enabled": true,
  "pinned": true,                      // shown in the Destination list on the Check screen
  "platform": "YouTube",
  "placement": "Standard (landscape)",
  "name": "YouTube",                   // display name in the UI
  "context_label": "Organic · 16:9",   // second line in the Destination list
  "context": "organic",                // organic | ads | api   — never mix contexts in one profile
  "last_verified": "2026-11-23",       // date the sources were last re-checked
  "sources": [ { "title": "...", "url": "https://..." } ],
  "verification_notes": "free text",
  "verification_notes_short": null,    // optional one-liner appended to the verdict sub (e.g. TikTok: no official spec)
  "verdict_hint": null,                // optional sub-line for the "Uploadable" verdict (e.g. vertical on YouTube)
  "rules": { "<rule_id>": Rule, ... },
  "encoder_hints": { ... }             // optional, see below
}
```

## Rule

```jsonc
{
  "value": <any | null>,
  "status": "required" | "recommended" | "optional" | "unknown",
  "source_type": "official" | "official_ads" | "official_api" | "community" | "app_default",
  "verified": true,                    // false = not re-checked on last_verified date
  "note": "short human explanation shown in the UI"
}
```

Compat engine caps:
- `status: unknown` or `value: null` → check result **Unknown**.
- `source_type` ≠ `official` (for an organic profile) → max **Warning**.
- `verified: false` → max **Warning**, UI tags it "unverified".
- Only `required` + `official` + `verified` can produce **Action needed**.

## Known rule ids (all optional; unknown ids are ignored with a log line)

| id | value type |
|---|---|
| `aspect_ratios` | `["16:9", ...]` preferred ratios |
| `aspect_range` | `{ "min": "9:16", "max": "1.91:1" }` accepted range (portrait→landscape) |
| `recommended_dimensions` | `[{ "aspect": "16:9", "w": 1920, "h": 1080 }]` |
| `min_dimensions` | `{ "short_side": 720 }` |
| `max_dimensions` | `{ "short_side": 1080 }` |
| `containers` | `["mp4", "mov"]` (ffprobe format names normalized: mp4/mov/m4v → `mp4` or `mov` by major brand) |
| `video_codecs` | `["h264", "hevc", "av1", "vp9"]` |
| `video_profile` | `{ "h264": "high" }` |
| `pixel_format` | `["yuv420p"]` |
| `scan` | `"progressive"` |
| `frame_rate` | `{ "preserve_source": true, "common": [24,25,30,48,50,60], "min": 30, "max": null }` |
| `cfr_required` | `true/false` |
| `color_sdr` | `{ "primaries": "bt709", "transfer": "bt709", "matrix": "bt709", "range": "tv" }` |
| `hdr` | `"supported" | "not_supported" | null` |
| `faststart` | `true` |
| `video_bitrate_kbps` | `{ "sdr": { "<short_side>": { "std": n, "high": n } }, "hdr": { ... } }` — `std` = 24/25/30 fps, `high` = 48/50/60 fps; ranges as `[lo, hi]` |
| `audio_codecs` | `["aac", "opus"]` |
| `audio_sample_rate` | `[48000]` |
| `audio_channels` | `[1, 2, 6]` |
| `audio_bitrate_kbps` | `{ "mono": 128, "stereo": 384, "5.1": 512 }` |
| `max_file_size_mb` | number |
| `max_duration_s` | number |
| `min_duration_s` | number |

## encoder_hints (applied by `plan` only when encoding H.264/HEVC)

```jsonc
{ "closed_gop": true, "gop_seconds": 0.5, "bframes": 2, "profile": "high", "audio_sample_rate": 48000 }
```
