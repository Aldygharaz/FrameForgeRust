use crate::profiles::ProfileFile;
use crate::types::Canvas;

fn round_even(x: f64) -> u32 {
    let r = (x / 2.0).round() * 2.0;
    r.max(2.0) as u32
}

pub fn compute_target_size(
    src_dw: u32,
    src_dh: u32,
    canvas: &Canvas,
    profile: &ProfileFile,
) -> (u32, u32) {
    let target_aspect = match canvas {
        Canvas::Keep => src_dw as f64 / src_dh as f64,
        Canvas::Ratio16x9 => 16.0 / 9.0,
        Canvas::Ratio9x16 => 9.0 / 16.0,
        Canvas::Ratio1x1 => 1.0,
        Canvas::Ratio4x5 => 4.0 / 5.0,
        Canvas::Custom { width, height } => {
            return (*width, *height);
        }
    };

    // Check recommended_dimensions in profile
    let mut matching_dims: Option<(u32, u32)> = None;
    if let Some(rule) = profile.rules.get("recommended_dimensions") {
        if let Some(arr) = rule.value.as_array() {
            for item in arr {
                if let (Some(w), Some(h)) = (
                    item.get("width").and_then(|v| v.as_u64()),
                    item.get("height").and_then(|v| v.as_u64()),
                ) {
                    let r = w as f64 / h as f64;
                    if (r - target_aspect).abs() / target_aspect <= 0.02 {
                        matching_dims = Some((w as u32, h as u32));
                        break;
                    }
                }
            }
        }
    }

    if let Some((dw, dh)) = matching_dims {
        if *canvas == Canvas::Keep && (src_dw.min(src_dh) < dw.min(dh)) {
            // never upscale by default if canvas == Keep
            (src_dw, src_dh)
        } else {
            (dw, dh)
        }
    } else {
        let src_short = src_dw.min(src_dh);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ProfileRegistry;

    #[test]
    fn a10_target_keep_no_upscale() {
        let reg = ProfileRegistry::new();
        let reels = reg.get_profile("instagram-reels").unwrap();
        // 720x1280 (9:16) with Keep canvas -> should keep 720x1280, not upscale to 1080x1920
        let (w, h) = compute_target_size(720, 1280, &Canvas::Keep, reels);
        assert_eq!((w, h), (720, 1280));
    }

    #[test]
    fn a10_target_ratio_from_profile_dims() {
        let reg = ProfileRegistry::new();
        let yt = reg.get_profile("youtube-standard").unwrap();
        // 1080x1920 with Ratio16x9 -> recommended is 1920x1080
        let (w, h) = compute_target_size(1080, 1920, &Canvas::Ratio16x9, yt);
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
        );
        assert_eq!((w, h), (800, 600));
    }
}
