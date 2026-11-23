use crate::profiles::ProfileFile;
use crate::types::{EstimateBasis, MediaInfo, PlanMode, SizeEstimate};

pub fn estimate_size(
    mode: PlanMode,
    media: &MediaInfo,
    profile: &ProfileFile,
    preview_bytes_per_s: Option<f64>,
) -> Option<SizeEstimate> {
    let duration = media.duration_s.unwrap_or(0.0);
    let src_size = media.size_bytes;

    match mode {
        PlanMode::Remux => {
            if src_size > 0 {
                Some(SizeEstimate {
                    low_bytes: src_size,
                    high_bytes: src_size,
                    basis: EstimateBasis::SourceSize,
                })
            } else {
                None
            }
        }
        PlanMode::Encode | PlanMode::Mixed => {
            if let Some(bps) = preview_bytes_per_s {
                let mid = bps * duration;
                Some(SizeEstimate {
                    low_bytes: (mid * 0.75) as u64,
                    high_bytes: (mid * 1.25) as u64,
                    basis: EstimateBasis::PreviewEncode,
                })
            } else {
                // Read profile target bitrate
                let bitrate_kbps = if let Some(rule) = profile.rules.get("video_bitrate") {
                    if let Some(n) = rule.value.as_u64() {
                        n as f64
                    } else if let Some(obj) = rule.value.as_object() {
                        obj.get("standard")
                            .and_then(|v| v.as_f64())
                            .or_else(|| obj.get("max").and_then(|v| v.as_f64()))
                            .unwrap_or(8000.0)
                    } else {
                        8000.0
                    }
                } else {
                    // Fallback average estimate: 8 Mbps
                    8000.0
                };

                let total_bps = (bitrate_kbps + 192.0) * 1000.0 / 8.0;
                let mid = total_bps * duration;
                if mid > 0.0 {
                    Some(SizeEstimate {
                        low_bytes: (mid * 0.60) as u64,
                        high_bytes: (mid * 1.20) as u64,
                        basis: EstimateBasis::ProfileBitrate,
                    })
                } else if src_size > 0 {
                    Some(SizeEstimate {
                        low_bytes: (src_size as f64 * 0.5) as u64,
                        high_bytes: (src_size as f64 * 1.2) as u64,
                        basis: EstimateBasis::SourceSize,
                    })
                } else {
                    None
                }
            }
        }
    }
}

pub fn format_size_estimate(est: &SizeEstimate) -> String {
    let format_bytes = |b: u64| -> String {
        let mb = b as f64 / 1_000_000.0;
        if mb >= 1000.0 {
            let gb = mb / 1000.0;
            format!("{gb:.1} GB")
        } else if mb < 10.0 {
            format!("{mb:.1} MB")
        } else {
            format!("{:.0} MB", mb.round())
        }
    };

    let ratio = if est.low_bytes > 0 {
        est.high_bytes as f64 / est.low_bytes as f64
    } else {
        1.0
    };

    if ratio < 1.1 {
        format!("≈ {}", format_bytes(est.high_bytes))
    } else {
        format!(
            "≈ {}–{}",
            format_bytes(est.low_bytes),
            format_bytes(est.high_bytes)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a12_format_estimate() {
        let est = SizeEstimate {
            low_bytes: 96_000_000,
            high_bytes: 132_000_000,
            basis: EstimateBasis::ProfileBitrate,
        };
        assert_eq!(format_size_estimate(&est), "≈ 96 MB–132 MB");

        let single = SizeEstimate {
            low_bytes: 149_000_000,
            high_bytes: 150_000_000,
            basis: EstimateBasis::SourceSize,
        };
        assert_eq!(format_size_estimate(&single), "≈ 150 MB");
    }
}
