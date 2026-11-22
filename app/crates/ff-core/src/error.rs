use serde::{Deserialize, Serialize};
use std::io;
use ts_rs::TS;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
#[ts(export)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<String>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    ToolsMissing,
    ToolsTooOld,
    NotAVideo,
    Unreadable,
    UnsupportedStream,
    PermissionDenied,
    DiskFull,
    PathTooLong,
    OutputCollision,
    OutputEqualsInput,
    EncoderFailed,
    FilterUnavailable,
    PreviewOutdated,
    InvalidSettings,
    ProfileInvalid,
    Cancelled,
    Timeout,
    Internal,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail,
        }
    }

    pub fn timeout() -> Self {
        Self {
            code: ErrorCode::Timeout,
            message: "The operation timed out.".to_string(),
            detail: None,
        }
    }

    pub fn internal(detail: impl std::fmt::Display) -> Self {
        Self {
            code: ErrorCode::Internal,
            message: "An internal error occurred.".to_string(),
            detail: Some(detail.to_string()),
        }
    }

    pub fn tools_missing(msg: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            code: ErrorCode::ToolsMissing,
            message: msg.into(),
            detail,
        }
    }

    pub fn tools_too_old(msg: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            code: ErrorCode::ToolsTooOld,
            message: msg.into(),
            detail,
        }
    }
}

impl From<io::Error> for AppError {
    fn from(err: io::Error) -> Self {
        let code = match err.kind() {
            io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
            _ => ErrorCode::Internal,
        };
        Self {
            code,
            message: err.to_string(),
            detail: None,
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        Self {
            code: ErrorCode::ProfileInvalid,
            message: "Failed to parse JSON data.".to_string(),
            detail: Some(err.to_string()),
        }
    }
}
