//! Project panel module: Asset Explorer browsing project hierarchy and dispatching document events.

pub mod content;
pub mod launcher;
pub mod launcher_create;
pub mod model;
pub mod panel;
pub mod recent;
pub mod startup;
pub mod tree;

pub use content::{render_content, ContentOutcome};
pub use model::{
    container_for, existing_dir_nodes, load_preferences, load_project_state, preferences_id,
    project_state_id, store_preferences, store_project_state, AssetCategory, AssetNode,
    ContentMode, ExplorerPreferences, ExplorerView, ProjectExplorerState, PREFERENCES_ID,
    PROJECT_STATE_ID_PREFIX,
};
pub use panel::ProjectPanel;
pub use tree::{compute_world_reorder, render_tree, TreeRenderOutcome};
