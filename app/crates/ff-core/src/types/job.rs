use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::plan::{ExportSettings, PlanSummary};
use crate::error::AppError;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JobState {
    Queued,
    Preparing,
    Encoding,
    Validating,
    Done,
    DoneWithWarnings,
    Failed,
    Cancelled,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ValidationResult {
    Pass,
    Warn,
    Fail,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct ValidationCheck {
    pub id: String,
    pub label: String,
    pub result: ValidationResult,
    pub detail: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct CompareRow {
    pub label: String,
    pub before: String,
    pub after: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct ExportReport {
    pub output_path: String,
    pub output_size: u64,
    pub encoder_used: String,
    pub fell_back_to_cpu: bool,
    pub compare: Vec<CompareRow>,
    pub validation: Vec<ValidationCheck>,
    pub notes: Vec<String>,
    pub filters: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct Job {
    pub id: String,
    pub file_id: String,
    pub source_path: String,
    pub source_stem: String,
    pub thumb_path: Option<String>,
    pub profile_id: String,
    pub profile_name: String,
    pub settings: ExportSettings,
    pub plan: PlanSummary,
    pub state: JobState,
    pub progress: Option<f32>,
    pub speed: Option<f32>,
    pub eta_s: Option<u32>,
    pub stage_line: String,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub report: Option<ExportReport>,
    pub error: Option<AppError>,
}
