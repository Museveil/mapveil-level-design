//! Persistent user preferences stored outside project files.

mod io;
mod types;

pub use io::{
    default_preferences_path, load_editor_layout_file, load_preferences,
    load_preferences_or_default, save_editor_layout_file, save_preferences,
};
pub use types::{
    AppearancePreferences, AssetExplorerPreferences, CanvasPreferences, DocumentationDisplayMode,
    ExplorerContentModePreference, ExplorerViewPreference, GeneralPreferences, SearchPreferences,
    SystemPreferences, ThemeFamilyPreference, ThemePreference, WorkspaceStartupMode,
    WorldRenderMode,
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
    /// Stable project identifier (`Project::iid`) so the same project is never listed twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iid: Option<String>,
}

/// Returns a normalized parent location key for duplicate-name detection.
///
/// For canonical `<location>/<folder>/project.mvproj` layouts, this returns
/// `<location>` so two projects named `My Game` inside the same parent folder
/// collide (and receive ` (1)`), while projects in different locations do not.
pub fn project_parent_key(path: &Path) -> String {
    let is_canonical = path
        .file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("project"));
    let dir = if is_canonical {
        path.parent()
            .and_then(Path::parent)
            .or_else(|| path.parent())
    } else {
        path.parent()
    };
    dir.map(|p| {
        let s = p.to_string_lossy().replace('\\', "/");
        s.trim_end_matches('/').to_ascii_lowercase()
    })
    .unwrap_or_default()
}

/// Returns `desired` if unused within `dir_key`, otherwise appends ` (1)`, ` (2)`, ...
///
/// Projects sharing the same `desired` name in **different** parent locations
/// keep their original name without any suffix.
pub fn unique_project_name_in_dir(
    desired: &str,
    dir_key: &str,
    existing_entries: &[RecentProject],
    exclude_path: Option<&str>,
    exclude_iid: Option<&str>,
) -> String {
    let base = desired.trim();
    let base = if base.is_empty() { "Untitled" } else { base };
    let taken: std::collections::HashSet<String> = existing_entries
        .iter()
        .filter(|e| {
            if let Some(skip_path) = exclude_path {
                if e.path == skip_path {
                    return false;
                }
            }
            if let Some(skip_iid) = exclude_iid {
                if !skip_iid.is_empty() && e.iid.as_deref() == Some(skip_iid) {
                    return false;
                }
            }
            project_parent_key(Path::new(&e.path)) == dir_key
        })
        .map(|e| e.name.trim().to_ascii_lowercase())
        .collect();

    if !taken.contains(&base.to_ascii_lowercase()) {
        return base.to_string();
    }
    let mut n: u64 = 1;
    loop {
        let candidate = format!("{base} ({n})");
        if !taken.contains(&candidate.to_ascii_lowercase()) {
            return candidate;
        }
        n += 1;
    }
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
    record_recent_project_with_iid(entries, path, name, None, opened_at);
}

/// Records `path` with its stable project `iid` as the newest recent project.
///
/// Any existing entry sharing the same `iid` (when non-empty) OR `path` is
/// replaced so the same project can never appear twice. Distinct projects
/// sharing both name and parent location are automatically suffixed with ` (1)`.
pub fn record_recent_project_with_iid(
    entries: &mut Vec<RecentProject>,
    path: &Path,
    name: &str,
    iid: Option<&str>,
    opened_at: u64,
) {
    let path_string = path.to_string_lossy().into_owned();
    let normalized_iid = iid.map(str::trim).filter(|s| !s.is_empty());
    let dir_key = project_parent_key(path);
    entries.retain(|entry| {
        if entry.path == path_string {
            return false;
        }
        if let Some(id) = normalized_iid {
            if entry.iid.as_deref() == Some(id) {
                return false;
            }
        }
        true
    });
    let final_name = unique_project_name_in_dir(name, &dir_key, entries, None, normalized_iid);
    entries.insert(
        0,
        RecentProject {
            path: path_string,
            name: final_name,
            opened_at,
            iid: normalized_iid.map(str::to_string),
        },
    );
    entries.truncate(RECENT_PROJECT_LIMIT);
}

/// Removes the recent-project entry matching `path`. Returns `true` if removed.
pub fn remove_recent_project(entries: &mut Vec<RecentProject>, path: &str) -> bool {
    let before = entries.len();
    entries.retain(|entry| entry.path != path);
    entries.len() != before
}

/// Renames the recent-project entry matching `path`, deduplicating only within
/// the same parent location. Returns the final assigned name if updated.
pub fn rename_recent_project(
    entries: &mut [RecentProject],
    path: &str,
    new_name: &str,
) -> Option<String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let idx = entries.iter().position(|entry| entry.path == path)?;
    let (dir_key, entry_iid) = {
        let entry = entries.get(idx)?;
        (
            project_parent_key(Path::new(&entry.path)),
            entry.iid.clone(),
        )
    };
    let final_name =
        unique_project_name_in_dir(trimmed, &dir_key, entries, Some(path), entry_iid.as_deref());
    if let Some(entry) = entries.get_mut(idx) {
        entry.name = final_name.clone();
    }
    Some(final_name)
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
