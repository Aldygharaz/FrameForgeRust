pub mod compat;
pub mod job;
pub mod media;
pub mod plan;
pub mod preview;
pub mod profile;
pub mod quality;
pub mod settings;
pub mod tools;

pub use compat::*;
pub use job::*;
pub use media::*;
pub use plan::*;
pub use preview::*;
pub use profile::*;
pub use quality::*;
pub use settings::*;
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

        let _ = FileEntry::export();
        let _ = FileState::export();
        let _ = MediaInfo::export();
        let _ = VideoInfo::export();
        let _ = Rational::export();
        let _ = Orientation::export();
        let _ = Scan::export();
        let _ = DynamicRange::export();
        let _ = AudioInfo::export();
        let _ = OtherStream::export();
        let _ = QualityReport::export();
        let _ = SamplePoint::export();
        let _ = Finding::export();
        let _ = Confidence::export();
        let _ = UnavailableIndicator::export();

        let _ = ProfileSummary::export();
        let _ = Source::export();
        let _ = Readiness::export();
        let _ = CompatCounts::export();
        let _ = CheckStatus::export();
        let _ = RuleStatus::export();
        let _ = SourceType::export();
        let _ = Check::export();
        let _ = CompatReport::export();
        let _ = CompatSummary::export();
        let _ = RuleInfo::export();
        let _ = ProfileDetail::export();

        let _ = Action::export();
        let _ = Canvas::export();
        let _ = Fit::export();
        let _ = EnhancePreset::export();
        let _ = Strength::export();
        let _ = DenoiseKind::export();
        let _ = EnhanceSettings::export();
        let _ = QualityMode::export();
        let _ = VideoCodecChoice::export();
        let _ = AudioChoice::export();
        let _ = EncoderChoice::export();
        let _ = ResolutionChoice::export();
        let _ = Upscale::export();
        let _ = ExportSettings::export();
        let _ = PlanMode::export();
        let _ = EstimateBasis::export();
        let _ = SizeEstimate::export();
        let _ = PlanSummary::export();
        let _ = PreviewResult::export();
        let _ = PreviewFrame::export();

        let _ = JobState::export();
        let _ = ValidationResult::export();
        let _ = ValidationCheck::export();
        let _ = CompareRow::export();
        let _ = ExportReport::export();
        let _ = Job::export();

        let _ = Theme::export();
        let _ = AppSettings::export();
        let _ = SettingsPatch::export();
        let _ = ToolsSource::export();
        let _ = SettingsState::export();
    }
}
