//! Desktop entry point for DeployDev.
//!
//! Hides the Windows console in release builds and delegates startup to the
//! shared library runtime.
//!
//! @module main
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added Windows desktop entry point

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Launches the DeployDev desktop application.
///
/// @returns {void} Never returns while the window loop is active.
fn main() {
    deploydev_lib::run()
}
