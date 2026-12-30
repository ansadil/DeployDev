//! Build script for the DeployDev Tauri backend.
//!
//! Generates the Tauri context required to embed the compiled frontend and
//! platform configuration into the desktop binary.
//!
//! @module build
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added Tauri build script

fn main() {
    tauri_build::build()
}
