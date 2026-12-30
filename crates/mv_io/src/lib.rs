#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! `mv_io`: Multi-file JSON serialization, migrations, and project I/O.
//! The ONLY crate using `std::fs`.

pub mod def_files;
pub mod enum_file;
pub mod error;
pub mod export;
pub mod format;
pub mod io;
pub mod log;
pub mod migrate;
pub mod open_target;
pub mod preferences;
pub mod shortcuts;
pub mod updater;

pub use def_files::{assign_stems, read_def_files, write_def_files};
pub use enum_file::*;

pub use error::IoError;
pub use export::{
    export_project_json, filter_project_for_export, serialize_live_defs_json,
    serialize_live_level_json, serialize_live_project_json, JsonExportOptions,
};
pub use format::{
    DefRef, DefRefs, LevelFile, LevelManifestEntry, ProjectFile, WorldFile, WorldManifestEntry,
    LEVEL_EXT, LEVEL_FORMAT, PROJECT_FORMAT, WORLD_FILE, WORLD_FORMAT,
};
pub use io::{load_level, load_project, read_bytes, save_project, SUPPORTED_VERSION};
pub use log::{RotatingLogConfig, RotatingLogWriter};
pub use open_target::{
    classify_opened_file, find_parent_project_file, resolve_project_for_file, OpenedFileKind,
};
pub use preferences::{
    default_preferences_path, load_editor_layout_file, load_preferences,
    load_preferences_or_default, project_parent_key, recent_project_name, record_recent_project,
    record_recent_project_with_iid, remove_recent_project, rename_recent_project,
    save_editor_layout_file, save_preferences, unique_project_name_in_dir, AppPreferences,
    AppearancePreferences, AssetExplorerPreferences, CanvasPreferences, DocumentationDisplayMode,
    ExplorerContentModePreference, ExplorerViewPreference, GeneralPreferences, ProjectSessionTabs,
    RecentProject, SavedProjectTab, SearchPreferences, SystemPreferences, ThemeFamilyPreference,
    ThemePreference, WorkspaceStartupMode, WorldRenderMode, PREFERENCES_VERSION,
    RECENT_PROJECT_LIMIT,
};
pub use shortcuts::{ShortcutAction, ShortcutBinding, ShortcutKey, ShortcutMap};

/// Creates `path` and any missing parent directories.
pub fn ensure_dir(path: &std::path::Path) -> Result<(), IoError> {
    std::fs::create_dir_all(path).map_err(|source| IoError::Fs {
        path: path.to_path_buf(),
        source,
    })
}

/// Removes `path` recursively if it exists.
pub fn remove_dir_all_if_exists(path: &std::path::Path) -> Result<(), IoError> {
    if !path.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(path).map_err(|source| IoError::Fs {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes `bytes` to `path`, creating parent directories when needed.
pub fn write_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            ensure_dir(parent)?;
        }
    }
    std::fs::write(path, bytes).map_err(|source| IoError::Fs {
        path: path.to_path_buf(),
        source,
    })
}

/// Returns the canonicalized path when available, otherwise `path` unchanged.
pub fn canonicalize_lossy(path: &std::path::Path) -> std::path::PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
