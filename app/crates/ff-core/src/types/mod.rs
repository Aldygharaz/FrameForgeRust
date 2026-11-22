pub mod tools;

pub use tools::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AppError, ErrorCode};
    use ts_rs::TS;

    #[test]
    fn export_bindings() {
        let _ = AppError::export();
        let _ = ErrorCode::export();
        let _ = ToolsStatus::export();
        let _ = ToolInfo::export();
        let _ = EncoderInfo::export();
        let _ = EncoderKind::export();
        let _ = SmokeTest::export();
    }
}
