use crate::profiles::ProfileFile;
use crate::types::{Canvas, ResolutionChoice, Upscale};

fn round_even(x: f64) -> u32 {
    let r = (x / 2.0).round() * 2.0;
    r.max(2.0) as u32
}

pub fn compute_target_size(
    src_dw: u32,
    src_dh: u32,
    canvas: &Canvas,
    profile: &ProfileFile,
    resolution: ResolutionChoice,
) -> (u32, u32) {
    compute_target_size_and_upscale(src_dw, src_dh, canvas, profile, resolution).0
}

pub fn compute_target_size_and_upscale(
    src_dw: u32,
    src_dh: u32,
    canvas: &Canvas,
    profile: &ProfileFile,
    resolution: ResolutionChoice,
) -> ((u32, u32), Option<Upscale>) {
    let src_short = src_dw.min(src_dh);

    let (tw, th) = match canvas {
        Canvas::Custom { width, height } => (*width, *height),
        _ => {
            let target_aspect = match canvas {
                Canvas::Keep => src_dw as f64 / src_dh as f64,
                Canvas::Ratio16x9 => 16.0 / 9.0,
                Canvas::Ratio9x16 => 9.0 / 16.0,
                Canvas::Ratio1x1 => 1.0,
                Canvas::Ratio4x5 => 4.0 / 5.0,
                Canvas::Custom { .. } => unreachable!(),
            };

            match resolution {
                ResolutionChoice::Auto => {
                    // Check recommended_dimensions in profile; pick largest matching entry <= src_short (G3)
                    let mut all_matching: Vec<(u32, u32)> = Vec::new();
                    if let Some(rule) = profile.rules.get("recommended_dimensions") {
                        if let Some(arr) = rule.value.as_array() {
                            for item in arr {
                                if let Some((w, h)) = crate::profiles::parse_dims(item) {
                                    let r = w as f64 / h as f64;
                                    if (r - target_aspect).abs() / target_aspect <= 0.02 {
                                        all_matching.push((w, h));
                                    }
                                }
                            }
                        } else if let Some((w, h)) = crate::profiles::parse_dims(&rule.value) {
                            let r = w as f64 / h as f64;
                            if (r - target_aspect).abs() / target_aspect <= 0.02 {
                                all_matching.push((w, h));
                            }
                        }
                    }

                    let matching_dims = all_matching
                        .iter()
                        .copied()
                        .filter(|&(w, h)| w.min(h) <= src_short)
                        .max_by_key(|&(w, h)| w.min(h))
                        .or_else(|| all_matching.first().copied());

                    if let Some((dw, dh)) = matching_dims {
                        if *canvas == Canvas::Keep && (src_short < dw.min(dh)) {
                            // never upscale by default if canvas == Keep
                            (src_dw, src_dh)
                        } else {
                            (dw, dh)
                        }
                    } else {
                        let short = if (target_aspect - 9.0 / 16.0).abs() <= 0.02
                            || (target_aspect - 16.0 / 9.0).abs() <= 0.02
                        {
                            src_short.min(1080)
                        } else {
                            src_short
                        };

                        if target_aspect >= 1.0 {
                            let h = short;
                            let w = round_even(h as f64 * target_aspect);
                            (w, h)
                        } else {
                            let w = short;
                            let h = round_even(w as f64 / target_aspect);
                            (w, h)
                        }
                    }
                }
                ResolutionChoice::Hd1080 => {
                    let short = 1080;
                    if target_aspect >= 1.0 {
                        let h = short;
                        let w = round_even(h as f64 * target_aspect);
                        (w, h)
                    } else {
                        let w = short;
                        let h = round_even(w as f64 / target_aspect);
                        (w, h)
                    }
                }
                ResolutionChoice::Original => {
                    let short = src_short;
                    if target_aspect >= 1.0 {
                        let h = short;
                        let w = round_even(h as f64 * target_aspect);
                        (w, h)
                    } else {
                        let w = short;
                        let h = round_even(w as f64 / target_aspect);
                        (w, h)
                    }
                }
            }
        }
    };

    let target_short = tw.min(th);
    let upscale = if target_short > src_short {
        Some(Upscale {
            from_short: src_short,
            to_short: target_short,
        })
    } else {
        None
    };

    ((tw, th), upscale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ProfileRegistry;

    #[test]
    fn a10_target_keep_no_upscale() {
        let reg = ProfileRegistry::new();
        let reels = reg.get_profile("instagram-reels").unwrap();
        // 720x1280 (9:16) with Keep canvas -> should keep 720x1280, not upscale to 1080x1920
        let (w, h) = compute_target_size(720, 1280, &Canvas::Keep, reels, ResolutionChoice::Auto);
        assert_eq!((w, h), (720, 1280));
    }

    #[test]
    fn a10_target_ratio_from_profile_dims() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        // 1080x1920 with Ratio16x9 -> recommended is 1920x1080
        let (w, h) =
            compute_target_size(1080, 1920, &Canvas::Ratio16x9, yt, ResolutionChoice::Auto);
        assert_eq!((w, h), (1920, 1080));
    }

    #[test]
    fn a10_target_custom() {
        let reg = ProfileRegistry::new();
        let custom = reg.get_profile("custom").unwrap();
        let (w, h) = compute_target_size(
            1920,
            1080,
            &Canvas::Custom {
                width: 800,
                height: 600,
            },
            custom,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (800, 600));
    }

    #[test]
    fn target_720p_tiktok_9x16_is_1080x1920() {
        let reg = ProfileRegistry::new();
        let tiktok = reg.get_profile("tiktok-vertical").unwrap();
        let ((w, h), up) = compute_target_size_and_upscale(
            720,
            1280,
            &Canvas::Ratio9x16,
            tiktok,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (1080, 1920));
        assert_eq!(
            up,
            Some(Upscale {
                from_short: 720,
                to_short: 1080
            })
        );
    }

    #[test]
    fn target_720p_youtube_16x9_is_1920x1080() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        let ((w, h), up) = compute_target_size_and_upscale(
            1280,
            720,
            &Canvas::Ratio16x9,
            yt,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(
            up,
            Some(Upscale {
                from_short: 720,
                to_short: 1080
            })
        );
    }

    #[test]
    fn target_orig_auto_never_upscales() {
        let reg = ProfileRegistry::new();
        let tiktok = reg.get_profile("tiktok-vertical").unwrap();
        let ((w, h), up) = compute_target_size_and_upscale(
            720,
            1280,
            &Canvas::Keep,
            tiktok,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (720, 1280));
        assert_eq!(up, None);
    }

    #[test]
    fn target_hd1080_upscales_orig_720p() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        let ((w, h), up) =
            compute_target_size_and_upscale(1280, 720, &Canvas::Keep, yt, ResolutionChoice::Hd1080);
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(
            up,
            Some(Upscale {
                from_short: 720,
                to_short: 1080
            })
        );
    }

    #[test]
    fn target_original_keeps_size() {
        let reg = ProfileRegistry::new();
        let tiktok = reg.get_profile("tiktok-vertical").unwrap();
        let ((w, h), up) = compute_target_size_and_upscale(
            720,
            1280,
            &Canvas::Ratio9x16,
            tiktok,
            ResolutionChoice::Original,
        );
        assert_eq!((w, h), (720, 1280));
        assert_eq!(up, None);
    }

    #[test]
    fn target_auto_preserves_youtube_4k_and_1440p() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        let tiktok = reg.get_profile("tiktok-vertical").unwrap();

        // 2160p -> 3840x2160 (Keep and Ratio16x9)
        let ((w, h), up) =
            compute_target_size_and_upscale(3840, 2160, &Canvas::Keep, yt, ResolutionChoice::Auto);
        assert_eq!((w, h), (3840, 2160));
        assert_eq!(up, None);

        let ((w, h), up) = compute_target_size_and_upscale(
            3840,
            2160,
            &Canvas::Ratio16x9,
            yt,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (3840, 2160));
        assert_eq!(up, None);

        // 1440p -> 2560x1440
        let ((w, h), up) =
            compute_target_size_and_upscale(2560, 1440, &Canvas::Keep, yt, ResolutionChoice::Auto);
        assert_eq!((w, h), (2560, 1440));
        assert_eq!(up, None);

        // 1080p -> 1920x1080
        let ((w, h), up) =
            compute_target_size_and_upscale(1920, 1080, &Canvas::Keep, yt, ResolutionChoice::Auto);
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(up, None);

        // 720p Keep -> 1280x720 (no upscale)
        let ((w, h), up) =
            compute_target_size_and_upscale(1280, 720, &Canvas::Keep, yt, ResolutionChoice::Auto);
        assert_eq!((w, h), (1280, 720));
        assert_eq!(up, None);

        // TikTok (only 1080x1920 listed) unchanged for 1080x1920 and 720x1280 Keep
        let (w, h) = compute_target_size(
            1080,
            1920,
            &Canvas::Ratio9x16,
            tiktok,
            ResolutionChoice::Auto,
        );
        assert_eq!((w, h), (1080, 1920));
        let (w, h) = compute_target_size(720, 1280, &Canvas::Keep, tiktok, ResolutionChoice::Auto);
        assert_eq!((w, h), (720, 1280));
    }
}
