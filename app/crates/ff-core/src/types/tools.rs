use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct ToolsStatus {
    pub ffmpeg: Option<ToolInfo>,
    pub ffprobe: Option<ToolInfo>,
    pub ok: bool,
    pub problem: Option<AppError>,
    pub filters: Vec<String>,
    pub encoders: Vec<EncoderInfo>,
}

impl ToolsStatus {
    pub fn ffmpeg_path(&self) -> Option<std::path::PathBuf> {
        self.ffmpeg
            .as_ref()
            .map(|t| std::path::PathBuf::from(&t.path))
    }
    pub fn ffprobe_path(&self) -> Option<std::path::PathBuf> {
        self.ffprobe
            .as_ref()
            .map(|t| std::path::PathBuf::from(&t.path))
    }
    pub fn has_filter(&self, name: &str) -> bool {
        self.filters.iter().any(|f| f.eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Clone)]
pub struct ToolPaths {
    pub ffmpeg: std::path::PathBuf,
    pub ffprobe: std::path::PathBuf,
    pub filters: Vec<String>,
}

impl ToolPaths {
    pub fn has_filter(&self, name: &str) -> bool {
        self.filters.iter().any(|f| f.eq_ignore_ascii_case(name))
    }
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export)]
pub struct ToolInfo {
    pub path: String,
    pub version: String,
    pub is_master_build: bool,
    pub configuration: String,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export)]
pub struct EncoderInfo {
    pub name: String,
    pub kind: EncoderKind,
    pub codec: String,
    pub smoke_test: SmokeTest,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EncoderKind {
    Cpu,
    Nvenc,
    Amf,
    Qsv,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SmokeTest {
    NotRun,
    Passed,
    Failed { reason: String },
}
