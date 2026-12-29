//! Persistent user preferences stored outside project files.

mod io;
mod types;

pub use io::{
    default_preferences_path, load_editor_layout_file, load_preferences,
    load_preferences_or_default, save_editor_layout_file, save_preferences,
};
pub use types::{
    AppearancePreferences, AssetExplorerPreferences, CanvasPreferences,
    DocumentationDisplayMode, ExplorerContentModePreference, ExplorerViewPreference,
    GeneralPreferences, SearchPreferences, SystemPreferences, ThemeFamilyPreference,
    ThemePreference, WorkspaceStartupMode, WorldRenderMode,
};

use crate::shortcuts::ShortcutMap;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Current preferences schema version.
pub const PREFERENCES_VERSION: u32 = 1;

/// Maximum number of recently opened projects kept in preferences.
pub const RECENT_PROJECT_LIMIT: usize = 10;

/// A project the user opened or saved, shown by the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProject {
    /// Absolute path of the project file.
    pub path: String,
    /// Display name derived from the project folder or file stem.
    pub name: String,
    /// Unix timestamp (seconds) of the last time the project was opened.
    pub opened_at: u64,
}

/// Records `path` as the newest recent project.
///
/// Existing entries for the same path are replaced so the list never holds
/// duplicates, and the oldest entries are dropped beyond [`RECENT_PROJECT_LIMIT`].
pub fn record_recent_project(
    entries: &mut Vec<RecentProject>,
    path: &Path,
    name: &str,
    opened_at: u64,
) {
    let path_string = path.to_string_lossy().into_owned();
    entries.retain(|entry| entry.path != path_string);
    entries.insert(
        0,
        RecentProject {
            path: path_string,
            name: name.to_string(),
            opened_at,
        },
    );
    entries.truncate(RECENT_PROJECT_LIMIT);
}

/// Derives a display name for a project file without reading the project.
///
/// A canonical `project.mvproj` uses its parent folder so two projects with the
/// default file name stay distinguishable; otherwise the file stem wins.
pub fn recent_project_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    let parent = path
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().into_owned());

    match stem.as_deref() {
        Some("project") => parent.unwrap_or_else(|| "Untitled".to_string()),
        Some(stem) if !stem.is_empty() => stem.to_string(),
        _ => "Untitled".to_string(),
    }
}

/// One persisted central editor document tab for a project session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProjectTab {
    /// Tab kind: `"level"`, `"isolated_level"`, or `"world"`.
    pub kind: String,
    /// Stable level or world ID.
    pub id: u64,
    /// For unified tabs, whether World mode was active instead of Level mode.
    #[serde(default)]
    pub in_world_mode: bool,
    /// For unified tabs, the last active level ID inside that world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_level_id: Option<u64>,
}

/// Persisted open tabs and active tab for a single project path.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProjectSessionTabs {
    /// Open document tabs in display order.
    #[serde(default)]
    pub tabs: Vec<SavedProjectTab>,
    /// Index into `tabs` for the currently active tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_index: Option<usize>,
}

/// Top-level application preferences persisted across sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    /// Schema version for forward migration.
    pub version: u32,
    /// General startup, language, and workflow behavior.
    pub general: GeneralPreferences,
    /// Visual theme, scaling, and chrome visibility preferences.
    pub appearance: AppearancePreferences,
    /// Default viewport, grid, and interaction preferences.
    pub canvas: CanvasPreferences,
    /// Asset / File Explorer layout and behavior preferences.
    #[serde(default)]
    pub asset_explorer: AssetExplorerPreferences,
    /// Global search engine & quick-palette preferences.
    #[serde(default)]
    pub search: SearchPreferences,
    /// Auto-save, console defaults, and undo history limits.
    pub system: SystemPreferences,
    /// User-customizable global keyboard shortcuts.
    pub shortcuts: ShortcutMap,
    /// Per-project open editor tabs and active tab selection, keyed by project path.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub project_sessions: std::collections::BTreeMap<String, ProjectSessionTabs>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            version: PREFERENCES_VERSION,
            general: GeneralPreferences::default(),
            appearance: AppearancePreferences::default(),
            canvas: CanvasPreferences::default(),
            asset_explorer: AssetExplorerPreferences::default(),
            search: SearchPreferences::default(),
            system: SystemPreferences::default(),
            shortcuts: ShortcutMap::default(),
            project_sessions: std::collections::BTreeMap::new(),
        }
    }
}
