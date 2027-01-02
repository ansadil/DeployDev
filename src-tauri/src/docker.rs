//! Docker host commands: connections, containers, images, storage and system tools.
//!
//! Every command resolves a [`HostRuntime`] from SQLite + the encrypted vault,
//! then runs Docker CLI operations through the shared transport layer. Results
//! are plain JSON friendly values consumed by the Vue frontend.
//!
//! @module docker
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2027-01-02T11:50:00+03:00
//!
//! @changelog
//!   - 2027-01-02T11:50:00+03:00 | by AI Agent | Added inspect, connect and disconnect commands so containers can join or leave Docker networks on a host
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Added clone_image command that copies an image between hosts via a temporary tar archive and skips when the image id or any tag already exists on the destination
//!   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Added image archive import/export, tag add/retag/untag commands and full image ids for grouped tag display
//!   - 2026-12-30T23:09:00Z | by Eng.Adel Agent | Invalidate pooled SSH sessions when a host is saved or deleted so updated connections are used
//!   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Added exec_container command to run streamed shell commands inside a container
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added host CRUD, connection testing, host stats, container, image, volume, network and prune commands

use crate::db;
use crate::error::AppError;
use crate::models::*;
use crate::transport::{self, HostRuntime};
use crate::{finish_op, register_op, runtime_for, AppState};
use serde_json::Value;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tauri::State;
use uuid::Uuid;

/// Builds an owned argument vector from string slices.
///
/// @private
/// @param {string[]} items - Argument literals.
/// @returns {string[]} Owned argument list.
fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Trims an optional string and turns blanks into `None`.
///
/// @private
/// @param {Option<string>} value - Raw optional value.
/// @returns {Option<string>} Trimmed non-empty value.
fn clean(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// Requires a non-empty Docker resource identifier that cannot be parsed as a flag.
///
/// @private
/// @param {string} value - Raw network or container id or name.
/// @param {string} label - Human readable field name used in the error.
/// @returns {Result<string, AppError>} Trimmed identifier.
fn require_id(value: &str, label: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Message(format!("{label} is required")));
    }
    if trimmed.starts_with('-') {
        return Err(AppError::Message(format!("{label} is invalid")));
    }
    Ok(trimmed.to_string())
}

/// Normalizes optional network aliases, dropping blanks and rejecting flag-like values.
///
/// @private
/// @param {Option<string[]>} aliases - Raw alias list from the frontend.
/// @returns {Result<string[], AppError>} Clean alias list.
fn clean_aliases(aliases: Option<Vec<String>>) -> Result<Vec<String>, AppError> {
    let mut out = Vec::new();
    for alias in aliases.unwrap_or_default() {
        let trimmed = alias.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('-') {
            return Err(AppError::Message("Network alias is invalid".into()));
        }
        out.push(trimmed.to_string());
    }
    Ok(out)
}

/// Builds a unique temporary tar path on a remote host for image archives.
///
/// @private
/// @param {string} prefix - Short label such as `import` or `export`.
/// @returns {string} Absolute temporary path under `/tmp`.
fn temp_archive_path(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("/tmp/deploydev-{prefix}-{nanos}.tar")
}

/// Builds a unique temporary local tar path for cross-host image cloning.
///
/// @private
/// @param {string} prefix - Short label such as `clone`.
/// @returns {PathBuf} Path inside the operating system temporary directory.
fn local_temp_archive_path(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("deploydev-{prefix}-{nanos}.tar"))
}

/// Normalizes a Docker image id by removing an optional `sha256:` prefix.
///
/// @private
/// @param {string} id - Raw image id.
/// @returns {string} Normalized id slice.
fn normalize_image_id(id: &str) -> &str {
    let trimmed = id.trim();
    trimmed.strip_prefix("sha256:").unwrap_or(trimmed)
}

/// Validates host input and builds a runtime config, reusing stored secrets when blank.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {HostInput} input - Host form payload.
/// @returns {Result<HostRuntime, AppError>} Runtime configuration with decrypted secrets.
fn runtime_from_input(state: &AppState, input: &HostInput) -> Result<HostRuntime, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Message("Host name is required".into()));
    }
    if input.kind != "local" && input.kind != "ssh" {
        return Err(AppError::Message("Host kind must be 'local' or 'ssh'".into()));
    }
    let id = input.id.clone().unwrap_or_else(|| "draft".to_string());

    if input.kind == "local" {
        return Ok(HostRuntime {
            id,
            name: name.to_string(),
            kind: "local".into(),
            docker_host: clean(input.docker_host.clone()),
            ssh_host: None,
            ssh_port: None,
            ssh_user: None,
            auth_type: None,
            fingerprint: None,
            password: None,
            private_key: None,
            passphrase: None,
        });
    }

    let ssh_host = clean(input.ssh_host.clone())
        .ok_or_else(|| AppError::Message("SSH host is required for SSH connections".into()))?;
    let ssh_user = clean(input.ssh_user.clone())
        .ok_or_else(|| AppError::Message("SSH user is required for SSH connections".into()))?;
    let auth_type = clean(input.auth_type.clone()).unwrap_or_else(|| "password".into());
    if auth_type != "password" && auth_type != "key" {
        return Err(AppError::Message("SSH auth type must be 'password' or 'key'".into()));
    }

    let existing_id = input.id.clone();
    let stored = |suffix: &str| -> Option<String> {
        existing_id
            .as_ref()
            .and_then(|hid| state.secrets.get(&format!("{hid}:{suffix}")))
    };
    let password = clean(input.password.clone()).or_else(|| stored("password"));
    let private_key = input
        .private_key
        .clone()
        .filter(|k| !k.trim().is_empty())
        .or_else(|| stored("private_key"));
    let passphrase = input
        .passphrase
        .clone()
        .filter(|p| !p.is_empty())
        .or_else(|| stored("passphrase"));

    if auth_type == "password" && password.is_none() {
        return Err(AppError::Message("An SSH password is required".into()));
    }
    if auth_type == "key" && private_key.is_none() {
        return Err(AppError::Message("A private key is required for key authentication".into()));
    }

    let fingerprint = clean(input.host_fingerprint.clone()).or_else(|| {
        let conn = state.db.lock().ok()?;
        existing_id.as_ref().and_then(|hid| {
            conn.query_row("SELECT host_fingerprint FROM hosts WHERE id = ?1", [hid], |row| {
                row.get::<_, Option<String>>(0)
            })
            .ok()
            .flatten()
        })
    });

    Ok(HostRuntime {
        id,
        name: name.to_string(),
        kind: "ssh".into(),
        docker_host: None,
        ssh_host: Some(ssh_host),
        ssh_port: Some(input.ssh_port.unwrap_or(22)),
        ssh_user: Some(ssh_user),
        auth_type: Some(auth_type),
        fingerprint,
        password,
        private_key,
        passphrase,
    })
}

/// Cancels a running streaming operation (logs, pull, deploy or stack action).
///
/// @param {AppState} state - Shared application state.
/// @param {string} op_id - Operation id to cancel.
/// @returns {Result<void, AppError>} Error when the operation registry lock is poisoned.
#[tauri::command]
pub fn cancel_operation(state: State<'_, AppState>, op_id: String) -> Result<(), AppError> {
    let token = state
        .ops
        .lock()
        .map_err(|_| AppError::Message("Operation lock poisoned".into()))?
        .get(&op_id)
        .cloned();
    if let Some(token) = token {
        token.cancel();
    }
    Ok(())
}

/// Tests a host configuration by probing SSH (for remote hosts) and Docker.
///
/// @param {AppState} state - Shared application state.
/// @param {HostInput} input - Host form payload; stored secrets are reused when fields are blank.
/// @returns {Promise<TestResult>} Reachability, Docker version and SSH fingerprint.
#[tauri::command]
pub async fn test_host(state: State<'_, AppState>, input: HostInput) -> Result<TestResult, AppError> {
    let rt = match runtime_from_input(&state, &input) {
        Ok(rt) => rt,
        Err(e) => {
            return Ok(TestResult {
                ok: false,
                message: e.to_string(),
                version: None,
                fingerprint: None,
            })
        }
    };
    let fingerprint = match transport::ssh_fingerprint(&rt).await {
        Ok(fp) => fp,
        Err(e) => {
            return Ok(TestResult {
                ok: false,
                message: e.to_string(),
                version: None,
                fingerprint: None,
            })
        }
    };
    match transport::docker(&rt, &args(&["version", "--format", "{{.Server.Version}}"]), None).await {
        Ok(version) => Ok(TestResult {
            ok: true,
            message: format!("Connected — Docker {version}"),
            version: Some(version),
            fingerprint,
        }),
        Err(e) => Ok(TestResult {
            ok: false,
            message: e.to_string(),
            version: None,
            fingerprint,
        }),
    }
}

/// Lists all configured hosts.
///
/// @param {AppState} state - Shared application state.
/// @returns {Host[]} Hosts without secrets.
#[tauri::command]
pub fn list_hosts(state: State<'_, AppState>) -> Result<Vec<Host>, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::list_hosts(&conn, &state.secrets)
}

/// Creates or updates a host and stores its SSH credentials in the vault.
///
/// @param {AppState} state - Shared application state.
/// @param {HostInput} input - Host payload.
/// @returns {Host} Saved host record.
#[tauri::command]
pub fn save_host(state: State<'_, AppState>, input: HostInput) -> Result<Host, AppError> {
    runtime_from_input(&state, &input)?;
    let id = input.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    let now = db::now_iso();
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let existing_fp: Option<String> = conn
        .query_row("SELECT host_fingerprint FROM hosts WHERE id = ?1", [&id], |row| row.get(0))
        .ok()
        .flatten();

    if input.id.is_some() {
        conn.execute(
            "UPDATE hosts SET name = ?1, kind = ?2, docker_host = ?3, ssh_host = ?4, ssh_port = ?5, ssh_user = ?6, auth_type = ?7, host_fingerprint = ?8, updated_at = ?9 WHERE id = ?10",
            rusqlite::params![
                input.name.trim(),
                input.kind,
                clean(input.docker_host.clone()),
                clean(input.ssh_host.clone()),
                if input.kind == "ssh" { Some(input.ssh_port.unwrap_or(22)) } else { None },
                clean(input.ssh_user.clone()),
                clean(input.auth_type.clone()),
                clean(input.host_fingerprint.clone()).or(existing_fp),
                now,
                id,
            ],
        )?;
    } else {
        conn.execute(
            "INSERT INTO hosts (id, name, kind, docker_host, ssh_host, ssh_port, ssh_user, auth_type, host_fingerprint, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            rusqlite::params![
                id,
                input.name.trim(),
                input.kind,
                clean(input.docker_host.clone()),
                clean(input.ssh_host.clone()),
                if input.kind == "ssh" { Some(input.ssh_port.unwrap_or(22)) } else { None },
                clean(input.ssh_user.clone()),
                clean(input.auth_type.clone()),
                clean(input.host_fingerprint.clone()),
                now,
                now,
            ],
        )?;
    }

    drop(conn);

    if input.kind == "ssh" {
        let auth_type = clean(input.auth_type.clone()).unwrap_or_else(|| "password".into());
        if auth_type == "password" {
            if let Some(pw) = clean(input.password.clone()) {
                state.secrets.set(&format!("{id}:password"), &pw)?;
            }
            state.secrets.delete(&format!("{id}:private_key"))?;
            state.secrets.delete(&format!("{id}:passphrase"))?;
        } else {
            if let Some(key) = input.private_key.clone().filter(|k| !k.trim().is_empty()) {
                state.secrets.set(&format!("{id}:private_key"), &key)?;
                state
                    .secrets
                    .set(&format!("{id}:passphrase"), input.passphrase.as_deref().unwrap_or(""))?;
            } else if let Some(pass) = input.passphrase.clone().filter(|p| !p.is_empty()) {
                state.secrets.set(&format!("{id}:passphrase"), &pass)?;
            }
            state.secrets.delete(&format!("{id}:password"))?;
        }
    } else {
        state.secrets.delete_prefix(&format!("{id}:"))?;
    }

    // Drop any cached SSH session so updated credentials or endpoints take effect.
    transport::invalidate_host(&id);

    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_host(&conn, &state.secrets, &id)
}

/// Deletes a host together with its projects, deployments, stacks and stored secrets.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {void}
#[tauri::command]
pub fn delete_host(state: State<'_, AppState>, host_id: String) -> Result<(), AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    conn.execute(
        "DELETE FROM deployments WHERE project_id IN (SELECT id FROM projects WHERE host_id = ?1)",
        [&host_id],
    )?;
    conn.execute(
        "DELETE FROM env_files WHERE project_id IN (SELECT id FROM projects WHERE host_id = ?1)",
        [&host_id],
    )?;
    conn.execute("DELETE FROM projects WHERE host_id = ?1", [&host_id])?;
    conn.execute("DELETE FROM stacks WHERE host_id = ?1", [&host_id])?;
    conn.execute("DELETE FROM hosts WHERE id = ?1", [&host_id])?;
    drop(conn);
    state.secrets.delete_prefix(&format!("{host_id}:"))?;
    transport::invalidate_host(&host_id);
    Ok(())
}

/// Fetches Docker daemon info and builds a host availability summary.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {Promise<HostSummary>} Online state, version or error text.
pub(crate) async fn fetch_summary(rt: &HostRuntime) -> HostSummary {
    match transport::docker(rt, &args(&["info", "--format", "{{json .}}"]), None).await {
        Ok(out) => {
            let info: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
            HostSummary {
                online: true,
                version: info.get("ServerVersion").and_then(|v| v.as_str()).map(String::from),
                error: None,
            }
        }
        Err(e) => HostSummary { online: false, version: None, error: Some(e.to_string()) },
    }
}

/// Returns live availability information for one host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<HostSummary>} Online state and Docker version.
#[tauri::command]
pub async fn get_host_summary(state: State<'_, AppState>, host_id: String) -> Result<HostSummary, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    Ok(fetch_summary(&rt).await)
}

/// Aggregates container, image, volume, network, stack and disk statistics for a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<HostStats>} Counts and raw disk/info objects.
#[tauri::command]
pub async fn host_stats(state: State<'_, AppState>, host_id: String) -> Result<HostStats, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let ps_args = args(&["ps", "-a", "--format", "{{json .}}"]);
    let images_args = args(&["images", "--format", "{{json .}}"]);
    let volumes_args = args(&["volume", "ls", "--format", "{{json .}}"]);
    let networks_args = args(&["network", "ls", "--format", "{{json .}}"]);
    let stacks_args = args(&["compose", "ls", "-a", "--format", "json"]);
    let df_args = args(&["system", "df", "--format", "json"]);
    let info_args = args(&["info", "--format", "{{json .}}"]);
    let (containers, images, volumes, networks, stacks, disk, info) = tokio::join!(
        transport::docker(&rt, &ps_args, None),
        transport::docker(&rt, &images_args, None),
        transport::docker(&rt, &volumes_args, None),
        transport::docker(&rt, &networks_args, None),
        transport::docker(&rt, &stacks_args, None),
        transport::docker(&rt, &df_args, None),
        transport::docker(&rt, &info_args, None),
    );
    let containers = containers?;
    let rows = transport::parse_json_lines(&containers);
    let mut running = 0u64;
    let mut paused = 0u64;
    let mut stopped = 0u64;
    for row in &rows {
        match row.get("State").and_then(|v| v.as_str()).unwrap_or("") {
            "running" => running += 1,
            "paused" => paused += 1,
            _ => stopped += 1,
        }
    }
    let image_rows = transport::parse_json_lines(&images.unwrap_or_default());
    let volume_rows = transport::parse_json_lines(&volumes.unwrap_or_default());
    let network_rows = transport::parse_json_lines(&networks.unwrap_or_default());
    let stack_rows = transport::parse_json_rows(&stacks.unwrap_or_default());
    let disk_rows = transport::parse_json_rows(&disk.unwrap_or_default());
    let info_value: Value = serde_json::from_str(&info.unwrap_or_default()).unwrap_or(Value::Null);
    Ok(HostStats {
        containers_total: rows.len() as u64,
        running,
        paused,
        stopped,
        images: image_rows.len() as u64,
        volumes: volume_rows.len() as u64,
        networks: network_rows.len() as u64,
        stacks: stack_rows.len() as u64,
        disk: Value::Array(disk_rows),
        info: info_value,
    })
}

/// Lists all containers on a host as raw Docker CLI JSON rows.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<Value[]>} Container rows.
#[tauri::command]
pub async fn list_containers(state: State<'_, AppState>, host_id: String) -> Result<Vec<Value>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(&rt, &args(&["ps", "-a", "--no-trunc", "--format", "{{json .}}"]), None).await?;
    Ok(transport::parse_json_lines(&out))
}

/// Lists live resource usage statistics for containers on a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<Value[]>} `docker stats` rows.
#[tauri::command]
pub async fn list_container_stats(state: State<'_, AppState>, host_id: String) -> Result<Vec<Value>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(&rt, &args(&["stats", "--no-stream", "--format", "{{json .}}"]), None).await?;
    Ok(transport::parse_json_lines(&out))
}

/// Applies a lifecycle action to a container.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} container_id - Container id or name.
/// @param {string} action - `start`, `stop`, `restart`, `pause`, `unpause`, `kill` or `remove`.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn container_action(
    state: State<'_, AppState>,
    host_id: String,
    container_id: String,
    action: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let cli_args = match action.as_str() {
        "start" => args(&["start", &container_id]),
        "stop" => args(&["stop", &container_id]),
        "restart" => args(&["restart", &container_id]),
        "pause" => args(&["pause", &container_id]),
        "unpause" => args(&["unpause", &container_id]),
        "kill" => args(&["kill", &container_id]),
        "remove" => args(&["rm", "-f", &container_id]),
        other => return Err(AppError::Message(format!("Unsupported container action: {other}"))),
    };
    transport::docker(&rt, &cli_args, None).await
}

/// Returns the full `docker inspect` object for a container.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} container_id - Container id or name.
/// @returns {Promise<Value>} First inspect object.
#[tauri::command]
pub async fn inspect_container(
    state: State<'_, AppState>,
    host_id: String,
    container_id: String,
) -> Result<Value, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(&rt, &args(&["inspect", &container_id]), None).await?;
    let value: Value = serde_json::from_str(&out)?;
    Ok(value.as_array().and_then(|arr| arr.first()).cloned().unwrap_or(value))
}

/// Follows a container's logs, streaming chunks to the frontend until cancelled or ended.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} container_id - Container id or name.
/// @param {Option<u32>} tail - Number of historical lines to include.
/// @param {string} op_id - Operation id used for cancellation.
/// @param {Channel} on_chunk - Stream receiving log chunks.
/// @returns {Promise<void>} Resolves when the stream ends or is cancelled.
#[tauri::command]
pub async fn stream_container_logs(
    state: State<'_, AppState>,
    host_id: String,
    container_id: String,
    tail: Option<u32>,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<(), AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let token = register_op(&state, &op_id);
    let log_args = args(&[
        "logs",
        "-f",
        "--tail",
        &tail.unwrap_or(200).to_string(),
        "--timestamps",
        &container_id,
    ]);
    let result = transport::exec(&rt, &log_args, None, Some(&on_chunk), &token).await;
    finish_op(&state, &op_id);
    result.map(|_| ())
}

/// Executes a shell command inside a running container and streams its output.
///
/// Runs `docker exec <container> <shell> -c <command>` without allocating a TTY
/// so stdout and stderr arrive as separate chunks. The operation can be
/// cancelled through `cancel_operation` using the supplied operation id.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} container_id - Container id or name.
/// @param {string} command - Shell command line to run inside the container.
/// @param {Option<string>} shell - Shell executable (`sh`, `bash`, `ash` or `zsh`); defaults to `sh`.
/// @param {string} op_id - Operation id used for cancellation.
/// @param {Channel} on_chunk - Stream receiving output chunks.
/// @returns {Promise<ExecOutcome>} Exit code, captured output and cancellation flag.
/// @throws {AppError} When the container, command or shell is invalid.
#[tauri::command]
pub async fn exec_container(
    state: State<'_, AppState>,
    host_id: String,
    container_id: String,
    command: String,
    shell: Option<String>,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<ExecOutcome, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let container = container_id.trim();
    if container.is_empty() {
        return Err(AppError::Message("Container id is required".into()));
    }
    let cmd = command.trim();
    if cmd.is_empty() {
        return Err(AppError::Message("Command is required".into()));
    }
    let chosen = shell
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "sh".to_string());
    if !["sh", "bash", "ash", "dash", "zsh"].contains(&chosen.as_str()) {
        return Err(AppError::Message(format!("Unsupported exec shell: {chosen}")));
    }
    let token = register_op(&state, &op_id);
    let cli_args = args(&["exec", container, chosen.as_str(), "-c", cmd]);
    let result = transport::exec(&rt, &cli_args, None, Some(&on_chunk), &token).await;
    let cancelled = token.is_cancelled();
    finish_op(&state, &op_id);
    let res = result?;
    Ok(ExecOutcome {
        exit_code: res.exit_code,
        stdout: res.stdout,
        stderr: res.stderr,
        cancelled,
    })
}

/// Starts a new detached container from the run form payload.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {RunContainerInput} input - Container configuration.
/// @returns {Promise<string>} New container id.
#[tauri::command]
pub async fn run_container(
    state: State<'_, AppState>,
    host_id: String,
    input: RunContainerInput,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let image = input.image.trim();
    if image.is_empty() {
        return Err(AppError::Message("Image is required".into()));
    }
    let mut cli = args(&["run", "-d"]);
    if let Some(name) = clean(input.name.clone()) {
        cli.push("--name".into());
        cli.push(name);
    }
    for port in input.ports.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        cli.push("-p".into());
        cli.push(port.to_string());
    }
    for env in input.env.iter().map(|e| e.trim()).filter(|e| !e.is_empty()) {
        cli.push("-e".into());
        cli.push(env.to_string());
    }
    for volume in input.volumes.iter().map(|v| v.trim()).filter(|v| !v.is_empty()) {
        cli.push("-v".into());
        cli.push(volume.to_string());
    }
    if let Some(policy) = clean(input.restart_policy.clone()) {
        cli.push("--restart".into());
        cli.push(policy);
    }
    if let Some(network) = clean(input.network.clone()) {
        cli.push("--network".into());
        cli.push(network);
    }
    cli.push(image.to_string());
    if let Some(command) = clean(input.command.clone()) {
        for part in command.split_whitespace() {
            cli.push(part.to_string());
        }
    }
    transport::docker(&rt, &cli, None).await
}

/// Lists local images on a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<Value[]>} Image rows.
#[tauri::command]
pub async fn list_images(state: State<'_, AppState>, host_id: String) -> Result<Vec<Value>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(
        &rt,
        &args(&["images", "--no-trunc", "--format", "{{json .}}"]),
        None,
    )
    .await?;
    Ok(transport::parse_json_lines(&out))
}

/// Imports one or more images from a local `.tar` archive into a host.
///
/// Local hosts run `docker load -i` directly on the chosen file. Remote hosts
/// upload the archive to a temporary path over SFTP, load it there and always
/// clean up the temporary file afterwards.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} path - Local image archive path chosen by the user.
/// @returns {Promise<string>} Docker load output naming the imported images.
/// @throws {AppError} When the archive is missing, upload fails or Docker rejects it.
#[tauri::command]
pub async fn import_image(
    state: State<'_, AppState>,
    host_id: String,
    path: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let local = transport::expand_local_path(path.trim());
    if path.trim().is_empty() {
        return Err(AppError::Message("An image archive file is required".into()));
    }
    if !local.is_file() {
        return Err(AppError::Message(format!(
            "Archive file not found: {}",
            local.display()
        )));
    }
    let local_string = local.to_string_lossy().into_owned();
    if rt.kind == "local" {
        return transport::docker(&rt, &args(&["load", "-i", &local_string]), None).await;
    }
    let remote = temp_archive_path("import");
    if let Err(e) = transport::upload_file(&rt, &local_string, &remote).await {
        let _ = transport::remove_file(&rt, &remote).await;
        return Err(e);
    }
    let result = transport::docker(&rt, &args(&["load", "-i", &remote]), None).await;
    let _ = transport::remove_file(&rt, &remote).await;
    result
}

/// Exports a local host image to a `.tar` archive on the local machine.
///
/// Local hosts run `docker save -o` directly into the chosen destination.
/// Remote hosts save into a temporary file on the remote machine, download it
/// over SFTP to the local destination and delete the temporary file.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} image - Image reference or id to save.
/// @param {string} path - Local destination path chosen by the user.
/// @returns {Promise<string>} Summary naming the exported reference, file and size.
/// @throws {AppError} When the image or destination is invalid, or transfer fails.
#[tauri::command]
pub async fn export_image(
    state: State<'_, AppState>,
    host_id: String,
    image: String,
    path: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let reference = image.trim();
    if reference.is_empty() {
        return Err(AppError::Message("An image reference is required".into()));
    }
    let destination = transport::expand_local_path(path.trim());
    if path.trim().is_empty() {
        return Err(AppError::Message("A destination file is required".into()));
    }
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| AppError::Message(format!("Could not create destination folder: {e}")))?;
        }
    }
    let destination_string = destination.to_string_lossy().into_owned();
    if rt.kind == "local" {
        transport::docker(
            &rt,
            &args(&["save", "-o", &destination_string, reference]),
            None,
        )
        .await?;
    } else {
        let remote = temp_archive_path("export");
        if let Err(e) = transport::docker(
            &rt,
            &args(&["save", "-o", &remote, reference]),
            None,
        )
        .await
        {
            let _ = transport::remove_file(&rt, &remote).await;
            return Err(e);
        }
        let download = transport::download_file(&rt, &remote, &destination_string).await;
        let _ = transport::remove_file(&rt, &remote).await;
        download?;
    }
    let size = tokio::fs::metadata(&destination)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    Ok(format!(
        "Exported {reference} to {} ({:.1} MB)",
        destination.display(),
        size as f64 / (1024.0 * 1024.0)
    ))
}

/// Adds a new tag pointing at an image.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} source - Image id or existing reference to tag.
/// @param {string} tag - New tag reference such as `repo/name:tag`.
/// @returns {Promise<string>} Docker CLI output.
/// @throws {AppError} When source or tag is blank or Docker rejects the tag.
#[tauri::command]
pub async fn tag_image(
    state: State<'_, AppState>,
    host_id: String,
    source: String,
    tag: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let source = source.trim();
    let tag = tag.trim();
    if source.is_empty() {
        return Err(AppError::Message("An image id or reference is required".into()));
    }
    if tag.is_empty() {
        return Err(AppError::Message("A tag reference is required".into()));
    }
    transport::docker(&rt, &args(&["tag", source, tag]), None).await
}

/// Renames an existing image tag, keeping the image layers intact.
///
/// Applies the new tag first and then untags the old reference. If untagging
/// fails the new tag remains and the error explains that partial result.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} old_tag - Existing tag reference to replace.
/// @param {string} new_tag - Replacement tag reference.
/// @returns {Promise<string>} Summary of the retag operation.
/// @throws {AppError} When either tag is blank or Docker rejects the operation.
#[tauri::command]
pub async fn retag_image(
    state: State<'_, AppState>,
    host_id: String,
    old_tag: String,
    new_tag: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let old_tag = old_tag.trim();
    let new_tag = new_tag.trim();
    if old_tag.is_empty() || new_tag.is_empty() {
        return Err(AppError::Message("Both the current and new tag are required".into()));
    }
    if old_tag == new_tag {
        return Ok(format!("Tag {old_tag} is unchanged"));
    }
    transport::docker(&rt, &args(&["tag", old_tag, new_tag]), None).await?;
    match transport::docker(&rt, &args(&["rmi", old_tag]), None).await {
        Ok(_) => Ok(format!("Retagged {old_tag} -> {new_tag}")),
        Err(e) => Err(AppError::Message(format!(
            "New tag {new_tag} was applied, but removing the old tag {old_tag} failed: {e}"
        ))),
    }
}

/// Removes one tag from an image.
///
/// Untags the reference without affecting other tags. If it was the image's
/// only tag, Docker also removes the image layers from the host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} tag - Tag reference to remove.
/// @returns {Promise<string>} Docker CLI output.
/// @throws {AppError} When the tag is blank or Docker rejects the removal.
#[tauri::command]
pub async fn untag_image(
    state: State<'_, AppState>,
    host_id: String,
    tag: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let tag = tag.trim();
    if tag.is_empty() {
        return Err(AppError::Message("A tag reference is required".into()));
    }
    transport::docker(&rt, &args(&["rmi", tag]), None).await
}

/// Reads an image's full id and tag list from the source host.
///
/// @private
/// @param {HostRuntime} rt - Source host runtime configuration.
/// @param {string} reference - Image id or tag reference on the source host.
/// @returns {Promise<[string, string[]]>} Canonical image id and non-placeholder tags.
/// @throws {AppError} When Docker cannot inspect the image or returns malformed data.
async fn source_image_meta(rt: &HostRuntime, reference: &str) -> Result<(String, Vec<String>), AppError> {
    let out = transport::docker(
        rt,
        &args(&[
            "image",
            "inspect",
            "--format",
            "{{.Id}}|{{json .RepoTags}}",
            reference,
        ]),
        None,
    )
    .await?;
    let (id_part, tags_part) = out
        .split_once('|')
        .ok_or_else(|| AppError::Message("Docker returned unexpected image metadata".into()))?;
    let id = id_part.trim().to_string();
    if id.is_empty() {
        return Err(AppError::Message(format!(
            "Docker did not report an id for image {reference}"
        )));
    }
    let mut tags: Vec<String> = Vec::new();
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(tags_part.trim()) {
        for item in items {
            if let Some(tag) = item.as_str() {
                let tag = tag.trim();
                if !tag.is_empty() && tag != "<none>:<none>" && !tags.iter().any(|t| t == tag) {
                    tags.push(tag.to_string());
                }
            }
        }
    }
    Ok((id, tags))
}

/// Checks whether an image id or any of its tags already exist on a host.
///
/// @private
/// @param {HostRuntime} rt - Destination host runtime configuration.
/// @param {string} image_id - Canonical source image id.
/// @param {string[]} tags - Source tag references.
/// @returns {Promise<Option<string>>} Description of the existing image or tag.
/// @throws {AppError} When Docker cannot list destination images.
async fn destination_image_match(
    rt: &HostRuntime,
    image_id: &str,
    tags: &[String],
) -> Result<Option<String>, AppError> {
    let out = transport::docker(
        rt,
        &args(&["images", "--no-trunc", "--format", "{{json .}}"]),
        None,
    )
    .await?;
    let target_id = normalize_image_id(image_id);
    for row in transport::parse_json_lines(&out) {
        let row_id = row
            .get("ID")
            .or_else(|| row.get("Id"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if !row_id.is_empty() && normalize_image_id(row_id) == target_id {
            return Ok(Some(format!("image id {target_id}")));
        }
        let repo = row.get("Repository").and_then(Value::as_str).unwrap_or("");
        let tag = row.get("Tag").and_then(Value::as_str).unwrap_or("");
        if !repo.is_empty() && repo != "<none>" && !tag.is_empty() && tag != "<none>" {
            let reference = format!("{repo}:{tag}");
            if tags.iter().any(|existing| existing == &reference) {
                return Ok(Some(format!("tag {reference}")));
            }
        }
    }
    Ok(None)
}

/// Clones an image from one host to another, skipping when it already exists.
///
/// Resolves the canonical image id and all tags on the source host, checks the
/// destination for the same id or any tag and returns a skipped result without
/// transferring when found. Otherwise exports the image to a temporary local
/// archive and loads it into the destination using local Docker or SSH/SFTP
/// transfers, cleaning up temporary archives on every path.
///
/// @param {AppState} state - Shared application state.
/// @param {string} source_host_id - Host id that owns the source image.
/// @param {string} target_host_id - Destination host id to clone into.
/// @param {string} image - Image id or tag reference on the source host.
/// @returns {Promise<CloneImageResult>} Structured cloned or skipped result.
/// @throws {AppError} When hosts are invalid, identical, offline or a transfer fails.
#[tauri::command]
pub async fn clone_image(
    state: State<'_, AppState>,
    source_host_id: String,
    target_host_id: String,
    image: String,
) -> Result<CloneImageResult, AppError> {
    let reference = image.trim();
    if reference.is_empty() {
        return Err(AppError::Message("An image reference is required".into()));
    }
    if source_host_id == target_host_id {
        return Err(AppError::Message("Source and destination hosts must be different".into()));
    }
    let source_rt = runtime_for(&state, &source_host_id)?;
    let target_rt = runtime_for(&state, &target_host_id)?;
    let (image_id, tags) = source_image_meta(&source_rt, reference).await?;
    let label = tags.first().cloned().unwrap_or_else(|| reference.to_string());

    if let Some(hit) = destination_image_match(&target_rt, &image_id, &tags).await? {
        return Ok(CloneImageResult {
            skipped: true,
            message: format!("Skipped: {label} already exists on {} ({hit})", target_rt.name),
            image_id,
            tags,
        });
    }

    let save_targets: Vec<String> = if tags.is_empty() {
        vec![reference.to_string()]
    } else {
        tags.clone()
    };
    let local_tmp = local_temp_archive_path("clone");
    let local_tmp_string = local_tmp.to_string_lossy().into_owned();

    let outcome: Result<CloneImageResult, AppError> = async {
        if source_rt.kind == "local" {
            let mut cli = args(&["save", "-o", &local_tmp_string]);
            cli.extend(save_targets.iter().cloned());
            transport::docker(&source_rt, &cli, None).await?;
        } else {
            let remote_tmp = temp_archive_path("clone-src");
            let mut cli = args(&["save", "-o", &remote_tmp]);
            cli.extend(save_targets.iter().cloned());
            let transfer = async {
                transport::docker(&source_rt, &cli, None).await?;
                transport::download_file(&source_rt, &remote_tmp, &local_tmp_string).await
            }
            .await;
            let _ = transport::remove_file(&source_rt, &remote_tmp).await;
            transfer?;
        }

        if target_rt.kind == "local" {
            transport::docker(&target_rt, &args(&["load", "-i", &local_tmp_string]), None).await?;
        } else {
            let remote_tmp = temp_archive_path("clone-dst");
            let transfer = async {
                transport::upload_file(&target_rt, &local_tmp_string, &remote_tmp).await?;
                transport::docker(&target_rt, &args(&["load", "-i", &remote_tmp]), None).await
            }
            .await;
            let _ = transport::remove_file(&target_rt, &remote_tmp).await;
            transfer?;
        }

        Ok(CloneImageResult {
            skipped: false,
            message: format!("Cloned {label} from {} to {}", source_rt.name, target_rt.name),
            image_id: image_id.clone(),
            tags: tags.clone(),
        })
    }
    .await;

    let _ = tokio::fs::remove_file(&local_tmp).await;
    outcome
}

/// Pulls an image and streams Docker's progress output.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} image - Image reference to pull.
/// @param {string} op_id - Operation id used for cancellation.
/// @param {Channel} on_chunk - Stream receiving pull progress.
/// @returns {Promise<string>} Pull output on success.
#[tauri::command]
pub async fn pull_image(
    state: State<'_, AppState>,
    host_id: String,
    image: String,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let reference = image.trim();
    if reference.is_empty() {
        return Err(AppError::Message("Image reference is required".into()));
    }
    let token = register_op(&state, &op_id);
    let result = transport::exec(&rt, &args(&["pull", reference]), None, Some(&on_chunk), &token).await;
    finish_op(&state, &op_id);
    let res = result?;
    if res.exit_code == 0 {
        Ok(res.stdout)
    } else {
        let detail = if res.stderr.trim().is_empty() { res.stdout.trim() } else { res.stderr.trim() };
        Err(AppError::Message(format!(
            "Pull failed: {}",
            detail.chars().rev().take(600).collect::<String>().chars().rev().collect::<String>()
        )))
    }
}

/// Removes (and optionally force-removes) an image.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} image_id - Image id or reference.
/// @param {Option<bool>} force - Force removal even when in use.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn image_action(
    state: State<'_, AppState>,
    host_id: String,
    image_id: String,
    action: String,
    force: Option<bool>,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    match action.as_str() {
        "remove" => {
            let mut cli = vec!["rmi".to_string()];
            if force.unwrap_or(false) {
                cli.push("-f".into());
            }
            cli.push(image_id);
            transport::docker(&rt, &cli, None).await
        }
        "inspect" => transport::docker(&rt, &args(&["image", "inspect", &image_id]), None).await,
        other => Err(AppError::Message(format!("Unsupported image action: {other}"))),
    }
}

/// Runs a Docker prune command for the given resource kind.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} kind - `containers`, `images`, `volumes`, `networks`, `builder` or `all`.
/// @returns {Promise<string>} Prune report output.
#[tauri::command]
pub async fn prune_system(
    state: State<'_, AppState>,
    host_id: String,
    kind: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let cli: Vec<String> = match kind.as_str() {
        "containers" => args(&["container", "prune", "-f"]),
        "images" => args(&["image", "prune", "-a", "-f"]),
        "volumes" => args(&["volume", "prune", "-f"]),
        "networks" => args(&["network", "prune", "-f"]),
        "builder" => args(&["builder", "prune", "-f"]),
        "all" => args(&["system", "prune", "-a", "--volumes", "-f"]),
        other => return Err(AppError::Message(format!("Unsupported prune kind: {other}"))),
    };
    transport::docker(&rt, &cli, None).await
}

/// Lists volumes on a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<Value[]>} Volume rows.
#[tauri::command]
pub async fn list_volumes(state: State<'_, AppState>, host_id: String) -> Result<Vec<Value>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(&rt, &args(&["volume", "ls", "--format", "{{json .}}"]), None).await?;
    Ok(transport::parse_json_lines(&out))
}

/// Creates a named Docker volume.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} name - Volume name.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn create_volume(state: State<'_, AppState>, host_id: String, name: String) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let volume = name.trim();
    if volume.is_empty() {
        return Err(AppError::Message("Volume name is required".into()));
    }
    transport::docker(&rt, &args(&["volume", "create", volume]), None).await
}

/// Removes a Docker volume.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} name - Volume name.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn remove_volume(state: State<'_, AppState>, host_id: String, name: String) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    transport::docker(&rt, &args(&["volume", "rm", "-f", &name]), None).await
}

/// Lists Docker networks on a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<Value[]>} Network rows.
#[tauri::command]
pub async fn list_networks(state: State<'_, AppState>, host_id: String) -> Result<Vec<Value>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let out = transport::docker(&rt, &args(&["network", "ls", "--format", "{{json .}}"]), None).await?;
    Ok(transport::parse_json_lines(&out))
}

/// Creates a Docker network.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} name - Network name.
/// @param {Option<string>} driver - Optional network driver.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn create_network(
    state: State<'_, AppState>,
    host_id: String,
    name: String,
    driver: Option<String>,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let network = name.trim();
    if network.is_empty() {
        return Err(AppError::Message("Network name is required".into()));
    }
    let mut cli = args(&["network", "create"]);
    if let Some(drv) = clean(driver) {
        cli.push("--driver".into());
        cli.push(drv);
    }
    cli.push(network.to_string());
    transport::docker(&rt, &cli, None).await
}

/// Removes a Docker network.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} network_id - Network id or name.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn remove_network(
    state: State<'_, AppState>,
    host_id: String,
    network_id: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    transport::docker(&rt, &args(&["network", "rm", &network_id]), None).await
}

/// Returns the full `docker network inspect` object for a network.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} network_id - Network id or name.
/// @returns {Promise<Value>} First inspect object, including attached containers.
#[tauri::command]
pub async fn inspect_network(
    state: State<'_, AppState>,
    host_id: String,
    network_id: String,
) -> Result<Value, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let network = require_id(&network_id, "Network")?;
    let out = transport::docker(&rt, &args(&["network", "inspect", &network]), None).await?;
    let value: Value = serde_json::from_str(&out)?;
    Ok(value.as_array().and_then(|arr| arr.first()).cloned().unwrap_or(value))
}

/// Connects a container to a Docker network.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} network - Network id or name.
/// @param {string} container_id - Container id or name.
/// @param {Option<string[]>} aliases - Optional DNS aliases on user-defined networks.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn connect_network(
    state: State<'_, AppState>,
    host_id: String,
    network: String,
    container_id: String,
    aliases: Option<Vec<String>>,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let network = require_id(&network, "Network")?;
    let container = require_id(&container_id, "Container")?;
    let aliases = clean_aliases(aliases)?;
    let mut cli = args(&["network", "connect"]);
    for alias in aliases {
        cli.push("--alias".into());
        cli.push(alias);
    }
    cli.push(network);
    cli.push(container);
    transport::docker(&rt, &cli, None).await
}

/// Disconnects a container from a Docker network.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} network - Network id or name.
/// @param {string} container_id - Container id or name.
/// @param {Option<bool>} force - When true, passes `--force` to Docker.
/// @returns {Promise<string>} Docker CLI output.
#[tauri::command]
pub async fn disconnect_network(
    state: State<'_, AppState>,
    host_id: String,
    network: String,
    container_id: String,
    force: Option<bool>,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let network = require_id(&network, "Network")?;
    let container = require_id(&container_id, "Container")?;
    let mut cli = args(&["network", "disconnect"]);
    if force.unwrap_or(false) {
        cli.push("--force".into());
    }
    cli.push(network);
    cli.push(container);
    transport::docker(&rt, &cli, None).await
}

/// Reads a text file from a host, used to import existing compose stacks.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} path - File path on the target host.
/// @returns {Promise<string>} File contents.
#[tauri::command]
pub async fn read_host_file(
    state: State<'_, AppState>,
    host_id: String,
    path: String,
) -> Result<String, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    transport::read_file(&rt, &path).await
}
