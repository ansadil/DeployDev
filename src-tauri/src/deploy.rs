//! Project deployment engine and managed compose stacks.
//!
//! Owns project/env/stack CRUD plus the compose execution pipeline: syncing the
//! compose file and selected env files to the target host, running compose
//! actions with streamed logs, recording deployment history and cancelling
//! in-flight operations. Supports full-project deploys and per-service actions.
//!
//! @module deploy
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2027-01-01T10:21:19Z
//!
//! @changelog
//!   - 2027-01-01T10:21:19Z | by AI Agent | Normalized the dark and light theme key when saving application settings
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T20:52:00Z | by Eng.Adel Agent | Added optional sync flag to get_project_status and only pass --env-file for stacks with env content
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added project/env/stack CRUD, streaming compose deploy runner, service controls, status and logs commands

use crate::db;
use crate::error::AppError;
use crate::models::*;
use crate::transport::{self, HostRuntime};
use crate::{finish_op, register_op, runtime_for, AppState};
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::collections::HashSet;
use tauri::ipc::Channel;
use tauri::State;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Maximum characters retained in a stored deployment log.
const MAX_LOG_CHARS: usize = 400_000;

/// Builds an owned argument vector from string slices.
///
/// @private
/// @param {string[]} items - Argument literals.
/// @returns {string[]} Owned argument list.
fn a(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Normalizes free text into a compose-safe slug.
///
/// @private
/// @param {string} name - Raw display name.
/// @returns {string} Lowercase slug containing only letters, digits and hyphens.
fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "project".to_string()
    } else {
        trimmed
    }
}

/// Validates a plain file name (no path separators or traversal segments).
///
/// @private
/// @param {string} name - Candidate file name.
/// @param {string} label - Human readable label used in error messages.
/// @returns {Result<string, AppError>} Trimmed file name.
fn validate_filename(name: &str, label: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Message(format!("{label} is required")));
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err(AppError::Message(format!("{label} is not a valid file name")));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(AppError::Message(format!("{label} must not contain path separators")));
    }
    Ok(trimmed.to_string())
}

/// Validates a compose project name (`-p` value).
///
/// @private
/// @param {string} name - Candidate project name.
/// @returns {Result<string, AppError>} Validated project name.
fn validate_project_name(name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return Err(AppError::Message("Stack project name is required".into()));
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(AppError::Message(
            "Stack project name must start with a lowercase letter or digit".into(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(AppError::Message(
            "Stack project name may only contain lowercase letters, digits, '-' and '_'".into(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Joins a host directory and a file name with forward slashes.
///
/// @private
/// @param {string} dir - Base directory.
/// @param {string} name - File name.
/// @returns {string} Joined path.
fn join_path(dir: &str, name: &str) -> String {
    format!("{}/{}", dir.trim().trim_end_matches('/'), name.trim_start_matches('/'))
}

/// Returns the default compose template offered for brand new projects.
///
/// @private
/// @returns {string} Starter compose YAML.
fn default_compose_yaml() -> String {
    "services:\n  app:\n    image: nginx:alpine\n    ports:\n      - \"8080:80\"\n".to_string()
}

/// Keeps only the last `max` characters of a string.
///
/// @private
/// @param {string} text - Source text.
/// @param {number} max - Maximum characters to keep.
/// @returns {string} Tail of the text.
fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        text.to_string()
    } else {
        text.chars().skip(count - max).collect()
    }
}

/// Appends text to a deployment log and caps its total length.
///
/// @private
/// @param {string} log - Mutable log accumulator.
/// @param {string} text - Text to append.
/// @returns {void}
fn append_log(log: &mut String, text: &str) {
    log.push_str(text);
    if log.chars().count() > MAX_LOG_CHARS {
        *log = tail(log, MAX_LOG_CHARS);
    }
}

/// Sends a log chunk over a Tauri channel, ignoring closed channels.
///
/// @private
/// @param {Channel} channel - Target channel.
/// @param {string} stream - Stream label (`system`, `stdout`, `stderr`, `done`).
/// @param {string} data - Chunk payload.
/// @returns {void}
fn send(channel: &Channel<LogChunk>, stream: &str, data: impl Into<String>) {
    let _ = channel.send(LogChunk { stream: stream.to_string(), data: data.into() });
}

/// Resolves the list of env file ids for an operation.
///
/// @private
/// @param {Project} project - Hydrated project.
/// @param {Option<string[]>} explicit - Ids supplied by the frontend, or `None` to use the project selection.
/// @returns {string[]} Valid env file ids.
fn effective_env_ids(project: &Project, explicit: Option<Vec<String>>) -> Vec<String> {
    let valid: HashSet<&str> = project.env_files.iter().map(|f| f.id.as_str()).collect();
    match explicit {
        Some(ids) => ids.into_iter().filter(|id| valid.contains(id.as_str())).collect(),
        None => project
            .selected_env_ids
            .iter()
            .filter(|id| valid.contains(id.as_str()))
            .cloned()
            .collect(),
    }
}

/// Returns env file records matching the given ids in project order.
///
/// @private
/// @param {Project} project - Hydrated project.
/// @param {string[]} ids - Selected env file ids.
/// @returns {EnvFile[]} Matching env files.
fn envs_for(project: &Project, ids: &[String]) -> Vec<EnvFile> {
    let wanted: HashSet<&str> = ids.iter().map(|s| s.as_str()).collect();
    project
        .env_files
        .iter()
        .filter(|f| wanted.contains(f.id.as_str()))
        .cloned()
        .collect()
}

/// Builds the common `docker compose` prefix for a project.
///
/// @private
/// @param {Project} project - Project providing slug and compose file name.
/// @param {EnvFile[]} envs - Env files passed with `--env-file`.
/// @returns {string[]} Compose argument prefix including the `compose` command.
fn compose_prefix(project: &Project, envs: &[EnvFile]) -> Vec<String> {
    let mut out = vec![
        "compose".to_string(),
        "-p".into(),
        project.slug.clone(),
        "-f".into(),
        project.compose_filename.clone(),
    ];
    for env in envs {
        out.push("--env-file".into());
        out.push(env.name.clone());
    }
    out
}

/// Builds the compose subcommand arguments for a project action.
///
/// @private
/// @param {string} action - Action key.
/// @param {Option<string>} service - Optional target service.
/// @param {DeployOptions} options - Optional flags for the action.
/// @returns {Result<string[], AppError>} Compose subcommand arguments.
fn compose_subcommand(
    action: &str,
    service: &Option<String>,
    options: &DeployOptions,
) -> Result<Vec<String>, AppError> {
    let svc = service.clone().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let with_svc = |mut base: Vec<String>| -> Vec<String> {
        if let Some(s) = &svc {
            base.push(s.clone());
        }
        base
    };
    match action {
        "deploy" | "deploy-service" => {
            let mut cli = vec!["up".to_string(), "-d".into()];
            if options.build {
                cli.push("--build".into());
            }
            if options.no_deps {
                cli.push("--no-deps".into());
            }
            if options.force_recreate {
                cli.push("--force-recreate".into());
            }
            if options.remove_orphans {
                cli.push("--remove-orphans".into());
            }
            if options.pull {
                cli.push("--pull".into());
                cli.push("always".into());
            }
            Ok(with_svc(cli))
        }
        "pull" => Ok(with_svc(a(&["pull"]))),
        "start" => Ok(with_svc(a(&["start"]))),
        "stop" => Ok(with_svc(a(&["stop"]))),
        "restart" => Ok(with_svc(a(&["restart"]))),
        "recreate" => {
            let mut cli = a(&["up", "-d", "--force-recreate"]);
            if svc.is_some() {
                cli.push("--no-deps".into());
            }
            Ok(with_svc(cli))
        }
        "down" => {
            let mut cli = a(&["down"]);
            if options.remove_volumes {
                cli.push("--volumes".into());
            }
            Ok(cli)
        }
        "remove-service" => {
            let s = svc.ok_or_else(|| AppError::Message("A service is required to remove it".into()))?;
            Ok(vec!["rm".into(), "-s".into(), "-f".into(), s])
        }
        "scale" => {
            let s = svc.ok_or_else(|| AppError::Message("A service is required to scale it".into()))?;
            let replicas = options
                .scale
                .ok_or_else(|| AppError::Message("A replica count is required".into()))?;
            if replicas == 0 || replicas > 100 {
                return Err(AppError::Message("Replica count must be between 1 and 100".into()));
            }
            Ok(vec![
                "up".into(),
                "-d".into(),
                "--no-deps".into(),
                "--scale".into(),
                format!("{s}={replicas}"),
                s,
            ])
        }
        other => Err(AppError::Message(format!("Unsupported compose action: {other}"))),
    }
}

/// Loads a project, its target host runtime and the env files for an operation.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<string[]>} explicit_env_ids - Env file ids from the frontend.
/// @returns {Result<[Project, HostRuntime, EnvFile[], string[]]>} Project context and effective env ids.
fn load_context(
    state: &AppState,
    project_id: &str,
    explicit_env_ids: Option<Vec<String>>,
) -> Result<(Project, HostRuntime, Vec<EnvFile>, Vec<String>), AppError> {
    let (project, rt) = {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        let project = db::get_project(&conn, project_id)?;
        let rt = db::load_host_runtime(&conn, &state.secrets, &project.host_id)?;
        (project, rt)
    };
    let ids = effective_env_ids(&project, explicit_env_ids);
    let envs = envs_for(&project, &ids);
    Ok((project, rt, envs, ids))
}

/// Persists the compose file and selected env files on the target host.
///
/// @private
/// @param {HostRuntime} rt - Target host runtime.
/// @param {Project} project - Project definition.
/// @param {EnvFile[]} envs - Env files to write.
/// @returns {Promise<void>} Resolves when files are synchronized.
async fn sync_project_files(rt: &HostRuntime, project: &Project, envs: &[EnvFile]) -> Result<(), AppError> {
    let mut files: Vec<(String, String)> = Vec::new();
    let dir = project.work_dir.trim().trim_end_matches('/');
    files.push((join_path(dir, &project.compose_filename), project.compose_yaml.clone()));
    for env in envs {
        files.push((join_path(dir, &env.name), env.content.clone()));
    }
    transport::write_files(rt, &files).await
}

/// Finalizes a deployment row with its status, log and duration.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {string} id - Deployment id.
/// @param {string} status - Final status.
/// @param {string} log - Captured log.
/// @param {Option<string>} error - Error summary.
/// @param {DateTime} started - Start instant used to compute duration.
/// @returns {Result<void, AppError>} Database result.
fn finalize_deployment(
    state: &AppState,
    id: &str,
    status: &str,
    log: &str,
    error: Option<&str>,
    started: chrono::DateTime<chrono::Utc>,
) -> Result<(), AppError> {
    let duration = chrono::Utc::now().signed_duration_since(started).num_milliseconds();
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    conn.execute(
        "UPDATE deployments SET status = ?1, log = ?2, error = ?3, finished_at = ?4, duration_ms = ?5 WHERE id = ?6",
        params![status, log, error, db::now_iso(), duration, id],
    )?;
    Ok(())
}

/// Runs a compose action for a project and records it in deployment history.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string} action - Compose action key.
/// @param {Option<string>} service - Optional service target.
/// @param {string[]} env_ids - Effective env file ids for the operation.
/// @param {DeployOptions} options - Action options.
/// @param {CancellationToken} token - Cancellation token.
/// @param {Channel} channel - Streaming channel for output.
/// @returns {Promise<Deployment>} Final deployment record.
async fn execute_project_operation(
    state: &AppState,
    project_id: &str,
    action: &str,
    service: Option<String>,
    env_ids: &[String],
    options: &DeployOptions,
    token: &CancellationToken,
    channel: &Channel<LogChunk>,
) -> Result<Deployment, AppError> {
    let (project, rt, envs, _) = load_context(state, project_id, Some(env_ids.to_vec()))?;
    let sub = compose_subcommand(action, &service, options)?;
    let prefix = compose_prefix(&project, &envs);
    let full_args: Vec<String> = prefix.iter().chain(sub.iter()).cloned().collect();
    let command_line = format!("docker {}\n", full_args.join(" "));

    let dep_id = Uuid::new_v4().to_string();
    let started = chrono::Utc::now();
    let started_at = db::now_iso();
    {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO deployments (id, project_id, service, action, status, env_file_ids, compose_yaml, log, started_at) VALUES (?1, ?2, ?3, ?4, 'running', ?5, ?6, '', ?7)",
            params![
                dep_id,
                project_id,
                service,
                action,
                serde_json::to_string(env_ids)?,
                project.compose_yaml,
                started_at
            ],
        )?;
    }

    let mut log = String::new();
    append_log(&mut log, &format!("$ {command_line}\n"));
    send(channel, "system", format!("$ {command_line}\n"));
    send(channel, "system", format!("→ syncing files to {}\n", project.work_dir));

    let mut failure: Option<String> = None;
    let mut exit_code = -1;

    match sync_project_files(&rt, &project, &envs).await {
        Ok(()) => match transport::exec(&rt, &full_args, Some(&project.work_dir), Some(channel), token).await {
            Ok(res) => {
                exit_code = res.exit_code;
                if !res.stdout.is_empty() {
                    append_log(&mut log, &res.stdout);
                    if !res.stdout.ends_with('\n') {
                        append_log(&mut log, "\n");
                    }
                }
                if !res.stderr.is_empty() {
                    append_log(&mut log, &res.stderr);
                    if !res.stderr.ends_with('\n') {
                        append_log(&mut log, "\n");
                    }
                }
            }
            Err(e) => failure = Some(e.to_string()),
        },
        Err(e) => failure = Some(e.to_string()),
    }

    let status = if token.is_cancelled() {
        "cancelled"
    } else if let Some(err) = &failure {
        append_log(&mut log, &format!("✗ {err}\n"));
        send(channel, "system", format!("\n✗ {err}\n"));
        let _ = err;
        "failed"
    } else if exit_code == 0 {
        "success"
    } else {
        "failed"
    };

    let error = if status == "failed" {
        failure.clone().or_else(|| {
            let detail = if !log.trim().is_empty() { log.trim() } else { "Compose command failed" };
            Some(tail(detail, 600))
        })
    } else if status == "cancelled" {
        Some("Cancelled by user".to_string())
    } else {
        None
    };

    finalize_deployment(state, &dep_id, status, &log, error.as_deref(), started)?;

    {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        conn.execute(
            "UPDATE projects SET selected_env_ids = ?1 WHERE id = ?2",
            params![serde_json::to_string(env_ids)?, project_id],
        )?;
    }

    let done_payload = serde_json::json!({ "status": status, "error": error, "exitCode": exit_code }).to_string();
    send(channel, "done", done_payload);

    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_deployment(&conn, &dep_id)
}

/// Deploys a whole project or a single service, streaming logs to the frontend.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<string>} service - Target service for single-service deploys.
/// @param {Option<string[]>} env_file_ids - Env file ids to apply.
/// @param {DeployOptions} options - Build/pull/rebuild flags.
/// @param {string} op_id - Operation id for cancellation.
/// @param {Channel} on_chunk - Stream receiving live output.
/// @returns {Promise<Deployment>} Completed deployment record.
#[tauri::command]
pub async fn deploy_project(
    state: State<'_, AppState>,
    project_id: String,
    service: Option<String>,
    env_file_ids: Option<Vec<String>>,
    options: DeployOptions,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<Deployment, AppError> {
    let project = {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        db::get_project(&conn, &project_id)?
    };
    let ids = effective_env_ids(&project, env_file_ids);
    let action = if service.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
        "deploy-service"
    } else {
        "deploy"
    };
    let token = register_op(&state, &op_id);
    let result = execute_project_operation(
        &state,
        &project_id,
        action,
        service,
        &ids,
        &options,
        &token,
        &on_chunk,
    )
    .await;
    finish_op(&state, &op_id);
    result
}

/// Runs any supported compose action (deploy, start, stop, restart, recreate, down, scale, remove-service, pull).
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string} action - Action key.
/// @param {Option<string>} service - Optional target service.
/// @param {Option<string[]>} env_file_ids - Env file ids to apply.
/// @param {Option<DeployOptions>} options - Action options.
/// @param {string} op_id - Operation id for cancellation.
/// @param {Channel} on_chunk - Stream receiving live output.
/// @returns {Promise<Deployment>} Completed deployment record.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn compose_action(
    state: State<'_, AppState>,
    project_id: String,
    action: String,
    service: Option<String>,
    env_file_ids: Option<Vec<String>>,
    options: Option<DeployOptions>,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<Deployment, AppError> {
    let project = {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        db::get_project(&conn, &project_id)?
    };
    let ids = effective_env_ids(&project, env_file_ids);
    let opts = options.unwrap_or_default();
    let token = register_op(&state, &op_id);
    let result = execute_project_operation(
        &state,
        &project_id,
        &action,
        service,
        &ids,
        &opts,
        &token,
        &on_chunk,
    )
    .await;
    finish_op(&state, &op_id);
    result
}

/// Returns live compose service status for a project, optionally syncing files first.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<string[]>} env_file_ids - Env file ids to apply.
/// @param {Option<bool>} sync - When true, writes the compose and env files to the host before querying status.
/// @returns {Promise<ProjectStatus>} Whether the command succeeded and raw compose ps rows.
#[tauri::command]
pub async fn get_project_status(
    state: State<'_, AppState>,
    project_id: String,
    env_file_ids: Option<Vec<String>>,
    sync: Option<bool>,
) -> Result<ProjectStatus, AppError> {
    let (project, rt, envs, _) = load_context(&state, &project_id, env_file_ids)?;
    if sync.unwrap_or(false) {
        if let Err(e) = sync_project_files(&rt, &project, &envs).await {
            return Ok(ProjectStatus { ok: false, services: Vec::new(), error: Some(e.to_string()) });
        }
    }
    let mut cli = compose_prefix(&project, &envs);
    cli.extend(a(&["ps", "-a", "--format", "json"]));
    let res = transport::exec(&rt, &cli, Some(&project.work_dir), None, &CancellationToken::new()).await?;
    if res.exit_code != 0 {
        let detail = if res.stderr.trim().is_empty() { res.stdout.trim() } else { res.stderr.trim() };
        return Ok(ProjectStatus { ok: false, services: Vec::new(), error: Some(detail.to_string()) });
    }
    Ok(ProjectStatus { ok: true, services: transport::parse_json_rows(&res.stdout), error: None })
}

/// Follows logs for one service of a project.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {string} service - Service name.
/// @param {Option<u32>} tail - Historical lines to include.
/// @param {Option<string[]>} env_file_ids - Env file ids to apply.
/// @param {string} op_id - Operation id for cancellation.
/// @param {Channel} on_chunk - Stream receiving log chunks.
/// @returns {Promise<void>} Resolves when the stream ends or is cancelled.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn service_logs(
    state: State<'_, AppState>,
    project_id: String,
    service: String,
    tail: Option<u32>,
    env_file_ids: Option<Vec<String>>,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<(), AppError> {
    let (project, rt, envs, _) = load_context(&state, &project_id, env_file_ids)?;
    let token = register_op(&state, &op_id);
    let mut cli = compose_prefix(&project, &envs);
    cli.extend(a(&[
        "logs",
        "-f",
        "--tail",
        &tail.unwrap_or(200).to_string(),
        "--timestamps",
        &service,
    ]));
    let result = transport::exec(&rt, &cli, Some(&project.work_dir), Some(&on_chunk), &token).await;
    finish_op(&state, &op_id);
    result.map(|_| ())
}

/// Lists all projects with services, env files and last deployment.
///
/// @param {AppState} state - Shared application state.
/// @returns {Project[]} Projects ordered by last update.
#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::list_projects(&conn)
}

/// Loads a single project by id.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @returns {Project} Hydrated project.
#[tauri::command]
pub fn get_project(state: State<'_, AppState>, project_id: String) -> Result<Project, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_project(&conn, &project_id)
}

/// Creates a project, its initial `.env` file and default selections.
///
/// @param {AppState} state - Shared application state.
/// @param {ProjectInput} input - Project form payload.
/// @returns {Project} Newly created project.
#[tauri::command]
pub fn create_project(state: State<'_, AppState>, input: ProjectInput) -> Result<Project, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Message("Project name is required".into()));
    }
    let host_id = input.host_id.trim();
    if host_id.is_empty() {
        return Err(AppError::Message("A target host is required".into()));
    }
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_host(&conn, &state.secrets, host_id)?;

    let base_slug = slugify(name);
    let mut slug = base_slug.clone();
    let mut counter = 2;
    loop {
        let taken: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE slug = ?1)",
            params![slug],
            |row| row.get(0),
        )?;
        if !taken {
            break;
        }
        slug = format!("{base_slug}-{counter}");
        counter += 1;
    }

    let settings = db::load_settings(&conn)?;
    let work_dir = if input.work_dir.trim().is_empty() {
        format!("{}/projects/{slug}", settings.base_dir.trim_end_matches('/'))
    } else {
        input.work_dir.trim().to_string()
    };
    let compose_filename = if input.compose_filename.trim().is_empty() {
        "docker-compose.yml".to_string()
    } else {
        validate_filename(&input.compose_filename, "Compose file name")?
    };
    let compose_yaml = if input.compose_yaml.trim().is_empty() {
        default_compose_yaml()
    } else {
        input.compose_yaml.clone()
    };
    db::validate_compose(&compose_yaml)?;

    let id = Uuid::new_v4().to_string();
    let env_id = Uuid::new_v4().to_string();
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO projects (id, name, slug, description, host_id, work_dir, compose_filename, compose_yaml, selected_env_ids, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            name,
            slug,
            input.description.trim(),
            host_id,
            work_dir,
            compose_filename,
            compose_yaml,
            serde_json::to_string(&vec![env_id.clone()])?,
            now
        ],
    )?;
    conn.execute(
        "INSERT INTO env_files (id, project_id, name, content, is_default, updated_at) VALUES (?1, ?2, '.env', ?3, 1, ?4)",
        params![env_id, id, format!("# Environment variables for {name}\n"), now],
    )?;
    db::get_project(&conn, &id)
}

/// Updates a project's settings, compose file and env file selection.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {ProjectInput} input - Updated project payload.
/// @returns {Project} Updated project.
#[tauri::command]
pub fn update_project(
    state: State<'_, AppState>,
    project_id: String,
    input: ProjectInput,
) -> Result<Project, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Message("Project name is required".into()));
    }
    let host_id = input.host_id.trim();
    if host_id.is_empty() {
        return Err(AppError::Message("A target host is required".into()));
    }
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let existing = db::get_project(&conn, &project_id)?;
    db::get_host(&conn, &state.secrets, host_id)?;
    let work_dir = if input.work_dir.trim().is_empty() {
        existing.work_dir.clone()
    } else {
        input.work_dir.trim().to_string()
    };
    let compose_filename = if input.compose_filename.trim().is_empty() {
        existing.compose_filename.clone()
    } else {
        validate_filename(&input.compose_filename, "Compose file name")?
    };
    db::validate_compose(&input.compose_yaml)?;
    let valid: HashSet<&str> = existing.env_files.iter().map(|f| f.id.as_str()).collect();
    let selected: Vec<String> = match input.selected_env_ids {
        Some(ids) => ids.into_iter().filter(|id| valid.contains(id.as_str())).collect(),
        None => existing
            .selected_env_ids
            .iter()
            .filter(|id| valid.contains(id.as_str()))
            .cloned()
            .collect(),
    };
    conn.execute(
        "UPDATE projects SET name = ?1, description = ?2, host_id = ?3, work_dir = ?4, compose_filename = ?5, compose_yaml = ?6, selected_env_ids = ?7, updated_at = ?8 WHERE id = ?9",
        params![
            name,
            input.description.trim(),
            host_id,
            work_dir,
            compose_filename,
            input.compose_yaml,
            serde_json::to_string(&selected)?,
            db::now_iso(),
            project_id
        ],
    )?;
    db::get_project(&conn, &project_id)
}

/// Deletes a project together with its env files and deployment history.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @returns {void}
#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, project_id: String) -> Result<(), AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    conn.execute("DELETE FROM env_files WHERE project_id = ?1", params![project_id])?;
    conn.execute("DELETE FROM deployments WHERE project_id = ?1", params![project_id])?;
    conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id])?;
    Ok(())
}

/// Loads a single env file row.
///
/// @private
/// @param {Connection} conn - Open database connection.
/// @param {string} id - Env file id.
/// @returns {Result<EnvFile, AppError>} Env file record.
fn get_env_file(conn: &rusqlite::Connection, id: &str) -> Result<EnvFile, AppError> {
    conn.query_row(
        "SELECT id, project_id, name, content, is_default, updated_at FROM env_files WHERE id = ?1",
        params![id],
        |row| {
            Ok(EnvFile {
                id: row.get(0)?,
                project_id: row.get(1)?,
                name: row.get(2)?,
                content: row.get(3)?,
                is_default: row.get::<_, i64>(4)? != 0,
                updated_at: row.get(5)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::Message("Env file not found".into()))
}

/// Creates or updates a project env file.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Owning project id.
/// @param {EnvFileInput} input - Env file payload.
/// @returns {EnvFile} Saved env file.
#[tauri::command]
pub fn save_env_file(
    state: State<'_, AppState>,
    project_id: String,
    input: EnvFileInput,
) -> Result<EnvFile, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_project(&conn, &project_id)?;
    let name = validate_filename(&input.name, "Environment file name")?;
    let now = db::now_iso();

    let dup: Option<String> = conn
        .query_row(
            "SELECT id FROM env_files WHERE project_id = ?1 AND name = ?2",
            params![project_id, name],
            |row| row.get(0),
        )
        .optional()?;

    let id = if let Some(existing_id) = input.id.clone().filter(|s| !s.is_empty()) {
        let owner: Option<String> = conn
            .query_row("SELECT project_id FROM env_files WHERE id = ?1", params![existing_id], |row| row.get(0))
            .optional()?;
        if owner.as_deref() != Some(project_id.as_str()) {
            return Err(AppError::Message("Env file does not belong to this project".into()));
        }
        if let Some(dup_id) = dup {
            if dup_id != existing_id {
                return Err(AppError::Message(format!("An env file named {name} already exists")));
            }
        }
        conn.execute(
            "UPDATE env_files SET name = ?1, content = ?2, is_default = ?3, updated_at = ?4 WHERE id = ?5",
            params![name, input.content, if input.is_default { 1 } else { 0 }, now, existing_id],
        )?;
        existing_id
    } else {
        if dup.is_some() {
            return Err(AppError::Message(format!("An env file named {name} already exists")));
        }
        let new_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO env_files (id, project_id, name, content, is_default, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![new_id, project_id, name, input.content, if input.is_default { 1 } else { 0 }, now],
        )?;
        new_id
    };

    if input.is_default {
        conn.execute(
            "UPDATE env_files SET is_default = CASE WHEN id = ?1 THEN 1 ELSE 0 END WHERE project_id = ?2",
            params![id, project_id],
        )?;
    }
    conn.execute("UPDATE projects SET updated_at = ?1 WHERE id = ?2", params![now, project_id])?;
    get_env_file(&conn, &id)
}

/// Deletes an env file and promotes another file to default when needed.
///
/// @param {AppState} state - Shared application state.
/// @param {string} env_file_id - Env file id.
/// @returns {void}
#[tauri::command]
pub fn delete_env_file(state: State<'_, AppState>, env_file_id: String) -> Result<(), AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let project_id: Option<String> = conn
        .query_row("SELECT project_id FROM env_files WHERE id = ?1", params![env_file_id], |row| row.get(0))
        .optional()?;
    let Some(project_id) = project_id else {
        return Ok(());
    };
    conn.execute("DELETE FROM env_files WHERE id = ?1", params![env_file_id])?;
    let has_default: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM env_files WHERE project_id = ?1 AND is_default = 1)",
        params![project_id],
        |row| row.get(0),
    )?;
    if !has_default {
        conn.execute(
            "UPDATE env_files SET is_default = 1 WHERE id = (SELECT id FROM env_files WHERE project_id = ?1 ORDER BY name ASC LIMIT 1)",
            params![project_id],
        )?;
    }
    conn.execute("UPDATE projects SET updated_at = ?1 WHERE id = ?2", params![db::now_iso(), project_id])?;
    Ok(())
}

/// Lists deployment history for a project.
///
/// @param {AppState} state - Shared application state.
/// @param {string} project_id - Project identifier.
/// @param {Option<u32>} limit - Maximum rows (defaults to 50).
/// @returns {DeploymentSummary[]} Deployments newest first.
#[tauri::command]
pub fn list_deployments(
    state: State<'_, AppState>,
    project_id: String,
    limit: Option<u32>,
) -> Result<Vec<DeploymentSummary>, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::list_deployments(&conn, &project_id, limit.unwrap_or(50).clamp(1, 200))
}

/// Loads a deployment with its captured log.
///
/// @param {AppState} state - Shared application state.
/// @param {string} deployment_id - Deployment identifier.
/// @returns {Deployment} Deployment record including log.
#[tauri::command]
pub fn get_deployment_log(state: State<'_, AppState>, deployment_id: String) -> Result<Deployment, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_deployment(&conn, &deployment_id)
}

/// Lists recent deployments across every project for the dashboard.
///
/// @param {AppState} state - Shared application state.
/// @param {Option<u32>} limit - Maximum rows (defaults to 12).
/// @returns {DeploymentSummary[]} Recent deployments with project names.
#[tauri::command]
pub fn list_recent_deployments(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<DeploymentSummary>, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::list_recent_deployments(&conn, limit.unwrap_or(12).clamp(1, 50))
}

/// Extracts the config files field from a `docker compose ls` row.
///
/// @private
/// @param {Value} row - Compose ls row.
/// @returns {string} Comma separated config file paths.
fn config_files_of(row: &Value) -> String {
    match row.get("ConfigFiles") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    }
}

/// Lists managed stacks and discoverable compose stacks on a host.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Promise<StackInfo[]>} Managed and discovered stacks with live status.
#[tauri::command]
pub async fn list_stacks(state: State<'_, AppState>, host_id: String) -> Result<Vec<StackInfo>, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let mut stacks = {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        db::list_managed_stacks(&conn, Some(&host_id))?
    };
    let mut live = match transport::docker(&rt, &a(&["compose", "ls", "-a", "--format", "json"]), None).await {
        Ok(out) => transport::parse_json_rows(&out),
        Err(_) => Vec::new(),
    };
    for stack in stacks.iter_mut() {
        if let Some(pos) = live
            .iter()
            .position(|row| row.get("Name").and_then(|v| v.as_str()) == Some(stack.project_name.as_str()))
        {
            let row = live.remove(pos);
            stack.status = row
                .get("Status")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string();
            stack.config_files = config_files_of(&row);
        } else {
            stack.status = "not deployed".into();
        }
    }
    for row in live {
        let name = row.get("Name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        stacks.push(StackInfo {
            id: None,
            name: name.clone(),
            project_name: name,
            managed: false,
            status: row.get("Status").and_then(|v| v.as_str()).unwrap_or("unknown").to_string(),
            config_files: config_files_of(&row),
            work_dir: None,
            compose_yaml: None,
            env_content: None,
            compose_filename: None,
            host_id: host_id.clone(),
        });
    }
    Ok(stacks)
}

/// Creates or updates a managed compose stack definition.
///
/// @param {AppState} state - Shared application state.
/// @param {StackInput} input - Stack form payload.
/// @returns {StackInfo} Saved managed stack.
#[tauri::command]
pub fn save_stack(state: State<'_, AppState>, input: StackInput) -> Result<StackInfo, AppError> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(AppError::Message("Stack name is required".into()));
    }
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::get_host(&conn, &state.secrets, &input.host_id)?;
    let project_name = if input.project_name.trim().is_empty() {
        slugify(name)
    } else {
        validate_project_name(&input.project_name)?
    };
    db::validate_compose(&input.compose_yaml)?;
    let settings = db::load_settings(&conn)?;
    let work_dir = if input.work_dir.trim().is_empty() {
        format!("{}/stacks/{project_name}", settings.base_dir.trim_end_matches('/'))
    } else {
        input.work_dir.trim().to_string()
    };
    let compose_filename = if input.compose_filename.trim().is_empty() {
        "docker-compose.yml".to_string()
    } else {
        validate_filename(&input.compose_filename, "Compose file name")?
    };
    let now = db::now_iso();

    let dup: Option<String> = conn
        .query_row(
            "SELECT id FROM stacks WHERE host_id = ?1 AND project_name = ?2",
            params![input.host_id, project_name],
            |row| row.get(0),
        )
        .optional()?;

    let id = if let Some(existing_id) = input.id.clone().filter(|s| !s.is_empty()) {
        if let Some(dup_id) = dup {
            if dup_id != existing_id {
                return Err(AppError::Message(
                    "Another stack on this host already uses that project name".into(),
                ));
            }
        }
        conn.execute(
            "UPDATE stacks SET host_id = ?1, name = ?2, project_name = ?3, work_dir = ?4, compose_filename = ?5, compose_yaml = ?6, env_content = ?7, updated_at = ?8 WHERE id = ?9",
            params![
                input.host_id,
                name,
                project_name,
                work_dir,
                compose_filename,
                input.compose_yaml,
                input.env_content,
                now,
                existing_id
            ],
        )?;
        existing_id
    } else {
        if dup.is_some() {
            return Err(AppError::Message(
                "A stack with this project name already exists on the selected host".into(),
            ));
        }
        let new_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO stacks (id, host_id, name, project_name, work_dir, compose_filename, compose_yaml, env_content, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![
                new_id,
                input.host_id,
                name,
                project_name,
                work_dir,
                compose_filename,
                input.compose_yaml,
                input.env_content,
                now
            ],
        )?;
        new_id
    };
    db::get_managed_stack(&conn, &id)
}

/// Deletes a managed stack record (does not stop running containers).
///
/// @param {AppState} state - Shared application state.
/// @param {string} stack_id - Stack identifier.
/// @returns {void}
#[tauri::command]
pub fn delete_stack(state: State<'_, AppState>, stack_id: String) -> Result<(), AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    conn.execute("DELETE FROM stacks WHERE id = ?1", params![stack_id])?;
    Ok(())
}

/// Runs a compose lifecycle action for a managed stack, streaming output.
///
/// @param {AppState} state - Shared application state.
/// @param {string} stack_id - Stack identifier.
/// @param {string} action - `up`, `down`, `restart`, `stop` or `pull`.
/// @param {string} op_id - Operation id for cancellation.
/// @param {Channel} on_chunk - Stream receiving live output.
/// @returns {Promise<StackRunResult>} Operation result with captured log.
#[tauri::command]
pub async fn stack_action(
    state: State<'_, AppState>,
    stack_id: String,
    action: String,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<StackRunResult, AppError> {
    let stack = {
        let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
        db::get_managed_stack(&conn, &stack_id)?
    };
    let rt = runtime_for(&state, &stack.host_id)?;
    let sub = match action.as_str() {
        "up" => a(&["up", "-d", "--build"]),
        "down" => a(&["down", "--remove-orphans"]),
        "restart" => a(&["restart"]),
        "stop" => a(&["stop"]),
        "pull" => a(&["pull"]),
        other => return Err(AppError::Message(format!("Unsupported stack action: {other}"))),
    };
    let token = register_op(&state, &op_id);
    let result = run_stack_command(&rt, &stack, &sub, &token, &on_chunk).await;
    finish_op(&state, &op_id);
    result
}

/// Runs a filtered compose command for a stack using its synced files.
///
/// @private
/// @param {HostRuntime} rt - Target host runtime.
/// @param {StackInfo} stack - Managed stack record.
/// @param {string[]} sub - Compose subcommand arguments.
/// @param {CancellationToken} token - Cancellation token.
/// @param {Channel} channel - Streaming channel.
/// @returns {Promise<StackRunResult>} Captured result.
async fn run_stack_command(
    rt: &HostRuntime,
    stack: &StackInfo,
    sub: &[String],
    token: &CancellationToken,
    channel: &Channel<LogChunk>,
) -> Result<StackRunResult, AppError> {
    let work_dir = stack.work_dir.clone().unwrap_or_default();
    let compose_filename = stack
        .compose_filename
        .clone()
        .unwrap_or_else(|| "docker-compose.yml".into());
    let compose_yaml = stack.compose_yaml.clone().unwrap_or_default();
    let env_content = stack.env_content.clone().unwrap_or_default();

    let mut files: Vec<(String, String)> = vec![(
        join_path(&work_dir, &compose_filename),
        compose_yaml,
    )];
    let has_env = !env_content.is_empty();
    if has_env {
        files.push((join_path(&work_dir, ".env"), env_content));
    }

    let mut cli = vec![
        "compose".to_string(),
        "-p".into(),
        stack.project_name.clone(),
        "-f".into(),
        compose_filename,
    ];
    // Only pass `--env-file .env` when the stack actually defines env content,
    // otherwise compose fails because the referenced file was never written.
    if has_env {
        cli.push("--env-file".into());
        cli.push(".env".into());
    }
    cli.extend(sub.iter().cloned());
    let header = format!("$ docker {}\n\n", cli.join(" "));
    let mut log = String::new();
    append_log(&mut log, &header);
    send(channel, "system", format!("$ docker {}\n", cli.join(" ")));

    if let Err(e) = transport::write_files(rt, &files).await {
        append_log(&mut log, &format!("✗ {e}\n"));
        send(channel, "system", format!("\n✗ {e}\n"));
        send(channel, "done", "{\"status\":\"failed\"}");
        return Ok(StackRunResult { ok: false, log, exit_code: -1 });
    }

    match transport::exec(rt, &cli, Some(&work_dir), Some(channel), token).await {
        Ok(res) => {
            if !res.stdout.is_empty() {
                append_log(&mut log, &res.stdout);
            }
            if !res.stderr.is_empty() {
                append_log(&mut log, &res.stderr);
            }
            let ok = res.exit_code == 0;
            let status = if token.is_cancelled() {
                "cancelled"
            } else if ok {
                "success"
            } else {
                "failed"
            };
            send(channel, "done", serde_json::json!({ "status": status }).to_string());
            Ok(StackRunResult { ok, log, exit_code: res.exit_code })
        }
        Err(e) => {
            append_log(&mut log, &format!("✗ {e}\n"));
            send(channel, "system", format!("\n✗ {e}\n"));
            send(channel, "done", "{\"status\":\"failed\"}");
            Ok(StackRunResult { ok: false, log, exit_code: -1 })
        }
    }
}

/// Stops a compose stack that was discovered on the host rather than created by DeployDev.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @param {string} project_name - Compose project name.
/// @param {Option<string>} config_file - Compose config file reported by Docker, when available.
/// @param {string} op_id - Operation id for cancellation.
/// @param {Channel} on_chunk - Stream receiving live output.
/// @returns {Promise<StackRunResult>} Operation result with captured log.
#[tauri::command]
pub async fn stop_discovered_stack(
    state: State<'_, AppState>,
    host_id: String,
    project_name: String,
    config_file: Option<String>,
    op_id: String,
    on_chunk: Channel<LogChunk>,
) -> Result<StackRunResult, AppError> {
    let rt = runtime_for(&state, &host_id)?;
    let token = register_op(&state, &op_id);
    let mut cli = vec!["compose".to_string(), "-p".into(), project_name];
    if let Some(file) = config_file.map(|f| f.trim().to_string()).filter(|f| !f.is_empty()) {
        cli.push("-f".into());
        cli.push(file);
    }
    cli.extend(a(&["down", "--remove-orphans"]));
    send(&on_chunk, "system", format!("$ docker {}\n", cli.join(" ")));
    let result = transport::exec(&rt, &cli, None, Some(&on_chunk), &token).await;
    finish_op(&state, &op_id);
    match result {
        Ok(res) => {
            let mut log = format!("$ docker {}\n", cli.join(" "));
            append_log(&mut log, &res.stdout);
            append_log(&mut log, &res.stderr);
            Ok(StackRunResult { ok: res.exit_code == 0, log, exit_code: res.exit_code })
        }
        Err(e) => Err(e),
    }
}

/// Loads persisted application settings.
///
/// @param {AppState} state - Shared application state.
/// @returns {AppSettings} Current settings.
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::load_settings(&conn)
}

/// Validates and persists application settings.
///
/// @param {AppState} state - Shared application state.
/// @param {AppSettings} settings - New settings.
/// @returns {AppSettings} Normalized stored settings.
#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, AppError> {
    let base_dir = settings.base_dir.trim();
    if base_dir.is_empty() {
        return Err(AppError::Message("Base directory is required".into()));
    }
    let accents = ["cyan", "violet", "emerald", "amber", "rose"];
    let themes = ["dark", "light"];
    let languages = ["en", "ar"];
    let normalized = AppSettings {
        base_dir: base_dir.to_string(),
        poll_interval: settings.poll_interval.clamp(1000, 60_000),
        accent: if accents.contains(&settings.accent.as_str()) {
            settings.accent
        } else {
            "cyan".to_string()
        },
        theme: if themes.contains(&settings.theme.as_str()) {
            settings.theme
        } else {
            "dark".to_string()
        },
        language: if languages.contains(&settings.language.as_str()) {
            settings.language
        } else {
            "en".to_string()
        },
        log_lines: settings.log_lines.clamp(50, 5000),
        confirm_destructive: settings.confirm_destructive,
    };
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::save_settings(&conn, &normalized)?;
    Ok(normalized)
}
