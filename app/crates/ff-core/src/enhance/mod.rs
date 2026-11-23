use crate::types::{DenoiseKind, EnhancePreset, EnhanceSettings, Finding, Strength};

/// Trait for potential future upscaler backends.
/// Currently only NoneBackend exists with available = false (PRD §9).
pub trait UpscalerBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_available(&self) -> bool;
}

pub struct NoneBackend;

impl UpscalerBackend for NoneBackend {
    fn name(&self) -> &'static str {
        "none"
    }
    fn is_available(&self) -> bool {
        false
    }
}

/// Generates the enhancement filter tokens for the given settings and findings.
///
/// Rules:
/// - CleanUp preset:
///   - deblock (ONLY if a blocking finding exists)
///   - hqdn3d Low
///   - cas Low
/// - Denoise preset:
///   - denoise (hqdn3d fast or nlmeans HQ) according to strength
/// - Sharpen preset:
///   - cas according to strength
/// - Resize preset:
///   - handled via canvas/scale graph
/// - Custom preset:
///   - deblock if setting.deblock == true
///   - denoise if setting.denoise is Some
///   - sharpen if setting.sharpen == true
pub fn enhance_filters(settings: &EnhanceSettings, findings: &[Finding]) -> Vec<String> {
    let mut filters = Vec::new();

    match settings.preset {
        EnhancePreset::CleanUp => {
            // Deblock only if a blocking finding exists
            let has_blocking = findings.iter().any(|f| f.id == "blocking");
            if has_blocking {
                let deblock_filter = match settings.strength {
                    Strength::Low => "deblock=filter=weak:block=8",
                    Strength::Medium | Strength::High => "deblock=filter=strong:block=8",
                };
                filters.push(deblock_filter.to_string());
            }

            // Denoise (hqdn3d)
            let denoise_filter = match settings.strength {
                Strength::Low => "hqdn3d=1.5:1.5:3:3",
                Strength::Medium => "hqdn3d=3:3:6:6",
                Strength::High => "hqdn3d=5:4:9:7",
            };
            filters.push(denoise_filter.to_string());

            // Sharpen (cas)
            let cas_filter = match settings.strength {
                Strength::Low => "cas=strength=0.3",
                Strength::Medium => "cas=strength=0.5",
                Strength::High => "cas=strength=0.7",
            };
            filters.push(cas_filter.to_string());
        }
        EnhancePreset::Denoise => {
            let kind = settings.denoise.unwrap_or(DenoiseKind::Fast);
            let filter = match kind {
                DenoiseKind::Fast => match settings.strength {
                    Strength::Low => "hqdn3d=1.5:1.5:3:3",
                    Strength::Medium => "hqdn3d=3:3:6:6",
                    Strength::High => "hqdn3d=5:4:9:7",
                },
                DenoiseKind::HighQuality => match settings.strength {
                    Strength::Low => "nlmeans=s=1.5:p=7:r=9",
                    Strength::Medium => "nlmeans=s=3:p=7:r=11",
                    Strength::High => "nlmeans=s=5:p=7:r=15",
                },
            };
            filters.push(filter.to_string());
        }
        EnhancePreset::Sharpen => {
            let strength_val = match settings.strength {
                Strength::Low => "0.3",
                Strength::Medium => "0.5",
                Strength::High => "0.7",
            };
            filters.push(format!("cas=strength={strength_val}"));
        }
        EnhancePreset::Resize => {
            // Handled in canvas / scale step
        }
        EnhancePreset::Custom => {
            if settings.deblock {
                let deblock_filter = match settings.strength {
                    Strength::Low => "deblock=filter=weak:block=8",
                    Strength::Medium | Strength::High => "deblock=filter=strong:block=8",
                };
                filters.push(deblock_filter.to_string());
            }
            if let Some(kind) = settings.denoise {
                let filter = match kind {
                    DenoiseKind::Fast => match settings.strength {
                        Strength::Low => "hqdn3d=1.5:1.5:3:3",
                        Strength::Medium => "hqdn3d=3:3:6:6",
                        Strength::High => "hqdn3d=5:4:9:7",
                    },
                    DenoiseKind::HighQuality => match settings.strength {
                        Strength::Low => "nlmeans=s=1.5:p=7:r=9",
                        Strength::Medium => "nlmeans=s=3:p=7:r=11",
                        Strength::High => "nlmeans=s=5:p=7:r=15",
                    },
                };
                filters.push(filter.to_string());
            }
            if settings.sharpen {
                let strength_val = match settings.strength {
                    Strength::Low => "0.3",
                    Strength::Medium => "0.5",
                    Strength::High => "0.7",
                };
                filters.push(format!("cas=strength={strength_val}"));
            }
        }
    }

    filters
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Confidence;

    #[test]
    fn enhance_cleanup_deblock_only_with_finding() {
        let cleanup = EnhanceSettings {
            preset: EnhancePreset::CleanUp,
            strength: Strength::Low,
            deblock: false,
            denoise: None,
            sharpen: false,
        };

        // Without blocking finding -> only hqdn3d and cas
        let filters_no_finding = enhance_filters(&cleanup, &[]);
        assert_eq!(filters_no_finding.len(), 2);
        assert!(filters_no_finding[0].contains("hqdn3d"));
        assert!(filters_no_finding[1].contains("cas"));

        // With blocking finding -> deblock, hqdn3d, cas
        let finding = Finding {
            id: "blocking".into(),
            title: "Compression artifacts".into(),
            detail: "Seen in 3 of 6".into(),
            confidence: Confidence::Medium,
            sample_indexes: vec![0, 1, 2],
            suggests: Some("clean_up_low".into()),
        };
        let filters_with_finding = enhance_filters(&cleanup, &[finding]);
        assert_eq!(filters_with_finding.len(), 3);
        assert!(filters_with_finding[0].contains("deblock"));
        assert!(filters_with_finding[1].contains("hqdn3d"));
        assert!(filters_with_finding[2].contains("cas"));
    }
}
