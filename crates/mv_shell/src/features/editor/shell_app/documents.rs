//! Document tab open/focus/close, camera framing, and central `DockArea` rendering.

use egui::{Id, Ui};
use egui_dock::DockArea;
use mv_canvas::theme;
use mv_core::command::DocKind;

use super::ShellApp;
use crate::features::world::doc_tab_viewer::DocTabViewer;

impl ShellApp {
    /// Opens or focuses a document tab, or switches workspace for definition kinds.
    pub fn open_document(&mut self, kind: DocKind) {
        match kind {
            DocKind::Level(level_id) => {
                if self.open_documents.contains_key(&kind) {
                    if let Some(doc) = self.open_documents.get_mut(&kind) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if unified.in_world_mode || unified.active_level_id != level_id {
                                let mut cx = mv_ui_api::context::EditorCtx::new(
                                    &self.project,
                                    &self.undo_stack,
                                    &self.session,
                                    &mut self.events,
                                    &mut self.pending_commands,
                                    &*self.assets,
                                );
                                unified.enter_level(level_id, &mut cx);
                            }
                        }
                    }
                    self.focus_document(kind);
                    return;
                }
                let world_id = self
                    .project
                    .level_and_world(level_id)
                    .map(|(w, _)| w.id)
                    .unwrap_or_else(|| mv_core::id::WorldId::new(1));
                // Reuse existing unified tab for the same world if already open
                let existing_key = self
                    .open_documents
                    .iter()
                    .find_map(|(k, v)| {
                        v.as_any()
                            .and_then(|a| a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                            .filter(|u| u.world_id == world_id)
                            .map(|_| *k)
                    });
                if let Some(ek) = existing_key {
                    if let Some(doc) = self.open_documents.get_mut(&ek) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            // A paint command focuses its own level on every stroke. Re-entering
                            // the level already on screen rebuilds nothing, but emits events and
                            // used to reset the camera, so skip that no-op transition.
                            if unified.in_world_mode || unified.active_level_id != level_id {
                                let mut cx = mv_ui_api::context::EditorCtx::new(
                                    &self.project,
                                    &self.undo_stack,
                                    &self.session,
                                    &mut self.events,
                                    &mut self.pending_commands,
                                    &*self.assets,
                                );
                                unified.enter_level(level_id, &mut cx);
                            }
                        }
                    }
                    self.focus_document(ek);
                    return;
                }
                let mut view =
                    crate::features::editor::unified_canvas::UnifiedLevelWorldView::new_level(
                        world_id, level_id,
                    );
                Self::apply_canvas_prefs_to_doc(&self.preferences.canvas, &self.project, &mut view);
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Level {:?}", level_id.0);
            }
            DocKind::IsolatedLevel(level_id) => {
                if self.open_documents.contains_key(&kind) {
                    self.focus_document(kind);
                    return;
                }
                let mut view =
                    crate::features::editor::unified_canvas::build_level_document_view(level_id);
                view.state_mut().isolated = true;
                Self::apply_canvas_prefs_to_doc(&self.preferences.canvas, &self.project, &mut view);
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Isolated Level {:?}", level_id.0);
            }
            DocKind::World(world_id) => {
                if self.open_documents.contains_key(&kind) {
                    if let Some(doc) = self.open_documents.get_mut(&kind) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if !unified.in_world_mode {
                                unified.enter_world(&self.project);
                            }
                        }
                    }
                    self.focus_document(kind);
                    return;
                }
                let existing_key = self
                    .open_documents
                    .iter()
                    .find_map(|(k, v)| {
                        v.as_any()
                            .and_then(|a| a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                            .filter(|u| u.world_id == world_id)
                            .map(|_| *k)
                    });
                if let Some(ek) = existing_key {
                    if let Some(doc) = self.open_documents.get_mut(&ek) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if !unified.in_world_mode {
                                unified.enter_world(&self.project);
                            }
                        }
                    }
                    self.focus_document(ek);
                    return;
                }
                let fallback_level_id = self
                    .project
                    .world(world_id)
                    .and_then(|w| w.levels.first().map(|l| l.id))
                    .unwrap_or_else(|| mv_core::id::LevelId::new(1));
                let view =
                    crate::features::editor::unified_canvas::UnifiedLevelWorldView::new_world(
                        world_id,
                        fallback_level_id,
                    );
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened World {:?}", world_id.0);
            }
            DocKind::LayerDef(layer_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Layers;
                self.selected_layer_def = Some(layer_id);
                self.layer_view_state.select_layer(layer_id);
                self.status_message = format!("Opened Layer {:?}", layer_id);
            }
            DocKind::EntityDef(entity_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Entities;
                self.selected_entity_def = Some(entity_id);
                self.entity_view_state.select_entity(entity_id);
                self.status_message = format!("Opened Entity {:?}", entity_id);
            }
            DocKind::TilesetDef(tileset_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Tilesets;
                self.selected_tileset_def = Some(tileset_id);
                self.tileset_view_state.select_tileset(tileset_id);
                self.status_message = format!("Opened Tileset {:?}", tileset_id);
            }
            DocKind::EnumDef(enum_id) => {
                if self.open_documents.contains_key(&kind) {
                    self.focus_document(kind);
                    return;
                }
                let doc = self.registry.create_document(kind).unwrap_or_else(|| {
                    Box::new(
                        crate::features::world::doc_tab_viewer::PlaceholderDocumentView { kind },
                    )
                });
                self.open_documents.insert(kind, doc);
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Enum {:?}", enum_id.0);
            }
            DocKind::ProjectSettings => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Settings;
                self.settings_view_state.focus_project();
                self.status_message = "Opened Project Settings".to_string();
            }
        }
    }

    /// Automatically opens the first level of the project into a document tab and focuses it.
    pub fn open_first_level(&mut self) {
        if let Some(level_id) = self
            .project
            .worlds
            .first()
            .and_then(|w| w.levels.first())
            .map(|l| l.id)
        {
            self.open_document(DocKind::Level(level_id));
            self.session.active_level = Some(level_id);
            self.session.active_document = Some(DocKind::Level(level_id));

            if let Some(first_layer) = self.project.level(level_id).and_then(|l| l.layers.first()) {
                self.session.active_layer = Some(first_layer.def_id);
            }
        }
    }

    /// Focuses an existing open document tab in the dock state.
    pub fn focus_document(&mut self, kind: DocKind) {
        if let Some(pos) = self.dock_state.find_tab(&kind) {
            let _ = self.dock_state.set_active_tab(pos);
        }
    }

    /// Fits the camera of the open unified tab containing `level_id` onto that level.
    pub(super) fn fit_level_camera(&mut self, level_id: mv_core::id::LevelId) {
        let project = &self.project;
        for doc in self.open_documents.values_mut() {
            if let Some(unified) = doc.as_any_mut().and_then(|a| {
                a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
            }) {
                if unified.active_level_id == level_id {
                    unified.fit_active_level(project);
                    break;
                }
            }
        }
    }

    /// Centers the camera of the open unified tab containing `level_id` onto `entity_id`.
    pub(super) fn focus_entity_camera(
        &mut self,
        level_id: mv_core::id::LevelId,
        entity_id: mv_core::id::EntityId,
    ) {
        let project = &self.project;
        for doc in self.open_documents.values_mut() {
            if let Some(unified) = doc.as_any_mut().and_then(|a| {
                a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
            }) {
                if unified.active_level_id == level_id {
                    unified.focus_entity(project, entity_id);
                    break;
                }
            }
        }
    }

    /// Closes an open document tab.
    pub fn close_document(&mut self, kind: &DocKind) {
        self.open_documents.remove(kind);
        self.dock_state.retain_tabs(|t| t != kind);
        if self.session.active_document == Some(*kind) {
            self.session.active_document = None;
            if matches!(kind, DocKind::Level(_) | DocKind::IsolatedLevel(_)) {
                self.session.active_level = None;
            }
        }
    }

    /// Resolves the document tab that owns the central editing surface.
    ///
    /// Focused tabs win; when focus sits on a side dock the main surface's
    /// active tab is used so the top toolbar and layer panels still target the
    /// visibly open level.
    pub fn resolve_active_document(&mut self) -> Option<DocKind> {
        match self
            .dock_state
            .get_surface_mut(egui_dock::SurfaceIndex::main())
        {
            Some(egui_dock::Surface::Main(tree)) => tree.find_active().map(|(_, tab)| *tab),
            _ => None,
        }
    }

    pub(super) fn render_central_documents(&mut self, ui: &mut Ui) {
        self.last_central_rect = Some(ui.max_rect());

        if self.open_documents.is_empty() && self.dock_state.iter_all_tabs().next().is_none() {
            self.session.active_document = None;
            self.session.active_level = None;
            self.session.active_layer = None;
            crate::features::editor::workspace::render_workspace_empty(self, ui);
            return;
        }

        let active_tab = self.resolve_active_document();

        if let Some(active_tab) = active_tab {
            self.session.active_document = Some(active_tab);
            self.session.active_level =
                if let DocKind::Level(lid) | DocKind::IsolatedLevel(lid) = active_tab {
                    Some(lid)
                } else {
                    None
                };
        } else {
            self.session.active_document = None;
            self.session.active_level = None;
        }

        let mut tab_viewer = DocTabViewer {
            project: &self.project,
            open_documents: &mut self.open_documents,
            undo_stack: &self.undo_stack,
            session: &self.session,
            events: &mut self.events,
            pending_commands: &mut self.pending_commands,
            assets: &*self.assets,
            dirty_docs: &self.dirty_docs,
        };

        let dock_style = crate::features::editor::dock_style::style(&theme::Tokens::get(ui.ctx()));
        DockArea::new(&mut self.dock_state)
            .id(Id::new("central_document_dock_area"))
            .style(dock_style)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut tab_viewer);

        // Prune any documents that were closed or became invalid, or that should not be tabs
        let active_tabs: Vec<DocKind> = self
            .dock_state
            .iter_all_tabs()
            .map(|(_, t)| *t)
            .filter(|t| {
                matches!(
                    t,
                    DocKind::Level(_)
                        | DocKind::IsolatedLevel(_)
                        | DocKind::World(_)
                        | DocKind::TilesetDef(_)
                        | DocKind::EnumDef(_)
                )
            })
            .collect();
        self.open_documents
            .retain(|k, v| active_tabs.contains(k) && v.is_valid(&self.project));
        let valid_docs = self.open_documents.keys().copied().collect::<Vec<_>>();
        self.dock_state.retain_tabs(|t| valid_docs.contains(t));
    }
}
