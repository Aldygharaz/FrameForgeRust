use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct QualityReport {
    pub samples: Vec<SamplePoint>,
    pub findings: Vec<Finding>,
    pub clear: Vec<String>,
    pub unavailable: Vec<UnavailableIndicator>,
    pub sampled_only: bool,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct SamplePoint {
    pub index: u32,
    pub time_s: f64,
    pub frame_path: String,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub confidence: Confidence,
    pub sample_indexes: Vec<u32>,
    pub suggests: Option<String>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export)]
pub struct UnavailableIndicator {
    pub id: String,
    pub reason: String,
}
