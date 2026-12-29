//! Disk load/save helpers for AppPreferences and editor layout files.

use crate::error::IoError;
use crate::io::{format_json, write_file_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use super::AppPreferences;

/// Subdirectory inside the user config root for Mapveil settings.
const CONFIG_DIR_NAME: &str = "MapveilLevelDesign";
/// File name of the persisted preferences JSON.
const PREFERENCES_FILE_NAME: &str = "preferences.json";

/// Resolves the default OS-specific user preferences file path.
pub fn default_preferences_path() -> Option<PathBuf> {
    config_root_dir().map(|dir| dir.join(CONFIG_DIR_NAME).join(PREFERENCES_FILE_NAME))
}

fn config_root_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Loads user preferences from disk.
pub fn load_preferences(path: &Path) -> Result<AppPreferences, IoError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        tracing::error!(path = %path.display(), error = %e, "Failed to read preferences file");
        IoError::Fs {
            path: path.to_path_buf(),
            source: e,
        }
    })?;

    serde_json::from_str(&raw).map_err(|e| {
        tracing::error!(path = %path.display(), error = %e, "Failed to parse preferences JSON");
        IoError::Json {
            path: path.to_path_buf(),
            source: e,
        }
    })
}

/// Loads user preferences from disk, returning defaults if the file is missing or unreadable.
pub fn load_preferences_or_default(path: &Path) -> AppPreferences {
    if !path.exists() {
        return AppPreferences::default();
    }
    match load_preferences(path) {
        Ok(prefs) => prefs,
        Err(err) => {
            tracing::warn!(
                path = %path.display(),
                error = %err,
                "Falling back to default preferences"
            );
            AppPreferences::default()
        }
    }
}

/// Atomically persists user preferences to disk, creating parent directories if needed.
pub fn save_preferences(prefs: &AppPreferences, path: &Path) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                tracing::error!(
                    path = %parent.display(),
                    error = %e,
                    "Failed to create preferences directory"
                );
                IoError::Fs {
                    path: parent.to_path_buf(),
                    source: e,
                }
            })?;
        }
    }

    let json = format_json(prefs, path)?;
    write_file_atomic(path, json)?;
    tracing::info!(path = %path.display(), "Saved user preferences");
    Ok(())
}

/// Saves an arbitrary serializable editor layout struct as pretty JSON.
pub fn save_editor_layout_file<T: Serialize>(value: &T, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(())
}

/// Loads an arbitrary deserializable editor layout struct from JSON.
pub fn load_editor_layout_file<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{recent_project_name, record_recent_project, RECENT_PROJECT_LIMIT};

    #[test]
    fn record_recent_project_moves_existing_entry_to_the_front_and_caps_the_list() {
        let mut entries = Vec::new();
        for i in 0..12 {
            record_recent_project(
                &mut entries,
                Path::new(&format!("/tmp/p{i}.mvproj")),
                "P",
                i as u64,
            );
        }
        assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
        assert_eq!(
            entries.first().map(|entry| entry.path.as_str()),
            Some("/tmp/p11.mvproj")
        );

        record_recent_project(&mut entries, Path::new("/tmp/p5.mvproj"), "Renamed", 99);
        assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
        assert_eq!(
            entries.first().map(|entry| entry.path.as_str()),
            Some("/tmp/p5.mvproj")
        );
        assert_eq!(
            entries.first().map(|entry| entry.name.as_str()),
            Some("Renamed")
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.path == "/tmp/p5.mvproj")
                .count(),
            1
        );
    }

    #[test]
    fn recent_project_name_prefers_the_folder_for_project_files() {
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/project.mvproj")),
            "MyGame"
        );
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/MyGame.mvproj")),
            "MyGame"
        );
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/other.mvproj")),
            "other"
        );
    }

    #[test]
    fn old_preferences_json_loads_with_launcher_defaults() {
        let json = r#"{"version":1,"general":{"language":"en-US"}}"#;
        let parsed: Result<AppPreferences, _> = serde_json::from_str(json);
        assert!(parsed.is_ok(), "old preferences must load");
        if let Ok(prefs) = parsed {
            assert!(prefs.general.show_launcher_on_startup);
            assert!(prefs.general.recent_projects.is_empty());
        }
    }
}
