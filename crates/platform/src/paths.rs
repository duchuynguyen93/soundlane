// Copied from duchuynguyen93/timbre @7f21409 (MIT), renamed for Soundlane.
//! Local data directories of Soundlane.

use std::path::PathBuf;

const APP_DIR: &str = "Soundlane";

/// `%APPDATA%\Soundlane` on Windows (macOS when developing: `~/Library/Application Support/Soundlane`).
pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR)
}

/// `config.json` inside [`config_dir`].
pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// `%LOCALAPPDATA%\Soundlane` on Windows: logs live here.
pub fn local_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR)
}
