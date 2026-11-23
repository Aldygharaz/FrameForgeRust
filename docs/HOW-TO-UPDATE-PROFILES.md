# How to Update and Create Platform Profiles

FrameForge relies on transparent JSON profile files to evaluate video compliance and synthesize export encoding plans. Platform requirements change over time as social media platforms evolve their intake pipelines. This guide explains how to update existing profiles or create custom ones.

---

## 1. Where Profiles Live

- **Bundled Defaults:** Stored in the `profiles/` directory in the repository and bundled with the app.
- **User Custom Profiles:** Stored in `%APPDATA%\FrameForge\profiles\`.
- **Precedence Rule:** If a user profile shares the same `id` as a bundled profile, the profile with the higher `version` integer wins.

---

## 2. Profile File Structure (Schema v1)

Each profile is a single `.json` file adhering to schema version 1.

```jsonc
{
  "schema": 1,
  "id": "youtube-standard",            // Unique kebab-case identifier
  "version": 1,                        // Integer, increment when updating
  "enabled": true,                     // Active in profile registry
  "pinned": true,                      // Shown on the Check screen destination list
  "platform": "YouTube",               // Platform brand name
  "placement": "Standard (landscape)", // Specific target placement
  "name": "YouTube",                   // Main display name
  "context_label": "Organic · 16:9",   // Second line context in UI
  "context": "organic",                // "organic" | "ads" | "api"
  "last_verified": "2026-11-23",       // YYYY-MM-DD verification date
  "sources": [
    {
      "title": "YouTube Recommended upload encoding settings",
      "url": "https://support.google.com/youtube/answer/1722171"
    }
  ],
  "verification_notes": "Re-verified against official Google documentation.",
  "rules": {
    "containers": {
      "value": ["mp4", "mov"],
      "status": "recommended",
      "source_type": "official",
      "verified": true,
      "note": "MP4 container is strongly recommended for standard uploads."
    }
  },
  "encoder_hints": {
    "closed_gop": true,
    "gop_seconds": 0.5,
    "bframes": 2,
    "profile": "high",
    "audio_sample_rate": 48000
  }
}
```

---

## 3. Rule Anatomy & Compatibility Capping

Every rule inside `"rules"` has five fields:

| Field | Type | Description |
|---|---|---|
| `value` | Any \| null | Target value, list of permitted values, or range. `null` means unconstrained. |
| `status` | String | `"required"`, `"recommended"`, `"optional"`, or `"unknown"`. |
| `source_type` | String | `"official"`, `"official_ads"`, `"official_api"`, `"community"`, or `"app_default"`. |
| `verified` | Boolean | `true` if re-checked against primary sources; `false` if speculative or unconfirmed. |
| `note` | String | Short explanation displayed in the UI when the check evaluates. |

### Severity Capping Rules in the Engine:
- **Action Needed (Fail):** Can **only** be triggered if `status == "required"` AND `source_type == "official"` AND `verified == true`.
- **Warning:** Any check failure where `source_type != "official"` or `verified == false` is capped at a Warning, tagging the rule as unverified in the UI.
- **Unknown:** If `status == "unknown"` or `value == null`, the result displays as Unknown without failing compliance.

---

## 4. Supported Rule Identifiers

| Rule Key | Expected Value Format | Purpose |
|---|---|---|
| `aspect_ratios` | `["16:9", "9:16", "1:1"]` | Target aspect ratios. |
| `aspect_range` | `{ "min": "9:16", "max": "1.91:1" }` | Acceptable bounding ratio range. |
| `recommended_dimensions` | `[{ "aspect": "16:9", "w": 1920, "h": 1080 }]` | Ideal resolution targets. |
| `min_dimensions` | `{ "short_side": 720 }` | Minimum allowed resolution. |
| `max_dimensions` | `{ "short_side": 2160 }` | Maximum supported resolution. |
| `containers` | `["mp4", "mov", "webm"]` | Allowed container file formats. |
| `video_codecs` | `["h264", "hevc", "av1", "vp9"]` | Supported video stream codecs. |
| `pixel_format` | `["yuv420p"]` | Allowed pixel and chroma subsampling formats. |
| `scan` | `"progressive"` | Progressive vs Interlaced scanning requirement. |
| `frame_rate` | `{ "preserve_source": true, "common": [24, 25, 30, 60] }` | Allowed or recommended framerates. |
| `cfr_required` | `true` or `false` | Constant frame rate requirement. |
| `color_sdr` | `{ "primaries": "bt709", "transfer": "bt709", "matrix": "bt709", "range": "tv" }` | Color tagging requirements. |
| `faststart` | `true` | Requires moov atom at beginning of MP4/MOV container. |
| `video_bitrate_kbps` | Bitrate tables per resolution tier | Target bitrate boundaries. |
| `audio_codecs` | `["aac", "opus"]` | Supported audio formats. |
| `audio_sample_rate` | `[48000, 44100]` | Allowed audio sample rates (Hz). |
| `audio_channels` | `[1, 2, 6]` | Mono (1), Stereo (2), 5.1 Surround (6). |
| `max_file_size_mb` | Number (e.g. `2048`) | File size limit in megabytes. |
| `max_duration_s` | Number (e.g. `60`) | Maximum duration in seconds. |

---

## 5. Verification & Testing

When adding or updating a profile:

1. **JSON Syntax Validation:**
   Ensure the JSON file is valid JSON (no trailing commas in standard JSON).
2. **Run Engine Profile Tests:**
   ```powershell
   cargo test --manifest-path app/Cargo.toml -p ff-core profiles
   ```
   This verifies all bundled profiles deserialize cleanly and contain required keys.
3. **Bump the Version:**
   Always increment `"version": <n>` and update `"last_verified": "YYYY-MM-DD"`.
4. **Cite Sources:**
   Always include official documentation links in `"sources"` to keep the compatibility engine auditable.
