use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::quality::QualityReport;
use crate::error::AppError;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct FileEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    pub stem: String,
    pub size_bytes: u64,
    pub state: FileState,
    pub thumb_path: Option<String>,
    pub poster_path: Option<String>,
    pub media: Option<MediaInfo>,
    pub quality: Option<QualityReport>,
    pub error: Option<AppError>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FileState {
    Probing,
    Scanning { done: u32, total: u32 },
    Ready,
    Error,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Default)]
#[ts(export)]
pub struct MediaInfo {
    pub container: Option<String>,
    pub container_label: Option<String>,
    pub duration_s: Option<f64>,
    pub size_bytes: u64,
    pub overall_bitrate: Option<u64>,
    pub faststart: Option<bool>,
    pub video_stream_count: u32,
    pub video: Option<VideoInfo>,
    pub audio: Vec<AudioInfo>,
    pub other_streams: Vec<OtherStream>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct VideoInfo {
    pub codec: String,
    pub codec_label: String,
    pub profile: Option<String>,
    pub level: Option<String>,
    pub width: u32,
    pub height: u32,
    pub display_width: u32,
    pub display_height: u32,
    pub orientation: Orientation,
    pub sar: Option<Rational>,
    pub dar_label: Option<String>,
    pub pix_fmt: Option<String>,
    pub bit_depth: Option<u8>,
    pub bit_depth_inferred: bool,
    pub fps_nominal: Option<Rational>,
    pub fps_avg: Option<Rational>,
    pub is_vfr: Option<bool>,
    pub bitrate: Option<u64>,
    pub bitrate_estimated: bool,
    pub scan: Scan,
    pub color_range: Option<String>,
    pub color_primaries: Option<String>,
    pub color_transfer: Option<String>,
    pub color_space: Option<String>,
    pub dynamic_range: DynamicRange,
    pub rotation: u16,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export)]
pub struct Rational {
    pub num: i64,
    pub den: i64,
}

impl Rational {
    pub fn new(num: i64, den: i64) -> Self {
        Self { num, den }
    }

    pub fn as_f64(&self) -> f64 {
        if self.den != 0 {
            self.num as f64 / self.den as f64
        } else {
            0.0
        }
    }

    pub fn reduced(&self) -> Self {
        if self.den == 0 {
            return *self;
        }
        let g = Self::gcd(self.num, self.den);
        let num = self.num / g;
        let den = self.den / g;
        if den < 0 {
            Self {
                num: -num,
                den: -den,
            }
        } else {
            Self { num, den }
        }
    }

    fn gcd(mut a: i64, mut b: i64) -> i64 {
        a = a.abs();
        b = b.abs();
        while b != 0 {
            let t = b;
            b = a % b;
            a = t;
        }
        if a == 0 {
            1
        } else {
            a
        }
    }
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Orientation {
    Vertical,
    Horizontal,
    Square,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Scan {
    Progressive,
    InterlacedTff,
    InterlacedBff,
    Unknown,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DynamicRange {
    Sdr,
    Hdr10,
    Hlg,
    Unknown,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export)]
pub struct AudioInfo {
    pub index: u32,
    pub codec: String,
    pub codec_label: String,
    pub profile: Option<String>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
    pub channel_layout: Option<String>,
    pub bitrate: Option<u64>,
    pub duration_s: Option<f64>,
    pub language: Option<String>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export)]
pub struct OtherStream {
    pub index: u32,
    pub kind: String,
    pub codec: Option<String>,
}
