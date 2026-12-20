//! Quality analysis thresholds and criteria.
//!
//! Tuned against test media in `app/testdata/`:
//! - `h264_1080p30_169.mp4`: clean reference baseline (flags nothing)
//! - `noisy.mp4`: noise level detector
//! - `blocky.mp4`: blockdetect and low bpp
//! - `soft.mp4`: blurdetect
//! - `interlaced_1080i.mp4`: idet
//! - `black_segment.mp4`: blackdetect
//! - `freeze_segment.mp4`: freezedetect
//! - `letterbox.mp4`: cropdetect letterbox/pillarbox

/// Noise threshold (signalstats YDIF or high variance).
/// Tuned at 960px analysis scale (Phase 6I): clean 1080p = 2.07, noisy.mp4 = 5.44.
pub const NOISE_THRESHOLD_YDIF: f64 = 3.8;
pub const NOISE_EXTREME_FACTOR: f64 = 1.3; // >= 4.94 is extreme

/// Blockiness threshold (blockdetect block mean).
/// Note: blockdetect is marked unavailable per PHASE-5 Step 3 due to false positives
/// on clean sharp graphics/text; compression artifacts are evaluated via Bits-Per-Pixel (bpp).
pub const BLOCK_THRESHOLD: f64 = 50.0;
pub const BLOCK_EXTREME_FACTOR: f64 = 1.5;

/// Blur threshold (blurdetect blur mean).
/// Tuned at 960px analysis scale (Phase 6I): clean = 4.95, interlaced = 5.82, soft.mp4 = 7.53.
pub const BLUR_THRESHOLD: f64 = 6.5;
pub const BLUR_EXTREME_FACTOR: f64 = 1.12; // >= 7.28 is extreme

/// Minimum duration (in seconds) for a detected black segment to be reported.
pub const BLACK_MIN_DURATION_S: f64 = 0.5;

/// Minimum duration (in seconds) for a detected frozen segment to be reported.
pub const FREEZE_MIN_DURATION_S: f64 = 2.0;

/// Bits per pixel (bpp) thresholds for H.264.
/// bpp = bitrate / (width * height * fps)
pub const BPP_H264_LOW: f64 = 0.05;
pub const BPP_H264_VERY_LOW: f64 = 0.03;

/// Multiplier for HEVC and AV1 codecs due to higher compression efficiency.
pub const BPP_HEVC_AV1_MULTIPLIER: f64 = 0.6;

/// Minimum ratio of dominant interlaced field frames (TFF or BFF) in idet to flag interlacing.
/// In real interlaced video, fields have a consistent dominant cadence (> 60%).
pub const INTERLACED_RATIO_THRESHOLD: f64 = 0.60;

/// Cropdetect threshold: if detected crop height is < 0.90 of display height,
/// letterbox is present.
pub const LETTERBOX_CROP_RATIO: f64 = 0.90;
