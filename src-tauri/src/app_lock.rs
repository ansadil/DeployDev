//! App lock password protection for the DeployDev desktop application.
//!
//! Stores an Argon2 password hash in the SQLite settings table and keeps the
//! current session lock state in shared application state. When a password is
//! configured the app starts locked, and the frontend must unlock before loading
//! hosts, projects or other workspace data. Plaintext passwords are never
//! persisted or returned to the frontend.
//!
//! @module app_lock
//! @author Eng.Adel
//! @since 2026-12-31
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-31T01:03:26Z | by Eng.Adel Agent | Added Argon2-backed app lock state, enable, change, disable, lock and unlock commands

use crate::error::AppError;
use crate::models::AppLockState;
use crate::AppState;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::State;

/// Settings table key holding the serialized app lock record.
const LOCK_SETTING_KEY: &str = "app_lock";
/// Minimum accepted app lock password length in characters.
const MIN_PASSWORD_LEN: usize = 8;
/// Maximum accepted app lock password length in characters.
const MAX_PASSWORD_LEN: usize = 128;

/// Serialized app lock record stored in the settings table.
#[derive(Debug, Serialize, Deserialize)]
struct StoredAppLock {
    /// Argon2 PHC string containing salt, parameters and the derived hash.
    hash: String,
}

/// Loads the stored app lock password hash when one is configured.
///
/// @private
/// @param {Connection} conn - Open SQLite connection.
/// @returns {Result<Option<string>, AppError>} Stored password hash, if any.
/// @throws {AppError} When the query fails or stored lock data is malformed.
fn load_password_hash(conn: &Connection) -> Result<Option<String>, AppError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![LOCK_SETTING_KEY],
            |row| row.get(0),
        )
        .optional()?;
    let Some(text) = raw else {
        return Ok(None);
    };
    let stored: StoredAppLock = serde_json::from_str(&text)
        .map_err(|_| AppError::Message("Stored app lock data is invalid".into()))?;
    if stored.hash.trim().is_empty() {
        return Err(AppError::Message("Stored app lock data is invalid".into()));
    }
    Ok(Some(stored.hash))
}

/// Reports whether app lock has been configured in the database.
///
/// @param {Connection} conn - Open SQLite connection.
/// @returns {Result<bool, AppError>} True when a password hash is stored.
/// @throws {AppError} When the query fails or stored lock data is malformed.
pub fn is_lock_enabled(conn: &Connection) -> Result<bool, AppError> {
    Ok(load_password_hash(conn)?.is_some())
}

/// Persists the app lock password hash, replacing any previous record.
///
/// @private
/// @param {Connection} conn - Open SQLite connection.
/// @param {string} hash - Argon2 PHC string to store.
/// @returns {Result<void, AppError>} Error when serialization or writing fails.
fn store_password_hash(conn: &Connection, hash: &str) -> Result<(), AppError> {
    let text = serde_json::to_string(&StoredAppLock {
        hash: hash.to_string(),
    })?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![LOCK_SETTING_KEY, text],
    )?;
    Ok(())
}

/// Removes the stored app lock record.
///
/// @private
/// @param {Connection} conn - Open SQLite connection.
/// @returns {Result<void, AppError>} Error when deletion fails.
fn clear_password_hash(conn: &Connection) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM settings WHERE key = ?1",
        params![LOCK_SETTING_KEY],
    )?;
    Ok(())
}

/// Validates the strength requirements for a new app lock password.
///
/// @private
/// @param {string} password - Plaintext candidate password.
/// @returns {Result<void, AppError>} Error describing the first failed rule.
fn validate_new_password(password: &str) -> Result<(), AppError> {
    let length = password.chars().count();
    if password.trim().is_empty() {
        return Err(AppError::Message("Password cannot be blank".into()));
    }
    if length < MIN_PASSWORD_LEN {
        return Err(AppError::Message(format!(
            "Password must be at least {MIN_PASSWORD_LEN} characters"
        )));
    }
    if length > MAX_PASSWORD_LEN {
        return Err(AppError::Message(format!(
            "Password must be at most {MAX_PASSWORD_LEN} characters"
        )));
    }
    Ok(())
}

/// Hashes a plaintext password with Argon2id and a fresh random salt.
///
/// @private
/// @param {string} password - Plaintext password to hash.
/// @returns {Result<string, AppError>} Argon2 PHC string.
/// @throws {AppError} When hashing fails.
fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| AppError::Message(format!("Could not hash app password: {e}")))
}

/// Verifies a plaintext password against a stored Argon2 PHC string.
///
/// @private
/// @param {string} password - Plaintext candidate password.
/// @param {string} stored - Stored Argon2 PHC string.
/// @returns {Result<bool, AppError>} True when the password matches.
/// @throws {AppError} When the stored hash cannot be parsed.
fn verify_password(password: &str, stored: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(stored)
        .map_err(|_| AppError::Message("Stored app password is invalid".into()))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

/// Builds the public lock state from an enabled flag and the shared session flag.
///
/// @private
/// @param {AppState} state - Shared application state.
/// @param {boolean} enabled - Whether app lock is configured.
/// @returns {AppLockState} Public lock state for the frontend.
fn public_state(state: &AppState, enabled: bool) -> AppLockState {
    AppLockState {
        enabled,
        locked: enabled && state.locked.load(Ordering::SeqCst),
    }
}

/// Returns whether app lock is configured and whether this session is locked.
///
/// @param {AppState} state - Shared application state.
/// @returns {Result<AppLockState, AppError>} Public lock state.
/// @throws {AppError} When the database lock is poisoned or stored data is invalid.
#[tauri::command]
pub fn get_app_lock_state(state: State<'_, AppState>) -> Result<AppLockState, AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let enabled = is_lock_enabled(&conn)?;
    Ok(public_state(state.inner(), enabled))
}

/// Enables app lock by storing an Argon2 hash of the chosen password.
///
/// The current session remains unlocked so the user can continue working.
///
/// @param {AppState} state - Shared application state.
/// @param {string} password - New app lock password (minimum 8 characters).
/// @returns {Result<AppLockState, AppError>} Updated lock state.
/// @throws {AppError} When app lock is already enabled or the password is invalid.
#[tauri::command]
pub fn enable_app_lock(
    state: State<'_, AppState>,
    password: String,
) -> Result<AppLockState, AppError> {
    validate_new_password(&password)?;
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    if is_lock_enabled(&conn)? {
        return Err(AppError::Message("App lock is already enabled".into()));
    }
    let hash = hash_password(&password)?;
    store_password_hash(&conn, &hash)?;
    state.locked.store(false, Ordering::SeqCst);
    Ok(AppLockState {
        enabled: true,
        locked: false,
    })
}

/// Replaces the app lock password after verifying the current password.
///
/// @param {AppState} state - Shared application state.
/// @param {string} current_password - Existing app lock password.
/// @param {string} new_password - Replacement password (minimum 8 characters).
/// @returns {Result<AppLockState, AppError>} Updated lock state.
/// @throws {AppError} When app lock is disabled, the current password is wrong or the new password is invalid.
#[tauri::command]
pub fn change_app_lock_password(
    state: State<'_, AppState>,
    current_password: String,
    new_password: String,
) -> Result<AppLockState, AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let Some(stored) = load_password_hash(&conn)? else {
        return Err(AppError::Message("App lock is not enabled".into()));
    };
    if !verify_password(&current_password, &stored)? {
        return Err(AppError::Message("Current password is incorrect".into()));
    }
    validate_new_password(&new_password)?;
    if current_password == new_password {
        return Err(AppError::Message(
            "New password must be different from the current password".into(),
        ));
    }
    let hash = hash_password(&new_password)?;
    store_password_hash(&conn, &hash)?;
    state.locked.store(false, Ordering::SeqCst);
    Ok(AppLockState {
        enabled: true,
        locked: false,
    })
}

/// Disables app lock after verifying the current password.
///
/// @param {AppState} state - Shared application state.
/// @param {string} current_password - Existing app lock password.
/// @returns {Result<AppLockState, AppError>} Disabled lock state.
/// @throws {AppError} When app lock is disabled or the password is incorrect.
#[tauri::command]
pub fn disable_app_lock(
    state: State<'_, AppState>,
    current_password: String,
) -> Result<AppLockState, AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let Some(stored) = load_password_hash(&conn)? else {
        return Err(AppError::Message("App lock is not enabled".into()));
    };
    if !verify_password(&current_password, &stored)? {
        return Err(AppError::Message("Current password is incorrect".into()));
    }
    clear_password_hash(&conn)?;
    state.locked.store(false, Ordering::SeqCst);
    Ok(AppLockState {
        enabled: false,
        locked: false,
    })
}

/// Locks the current session when app lock is configured.
///
/// @param {AppState} state - Shared application state.
/// @returns {Result<AppLockState, AppError>} Updated lock state.
/// @throws {AppError} When the database lock is poisoned or stored data is invalid.
#[tauri::command]
pub fn lock_app(state: State<'_, AppState>) -> Result<AppLockState, AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let enabled = is_lock_enabled(&conn)?;
    if enabled {
        state.locked.store(true, Ordering::SeqCst);
    }
    Ok(public_state(state.inner(), enabled))
}

/// Verifies the app lock password and unlocks the current session.
///
/// @param {AppState} state - Shared application state.
/// @param {string} password - Candidate app lock password.
/// @returns {Result<AppLockState, AppError>} Updated lock state.
/// @throws {AppError} When the password is incorrect or stored data is invalid.
#[tauri::command]
pub fn unlock_app(
    state: State<'_, AppState>,
    password: String,
) -> Result<AppLockState, AppError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock poisoned".into()))?;
    let Some(stored) = load_password_hash(&conn)? else {
        state.locked.store(false, Ordering::SeqCst);
        return Ok(AppLockState {
            enabled: false,
            locked: false,
        });
    };
    if !verify_password(&password, &stored)? {
        return Err(AppError::Message("Incorrect password".into()));
    }
    state.locked.store(false, Ordering::SeqCst);
    Ok(AppLockState {
        enabled: true,
        locked: false,
    })
}
