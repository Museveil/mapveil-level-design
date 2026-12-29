//! State and category navigation model for the Settings workspace.

use mv_canvas::icons::Icon;
use mv_io::ShortcutAction;

/// Top-level category pages inside the Settings workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsCategory {
    /// Startup, language, and workflow defaults.
    #[default]
    General,
    /// Theme palette, UI scale, and top/status bar chrome.
    Appearance,
    /// Viewport grid, snapping, zoom, and pan interaction.
    Canvas,
    /// Asset / File Explorer layout, icons, and folder interaction.
    AssetExplorer,
    /// Global search engine matching and result grouping options.
    Search,
    /// Customizable global keyboard shortcuts with collision checks.
    Keybindings,
    /// Auto-save, console defaults, undo limits, and config storage.
    System,
    /// Active project name, file path, and schema version.
    ProjectGeneral,
    /// Default grid dimensions for newly created levels and layers.
    ProjectDefaults,
    /// Read-only worlds, levels, and definitions summary.
    ProjectContent,
    /// Project identifiers, allocation counters, and undoable-command details.
    ProjectAdvanced,
}

impl SettingsCategory {
    /// All categories in sidebar display order.
    pub const ALL: [Self; 11] = [
        Self::General,
        Self::Appearance,
        Self::Canvas,
        Self::AssetExplorer,
        Self::Search,
        Self::Keybindings,
        Self::System,
        Self::ProjectGeneral,
        Self::ProjectDefaults,
        Self::ProjectContent,
        Self::ProjectAdvanced,
    ];

    /// Application-scoped categories.
    pub const APPLICATION: [Self; 7] = [
        Self::General,
        Self::Appearance,
        Self::Canvas,
        Self::AssetExplorer,
        Self::Search,
        Self::Keybindings,
        Self::System,
    ];

    /// Project-scoped categories.
    pub const PROJECT: [Self; 4] = [
        Self::ProjectGeneral,
        Self::ProjectDefaults,
        Self::ProjectContent,
        Self::ProjectAdvanced,
    ];

    /// Returns `true` for categories scoped to the active project.
    pub const fn is_project(self) -> bool {
        matches!(
            self,
            Self::ProjectGeneral
                | Self::ProjectDefaults
                | Self::ProjectContent
                | Self::ProjectAdvanced
        )
    }

    /// Returns `true` when the category has values the footer can reset.
    pub const fn is_resettable(self) -> bool {
        !matches!(
            self,
            Self::ProjectGeneral | Self::ProjectContent | Self::ProjectAdvanced
        )
    }

    /// Display label in the sidebar and page header.
    pub fn label(self) -> &'static str {
        super::i18n::register();
        use super::i18n::keys as k;
        use crate::shared::i18n::tr;
        match self {
            Self::General => tr(k::CAT_GENERAL),
            Self::Appearance => tr(k::CAT_APPEARANCE),
            Self::Canvas => tr(k::CAT_CANVAS),
            Self::AssetExplorer => tr(k::CAT_ASSET_EXPLORER),
            Self::Search => tr(k::CAT_SEARCH),
            Self::Keybindings => tr(k::CAT_KEYBINDINGS),
            Self::System => tr(k::CAT_SYSTEM),
            Self::ProjectGeneral => tr(k::CAT_PROJECT_GENERAL),
            Self::ProjectDefaults => tr(k::CAT_PROJECT_DEFAULTS),
            Self::ProjectContent => tr(k::CAT_PROJECT_CONTENT),
            Self::ProjectAdvanced => tr(k::CAT_PROJECT_ADVANCED),
        }
    }

    /// Short description shown beneath the category heading.
    pub fn description(self) -> &'static str {
        super::i18n::register();
        use super::i18n::keys as k;
        use crate::shared::i18n::tr;
        match self {
            Self::General => tr(k::DESC_GENERAL),
            Self::Appearance => {
                "Choose editor color palette, UI scale, and workspace chrome visibility."
            }
            Self::Canvas => {
                "Adjust default grid overlay, snapping, zoom sensitivity, and pan speed."
            }
            Self::AssetExplorer => {
                "Configure file tree layout, breadcrumb bar, icons, and folder click behavior."
            }
            Self::Search => {
                "Configure global search palette grouping, entity field scanning, and ranking."
            }
            Self::Keybindings => {
                "Inspect and rebind global keyboard shortcuts with collision detection."
            }
            Self::System => {
                "Manage auto-save intervals, console defaults, undo history, and reset actions."
            }
            Self::ProjectGeneral => {
                "Name the active project and review its workspace file and schema version."
            }
            Self::ProjectDefaults => {
                "Set the default grid dimensions used when new levels and layers are created."
            }
            Self::ProjectContent => {
                "Review every world, level, and definition stored in this project."
            }
            Self::ProjectAdvanced => {
                "Inspect project identifiers, allocation seeds, and file details."
            }
        }
    }

    /// Semantic icon representing this category in the sidebar.
    pub const fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Appearance => Icon::Palette,
            Self::Canvas => Icon::Grid,
            Self::AssetExplorer => Icon::Folder,
            Self::Search => Icon::Search,
            Self::Keybindings => Icon::Play,
            Self::System => Icon::Debug,
            Self::ProjectGeneral => Icon::Project,
            Self::ProjectDefaults => Icon::Grid,
            Self::ProjectContent => Icon::Tree,
            Self::ProjectAdvanced => Icon::Sliders,
        }
    }

    /// Search keywords matched when filtering settings in the workspace.
    pub const fn keywords(self) -> &'static str {
        match self {
            Self::General => {
                "general startup language workspace editor auto open last project confirm exit"
            }
            Self::Appearance => {
                "appearance theme dark light color palette ui scale zoom title status bar icon set gallery"
            }
            Self::Canvas => "canvas grid snap zoom sensitivity pan speed checkerboard",
            Self::AssetExplorer => {
                "asset file explorer tree split grid list breadcrumb path indent folder double click icons counts"
            }
            Self::Search => {
                "search engine palette find ctrl k ctrl f category group field values entity rank priority"
            }
            Self::Keybindings => {
                "keybindings shortcuts hotkeys ctrl undo redo save workspace rebind"
            }
            Self::System => {
                "system storage auto save interval console debug collapse undo limit reset layout"
            }
            Self::ProjectGeneral => {
                "project general name title rename active current file path schema version"
            }
            Self::ProjectDefaults => {
                "project defaults default grid size dimensions width height new levels layers"
            }
            Self::ProjectContent => {
                "project content worlds levels entities tilesets enums layers counts summary"
            }
            Self::ProjectAdvanced => {
                "project advanced iid identifier seed next entity storage metadata file"
            }
        }
    }

    /// Returns `true` when this category matches a lowercase search query.
    pub fn matches_query(self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.label().to_lowercase().contains(query_lower)
            || self.description().to_lowercase().contains(query_lower)
            || self.keywords().contains(query_lower)
    }
}

/// Ephemeral UI state for the Settings workspace.
#[derive(Debug, Clone, Default)]
pub struct SettingsViewState {
    /// Currently selected category in the left sidebar.
    pub selected_category: SettingsCategory,
    /// Search query filtering categories and settings rows.
    pub search_query: String,
    /// Action currently waiting for a key press to rebind, if any.
    pub capturing_shortcut: Option<ShortcutAction>,
    /// Transient inline notice shown in the settings header when non-empty.
    pub notice: Option<String>,
    /// Editable draft buffer for `Project.name` before committing a command.
    pub project_name_draft: String,
    /// Snapshot of `Project.name` that `project_name_draft` was synced from.
    pub synced_project_name: Option<String>,
}

impl SettingsViewState {
    /// Syncs `project_name_draft` when the active project name changes externally.
    pub fn sync_project_name(&mut self, current_name: &str) {
        if self.synced_project_name.as_deref() != Some(current_name) {
            self.project_name_draft = current_name.to_string();
            self.synced_project_name = Some(current_name.to_string());
        }
    }

    /// Focuses the CURRENT PROJECT group, keeping any project category already selected.
    pub fn focus_project(&mut self) {
        if !self.selected_category.is_project() {
            self.selected_category = SettingsCategory::ProjectGeneral;
        }
        self.capturing_shortcut = None;
    }
}
