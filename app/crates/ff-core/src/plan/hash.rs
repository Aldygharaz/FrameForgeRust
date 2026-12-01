use crate::types::ExportSettings;
use sha2::{Digest, Sha256};

#[derive(serde::Serialize)]
struct CanonicalSettings<'a> {
    canvas: &'a crate::types::Canvas,
    deinterlace: Option<bool>,
    enhance: Option<&'a crate::types::EnhanceSettings>,
    fit: crate::types::Fit,
    force_cfr: bool,
    mtime: u64,
    profile_id: &'a str,
    quality: &'a crate::types::QualityMode,
    size_bytes: u64,
    video_codec: crate::types::VideoCodecChoice,
    preview_frames: u8,
    resolution: crate::types::ResolutionChoice,
}

pub fn compute_settings_hash(
    settings: &ExportSettings,
    size_bytes: u64,
    mtime: u64,
    preview_frames: u8,
) -> String {
    let canonical = CanonicalSettings {
        canvas: &settings.canvas,
        deinterlace: settings.deinterlace,
        enhance: settings.enhance.as_ref(),
        fit: settings.fit,
        force_cfr: settings.force_cfr,
        mtime,
        profile_id: &settings.profile_id,
        quality: &settings.quality,
        size_bytes,
        video_codec: settings.video_codec,
        preview_frames,
        resolution: settings.resolution,
    };

    let json = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        Action, AudioChoice, Canvas, EncoderChoice, Fit, QualityMode, VideoCodecChoice,
    };

    #[test]
    fn a10_settings_hash_stable() {
        let mut s1 = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: Some("C:\\FolderA".into()),
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        };

        let mut s2 = s1.clone();
        s2.output_dir = Some("D:\\FolderB".into()); // changing output_dir should NOT change hash
        s2.encoder = EncoderChoice::Cpu; // changing encoder should NOT change hash

        let h1 = compute_settings_hash(&s1, 12345, 1000, 4);
        let h2 = compute_settings_hash(&s2, 12345, 1000, 4);
        assert_eq!(h1, h2);

        // changing video codec MUST change hash
        s1.video_codec = VideoCodecChoice::Hevc;
        let h3 = compute_settings_hash(&s1, 12345, 1000, 4);
        assert_ne!(h1, h3);
    }

    #[test]
    fn settings_hash_includes_preview_frames() {
        let s = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        };

        let h_4 = compute_settings_hash(&s, 12345, 1000, 4);
        let h_6 = compute_settings_hash(&s, 12345, 1000, 6);
        let h_2 = compute_settings_hash(&s, 12345, 1000, 2);

        assert_ne!(h_4, h_6);
        assert_ne!(h_4, h_2);
        assert_ne!(h_6, h_2);
    }

    #[test]
    fn settings_hash_includes_resolution() {
        let mut s = ExportSettings {
            profile_id: "youtube-standard".into(),
            action: Action::Optimize,
            canvas: Canvas::Keep,
            fit: Fit::Fit,
            enhance: None,
            quality: QualityMode::Balanced,
            video_codec: VideoCodecChoice::H264,
            force_cfr: false,
            deinterlace: None,
            audio: AudioChoice::Auto,
            output_dir: None,
            encoder: EncoderChoice::Auto,
            resolution: crate::types::ResolutionChoice::Auto,
        };

        let h_auto = compute_settings_hash(&s, 12345, 1000, 4);
        s.resolution = crate::types::ResolutionChoice::Hd1080;
        let h_hd = compute_settings_hash(&s, 12345, 1000, 4);
        s.resolution = crate::types::ResolutionChoice::Original;
        let h_orig = compute_settings_hash(&s, 12345, 1000, 4);

        assert_ne!(h_auto, h_hd);
        assert_ne!(h_auto, h_orig);
        assert_ne!(h_hd, h_orig);
    }
}
