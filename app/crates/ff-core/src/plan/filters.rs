use crate::types::{
    DenoiseKind, DynamicRange, EnhancePreset, EnhanceSettings, Finding, Fit, MediaInfo, Strength,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterGraph {
    None,
    Vf(String),
}

pub fn build_canvas_only_filter_graph(
    media: &MediaInfo,
    target_dims: (u32, u32),
    fit: &Fit,
    color_convert: bool,
) -> FilterGraph {
    build_filter_graph_with_findings(media, target_dims, fit, false, None, &[], color_convert)
}

pub fn build_filter_graph(
    media: &MediaInfo,
    target_dims: (u32, u32),
    fit: &Fit,
    deinterlace: bool,
    enhance: Option<&EnhanceSettings>,
    color_convert: bool,
) -> FilterGraph {
    build_filter_graph_with_findings(
        media,
        target_dims,
        fit,
        deinterlace,
        enhance,
        &[],
        color_convert,
    )
}

pub fn build_filter_graph_with_findings(
    media: &MediaInfo,
    target_dims: (u32, u32),
    fit: &Fit,
    deinterlace: bool,
    enhance: Option<&EnhanceSettings>,
    findings: &[Finding],
    color_convert: bool,
) -> FilterGraph {
    let video = match media.video.as_ref() {
        Some(v) => v,
        None => return FilterGraph::None,
    };

    let (src_dw, src_dh) = (video.display_width, video.display_height);
    let (tw, th) = target_dims;
    let shape_differs = (src_dw as f64 / src_dh as f64 - tw as f64 / th as f64).abs() > 0.01;
    let dims_differ = (src_dw, src_dh) != (tw, th);

    let sar_non_square = video.sar.as_ref().map(|s| s.num != s.den).unwrap_or(false);

    let mut filters: Vec<String> = Vec::new();

    // 1. Deinterlace
    if deinterlace {
        filters.push("bwdif=mode=send_frame:parity=auto:deint=all".into());
    }

    // 2. Deblock & Denoise (Pre-canvas enhancement)
    if let Some(enh) = enhance {
        let should_deblock = match enh.preset {
            EnhancePreset::CleanUp => findings.iter().any(|f| f.id == "blocking"),
            _ => enh.deblock,
        };

        if should_deblock {
            let filter_str = match enh.strength {
                Strength::Low => "deblock=filter=weak:block=8",
                Strength::Medium | Strength::High => "deblock=filter=strong:block=8",
            };
            filters.push(filter_str.into());
        }

        // 3. Denoise
        let denoise_kind = match enh.preset {
            EnhancePreset::CleanUp => Some(DenoiseKind::Fast),
            _ => enh.denoise,
        };

        if let Some(denoise) = denoise_kind {
            let filter_str = match denoise {
                DenoiseKind::Fast => match enh.strength {
                    Strength::Low => "hqdn3d=1.5:1.5:3:3",
                    Strength::Medium => "hqdn3d=3:3:6:6",
                    Strength::High => "hqdn3d=5:4:9:7",
                },
                DenoiseKind::HighQuality => match enh.strength {
                    Strength::Low => "nlmeans=s=1.5:p=7:r=9",
                    Strength::Medium => "nlmeans=s=3:p=7:r=11",
                    Strength::High => "nlmeans=s=5:p=7:r=15",
                },
            };
            filters.push(filter_str.into());
        }
    }

    // 4. SAR normalization
    if sar_non_square {
        filters.push("scale=iw*sar:ih,setsar=1".into());
    }

    // 5. Canvas scale / fit / crop
    if shape_differs {
        match fit {
            Fit::Fit => {
                filters.push(format!(
                    "scale={tw}:{th}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos,pad={tw}:{th}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1"
                ));
            }
            Fit::Crop => {
                filters.push(format!(
                    "scale={tw}:{th}:force_original_aspect_ratio=increase:force_divisible_by=2:flags=lanczos,crop={tw}:{th},setsar=1"
                ));
            }
            // A simple graph (one input, one output), so it can sit between other filters.
            Fit::Blur => {
                filters.push(format!(
                    "split=2[bgsrc][fgsrc];\
                    [bgsrc]scale={tw}:{th}:force_original_aspect_ratio=increase,crop={tw}:{th},scale=iw/4:-2,gblur=sigma=12,scale={tw}:{th},eq=brightness=-0.05[bg];\
                    [fgsrc]scale={tw}:{th}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos[fg];\
                    [bg][fg]overlay=(W-w)/2:(H-h)/2,setsar=1"
                ));
            }
        }
    } else if dims_differ {
        filters.push(format!("scale={tw}:{th}:flags=lanczos"));
    }

    // HDR to SDR tone mapping. HDR sources are BT.2020; the transfer tells PQ from HLG.
    if color_convert && matches!(video.dynamic_range, DynamicRange::Hdr10 | DynamicRange::Hlg) {
        let transfer = if video.dynamic_range == DynamicRange::Hlg {
            "arib-std-b67"
        } else {
            "smpte2084"
        };
        filters.push(format!(
            "zscale=tin={transfer}:min=bt2020nc:pin=bt2020:t=linear:npl=100,format=gbrpf32le,\
            zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p"
        ));
    }

    // 6. Sharpen
    if let Some(enh) = enhance {
        let should_sharpen = match enh.preset {
            EnhancePreset::CleanUp => true,
            _ => enh.sharpen,
        };

        if should_sharpen {
            let strength = match enh.strength {
                Strength::Low => "0.3",
                Strength::Medium => "0.5",
                Strength::High => "0.7",
            };
            filters.push(format!("cas=strength={strength}"));
        }
    }

    // 7. Color conversion
    if color_convert {
        let is_full_range = video
            .color_range
            .as_deref()
            .map(|r| r == "pc")
            .unwrap_or(false);
        if is_full_range {
            filters.push("scale=in_range=pc:out_range=tv".into());
        }
    }

    // 8. Format yuv420p
    let current_pix = video.pix_fmt.as_deref().unwrap_or("");
    if current_pix != "yuv420p" || filters.iter().any(|f| f.contains("scale=")) {
        filters.push("format=yuv420p".into());
    }

    if filters.is_empty() {
        FilterGraph::None
    } else {
        FilterGraph::Vf(filters.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Rational, Scan, VideoInfo};

    fn make_video(dw: u32, dh: u32) -> VideoInfo {
        VideoInfo {
            codec: "h264".into(),
            codec_label: "H.264".into(),
            profile: Some("High".into()),
            level: None,
            width: dw,
            height: dh,
            display_width: dw,
            display_height: dh,
            orientation: crate::types::Orientation::Horizontal,
            sar: Some(Rational { num: 1, den: 1 }),
            dar_label: None,
            pix_fmt: Some("yuv420p".into()),
            bit_depth: Some(8),
            bit_depth_inferred: false,
            fps_nominal: None,
            fps_avg: None,
            is_vfr: Some(false),
            bitrate: None,
            bitrate_estimated: false,
            scan: Scan::Progressive,
            color_range: None,
            color_primaries: None,
            color_transfer: None,
            color_space: None,
            dynamic_range: DynamicRange::Sdr,
            rotation: 0,
        }
    }

    #[test]
    fn blur_keeps_enhance_and_tonemaps_hdr() {
        let m = MediaInfo {
            video: Some(VideoInfo {
                dynamic_range: DynamicRange::Hdr10,
                ..make_video(1920, 1080)
            }),
            ..Default::default()
        };
        let enh = EnhanceSettings {
            preset: EnhancePreset::CleanUp,
            strength: Strength::Low,
            deblock: false,
            denoise: None,
            sharpen: true,
        };
        let g = build_filter_graph(&m, (1080, 1920), &Fit::Blur, true, Some(&enh), true);
        let FilterGraph::Vf(chain) = g else {
            panic!("expected a filter chain");
        };
        for part in ["bwdif", "hqdn3d", "split=2", "tonemap=", "cas="] {
            assert!(chain.contains(part), "missing {part}: {chain}");
        }
    }

    #[test]
    fn a11_off_is_empty() {
        let m = MediaInfo {
            video: Some(make_video(1920, 1080)),
            ..Default::default()
        };
        let g = build_filter_graph(&m, (1920, 1080), &Fit::Fit, false, None, false);
        assert_eq!(g, FilterGraph::None);
    }

    #[test]
    fn a11_order_fixed() {
        let v = VideoInfo {
            scan: Scan::InterlacedTff,
            ..make_video(1280, 720)
        };
        let m = MediaInfo {
            video: Some(v),
            ..Default::default()
        };

        let enh = EnhanceSettings {
            preset: crate::types::EnhancePreset::Custom,
            strength: Strength::Low,
            deblock: true,
            denoise: Some(DenoiseKind::Fast),
            sharpen: true,
        };

        // 1280x720 -> 1080x1920 (Fit)
        let g = build_filter_graph(&m, (1080, 1920), &Fit::Fit, true, Some(&enh), false);
        if let FilterGraph::Vf(chain) = g {
            // bwdif must come before deblock, which must come before hqdn3d, which comes before scale, then cas
            let pos_bwdif = chain.find("bwdif").unwrap();
            let pos_deblock = chain.find("deblock").unwrap();
            let pos_hqdn3d = chain.find("hqdn3d").unwrap();
            let pos_scale = chain.find("scale=").unwrap();
            let pos_cas = chain.find("cas=").unwrap();

            assert!(pos_bwdif < pos_deblock);
            assert!(pos_deblock < pos_hqdn3d);
            assert!(pos_hqdn3d < pos_scale);
            assert!(pos_scale < pos_cas);
        } else {
            panic!("Expected Vf filter graph");
        }
    }

    #[test]
    fn a11_preview_chain_equals_export_chain() {
        let mut m = MediaInfo::default();
        let v = make_video(1920, 1080);
        m.video = Some(v);

        let enh = EnhanceSettings {
            preset: EnhancePreset::CleanUp,
            strength: Strength::Medium,
            deblock: false,
            denoise: None,
            sharpen: true,
        };

        // Export chain with enhancement
        let export_graph =
            build_filter_graph(&m, (1080, 1920), &Fit::Fit, false, Some(&enh), false);
        // Preview chain built with the same builder
        let preview_graph = build_filter_graph_with_findings(
            &m,
            (1080, 1920),
            &Fit::Fit,
            false,
            Some(&enh),
            &[],
            false,
        );

        assert_eq!(export_graph, preview_graph);
    }
}
