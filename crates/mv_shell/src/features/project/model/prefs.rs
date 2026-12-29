//! Persisted Asset Explorer UI preferences and per-project collapse state.

use super::{existing_dir_nodes, AssetNode};
use egui::{Context, Id};
use egui_ltreeview::TreeViewState;
use mv_core::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Stable egui data key for the persisted explorer view preferences.
pub const PREFERENCES_ID: &str = "mapveil.asset_explorer.preferences";
/// Stable egui data key prefix for per-project expand/collapse state.
pub const PROJECT_STATE_ID_PREFIX: &str = "mapveil.asset_explorer.project_state";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExplorerView {
    /// Standalone file tree filling the panel.
    #[default]
    FileTree,
    /// File tree on the left and folder contents on the right.
    SplitFileTree,
}

/// Layout of items in the Split view content area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ContentMode {
    /// Fixed-size icon cards.
    #[default]
    Grid,
    /// Full-width list rows.
    List,
}

/// Persisted Asset Explorer preferences (defaults to File Tree + Grid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ExplorerPreferences {
    /// Active explorer view mode.
    pub view: ExplorerView,
    /// Active Split content display mode.
    pub content_mode: ContentMode,
}

/// Returns the persisted preferences data key.
pub fn preferences_id() -> Id {
    Id::new(PREFERENCES_ID)
}

/// Returns the persisted per-project tree state data key.
pub fn project_state_id(project: &Project) -> Id {
    Id::new((
        PROJECT_STATE_ID_PREFIX,
        project.iid.as_str(),
        project.name.as_str(),
    ))
}

/// Loads explorer config synced from `AppPreferences::asset_explorer`.
pub fn load_explorer_config(ctx: &Context) -> mv_io::AssetExplorerPreferences {
    ctx.data(|data| {
        data.get_temp::<mv_io::AssetExplorerPreferences>(Id::new("mapveil.asset_explorer.config"))
    })
    .unwrap_or_default()
}

/// Loads explorer preferences from egui persisted data, falling back to
/// `AppPreferences::asset_explorer` defaults when no panel state is saved yet.
pub fn load_preferences(ctx: &Context) -> ExplorerPreferences {
    if let Some(saved) =
        ctx.data_mut(|data| data.get_persisted::<ExplorerPreferences>(preferences_id()))
    {
        return saved;
    }
    let cfg = load_explorer_config(ctx);
    ExplorerPreferences {
        view: match cfg.default_view {
            mv_io::ExplorerViewPreference::FileTree => ExplorerView::FileTree,
            mv_io::ExplorerViewPreference::SplitFileTree => ExplorerView::SplitFileTree,
        },
        content_mode: match cfg.default_content_mode {
            mv_io::ExplorerContentModePreference::Grid => ContentMode::Grid,
            mv_io::ExplorerContentModePreference::List => ContentMode::List,
        },
    }
}

/// Stores explorer preferences in egui persisted data.
pub fn store_preferences(ctx: &Context, preferences: ExplorerPreferences) {
    ctx.data_mut(|data| data.insert_persisted(preferences_id(), preferences));
}

/// Persisted per-project expand/collapse state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectExplorerState {
    /// Directory nodes whose tree branches are collapsed.
    pub closed_nodes: BTreeSet<AssetNode>,
}

impl ProjectExplorerState {
    /// Applies the persisted closed set to a freshly created tree state.
    pub fn apply_to(&self, tree_state: &mut TreeViewState<AssetNode>) {
        for node in &self.closed_nodes {
            if node.is_dir() {
                tree_state.set_openness(node.clone(), false);
            }
        }
    }

    /// Collects currently closed existing directories from `tree_state`.
    pub fn collect_closed(
        project: &Project,
        tree_state: &TreeViewState<AssetNode>,
    ) -> BTreeSet<AssetNode> {
        existing_dir_nodes(project)
            .into_iter()
            .filter(|node| tree_state.is_open(node) == Some(false))
            .collect()
    }
}

/// Loads per-project tree state from egui persisted data.
pub fn load_project_state(ctx: &Context, project: &Project) -> ProjectExplorerState {
    ctx.data_mut(|data| data.get_persisted::<ProjectExplorerState>(project_state_id(project)))
        .unwrap_or_default()
}

/// Resolves an entity definition's custom icon (preferring `ui_tile_rect`,
/// then `tile_rect` / legacy `tile`, then image-collection tile) into a

/// Stores per-project tree state in egui persisted data.
pub fn store_project_state(ctx: &Context, project: &Project, state: &ProjectExplorerState) {
    ctx.data_mut(|data| data.insert_persisted(project_state_id(project), state.clone()));
}
