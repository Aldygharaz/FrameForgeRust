use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::types::{RuleStatus, Source, SourceType};

fn default_verified() -> bool {
    true
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Rule {
    pub value: serde_json::Value,
    pub status: RuleStatus,
    pub source_type: SourceType,
    #[serde(default = "default_verified")]
    pub verified: bool,
    pub note: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct EncoderHints {
    #[serde(default)]
    pub closed_gop: Option<bool>,
    #[serde(default)]
    pub gop_seconds: Option<f64>,
    #[serde(default)]
    pub bframes: Option<u32>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub audio_sample_rate: Option<u32>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ProfileFile {
    pub schema: u32,
    pub id: String,
    pub version: u32,
    pub enabled: bool,
    pub pinned: bool,
    pub platform: String,
    pub placement: String,
    pub name: String,
    pub context_label: String,
    pub context: String, // "organic" | "ads" | "api"
    pub last_verified: Option<String>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub verification_notes: String,
    pub verification_notes_short: Option<String>,
    pub verdict_hint: Option<String>,
    pub rules: IndexMap<String, Rule>,
    #[serde(default)]
    pub encoder_hints: EncoderHints,
}
