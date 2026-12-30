//! SQLite persistence layer for DeployDev.
//!
//! Owns the schema and all row mapping helpers for hosts, projects, env files,
//! deployments, managed stacks and application settings. Connection access is
//! synchronized by the caller through the shared `AppState` mutex.
//!
//! @module db
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added SQLite schema, repositories and compose YAML service parser

use crate::error::AppError;
use crate::models::*;
use crate::secrets::SecretStore;
use crate::transport::HostRuntime;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashSet;

/// Returns the current UTC timestamp formatted as ISO-8601 seconds.
///
/// @returns {string} Timestamp such as `2026-12-30T10:00:00Z`.
pub fn now_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Creates all tables when they do not exist yet.
///
/// @param {Connection} conn - Open SQLite connection.
/// @returns {Result<void, AppError>} Error when schema creation fails.
pub fn init_schema(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS hosts (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'local',
            docker_host TEXT,
            ssh_host TEXT,
            ssh_port INTEGER,
            ssh_user TEXT,
            auth_type TEXT,
            host_fingerprint TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            slug TEXT NOT NULL UNIQUE,
            description TEXT NOT NULL DEFAULT '',
            host_id TEXT NOT NULL,
            work_dir TEXT NOT NULL,
            compose_filename TEXT NOT NULL DEFAULT 'docker-compose.yml',
            compose_yaml TEXT NOT NULL DEFAULT '',
            selected_env_ids TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS env_files (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            name TEXT NOT NULL,
            content TEXT NOT NULL DEFAULT '',
            is_default INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS deployments (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            service TEXT,
            action TEXT NOT NULL,
            status TEXT NOT NULL,
            env_file_ids TEXT NOT NULL DEFAULT '[]',
            compose_yaml TEXT NOT NULL DEFAULT '',
            log TEXT NOT NULL DEFAULT '',
            error TEXT,
            started_at TEXT NOT NULL,
            finished_at TEXT,
            duration_ms INTEGER
        );
        CREATE TABLE IF NOT EXISTS stacks (
            id TEXT PRIMARY KEY,
            host_id TEXT NOT NULL,
            name TEXT NOT NULL,
            project_name TEXT NOT NULL,
            work_dir TEXT NOT NULL,
            compose_filename TEXT NOT NULL DEFAULT 'docker-compose.yml',
            compose_yaml TEXT NOT NULL DEFAULT '',
            env_content TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_env_project ON env_files(project_id);
        CREATE INDEX IF NOT EXISTS idx_deploy_project ON deployments(project_id);
        CREATE INDEX IF NOT EXISTS idx_stacks_host ON stacks(host_id);
        "#,
    )?;
    Ok(())
}

/// Maps a SQLite row to a [`Host`] and checks the secret vault for stored credentials.
///
/// @private
/// @param {Row} row - Row containing host columns.
/// @param {SecretStore} secrets - Credential vault used for `has_password` / `has_key`.
/// @returns {rusqlite::Result<Host>} Mapped host.
fn map_host(row: &Row<'_>, secrets: &SecretStore) -> rusqlite::Result<Host> {
    let id: String = row.get(0)?;
    let has_password = secrets.get(&format!("{id}:password")).is_some();
    let has_key = secrets.get(&format!("{id}:private_key")).is_some();
    Ok(Host {
        id,
        name: row.get(1)?,
        kind: row.get(2)?,
        docker_host: row.get(3)?,
        ssh_host: row.get(4)?,
        ssh_port: row.get(5)?,
        ssh_user: row.get(6)?,
        auth_type: row.get(7)?,
        host_fingerprint: row.get(8)?,
        has_password,
        has_key,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

const HOST_COLUMNS: &str =
    "id, name, kind, docker_host, ssh_host, ssh_port, ssh_user, auth_type, host_fingerprint, created_at, updated_at";

/// Lists all configured Docker hosts.
///
/// @param {Connection} conn - Open database connection.
/// @param {SecretStore} secrets - Credential vault for flag lookup.
/// @returns {Result<Host[], AppError>} Hosts ordered by creation time.
pub fn list_hosts(conn: &Connection, secrets: &SecretStore) -> Result<Vec<Host>, AppError> {
    let mut stmt = conn.prepare(&format!("SELECT {HOST_COLUMNS} FROM hosts ORDER BY created_at ASC"))?;
    let rows = stmt.query_map([], |row| map_host(row, secrets))?;
    let mut hosts = Vec::new();
    for host in rows {
        hosts.push(host?);
    }
    Ok(hosts)
}

/// Loads a single host by id.
///
/// @param {Connection} conn - Open database connection.
/// @param {SecretStore} secrets - Credential vault for flag lookup.
/// @param {string} host_id - Host identifier.
/// @returns {Result<Host, AppError>} Host or a not-found error.
pub fn get_host(conn: &Connection, secrets: &SecretStore, host_id: &str) -> Result<Host, AppError> {
    conn.query_row(
        &format!("SELECT {HOST_COLUMNS} FROM hosts WHERE id = ?1"),
        params![host_id],
        |row| map_host(row, secrets),
    )
    .optional()?
    .ok_or_else(|| AppError::Message("Host not found".into()))
}

/// Loads the runtime host configuration including decrypted credentials.
///
/// @param {Connection} conn - Open database connection.
/// @param {SecretStore} secrets - Credential vault.
/// @param {string} host_id - Host identifier.
/// @returns {Result<HostRuntime, AppError>} Connection runtime or not-found error.
pub fn load_host_runtime(
    conn: &Connection,
    secrets: &SecretStore,
    host_id: &str,
) -> Result<HostRuntime, AppError> {
    let mut rt = conn
        .query_row(
            "SELECT id, name, kind, docker_host, ssh_host, ssh_port, ssh_user, auth_type, host_fingerprint FROM hosts WHERE id = ?1",
            params![host_id],
            |row| {
                Ok(HostRuntime {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    docker_host: row.get(3)?,
                    ssh_host: row.get(4)?,
                    ssh_port: row.get(5)?,
                    ssh_user: row.get(6)?,
                    auth_type: row.get(7)?,
                    fingerprint: row.get(8)?,
                    password: None,
                    private_key: None,
                    passphrase: None,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::Message("Host not found".into()))?;
    rt.password = secrets.get(&format!("{host_id}:password"));
    rt.private_key = secrets.get(&format!("{host_id}:private_key"));
    rt.passphrase = secrets.get(&format!("{host_id}:passphrase"));
    Ok(rt)
}

/// Parses compose YAML into a list of services, ignoring malformed sections.
///
/// @param {string} yaml - Compose file content.
/// @returns {ComposeService[]} Services declared under the top-level `services` key.
pub fn parse_services(yaml: &str) -> Vec<ComposeService> {
    let Ok(value) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml) else {
        return Vec::new();
    };
    let Some(services) = value.get("services").and_then(|v| v.as_mapping()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, svc) in services {
        let name = key.as_str().unwrap_or_default().to_string();
        if name.is_empty() {
            continue;
        }
        let image = svc.get("image").and_then(|v| v.as_str()).map(|s| s.to_string());
        let build = svc
            .get("build")
            .map(|v| !v.is_null())
            .unwrap_or(false);
        let mut ports = Vec::new();
        if let Some(seq) = svc.get("ports").and_then(|v| v.as_sequence()) {
            for port in seq {
                match port {
                    serde_yaml_ng::Value::String(s) => ports.push(s.clone()),
                    serde_yaml_ng::Value::Number(n) => ports.push(n.to_string()),
                    serde_yaml_ng::Value::Mapping(m) => {
                        let target = m.get("target").map(yaml_scalar).unwrap_or_default();
                        let published = m.get("published").map(yaml_scalar).unwrap_or_default();
                        if published.is_empty() {
                            ports.push(target);
                        } else {
                            ports.push(format!("{published}:{target}"));
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut depends_on = Vec::new();
        match svc.get("depends_on") {
            Some(serde_yaml_ng::Value::Sequence(seq)) => {
                for item in seq {
                    if let Some(s) = item.as_str() {
                        depends_on.push(s.to_string());
                    }
                }
            }
            Some(serde_yaml_ng::Value::Mapping(map)) => {
                for (k, _) in map {
                    if let Some(s) = k.as_str() {
                        depends_on.push(s.to_string());
                    }
                }
            }
            _ => {}
        }
        out.push(ComposeService { name, image, build, ports, depends_on });
    }
    out
}

/// Converts a YAML scalar into plain text.
///
/// @private
/// @param {serde_yaml_ng::Value} value - YAML scalar value.
/// @returns {string} String representation, or an empty string for complex values.
fn yaml_scalar(value: &serde_yaml_ng::Value) -> String {
    match value {
        serde_yaml_ng::Value::String(s) => s.clone(),
        serde_yaml_ng::Value::Number(n) => n.to_string(),
        serde_yaml_ng::Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// Validates compose YAML and returns its parsed services.
///
/// @param {string} yaml - Compose file content.
/// @returns {Result<ComposeService[], AppError>} Parsed services or a validation error.
pub fn validate_compose(yaml: &str) -> Result<Vec<ComposeService>, AppError> {
    let value = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml)
        .map_err(|e| AppError::Message(format!("Invalid YAML: {e}")))?;
    let Some(services) = value.get("services") else {
        return Err(AppError::Message(
            "Compose file must define a top-level 'services' mapping".into(),
        ));
    };
    if !services.is_mapping() {
        return Err(AppError::Message("'services' must be a mapping".into()));
    }
    if services.as_mapping().map(|m| m.is_empty()).unwrap_or(true) {
        return Err(AppError::Message("Compose file must define at least one service".into()));
    }
    Ok(parse_services(yaml))
}

/// Loads all env files for a project.
///
/// @param {Connection} conn - Open database connection.
/// @param {string} project_id - Project identifier.
/// @returns {Result<EnvFile[], AppError>} Env files ordered with the default first.
pub fn load_env_files(conn: &Connection, project_id: &str) -> Result<Vec<EnvFile>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, project_id, name, content, is_default, updated_at FROM env_files WHERE project_id = ?1 ORDER BY is_default DESC, name ASC",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(EnvFile {
            id: row.get(0)?,
            project_id: row.get(1)?,
            name: row.get(2)?,
            content: row.get(3)?,
            is_default: row.get::<_, i64>(4)? != 0,
            updated_at: row.get(5)?,
        })
    })?;
    let mut files = Vec::new();
    for file in rows {
        files.push(file?);
    }
    Ok(files)
}

/// Maps a deployment row (without log) to a summary.
///
/// @private
/// @param {Row} row - Row with summary columns.
/// @returns {rusqlite::Result<DeploymentSummary>} Mapped summary.
fn map_deployment_summary(row: &Row<'_>) -> rusqlite::Result<DeploymentSummary> {
    Ok(DeploymentSummary {
        id: row.get(0)?,
        project_id: row.get(1)?,
        project_name: None,
        service: row.get(2)?,
        action: row.get(3)?,
        status: row.get(4)?,
        error: row.get(5)?,
        started_at: row.get(6)?,
        finished_at: row.get(7)?,
        duration_ms: row.get(8)?,
    })
}

const DEPLOY_SUMMARY_COLUMNS: &str =
    "id, project_id, service, action, status, error, started_at, finished_at, duration_ms";

/// Lists recent deployments for a project, newest first.
///
/// @param {Connection} conn - Open database connection.
/// @param {string} project_id - Project identifier.
/// @param {u32} limit - Maximum number of rows.
/// @returns {Result<DeploymentSummary[], AppError>} Deployment history without logs.
pub fn list_deployments(
    conn: &Connection,
    project_id: &str,
    limit: u32,
) -> Result<Vec<DeploymentSummary>, AppError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {DEPLOY_SUMMARY_COLUMNS} FROM deployments WHERE project_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT ?2"
    ))?;
    let rows = stmt.query_map(params![project_id, limit], map_deployment_summary)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Loads a full deployment record including its log.
///
/// @param {Connection} conn - Open database connection.
/// @param {string} deployment_id - Deployment identifier.
/// @returns {Result<Deployment, AppError>} Deployment record or not-found error.
pub fn get_deployment(conn: &Connection, deployment_id: &str) -> Result<Deployment, AppError> {
    conn.query_row(
        "SELECT id, project_id, service, action, status, error, started_at, finished_at, duration_ms, log, env_file_ids FROM deployments WHERE id = ?1",
        params![deployment_id],
        |row| {
            let env_json: String = row.get(10)?;
            Ok(Deployment {
                summary: DeploymentSummary {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_name: None,
                    service: row.get(2)?,
                    action: row.get(3)?,
                    status: row.get(4)?,
                    error: row.get(5)?,
                    started_at: row.get(6)?,
                    finished_at: row.get(7)?,
                    duration_ms: row.get(8)?,
                },
                log: row.get(9)?,
                env_file_ids: serde_json::from_str(&env_json).unwrap_or_default(),
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::Message("Deployment not found".into()))
}

/// Loads a project with env files, services, selection and last deployment.
///
/// @param {Connection} conn - Open database connection.
/// @param {string} project_id - Project identifier.
/// @returns {Result<Project, AppError>} Hydrated project or not-found error.
pub fn get_project(conn: &Connection, project_id: &str) -> Result<Project, AppError> {
    let mut project = conn
        .query_row(
            "SELECT id, name, slug, description, host_id, work_dir, compose_filename, compose_yaml, selected_env_ids, created_at, updated_at FROM projects WHERE id = ?1",
            params![project_id],
            |row| {
                let selected_json: String = row.get(8)?;
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    slug: row.get(2)?,
                    description: row.get(3)?,
                    host_id: row.get(4)?,
                    work_dir: row.get(5)?,
                    compose_filename: row.get(6)?,
                    compose_yaml: row.get(7)?,
                    selected_env_ids: serde_json::from_str(&selected_json).unwrap_or_default(),
                    env_files: Vec::new(),
                    services: Vec::new(),
                    last_deployment: None,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::Message("Project not found".into()))?;
    project.env_files = load_env_files(conn, project_id)?;
    let valid: HashSet<&str> = project.env_files.iter().map(|f| f.id.as_str()).collect();
    project.selected_env_ids.retain(|id| valid.contains(id.as_str()));
    project.services = parse_services(&project.compose_yaml);
    project.last_deployment = conn
        .query_row(
            &format!(
                "SELECT {DEPLOY_SUMMARY_COLUMNS} FROM deployments WHERE project_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT 1"
            ),
            params![project_id],
            map_deployment_summary,
        )
        .optional()?;
    Ok(project)
}

/// Lists all projects with hydrated env files and services.
///
/// @param {Connection} conn - Open database connection.
/// @returns {Result<Project[], AppError>} Projects ordered by last update.
pub fn list_projects(conn: &Connection) -> Result<Vec<Project>, AppError> {
    let mut stmt = conn.prepare("SELECT id FROM projects ORDER BY updated_at DESC")?;
    let ids: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for id in ids {
        if let Ok(project) = get_project(conn, &id) {
            out.push(project);
        }
    }
    Ok(out)
}

/// Lists recent deployments across all projects for the dashboard.
///
/// @param {Connection} conn - Open database connection.
/// @param {u32} limit - Maximum number of rows.
/// @returns {Result<DeploymentSummary[], AppError>} Recent deployments with project names.
pub fn list_recent_deployments(conn: &Connection, limit: u32) -> Result<Vec<DeploymentSummary>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.project_id, p.name, d.service, d.action, d.status, d.error, d.started_at, d.finished_at, d.duration_ms FROM deployments d LEFT JOIN projects p ON p.id = d.project_id ORDER BY d.started_at DESC, d.rowid DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |row| {
        Ok(DeploymentSummary {
            id: row.get(0)?,
            project_id: row.get(1)?,
            project_name: row.get(2)?,
            service: row.get(3)?,
            action: row.get(4)?,
            status: row.get(5)?,
            error: row.get(6)?,
            started_at: row.get(7)?,
            finished_at: row.get(8)?,
            duration_ms: row.get(9)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Loads managed stacks, optionally filtered by host.
///
/// @param {Connection} conn - Open database connection.
/// @param {Option<string>} host_id - Host filter; `None` returns every stack.
/// @returns {Result<StackInfo[], AppError>} Managed stack records.
pub fn list_managed_stacks(conn: &Connection, host_id: Option<&str>) -> Result<Vec<StackInfo>, AppError> {
    let sql = "SELECT id, host_id, name, project_name, work_dir, compose_filename, compose_yaml, env_content FROM stacks";
    let map = |row: &Row<'_>| -> rusqlite::Result<StackInfo> {
        let project_name: String = row.get(3)?;
        Ok(StackInfo {
            id: Some(row.get(0)?),
            host_id: row.get(1)?,
            name: row.get(2)?,
            project_name: project_name.clone(),
            managed: true,
            status: String::new(),
            config_files: String::new(),
            work_dir: Some(row.get(4)?),
            compose_filename: Some(row.get(5)?),
            compose_yaml: Some(row.get(6)?),
            env_content: Some(row.get(7)?),
        })
    };
    let mut out = Vec::new();
    if let Some(host) = host_id {
        let mut stmt = conn.prepare(&format!("{sql} WHERE host_id = ?1 ORDER BY created_at ASC"))?;
        for row in stmt.query_map(params![host], map)? {
            out.push(row?);
        }
    } else {
        let mut stmt = conn.prepare(&format!("{sql} ORDER BY created_at ASC"))?;
        for row in stmt.query_map([], map)? {
            out.push(row?);
        }
    }
    Ok(out)
}

/// Loads one managed stack by id.
///
/// @param {Connection} conn - Open database connection.
/// @param {string} stack_id - Stack identifier.
/// @returns {Result<StackInfo, AppError>} Stack record or not-found error.
pub fn get_managed_stack(conn: &Connection, stack_id: &str) -> Result<StackInfo, AppError> {
    conn.query_row(
        "SELECT id, host_id, name, project_name, work_dir, compose_filename, compose_yaml, env_content FROM stacks WHERE id = ?1",
        params![stack_id],
        |row| {
            Ok(StackInfo {
                id: Some(row.get(0)?),
                host_id: row.get(1)?,
                name: row.get(2)?,
                project_name: row.get(3)?,
                managed: true,
                status: String::new(),
                config_files: String::new(),
                work_dir: Some(row.get(4)?),
                compose_filename: Some(row.get(5)?),
                compose_yaml: Some(row.get(6)?),
                env_content: Some(row.get(7)?),
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::Message("Stack not found".into()))
}

/// Loads persisted application settings, falling back to defaults.
///
/// @param {Connection} conn - Open database connection.
/// @returns {Result<AppSettings, AppError>} Stored settings.
pub fn load_settings(conn: &Connection) -> Result<AppSettings, AppError> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'app'", [], |row| row.get(0))
        .optional()?;
    Ok(raw
        .and_then(|text| serde_json::from_str::<AppSettings>(&text).ok())
        .unwrap_or_default())
}

/// Persists application settings.
///
/// @param {Connection} conn - Open database connection.
/// @param {AppSettings} settings - Settings to store.
/// @returns {Result<void, AppError>} Error when writing fails.
pub fn save_settings(conn: &Connection, settings: &AppSettings) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('app', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![serde_json::to_string(settings)?],
    )?;
    Ok(())
}
