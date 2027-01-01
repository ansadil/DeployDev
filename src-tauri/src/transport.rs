//! Host transport layer: local Docker CLI and SSH execution.
//!
//! Provides one abstraction for running Docker commands either on the local
//! machine (spawning the `docker` CLI) or on a remote host over SSH (russh).
//! Supports streamed output through Tauri channels, cooperative cancellation
//! tokens, SFTP file transfer and trust-on-first-use SSH host key pinning.
//! File manager helpers create, rename, delete and recursively copy paths on
//! local hosts or remote hosts over SSH/SFTP.
//!
//! @module transport
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2027-01-01T13:45:00Z
//!
//! @changelog
//!   - 2027-01-01T13:45:00Z | by AI Agent | Added local and SSH/SFTP mkdir, rename, recursive delete and recursive upload/download helpers for the project file manager
//!   - 2026-12-31T06:58:20Z | by AI Agent | Added local and SFTP directory listing plus bounded file prefix reads for the project working directory browser
//!   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Added binary SFTP upload/download and remote cleanup helpers for Docker image archive import and export
//!   - 2026-12-30T23:09:00Z | by Eng.Adel Agent | Added pooled reusable SSH sessions with channel limits, automatic stale-session reconnect and host-change invalidation so remote Docker commands stop reconnecting every call
//!   - 2026-12-30T23:00:30Z | by Eng.Adel Agent | Increased SSH timeouts to 20s TCP connect and 30s handshake/authentication for slow or distant hosts
//!   - 2026-12-30T22:54:37Z | by Eng.Adel Agent | Boxed russh handshake/auth/channel futures and SSH exec futures to prevent release-build stack overflows in command handlers
//!   - 2026-12-30T22:32:46Z | by Eng.Adel Agent | Added bounded TCP connect, handshake and auth timeouts plus keepalive to SSH connections so unreachable hosts fail fast
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added local and SSH exec transports with streaming, cancellation, host key pinning and SFTP file sync

use crate::error::AppError;
use crate::models::LogChunk;
use russh::client;
use russh::keys::{decode_secret_key, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::ChannelMsg;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{OpenFlags, StatusCode};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Mutex as AsyncMutex, OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

/// Resolved connection configuration for one Docker host.
#[derive(Debug, Clone)]
pub struct HostRuntime {
    /// Host identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Connection kind: `local` or `ssh`.
    pub kind: String,
    /// Optional `-H` Docker endpoint override for local connections.
    pub docker_host: Option<String>,
    /// SSH hostname or IP.
    pub ssh_host: Option<String>,
    /// SSH port.
    pub ssh_port: Option<u16>,
    /// SSH user.
    pub ssh_user: Option<String>,
    /// SSH auth method: `password` or `key`.
    pub auth_type: Option<String>,
    /// Trusted SSH host key fingerprint.
    pub fingerprint: Option<String>,
    /// Decrypted SSH password (never serialized).
    pub password: Option<String>,
    /// Decrypted SSH private key (never serialized).
    pub private_key: Option<String>,
    /// Decrypted private key passphrase (never serialized).
    pub passphrase: Option<String>,
}

/// Captured result of a command execution.
#[derive(Debug, Clone, Default)]
pub struct ExecResult {
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
    /// Process exit code (`-1` when unavailable or cancelled).
    pub exit_code: i32,
}

/// SSH client handler that pins and records the server host key.
struct SshHandler {
    /// Fingerprint trusted from a previous successful connection.
    expected: Option<String>,
    /// Fingerprint presented during this handshake.
    presented: Arc<Mutex<Option<String>>>,
    /// Set when the presented key does not match the trusted fingerprint.
    mismatch: Arc<AtomicBool>,
}

impl client::Handler for SshHandler {
    type Error = russh::Error;

    /// Verifies the server key against the pinned SHA-256 fingerprint.
    ///
    /// @param {PublicKeyOrCertificate} server_public_key - Host key presented by the server.
    /// @returns {Promise<boolean>} True when the key is accepted.
    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = fingerprint_of(server_public_key);
        *self.presented.lock().unwrap() = if fp.is_empty() { None } else { Some(fp.clone()) };
        if let Some(expected) = &self.expected {
            if !expected.is_empty() && expected != &fp {
                self.mismatch.store(true, Ordering::SeqCst);
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Computes a stable SHA-256 fingerprint for an SSH public key.
///
/// @private
/// @param {PublicKeyOrCertificate} key - Server host key.
/// @returns {string} Fingerprint formatted as `SHA256:<hex>`.
fn fingerprint_of(key: &PublicKeyOrCertificate) -> String {
    match key.public_key().to_openssh() {
        Ok(text) => format!("SHA256:{}", hex::encode(Sha256::digest(text.as_bytes()))),
        Err(_) => String::new(),
    }
}

/// Returns the current user's home directory on the local machine.
///
/// @returns {PathBuf} Home directory path.
pub fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Expands a leading `~` in a local filesystem path.
///
/// @param {string} path - Path that may start with `~` or `~/`.
/// @returns {PathBuf} Expanded local path.
pub fn expand_local_path(path: &str) -> PathBuf {
    let p = path.trim();
    if p == "~" {
        return home_dir();
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(p)
}

/// Escapes a value for safe use in a POSIX remote shell command.
///
/// @private
/// @param {string} value - Raw argument text.
/// @returns {string} Shell-escaped argument.
fn sh_escape(value: &str) -> String {
    shell_escape::escape(Cow::Borrowed(value)).into_owned()
}

/// Escapes a path for a remote shell while keeping `~` expansion working.
///
/// @private
/// @param {string} path - Remote path that may start with `~/`.
/// @returns {string} Shell-safe path expression.
fn sh_path(path: &str) -> String {
    let p = path.trim();
    if p == "~" {
        "\"$HOME\"".to_string()
    } else if let Some(rest) = p.strip_prefix("~/") {
        format!("\"$HOME\"/{}", sh_escape(rest))
    } else {
        sh_escape(p)
    }
}

/// Builds the Docker CLI argument list including an optional local `-H` endpoint.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments after `docker`.
/// @returns {string[]} Complete argument list.
fn cli_args(rt: &HostRuntime, args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if rt.kind == "local" {
        if let Some(host) = &rt.docker_host {
            if !host.trim().is_empty() {
                out.push("-H".into());
                out.push(host.clone());
            }
        }
    }
    out.extend(args.iter().cloned());
    out
}

/// Builds the full shell command string executed on a remote SSH host.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments.
/// @param {Option<string>} cwd - Optional working directory to `cd` into first.
/// @returns {string} Shell command string.
fn ssh_command(rt: &HostRuntime, args: &[String], cwd: Option<&str>) -> String {
    let cli = cli_args(rt, args);
    let joined = cli.iter().map(|a| sh_escape(a)).collect::<Vec<_>>().join(" ");
    let command = format!("docker {joined}");
    match cwd {
        Some(dir) if !dir.trim().is_empty() => format!("cd {} && {}", sh_path(dir), command),
        _ => command,
    }
}

/// Maximum time to wait for the TCP connection to an SSH host.
const SSH_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Maximum time to wait for the SSH key exchange to finish.
const SSH_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
/// Maximum time to wait for SSH authentication to finish.
const SSH_AUTH_TIMEOUT: Duration = Duration::from_secs(30);
/// Maximum number of concurrent SSH channels multiplexed on one pooled session.
const SSH_MAX_CHANNELS: usize = 8;
/// Idle time after which a pooled SSH session is discarded.
const SSH_POOL_IDLE: Duration = Duration::from_secs(300);
/// How long a failed SSH connection attempt is reused by waiting callers.
const SSH_FAILURE_BACKOFF: Duration = Duration::from_secs(3);

/// Opens a TCP connection to an SSH host with a bounded timeout.
///
/// @private
/// @param {string} host - SSH hostname or IP address.
/// @param {u16} port - SSH port.
/// @returns {Promise<TcpStream>} Connected socket with Nagle disabled.
/// @throws {AppError} When the connection fails or exceeds [`SSH_CONNECT_TIMEOUT`].
async fn ssh_tcp_connect(host: &str, port: u16) -> Result<tokio::net::TcpStream, AppError> {
    match tokio::time::timeout(
        SSH_CONNECT_TIMEOUT,
        tokio::net::TcpStream::connect((host, port)),
    )
    .await
    {
        Ok(Ok(stream)) => {
            let _ = stream.set_nodelay(true);
            Ok(stream)
        }
        Ok(Err(e)) => Err(AppError::Message(format!("SSH connection to {host}:{port} failed: {e}"))),
        Err(_) => Err(AppError::Message(format!(
            "SSH connection to {host}:{port} timed out after {}s — the host did not respond. Check that the server is online and port {port} is open in its firewall.",
            SSH_CONNECT_TIMEOUT.as_secs()
        ))),
    }
}

/// Builds the timeout error message for an SSH handshake or authentication phase.
///
/// @private
/// @param {string} phase - Phase label such as `handshake` or `authentication`.
/// @param {string} host - SSH hostname or IP address.
/// @param {u16} port - SSH port.
/// @param {Duration} timeout - Timeout that elapsed.
/// @returns {AppError} User-facing timeout error.
fn ssh_timeout_error(phase: &str, host: &str, port: u16, timeout: Duration) -> AppError {
    AppError::Message(format!(
        "SSH {phase} with {host}:{port} timed out after {}s",
        timeout.as_secs()
    ))
}

/// Connects and authenticates an SSH session, capturing the presented host key.
///
/// The TCP connect, key exchange and authentication phases are each bounded by
/// a timeout so unreachable or silently dropping hosts fail fast instead of
/// hanging until the operating system's TCP timeout.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration with decrypted credentials.
/// @returns {Promise<[Handle, Option<string>]>} Authenticated session and presented fingerprint.
/// @throws {AppError} When the connection fails, times out or is rejected.
async fn ssh_connect_inner(
    rt: &HostRuntime,
) -> Result<(client::Handle<SshHandler>, Option<String>), AppError> {
    let host = rt
        .ssh_host
        .clone()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::Message("SSH host is not configured for this host".into()))?;
    let port = rt.ssh_port.unwrap_or(22);
    let user = rt
        .ssh_user
        .clone()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::Message("SSH user is not configured for this host".into()))?;

    let expected = rt.fingerprint.clone().filter(|s| !s.is_empty());
    let presented = Arc::new(Mutex::new(None));
    let mismatch = Arc::new(AtomicBool::new(false));
    let handler = SshHandler {
        expected,
        presented: presented.clone(),
        mismatch: mismatch.clone(),
    };
    let mut config = client::Config::default();
    config.inactivity_timeout = Some(Duration::from_secs(120));
    config.keepalive_interval = Some(Duration::from_secs(30));
    config.keepalive_max = 3;
    let config = Arc::new(config);

    let socket = ssh_tcp_connect(&host, port).await?;
    // Box the russh handshake future: its state machine is large, and keeping
    // it inline inflates every parent command future enough to overflow the
    // 2 MB Tokio worker stack in release builds.
    let handshake = Box::pin(client::connect_stream(config, socket, handler));
    let mut session = tokio::time::timeout(SSH_HANDSHAKE_TIMEOUT, handshake)
        .await
    .map_err(|_| ssh_timeout_error("handshake", &host, port, SSH_HANDSHAKE_TIMEOUT))?
    .map_err(|e| {
        if mismatch.load(Ordering::SeqCst) {
            AppError::Message(
                "SSH host key fingerprint does not match the trusted fingerprint for this host. If the server key changed legitimately, remove and re-add the host.".into(),
            )
        } else {
            AppError::Message(format!("SSH connection to {host}:{port} failed: {e}"))
        }
    })?;

    let auth_type = rt.auth_type.clone().unwrap_or_else(|| "password".into());
    match auth_type.as_str() {
        "password" => {
            let password = rt
                .password
                .clone()
                .ok_or_else(|| AppError::Message("No SSH password is stored for this host".into()))?;
            let res = tokio::time::timeout(
                SSH_AUTH_TIMEOUT,
                Box::pin(session.authenticate_password(user.clone(), password)),
            )
            .await
            .map_err(|_| ssh_timeout_error("authentication", &host, port, SSH_AUTH_TIMEOUT))?
            .map_err(|e| AppError::Message(format!("SSH password authentication failed: {e}")))?;
            if !res.success() {
                return Err(AppError::Message("SSH password authentication was rejected".into()));
            }
        }
        "key" => {
            let key_text = rt
                .private_key
                .clone()
                .ok_or_else(|| AppError::Message("No SSH private key is stored for this host".into()))?;
            let pass = rt.passphrase.as_deref().filter(|s| !s.is_empty());
            let key = decode_secret_key(&key_text, pass)
                .map_err(|e| AppError::Message(format!("Invalid SSH private key or passphrase: {e}")))?;
            let hash_alg = tokio::time::timeout(
                SSH_AUTH_TIMEOUT,
                Box::pin(session.best_supported_rsa_hash()),
            )
            .await
            .map_err(|_| ssh_timeout_error("handshake", &host, port, SSH_AUTH_TIMEOUT))?
            .map_err(|e| AppError::Message(format!("SSH handshake failed: {e}")))?
            .flatten();
            let res = tokio::time::timeout(
                SSH_AUTH_TIMEOUT,
                Box::pin(session.authenticate_publickey(
                    user.clone(),
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg),
                )),
            )
            .await
            .map_err(|_| ssh_timeout_error("authentication", &host, port, SSH_AUTH_TIMEOUT))?
            .map_err(|e| AppError::Message(format!("SSH key authentication failed: {e}")))?;
            if !res.success() {
                return Err(AppError::Message("SSH key authentication was rejected".into()));
            }
        }
        other => return Err(AppError::Message(format!("Unsupported SSH auth type: {other}"))),
    }

    let fp = presented.lock().unwrap().clone();
    Ok((session, fp))
}

/// A cached authenticated SSH session kept alive for reuse.
struct CachedSsh {
    /// Active SSH session handle shared by multiplexed commands.
    handle: Arc<client::Handle<SshHandler>>,
    /// Host key fingerprint captured during the handshake.
    fingerprint: Option<String>,
    /// Limits concurrent channels multiplexed over this session.
    semaphore: Arc<Semaphore>,
    /// Last time this session was handed out to a command.
    last_used: Instant,
}

/// Per-connection pool slot holding a cached session or its recent failure.
#[derive(Default)]
struct SshSlot {
    /// Cached authenticated session, when connected.
    session: Option<CachedSsh>,
    /// Recent connection failure reused by concurrent waiters.
    failure: Option<(Instant, String)>,
}

/// Result of resolving an SSH session from the pool.
struct PooledSsh {
    /// Active SSH session handle shared by multiplexed commands.
    handle: Arc<client::Handle<SshHandler>>,
    /// Host key fingerprint captured during the handshake.
    fingerprint: Option<String>,
    /// Semaphore limiting concurrent channels on this session.
    semaphore: Arc<Semaphore>,
    /// Whether the handle was reused from the pool rather than freshly connected.
    reused: bool,
}

/// An SSH channel lease holding one concurrency permit for the session.
struct SshLease {
    /// Active SSH session handle shared by multiplexed commands.
    handle: Arc<client::Handle<SshHandler>>,
    /// Whether the handle was reused from the pool rather than freshly connected.
    reused: bool,
    /// Permit released when the command or channel finishes.
    _permit: OwnedSemaphorePermit,
}

/// Returns the process-wide pool of SSH sessions keyed by connection identity.
///
/// @returns {Mutex<HashMap<string, Arc<AsyncMutex<SshSlot>>>>} Shared session pool.
fn ssh_pool() -> &'static Mutex<HashMap<String, Arc<AsyncMutex<SshSlot>>>> {
    static POOL: OnceLock<Mutex<HashMap<String, Arc<AsyncMutex<SshSlot>>>>> = OnceLock::new();
    POOL.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Builds a stable pool key for a host connection including credential and pin state.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {string} Pool key; changes when host, credentials or pinned key change.
fn ssh_pool_key(rt: &HostRuntime) -> String {
    let mut hasher = Sha256::new();
    hasher.update(rt.password.as_deref().unwrap_or("").as_bytes());
    hasher.update([0u8]);
    hasher.update(rt.private_key.as_deref().unwrap_or("").as_bytes());
    hasher.update([0u8]);
    hasher.update(rt.passphrase.as_deref().unwrap_or("").as_bytes());
    let credentials = hex::encode(hasher.finalize());
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        rt.id,
        rt.kind,
        rt.ssh_host.as_deref().unwrap_or(""),
        rt.ssh_port.unwrap_or(22),
        rt.ssh_user.as_deref().unwrap_or(""),
        rt.auth_type.as_deref().unwrap_or(""),
        rt.fingerprint.as_deref().unwrap_or(""),
        credentials
    )
}

/// Drops closed, idle or expired pool slots that no caller is currently using.
///
/// @private
/// @param {HashMap<string, Arc<AsyncMutex<SshSlot>>>} map - Pool map to prune in place.
/// @returns {void}
fn prune_ssh_pool(map: &mut HashMap<String, Arc<AsyncMutex<SshSlot>>>) {
    map.retain(|_, slot| {
        if Arc::strong_count(slot) > 1 {
            return true;
        }
        match slot.try_lock() {
            Ok(guard) => match &guard.session {
                Some(cached) => {
                    !cached.handle.is_closed() && cached.last_used.elapsed() < SSH_POOL_IDLE
                }
                None => guard
                    .failure
                    .as_ref()
                    .map(|(at, _)| at.elapsed() < SSH_FAILURE_BACKOFF)
                    .unwrap_or(false),
            },
            Err(_) => true,
        }
    });
}

/// Returns the pool slot for a host, creating it when missing.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {Result<Arc<AsyncMutex<SshSlot>>, AppError>} Shared slot for the connection.
fn ssh_slot(rt: &HostRuntime) -> Result<Arc<AsyncMutex<SshSlot>>, AppError> {
    let key = ssh_pool_key(rt);
    let mut map = ssh_pool()
        .lock()
        .map_err(|_| AppError::Message("SSH pool lock poisoned".into()))?;
    prune_ssh_pool(&mut map);
    Ok(map
        .entry(key)
        .or_insert_with(|| Arc::new(AsyncMutex::new(SshSlot::default())))
        .clone())
}

/// Forgets every pooled SSH session belonging to one host id.
///
/// Called after editing or deleting a host so stale credentials or endpoints are
/// never reused for subsequent commands.
///
/// @param {string} host_id - Host identifier.
/// @returns {void}
pub fn invalidate_host(host_id: &str) {
    let prefix = format!("{host_id}|");
    if let Ok(mut map) = ssh_pool().lock() {
        map.retain(|key, _| !key.starts_with(&prefix));
    }
}

/// Removes the cached session for a runtime after a connection-level failure.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {Promise<void>} Resolves after the slot is cleared.
async fn invalidate_ssh(rt: &HostRuntime) {
    let key = ssh_pool_key(rt);
    let slot = match ssh_pool().lock() {
        Ok(map) => map.get(&key).cloned(),
        Err(_) => None,
    };
    if let Some(slot) = slot {
        let mut guard = slot.lock().await;
        guard.session = None;
    }
}

/// Reuses a pooled SSH session or opens and authenticates a new one.
///
/// Concurrent callers for the same connection wait on one handshake instead of
/// each opening their own SSH connection. A recent failure is returned to
/// waiting callers briefly so an unreachable host does not trigger a storm of
/// repeated connection attempts.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration with decrypted credentials.
/// @returns {Promise<PooledSsh>} Session handle, fingerprint and channel semaphore.
/// @throws {AppError} When connecting or authenticating fails.
async fn ssh_pooled(rt: &HostRuntime) -> Result<PooledSsh, AppError> {
    let slot = ssh_slot(rt)?;
    let mut guard = slot.lock().await;
    if let Some(cached) = guard.session.as_mut() {
        if !cached.handle.is_closed() && cached.last_used.elapsed() < SSH_POOL_IDLE {
            cached.last_used = Instant::now();
            return Ok(PooledSsh {
                handle: cached.handle.clone(),
                fingerprint: cached.fingerprint.clone(),
                semaphore: cached.semaphore.clone(),
                reused: true,
            });
        }
        guard.session = None;
    }
    if let Some((at, message)) = guard.failure.as_ref() {
        if at.elapsed() < SSH_FAILURE_BACKOFF {
            return Err(AppError::Message(message.clone()));
        }
        guard.failure = None;
    }
    match Box::pin(ssh_connect_inner(rt)).await {
        Ok((handle, fingerprint)) => {
            let semaphore = Arc::new(Semaphore::new(SSH_MAX_CHANNELS));
            let handle = Arc::new(handle);
            guard.session = Some(CachedSsh {
                handle: handle.clone(),
                fingerprint: fingerprint.clone(),
                semaphore: semaphore.clone(),
                last_used: Instant::now(),
            });
            Ok(PooledSsh { handle, fingerprint, semaphore, reused: false })
        }
        Err(e) => {
            guard.failure = Some((Instant::now(), e.to_string()));
            Err(e)
        }
    }
}

/// Resolves a pooled SSH session and reserves one channel slot on it.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {Promise<SshLease>} Session handle plus concurrency permit.
/// @throws {AppError} When the session cannot be established.
async fn ssh_lease(rt: &HostRuntime) -> Result<SshLease, AppError> {
    let pooled = ssh_pooled(rt).await?;
    let permit = pooled
        .semaphore
        .acquire_owned()
        .await
        .map_err(|_| AppError::Message("SSH session closed before a channel could be opened".into()))?;
    Ok(SshLease { handle: pooled.handle, reused: pooled.reused, _permit: permit })
}

/// Connects to a host purely to read the presented SSH host key fingerprint.
///
/// Uses the pooled session so an immediately following command (such as the
/// Docker version probe in host testing) reuses the same SSH connection.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @returns {Promise<Option<string>>} Fingerprint for SSH hosts, `None` for local hosts.
pub async fn ssh_fingerprint(rt: &HostRuntime) -> Result<Option<String>, AppError> {
    if rt.kind != "ssh" {
        return Ok(None);
    }
    let pooled = ssh_pooled(rt).await?;
    Ok(pooled.fingerprint)
}

/// Runs a captured command over an existing SSH session.
///
/// @private
/// @param {Handle} session - Authenticated SSH session.
/// @param {string} command - Shell command string.
/// @returns {Promise<ExecResult>} Captured output and exit code.
async fn ssh_exec_capture(
    session: &client::Handle<SshHandler>,
    command: &str,
) -> Result<ExecResult, AppError> {
    let mut chan = session
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.exec(true, command)
        .await
        .map_err(|e| AppError::Message(format!("SSH exec error: {e}")))?;
    let mut result = ExecResult { exit_code: -1, ..Default::default() };
    while let Some(msg) = chan.wait().await {
        match msg {
            ChannelMsg::Data { ref data } => {
                result.stdout.push_str(&String::from_utf8_lossy(data));
            }
            ChannelMsg::ExtendedData { ref data, .. } => {
                result.stderr.push_str(&String::from_utf8_lossy(data));
            }
            ChannelMsg::ExitStatus { exit_status } => {
                result.exit_code = exit_status as i32;
            }
            _ => {}
        }
    }
    Ok(result)
}

/// Executes a Docker CLI command on the host with optional streaming and cancellation.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments after `docker`.
/// @param {Option<string>} cwd - Working directory on the target host.
/// @param {Option<Channel>} channel - Optional channel receiving streamed output.
/// @param {CancellationToken} cancel - Token used to abort the command.
/// @returns {Promise<ExecResult>} Captured output, exit code and streaming side effects.
pub async fn exec(
    rt: &HostRuntime,
    args: &[String],
    cwd: Option<&str>,
    channel: Option<&Channel<LogChunk>>,
    cancel: &CancellationToken,
) -> Result<ExecResult, AppError> {
    if rt.kind == "local" {
        Box::pin(exec_local(rt, args, cwd, channel, cancel)).await
    } else {
        Box::pin(exec_ssh(rt, args, cwd, channel, cancel)).await
    }
}

/// Executes a Docker CLI command locally via `tokio::process`.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments.
/// @param {Option<string>} cwd - Local working directory.
/// @param {Option<Channel>} channel - Optional streaming channel.
/// @param {CancellationToken} cancel - Cancellation token.
/// @returns {Promise<ExecResult>} Captured output and exit code.
async fn exec_local(
    rt: &HostRuntime,
    args: &[String],
    cwd: Option<&str>,
    channel: Option<&Channel<LogChunk>>,
    cancel: &CancellationToken,
) -> Result<ExecResult, AppError> {
    let mut cmd = tokio::process::Command::new("docker");
    cmd.args(cli_args(rt, args))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        if !dir.trim().is_empty() {
            cmd.current_dir(expand_local_path(dir));
        }
    }
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| {
        AppError::Message(format!(
            "Could not start the local docker CLI. Make sure Docker is installed and on PATH ({e})"
        ))
    })?;
    let mut out_pipe = child.stdout.take().ok_or_else(|| AppError::Message("Missing stdout pipe".into()))?;
    let mut err_pipe = child.stderr.take().ok_or_else(|| AppError::Message("Missing stderr pipe".into()))?;

    let out_channel = channel.cloned();
    let out_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match out_pipe.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(ch) = &out_channel {
                        let _ = ch.send(LogChunk {
                            stream: "stdout".into(),
                            data: String::from_utf8_lossy(&chunk[..n]).into_owned(),
                        });
                    }
                }
            }
        }
        buf
    });
    let err_channel = channel.cloned();
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match err_pipe.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(ch) = &err_channel {
                        let _ = ch.send(LogChunk {
                            stream: "stderr".into(),
                            data: String::from_utf8_lossy(&chunk[..n]).into_owned(),
                        });
                    }
                }
            }
        }
        buf
    });

    let exit_code = tokio::select! {
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            -1
        }
        status = child.wait() => status.ok().and_then(|s| s.code()).unwrap_or(-1),
    };
    let out_buf = out_task.await.unwrap_or_default();
    let err_buf = err_task.await.unwrap_or_default();
    Ok(ExecResult {
        stdout: String::from_utf8_lossy(&out_buf).into_owned(),
        stderr: String::from_utf8_lossy(&err_buf).into_owned(),
        exit_code,
    })
}

/// Executes a Docker CLI command on a remote host over SSH.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments.
/// @param {Option<string>} cwd - Remote working directory.
/// @param {Option<Channel>} channel - Optional streaming channel.
/// @param {CancellationToken} cancel - Cancellation token.
/// @returns {Promise<ExecResult>} Captured output and exit code.
async fn exec_ssh(
    rt: &HostRuntime,
    args: &[String],
    cwd: Option<&str>,
    channel: Option<&Channel<LogChunk>>,
    cancel: &CancellationToken,
) -> Result<ExecResult, AppError> {
    let command = ssh_command(rt, args, cwd);
    for attempt in 0..2 {
        let lease = ssh_lease(rt).await?;
        let opened = Box::pin(lease.handle.channel_open_session()).await;
        let mut chan = match opened {
            Ok(chan) => chan,
            Err(e) => {
                let reused = lease.reused;
                drop(lease);
                if attempt == 0 && reused {
                    // The cached connection may have been closed by the server.
                    invalidate_ssh(rt).await;
                    continue;
                }
                return Err(AppError::Message(format!("SSH channel error: {e}")));
            }
        };
        if let Err(e) = Box::pin(chan.exec(true, command.clone())).await {
            let reused = lease.reused;
            drop(lease);
            if attempt == 0 && reused {
                invalidate_ssh(rt).await;
                continue;
            }
            return Err(AppError::Message(format!("SSH exec error: {e}")));
        }

        let mut stdout = String::new();
        let mut stderr = String::new();
        let mut exit_code = -1;
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = chan.close().await;
                    return Ok(ExecResult { stdout, stderr, exit_code: -1 });
                }
                msg = chan.wait() => match msg {
                    Some(ChannelMsg::Data { ref data }) => {
                        let text = String::from_utf8_lossy(data).into_owned();
                        if let Some(ch) = channel {
                            let _ = ch.send(LogChunk { stream: "stdout".into(), data: text.clone() });
                        }
                        stdout.push_str(&text);
                    }
                    Some(ChannelMsg::ExtendedData { ref data, .. }) => {
                        let text = String::from_utf8_lossy(data).into_owned();
                        if let Some(ch) = channel {
                            let _ = ch.send(LogChunk { stream: "stderr".into(), data: text.clone() });
                        }
                        stderr.push_str(&text);
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => {
                        exit_code = exit_status as i32;
                    }
                    Some(ChannelMsg::Close) | None => break,
                    _ => {}
                }
            }
        }
        return Ok(ExecResult { stdout, stderr, exit_code });
    }
    Err(AppError::Message("SSH command failed after reconnecting".into()))
}

/// Runs a command without streaming and returns trimmed stdout on success.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string[]} args - Docker CLI arguments.
/// @param {Option<string>} cwd - Optional working directory.
/// @returns {Promise<string>} Trimmed stdout.
/// @throws {AppError} When the command exits non-zero.
pub async fn docker(
    rt: &HostRuntime,
    args: &[String],
    cwd: Option<&str>,
) -> Result<String, AppError> {
    let res = exec(rt, args, cwd, None, &CancellationToken::new()).await?;
    if res.exit_code == 0 {
        Ok(res.stdout.trim().to_string())
    } else {
        let detail = if res.stderr.trim().is_empty() { res.stdout.trim() } else { res.stderr.trim() };
        Err(AppError::Message(format!(
            "Docker command failed (exit {}): {}",
            res.exit_code,
            detail.chars().take(600).collect::<String>()
        )))
    }
}

/// Parses newline-delimited JSON objects emitted by Docker CLI `--format json`.
///
/// @param {string} text - Command output.
/// @returns {Value[]} Parsed JSON values, skipping blank or malformed lines.
pub fn parse_json_lines(text: &str) -> Vec<serde_json::Value> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .collect()
}

/// Parses either a JSON array or newline-delimited JSON output.
///
/// @param {string} text - Command output from compose or Docker.
/// @returns {Value[]} Parsed rows.
pub fn parse_json_rows(text: &str) -> Vec<serde_json::Value> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        match value {
            serde_json::Value::Array(items) => return items,
            serde_json::Value::Object(_) => return vec![value],
            _ => {}
        }
    }
    parse_json_lines(trimmed)
}

/// Joins a remote directory and relative file name using POSIX separators.
///
/// @private
/// @param {string} dir - Remote directory path.
/// @param {string} name - File name.
/// @returns {string} Joined remote path.
fn join_remote(dir: &str, name: &str) -> String {
    format!("{}/{}", dir.trim_end_matches('/'), name.trim_start_matches('/'))
}

/// Returns the parent portion of a remote path.
///
/// @private
/// @param {string} path - Remote path.
/// @returns {string} Parent directory, or `/` when none remains.
fn parent_remote(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(idx) => path[..idx].to_string(),
        None => ".".to_string(),
    }
}

/// Writes several files to the target host (local filesystem or SFTP).
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {Array<[string, string]>} files - Pairs of absolute/`~` path and text content.
/// @returns {Promise<void>} Resolves when every file is written.
pub async fn write_files(rt: &HostRuntime, files: &[(String, String)]) -> Result<(), AppError> {
    if rt.kind == "local" {
        for (path, content) in files {
            let target = expand_local_path(path);
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent).await.map_err(AppError::Io)?;
            }
            tokio::fs::write(&target, content).await.map_err(AppError::Io)?;
        }
        return Ok(());
    }

    let lease = ssh_lease(rt).await?;
    let session = &lease.handle;
    let needs_home = files.iter().any(|(p, _)| p.trim().starts_with('~'));
    let home = if needs_home {
        let res = ssh_exec_capture(session, "printf %s \"$HOME\"").await?;
        res.stdout.trim().to_string()
    } else {
        String::new()
    };
    let resolve = |p: &str| -> String {
        let t = p.trim();
        if t == "~" {
            home.clone()
        } else if let Some(rest) = t.strip_prefix("~/") {
            join_remote(&home, rest)
        } else {
            t.to_string()
        }
    };

    let mut dirs = std::collections::BTreeSet::new();
    let mut resolved = Vec::new();
    for (path, content) in files {
        let full = resolve(path);
        dirs.insert(parent_remote(&full));
        resolved.push((full, content.clone()));
    }
    let mkdir_cmd = format!(
        "mkdir -p {}",
        dirs.iter().map(|d| sh_path(d)).collect::<Vec<_>>().join(" ")
    );
    let mk = ssh_exec_capture(session, &mkdir_cmd).await?;
    if mk.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not create remote directory: {}",
            mk.stderr.trim()
        )));
    }

    let chan = session
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    for (full, content) in resolved {
        let mut file = sftp
            .open_with_flags(
                &full,
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
            )
            .await
            .map_err(|e| AppError::Message(format!("Could not open remote file {full}: {e}")))?;
        file.write_all(content.as_bytes())
            .await
            .map_err(|e| AppError::Message(format!("Could not write remote file {full}: {e}")))?;
        file.flush()
            .await
            .map_err(|e| AppError::Message(format!("Could not flush remote file {full}: {e}")))?;
        let _ = file.shutdown().await;
    }
    let _ = sftp.close().await;
    Ok(())
}

/// Reads a text file from the target host (local filesystem or SFTP).
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Absolute or `~` path to read.
/// @returns {Promise<string>} File contents.
pub async fn read_file(rt: &HostRuntime, path: &str) -> Result<String, AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        let text = tokio::fs::read_to_string(&target)
            .await
            .map_err(|e| AppError::Message(format!("Could not read {}: {e}", target.display())))?;
        return Ok(text);
    }
    let lease = ssh_lease(rt).await?;
    let session = &lease.handle;
    let mut full = path.trim().to_string();
    if full == "~" || full.starts_with("~/") {
        let home_res = ssh_exec_capture(session, "printf %s \"$HOME\"").await?;
        let home = home_res.stdout.trim().to_string();
        if full == "~" {
            full = home;
        } else {
            full = join_remote(&home, &full[2..]);
        }
    }
    let chan = session
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    let mut file = sftp
        .open_with_flags(&full, OpenFlags::READ)
        .await
        .map_err(|e| AppError::Message(format!("Could not open remote file {full}: {e}")))?;
    let mut buf = String::new();
    file.read_to_string(&mut buf)
        .await
        .map_err(|e| AppError::Message(format!("Could not read remote file {full}: {e}")))?;
    let _ = sftp.close().await;
    Ok(buf)
}

/// Uploads a local binary file to the target host (local copy or SSH SFTP).
///
/// Streams the file in 64 KiB chunks so Docker image archives of any size can
/// be imported on remote hosts without loading them into memory.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} local_path - Local source file path.
/// @param {string} remote_path - Destination path on the target host.
/// @returns {Promise<void>} Resolves when the whole file is written.
/// @throws {AppError} When the local file cannot be read or the remote write fails.
pub async fn upload_file(rt: &HostRuntime, local_path: &str, remote_path: &str) -> Result<(), AppError> {
    let local = expand_local_path(local_path);
    let remote = remote_path.trim();
    let mut reader = tokio::fs::File::open(&local)
        .await
        .map_err(|e| AppError::Message(format!("Could not open local file {}: {e}", local.display())))?;
    if rt.kind == "local" {
        let target = expand_local_path(remote);
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(AppError::Io)?;
        }
        tokio::fs::copy(&local, &target)
            .await
            .map_err(|e| AppError::Message(format!("Could not copy file to {}: {e}", target.display())))?;
        return Ok(());
    }
    let lease = ssh_lease(rt).await?;
    let chan = lease
        .handle
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    let mut file = sftp
        .open_with_flags(remote, OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE)
        .await
        .map_err(|e| AppError::Message(format!("Could not open remote file {remote}: {e}")))?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buf)
            .await
            .map_err(|e| AppError::Message(format!("Could not read local file: {e}")))?;
        if read == 0 {
            break;
        }
        file.write_all(&buf[..read])
            .await
            .map_err(|e| AppError::Message(format!("Could not upload to remote file {remote}: {e}")))?;
    }
    file.flush()
        .await
        .map_err(|e| AppError::Message(format!("Could not flush remote file {remote}: {e}")))?;
    let _ = file.shutdown().await;
    let _ = sftp.close().await;
    Ok(())
}

/// Downloads a remote binary file to the local machine (local copy or SSH SFTP).
///
/// Streams the remote file in 64 KiB chunks directly into the chosen local
/// destination so exported Docker image archives never pass through memory.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} remote_path - Source path on the target host.
/// @param {string} local_path - Local destination file path.
/// @returns {Promise<void>} Resolves when the file is fully written locally.
/// @throws {AppError} When the remote read or local write fails.
pub async fn download_file(rt: &HostRuntime, remote_path: &str, local_path: &str) -> Result<(), AppError> {
    let remote = remote_path.trim();
    let local = expand_local_path(local_path);
    if let Some(parent) = local.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await.map_err(AppError::Io)?;
        }
    }
    if rt.kind == "local" {
        let source = expand_local_path(remote);
        tokio::fs::copy(&source, &local)
            .await
            .map_err(|e| AppError::Message(format!("Could not copy {} to {}: {e}", source.display(), local.display())))?;
        return Ok(());
    }
    let lease = ssh_lease(rt).await?;
    let chan = lease
        .handle
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    let mut file = sftp
        .open_with_flags(remote, OpenFlags::READ)
        .await
        .map_err(|e| AppError::Message(format!("Could not open remote file {remote}: {e}")))?;
    let mut out = tokio::fs::File::create(&local)
        .await
        .map_err(|e| AppError::Message(format!("Could not create local file {}: {e}", local.display())))?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buf)
            .await
            .map_err(|e| AppError::Message(format!("Could not read remote file {remote}: {e}")))?;
        if read == 0 {
            break;
        }
        out.write_all(&buf[..read])
            .await
            .map_err(|e| AppError::Message(format!("Could not write local file {}: {e}", local.display())))?;
    }
    out.flush().await.map_err(AppError::Io)?;
    let _ = sftp.close().await;
    Ok(())
}

/// Deletes a file on the target host, ignoring missing files when requested.
///
/// Used to clean up temporary Docker image archives left on remote hosts after
/// import or export operations.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Path of the file to remove.
/// @returns {Promise<void>} Resolves when removed or already absent.
/// @throws {AppError} When deletion fails for reasons other than a missing file.
pub async fn remove_file(rt: &HostRuntime, path: &str) -> Result<(), AppError> {
    let target = expand_local_path(path);
    if rt.kind == "local" {
        match tokio::fs::remove_file(&target).await {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(AppError::Message(format!("Could not remove {}: {e}", target.display()))),
        }
    }
    let lease = ssh_lease(rt).await?;
    let command = format!("rm -f -- {}", sh_path(path));
    let res = ssh_exec_capture(&lease.handle, &command).await?;
    if res.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not remove remote file {path}: {}",
            res.stderr.trim()
        )));
    }
    Ok(())
}

/// One entry returned when listing a directory on a host.
#[derive(Debug, Clone)]
pub struct HostDirEntry {
    /// File or folder name without any directory prefix.
    pub name: String,
    /// True when the entry is (or links to) a directory.
    pub is_dir: bool,
    /// True when the entry itself is a symbolic link.
    pub is_symlink: bool,
    /// File size in bytes (`0` for directories).
    pub size: u64,
    /// Last modification time as Unix epoch milliseconds.
    pub modified_at: Option<i64>,
}

/// Directory listing returned by [`list_dir`].
#[derive(Debug, Clone)]
pub struct HostDirListing {
    /// Resolved directory path that was inspected on the host.
    pub resolved_path: String,
    /// False when the directory does not exist on the host yet.
    pub exists: bool,
    /// Sorted entries with folders first, then case-insensitive names.
    pub entries: Vec<HostDirEntry>,
}

/// Leading bytes of a file returned by [`read_file_prefix`].
#[derive(Debug, Clone)]
pub struct HostFileChunk {
    /// Bytes read from the start of the file.
    pub bytes: Vec<u8>,
    /// True when the file has more bytes than were requested.
    pub truncated: bool,
    /// Full file size in bytes when the host reported it.
    pub size: Option<u64>,
}

/// Converts a filesystem timestamp into Unix epoch milliseconds.
///
/// @private
/// @param {SystemTime} time - Timestamp reported by the host.
/// @returns {Option<i64>} Epoch milliseconds, or `None` for pre-epoch times.
fn system_time_millis(time: std::time::SystemTime) -> Option<i64> {
    time.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
}

/// Sorts directory entries with folders first and case-insensitive names.
///
/// @private
/// @param {HostDirEntry[]} entries - Entries to sort in place.
/// @returns {void}
fn sort_host_entries(entries: &mut [HostDirEntry]) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// Expands a leading `~` on a remote host using the session's `$HOME`.
///
/// @private
/// @param {Handle} session - Authenticated SSH session.
/// @param {string} path - Remote path that may start with `~` or `~/`.
/// @returns {Promise<string>} Absolute remote path.
/// @throws {AppError} When the remote home directory cannot be resolved.
async fn resolve_remote_path(session: &client::Handle<SshHandler>, path: &str) -> Result<String, AppError> {
    let trimmed = path.trim();
    if trimmed == "~" || trimmed.starts_with("~/") {
        let res = ssh_exec_capture(session, "printf %s \"$HOME\"").await?;
        let home = res.stdout.trim();
        if home.is_empty() {
            return Err(AppError::Message("Could not determine the remote home directory".into()));
        }
        if trimmed == "~" {
            return Ok(home.to_string());
        }
        return Ok(join_remote(home, &trimmed[2..]));
    }
    Ok(trimmed.to_string())
}

/// Lists one directory on a host through the local filesystem or SFTP.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Absolute, relative or `~` directory path.
/// @returns {Promise<HostDirListing>} Resolved path, existence flag and sorted entries.
/// @throws {AppError} When the host cannot be reached or the path is not a directory.
pub async fn list_dir(rt: &HostRuntime, path: &str) -> Result<HostDirListing, AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        let resolved = if target.is_absolute() {
            target.clone()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&target))
                .unwrap_or_else(|_| target.clone())
        };
        let display = resolved.display().to_string();
        match tokio::fs::metadata(&target).await {
            Ok(meta) if !meta.is_dir() => {
                return Err(AppError::Message(format!("{display} is not a directory")));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(HostDirListing {
                    resolved_path: display,
                    exists: false,
                    entries: Vec::new(),
                });
            }
            Err(e) => {
                return Err(AppError::Message(format!("Could not open directory {display}: {e}")));
            }
        }
        let mut reader = tokio::fs::read_dir(&target)
            .await
            .map_err(|e| AppError::Message(format!("Could not read directory {display}: {e}")))?;
        let mut entries = Vec::new();
        loop {
            let entry = match reader.next_entry().await {
                Ok(Some(entry)) => entry,
                Ok(None) => break,
                Err(e) => {
                    return Err(AppError::Message(format!("Could not read directory {display}: {e}")));
                }
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let full = entry.path();
            let link_meta = match tokio::fs::symlink_metadata(&full).await {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            let is_symlink = link_meta.file_type().is_symlink();
            let meta = if is_symlink {
                tokio::fs::metadata(&full).await.ok()
            } else {
                Some(link_meta)
            };
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = if is_dir {
                0
            } else {
                meta.as_ref().map(|m| m.len()).unwrap_or(0)
            };
            let modified_at = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(system_time_millis);
            entries.push(HostDirEntry {
                name,
                is_dir,
                is_symlink,
                size,
                modified_at,
            });
        }
        sort_host_entries(&mut entries);
        return Ok(HostDirListing {
            resolved_path: display,
            exists: true,
            entries,
        });
    }

    let lease = ssh_lease(rt).await?;
    let session = &lease.handle;
    let full = resolve_remote_path(session, path).await?;
    let chan = session
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    match sftp.metadata(full.as_str()).await {
        Ok(meta) if !meta.is_dir() => {
            let _ = sftp.close().await;
            return Err(AppError::Message(format!("{full} is not a directory")));
        }
        Ok(_) => {}
        Err(SftpError::Status(status)) if status.status_code == StatusCode::NoSuchFile => {
            let _ = sftp.close().await;
            return Ok(HostDirListing {
                resolved_path: full,
                exists: false,
                entries: Vec::new(),
            });
        }
        Err(e) => {
            let _ = sftp.close().await;
            return Err(AppError::Message(format!(
                "Could not open remote directory {full}: {e}"
            )));
        }
    }
    let dir = match sftp.read_dir(full.as_str()).await {
        Ok(dir) => dir,
        Err(e) => {
            let _ = sftp.close().await;
            return Err(AppError::Message(format!(
                "Could not read remote directory {full}: {e}"
            )));
        }
    };
    let mut entries = Vec::new();
    for item in dir {
        let name = item.file_name();
        let meta = item.metadata();
        let is_symlink = meta.is_symlink();
        let mut is_dir = meta.is_dir();
        let mut size = meta.size.unwrap_or(0);
        let mut mtime = meta.mtime;
        if is_symlink {
            let child = join_remote(&full, &name);
            if let Ok(target) = sftp.metadata(child.as_str()).await {
                is_dir = target.is_dir();
                size = target.size.unwrap_or(size);
                mtime = target.mtime.or(mtime);
            }
        }
        if is_dir {
            size = 0;
        }
        entries.push(HostDirEntry {
            name,
            is_dir,
            is_symlink,
            size,
            modified_at: mtime.map(|secs| i64::from(secs) * 1000),
        });
    }
    let _ = sftp.close().await;
    sort_host_entries(&mut entries);
    Ok(HostDirListing {
        resolved_path: full,
        exists: true,
        entries,
    })
}

/// Reads the leading bytes of a file on a host through the local filesystem or SFTP.
///
/// The returned buffer never exceeds `max_bytes`; `truncated` reports whether
/// the file held more data than the limit.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Absolute, relative or `~` file path.
/// @param {number} max_bytes - Maximum number of leading bytes to return.
/// @returns {Promise<HostFileChunk>} Leading bytes, truncation flag and total size.
/// @throws {AppError} When the host cannot be reached or the path cannot be read as a regular file.
pub async fn read_file_prefix(
    rt: &HostRuntime,
    path: &str,
    max_bytes: usize,
) -> Result<HostFileChunk, AppError> {
    let cap = max_bytes.saturating_add(1);
    if rt.kind == "local" {
        let target = expand_local_path(path);
        let display = target.display().to_string();
        let meta = tokio::fs::metadata(&target)
            .await
            .map_err(|e| AppError::Message(format!("Could not open {display}: {e}")))?;
        if meta.is_dir() {
            return Err(AppError::Message(format!("{display} is a directory")));
        }
        let file = tokio::fs::File::open(&target)
            .await
            .map_err(|e| AppError::Message(format!("Could not open {display}: {e}")))?;
        let mut bytes = Vec::new();
        file.take(cap as u64)
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| AppError::Message(format!("Could not read {display}: {e}")))?;
        let truncated = bytes.len() > max_bytes;
        bytes.truncate(max_bytes);
        return Ok(HostFileChunk {
            bytes,
            truncated,
            size: Some(meta.len()),
        });
    }

    let lease = ssh_lease(rt).await?;
    let session = &lease.handle;
    let full = resolve_remote_path(session, path).await?;
    let chan = session
        .channel_open_session()
        .await
        .map_err(|e| AppError::Message(format!("SSH channel error: {e}")))?;
    chan.request_subsystem(true, "sftp")
        .await
        .map_err(|e| AppError::Message(format!("SFTP subsystem error: {e}")))?;
    let sftp = SftpSession::new(chan.into_stream())
        .await
        .map_err(|e| AppError::Message(format!("SFTP init error: {e}")))?;
    let meta = match sftp.metadata(full.as_str()).await {
        Ok(meta) => meta,
        Err(e) => {
            let _ = sftp.close().await;
            return Err(AppError::Message(format!("Could not open remote file {full}: {e}")));
        }
    };
    if meta.is_dir() {
        let _ = sftp.close().await;
        return Err(AppError::Message(format!("{full} is a directory")));
    }
    let mut file = match sftp.open_with_flags(full.as_str(), OpenFlags::READ).await {
        Ok(file) => file,
        Err(e) => {
            let _ = sftp.close().await;
            return Err(AppError::Message(format!("Could not open remote file {full}: {e}")));
        }
    };
    let mut bytes = Vec::new();
    let mut buf = vec![0u8; 16 * 1024];
    let mut read_error: Option<String> = None;
    loop {
        if bytes.len() >= cap {
            break;
        }
        match file.read(&mut buf).await {
            Ok(0) => break,
            Ok(read) => {
                let remaining = cap.saturating_sub(bytes.len());
                let take = read.min(remaining);
                bytes.extend_from_slice(&buf[..take]);
                if take < read || bytes.len() >= cap {
                    break;
                }
            }
            Err(e) => {
                read_error = Some(e.to_string());
                break;
            }
        }
    }
    let _ = file.shutdown().await;
    let _ = sftp.close().await;
    if let Some(err) = read_error {
        return Err(AppError::Message(format!("Could not read remote file {full}: {err}")));
    }
    let truncated = bytes.len() > max_bytes;
    bytes.truncate(max_bytes);
    Ok(HostFileChunk {
        bytes,
        truncated,
        size: meta.size,
    })
}

/// Existence and type of one path on a host.
#[derive(Debug, Clone)]
pub struct HostPathInfo {
    /// True when the path exists or is a dangling symbolic link.
    pub exists: bool,
    /// True when the path is a directory or a link that resolves to a directory.
    pub is_dir: bool,
    /// True when the path itself is a symbolic link.
    pub is_symlink: bool,
}

/// Returns the last path segment used as a file or folder name.
///
/// @param {string} path - Host or local path.
/// @returns {string} Final name, or the original path when no separator exists.
pub fn path_name(path: &str) -> String {
    path.trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_string()
}

/// Resolves a host path to an absolute path, expanding a leading `~`.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Absolute, relative or `~` path.
/// @returns {Promise<string>} Absolute path on the target host.
/// @throws {AppError} When a remote home directory cannot be resolved.
pub async fn resolve_host_path(rt: &HostRuntime, path: &str) -> Result<String, AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        let resolved = if target.is_absolute() {
            target
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&target))
                .unwrap_or(target)
        };
        return Ok(resolved.to_string_lossy().into_owned());
    }
    let lease = ssh_lease(rt).await?;
    resolve_remote_path(&lease.handle, path).await
}

/// Inspects whether a host path exists and whether it is a directory or symlink.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Absolute, relative or `~` path.
/// @returns {Promise<HostPathInfo>} Existence, directory and symlink flags.
/// @throws {AppError} When the host cannot be reached.
pub async fn inspect_path(rt: &HostRuntime, path: &str) -> Result<HostPathInfo, AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        match tokio::fs::symlink_metadata(&target).await {
            Ok(link_meta) => {
                let is_symlink = link_meta.file_type().is_symlink();
                let is_dir = if is_symlink {
                    tokio::fs::metadata(&target)
                        .await
                        .map(|meta| meta.is_dir())
                        .unwrap_or(false)
                } else {
                    link_meta.is_dir()
                };
                return Ok(HostPathInfo {
                    exists: true,
                    is_dir,
                    is_symlink,
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(HostPathInfo {
                    exists: false,
                    is_dir: false,
                    is_symlink: false,
                });
            }
            Err(e) => {
                return Err(AppError::Message(format!(
                    "Could not inspect {}: {e}",
                    target.display()
                )));
            }
        }
    }

    let full = resolve_host_path(rt, path).await?;
    let lease = ssh_lease(rt).await?;
    let quoted = sh_path(&full);
    let command = format!(
        "if [ ! -e {quoted} ] && [ ! -L {quoted} ]; then echo missing; elif [ -L {quoted} ]; then if [ -d {quoted} ]; then echo symlink-dir; else echo symlink-file; fi; elif [ -d {quoted} ]; then echo dir; else echo file; fi"
    );
    let res = ssh_exec_capture(&lease.handle, &command).await?;
    if res.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not inspect remote path {full}: {}",
            res.stderr.trim()
        )));
    }
    match res.stdout.trim() {
        "missing" => Ok(HostPathInfo {
            exists: false,
            is_dir: false,
            is_symlink: false,
        }),
        "dir" => Ok(HostPathInfo {
            exists: true,
            is_dir: true,
            is_symlink: false,
        }),
        "file" => Ok(HostPathInfo {
            exists: true,
            is_dir: false,
            is_symlink: false,
        }),
        "symlink-dir" => Ok(HostPathInfo {
            exists: true,
            is_dir: true,
            is_symlink: true,
        }),
        "symlink-file" => Ok(HostPathInfo {
            exists: true,
            is_dir: false,
            is_symlink: true,
        }),
        other => Err(AppError::Message(format!(
            "Could not inspect remote path {full}: unexpected result {other}"
        ))),
    }
}

/// Creates a directory and any missing parents on the target host.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Directory path to create.
/// @returns {Promise<void>} Resolves when the directory exists.
/// @throws {AppError} When the directory cannot be created.
pub async fn mkdir_all(rt: &HostRuntime, path: &str) -> Result<(), AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        tokio::fs::create_dir_all(&target).await.map_err(|e| {
            AppError::Message(format!("Could not create directory {}: {e}", target.display()))
        })?;
        return Ok(());
    }
    let full = resolve_host_path(rt, path).await?;
    let lease = ssh_lease(rt).await?;
    let command = format!("mkdir -p -- {}", sh_path(&full));
    let res = ssh_exec_capture(&lease.handle, &command).await?;
    if res.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not create remote directory {full}: {}",
            res.stderr.trim()
        )));
    }
    Ok(())
}

/// Ensures the parent directory of a host path exists.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - File or folder path whose parent should exist.
/// @returns {Promise<void>} Resolves when the parent directory exists.
/// @throws {AppError} When the parent cannot be created.
pub async fn ensure_parent_dir(rt: &HostRuntime, path: &str) -> Result<(), AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                tokio::fs::create_dir_all(parent).await.map_err(|e| {
                    AppError::Message(format!(
                        "Could not create directory {}: {e}",
                        parent.display()
                    ))
                })?;
            }
        }
        return Ok(());
    }
    let full = resolve_host_path(rt, path).await?;
    let parent = parent_remote(&full);
    if parent != "." && !parent.is_empty() {
        mkdir_all(rt, &parent).await?;
    }
    Ok(())
}

/// Renames or moves a file or folder on the target host.
///
/// Creates the destination parent directory when needed. The destination must
/// not already exist; callers that want overwrite should remove it first.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} from - Existing source path.
/// @param {string} to - Destination path.
/// @returns {Promise<void>} Resolves when the rename succeeds.
/// @throws {AppError} When the source is missing or the destination is occupied.
pub async fn rename_path(rt: &HostRuntime, from: &str, to: &str) -> Result<(), AppError> {
    let dest = inspect_path(rt, to).await?;
    if dest.exists {
        return Err(AppError::Message(format!(
            "A file or folder named \"{}\" already exists",
            path_name(to)
        )));
    }
    ensure_parent_dir(rt, to).await?;
    if rt.kind == "local" {
        let source = expand_local_path(from);
        let target = expand_local_path(to);
        tokio::fs::rename(&source, &target).await.map_err(|e| {
            AppError::Message(format!(
                "Could not move {} to {}: {e}",
                source.display(),
                target.display()
            ))
        })?;
        return Ok(());
    }
    let source = resolve_host_path(rt, from).await?;
    let target = resolve_host_path(rt, to).await?;
    let lease = ssh_lease(rt).await?;
    let command = format!("mv -- {} {}", sh_path(&source), sh_path(&target));
    let res = ssh_exec_capture(&lease.handle, &command).await?;
    if res.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not move remote path {source} to {target}: {}",
            res.stderr.trim()
        )));
    }
    Ok(())
}

/// Recursively deletes a file, folder or symbolic link on the target host.
///
/// Symbolic links are removed as links and are not followed. Missing paths are
/// treated as already deleted.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} path - Path to delete.
/// @returns {Promise<void>} Resolves when the path is gone.
/// @throws {AppError} When deletion fails for a reason other than a missing path.
pub async fn remove_path(rt: &HostRuntime, path: &str) -> Result<(), AppError> {
    if rt.kind == "local" {
        let target = expand_local_path(path);
        match tokio::fs::symlink_metadata(&target).await {
            Ok(meta) => {
                let file_type = meta.file_type();
                if file_type.is_symlink() {
                    if meta.is_dir() {
                        tokio::fs::remove_dir(&target).await.map_err(|e| {
                            AppError::Message(format!("Could not remove {}: {e}", target.display()))
                        })?;
                    } else if let Err(e) = tokio::fs::remove_file(&target).await {
                        tokio::fs::remove_dir(&target).await.map_err(|_| {
                            AppError::Message(format!("Could not remove {}: {e}", target.display()))
                        })?;
                    }
                } else if meta.is_dir() {
                    tokio::fs::remove_dir_all(&target).await.map_err(|e| {
                        AppError::Message(format!("Could not remove {}: {e}", target.display()))
                    })?;
                } else {
                    tokio::fs::remove_file(&target).await.map_err(|e| {
                        AppError::Message(format!("Could not remove {}: {e}", target.display()))
                    })?;
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => {
                return Err(AppError::Message(format!(
                    "Could not inspect {}: {e}",
                    target.display()
                )));
            }
        }
    }

    let info = inspect_path(rt, path).await?;
    if !info.exists {
        return Ok(());
    }
    let full = resolve_host_path(rt, path).await?;
    let lease = ssh_lease(rt).await?;
    let command = format!("rm -rf -- {}", sh_path(&full));
    let res = ssh_exec_capture(&lease.handle, &command).await?;
    if res.exit_code != 0 {
        return Err(AppError::Message(format!(
            "Could not remove remote path {full}: {}",
            res.stderr.trim()
        )));
    }
    Ok(())
}

/// Recursively copies a local file or folder onto the target host.
///
/// Directory uploads merge into an existing destination folder and replace
/// conflicting children when `overwrite` is true. Symbolic links are not
/// followed when they point at directories.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} local_path - Source path on this PC.
/// @param {string} host_path - Destination path on the target host.
/// @param {boolean} overwrite - Replace conflicting destination files.
/// @returns {Promise<void>} Resolves when the copy finishes.
/// @throws {AppError} When a name conflict occurs or the copy fails.
pub async fn upload_path(
    rt: &HostRuntime,
    local_path: &str,
    host_path: &str,
    overwrite: bool,
) -> Result<(), AppError> {
    let local = PathBuf::from(local_path.trim());
    let meta = tokio::fs::symlink_metadata(&local).await.map_err(|e| {
        AppError::Message(format!("Could not read {}: {e}", local.display()))
    })?;
    if meta.file_type().is_symlink() {
        let followed = tokio::fs::metadata(&local).await.ok();
        if followed.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
            return Ok(());
        }
    } else if meta.is_dir() {
        return Box::pin(upload_local_dir(rt, &local, host_path, overwrite)).await;
    }

    let dest = inspect_path(rt, host_path).await?;
    if dest.exists {
        if dest.is_dir && !dest.is_symlink {
            return Err(AppError::Message(format!(
                "Cannot replace folder \"{}\" with a file",
                path_name(host_path)
            )));
        }
        if !overwrite {
            return Err(AppError::Message(format!(
                "A file or folder named \"{}\" already exists",
                path_name(host_path)
            )));
        }
        remove_path(rt, host_path).await?;
    }
    ensure_parent_dir(rt, host_path).await?;
    upload_file(rt, local_path, host_path).await
}

/// Recursively uploads the children of a local directory onto the target host.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {Path} local - Local directory to copy.
/// @param {string} host_path - Destination directory on the target host.
/// @param {boolean} overwrite - Replace conflicting destination files.
/// @returns {Promise<void>} Resolves when every child is copied.
/// @throws {AppError} When a name conflict occurs or the copy fails.
async fn upload_local_dir(
    rt: &HostRuntime,
    local: &Path,
    host_path: &str,
    overwrite: bool,
) -> Result<(), AppError> {
    let dest = inspect_path(rt, host_path).await?;
    if dest.exists && !dest.is_dir {
        if !overwrite {
            return Err(AppError::Message(format!(
                "A file or folder named \"{}\" already exists",
                path_name(host_path)
            )));
        }
        remove_path(rt, host_path).await?;
    }
    mkdir_all(rt, host_path).await?;
    let mut reader = tokio::fs::read_dir(local).await.map_err(|e| {
        AppError::Message(format!("Could not read directory {}: {e}", local.display()))
    })?;
    loop {
        let entry = match reader.next_entry().await {
            Ok(Some(entry)) => entry,
            Ok(None) => break,
            Err(e) => {
                return Err(AppError::Message(format!(
                    "Could not read directory {}: {e}",
                    local.display()
                )));
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_local = entry.path();
        let child_host = if rt.kind == "local" {
            PathBuf::from(host_path)
                .join(&name)
                .to_string_lossy()
                .into_owned()
        } else {
            join_remote(host_path, &name)
        };
        Box::pin(upload_path(
            rt,
            &child_local.to_string_lossy(),
            &child_host,
            overwrite,
        ))
        .await?;
    }
    Ok(())
}

/// Recursively copies a host file or folder onto this PC.
///
/// Directory downloads merge into an existing local folder and replace
/// conflicting children when `overwrite` is true. Symbolic links that point at
/// directories are skipped so a transfer cannot leave the selected tree.
///
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} host_path - Source path on the target host.
/// @param {string} local_path - Destination path on this PC.
/// @param {boolean} overwrite - Replace conflicting local files.
/// @returns {Promise<void>} Resolves when the copy finishes.
/// @throws {AppError} When a name conflict occurs or the copy fails.
pub async fn download_path(
    rt: &HostRuntime,
    host_path: &str,
    local_path: &str,
    overwrite: bool,
) -> Result<(), AppError> {
    let info = inspect_path(rt, host_path).await?;
    if !info.exists {
        return Err(AppError::Message(format!(
            "{} does not exist",
            path_name(host_path)
        )));
    }
    if info.is_symlink && info.is_dir {
        return Ok(());
    }
    if info.is_dir {
        return Box::pin(download_host_dir(rt, host_path, local_path, overwrite)).await;
    }

    let local = PathBuf::from(local_path.trim());
    match tokio::fs::symlink_metadata(&local).await {
        Ok(meta) => {
            if meta.is_dir() && !meta.file_type().is_symlink() {
                return Err(AppError::Message(format!(
                    "Cannot replace folder \"{}\" with a file",
                    path_name(local_path)
                )));
            }
            if !overwrite {
                return Err(AppError::Message(format!(
                    "A file or folder named \"{}\" already exists",
                    path_name(local_path)
                )));
            }
            if meta.is_dir() {
                tokio::fs::remove_dir_all(&local).await.map_err(AppError::Io)?;
            } else {
                tokio::fs::remove_file(&local).await.map_err(AppError::Io)?;
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(AppError::Message(format!(
                "Could not inspect {}: {e}",
                local.display()
            )));
        }
    }
    if let Some(parent) = local.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await.map_err(AppError::Io)?;
        }
    }
    download_file(rt, host_path, local_path).await
}

/// Recursively downloads the children of a host directory onto this PC.
///
/// @private
/// @param {HostRuntime} rt - Host runtime configuration.
/// @param {string} host_path - Source directory on the target host.
/// @param {string} local_path - Destination directory on this PC.
/// @param {boolean} overwrite - Replace conflicting local files.
/// @returns {Promise<void>} Resolves when every child is copied.
/// @throws {AppError} When a name conflict occurs or the copy fails.
async fn download_host_dir(
    rt: &HostRuntime,
    host_path: &str,
    local_path: &str,
    overwrite: bool,
) -> Result<(), AppError> {
    let local = PathBuf::from(local_path.trim());
    match tokio::fs::symlink_metadata(&local).await {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            if !overwrite {
                return Err(AppError::Message(format!(
                    "A file or folder named \"{}\" already exists",
                    path_name(local_path)
                )));
            }
            tokio::fs::remove_file(&local).await.map_err(AppError::Io)?;
            tokio::fs::create_dir_all(&local).await.map_err(AppError::Io)?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tokio::fs::create_dir_all(&local).await.map_err(AppError::Io)?;
        }
        Err(e) => {
            return Err(AppError::Message(format!(
                "Could not inspect {}: {e}",
                local.display()
            )));
        }
    }

    let listing = list_dir(rt, host_path).await?;
    if !listing.exists {
        return Err(AppError::Message(format!("{host_path} does not exist")));
    }
    for entry in listing.entries {
        if entry.is_symlink && entry.is_dir {
            continue;
        }
        let child_host = if rt.kind == "local" {
            PathBuf::from(host_path)
                .join(&entry.name)
                .to_string_lossy()
                .into_owned()
        } else {
            join_remote(host_path, &entry.name)
        };
        let child_local = local.join(&entry.name).to_string_lossy().into_owned();
        Box::pin(download_path(rt, &child_host, &child_local, overwrite)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Builds a local host runtime for filesystem helper tests.
    ///
    /// @private
    /// @returns {HostRuntime} Local runtime with no SSH credentials.
    fn local_runtime() -> HostRuntime {
        HostRuntime {
            id: "local-test".into(),
            name: "Local".into(),
            kind: "local".into(),
            docker_host: None,
            ssh_host: None,
            ssh_port: None,
            ssh_user: None,
            auth_type: None,
            fingerprint: None,
            password: None,
            private_key: None,
            passphrase: None,
        }
    }

    /// Creates a unique temporary directory for one filesystem test.
    ///
    /// @private
    /// @returns {PathBuf} Empty temporary directory path.
    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("deploydev-fs-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Round-trips local mkdir, upload, rename, download and recursive delete.
    #[tokio::test]
    async fn local_file_manager_roundtrip() {
        let rt = local_runtime();
        let root = temp_dir();
        let work = root.join("work");
        let source = root.join("source");
        let download = root.join("download");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("notes.txt"), b"hello").unwrap();
        std::fs::create_dir_all(source.join("nested")).unwrap();
        std::fs::write(source.join("nested").join("child.txt"), b"nested").unwrap();

        mkdir_all(&rt, &work.to_string_lossy()).await.unwrap();
        upload_path(
            &rt,
            &source.join("notes.txt").to_string_lossy(),
            &work.join("notes.txt").to_string_lossy(),
            false,
        )
        .await
        .unwrap();
        upload_path(
            &rt,
            &source.to_string_lossy(),
            &work.join("source").to_string_lossy(),
            false,
        )
        .await
        .unwrap();

        rename_path(
            &rt,
            &work.join("notes.txt").to_string_lossy(),
            &work.join("renamed.txt").to_string_lossy(),
        )
        .await
        .unwrap();
        mkdir_all(&rt, &work.join("moved").to_string_lossy())
            .await
            .unwrap();
        rename_path(
            &rt,
            &work.join("renamed.txt").to_string_lossy(),
            &work.join("moved").join("renamed.txt").to_string_lossy(),
        )
        .await
        .unwrap();

        download_path(
            &rt,
            &work.join("source").to_string_lossy(),
            &download.join("source").to_string_lossy(),
            false,
        )
        .await
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(download.join("source").join("nested").join("child.txt")).unwrap(),
            "nested"
        );

        let conflict = upload_path(
            &rt,
            &source.join("notes.txt").to_string_lossy(),
            &work.join("moved").join("renamed.txt").to_string_lossy(),
            false,
        )
        .await;
        assert!(conflict.unwrap_err().to_string().contains("already exists"));

        remove_path(&rt, &work.to_string_lossy()).await.unwrap();
        assert!(!work.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
