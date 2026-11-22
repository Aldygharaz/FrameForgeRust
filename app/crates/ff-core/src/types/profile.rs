use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{RuleStatus, SourceType};

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct ProfileSummary {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub platform: String,
    pub placement: String,
    pub context: String,
    pub context_label: String,
    pub enabled: bool,
    pub pinned: bool,
    pub last_verified: Option<String>,
    pub sources: Vec<Source>,
    pub verification_notes: String,
    pub verification_notes_short: Option<String>,
    pub verdict_hint: Option<String>,
    pub is_builtin: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct RuleInfo {
    pub id: String,
    pub label: String,
    pub value_formatted: String,
    pub status: RuleStatus,
    pub source_type: SourceType,
    pub verified: bool,
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct ProfileDetail {
    pub summary: ProfileSummary,
    pub rules: Vec<RuleInfo>,
}
