use std::path::Path;
use std::time::Duration;

use crate::exec::run_capture;
use crate::types::{EncoderInfo, EncoderKind, SmokeTest};

pub async fn retest_encoders(ffmpeg: &Path, current_encoders: &[EncoderInfo]) -> Vec<EncoderInfo> {
    let mut updated = Vec::with_capacity(current_encoders.len());

    for enc in current_encoders {
        if enc.kind == EncoderKind::Cpu {
            updated.push(enc.clone());
            continue;
        }

        // Test HW encoder
        let args = [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1280x720:rate=30",
            "-t",
            "1",
            "-c:v",
            &enc.name,
            "-f",
            "null",
            "-",
        ];

        let res = run_capture(ffmpeg, &args, Duration::from_secs(20)).await;
        let mut new_enc = enc.clone();
        match res {
            Ok(cap) if cap.status == 0 => {
                new_enc.smoke_test = SmokeTest::Passed;
            }
            Ok(cap) => {
                let reason = if cap.stderr.trim().is_empty() {
                    format!("Process exited with code {}", cap.status)
                } else {
                    cap.stderr
                        .trim()
                        .lines()
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                new_enc.smoke_test = SmokeTest::Failed { reason };
            }
            Err(e) => {
                new_enc.smoke_test = SmokeTest::Failed {
                    reason: e.to_string(),
                };
            }
        }
        updated.push(new_enc);
    }

    updated
}
