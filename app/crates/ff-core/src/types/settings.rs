use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::plan::{Action, EncoderChoice};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Theme {
    Dark,
    Light,
    System,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct AppSettings {
    pub theme: Theme,
    pub output_dir: String,
    pub cache_dir: Option<String>,
    pub replace_existing: bool,
    pub encoder: EncoderChoice,
    pub max_concurrent_jobs: u8,
    pub thread_limit: u16,
    pub preview_frames: u8,
    pub default_action: Action,
    pub ffmpeg_dir_override: Option<String>,
    pub pinned_profiles: Vec<String>,
    pub last_profile_id: Option<String>,
    pub cache_limit_gb: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            output_dir: String::new(),
            cache_dir: None,
            replace_existing: false,
            encoder: EncoderChoice::Auto,
            max_concurrent_jobs: 1,
            thread_limit: 0,
            preview_frames: 4,
            default_action: Action::Optimize,
            ffmpeg_dir_override: None,
            pinned_profiles: vec![
                "instagram-reels".into(),
                "tiktok-vertical".into(),
                "youtube-shorts".into(),
                "youtube-standard".into(),
            ],
            last_profile_id: Some("instagram-reels".into()),
            cache_limit_gb: 2,
        }
    }
}
