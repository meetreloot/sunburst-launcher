//! Persistent launcher settings: %APPDATA%\SunburstLauncher\settings.json

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Full path to BS Sunburst.exe (empty = not selected yet).
    pub game_path: String,
    /// Close the launcher automatically after the game starts.
    pub close_on_launch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game_path: String::new(),
            close_on_launch: true,
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("SunburstLauncher")
}

fn settings_file() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_file())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) -> Result<(), String> {
    if !settings.game_path.is_empty() && !settings.game_path.to_lowercase().ends_with(".exe") {
        return Err("Only .exe files are allowed".into());
    }
    let dir = app_data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(settings_file(), text).map_err(|e| format!("Failed to save settings: {e}"))
}