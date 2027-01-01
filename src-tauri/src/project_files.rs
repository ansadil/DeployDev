//! Project working directory file browser and manager commands.
//!
//! Lists folders and files beneath a project's working directory on its target
//! host (local filesystem or SSH/SFTP) with lazy per-directory requests,
//! serves bounded, read-only text previews, and mutates the tree through
//! create, rename, move, delete, upload and download operations. Every
//! requested relative path is normalized and kept inside the project working
//! directory.
//!
//! @module project_files
//! @author Eng.Adel
//! @since 2026-12-31
//! @lastModified 2027-01-01T17:22:30+03:00
//!
//! @changelog
//!   - 2027-01-01T17:22:30+03:00 | by AI Agent | Canonicalized local drag-out paths to native Windows form so Explorer can resolve them
//!   - 2027-01-01T14:12:00Z | by AI Agent | Returned a local drag preview icon path with staged drag-out files
//!   - 2027-01-01T13:50:00Z | by AI Agent | Added jailed create, rename, move, delete, upload, download and drag-out staging commands for the project file manager
//!   - 2026-12-31T06:58:20Z | by AI Agent | Created project file browser commands for lazy directory listing and bounded read-only file previews

use crate::db;
use crate::error::AppError;
use crate::models::{
    Project, ProjectFileDragOut, ProjectFileEntry, ProjectFileListing, ProjectFileMutationResult,
    ProjectFilePreview,
};
use crate::transport::{self, HostRuntime};
use crate::AppState;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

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

/// Validates a single file or folder name supplied by the file manager.
///
/// @private
/// @param {string} raw - Proposed entry name.
/// @returns {Result<string, AppError>} Trimmed name.
/// @throws {AppError} When the name is empty or contains path separators.
fn normalize_entry_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err(AppError::Message("Enter a valid file or folder name".into()));
    }
    if name.contains('/') || name.contains('\\') || name.contains(':') || name.contains('\0') {
        return Err(AppError::Message(
            "Names cannot contain path separators or reserved characters".into(),
        ));
    }
    Ok(name.to_string())
}

/// Returns the parent relative path of a jailed project path.
///
/// @private
/// @param {string} rel - Normalized relative path.
/// @returns {string} Parent folder path, or `""` for entries at the root.
fn parent_rel(rel: &str) -> String {
    match rel.rfind('/') {
        Some(idx) => rel[..idx].to_string(),
        None => String::new(),
    }
}

/// Returns the final name of a jailed project path.
///
/// @private
/// @param {string} rel - Normalized relative path.
/// @returns {string} Entry name.
fn name_rel(rel: &str) -> String {
    rel.rsplit('/').next().unwrap_or(rel).to_string()
}

/// Joins a parent relative path and a child name.
///
/// @private
/// @param {string} parent - Parent folder relative path.
/// @param {string} name - Child entry name.
/// @returns {string} Combined relative path.
fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// Returns true when `path` is `ancestor` or nested inside it.
///
/// @private
/// @param {string} ancestor - Candidate ancestor relative path.
/// @param {string} path - Path to test.
/// @returns {boolean} True when `path` is the ancestor or a descendant.
fn is_same_or_descendant(ancestor: &str, path: &str) -> bool {
    if ancestor.is_empty() {
        return true;
    }
    path == ancestor || path.starts_with(&format!("{ancestor}/"))
}

/// Removes a Windows `\\?\` verbatim prefix so native drag-out can parse the path.
///
/// @private
/// @param {string} path - Local path that may use a verbatim prefix.
/// @returns {string} Path without the verbatim prefix.
fn strip_verbatim_prefix(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .to_string()
}

/// Converts a local host path into a native absolute path the desktop drag API can open.
///
/// @private
/// @async
/// @param {string} path - Resolved local path that may use mixed separators.
/// @returns {Promise<string>} Canonical path without a Windows verbatim prefix.
async fn native_drag_path(path: &str) -> String {
    let canonical = tokio::fs::canonicalize(path)
        .await
        .unwrap_or_else(|_| PathBuf::from(path));
    strip_verbatim_prefix(&canonical.to_string_lossy())
}

/// Joins a local destination directory and a child name using the OS separator.
///
/// @private
/// @param {string} dir - Local directory path.
/// @param {string} name - Child name.
/// @returns {string} Combined local path.
fn join_local(dir: &str, name: &str) -> String {
    PathBuf::from(dir).join(name).to_string_lossy().into_owned()
}

/// Ensures the project working directory exists before a write operation.
///
/// @private
/// @async
/// @param {HostRuntime} rt - Target host runtime.
/// @param {string} work_dir - Working directory configured on the project.
/// @returns {Promise<void>} Resolves when the working directory exists.
/// @throws {AppError} When the directory cannot be created.
async fn ensure_work_dir(rt: &HostRuntime, work_dir: &str) -> Result<(), AppError> {
    transport::mkdir_all(rt, work_dir).await
}

/// Ensures a destination folder inside the working directory exists.
///
/// @private
/// @async
/// @param {HostRuntime} rt - Target host runtime.
/// @param {string} work_dir - Working directory configured on the project.
/// @param {string} dest_rel - Destination folder relative path.
/// @returns {Promise<void>} Resolves when the destination folder exists.
/// @throws {AppError} When the destination exists as a file or cannot be created.
async fn ensure_dest_folder(
    rt: &HostRuntime,
    work_dir: &str,
    dest_rel: &str,
) -> Result<(), AppError> {
    ensure_work_dir(rt, work_dir).await?;
    if dest_rel.is_empty() {
        return Ok(());
    }
    let dest_abs = join_work_dir(work_dir, dest_rel);
    let info = transport::inspect_path(rt, &dest_abs).await?;
    if info.exists && !info.is_dir {
        return Err(AppError::Message(format!(
            "\"{}\" is not a folder",
            name_rel(dest_rel)
        )));
    }
    if !info.exists {
        transport::mkdir_all(rt, &dest_abs).await?;
    }
    Ok(())
}

/// Prepares a destination path for a write, applying overwrite when requested.
///
/// @private
/// @async
/// @param {HostRuntime} rt - Target host runtime.
/// @param {string} dest_abs - Absolute destination path on the host.
/// @param {boolean} overwrite - Replace an existing destination when true.
/// @param {boolean} incoming_dir - True when the incoming item is a folder.
/// @param {boolean} merge_dirs - Keep an existing destination folder so children can be merged.
/// @returns {Promise<boolean>} False when a folder merge should continue without replacing the destination.
/// @throws {AppError} When a conflict exists and overwrite is false, or types cannot be replaced.
async fn prepare_destination(
    rt: &HostRuntime,
    dest_abs: &str,
    overwrite: bool,
    incoming_dir: bool,
    merge_dirs: bool,
) -> Result<bool, AppError> {
    let dest = transport::inspect_path(rt, dest_abs).await?;
    if !dest.exists {
        return Ok(true);
    }
    if dest.is_dir && incoming_dir {
        if merge_dirs {
            return Ok(false);
        }
        if !overwrite {
            return Err(AppError::Message(format!(
                "A file or folder named \"{}\" already exists",
                transport::path_name(dest_abs)
            )));
        }
        transport::remove_path(rt, dest_abs).await?;
        return Ok(true);
    }
    if !overwrite {
        return Err(AppError::Message(format!(
            "A file or folder named \"{}\" already exists",
            transport::path_name(dest_abs)
        )));
    }
    if dest.is_dir && !incoming_dir {
        return Err(AppError::Message(format!(
            "Cannot replace folder \"{}\" with a file",
            transport::path_name(dest_abs)
        )));
    }
    transport::remove_path(rt, dest_abs).await?;
    Ok(true)
}

/// Creates a folder inside a project's working directory.
///
/// Creates the working directory itself when it does not exist yet.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<string>} parent - Parent folder relative path; omitted for the root.
/// @param {string} name - New folder name.
/// @returns {Promise<ProjectFileMutationResult>} Created relative path.
/// @throws {AppError} When the name is invalid, a conflict exists, or the host write fails.
#[tauri::command]
pub async fn create_project_folder(
    state: State<'_, AppState>,
    project_id: String,
    parent: Option<String>,
    name: String,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let parent_rel = normalize_relative_path(parent.as_deref())?;
    let folder_name = normalize_entry_name(&name)?;
    ensure_dest_folder(&rt, &work_dir, &parent_rel).await?;
    let rel = join_rel(&parent_rel, &folder_name);
    let target = join_work_dir(&work_dir, &rel);
    let info = transport::inspect_path(&rt, &target).await?;
    if info.exists {
        return Err(AppError::Message(format!(
            "A file or folder named \"{folder_name}\" already exists"
        )));
    }
    transport::mkdir_all(&rt, &target).await?;
    Ok(ProjectFileMutationResult {
        paths: vec![rel],
        message: format!("Created folder {folder_name}"),
    })
}

/// Renames a file or folder inside a project's working directory.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string} path - Existing relative path.
/// @param {string} new_name - Replacement name without directories.
/// @param {boolean} overwrite - Replace a conflicting destination when true.
/// @returns {Promise<ProjectFileMutationResult>} New relative path.
/// @throws {AppError} When the path is invalid, missing, or the destination conflicts.
#[tauri::command]
pub async fn rename_project_entry(
    state: State<'_, AppState>,
    project_id: String,
    path: String,
    new_name: String,
    overwrite: bool,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let rel = normalize_relative_path(Some(&path))?;
    if rel.is_empty() {
        return Err(AppError::Message(
            "The working directory itself cannot be renamed here".into(),
        ));
    }
    let folder_name = normalize_entry_name(&new_name)?;
    let dest_rel = join_rel(&parent_rel(&rel), &folder_name);
    if dest_rel == rel {
        return Ok(ProjectFileMutationResult {
            paths: vec![rel],
            message: "Name is unchanged".into(),
        });
    }
    let source_abs = join_work_dir(&work_dir, &rel);
    let dest_abs = join_work_dir(&work_dir, &dest_rel);
    let source = transport::inspect_path(&rt, &source_abs).await?;
    if !source.exists {
        return Err(AppError::Message(format!("{rel} does not exist")));
    }
    prepare_destination(&rt, &dest_abs, overwrite, source.is_dir, false).await?;
    transport::rename_path(&rt, &source_abs, &dest_abs).await?;
    Ok(ProjectFileMutationResult {
        paths: vec![dest_rel],
        message: format!("Renamed to {folder_name}"),
    })
}

/// Moves one or more entries into a destination folder inside the working directory.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string[]} paths - Relative paths to move.
/// @param {Option<string>} dest - Destination folder relative path; omitted for the root.
/// @param {boolean} overwrite - Replace conflicting destination entries when true.
/// @returns {Promise<ProjectFileMutationResult>} Destination relative paths.
/// @throws {AppError} When a path would leave the working directory, nest inside itself, or conflict.
#[tauri::command]
pub async fn move_project_entries(
    state: State<'_, AppState>,
    project_id: String,
    paths: Vec<String>,
    dest: Option<String>,
    overwrite: bool,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let dest_rel = normalize_relative_path(dest.as_deref())?;
    if paths.is_empty() {
        return Err(AppError::Message("Select at least one file or folder to move".into()));
    }
    ensure_dest_folder(&rt, &work_dir, &dest_rel).await?;

    let mut moved = Vec::new();
    for raw in paths {
        let rel = normalize_relative_path(Some(&raw))?;
        if rel.is_empty() {
            return Err(AppError::Message(
                "The working directory itself cannot be moved".into(),
            ));
        }
        if parent_rel(&rel) == dest_rel {
            moved.push(rel);
            continue;
        }
        if is_same_or_descendant(&rel, &dest_rel) {
            return Err(AppError::Message(
                "A folder cannot be moved into itself".into(),
            ));
        }
        let name = name_rel(&rel);
        let target_rel = join_rel(&dest_rel, &name);
        let source_abs = join_work_dir(&work_dir, &rel);
        let dest_abs = join_work_dir(&work_dir, &target_rel);
        let source = transport::inspect_path(&rt, &source_abs).await?;
        if !source.exists {
            return Err(AppError::Message(format!("{rel} does not exist")));
        }
        prepare_destination(&rt, &dest_abs, overwrite, source.is_dir, false).await?;
        transport::rename_path(&rt, &source_abs, &dest_abs).await?;
        moved.push(target_rel);
    }

    Ok(ProjectFileMutationResult {
        message: if moved.len() == 1 {
            format!("Moved {}", name_rel(&moved[0]))
        } else {
            format!("Moved {} items", moved.len())
        },
        paths: moved,
    })
}

/// Deletes one or more files or folders inside a project's working directory.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string[]} paths - Relative paths to delete.
/// @returns {Promise<ProjectFileMutationResult>} Deleted relative paths.
/// @throws {AppError} When a path is invalid or the host delete fails.
#[tauri::command]
pub async fn delete_project_entries(
    state: State<'_, AppState>,
    project_id: String,
    paths: Vec<String>,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    if paths.is_empty() {
        return Err(AppError::Message(
            "Select at least one file or folder to delete".into(),
        ));
    }
    let mut deleted = Vec::new();
    for raw in paths {
        let rel = normalize_relative_path(Some(&raw))?;
        if rel.is_empty() {
            return Err(AppError::Message(
                "The working directory itself cannot be deleted here".into(),
            ));
        }
        let target = join_work_dir(&work_dir, &rel);
        transport::remove_path(&rt, &target).await?;
        deleted.push(rel);
    }
    Ok(ProjectFileMutationResult {
        message: if deleted.len() == 1 {
            format!("Deleted {}", name_rel(&deleted[0]))
        } else {
            format!("Deleted {} items", deleted.len())
        },
        paths: deleted,
    })
}

/// Uploads local files and folders from this PC into a project's working directory.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string[]} local_paths - Absolute paths on this PC.
/// @param {Option<string>} dest - Destination folder relative path; omitted for the root.
/// @param {boolean} overwrite - Replace conflicting destination entries when true.
/// @returns {Promise<ProjectFileMutationResult>} Uploaded destination relative paths.
/// @throws {AppError} When a local path is missing or the host write fails.
#[tauri::command]
pub async fn upload_project_paths(
    state: State<'_, AppState>,
    project_id: String,
    local_paths: Vec<String>,
    dest: Option<String>,
    overwrite: bool,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    let dest_rel = normalize_relative_path(dest.as_deref())?;
    if local_paths.is_empty() {
        return Err(AppError::Message("Choose at least one file or folder to upload".into()));
    }
    ensure_dest_folder(&rt, &work_dir, &dest_rel).await?;

    let mut uploaded = Vec::new();
    for local in local_paths {
        let trimmed = local.trim();
        if trimmed.is_empty() {
            continue;
        }
        let name = normalize_entry_name(&transport::path_name(trimmed))?;
        let target_rel = join_rel(&dest_rel, &name);
        let target_abs = join_work_dir(&work_dir, &target_rel);
        let local_meta = tokio::fs::symlink_metadata(trimmed).await.map_err(|e| {
            AppError::Message(format!("Could not read {trimmed}: {e}"))
        })?;
        let incoming_dir = if local_meta.file_type().is_symlink() {
            tokio::fs::metadata(trimmed)
                .await
                .map(|meta| meta.is_dir())
                .unwrap_or(false)
        } else {
            local_meta.is_dir()
        };
        if incoming_dir && local_meta.file_type().is_symlink() {
            continue;
        }
        let replace = prepare_destination(&rt, &target_abs, overwrite, incoming_dir, true).await?;
        if replace || incoming_dir {
            transport::upload_path(&rt, trimmed, &target_abs, overwrite).await?;
        }
        uploaded.push(target_rel);
    }
    if uploaded.is_empty() {
        return Err(AppError::Message("No uploadable files or folders were selected".into()));
    }
    Ok(ProjectFileMutationResult {
        message: if uploaded.len() == 1 {
            format!("Uploaded {}", name_rel(&uploaded[0]))
        } else {
            format!("Uploaded {} items", uploaded.len())
        },
        paths: uploaded,
    })
}

/// Downloads working-directory files and folders to a folder on this PC.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string[]} paths - Relative working-directory paths to download.
/// @param {string} local_dir - Destination folder on this PC.
/// @param {boolean} overwrite - Replace conflicting local entries when true.
/// @returns {Promise<ProjectFileMutationResult>} Downloaded relative paths.
/// @throws {AppError} When a path is missing or the local write fails.
#[tauri::command]
pub async fn download_project_paths(
    state: State<'_, AppState>,
    project_id: String,
    paths: Vec<String>,
    local_dir: String,
    overwrite: bool,
) -> Result<ProjectFileMutationResult, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    if paths.is_empty() {
        return Err(AppError::Message(
            "Select at least one file or folder to download".into(),
        ));
    }
    let dest_dir = local_dir.trim();
    if dest_dir.is_empty() {
        return Err(AppError::Message("Choose a destination folder on this PC".into()));
    }
    tokio::fs::create_dir_all(dest_dir).await.map_err(|e| {
        AppError::Message(format!("Could not create local folder {dest_dir}: {e}"))
    })?;

    let mut downloaded = Vec::new();
    for raw in paths {
        let rel = normalize_relative_path(Some(&raw))?;
        if rel.is_empty() {
            return Err(AppError::Message(
                "Download individual files or folders rather than the working directory root".into(),
            ));
        }
        let source_abs = join_work_dir(&work_dir, &rel);
        let local_target = join_local(dest_dir, &name_rel(&rel));
        transport::download_path(&rt, &source_abs, &local_target, overwrite).await?;
        downloaded.push(rel);
    }
    Ok(ProjectFileMutationResult {
        message: if downloaded.len() == 1 {
            format!("Downloaded {}", name_rel(&downloaded[0]))
        } else {
            format!("Downloaded {} items", downloaded.len())
        },
        paths: downloaded,
    })
}

/// Writes the application drag preview icon into the app data directory.
///
/// @private
/// @async
/// @param {PathBuf} data_dir - Application data directory.
/// @returns {Promise<string>} Absolute icon path.
/// @throws {AppError} When the icon file cannot be written.
async fn ensure_drag_icon(data_dir: &PathBuf) -> Result<String, AppError> {
    let icon_path = data_dir.join("drag-icon.png");
    if tokio::fs::metadata(&icon_path).await.is_err() {
        tokio::fs::write(&icon_path, include_bytes!("../icons/32x32.png"))
            .await
            .map_err(|e| {
                AppError::Message(format!(
                    "Could not write drag icon {}: {e}",
                    icon_path.display()
                ))
            })?;
    }
    Ok(strip_verbatim_prefix(
        &tokio::fs::canonicalize(&icon_path)
            .await
            .unwrap_or(icon_path)
            .to_string_lossy(),
    ))
}

/// Stages selected working-directory entries as local paths for native drag-out.
///
/// Local hosts return the real working-directory paths. SSH hosts download the
/// selection into an application temp directory first so the desktop can drop
/// real files and folders onto this PC.
///
/// @async
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string[]} paths - Relative working-directory paths to drag out.
/// @returns {Promise<ProjectFileDragOut>} Local absolute paths ready for native drag.
/// @throws {AppError} When a path is missing or staging fails.
#[tauri::command]
pub async fn prepare_project_drag_out(
    state: State<'_, AppState>,
    project_id: String,
    paths: Vec<String>,
) -> Result<ProjectFileDragOut, AppError> {
    let (project, rt) = load_project_runtime(&state, &project_id)?;
    let work_dir = require_work_dir(&project)?;
    if paths.is_empty() {
        return Err(AppError::Message(
            "Select at least one file or folder to drag out".into(),
        ));
    }

    let mut rels = Vec::new();
    for raw in paths {
        let rel = normalize_relative_path(Some(&raw))?;
        if rel.is_empty() {
            return Err(AppError::Message(
                "Drag individual files or folders rather than the working directory root".into(),
            ));
        }
        rels.push(rel);
    }

    if rt.kind == "local" {
        let mut local_paths = Vec::new();
        for rel in &rels {
            let abs = join_work_dir(&work_dir, rel);
            let resolved = transport::resolve_host_path(&rt, &abs).await?;
            let info = transport::inspect_path(&rt, &resolved).await?;
            if !info.exists {
                return Err(AppError::Message(format!("{rel} does not exist")));
            }
            local_paths.push(native_drag_path(&resolved).await);
        }
        return Ok(ProjectFileDragOut {
            local_paths,
            icon_path: ensure_drag_icon(&state.data_dir).await?,
        });
    }

    let staging_root = state
        .data_dir
        .join("drag-out")
        .join(&project.id)
        .join(Uuid::new_v4().to_string());
    tokio::fs::create_dir_all(&staging_root).await.map_err(|e| {
        AppError::Message(format!(
            "Could not create drag-out staging folder {}: {e}",
            staging_root.display()
        ))
    })?;

    let mut local_paths = Vec::new();
    for rel in rels {
        let source_abs = join_work_dir(&work_dir, &rel);
        let local_target = staging_root
            .join(name_rel(&rel))
            .to_string_lossy()
            .into_owned();
        transport::download_path(&rt, &source_abs, &local_target, true).await?;
        let canonical = tokio::fs::canonicalize(&local_target)
            .await
            .unwrap_or_else(|_| PathBuf::from(&local_target));
        local_paths.push(strip_verbatim_prefix(&canonical.to_string_lossy()));
    }
    Ok(ProjectFileDragOut {
        local_paths,
        icon_path: ensure_drag_icon(&state.data_dir).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::normalize_relative_path;

    /// Rejects parent-directory traversal so mutations stay inside the working directory.
    #[test]
    fn rejects_path_escape() {
        assert!(normalize_relative_path(Some("../secret")).is_err());
        assert!(normalize_relative_path(Some("ok/../../etc")).is_err());
        assert_eq!(normalize_relative_path(Some("folder/file.txt")).unwrap(), "folder/file.txt");
        assert_eq!(normalize_relative_path(Some("")).unwrap(), "");
    }
}
