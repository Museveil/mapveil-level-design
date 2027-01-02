//! Central shell application managing docking layout, menu, status bar, and document tabs.

mod dialogs;
mod documents;
mod enum_drafts;
mod events;
mod prefs_session;
mod project_io;
mod ui_launcher;
mod ui_main;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use egui_dock::DockState;
use glam::IVec2;
use mv_canvas::theme::ThemeSelection;
use mv_core::command::{Command, DocKind, UndoStack};
use mv_core::defs::EnumDef;
use mv_core::project::Project;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::registry::Registry;
use mv_ui_api::session::SessionState;
use mv_ui_api::view::DocumentView;

use crate::features::editor::console::{BoundedRingBuffer, ConsolePanel, SharedRingBuffer};
use crate::features::editor::dock_layout::ShellDockLayout;
use crate::shared::assets::ShellAssetService;
use crate::shared::file_dialog::{FileDialogHandle, FileDialogService, NativeFileDialogService};

/// Which action a pending file dialog will perform when it completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileDialogAction {
    OpenProject,
    SaveProjectAs,
    NewProject,
    PickProjectFolder,
    PickExportFolder,
}

/// A file dialog whose worker thread has not reported back yet.
struct PendingFileDialog {
    action: FileDialogAction,
    handle: FileDialogHandle,
}

/// Active draft copy of enum definition being edited, keyed per enum id.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumDraft {
    pub def: EnumDef,
    pub tile_rects: HashMap<String, crate::shared::ui::tile_bounds::TileRect>,
    pub revision: u64,
    pub saved_revision: u64,
}

impl EnumDraft {
    pub fn new(def: EnumDef) -> Self {
        Self {
            def,
            tile_rects: HashMap::new(),
            revision: 0,
            saved_revision: 0,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }
}

/// Active TilePicker modal payload for an entity instance `Tile` / `Array<Tile>` field.
pub type EntityFieldTilePickerState = (
    mv_core::id::LevelId,
    Vec<mv_core::id::EntityId>,
    String,
    Option<usize>,
    crate::shared::ui::tile_picker::TilePicker,
);

/// Main application shell orchestrating panels, document tabs, commands, and layout.
pub struct ShellApp {
    /// Active project data model.
    pub project: Project,
    /// Path on disk where project was loaded/saved, if any.
    pub project_path: Option<PathBuf>,
    /// Global command undo/redo stack.
    pub undo_stack: UndoStack,
    /// Registry of feature providers, panels, and document factories.
    pub registry: Registry,
    /// Docking state for central document tabs.
    pub dock_state: DockState<DocKind>,
    /// Active open document views keyed by document kind.
    pub open_documents: HashMap<DocKind, Box<dyn DocumentView>>,
    /// Layout configuration for left, right, and bottom panel docks.
    pub dock_layout: ShellDockLayout,
    /// Queue of editor events emitted during frame rendering.
    pub events: Vec<EditorEvent>,
    /// Queue of commands submitted for execution during frame rendering.
    pub pending_commands: Vec<Box<dyn Command>>,
    /// Shared session state readable by panels, tools, and inspector sections.
    pub session: SessionState,
    /// Asset and texture service.
    pub assets: Arc<ShellAssetService>,
    /// Current status bar notification message.
    pub status_message: String,
    /// Active cursor grid position shown in status bar.
    pub cursor_grid_pos: Option<IVec2>,
    /// Current canvas zoom level (1.0 = 100%).
    pub zoom_level: f32,
    /// Tracks if there are unsaved modifications.
    pub is_dirty: bool,
    /// Specific documents (`World`, `Level`, etc.) that have unsaved edits.
    pub dirty_docs: HashSet<DocKind>,
    /// Selected appearance family and mode.
    pub theme_selection: ThemeSelection,
    /// Shared console log ring buffer.
    pub console_buffer: SharedRingBuffer,
    /// Last recorded bounding rect of the central document area.
    pub last_central_rect: Option<egui::Rect>,
    /// Backend used to request native file dialogs.
    file_dialogs: Arc<dyn FileDialogService>,
    /// File dialogs waiting for a user decision.
    pending_file_dialogs: Vec<PendingFileDialog>,
    /// Project name captured before opening the Save dialog for New Project.
    pending_new_project_name: Option<String>,
    /// Top-level active editor mode (Editor or Enums).
    pub active_mode: crate::features::editor::app_mode::AppMode,
    /// Startup project launcher overlay state.
    pub launcher: crate::features::project::launcher::LauncherState,
    /// Active draft copies of enum definitions keyed per EnumDefId.
    pub enum_drafts: HashMap<mv_core::id::EnumDefId, EnumDraft>,
    /// Last saved copies of enum definitions keyed per EnumDefId.
    pub enum_saved_defs: HashMap<mv_core::id::EnumDefId, EnumDef>,
    /// Last saved copy of enum definitions.
    pub enum_saved: Vec<EnumDef>,
    /// Active draft copy of enum definitions being edited.
    pub enum_draft: Vec<EnumDef>,
    /// Revision counter for saved enums.
    pub enum_saved_revision: u64,
    /// Revision counter for draft enums.
    pub enum_draft_revision: u64,
    /// Mapping of enum id to chosen icon tileset id.
    pub enum_tileset_map: HashMap<mv_core::id::EnumDefId, mv_core::id::TilesetDefId>,
    /// Whether there are unsaved enum modifications (legacy flag).
    pub enum_unsaved: bool,
    /// Whether to show the prompt on closing with unsaved enum changes.
    pub show_unsaved_close_dialog: bool,
    /// State for the separate native OS JSON Export window.
    pub export_window: crate::features::editor::export_window::ExportWindowState,
    /// Whether the floating layer definitions window is open.
    pub show_layer_window: bool,
    /// Whether the floating entity definitions window is open.
    pub show_entities_window: bool,
    /// View state for the Layers workspace.
    pub layer_view_state: crate::features::layers::state::LayerViewState,
    /// View state for the Entities workspace.
    pub entity_view_state: crate::features::entities::state::EntityViewState,
    /// View state for the Tilesets workspace.
    pub tileset_view_state: crate::features::tileset::state::TilesetViewState,
    /// Whether the floating enum definitions window is open.
    pub show_enum_window: bool,
    /// Currently focused layer definition in the Layer window.
    pub selected_layer_def: Option<mv_core::id::LayerDefId>,
    /// Currently focused entity definition in the Entities window.
    pub selected_entity_def: Option<mv_core::id::EntityDefId>,
    /// Currently focused tileset definition in the Tileset window.
    pub selected_tileset_def: Option<mv_core::id::TilesetDefId>,
    /// Currently focused enum definition in the Enum window.
    pub selected_enum_def: Option<mv_core::id::EnumDefId>,
    /// Pending delete action for Enum definitions window.
    pub pending_enum_delete: Option<crate::features::enums::window::PendingDeleteModal>,
    /// Active TilePicker modal for an entity instance `Tile` / `Array<Tile>` field.
    pub entity_field_tile_picker: Option<EntityFieldTilePickerState>,
    /// Mapping of (EnumDefId, EnumValueId) to TileRect multi-tile selections (draft).
    pub enum_value_tile_rects:
        HashMap<(mv_core::id::EnumDefId, String), crate::shared::ui::tile_bounds::TileRect>,
    /// Saved copy of enum value tile rects for revert/save parity.
    pub enum_saved_tile_rects:
        HashMap<(mv_core::id::EnumDefId, String), crate::shared::ui::tile_bounds::TileRect>,
    /// Persisted application preferences (theme, shortcuts, canvas/system options).
    pub preferences: mv_io::AppPreferences,
    /// Optional disk path where user preferences are persisted.
    pub preferences_path: Option<PathBuf>,
    /// Global quick-search palette state (`Ctrl+K` / `Ctrl+F`).
    pub search_palette: crate::features::editor::search_palette::SearchPaletteState,
    /// State for the `LEVEL CUSTOM FIELDS` modal editor.
    pub level_fields_modal: crate::features::editor::level_fields_modal::LevelFieldsModalState,
    /// Shared modal text editor for multi-line field values and defaults.
    pub field_text_editor: crate::features::editor::field_text_editor::FieldTextEditorState,
    /// Currently open `LOG DETAIL` modal entry, hoisted out of `bottom_dock`.
    pub log_detail_modal: Option<crate::features::editor::console::CollapsedLogEntry>,
    /// Godot sync service (`File Watcher` on save / `Live Sync` TCP server).
    pub godot_sync: crate::features::editor::godot_sync::GodotSyncService,
    /// Optional GitHub Releases auto-updater service.
    pub updater: crate::shared::updater::UpdateService,
    /// One-shot flag allowing the window to close even when `is_dirty`.
    pub allow_close_with_unsaved: bool,
    /// Tracks whether the startup disclaimer dialog was dismissed this session.
    pub disclaimer_dismissed_this_session: bool,
    /// View state for the Settings workspace.
    pub settings_view_state: crate::features::settings::state::SettingsViewState,
    /// Last egui frame timestamp (seconds) when auto-save ran.
    last_auto_save_time: f64,
}

impl Default for ShellApp {
    fn default() -> Self {
        Self::new(Project::new("Mapveil Level Design"))
    }
}

impl ShellApp {
    /// Creates a new shell instance for a given project with a default console buffer.
    pub fn new(project: Project) -> Self {
        let buffer = SharedRingBuffer::new(BoundedRingBuffer::DEFAULT_CAPACITY);
        Self::new_with_console(project, buffer)
    }

    /// Creates a shell instance with default project and specified console buffer.
    pub fn from_console(console_buffer: SharedRingBuffer) -> Self {
        Self::new_with_console(Project::new("Mapveil Level Design"), console_buffer)
    }

    /// Creates a new shell instance using an existing console ring buffer.
    pub fn new_with_console(project: Project, console_buffer: SharedRingBuffer) -> Self {
        let mut registry = Registry::new();
        registry.register_panel(Box::new(ConsolePanel::new(console_buffer.clone())));
        registry.register_panel(Box::new(crate::features::project::ProjectPanel::new()));

        mv_feature_level::register(&mut registry);
        mv_feature_tileset::register(&mut registry);
        mv_feature_layers::register(&mut registry);
        mv_feature_enums::register(&mut registry);
        mv_feature_entities::register(&mut registry);
        mv_feature_world::register(&mut registry);

        registry.register_panel(Box::new(
            crate::features::tileset::panel::CombinedTilesetPanel::new(),
        ));
        registry.register_panel(Box::new(
            crate::features::editor::inspector_panel::InspectorPanel::new(),
        ));

        let assets = Arc::new(ShellAssetService::new());

        let enum_saved = project.defs.enums.clone();
        let enum_draft = project.defs.enums.clone();

        let mut enum_drafts = HashMap::new();
        let mut enum_saved_defs = HashMap::new();
        for def in &project.defs.enums {
            enum_drafts.insert(def.id, EnumDraft::new(def.clone()));
            enum_saved_defs.insert(def.id, def.clone());
        }

        Self {
            project,
            project_path: None,
            undo_stack: UndoStack::new(),
            registry,
            dock_state: DockState::new(Vec::new()),
            open_documents: HashMap::new(),
            dock_layout: ShellDockLayout::default(),
            events: Vec::new(),
            pending_commands: Vec::new(),
            session: SessionState::default(),
            assets,
            status_message: "Ready".to_string(),
            cursor_grid_pos: None,
            zoom_level: 1.0,
            is_dirty: false,
            dirty_docs: HashSet::new(),
            theme_selection: ThemeSelection::DEFAULT,
            console_buffer,
            last_central_rect: None,
            file_dialogs: Arc::new(NativeFileDialogService::new()),
            pending_file_dialogs: Vec::new(),
            pending_new_project_name: None,
            active_mode: crate::features::editor::app_mode::AppMode::Editor,
            launcher: crate::features::project::launcher::LauncherState::default(),
            enum_drafts,
            enum_saved_defs,
            enum_saved,
            enum_draft,
            enum_saved_revision: 0,
            enum_draft_revision: 0,
            enum_tileset_map: HashMap::new(),
            enum_unsaved: false,
            show_unsaved_close_dialog: false,
            export_window: Default::default(),
            show_layer_window: false,
            show_entities_window: false,
            layer_view_state: Default::default(),
            entity_view_state: Default::default(),
            tileset_view_state: Default::default(),
            show_enum_window: false,
            selected_layer_def: None,
            selected_entity_def: None,
            selected_tileset_def: None,
            selected_enum_def: None,
            pending_enum_delete: None,
            entity_field_tile_picker: None,
            enum_value_tile_rects: HashMap::new(),
            enum_saved_tile_rects: HashMap::new(),
            preferences: mv_io::AppPreferences::default(),
            preferences_path: None,
            search_palette: Default::default(),
            log_detail_modal: None,
            godot_sync: Default::default(),
            updater: Default::default(),
            level_fields_modal: Default::default(),
            field_text_editor: Default::default(),
            allow_close_with_unsaved: false,
            disclaimer_dismissed_this_session: false,
            settings_view_state: Default::default(),
            last_auto_save_time: 0.0,
        }
    }

    /// Access to the console ring buffer.
    pub fn console_buffer(&self) -> &SharedRingBuffer {
        &self.console_buffer
    }

    /// Read-only access to registry.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Mutable access to registry for feature registration.
    pub fn registry_mut(&mut self) -> &mut Registry {
        &mut self.registry
    }

    /// Read-only access to the loaded project model.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Mutable access to the project model.
    pub fn project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    /// Read-only access to shared session state.
    pub fn session(&self) -> &SessionState {
        &self.session
    }

    /// Mutable access to shared session state.
    pub fn session_mut(&mut self) -> &mut SessionState {
        &mut self.session
    }

    /// Returns true if there are uncommitted or unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// Clears the global and per-tab unsaved dirty state after saving or loading.
    pub fn clear_dirty(&mut self) {
        self.is_dirty = false;
        self.dirty_docs.clear();
    }

    /// Enqueues a command for deferred execution.
    pub fn execute_command(&mut self, cmd: Box<dyn Command>) {
        self.pending_commands.push(cmd);
    }

    fn focus_command_target(&mut self, doc: Option<DocKind>) {
        let Some(doc) = doc else {
            return;
        };
        if matches!(
            doc,
            DocKind::World(wid) if self.session.active_world_mode == Some(wid)
        ) {
            return;
        }
        // Keep commands (draw/paint/undo/redo) whose `focus()` reports
        // `DocKind::Level(lid)` inside an active or open `IsolatedLevel(lid)`
        // tab instead of opening a new unified World/Level tab.
        if let DocKind::Level(lid) = doc {
            let isolated = DocKind::IsolatedLevel(lid);
            if self.session.active_document == Some(isolated) {
                self.session.active_level = Some(lid);
                return;
            }
            if self.open_documents.contains_key(&isolated) {
                let has_unified_for_level = self.open_documents.values().any(|v| {
                    v.as_any()
                        .and_then(|a| {
                            a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
                        })
                        .is_some_and(|u| {
                            u.active_level_id == lid
                                || self
                                    .project
                                    .level_and_world(lid)
                                    .is_some_and(|(w, _)| u.world_id == w.id)
                        })
                });
                if !has_unified_for_level {
                    self.focus_document(isolated);
                    self.session.active_document = Some(isolated);
                    self.session.active_level = Some(lid);
                    return;
                }
            }
        }
        self.open_document(doc);
        if doc == DocKind::ProjectSettings {
            return;
        }
        self.session.active_document = Some(doc);
        if let DocKind::Level(lid) | DocKind::IsolatedLevel(lid) = doc {
            self.session.active_level = Some(lid);
        }
    }

    /// Triggers an undo step.
    pub fn undo(&mut self) {
        let next_focus = self.undo_stack.next_undo_focus();
        let before_layers = self.snapshot_focus_layers(next_focus);
        if let Some((label, focus)) = self.undo_stack.undo(&mut self.project) {
            let changed_layers = self.record_changed_layers(before_layers, focus);
            self.godot_sync.notify_level_changed_with_layers(
                &self.project,
                &format!("Undo: {label}"),
                focus,
                &changed_layers,
            );
            self.status_message = format!("Undo: {label}");
            self.focus_command_target(focus);
        }
    }

    /// Triggers a redo step.
    pub fn redo(&mut self) {
        let next_focus = self.undo_stack.next_redo_focus();
        let before_layers = self.snapshot_focus_layers(next_focus);
        match self.undo_stack.redo(&mut self.project) {
            Ok(Some((label, focus))) => {
                let changed_layers = self.record_changed_layers(before_layers, focus);
                self.godot_sync.notify_level_changed_with_layers(
                    &self.project,
                    &format!("Redo: {label}"),
                    focus,
                    &changed_layers,
                );
                self.status_message = format!("Redo: {label}");
                self.focus_command_target(focus);
            }
            Ok(None) => {}
            Err(e) => {
                self.status_message = format!("Redo failed: {e}");
            }
        }
    }

    /// Restores default docking layout.
    pub fn reset_layout(&mut self) {
        self.dock_layout = ShellDockLayout::default();
        self.dock_state = DockState::new(self.open_documents.keys().copied().collect());
        self.status_message = "Layout reset to defaults".to_string();
    }

    /// Returns true when a blocking modal dialog is currently open.
    pub fn is_modal_dialog_open(&self) -> bool {
        self.field_text_editor.dialog.is_open
            || self.tileset_view_state.text_editor_dialog.is_open
            || self.tileset_view_state.custom_data_dialog.is_open
            || self.show_unsaved_close_dialog
            || self.search_palette.open
            || self.level_fields_modal.open
            || self.entity_field_tile_picker.is_some()
            || self.layer_view_state.intgrid_tile_picker.is_some()
            || self.layer_view_state.auto_tile_picker.is_some()
            || self.layer_view_state.exclude_tile_picker.is_some()
            || self.layer_view_state.require_tile_picker.is_some()
            || self.layer_view_state.group_icon_picker.is_some()
            || self.entity_view_state.tile_picker.is_some()
            || self.entity_view_state.collection_picker.is_some()
            || self.export_window.open
            || self.log_detail_modal.is_some()
            || self.updater.dialog_open
            || crate::features::editor::disclaimer_dialog::is_disclaimer_open(self)
    }
}
