use super::plan::SizeEstimate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct PreviewResult {
    pub file_id: String,
    pub settings_hash: String,
    pub frames: Vec<PreviewFrame>,
    pub clip_path: Option<String>,
    pub estimate: Option<SizeEstimate>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct PreviewFrame {
    pub sample_index: u32,
    pub time_s: f64,
    pub original_path: String,
    pub processed_path: String,
}
