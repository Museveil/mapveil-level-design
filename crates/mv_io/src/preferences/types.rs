//! Strongly-typed preference sections and enums persisted in AppPreferences.

use super::RecentProject;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExplorerViewPreference {
    /// Standalone file tree filling the panel.
    #[default]
    FileTree,
    /// Split view with file tree on the left and folder contents on the right.
    SplitFileTree,
}

impl ExplorerViewPreference {
    /// All selectable explorer view modes.
    pub const ALL: [Self; 2] = [Self::FileTree, Self::SplitFileTree];

    /// Display label used in settings dropdowns.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FileTree => "File Tree",
            Self::SplitFileTree => "Split File Tree",
        }
    }
}

/// Default content layout mode for Split File Tree view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ExplorerContentModePreference {
    /// Fixed-size icon cards.
    #[default]
    Grid,
    /// Full-width list rows.
    List,
}

impl ExplorerContentModePreference {
    /// All selectable content layout modes.
    pub const ALL: [Self; 2] = [Self::Grid, Self::List];

    /// Display label used in settings dropdowns.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::List => "List",
        }
    }
}

/// Persistent preferences for the Asset / File Explorer panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssetExplorerPreferences {
    /// Default view mode when opening the explorer without saved state.
    pub default_view: ExplorerViewPreference,
    /// Default content layout in Split File Tree mode.
    pub default_content_mode: ExplorerContentModePreference,
    /// Require left double-click to open folders (single-click only selects).
    pub double_click_to_open_folders: bool,
    /// Show the clickable breadcrumb path bar at the top of the explorer.
    pub show_breadcrumb_bar: bool,
    /// Show item counts beside category folders in the tree.
    pub show_item_counts: bool,
    /// Show custom entity tile icons in the tree and content view.
    pub show_entity_icons: bool,
    /// Indentation width (in logical pixels) per tree level.
    pub tree_indent: f32,
}

impl Default for AssetExplorerPreferences {
    fn default() -> Self {
        Self {
            default_view: ExplorerViewPreference::FileTree,
            default_content_mode: ExplorerContentModePreference::Grid,
            double_click_to_open_folders: true,
            show_breadcrumb_bar: true,
            show_item_counts: true,
            show_entity_icons: true,
            tree_indent: 14.0,
        }
    }
}

/// Persistent preferences for the global Search Engine (`Ctrl+K` / `Ctrl+F`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchPreferences {
    /// Group results under category headers (with icons) instead of one flat list.
    pub group_by_category: bool,
    /// Scan entity instance field values (strings, enums, ints) in addition to def name/ID/tags.
    pub include_field_values: bool,
    /// Boost results inside the active level and active world to the top.
    pub prioritize_active_context: bool,
    /// Maximum number of results returned by the search engine.
    pub max_results: usize,
}

impl Default for SearchPreferences {
    fn default() -> Self {
        Self {
            group_by_category: true,
            include_field_values: true,
            prioritize_active_context: true,
            max_results: 50,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorkspaceStartupMode {
    /// Open directly into the level and world Editor workspace.
    #[default]
    Editor,
    /// Open directly into the Layer Definitions workspace.
    Layers,
    /// Open directly into the Entity Definitions workspace.
    Entities,
    /// Open directly into the Tilesets workspace.
    Tilesets,
    /// Open directly into the Enum Definitions workspace.
    Enums,
    /// Open directly into the Settings workspace.
    Settings,
}

impl WorkspaceStartupMode {
    /// All selectable startup workspace modes, in workspace rail order.
    pub const ALL: [Self; 6] = [
        Self::Editor,
        Self::Layers,
        Self::Entities,
        Self::Tilesets,
        Self::Enums,
        Self::Settings,
    ];

    /// Display label for UI dropdowns.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Editor => "Editor Workspace",
            Self::Layers => "Layers Workspace",
            Self::Entities => "Entities Workspace",
            Self::Tilesets => "Tilesets Workspace",
            Self::Enums => "Enums Workspace",
            Self::Settings => "Settings Workspace",
        }
    }
}

/// General application behavior preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralPreferences {
    /// Active UI language code (e.g. `"en-US"`).
    pub language: String,
    /// Re-open the last opened project on startup when available.
    pub auto_open_last_project: bool,
    /// Absolute path of the most recently opened or saved project.
    pub last_project_path: Option<String>,
    /// Prompt before closing or replacing unsaved changes.
    pub confirm_before_exit_unsaved: bool,
    /// Show the Editor (level/world) workspace in the rail and allow entering it.
    pub enable_editor_workspace: bool,
    /// Workspace mode selected when launching the editor.
    pub default_workspace: WorkspaceStartupMode,
    /// Show the project launcher at startup when no project is opened explicitly.
    pub show_launcher_on_startup: bool,
    /// Show the AI / early-development disclaimer dialog when opening the editor.
    #[serde(default = "default_true_pref")]
    pub show_disclaimer_on_startup: bool,
    /// Recently opened or saved projects, newest first.
    pub recent_projects: Vec<RecentProject>,
    /// Zoom percentage (10..=80) at which scrolling out in Level Mode enters World Mode.
    pub world_zoom_out_threshold_pct: u8,
}

impl Default for GeneralPreferences {
    fn default() -> Self {
        Self {
            language: "en-US".to_string(),
            auto_open_last_project: true,
            last_project_path: None,
            confirm_before_exit_unsaved: true,
            enable_editor_workspace: true,
            default_workspace: WorkspaceStartupMode::Editor,
            show_launcher_on_startup: true,
            show_disclaimer_on_startup: true,
            recent_projects: Vec::new(),
            world_zoom_out_threshold_pct: 35,
        }
    }
}

fn default_true_pref() -> bool {
    true
}

/// Serializable theme preference mirroring `mv_canvas::theme::ThemeChoice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreference {
    /// Follow the operating system dark/light preference.
    System,
    /// Studio Dark (default).
    #[default]
    Dark,
    /// Studio Light.
    Light,
    /// Pro Dark.
    ProDark,
    /// Pro Medium Gray.
    ProMedium,
    /// Pro Light.
    ProLight,
    /// Soft Dark.
    SoftDark,
    /// Soft Light.
    SoftLight,
    /// Solarized Dark.
    SolarizedDark,
}

/// Serializable theme family mirroring `mv_canvas::theme::ThemeFamily`.
///
/// The family picks the palette; [`ThemePreference`] still records the legacy
/// palette value and now acts as the dark/light/system mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeFamilyPreference {
    /// Mapveil Studio palette (default).
    #[default]
    Studio,
    /// Catppuccin (Mocha / Latte).
    Catppuccin,
    /// Nord.
    Nord,
    /// Gruvbox.
    Gruvbox,
    /// Dracula (Dracula / Alucard).
    Dracula,
    /// Tokyo Night (Night / Day).
    TokyoNight,
    /// One Dark / One Light.
    OneDark,
    /// Solarized (Dark / Light).
    Solarized,
    /// RosÃ© Pine (Main / Dawn).
    RosePine,
    /// Kanagawa (Wave / Lotus).
    Kanagawa,
    /// Everforest.
    Everforest,
}

/// Appearance and chrome visibility preferences.
/// How workspace documentation is displayed in definition workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DocumentationDisplayMode {
    /// Show the `DOCUMENT` tab in the main workspace panel.
    #[default]
    TabBar,
    /// Hide the `DOCUMENT` tab and open documentation in a modal dialog.
    Dialog,
    /// Hide documentation completely.
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearancePreferences {
    /// Active editor color theme (legacy palette value; also the mode).
    pub theme: ThemePreference,
    /// Active theme family whose dark/light palette `theme` selects.
    pub theme_family: ThemeFamilyPreference,
    /// UI zoom multiplier (`0.75` to `2.0`).
    pub ui_scale: f32,
    /// Show the centered workspace title in the top menu bar.
    pub show_workspace_titles: bool,
    /// Show cursor grid coordinates in the status bar.
    pub show_status_bar_coords: bool,
    /// How workspace documentation is displayed.
    pub documentation_mode: DocumentationDisplayMode,
}

impl Default for AppearancePreferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            theme_family: ThemeFamilyPreference::Studio,
            ui_scale: 1.0,
            show_workspace_titles: true,
            show_status_bar_coords: true,
            documentation_mode: DocumentationDisplayMode::TabBar,
        }
    }
}

/// How levels are rendered inside the World overview canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorldRenderMode {
    /// Solid blocks tinted with each tile's average color (LDtk style, fast on low-end GPUs).
    #[default]
    TileColor,
    /// Solid blocks using raw IntGrid value colors.
    IntGrid,
    /// Full textured tiles (heavier when zoomed out).
    Tiles,
}

impl WorldRenderMode {
    /// Human-readable label shown in the toolbar ComboBox.
    pub const fn label(self) -> &'static str {
        match self {
            Self::TileColor => "Tile Color",
            Self::IntGrid => "IntGrid",
            Self::Tiles => "Tiles",
        }
    }

    /// All selectable modes in ComboBox display order.
    pub const ALL: [Self; 3] = [Self::TileColor, Self::IntGrid, Self::Tiles];
}

/// Canvas and editing interaction defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasPreferences {
    /// Show grid overlay by default in new level views.
    pub show_grid_by_default: bool,
    /// Snap entity and tile operations to grid by default.
    pub snap_to_grid_by_default: bool,
    /// Show translucent IntGrid overlay over auto-tiled cells.
    pub show_intgrid_overlay: bool,
    /// Show tile collision shapes overlay.
    pub show_collisions: bool,
    /// Evaluate and render auto-layer rules on the canvas.
    pub show_auto_rules: bool,
    /// Rendering mode used for levels in World view.
    pub world_render_mode: WorldRenderMode,
    /// Scroll-wheel zoom multiplier (`0.25` to `3.0`).
    pub zoom_sensitivity: f32,
    /// Pan speed multiplier (`0.25` to `3.0`).
    pub pan_speed: f32,
    /// Pixel size of background transparency checkerboard tiles (`4` to `64`).
    pub checkerboard_tile_px: u32,
}

impl Default for CanvasPreferences {
    fn default() -> Self {
        Self {
            show_grid_by_default: true,
            snap_to_grid_by_default: true,
            show_intgrid_overlay: true,
            show_collisions: false,
            show_auto_rules: true,
            world_render_mode: WorldRenderMode::TileColor,
            zoom_sensitivity: 1.0,
            pan_speed: 1.0,
            checkerboard_tile_px: 16,
        }
    }
}

/// System-level runtime, logging, and safety preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemPreferences {
    /// Periodically save the active project when dirty and already pathed.
    pub auto_save_enabled: bool,
    /// Interval in seconds between automatic saves (`30` to `1800`).
    pub auto_save_interval_secs: u64,
    /// Enable debug-level messages in the console panel by default.
    pub console_default_debug: bool,
    /// Collapse consecutive identical log entries in the console panel.
    pub console_collapse_duplicates: bool,
    /// Maximum number of undo steps retained in memory (`20` to `1000`).
    pub max_undo_history: usize,
    /// Bind Live Sync TCP server to `0.0.0.0` (LAN/Wi-Fi) instead of `127.0.0.1` (localhost).
    #[serde(default)]
    pub live_sync_allow_lan: bool,
    /// TCP port for the Godot Live Sync server (default `47621`).
    #[serde(default = "default_live_sync_port")]
    pub live_sync_port: u16,
    /// Optional shared access token/PIN required from remote Live Sync clients.
    #[serde(default)]
    pub live_sync_auth_token: String,
    /// Serve tileset PNG bytes on-demand to connected Live Sync clients (useful over LAN/Wi-Fi).
    #[serde(default = "default_true")]
    pub live_sync_share_assets: bool,
    /// Automatically check GitHub Releases for newer versions on startup.
    #[serde(default = "default_true")]
    pub check_updates_on_startup: bool,
}

fn default_live_sync_port() -> u16 {
    47621
}

fn default_true() -> bool {
    true
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            auto_save_enabled: false,
            auto_save_interval_secs: 120,
            console_default_debug: false,
            console_collapse_duplicates: true,
            max_undo_history: 100,
            live_sync_allow_lan: false,
            live_sync_port: default_live_sync_port(),
            live_sync_auth_token: String::new(),
            live_sync_share_assets: true,
            check_updates_on_startup: true,
        }
    }
}
