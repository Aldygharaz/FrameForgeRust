pub mod faststart;
pub mod map;
pub mod raw;

use std::{path::Path, time::Duration};

use crate::{
    error::{AppError, ErrorCode},
    exec::{map_error, run_capture},
    types::{MediaInfo, ToolsStatus},
};

pub use faststart::mp4_faststart;
pub use map::*;

pub async fn probe(tools: &ToolsStatus, path: &Path) -> Result<MediaInfo, AppError> {
    let ffprobe = tools.ffprobe.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::ToolsMissing,
            "FFmpeg is needed first.",
            Some("ffprobe was not found.".to_string()),
        )
    })?;

    let ffprobe_path = Path::new(&ffprobe.path);

    let metadata = tokio::fs::metadata(path).await.map_err(|e| {
        AppError::new(
            ErrorCode::Unreadable,
            "Can't read this file.",
            Some(e.to_string()),
        )
    })?;
    let size_bytes = metadata.len();

    let path_str = path.to_string_lossy().to_string();

    // Main probe command (COOKBOOK §2)
    let args = [
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        "-show_chapters",
        &path_str,
    ];

    let captured = run_capture(ffprobe_path, &args, Duration::from_secs(20)).await?;
    if captured.status != 0 {
        return Err(map_error(&captured.stderr));
    }

    let mut raw_probe: raw::Probe = serde_json::from_str(&captured.stdout).map_err(|e| {
        AppError::new(
            ErrorCode::NotAVideo,
            "This file isn't a video.",
            Some(e.to_string()),
        )
    })?;

    // Check if HDR side data check is needed
    let has_hdr_transfer = raw_probe.streams.iter().any(|s| {
        let t = s.color_transfer.as_deref().unwrap_or("");
        t == "smpte2084" || t == "arib-std-b67"
    });

    if has_hdr_transfer {
        let hdr_args = [
            "-v",
            "error",
            "-print_format",
            "json",
            "-select_streams",
            "v:0",
            "-read_intervals",
            "%+#1",
            "-show_frames",
            "-show_entries",
            "frame=side_data_list",
            &path_str,
        ];
        if let Ok(hdr_cap) = run_capture(ffprobe_path, &hdr_args, Duration::from_secs(10)).await {
            if hdr_cap.status == 0 {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&hdr_cap.stdout) {
                    if let Some(frames) = val.get("frames").and_then(|f| f.as_array()) {
                        if let Some(first_frame) = frames.first() {
                            if let Some(sides) =
                                first_frame.get("side_data_list").and_then(|s| s.as_array())
                            {
                                if let Some(v_stream) = raw_probe
                                    .streams
                                    .iter_mut()
                                    .find(|s| s.codec_type.as_deref() == Some("video"))
                                {
                                    v_stream.side_data_list.extend(sides.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Faststart detection (ISO-BMFF only)
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase());

    let faststart = if let Some(ref e) = ext {
        if ["mp4", "m4v", "mov", "3gp", "ffpart"].contains(&e.as_str()) {
            let p = path.to_path_buf();
            tokio::task::spawn_blocking(move || mp4_faststart(&p).ok().flatten())
                .await
                .ok()
                .flatten()
        } else {
            None
        }
    } else {
        None
    };

    map_probe(raw_probe, size_bytes, faststart, ext.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn get_testdata_dir() -> PathBuf {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest.join("..").join("..").join("testdata")
    }

    #[tokio::test]
    #[ignore]
    async fn probe_testdata_all() {
        let tools = crate::tools::discover(None).await;
        assert!(
            tools.ok,
            "FFmpeg and FFprobe must be available for integration tests"
        );

        let testdata = get_testdata_dir();
        if !testdata.is_dir() {
            panic!("testdata directory not found, run scripts/gen-testmedia.ps1 first");
        }

        // 1. Not a video
        let not_video_path = testdata.join("not_a_video.mp4");
        if not_video_path.is_file() {
            let res = probe(&tools, &not_video_path).await;
            assert!(res.is_err(), "not_a_video.mp4 must fail");
            assert_eq!(res.unwrap_err().code, ErrorCode::NotAVideo);
        }

        // 2. Corrupt truncated
        let corrupt_path = testdata.join("corrupt_truncated.mp4");
        if corrupt_path.is_file() {
            let res = probe(&tools, &corrupt_path).await;
            let err = res.expect_err("corrupt_truncated.mp4 must fail");
            assert_eq!(err.code, ErrorCode::Unreadable);
            assert_eq!(err.message, "This file looks damaged or incomplete.");
        }

        // 3. h264 1080p 16:9
        let h264_path = testdata.join("h264_1080p30_169.mp4");
        if h264_path.is_file() {
            let media = probe(&tools, &h264_path).await.expect("h264 probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.width, 1920);
            assert_eq!(v.height, 1080);
            assert_eq!(v.display_width, 1920);
            assert_eq!(v.display_height, 1080);
            assert_eq!(v.codec, "h264");
            assert!(media.faststart.is_some(), "faststart must be probed");
            assert_eq!(media.faststart, Some(true));
        }

        // 4. Vertical video
        let vert_path = testdata.join("h264_1080x1920_30_vertical.mp4");
        if vert_path.is_file() {
            let media = probe(&tools, &vert_path)
                .await
                .expect("vertical probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.display_width, 1080);
            assert_eq!(v.display_height, 1920);
            assert_eq!(v.orientation, crate::types::Orientation::Vertical);
        }

        // 5. Rotated 90
        let rot_path = testdata.join("rotated90.mp4");
        if rot_path.is_file() {
            let media = probe(&tools, &rot_path)
                .await
                .expect("rotated probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.rotation, 90);
            assert_eq!(v.display_width, 1080);
            assert_eq!(v.display_height, 1920);
        }

        // 6. Anamorphic 480p
        let anamorphic_path = testdata.join("anamorphic_480p.mp4");
        if anamorphic_path.is_file() {
            let media = probe(&tools, &anamorphic_path)
                .await
                .expect("anamorphic probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.width, 720);
            assert_eq!(v.height, 480);
            assert_eq!(v.display_width, 854);
            assert_eq!(v.display_height, 480);
        }

        // 7. Interlaced
        let interlaced_path = testdata.join("interlaced_1080i.mp4");
        if interlaced_path.is_file() {
            let media = probe(&tools, &interlaced_path)
                .await
                .expect("interlaced probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.scan, crate::types::Scan::InterlacedTff);
        }

        // 8. HDR PQ
        let hdr_path = testdata.join("hdr_pq_tagged.mkv");
        if hdr_path.is_file() {
            let media = probe(&tools, &hdr_path).await.expect("hdr probe failed");
            let v = media.video.expect("must have video");
            assert_eq!(v.dynamic_range, crate::types::DynamicRange::Hdr10);
        }
    }

    #[tokio::test]
    #[ignore]
    async fn record_fixtures() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let app_dir = manifest_dir.parent().unwrap().parent().unwrap();
        let testdata = app_dir.join("testdata");
        let fixtures_dir = app_dir.join("fixtures");
        let media_dir = fixtures_dir.join("media");
        let cache_dir = app_dir.join("fixtures").join(".cache");

        tokio::fs::create_dir_all(&media_dir).await.unwrap();
        tokio::fs::create_dir_all(&cache_dir).await.unwrap();

        let tools = crate::tools::discover(None).await;
        let mut entries = Vec::new();

        let mut read_dir = tokio::fs::read_dir(&testdata).await.unwrap();
        while let Ok(Some(entry)) = read_dir.next_entry().await {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let id = uuid::Uuid::new_v4().to_string();
            let metadata = tokio::fs::metadata(&path).await.unwrap();
            let size_bytes = metadata.len();

            let probe_res = probe(&tools, &path).await;
            match probe_res {
                Ok(media) => {
                    let mut thumb_rel = None;
                    let mut poster_rel = None;

                    if media.video.is_some() {
                        let (t_path_opt, p_path_opt) =
                            crate::media_cache::generate_thumb_and_poster(
                                &tools,
                                &path,
                                media.duration_s,
                                &cache_dir,
                            )
                            .await;

                        if let Some(t_path) = t_path_opt {
                            let dest_name = format!("{}_thumb.jpg", stem);
                            let dest = media_dir.join(&dest_name);
                            let _ = tokio::fs::copy(&t_path, &dest).await;
                            thumb_rel = Some(format!("/media/{}", dest_name));
                        }
                        if let Some(p_path) = p_path_opt {
                            let dest_name = format!("{}_poster.jpg", stem);
                            let dest = media_dir.join(&dest_name);
                            let _ = tokio::fs::copy(&p_path, &dest).await;
                            poster_rel = Some(format!("/media/{}", dest_name));
                        }
                    }

                    entries.push(crate::types::FileEntry {
                        id,
                        path: path.to_string_lossy().to_string(),
                        name,
                        stem,
                        size_bytes,
                        state: crate::types::FileState::Ready,
                        thumb_path: thumb_rel,
                        poster_path: poster_rel,
                        media: Some(media),
                        quality: None,
                        error: None,
                    });
                }
                Err(err) => {
                    entries.push(crate::types::FileEntry {
                        id,
                        path: path.to_string_lossy().to_string(),
                        name,
                        stem,
                        size_bytes,
                        state: crate::types::FileState::Error,
                        thumb_path: None,
                        poster_path: None,
                        media: None,
                        quality: None,
                        error: Some(err),
                    });
                }
            }
        }

        let json = serde_json::to_string_pretty(&entries).unwrap();
        let files_json = fixtures_dir.join("files.json");
        tokio::fs::write(&files_json, json).await.unwrap();
        println!("Recorded {} fixtures into {:?}", entries.len(), files_json);
    }
}
