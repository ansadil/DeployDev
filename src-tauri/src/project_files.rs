//! Project working directory file browser commands.
//!
//! Lists folders and files beneath a project's working directory on its target
//! host (local filesystem or SSH/SFTP) with lazy per-directory requests and
//! serves bounded, read-only text previews. Every requested relative path is
//! normalized and kept inside the project working directory.
//!
//! @module project_files
//! @author Eng.Adel
//! @since 2026-12-31
//! @lastModified 2026-12-31T06:58:20Z
//!
//! @changelog
//!   - 2026-12-31T06:58:20Z | by AI Agent | Created project file browser commands for lazy directory listing and bounded read-only file previews

use crate::db;
use crate::error::AppError;
use crate::models::{Project, ProjectFileEntry, ProjectFileListing, ProjectFilePreview};
use crate::transport::{self, HostRuntime};
use crate::AppState;
use tauri::State;

/// Maximum number of leading bytes returned for a file preview.
const MAX_PREVIEW_BYTES: usize = 200 * 1024;
/// How many leading bytes are checked for NUL markers when detecting binary files.
const BINARY_SNIFF_BYTES: usize = 8 * 1024;
/// Percentage of replacement characters above which a preview is treated as binary.
const BINARY_REPLACEMENT_PERCENT: usize = 5;

/// Normalizes a browser path into a safe relative path under the working directory.
///
/// @private
/// @param {Option<string>} raw - Relative path supplied by the frontend.
/// @returns {Result<string, AppError>} POSIX-style relative path (`""` for the root).
/// @throws {AppError} When the path contains traversal or unsupported characters.
fn normalize_relative_path(raw: Option<&str>) -> Result<String, AppError> {
    let Some(raw) = raw else {
        return Ok(String::new());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "." {
        return Ok(String::new());
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in trimmed.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(AppError::Message(
                "Path cannot leave the project working directory".into(),
            ));
        }
        if part.contains('\\') || part.contains(':') || part.contains('\0') {
            return Err(AppError::Message("Path contains characters that are not allowed".into()));
        }
        parts.push(part);
    }
    Ok(parts.join("/"))
}

/// Joins the project working directory and a normalized relative path.
///
/// @private
/// @param {string} work_dir - Working directory configured on the project.
/// @param {string} rel - Normalized relative path (empty for the root).
/// @returns {string} Path on the target host.
fn join_work_dir(work_dir: &str, rel: &str) -> String {
    let base = work_dir.trim().trim_end_matches('/');
    if rel.is_empty() {
        if base.is_empty() {
            "/".to_string()
        } else {
            base.to_string()
        }
    } else if base.is_empty() {
        format!("/{rel}")
    } else {
        format!("{base}/{rel}")
    }
}

/// Loads the project record and its target host runtime in one database lock.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @returns {Result<[Project, HostRuntime]>} Project and decrypted host runtime.
/// @throws {AppError} When the project or host cannot be loaded.
fn load_project_runtime(
    state: &AppState,
    project_id: &str,
) -> Result<(Project, HostRuntime), AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let project = db::get_project(&conn, project_id)?;
    let rt = db::load_host_runtime(&conn, &state.secrets, &project.host_id)?;
    Ok((project, rt))
}

/// Validates that a project has a working directory configured.
///
/// @private
/// @param {Project} project - Project record.
/// @returns {Result<string, AppError>} Trimmed working directory value.
/// @throws {AppError} When the project has no working directory.
fn require_work_dir(project: &Project) -> Result<String, AppError> {
    let work_dir = project.work_dir.trim();
    if work_dir.is_empty() {
        return Err(AppError::Message(
            "This project has no working directory configured".into(),
        ));
    }
    Ok(work_dir.to_string())
}

/// Lists one folder inside a project's working directory on the target host.
///
/// Lazy per-folder listing keeps remote SSH/SFTP browsing responsive: the
/// frontend requests the root first and fetches nested folders only when a
/// tree node is expanded or opened.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<string>} path - Folder path relative to the working directory; omitted for the root.
/// @returns {Promise<ProjectFileListing>} Resolved path, existence flag and sorted entries.
/// @throws {AppError} When the project, host or folder cannot be read.
#[tauri::command]
pub async fn list_project_files(
    state: State<'_, AppState>,
    project_id: String,
    path: Option<String>,
) -> Result<ProjectFileListing, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let rel = normalize_relative_path(path.as_deref())?;
    let target = join_work_dir(&work_dir, &rel);
    let listing = transport::list_dir(&rt, &target).await?;
    let entries = listing
        .entries
        .into_iter()
        .map(|entry| {
            let entry_path = if rel.is_empty() {
                entry.name.clone()
            } else {
                format!("{rel}/{}", entry.name)
            };
            ProjectFileEntry {
                name: entry.name,
                path: entry_path,
                is_dir: entry.is_dir,
                is_symlink: entry.is_symlink,
                size: entry.size,
                modified_at: entry.modified_at,
            }
        })
        .collect();
    Ok(ProjectFileListing {
        resolved_path: listing.resolved_path,
        path: rel,
        exists: listing.exists,
        entries,
    })
}

/// Reads a bounded, read-only preview of one file inside a project's working directory.
///
/// Only the leading [`MAX_PREVIEW_BYTES`] of the file are read. Binary files are
/// detected and returned without text content so the UI can explain why no
/// preview is shown.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string} path - File path relative to the working directory.
/// @returns {Promise<ProjectFilePreview>} Text preview with binary, truncation and size metadata.
/// @throws {AppError} When the project, host or file cannot be read.
#[tauri::command]
pub async fn read_project_file(
    state: State<'_, AppState>,
    project_id: String,
    path: String,
) -> Result<ProjectFilePreview, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let rel = normalize_relative_path(Some(&path))?;
    if rel.is_empty() {
        return Err(AppError::Message("Choose a file to preview".into()));
    }
    let target = join_work_dir(&work_dir, &rel);
    let chunk = transport::read_file_prefix(&rt, &target, MAX_PREVIEW_BYTES).await?;
    let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();

    let has_nul = chunk
        .bytes
        .iter()
        .take(BINARY_SNIFF_BYTES)
        .any(|byte| *byte == 0);
    let (binary, content) = if has_nul {
        (true, String::new())
    } else {
        let text = String::from_utf8_lossy(&chunk.bytes).into_owned();
        let char_count = text.chars().count().max(1);
        let replacements = text.chars().filter(|ch| *ch == '\u{FFFD}').count();
        let looks_binary = replacements > 2
            && replacements.saturating_mul(100) > char_count.saturating_mul(BINARY_REPLACEMENT_PERCENT);
        if looks_binary {
            (true, String::new())
        } else {
            (false, text)
        }
    };

    Ok(ProjectFilePreview {
        name,
        path: rel,
        content,
        binary,
        truncated: chunk.truncated,
        size: chunk.size.unwrap_or(chunk.bytes.len() as u64),
    })
}
