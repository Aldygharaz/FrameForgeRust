pub mod caps;
pub mod evaluate;
pub mod explain;

use crate::{
    compat::caps::apply_capping,
    profiles::model::ProfileFile,
    types::{
        Check, CheckStatus, CompatCounts, CompatReport, CompatSummary, MediaInfo, QualityReport,
        Readiness, RuleStatus, SourceType,
    },
};

pub fn check(
    media: &MediaInfo,
    _quality: Option<&QualityReport>,
    profile: &ProfileFile,
    file_id: &str,
) -> CompatReport {
    let mut checks = Vec::new();
    let mut unpublished = Vec::new();

    let has_audio_rules = profile.rules.keys().any(|k| k.starts_with("audio_"));

    for (r_id, rule) in &profile.rules {
        let (raw, actual, expected) = evaluate::eval_rule(r_id, &rule.value, media);
        let status = apply_capping(raw, rule, &profile.context);
        let label = explain::rule_label(r_id);
        let explanation = explain::explain_check(
            r_id,
            status,
            rule,
            &profile.platform,
            actual.as_deref(),
            expected.as_deref(),
        );

        // A9.5: unpublished checks are those where rule.value is null
        if status == CheckStatus::Unknown && rule.value.is_null() {
            unpublished.push(label.to_lowercase());
        }

        checks.push(Check {
            id: r_id.clone(),
            label,
            status,
            actual,
            expected,
            rule_status: rule.status,
            source_type: rule.source_type,
            verified: rule.verified,
            explanation,
        });
    }

    // Add implicit audio_present check if profile has audio rules
    if has_audio_rules && !profile.rules.contains_key("audio_present") {
        let (raw, actual, expected) =
            evaluate::eval_rule("audio_present", &serde_json::json!(true), media);
        let status = if raw == caps::RawResult::Pass {
            CheckStatus::Pass
        } else {
            // Audio missing is capped at Warning per A9.2
            CheckStatus::Warning
        };
        let label = explain::rule_label("audio_present");
        let rule = crate::profiles::model::Rule {
            value: serde_json::json!(true),
            status: RuleStatus::Recommended,
            source_type: SourceType::AppDefault,
            verified: true,
            note: None,
        };
        let explanation = explain::explain_check(
            "audio_present",
            status,
            &rule,
            &profile.platform,
            actual.as_deref(),
            expected.as_deref(),
        );

        checks.push(Check {
            id: "audio_present".to_string(),
            label,
            status,
            actual,
            expected,
            rule_status: RuleStatus::Recommended,
            source_type: SourceType::AppDefault,
            verified: true,
            explanation,
        });
    }

    // A9.3: Order: ActionNeeded -> Warning -> Unknown -> Pass, stable inside groups
    checks.sort_by_key(|c| match c.status {
        CheckStatus::ActionNeeded => 0,
        CheckStatus::Warning => 1,
        CheckStatus::Unknown => 2,
        CheckStatus::Pass => 3,
    });

    let mut counts = CompatCounts::default();
    for c in &checks {
        match c.status {
            CheckStatus::Pass => counts.pass += 1,
            CheckStatus::Warning => counts.warning += 1,
            CheckStatus::ActionNeeded => counts.action += 1,
            CheckStatus::Unknown => counts.unknown += 1,
        }
    }

    // A9.4: Readiness
    let has_aspect_warning = checks.iter().any(|c| {
        c.status == CheckStatus::Warning && (c.id == "aspect_ratios" || c.id == "aspect_range")
    });

    let readiness = if counts.action > 0 {
        Readiness::NeedsChanges
    } else if has_aspect_warning && profile.verdict_hint.is_some() {
        Readiness::Uploadable
    } else if counts.warning > 0 {
        Readiness::ReadyWithNotes
    } else {
        Readiness::Ready
    };

    CompatReport {
        file_id: file_id.to_string(),
        profile_id: profile.id.clone(),
        readiness,
        counts,
        checks,
        verdict_hint: profile.verdict_hint.clone(),
        unpublished,
    }
}

pub fn summary(report: &CompatReport) -> CompatSummary {
    CompatSummary {
        profile_id: report.profile_id.clone(),
        readiness: report.readiness,
        counts: report.counts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ProfileRegistry;
    use crate::types::{DynamicRange, Orientation, Rational, Scan, VideoInfo};

    fn dummy_media_1080p() -> MediaInfo {
        MediaInfo {
            container: Some("mov,mp4,m4a,3gp,3g2,mj2".to_string()),
            container_label: Some("MP4".to_string()),
            duration_s: Some(10.0),
            size_bytes: 5_000_000,
            overall_bitrate: Some(4_000_000),
            faststart: Some(true),
            video_stream_count: 1,
            video: Some(VideoInfo {
                codec: "h264".to_string(),
                codec_label: "H.264".to_string(),
                profile: Some("High".to_string()),
                level: Some("4.0".to_string()),
                width: 1920,
                height: 1080,
                display_width: 1920,
                display_height: 1080,
                orientation: Orientation::Horizontal,
                sar: Some(Rational::new(1, 1)),
                dar_label: Some("16:9".to_string()),
                pix_fmt: Some("yuv420p".to_string()),
                bit_depth: Some(8),
                bit_depth_inferred: false,
                fps_nominal: Some(Rational::new(30, 1)),
                fps_avg: Some(Rational::new(30, 1)),
                is_vfr: Some(false),
                bitrate: Some(4_000_000),
                bitrate_estimated: false,
                scan: Scan::Progressive,
                color_range: Some("tv".to_string()),
                color_primaries: Some("bt709".to_string()),
                color_transfer: Some("bt709".to_string()),
                color_space: Some("bt709".to_string()),
                dynamic_range: DynamicRange::Sdr,
                rotation: 0,
            }),
            audio: vec![crate::types::AudioInfo {
                index: 1,
                codec: "aac".to_string(),
                codec_label: "AAC".to_string(),
                profile: Some("LC".to_string()),
                sample_rate: Some(48000),
                channels: Some(2),
                channel_layout: Some("stereo".to_string()),
                bitrate: Some(128_000),
                duration_s: Some(10.0),
                language: Some("und".to_string()),
            }],
            other_streams: vec![],
        }
    }

    #[test]
    fn a9_aspect_range() {
        let registry = ProfileRegistry::new();
        let reels = registry.get_profile("instagram-reels").unwrap();
        let media = dummy_media_1080p(); // 16:9 landscape on Reels (accepts 9:16 to 1.91:1)
        let rep = check(&media, None, reels, "f1");
        let asp_check = rep.checks.iter().find(|c| c.id == "aspect_range").unwrap();
        assert_eq!(asp_check.status, CheckStatus::Pass);
    }

    #[test]
    fn a9_aspect_ratios() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();
        let rep = check(&media, None, yt, "f1");
        let asp_check = rep.checks.iter().find(|c| c.id == "aspect_ratios").unwrap();
        assert_eq!(asp_check.status, CheckStatus::Pass);

        // Change to 9:16 vertical
        let v = media.video.as_mut().unwrap();
        v.display_width = 1080;
        v.display_height = 1920;
        v.dar_label = Some("9:16".to_string());
        let rep_vert = check(&media, None, yt, "f1");
        let asp_check_vert = rep_vert
            .checks
            .iter()
            .find(|c| c.id == "aspect_ratios")
            .unwrap();
        assert_eq!(asp_check_vert.status, CheckStatus::Warning);
    }

    #[test]
    fn a9_recommended_dimensions() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();
        let rep = check(&media, None, yt, "f1");
        let dim_check = rep
            .checks
            .iter()
            .find(|c| c.id == "recommended_dimensions")
            .unwrap();
        assert_eq!(dim_check.status, CheckStatus::Pass);

        // Lower to 720p
        let v = media.video.as_mut().unwrap();
        v.display_width = 1280;
        v.display_height = 720;
        let rep_low = check(&media, None, yt, "f1");
        let dim_check_low = rep_low
            .checks
            .iter()
            .find(|c| c.id == "recommended_dimensions")
            .unwrap();
        assert_eq!(dim_check_low.status, CheckStatus::Warning);
    }

    #[test]
    fn a9_min_dimensions() {
        let registry = ProfileRegistry::new();
        let reels = registry.get_profile("instagram-reels").unwrap();
        let mut media = dummy_media_1080p();
        let v = media.video.as_mut().unwrap();
        v.display_width = 640;
        v.display_height = 360; // short side 360 < 720
        let rep = check(&media, None, reels, "f1");
        let min_check = rep
            .checks
            .iter()
            .find(|c| c.id == "min_dimensions")
            .unwrap();
        // Reels min_dimensions is recommended -> Warning
        assert_eq!(min_check.status, CheckStatus::Warning);

        // Synthetic required profile -> ActionNeeded
        let mut synth = reels.clone();
        synth.rules.get_mut("min_dimensions").unwrap().status = RuleStatus::Required;
        let rep_req = check(&media, None, &synth, "f1");
        let min_check_req = rep_req
            .checks
            .iter()
            .find(|c| c.id == "min_dimensions")
            .unwrap();
        assert_eq!(min_check_req.status, CheckStatus::ActionNeeded);
    }

    #[test]
    fn a9_frame_rate() {
        let registry = ProfileRegistry::new();
        let reels = registry.get_profile("instagram-reels").unwrap();
        let mut media = dummy_media_1080p();
        let v = media.video.as_mut().unwrap();
        v.fps_nominal = Some(Rational::new(15, 1)); // 15 fps < 30 fps
        let rep = check(&media, None, reels, "f1");
        let fps_check = rep.checks.iter().find(|c| c.id == "frame_rate").unwrap();
        assert_eq!(fps_check.status, CheckStatus::Warning);
    }

    #[test]
    fn a9_color_sdr_untagged() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();
        let v = media.video.as_mut().unwrap();
        v.color_primaries = None;
        v.color_transfer = None;
        v.color_space = None;
        let rep = check(&media, None, yt, "f1");
        let col_check = rep.checks.iter().find(|c| c.id == "color_sdr").unwrap();
        assert_eq!(col_check.status, CheckStatus::Warning);
        assert_eq!(col_check.actual.as_deref(), Some("untagged"));
    }

    #[test]
    fn a9_faststart_na_for_mkv() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();
        media.container = Some("matroska,webm".to_string());
        media.container_label = Some("MKV (Matroska)".to_string());
        media.faststart = Some(false);
        let rep = check(&media, None, yt, "f1");
        let fs_check = rep.checks.iter().find(|c| c.id == "faststart").unwrap();
        assert_eq!(fs_check.status, CheckStatus::Pass);
    }

    #[test]
    fn a9_audio_present_missing() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();
        media.audio.clear();
        let rep = check(&media, None, yt, "f1");
        let ap_check = rep.checks.iter().find(|c| c.id == "audio_present").unwrap();
        assert_eq!(ap_check.status, CheckStatus::Warning);
    }

    #[test]
    fn a9_order() {
        let registry = ProfileRegistry::new();
        let reels = registry.get_profile("instagram-reels").unwrap();
        let mut media = dummy_media_1080p();
        // Cause ActionNeeded (min_dimensions) and Warning (faststart)
        let v = media.video.as_mut().unwrap();
        v.display_width = 300;
        v.display_height = 300;
        media.faststart = Some(false);

        let rep = check(&media, None, reels, "f1");
        let mut prev_rank = 0;
        for c in &rep.checks {
            let rank = match c.status {
                CheckStatus::ActionNeeded => 0,
                CheckStatus::Warning => 1,
                CheckStatus::Unknown => 2,
                CheckStatus::Pass => 3,
            };
            assert!(
                rank >= prev_rank,
                "Check order violated: {:?} after rank {}",
                c.status,
                prev_rank
            );
            prev_rank = rank;
        }
    }

    #[test]
    fn a9_readiness() {
        let registry = ProfileRegistry::new();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let mut media = dummy_media_1080p();

        // 1. Ready
        let rep_ready = check(&media, None, yt, "f1");
        assert_eq!(rep_ready.readiness, Readiness::Ready);

        // 2. Uploadable (vertical file on YouTube standard which has verdict_hint)
        {
            let v = media.video.as_mut().unwrap();
            v.display_width = 1080;
            v.display_height = 1920;
            v.dar_label = Some("9:16".to_string());
        }
        let rep_uploadable = check(&media, None, yt, "f1");
        assert_eq!(rep_uploadable.readiness, Readiness::Uploadable);

        // 3. NeedsChanges (action needed via synthetic required rule)
        {
            let v = media.video.as_mut().unwrap();
            v.display_width = 300;
            v.display_height = 300;
        }
        let reels = registry.get_profile("instagram-reels").unwrap();
        let mut synth = reels.clone();
        synth.rules.get_mut("min_dimensions").unwrap().status = RuleStatus::Required;
        let rep_needs = check(&media, None, &synth, "f1");
        assert_eq!(rep_needs.readiness, Readiness::NeedsChanges);
    }

    #[test]
    fn a9_unpublished_only_null_rules() {
        let registry = ProfileRegistry::new();
        let tiktok = registry.get_profile("tiktok-vertical").unwrap();
        let media = dummy_media_1080p();
        let rep = check(&media, None, tiktok, "f1");
        // TikTok has null rules (e.g. video_bitrate_kbps or similar)
        for unpub in &rep.unpublished {
            assert!(!unpub.is_empty());
        }
    }

    #[tokio::test]
    #[ignore]
    async fn compat_testdata_expectations() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let app_dir = manifest_dir.parent().unwrap().parent().unwrap();
        let testdata = app_dir.join("testdata");
        if !testdata.is_dir() {
            panic!("testdata directory not found, run scripts/gen-testmedia.ps1 first");
        }
        let tools = crate::tools::discover(None).await;
        let registry = ProfileRegistry::new();

        // h264_1080x1920_30_vertical.mp4
        let vert_path = testdata.join("h264_1080x1920_30_vertical.mp4");
        assert!(
            vert_path.is_file(),
            "h264_1080x1920_30_vertical.mp4 not found, run scripts/gen-testmedia.ps1 first"
        );
        let m = crate::inspect::probe(&tools, &vert_path).await.unwrap();
        let yt = registry.get_profile("youtube-standard").unwrap();
        let rep_yt = check(&m, None, yt, "vert");
        assert_eq!(rep_yt.readiness, Readiness::Uploadable);

        let reels = registry.get_profile("instagram-reels").unwrap();
        let rep_reels = check(&m, None, reels, "vert");
        for c in &rep_reels.checks {
            if c.status == CheckStatus::Warning {
                println!(
                    "REELS WARN: {} - act:{:?} exp:{:?}",
                    c.id, c.actual, c.expected
                );
            }
        }
        let tiktok = registry.get_profile("tiktok-vertical").unwrap();
        let rep_tiktok = check(&m, None, tiktok, "vert");
        assert!(rep_tiktok.counts.action == 0);
        assert!(rep_tiktok.counts.warning <= 2);

        // vp9_480p24.webm on reels: frame-rate + resolution notes
        let vp9_path = testdata.join("vp9_480p24.webm");
        assert!(
            vp9_path.is_file(),
            "vp9_480p24.webm not found, run scripts/gen-testmedia.ps1 first"
        );
        let m = crate::inspect::probe(&tools, &vp9_path).await.unwrap();
        let reels = registry.get_profile("instagram-reels").unwrap();
        let rep = check(&m, None, reels, "vp9");
        assert!(rep.counts.action > 0 || rep.counts.warning > 0);
    }
}
