use std::{path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

use crate::error::{AppError, ErrorCode};

/// Call once at startup. Every child process (FFmpeg) inherits the job and is
/// killed by Windows if FrameForge exits or crashes.
#[cfg(windows)]
pub fn init_kill_on_close_job() -> Result<(), AppError> {
    let job = win32job::Job::create().map_err(AppError::internal)?;
    let mut info = job
        .query_extended_limit_info()
        .map_err(AppError::internal)?;
    info.limit_kill_on_job_close();
    job.set_extended_limit_info(&info)
        .map_err(AppError::internal)?;
    job.assign_current_process().map_err(AppError::internal)?;
    // Keep the job handle open for the whole process lifetime.
    // If it were dropped, Windows would kill this process and its children immediately.
    std::mem::forget(job);
    Ok(())
}

#[cfg(not(windows))]
pub fn init_kill_on_close_job() -> Result<(), AppError> {
    Ok(())
}

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        c.creation_flags(CREATE_NO_WINDOW);
    }

    c
}

#[derive(Debug, Clone)]
pub struct Captured {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Short commands only (-version, -encoders, ffprobe). Long jobs use the streaming runner (Phase 4).
pub async fn run_capture(
    program: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<Captured, AppError> {
    let child = command(program).args(args).spawn()?;
    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(out)) => Ok(Captured {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }),
        Ok(Err(e)) => Err(e.into()),
        Err(_) => Err(AppError::timeout()), // child dropped -> kill_on_drop kills it
    }
}

pub fn spawn_child_sync(
    program: &Path,
    args: &[&str],
    cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Captured, AppError> {
    if let Some(c) = &cancel {
        if c.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(AppError {
                code: ErrorCode::Cancelled,
                message: "Command cancelled".into(),
                detail: None,
            });
        }
    }

    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(AppError::from)?;

    if let Some(c) = cancel {
        use std::io::Read;

        let stdout_handle = child.stdout.take().map(|mut out| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = out.read_to_end(&mut buf);
                buf
            })
        });
        let stderr_handle = child.stderr.take().map(|mut err| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = err.read_to_end(&mut buf);
                buf
            })
        });

        loop {
            if c.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                if let Some(h) = stderr_handle {
                    let _ = h.join();
                }
                return Err(AppError {
                    code: ErrorCode::Cancelled,
                    message: "Command cancelled".into(),
                    detail: None,
                });
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    let stdout_buf = stdout_handle
                        .and_then(|h| h.join().ok())
                        .unwrap_or_default();
                    let stderr_buf = stderr_handle
                        .and_then(|h| h.join().ok())
                        .unwrap_or_default();
                    return Ok(Captured {
                        status: status.code().unwrap_or(-1),
                        stdout: String::from_utf8_lossy(&stdout_buf).into_owned(),
                        stderr: String::from_utf8_lossy(&stderr_buf).into_owned(),
                    });
                }
                Ok(None) => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = stdout_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = stderr_handle {
                        let _ = h.join();
                    }
                    return Err(AppError::from(e));
                }
            }
        }
    } else {
        let out = child.wait_with_output().map_err(AppError::from)?;
        Ok(Captured {
            status: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// Maps FFmpeg/FFprobe stderr output to typed AppError.
pub fn map_error(stderr: &str) -> AppError {
    let lower = stderr.to_lowercase();
    if lower.contains("no space left on device")
        || lower.contains("not enough space")
        || lower.contains("os error 112")
    {
        AppError::new(
            ErrorCode::DiskFull,
            "The output drive ran out of space.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("permission denied") || lower.contains("os error 5") {
        AppError::new(
            ErrorCode::PermissionDenied,
            "FrameForge can't write to this folder.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("file name too long") || lower.contains("os error 206") {
        AppError::new(
            ErrorCode::PathTooLong,
            "Output path is too long.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("invalid data found when processing input") {
        AppError::new(
            ErrorCode::NotAVideo,
            "This file isn't a video.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("unknown encoder")
        || lower.contains("encoder not found")
        || lower.contains("cannot load nvcuda.dll")
        || lower.contains("no nvenc capable devices")
        || lower.contains("openencodesessionex failed")
        || lower.contains("_amf @")
        || lower.contains("amf failed")
        || lower.contains("createcomponent(amf")
        || lower.contains("mfx session")
        || lower.contains("error applying encoder options")
        || lower.contains("error setting option")
        || lower.contains("error while opening encoder")
    {
        AppError::new(
            ErrorCode::EncoderFailed,
            "The encoder failed to start.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("no such filter")
        || lower.contains("error linking filters")
        || lower.contains("error initializing filter")
    {
        AppError::new(
            ErrorCode::FilterUnavailable,
            "A requested filter is not available.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("moov atom not found")
        || lower.contains("error reading header")
        || lower.contains("end of file")
        || lower.contains("invalid argument")
    {
        AppError::new(
            ErrorCode::Unreadable,
            "This file looks damaged or incomplete.",
            Some(stderr.to_string()),
        )
    } else {
        AppError::new(
            ErrorCode::Internal,
            "Something went wrong.",
            Some(stderr.to_string()),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProgressTick {
    pub out_time_s: f64,
    pub speed: Option<f32>,
    pub ended: bool,
}

#[derive(Debug)]
pub enum RunError {
    Cancelled,
    Failed {
        code: i32,
        stderr_tail: Vec<String>,
        app_error: AppError,
    },
}

pub async fn run_streaming(
    ffmpeg: &Path,
    args: &[String],
    cancel: tokio_util::sync::CancellationToken,
    mut on_tick: impl FnMut(ProgressTick) + Send,
) -> Result<(), RunError> {
    let mut child = command(ffmpeg)
        .args(args)
        .spawn()
        .map_err(|e| RunError::Failed {
            code: -1,
            stderr_tail: vec![e.to_string()],
            app_error: AppError::from(e),
        })?;

    let stdout = child.stdout.take().ok_or_else(|| RunError::Failed {
        code: -1,
        stderr_tail: vec!["Could not capture stdout".into()],
        app_error: AppError::internal("Could not capture stdout"),
    })?;

    let stderr = child.stderr.take().ok_or_else(|| RunError::Failed {
        code: -1,
        stderr_tail: vec!["Could not capture stderr".into()],
        app_error: AppError::internal("Could not capture stderr"),
    })?;

    let tail = std::sync::Arc::new(std::sync::Mutex::new(
        std::collections::VecDeque::with_capacity(50),
    ));
    let tail_w = tail.clone();

    let err_task = tokio::spawn(async move {
        use tokio::io::AsyncBufReadExt;
        let mut lines = tokio::io::BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            let mut t = tail_w.lock().unwrap();
            if t.len() >= 50 {
                t.pop_front();
            }
            t.push_back(l);
        }
    });

    use tokio::io::AsyncBufReadExt;
    let mut lines = tokio::io::BufReader::new(stdout).lines();
    let mut cur = ProgressTick {
        out_time_s: 0.0,
        speed: None,
        ended: false,
    };

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                let _ = err_task.await;
                return Err(RunError::Cancelled);
            }
            line = lines.next_line() => match line {
                Ok(Some(l)) => {
                    if let Some(v) = l.strip_prefix("out_time_us=") {
                        if let Ok(us) = v.trim().parse::<i64>() {
                            if us >= 0 {
                                cur.out_time_s = us as f64 / 1_000_000.0;
                            }
                        }
                    } else if let Some(v) = l.strip_prefix("speed=") {
                        cur.speed = v.trim().trim_end_matches('x').parse().ok();
                    } else if let Some(v) = l.strip_prefix("progress=") {
                        cur.ended = v.trim() == "end";
                        on_tick(cur);
                    }
                }
                _ => break,
            }
        }
    }

    let status = child.wait().await.map_err(|e| RunError::Failed {
        code: -1,
        stderr_tail: vec![e.to_string()],
        app_error: AppError::from(e),
    })?;

    let _ = err_task.await;
    let code = status.code().unwrap_or(-1);

    if status.success() {
        Ok(())
    } else {
        let stderr_lines: Vec<String> = tail.lock().unwrap().iter().cloned().collect();
        let stderr_joined = stderr_lines.join("\n");
        let app_error = map_error(&stderr_joined);
        Err(RunError::Failed {
            code,
            stderr_tail: stderr_lines,
            app_error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_error_disk_full() {
        let err = map_error("Error writing trailer: No space left on device");
        assert_eq!(err.code, ErrorCode::DiskFull);
    }

    #[test]
    fn test_map_error_permission_denied() {
        let err = map_error("output.mp4: Permission denied");
        assert_eq!(err.code, ErrorCode::PermissionDenied);
    }

    #[test]
    fn test_map_error_not_a_video() {
        let err = map_error(
            "[mov,mp4,m4a,3gp,3g2,mj2 @ 000001] Invalid data found when processing input",
        );
        assert_eq!(err.code, ErrorCode::NotAVideo);
    }

    #[test]
    fn test_map_error_damaged_file() {
        for sample in [
            "mov,mp4,m4a: error reading header",
            "End of file",
            "Invalid argument",
            "moov atom not found",
        ] {
            let err = map_error(sample);
            assert_eq!(err.code, ErrorCode::Unreadable);
            assert_eq!(err.message, "This file looks damaged or incomplete.");
        }
    }

    #[test]
    fn test_map_error_encoder_failed() {
        let err = map_error("Unknown encoder 'libx264_fake'");
        assert_eq!(err.code, ErrorCode::EncoderFailed);
    }

    #[test]
    fn test_map_error_names_the_real_cause() {
        let err = map_error("Error applying encoder options: Invalid argument");
        assert_eq!(err.code, ErrorCode::EncoderFailed);
        let err = map_error("Error linking filters\nError : Invalid argument");
        assert_eq!(err.code, ErrorCode::FilterUnavailable);
        let err = map_error("C:/amf_mfx_clip.mp4: moov atom not found");
        assert_eq!(err.code, ErrorCode::Unreadable);
    }

    #[test]
    fn test_map_error_filter_unavailable() {
        let err = map_error("No such filter: 'fakefilter'");
        assert_eq!(err.code, ErrorCode::FilterUnavailable);
    }

    #[test]
    fn test_exec_no_window_flag() {
        assert_eq!(CREATE_NO_WINDOW, 0x0800_0000);
        let cmd = command(Path::new("ffmpeg"));
        // Ensures command function builds successfully
        assert_eq!(cmd.as_std().get_program(), "ffmpeg");
    }

    #[tokio::test]
    #[ignore]
    async fn exec_timeout_kills() {
        // Run a command that sleeps or generates endless stream
        let res = run_capture(
            Path::new("ffmpeg"),
            &["-f", "lavfi", "-i", "testsrc2", "-f", "null", "-"],
            Duration::from_millis(500),
        )
        .await;
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().code, ErrorCode::Timeout);
    }
}
