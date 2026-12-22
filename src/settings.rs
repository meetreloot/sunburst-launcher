//! Persistent launcher settings: %APPDATA%\SunburstLauncher\settings.json
//! Writes are atomic (temp file + rename) so the file cannot be corrupted
//! by a crash or power loss mid-save.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Full path to BS Sunburst.exe (empty = not selected yet).
    pub game_path: String,
    /// Close the launcher automatically after the game starts.
    pub close_on_launch: bool,
    /// Check for launcher updates on startup and offer to install them.
    pub auto_update: bool,
    /// Try to locate the game automatically when the path is not set or no longer valid.
    pub auto_detect: bool,
    /// UI language: "en" or "ru".
    pub language: String,
    /// Saved window geometry (physical pixels); restored on next launch.
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub window_w: Option<u32>,
    pub window_h: Option<u32>,
    pub window_maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game_path: String::new(),
            close_on_launch: true,
            auto_update: true,
            auto_detect: true,
            language: system_language().into(),
            window_x: None,
            window_y: None,
            window_w: None,
            window_h: None,
            window_maximized: false,
        }
    }
}

/// Language for the first launch: Russian on Russian Windows, English otherwise.
fn system_language() -> &'static str {
    #[cfg(windows)]
    {
        const LANG_RUSSIAN: u16 = 0x19;
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        if id & 0x3ff == LANG_RUSSIAN {
            return "ru";
        }
    }
    "en"
}

/// Pick a string for native dialogs according to the selected UI language.
pub fn tr(en: &'static str, ru: &'static str) -> &'static str {
    if load().language == "ru" {
        ru
    } else {
        en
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

pub fn save(settings: &Settings) -> Result<()> {
    if !settings.game_path.is_empty() && !is_exe(&settings.game_path) {
        return Err(AppError::code("only_exe"));
    }
    write(settings).map_err(|e| AppError::new("settings_save", e))
}

pub fn is_exe(path: &str) -> bool {
    path.to_lowercase().ends_with(".exe")
}

fn write(settings: &Settings) -> std::io::Result<()> {
    let dir = app_data_dir();
    std::fs::create_dir_all(&dir)?;
    // Atomic write: temp file in the same directory, then rename over the target.
    let tmp = dir.join("settings.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(settings)?)?;
    std::fs::rename(&tmp, settings_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_partial_files_are_readable() {
        let s: Settings = serde_json::from_str(r#"{"game_path":"C:\\g.exe","unknown":1}"#).unwrap();
        assert_eq!(s.game_path, "C:\\g.exe");
        assert!(s.auto_update && s.auto_detect && s.close_on_launch);
        assert!(["en", "ru"].contains(&s.language.as_str()));
    }

    #[test]
    fn only_exe_paths_are_saved() {
        let settings = Settings {
            game_path: "C:\\game.bat".into(),
            ..Settings::default()
        };
        assert_eq!(save(&settings).unwrap_err().code, "only_exe");
        assert!(is_exe("C:\\GAME.EXE"));
    }
}
