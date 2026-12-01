use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Action {
    Check,
    Optimize,
    Enhance,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Canvas {
    Keep,
    Ratio16x9,
    Ratio9x16,
    Ratio1x1,
    Ratio4x5,
    Custom { width: u32, height: u32 },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Fit {
    Fit,
    Crop,
    Blur,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EnhancePreset {
    CleanUp,
    Denoise,
    Sharpen,
    Resize,
    Custom,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Strength {
    Low,
    Medium,
    High,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DenoiseKind {
    Fast,
    HighQuality,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct EnhanceSettings {
    pub preset: EnhancePreset,
    pub strength: Strength,
    pub deblock: bool,
    pub denoise: Option<DenoiseKind>,
    pub sharpen: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(tag = "mode", rename_all = "snake_case")]
#[ts(export)]
pub enum QualityMode {
    Balanced,
    High,
    Small,
    CustomCrf { crf: u8 },
    TargetSize { megabytes: u32 },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VideoCodecChoice {
    H264,
    Hevc,
    Av1,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(tag = "mode", rename_all = "snake_case")]
#[ts(export)]
pub enum AudioChoice {
    Auto,
    Copy,
    Aac { kbps: u32, sample_rate: Option<u32> },
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(tag = "mode", rename_all = "snake_case")]
#[ts(export)]
pub enum EncoderChoice {
    Auto,
    Cpu,
    Named { name: String },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ResolutionChoice {
    #[default]
    Auto,
    Hd1080,
    Original,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct Upscale {
    pub from_short: u32,
    pub to_short: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct ExportSettings {
    pub profile_id: String,
    pub action: Action,
    pub canvas: Canvas,
    pub fit: Fit,
    pub enhance: Option<EnhanceSettings>,
    pub quality: QualityMode,
    pub video_codec: VideoCodecChoice,
    pub force_cfr: bool,
    pub deinterlace: Option<bool>,
    pub audio: AudioChoice,
    #[serde(default)]
    pub output_dir: Option<String>,
    pub encoder: EncoderChoice,
    #[serde(default)]
    pub resolution: ResolutionChoice,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PlanMode {
    Remux,
    Encode,
    Mixed,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EstimateBasis {
    SourceSize,
    PreviewEncode,
    ProfileBitrate,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct SizeEstimate {
    pub low_bytes: u64,
    pub high_bytes: u64,
    pub basis: EstimateBasis,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct PlanSummary {
    pub mode: PlanMode,
    pub bullets: Vec<String>,
    pub output_path: String,
    pub output_name: String,
    pub target_width: u32,
    pub target_height: u32,
    pub estimate: Option<SizeEstimate>,
    pub needs_preview: bool,
    pub settings_hash: String,
    pub warnings: Vec<String>,
    pub nothing_to_change: bool,
    #[serde(default)]
    pub replaces_existing: Option<String>,
    #[serde(default)]
    pub upscale: Option<Upscale>,
}
