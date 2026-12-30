//! Build script for the DeplyDev Tauri backend.
//!
//! Generates the Tauri context required to embed the compiled frontend and
//! platform configuration into the desktop binary.
//!
//! @module build
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-30T10:00:00Z
//!
//! @changelog
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added Tauri build script

fn main() {
    tauri_build::build()
}
