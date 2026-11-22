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

/// Maps FFmpeg/FFprobe stderr output to typed AppError.
pub fn map_error(stderr: &str) -> AppError {
    let lower = stderr.to_lowercase();
    if lower.contains("no space left on device") || lower.contains("not enough space") {
        AppError::new(
            ErrorCode::DiskFull,
            "The output drive ran out of space.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("permission denied") {
        AppError::new(
            ErrorCode::PermissionDenied,
            "FrameForge can't write to this folder.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("invalid data found when processing input") {
        AppError::new(
            ErrorCode::NotAVideo,
            "This file isn't a video.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("unknown encoder")
        || lower.contains("cannot load nvcuda.dll")
        || lower.contains("error while opening encoder")
    {
        AppError::new(
            ErrorCode::EncoderFailed,
            "The encoder failed to start.",
            Some(stderr.to_string()),
        )
    } else if lower.contains("no such filter") {
        AppError::new(
            ErrorCode::FilterUnavailable,
            "A requested filter is not available.",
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
    fn test_map_error_encoder_failed() {
        let err = map_error("Unknown encoder 'libx264_fake'");
        assert_eq!(err.code, ErrorCode::EncoderFailed);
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
