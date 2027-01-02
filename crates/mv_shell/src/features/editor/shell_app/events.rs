//! Deferred command execution, `EditorEvent` dispatch, and entity field `TilePicker` modal.

use mv_core::command::DocKind;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::{bump_sync_rev, layer_content_changed, LayerInstance};
use mv_ui_api::events::EditorEvent;

use super::enum_drafts::{tile_rect_to_tileset_rect, tileset_rect_to_tile_rect};
use super::ShellApp;

impl ShellApp {
    /// Captures a lightweight layer snapshot for the focused level so we can diff
    /// and bump persisted per-layer `sync_rev` signals after execute/undo/redo.
    pub(super) fn snapshot_focus_layers(
        &mut self,
        focus: Option<DocKind>,
    ) -> Option<(LevelId, Vec<LayerInstance>)> {
        let level_id = match focus.or_else(|| self.resolve_active_document()) {
            Some(DocKind::Level(lid) | DocKind::IsolatedLevel(lid)) => lid,
            _ => return None,
        };
        let layers = self.project.level(level_id)?.layers.clone();
        Some((level_id, layers))
    }

    /// Compares before/after layer state, bumps persisted `sync_rev` on every modified
    /// layer (or focused `LayerDef`), and returns the exact changed layer IDs.
    pub(super) fn record_changed_layers(
        &mut self,
        before: Option<(LevelId, Vec<LayerInstance>)>,
        focus: Option<DocKind>,
    ) -> Vec<LayerDefId> {
        if let Some(DocKind::LayerDef(def_id)) = focus {
            if let Some(def) = self.project.defs.layer_mut(def_id) {
                bump_sync_rev(&mut def.sync_rev);
                return vec![def_id];
            }
            return Vec::new();
        }
        let Some((level_id, before_layers)) = before else {
            return Vec::new();
        };
        let Some(level) = self.project.level_mut(level_id) else {
            return Vec::new();
        };
        let mut changed = Vec::new();
        let order_changed = before_layers.len() != level.layers.len()
            || before_layers
                .iter()
                .zip(level.layers.iter())
                .any(|(a, b)| a.def_id != b.def_id);
        for (idx, after_layer) in level.layers.iter_mut().enumerate() {
            let prev = before_layers
                .iter()
                .find(|b| b.def_id == after_layer.def_id);
            let is_changed = match prev {
                None => true,
                Some(b) => layer_content_changed(b, after_layer),
            };
            let moved = order_changed
                && before_layers.get(idx).map(|b| b.def_id) != Some(after_layer.def_id);
            if is_changed || moved {
                bump_sync_rev(&mut after_layer.sync_rev);
                changed.push(after_layer.def_id);
            }
        }
        changed
    }

    /// Processes queued commands and events.
    pub fn process_commands_and_events(&mut self) {
        // 1. Apply queued commands
        let commands = std::mem::take(&mut self.pending_commands);
        for cmd in commands {
            let label = cmd.label();
            let focus = cmd.focus();
            let before_layers = self.snapshot_focus_layers(focus);
            if let Err(e) = self.undo_stack.execute(cmd, &mut self.project) {
                tracing::error!("Error executing {label}: {e}");
                self.status_message = format!("Error executing {label}: {e}");
            } else {
                tracing::info!(
                    target: "mapveil::action",
                    "[{}] {}",
                    self.active_mode.workspace_title(),
                    label
                );
                self.is_dirty = true;
                let changed_layers = self.record_changed_layers(before_layers, focus);
                if let Some(target) = focus.or_else(|| self.resolve_active_document()) {
                    self.dirty_docs.insert(target);
                    if matches!(target, DocKind::World(_)) {
                        if let Some(active) = self.resolve_active_document() {
                            if self
                                .open_documents
                                .get(&active)
                                .and_then(|v| v.as_any())
                                .and_then(|a| {
                                    a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
                                })
                                .is_some_and(|u| {
                                    u.in_world_mode && DocKind::World(u.world_id) == target
                                })
                            {
                                self.dirty_docs.insert(active);
                            }
                        }
                    }
                }
                self.godot_sync.notify_level_changed_with_layers(
                    &self.project,
                    &label,
                    focus,
                    &changed_layers,
                );
                self.status_message = label;
                self.focus_command_target(focus);
            }
        }

        // 2. Handle emitted events
        let events = std::mem::take(&mut self.events);
        for event in events {
            match event {
                EditorEvent::OpenDocument(kind) => {
                    self.open_document(kind);
                    if kind != DocKind::ProjectSettings {
                        self.session.active_document = Some(kind);
                        if let DocKind::Level(lid) | DocKind::IsolatedLevel(lid) = kind {
                            self.session.active_level = Some(lid);
                            self.fit_level_camera(lid);
                        }
                    }
                }
                EditorEvent::FocusDocument(kind) => {
                    if kind == DocKind::ProjectSettings {
                        self.open_document(kind);
                    } else {
                        self.focus_document(kind);
                        self.session.active_document = Some(kind);
                        if let DocKind::Level(lid) | DocKind::IsolatedLevel(lid) = kind {
                            self.session.active_level = Some(lid);
                        }
                    }
                }
                EditorEvent::FocusEntity {
                    level_id,
                    entity_id,
                } => {
                    self.open_document(DocKind::Level(level_id));
                    self.session.active_document = Some(DocKind::Level(level_id));
                    self.session.active_level = Some(level_id);
                    self.focus_entity_camera(level_id, entity_id);
                }
                EditorEvent::CloseDocument(kind) => {
                    self.close_document(&kind);
                }
                EditorEvent::Status(msg) => self.status_message = msg,
                EditorEvent::SelectionChanged(sel) => {
                    tracing::debug!("Selection changed: {sel:?}");
                    self.session.selection = sel;
                }
                EditorEvent::SetActiveLevel(id) => {
                    self.session.active_level = id;
                }
                EditorEvent::SetActiveLayer(id) => {
                    if self.session.active_layer != id {
                        self.session.selection = mv_ui_api::selection::Selection::None;
                    }
                    self.session.active_layer = id;
                }
                EditorEvent::SetSelectedAutoRule { group_id, rule_id } => {
                    self.session.selected_auto_rule_group = group_id;
                    self.session.selected_auto_rule = rule_id;
                    self.layer_view_state.selected_group_id = group_id;
                    self.layer_view_state.selected_rule_id = rule_id;
                }
                EditorEvent::SetActiveTool(name) => {
                    if let Some(raw) = name.strip_prefix("Place #") {
                        if let Ok(uid) = raw.trim().parse::<u64>() {
                            let id = mv_core::id::EntityDefId::new(uid);
                            if self.project.defs.entity(id).is_some() {
                                self.selected_entity_def = Some(id);
                            }
                        }
                    }
                    self.session.active_tool_name = name;
                }
                EditorEvent::SetTileSelection(ts) => {
                    self.session.tile_selection = ts;
                }
                EditorEvent::SetActiveIntGridValue(val) => {
                    self.session.active_intgrid_value = val;
                }
                EditorEvent::SetCanvasPickMode(mode) => {
                    self.session.pick_mode = mode;
                }
                EditorEvent::PickEntityRef {
                    source_level_id,
                    source_entity_id,
                    field_name,
                    array_index,
                    target_level_id,
                    target_entity_id,
                } => {
                    let source_ent = self
                        .project
                        .level(source_level_id)
                        .and_then(|l| l.entity(source_entity_id))
                        .cloned();
                    let Some(ent) = source_ent else {
                        self.session.pick_mode = None;
                        self.status_message = "Source entity no longer exists".to_string();
                        continue;
                    };
                    let next_val = match array_index {
                        None => mv_core::fields::FieldValue::EntityRef(Some(target_entity_id)),
                        Some(idx) => {
                            let mut items = match ent.fields.get(&field_name) {
                                Some(mv_core::fields::FieldValue::Array(v)) => v.clone(),
                                _ => Vec::new(),
                            };
                            if idx < items.len() {
                                items[idx] =
                                    mv_core::fields::FieldValue::EntityRef(Some(target_entity_id));
                            } else {
                                items.push(mv_core::fields::FieldValue::EntityRef(Some(
                                    target_entity_id,
                                )));
                            }
                            mv_core::fields::FieldValue::Array(items)
                        }
                    };
                    let cmd = mv_feature_entities::SetEntityFieldValuesCommand::new(
                        source_level_id,
                        vec![mv_feature_entities::EntityFieldUpdate {
                            entity_id: source_entity_id,
                            field_name,
                            value: next_val,
                        }],
                    );
                    self.execute_command(Box::new(cmd));
                    let target_lvl_name = self
                        .project
                        .level(target_level_id)
                        .map(|l| l.name.clone())
                        .unwrap_or_else(|| format!("Level {}", target_level_id.0));
                    self.session.pick_mode = None;
                    self.status_message =
                        format!("Linked Entity #{} ({target_lvl_name})", target_entity_id.0);
                }
                EditorEvent::OpenEntityFieldTilePicker {
                    level_id,
                    entity_ids,
                    field_name,
                    array_index,
                    tileset_id,
                    current_rect,
                } => {
                    let target_ts = tileset_id
                        .or_else(|| current_rect.map(|r| r.tileset_id))
                        .or_else(|| self.project.defs.atlas_tilesets().next().map(|t| t.id));
                    if let Some(ts_id) = target_ts {
                        let mut picker = crate::shared::ui::tile_picker::TilePicker::new();
                        picker.set_project_root(
                            self.project_path.as_deref().and_then(|p| p.parent()),
                        );
                        picker.project_tilesets = self
                            .project
                            .defs
                            .atlas_tilesets()
                            .map(|ts| (ts.id, ts.name.clone()))
                            .collect();
                        let selected_rect = current_rect.and_then(|r| {
                            let ts = self.project.defs.tileset(ts_id)?;
                            Some(tileset_rect_to_tile_rect(r, ts))
                        });
                        picker.open(None, Some(ts_id), selected_rect);
                        self.entity_field_tile_picker =
                            Some((level_id, entity_ids, field_name, array_index, picker));
                    } else {
                        self.status_message = "No tileset available in project".to_string();
                    }
                }
                EditorEvent::BrowseEntityFieldFile {
                    level_id,
                    entity_ids,
                    field_name,
                    array_index,
                    accept_extensions,
                } => {
                    if let Some(rel) = crate::shared::file_dialog::pick_file_relative_to(
                        self.project_path.as_deref().and_then(|p| p.parent()),
                        &accept_extensions,
                    ) {
                        let updates: Vec<mv_feature_entities::EntityFieldUpdate> = entity_ids
                            .iter()
                            .filter_map(|&eid| {
                                let ent = self.project.level(level_id)?.entity(eid)?;
                                let next_val = match array_index {
                                    None => mv_core::fields::FieldValue::FilePath(rel.clone()),
                                    Some(idx) => {
                                        let mut arr = match ent.fields.get(&field_name) {
                                            Some(mv_core::fields::FieldValue::Array(v)) => {
                                                v.clone()
                                            }
                                            _ => Vec::new(),
                                        };
                                        if idx < arr.len() {
                                            arr[idx] =
                                                mv_core::fields::FieldValue::FilePath(rel.clone());
                                        }
                                        mv_core::fields::FieldValue::Array(arr)
                                    }
                                };
                                Some(mv_feature_entities::EntityFieldUpdate {
                                    entity_id: eid,
                                    field_name: field_name.clone(),
                                    value: next_val,
                                })
                            })
                            .collect();
                        if !updates.is_empty() {
                            self.execute_command(Box::new(
                                mv_feature_entities::SetEntityFieldValuesCommand::new(
                                    level_id, updates,
                                ),
                            ));
                        }
                    }
                }
                event @ (EditorEvent::OpenEntityFieldTextEditor { .. }
                | EditorEvent::OpenLevelFieldTextEditor { .. }
                | EditorEvent::OpenEntityDefFieldDefaultTextEditor { .. }
                | EditorEvent::OpenLevelFieldDefDefaultTextEditor { .. }) => {
                    crate::features::editor::field_text_editor::handle_open_event(self, &event);
                }
                EditorEvent::OpenLevelCustomFieldsModal => {
                    self.level_fields_modal.open = true;
                }
                EditorEvent::ImportLevel {
                    world_id,
                    world_pos,
                } => {
                    let worlds_dir = self
                        .project_path
                        .as_deref()
                        .and_then(|p| p.parent())
                        .map(|d| d.join("worlds"));
                    let initial_dir = worlds_dir
                        .as_deref()
                        .filter(|d| d.exists())
                        .or_else(|| self.project_path.as_deref().and_then(|p| p.parent()));
                    let paths = crate::shared::file_dialog::pick_level_files(initial_dir);
                    let mut cursor = world_pos;
                    let mut imported_count = 0usize;
                    for path in &paths {
                        if let Some(size) = self.import_level_from_path(world_id, path, cursor) {
                            imported_count += 1;
                            // Next level goes to the right of this one with a 64 px gap.
                            cursor =
                                cursor.map(|p| glam::IVec2::new(p.x + size.x as i32 + 64, p.y));
                        }
                    }
                    if paths.len() > 1 {
                        self.status_message =
                            format!("Imported {imported_count} of {} levels", paths.len());
                    }
                }
                EditorEvent::SaveProject => {
                    if let Some(path) = self.project_path.clone() {
                        if let Err(e) = mv_io::save_project(&self.project, &path) {
                            tracing::error!("Failed to save project: {e}");
                            self.status_message = format!("Failed to save project: {e}");
                        } else {
                            self.clear_dirty();
                            self.launcher.opened_settings_from_launcher = false;
                            self.status_message = format!("Saved project to {}", path.display());
                        }
                    } else {
                        tracing::warn!("Cannot save project: no project path configured");
                        self.status_message =
                            "Save failed: no project path configured (specify path or open project first)".to_string();
                    }
                }
            }
        }
        self.session.active_entity_def = self.selected_entity_def;
    }

    /// Renders the shared `TilePicker` modal for entity instance `Tile` / `Array<Tile>` fields.
    pub fn render_entity_field_tile_picker(&mut self, ctx: &egui::Context) {
        use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
        use mv_core::fields::FieldValue;
        use mv_feature_entities::field_instance_commands::{
            EntityFieldUpdate, SetEntityFieldValuesCommand,
        };

        let Some((level_id, entity_ids, field_name, array_index, mut picker)) =
            self.entity_field_tile_picker.take()
        else {
            return;
        };
        let Some(ts_id) = picker.tileset_id else {
            return;
        };
        let Some(ts) = self.project.defs.tileset(ts_id).cloned() else {
            return;
        };
        let ts_data = TilesetData::from(&ts);
        let current_sel = picker.selected_tile_rect;
        picker.set_project_root(self.project_path.as_deref().and_then(|p| p.parent()));

        let mut close = false;
        match picker.show(ctx, &ts_data, current_sel) {
            TilePickerEvent::Selected(tile_rect) => {
                let rect = tile_rect_to_tileset_rect(tile_rect, &ts);
                let mut updates = Vec::new();
                if let Some(level) = self.project.level(level_id) {
                    for ent_id in &entity_ids {
                        let next_val = match array_index {
                            None => FieldValue::Tile(Some(rect)),
                            Some(idx) => {
                                let mut items = level
                                    .entity(*ent_id)
                                    .and_then(|e| match e.fields.get(&field_name) {
                                        Some(FieldValue::Array(v)) => Some(v.clone()),
                                        _ => None,
                                    })
                                    .unwrap_or_default();
                                if idx < items.len() {
                                    items[idx] = FieldValue::Tile(Some(rect));
                                } else {
                                    items.push(FieldValue::Tile(Some(rect)));
                                }
                                FieldValue::Array(items)
                            }
                        };
                        updates.push(EntityFieldUpdate {
                            entity_id: *ent_id,
                            field_name: field_name.clone(),
                            value: next_val,
                        });
                    }
                }
                if !updates.is_empty() {
                    self.execute_command(Box::new(SetEntityFieldValuesCommand::new(
                        level_id, updates,
                    )));
                }
                close = true;
            }
            TilePickerEvent::Closed => {
                close = true;
            }
            TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
        }

        if !close {
            self.entity_field_tile_picker =
                Some((level_id, entity_ids, field_name, array_index, picker));
        }
    }
}
