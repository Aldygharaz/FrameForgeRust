use std::{collections::HashMap, path::Path, sync::Arc};
use tokio::sync::{RwLock, Semaphore};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    error::{AppError, ErrorCode},
    types::{FileEntry, FileState},
};

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "mpg", "mpeg", "3gp",
];

pub const MAX_FILES_LIMIT: usize = 100;

pub struct FileRegistry {
    entries: RwLock<Vec<FileEntry>>,
    tokens: RwLock<HashMap<String, CancellationToken>>,
    pub probe_semaphore: Arc<Semaphore>,
}

impl Default for FileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FileRegistry {
    pub fn new() -> Self {
        Self {
            entries: RwLock::new(Vec::new()),
            tokens: RwLock::new(HashMap::new()),
            probe_semaphore: Arc::new(Semaphore::new(4)),
        }
    }

    pub async fn add_paths(&self, paths: &[String]) -> Result<Vec<FileEntry>, AppError> {
        let mut entries_guard = self.entries.write().await;
        let mut tokens_guard = self.tokens.write().await;

        let mut added = Vec::new();

        // Check the limit before adding anything, so no entry is left unprobed.
        let new_count = paths
            .iter()
            .filter(|p| {
                let canon = std::fs::canonicalize(p)
                    .map(|c| c.to_string_lossy().to_string())
                    .unwrap_or_else(|_| p.to_string());
                !entries_guard.iter().any(|e| e.path == canon)
            })
            .count();
        if entries_guard.len() + new_count > MAX_FILES_LIMIT {
            return Err(AppError::new(
                ErrorCode::InvalidSettings,
                "Up to 100 videos at a time.",
                Some("Registry limit of 100 files reached.".to_string()),
            ));
        }

        for raw_path in paths {
            let path_obj = Path::new(raw_path);
            let canon = match std::fs::canonicalize(path_obj) {
                Ok(c) => c,
                Err(e) => {
                    // Entry with Unreadable error
                    let id = Uuid::new_v4().to_string();
                    let name = path_obj
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| raw_path.clone());
                    let stem = path_obj
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| name.clone());

                    let err_entry = FileEntry {
                        id: id.clone(),
                        path: raw_path.clone(),
                        name,
                        stem,
                        size_bytes: 0,
                        state: FileState::Error,
                        thumb_path: None,
                        poster_path: None,
                        media: None,
                        quality: None,
                        error: Some(AppError::new(
                            ErrorCode::Unreadable,
                            "Can't read this file.",
                            Some(e.to_string()),
                        )),
                    };
                    entries_guard.push(err_entry.clone());
                    added.push(err_entry);
                    continue;
                }
            };

            let canon_str = canon.to_string_lossy().to_string();

            // Check deduplication
            if let Some(existing) = entries_guard.iter().find(|e| e.path == canon_str) {
                added.push(existing.clone());
                continue;
            }

            let name = canon
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| raw_path.clone());
            let stem = canon
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| name.clone());

            let ext = canon
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();

            let size_bytes = std::fs::metadata(&canon).map(|m| m.len()).unwrap_or(0);
            let id = Uuid::new_v4().to_string();

            let entry = if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
                FileEntry {
                    id: id.clone(),
                    path: canon_str,
                    name,
                    stem,
                    size_bytes,
                    state: FileState::Error,
                    thumb_path: None,
                    poster_path: None,
                    media: None,
                    quality: None,
                    error: Some(AppError::new(
                        ErrorCode::NotAVideo,
                        "Not a video file",
                        Some(format!("Unsupported extension: {ext}")),
                    )),
                }
            } else {
                let token = CancellationToken::new();
                tokens_guard.insert(id.clone(), token);

                FileEntry {
                    id: id.clone(),
                    path: canon_str,
                    name,
                    stem,
                    size_bytes,
                    state: FileState::Probing,
                    thumb_path: None,
                    poster_path: None,
                    media: None,
                    quality: None,
                    error: None,
                }
            };

            entries_guard.push(entry.clone());
            added.push(entry);
        }

        Ok(added)
    }

    pub async fn remove_file(&self, id: &str) -> Option<FileEntry> {
        let mut tokens_guard = self.tokens.write().await;
        if let Some(token) = tokens_guard.remove(id) {
            token.cancel();
        }

        let mut entries_guard = self.entries.write().await;
        entries_guard
            .iter()
            .position(|e| e.id == id)
            .map(|idx| entries_guard.remove(idx))
    }

    pub async fn update_file(&self, entry: FileEntry) {
        let mut entries_guard = self.entries.write().await;
        if let Some(existing) = entries_guard.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        }
    }

    pub async fn get_file(&self, id: &str) -> Option<FileEntry> {
        let entries_guard = self.entries.read().await;
        entries_guard.iter().find(|e| e.id == id).cloned()
    }

    pub async fn list_files(&self) -> Vec<FileEntry> {
        let entries_guard = self.entries.read().await;
        entries_guard.clone()
    }

    pub async fn get_token(&self, id: &str) -> Option<CancellationToken> {
        let tokens_guard = self.tokens.read().await;
        tokens_guard.get(id).cloned()
    }
}

/// Expands CLI file/folder inputs into concrete file paths, sorted by filename.
/// Explicitly passed files are included even if their extension is unknown so probing
/// reports a clear NotAVideo error. Folders only collect `SUPPORTED_EXTENSIONS`.
pub fn expand_video_inputs(
    inputs: &[std::path::PathBuf],
    recursive: bool,
) -> Result<Vec<std::path::PathBuf>, AppError> {
    let mut out = Vec::new();
    for input in inputs {
        if !input.exists() {
            return Err(AppError::new(
                ErrorCode::Unreadable,
                format!("Input path not found: {}", input.display()),
                None,
            ));
        }
        if input.is_file() {
            out.push(input.clone());
        } else if input.is_dir() {
            let mut found = Vec::new();
            collect_dir_videos(input, recursive, &mut found)?;
            found.sort_by(|a, b| {
                let na = a
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let nb = b
                    .file_name()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                na.cmp(&nb).then_with(|| a.cmp(b))
            });
            out.extend(found);
        }
    }
    Ok(out)
}

fn collect_dir_videos(
    dir: &Path,
    recursive: bool,
    out: &mut Vec<std::path::PathBuf>,
) -> Result<(), AppError> {
    let entries = std::fs::read_dir(dir).map_err(|e| {
        AppError::new(
            ErrorCode::Unreadable,
            format!("Cannot read directory {}: {e}", dir.display()),
            None,
        )
    })?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if recursive {
                collect_dir_videos(&p, true, out)?;
            }
        } else if p.is_file() {
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
                out.push(p);
            }
        }
    }
    Ok(())
}

/// Builds a ready `FileEntry` from a disk path and probed `MediaInfo`.
pub fn make_file_entry(path: &Path, media: crate::types::MediaInfo) -> FileEntry {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = canon
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| canon.to_string_lossy().to_string());
    let stem = canon
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.clone());
    FileEntry {
        id: Uuid::new_v4().to_string(),
        path: canon.to_string_lossy().to_string(),
        name,
        stem,
        size_bytes: media.size_bytes,
        state: FileState::Ready,
        thumb_path: None,
        poster_path: None,
        media: Some(media),
        quality: None,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn add_files_dedupes() {
        let reg = FileRegistry::new();
        let temp = std::env::temp_dir().join(format!("ff_dedupe_test_{}.mp4", std::process::id()));
        std::fs::write(&temp, b"test").unwrap();
        let path_str = temp.to_string_lossy().to_string();

        let res1 = reg
            .add_paths(std::slice::from_ref(&path_str))
            .await
            .unwrap();
        assert_eq!(res1.len(), 1);

        let res2 = reg
            .add_paths(std::slice::from_ref(&path_str))
            .await
            .unwrap();
        assert_eq!(res2.len(), 1);

        let all = reg.list_files().await;
        assert_eq!(all.len(), 1);

        let _ = std::fs::remove_file(&temp);
    }

    #[tokio::test]
    async fn add_files_rejects_extension() {
        let reg = FileRegistry::new();
        let temp = std::env::temp_dir().join(format!("ff_reject_test_{}.txt", std::process::id()));
        std::fs::write(&temp, b"test text").unwrap();
        let path_str = temp.to_string_lossy().to_string();

        let res = reg
            .add_paths(std::slice::from_ref(&path_str))
            .await
            .unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].state, FileState::Error);
        assert_eq!(res[0].error.as_ref().unwrap().code, ErrorCode::NotAVideo);

        let _ = std::fs::remove_file(&temp);
    }

    #[tokio::test]
    async fn add_files_limit_100() {
        let reg = FileRegistry::new();
        let mut paths = Vec::new();
        let dir = std::env::temp_dir().join(format!("ff_limit_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        for i in 0..101 {
            let p = dir.join(format!("file_{i}.mp4"));
            std::fs::write(&p, b"").unwrap();
            paths.push(p.to_string_lossy().to_string());
        }

        let res = reg.add_paths(&paths).await;
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().code, ErrorCode::InvalidSettings);
        assert!(reg.list_files().await.is_empty(), "nothing half-added");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
