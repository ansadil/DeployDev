//! DeployDev Tauri backend entry point and shared application state.
//!
//! Initializes the SQLite database and encrypted secret vault in the app data
//! directory, exposes helpers for loading host runtimes and cancellation
//! tokens, and registers every Tauri command used by the Vue frontend.
//!
//! @module lib
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2027-01-02T11:50:00+03:00
//!
//! @changelog
//!   - 2027-01-02T11:50:00+03:00 | by AI Agent | Registered inspect, connect and disconnect Docker network commands for container membership management
//!   - 2027-01-01T14:39:28Z | by AI Agent | Disabled the native WebView2 context menu and DevTools inspector on Windows
//!   - 2027-01-01T13:58:00Z | by AI Agent | Registered the native drag-out plugin used to drop working directory files onto this PC
//!   - 2027-01-01T13:50:00Z | by AI Agent | Registered project file manager mutation commands and enabled the application data directory for drag-out staging
//!   - 2026-12-31T06:58:20Z | by AI Agent | Added the project_files module and registered project working directory listing and preview commands
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added app lock state to AppState and registered app lock commands that start the session locked when a password is configured
//!   - 2026-12-31T00:47:25Z | by Eng.Adel Agent | Registered the clone_image command for host-to-host image cloning
//!   - 2026-12-31T00:38:15Z | by Eng.Adel Agent | Registered image import, export and tag management commands
//!   - 2026-12-30T21:23:56Z | by Eng.Adel Agent | Registered the exec_container command handler
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Wired backend modules, shared state, cancellation registry and full Tauri command handler list

pub mod app_lock;
pub mod db;
pub mod deploy;
pub mod docker;
pub mod error;
pub mod models;
pub mod project_files;
pub mod secrets;
pub mod transport;

use crate::error::AppError;
use crate::secrets::SecretStore;
use crate::transport::HostRuntime;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use tauri::Manager;
use tokio_util::sync::CancellationToken;

/// Shared application state managed by Tauri.
pub struct AppState {
    /// Synchronized SQLite connection.
    pub db: Mutex<Connection>,
    /// Encrypted credential vault.
    pub secrets: SecretStore,
    /// Active cancellation tokens keyed by frontend operation id.
    pub ops: Mutex<HashMap<String, CancellationToken>>,
    /// Application data directory.
    pub data_dir: PathBuf,
    /// Whether the current session is locked behind the app password.
    pub locked: AtomicBool,
}

/// Resolves the runtime connection configuration for a host id.
///
/// @param {AppState} state - Shared application state.
/// @param {string} host_id - Host identifier.
/// @returns {Result<HostRuntime, AppError>} Runtime with decrypted credentials.
pub fn runtime_for(state: &AppState, host_id: &str) -> Result<HostRuntime, AppError> {
    let conn = state.db.lock().map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    db::load_host_runtime(&conn, &state.secrets, host_id)
}

/// Registers a cancellation token for a streaming operation.
///
/// @param {AppState} state - Shared application state.
/// @param {string} op_id - Frontend supplied operation id.
/// @returns {CancellationToken} Token cancelled by `cancel_operation`.
pub fn register_op(state: &AppState, op_id: &str) -> CancellationToken {
    let token = CancellationToken::new();
    if let Ok(mut ops) = state.ops.lock() {
        ops.insert(op_id.to_string(), token.clone());
    }
    token
}

/// Removes a finished operation from the cancellation registry.
///
/// @param {AppState} state - Shared application state.
/// @param {string} op_id - Operation id.
/// @returns {void}
pub fn finish_op(state: &AppState, op_id: &str) {
    if let Ok(mut ops) = state.ops.lock() {
        ops.remove(op_id);
    }
}

/// Disables the native WebView2 context menu and DevTools inspector.
///
/// Debug builds still receive DevTools from Tauri unless WebView2 settings
/// turn them off after the window exists.
///
/// @param {tauri::Webview} webview - Loaded application webview.
/// @returns {void}
#[cfg(windows)]
fn lock_webview_shell(webview: &tauri::Webview) {
    let _ = webview.with_webview(|platform| unsafe {
        let Ok(core) = platform.controller().CoreWebView2() else {
            return;
        };
        let Ok(settings) = core.Settings() else {
            return;
        };
        let _ = settings.SetAreDefaultContextMenusEnabled(false);
        let _ = settings.SetAreDevToolsEnabled(false);
    });
}

/// Starts the Tauri application with all backend commands registered.
///
/// @returns {void} Blocks until the application exits.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let conn = Connection::open(data_dir.join("deploydev.db"))?;
            db::init_schema(&conn)?;
            let lock_enabled = app_lock::is_lock_enabled(&conn)?;
            let secrets = SecretStore::new(&data_dir);
            app.manage(AppState {
                db: Mutex::new(conn),
                secrets,
                ops: Mutex::new(HashMap::new()),
                data_dir,
                locked: AtomicBool::new(lock_enabled),
            });
            Ok(())
        })
        .on_page_load(|webview, _payload| {
            #[cfg(windows)]
            lock_webview_shell(webview);
        })
        .invoke_handler(tauri::generate_handler![
            docker::cancel_operation,
            docker::test_host,
            docker::list_hosts,
            docker::save_host,
            docker::delete_host,
            docker::get_host_summary,
            docker::host_stats,
            docker::list_containers,
            docker::list_container_stats,
            docker::container_action,
            docker::inspect_container,
            docker::stream_container_logs,
            docker::exec_container,
            docker::run_container,
            docker::list_images,
            docker::pull_image,
            docker::image_action,
            docker::import_image,
            docker::export_image,
            docker::tag_image,
            docker::retag_image,
            docker::untag_image,
            docker::clone_image,
            docker::prune_system,
            docker::list_volumes,
            docker::create_volume,
            docker::remove_volume,
            docker::list_networks,
            docker::create_network,
            docker::remove_network,
            docker::inspect_network,
            docker::connect_network,
            docker::disconnect_network,
            docker::read_host_file,
            deploy::list_projects,
            deploy::get_project,
            deploy::create_project,
            deploy::update_project,
            deploy::delete_project,
            deploy::save_env_file,
            deploy::delete_env_file,
            deploy::deploy_project,
            deploy::compose_action,
            deploy::get_project_status,
            deploy::service_logs,
            deploy::list_deployments,
            deploy::get_deployment_log,
            deploy::list_recent_deployments,
            project_files::list_project_files,
            project_files::read_project_file,
            project_files::create_project_folder,
            project_files::rename_project_entry,
            project_files::move_project_entries,
            project_files::delete_project_entries,
            project_files::upload_project_paths,
            project_files::download_project_paths,
            project_files::prepare_project_drag_out,
            deploy::list_stacks,
            deploy::save_stack,
            deploy::delete_stack,
            deploy::stack_action,
            deploy::stop_discovered_stack,
            deploy::get_settings,
            deploy::save_settings,
            app_lock::get_app_lock_state,
            app_lock::enable_app_lock,
            app_lock::change_app_lock_password,
            app_lock::disable_app_lock,
            app_lock::lock_app,
            app_lock::unlock_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DeployDev");
}
