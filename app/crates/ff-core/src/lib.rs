pub mod compat;
pub mod enhance;
pub mod error;
pub mod exec;
pub mod files;
pub mod hw;
pub mod inspect;
pub mod jobs;
pub mod media_cache;
pub mod paths;
pub mod plan;
pub mod preview;
pub mod profiles;
pub mod quality;
pub mod report;
pub mod settings;
pub mod tools;
pub mod types;
pub mod validate;

pub use compat::{check as check_compat, summary as compat_summary};
pub use enhance::{enhance_filters, NoneBackend, UpscalerBackend};
pub use error::{AppError, ErrorCode};
pub use files::FileRegistry;
pub use hw::retest_encoders;
pub use jobs::JobManager;
pub use plan::{batch_plan, build_plan, BatchPlanResult, BatchSkippedFile, BuiltPlan, PlanCtx};
pub use preview::render_preview_sync;
pub use profiles::ProfileRegistry;
pub use quality::{
    compute_sample_timestamps, extract_full_res_sample, extract_sample_frames, run_quality_scan,
    run_quality_scan_with_threads,
};
pub use settings::{error_headline, load_settings, save_settings};
pub use types::*;
pub use validate::validate_output;
