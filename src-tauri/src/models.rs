//! Serializable data models shared between Rust commands and the Vue frontend.
//!
//! Every struct uses camelCase on the wire so the TypeScript layer can consume
//! command results without manual conversion. Secrets are never included here.
//!
//! @module models
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2027-01-01T15:05:00Z
//!
//! @changelog
//!   - 2027-01-01T15:05:00Z | by AI Agent | Merged file-manager DTOs with theme and language settings after combining the two local copies
//!   - 2027-01-01T13:50:00Z | by AI Agent | Added project file manager mutation and drag-out DTOs
//!   - 2027-01-01T11:15:00Z | by AI Agent | Added the language setting field with an English default for existing stored settings
//!   - 2027-01-01T10:21:19Z | by AI Agent | Added the theme setting field with a dark default for existing stored settings
//!   - 2026-12-31T06:58:20Z | by AI Agent | Added project file browser DTOs for folder listings, entries and bounded read-only file previews
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added AppLockState model exposing whether app lock is enabled and currently locked
//!   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Added CloneImageResult model for host-to-host image cloning outcomes
//!   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Added ExecOutcome model for container exec results
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added host, project, deployment, stack and stream models

use serde::{Deserialize, Serialize};

/// A single streamed log or progress chunk sent over a Tauri channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogChunk {
    /// Logical stream name: `stdout`, `stderr`, `system`, `done` or `error`.
    pub stream: String,
    /// Text payload of the chunk.
    pub data: String,
}

/// Docker host connection record exposed to the frontend (without secrets).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    /// Unique host identifier.
    pub id: String,
    /// Display name chosen by the user.
    pub name: String,
    /// Connection kind: `local` or `ssh`.
    pub kind: String,
    /// Optional `-H` override for a local Docker endpoint.
    pub docker_host: Option<String>,
    /// SSH hostname or IP address.
    pub ssh_host: Option<String>,
    /// SSH port, defaults to 22.
    pub ssh_port: Option<u16>,
    /// SSH login user.
    pub ssh_user: Option<String>,
    /// SSH auth method: `password` or `key`.
    pub auth_type: Option<String>,
    /// Trusted SHA-256 fingerprint of the SSH host key.
    pub host_fingerprint: Option<String>,
    /// Whether a password is stored for this host.
    pub has_password: bool,
    /// Whether a private key is stored for this host.
    pub has_key: bool,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Input payload for creating or updating a host.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostInput {
    /// Existing host id when editing, otherwise omitted.
    #[serde(default)]
    pub id: Option<String>,
    /// Display name.
    pub name: String,
    /// Connection kind: `local` or `ssh`.
    pub kind: String,
    /// Optional Docker endpoint override.
    #[serde(default)]
    pub docker_host: Option<String>,
    /// SSH hostname.
    #[serde(default)]
    pub ssh_host: Option<String>,
    /// SSH port.
    #[serde(default)]
    pub ssh_port: Option<u16>,
    /// SSH user.
    #[serde(default)]
    pub ssh_user: Option<String>,
    /// SSH auth method.
    #[serde(default)]
    pub auth_type: Option<String>,
    /// SSH password (only sent when set or changed).
    #[serde(default)]
    pub password: Option<String>,
    /// OpenSSH private key contents (only sent when set or changed).
    #[serde(default)]
    pub private_key: Option<String>,
    /// Passphrase for the private key.
    #[serde(default)]
    pub passphrase: Option<String>,
    /// Trusted host key fingerprint from a successful test.
    #[serde(default)]
    pub host_fingerprint: Option<String>,
}

/// Result of testing a host connection.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    /// True when the Docker engine responded.
    pub ok: bool,
    /// Human readable status or error text.
    pub message: String,
    /// Docker server version when reachable.
    pub version: Option<String>,
    /// SSH host key fingerprint presented by the server.
    pub fingerprint: Option<String>,
}

/// Cached/live host availability summary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostSummary {
    /// Whether Docker answered.
    pub online: bool,
    /// Docker server version.
    pub version: Option<String>,
    /// Error text when offline.
    pub error: Option<String>,
}

/// Aggregated Docker statistics for dashboard tiles.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStats {
    /// Total containers known to the daemon.
    pub containers_total: u64,
    /// Running containers.
    pub running: u64,
    /// Paused containers.
    pub paused: u64,
    /// Stopped or exited containers.
    pub stopped: u64,
    /// Number of local images.
    pub images: u64,
    /// Number of volumes.
    pub volumes: u64,
    /// Number of networks.
    pub networks: u64,
    /// Number of compose stacks reported by the host.
    pub stacks: u64,
    /// Parsed `docker system df` rows.
    pub disk: serde_json::Value,
    /// Raw `docker info` object.
    pub info: serde_json::Value,
}

/// Result of executing a one-shot command inside a container with `docker exec`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecOutcome {
    /// Process exit code (`-1` when unavailable or cancelled).
    pub exit_code: i32,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
    /// True when the operation was cancelled by the user.
    pub cancelled: bool,
}

/// Whether app lock is configured and whether the session is currently locked.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLockState {
    /// True when a password has been configured for app lock.
    pub enabled: bool,
    /// True when the current session requires the password before use.
    pub locked: bool,
}

/// Result of cloning an image from one Docker host to another.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneImageResult {
    /// True when the destination already had the image and no transfer ran.
    pub skipped: bool,
    /// Human readable outcome message.
    pub message: String,
    /// Canonical source image id (`sha256:...`).
    pub image_id: String,
    /// Tag references associated with the source image.
    pub tags: Vec<String>,
}

/// Form payload for creating a container with `docker run -d`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunContainerInput {
    /// Image reference to run.
    pub image: String,
    /// Optional container name.
    #[serde(default)]
    pub name: Option<String>,
    /// Port mappings such as `8080:80`.
    #[serde(default)]
    pub ports: Vec<String>,
    /// Environment variables in `KEY=VALUE` form.
    #[serde(default)]
    pub env: Vec<String>,
    /// Volume mappings such as `/host:/container`.
    #[serde(default)]
    pub volumes: Vec<String>,
    /// Restart policy: `no`, `always`, `unless-stopped` or `on-failure`.
    #[serde(default)]
    pub restart_policy: Option<String>,
    /// Optional network to attach.
    #[serde(default)]
    pub network: Option<String>,
    /// Optional command override (split on whitespace).
    #[serde(default)]
    pub command: Option<String>,
}

/// A service parsed from a project's compose YAML.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ComposeService {
    /// Service key in the compose file.
    pub name: String,
    /// Image reference if declared.
    pub image: Option<String>,
    /// Whether the service has a `build` section.
    pub build: bool,
    /// Declared port mappings.
    pub ports: Vec<String>,
    /// Services this one depends on.
    pub depends_on: Vec<String>,
}

/// A project environment file stored in SQLite.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvFile {
    /// Unique env file id.
    pub id: String,
    /// Owning project id.
    pub project_id: String,
    /// File name on the target host (for example `.env.production`).
    pub name: String,
    /// File contents.
    pub content: String,
    /// Whether this is the project's default env file.
    pub is_default: bool,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Input payload for creating or updating an env file.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvFileInput {
    /// Existing env file id when editing.
    #[serde(default)]
    pub id: Option<String>,
    /// File name on the target host.
    pub name: String,
    /// File contents.
    pub content: String,
    /// Whether to mark this file as the project default.
    #[serde(default)]
    pub is_default: bool,
}

/// Options controlling deploy and compose actions.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeployOptions {
    /// Pass `--build` to `docker compose up`.
    #[serde(default)]
    pub build: bool,
    /// Force image pulls before starting (`--pull always`).
    #[serde(default)]
    pub pull: bool,
    /// Pass `--no-deps` so only the target service is touched.
    #[serde(default)]
    pub no_deps: bool,
    /// Pass `--remove-orphans`.
    #[serde(default)]
    pub remove_orphans: bool,
    /// Pass `--force-recreate`.
    #[serde(default)]
    pub force_recreate: bool,
    /// Remove named volumes with `down --volumes`.
    #[serde(default)]
    pub remove_volumes: bool,
    /// Replica count for the `scale` action.
    #[serde(default)]
    pub scale: Option<u32>,
}

/// Short deployment history entry.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentSummary {
    /// Deployment id.
    pub id: String,
    /// Project id.
    pub project_id: String,
    /// Project display name when joined.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    /// Target service, if the operation was service-scoped.
    pub service: Option<String>,
    /// Action key such as `deploy`, `deploy-service`, `pull`, `down`.
    pub action: String,
    /// Status: `running`, `success`, `failed` or `cancelled`.
    pub status: String,
    /// Error summary when failed.
    pub error: Option<String>,
    /// Start timestamp.
    pub started_at: String,
    /// Finish timestamp.
    pub finished_at: Option<String>,
    /// Duration in milliseconds.
    pub duration_ms: Option<i64>,
}

/// Full deployment record including its captured log.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    /// Summary fields flattened for easy frontend access.
    #[serde(flatten)]
    pub summary: DeploymentSummary,
    /// Captured stdout/stderr log.
    pub log: String,
    /// Environment file ids used by this operation.
    pub env_file_ids: Vec<String>,
}

/// A deployment project with env files and parsed compose services.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// Project id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Compose project name / URL slug.
    pub slug: String,
    /// Optional description.
    pub description: String,
    /// Target host id.
    pub host_id: String,
    /// Working directory on the target host.
    pub work_dir: String,
    /// Compose file name inside the working directory.
    pub compose_filename: String,
    /// Compose YAML content (source of truth).
    pub compose_yaml: String,
    /// Environment file ids currently selected for deployments.
    pub selected_env_ids: Vec<String>,
    /// All env files belonging to the project.
    pub env_files: Vec<EnvFile>,
    /// Services parsed from the compose YAML.
    pub services: Vec<ComposeService>,
    /// Most recent deployment, when present.
    pub last_deployment: Option<DeploymentSummary>,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Input payload for creating or updating a project.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInput {
    /// Display name.
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Target host id.
    pub host_id: String,
    /// Working directory on the host; defaults to `<baseDir>/projects/<slug>` when empty.
    #[serde(default)]
    pub work_dir: String,
    /// Compose file name; defaults to `docker-compose.yml` when empty.
    #[serde(default)]
    pub compose_filename: String,
    /// Compose YAML content.
    #[serde(default)]
    pub compose_yaml: String,
    /// Selected env file ids.
    #[serde(default)]
    pub selected_env_ids: Option<Vec<String>>,
}

/// Live service status row from `docker compose ps`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    /// Whether `docker compose ps` succeeded.
    pub ok: bool,
    /// Raw compose ps rows.
    pub services: Vec<serde_json::Value>,
    /// Error text when the command failed.
    pub error: Option<String>,
}

/// One folder or file inside a project's working directory on a host.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileEntry {
    /// File or folder name without any directory prefix.
    pub name: String,
    /// Path relative to the project working directory using `/` separators.
    pub path: String,
    /// True when the entry is (or links to) a directory.
    pub is_dir: bool,
    /// True when the entry itself is a symbolic link.
    pub is_symlink: bool,
    /// File size in bytes (`0` for directories).
    pub size: u64,
    /// Last modification time as Unix epoch milliseconds.
    pub modified_at: Option<i64>,
}

/// Directory listing inside a project's working directory on a host.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileListing {
    /// Resolved absolute path that was listed on the host.
    pub resolved_path: String,
    /// Relative path that was listed (empty string for the working directory root).
    pub path: String,
    /// False when the folder does not exist on the host yet.
    pub exists: bool,
    /// Folder and file entries sorted folders first.
    pub entries: Vec<ProjectFileEntry>,
}

/// Bounded, read-only text preview of one project file on a host.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFilePreview {
    /// File name.
    pub name: String,
    /// Path relative to the project working directory.
    pub path: String,
    /// UTF-8 text contents when the file is textual; empty for binary files.
    pub content: String,
    /// True when the file looks binary and has no text preview.
    pub binary: bool,
    /// True when only the leading bytes of a larger file are included.
    pub truncated: bool,
    /// Full size of the file in bytes.
    pub size: u64,
}

/// Result of a project working-directory mutation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileMutationResult {
    /// Relative paths affected by the operation.
    pub paths: Vec<String>,
    /// Short success summary for the UI.
    pub message: String,
}

/// Local filesystem paths prepared for native drag-out to this PC.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileDragOut {
    /// Absolute local paths that the desktop can drop as real files or folders.
    pub local_paths: Vec<String>,
    /// Absolute local path of the preview icon used by native drag-out.
    pub icon_path: String,
}

/// A managed or discovered compose stack on a host.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackInfo {
    /// Managed stack id when the stack is stored by DeployDev.
    pub id: Option<String>,
    /// Display name.
    pub name: String,
    /// Compose project name passed to `-p`.
    pub project_name: String,
    /// Whether this stack is managed by DeployDev.
    pub managed: bool,
    /// Live status text from `docker compose ls`.
    pub status: String,
    /// Config files reported by Docker.
    pub config_files: String,
    /// Working directory for managed stacks.
    pub work_dir: Option<String>,
    /// Compose YAML for managed stacks.
    pub compose_yaml: Option<String>,
    /// Env file content for managed stacks.
    pub env_content: Option<String>,
    /// Compose file name for managed stacks.
    pub compose_filename: Option<String>,
    /// Host id.
    pub host_id: String,
}

/// Input payload for creating or updating a managed stack.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackInput {
    /// Existing stack id when editing.
    #[serde(default)]
    pub id: Option<String>,
    /// Target host id.
    pub host_id: String,
    /// Display name.
    pub name: String,
    /// Compose project name; generated from the name when empty.
    #[serde(default)]
    pub project_name: String,
    /// Working directory; defaults to `<baseDir>/stacks/<projectName>` when empty.
    #[serde(default)]
    pub work_dir: String,
    /// Compose file name; defaults to `docker-compose.yml` when empty.
    #[serde(default)]
    pub compose_filename: String,
    /// Compose YAML content.
    pub compose_yaml: String,
    /// Optional `.env` content written next to the compose file.
    #[serde(default)]
    pub env_content: String,
}

/// Result of a stack compose operation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackRunResult {
    /// True when the compose command exited with zero.
    pub ok: bool,
    /// Captured output.
    pub log: String,
    /// Process exit code.
    pub exit_code: i32,
}

/// Returns the default color theme key for settings without a stored theme.
///
/// @returns {String} Default theme key (`dark`).
fn default_theme() -> String {
    "dark".into()
}

/// Returns the default interface language for settings without a stored language.
///
/// @returns {String} Default language code (`en`).
fn default_language() -> String {
    "en".into()
}

/// Persisted application settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// Base directory on hosts where managed compose files are written.
    pub base_dir: String,
    /// Polling interval in milliseconds for live stats.
    pub poll_interval: u32,
    /// Accent color key.
    pub accent: String,
    /// Color theme key (`dark` or `light`).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Interface language code (`en` or `ar`).
    #[serde(default = "default_language")]
    pub language: String,
    /// Number of log lines requested when following logs.
    pub log_lines: u32,
    /// Require confirmation for destructive actions.
    pub confirm_destructive: bool,
}

impl Default for AppSettings {
    /// Returns sensible defaults for a fresh installation.
    ///
    /// @returns {AppSettings} Default settings.
    fn default() -> Self {
        Self {
            base_dir: "~/deploydev".into(),
            poll_interval: 5000,
            accent: "cyan".into(),
            theme: "dark".into(),
            language: "en".into(),
            log_lines: 300,
            confirm_destructive: true,
        }
    }
}
