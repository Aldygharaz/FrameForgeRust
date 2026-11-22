use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Ready,
    ReadyWithNotes,
    Uploadable,
    NeedsChanges,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default, TS)]
#[ts(export)]
pub struct CompatCounts {
    pub pass: u32,
    pub warning: u32,
    pub action: u32,
    pub unknown: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Warning,
    ActionNeeded,
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RuleStatus {
    Required,
    Recommended,
    Optional,
    Unknown,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Official,
    OfficialAds,
    OfficialApi,
    Community,
    AppDefault,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct Check {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub actual: Option<String>,
    pub expected: Option<String>,
    pub rule_status: RuleStatus,
    pub source_type: SourceType,
    pub verified: bool,
    pub explanation: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct CompatReport {
    pub file_id: String,
    pub profile_id: String,
    pub readiness: Readiness,
    pub counts: CompatCounts,
    pub checks: Vec<Check>,
    pub verdict_hint: Option<String>,
    pub unpublished: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, TS)]
#[ts(export)]
pub struct CompatSummary {
    pub profile_id: String,
    pub readiness: Readiness,
    pub counts: CompatCounts,
}
