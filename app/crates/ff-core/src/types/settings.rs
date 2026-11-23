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
#[serde(default, rename_all = "snake_case")]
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
    pub disabled_profiles: Vec<String>,
    pub last_profile_id: Option<String>,
    pub cache_limit_gb: u16,
    pub settings_version: u32,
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
            disabled_profiles: Vec::new(),
            last_profile_id: Some("instagram-reels".into()),
            cache_limit_gb: 2,
            settings_version: 1,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, TS)]
#[serde(default, rename_all = "snake_case")]
#[ts(export)]
pub struct SettingsPatch {
    #[ts(optional)]
    pub theme: Option<Theme>,
    #[ts(optional)]
    pub output_dir: Option<String>,
    #[ts(optional)]
    pub cache_dir: Option<Option<String>>,
    #[ts(optional)]
    pub replace_existing: Option<bool>,
    #[ts(optional)]
    pub encoder: Option<EncoderChoice>,
    #[ts(optional)]
    pub max_concurrent_jobs: Option<u8>,
    #[ts(optional)]
    pub thread_limit: Option<u16>,
    #[ts(optional)]
    pub preview_frames: Option<u8>,
    #[ts(optional)]
    pub default_action: Option<Action>,
    #[ts(optional)]
    pub ffmpeg_dir_override: Option<Option<String>>,
    #[ts(optional)]
    pub pinned_profiles: Option<Vec<String>>,
    #[ts(optional)]
    pub disabled_profiles: Option<Vec<String>>,
    #[ts(optional)]
    pub last_profile_id: Option<Option<String>>,
    #[ts(optional)]
    pub cache_limit_gb: Option<u16>,
    #[ts(optional)]
    pub settings_version: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ToolsSource {
    Bundled,
    Custom,
    Path,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub struct SettingsState {
    pub settings: AppSettings,
    pub cpu_threads: u16,
    pub cache_bytes: u64,
    pub output_free_bytes: Option<u64>,
    pub restart_needed: bool,
    pub tools_source: ToolsSource,
    #[serde(default)]
    pub corrupt_recovered: bool,
}
