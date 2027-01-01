//! Top-level Editor window frame layout (`ShellApp::ui`).

use egui::{CentralPanel, Panel, Ui};
use mv_canvas::theme;
use mv_core::command::DocKind;
use mv_ui_api::events::EditorEvent;

use super::ShellApp;
use crate::features::editor::dock_layout::DockSlotLocation;

impl ShellApp {
    /// Renders the complete Editor shell UI inside a top-level egui `Ui`.
    pub fn ui(&mut self, ui: &mut Ui) {
        if ui.input(|i| i.viewport().close_requested()) {
            self.request_close(ui.ctx());
        }
        let frame_nr = ui.ctx().cumulative_frame_nr();
        let floating_modal_open = ui.ctx().data(|d| {
            d.get_temp::<u64>(egui::Id::new("mv_floating_modal_frame"))
                .is_some_and(|f| f + 1 >= frame_nr)
        });
        let modal_open = self.is_modal_dialog_open() || floating_modal_open;
        self.session.modal_open = modal_open;
        self.session.world_zoom_out_threshold_pct = self
            .preferences
            .general
            .world_zoom_out_threshold_pct
            .clamp(10, 80);
        // Apply results from asynchronous file dialogs without blocking this frame.
        self.poll_file_dialogs();
        if !self.pending_file_dialogs.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }

        // Poll background GitHub Releases updater and trigger optional startup check once.
        self.updater
            .maybe_check_on_startup(self.preferences.system.check_updates_on_startup);
        if self.updater.poll() || self.updater.is_busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
        }
        if self.updater.take_pending_close() {
            self.allow_close_with_unsaved = false;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Ensure registered panels are tracked in dock layout
        for panel in self.registry.panels() {
            self.dock_layout
                .ensure_panel(panel.id(), DockSlotLocation::Left);
        }

        if !modal_open {
            crate::features::editor::menu::handle_global_shortcuts(self, ui.ctx());
        }

        let tokens = theme::Tokens::get(ui.ctx());

        // 1. Top menu bar
        ui.add_enabled_ui(!modal_open, |ui| {
            Panel::top("menu_bar")
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::editor::menu::render_menu_bar(self, ui);
                });

            // 2. Bottom status bar: app-wide chrome, shown in every workspace.
            Panel::bottom("status_bar")
                .exact_size(theme::STATUS_H)
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::editor::status_bar::render_status_bar(self, ui);
                });

            // Never render the Launcher UI inside the Editor window.
            // When `launcher.visible` is requested from the Editor, `MapveilApp` spawns
            // the standalone `--launcher` subprocess and closes this window cleanly.
            if self.launcher.visible && !self.launcher.standalone {
                return;
            }

            let min_applied_id = egui::Id::new("mv_main_min_inner_size_80_applied");

            // 2b. Vertical left workspace rail (Editor, Layers, Entities, Tilesets, Enums)
            let hide_rail_for_launcher_settings = self.active_mode
                == crate::features::editor::app_mode::AppMode::Settings
                && self.launcher.opened_settings_from_launcher;
            if !hide_rail_for_launcher_settings {
                Panel::left("workspace_rail")
                    .exact_size(crate::features::editor::app_mode::WORKSPACE_RAIL_WIDTH)
                    .resizable(false)
                    .frame(
                        egui::Frame::new()
                            .fill(tokens.panel)
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show(ui, |ui| {
                        crate::features::editor::app_mode::render_workspace_rail(
                            ui,
                            &mut self.active_mode,
                            self.enum_unsaved,
                            self.preferences.general.enable_editor_workspace,
                            &tokens,
                        );
                        let rail_rect = ui.max_rect();
                        ui.painter().vline(
                            rail_rect.right() - 0.5,
                            rail_rect.y_range(),
                            tokens.outline(),
                        );
                    });
            }
            if let Some(mon) = ui.input(|i| i.viewport().monitor_size) {
                let min_size = mon * 0.8;
                if !ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(min_applied_id).unwrap_or(false))
                {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min_size));
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                    ui.ctx().data_mut(|d| d.insert_temp(min_applied_id, true));
                }
                let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                if !is_maximized {
                    if let Some(inner) = ui.input(|i| i.viewport().inner_rect) {
                        if inner.width() + 1.0 < min_size.x || inner.height() + 1.0 < min_size.y {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(
                                egui::vec2(
                                    inner.width().max(min_size.x),
                                    inner.height().max(min_size.y),
                                ),
                            ));
                        }
                    }
                }
            }
            match self.active_mode {
                crate::features::editor::app_mode::AppMode::Editor => {
                    // Keep `active_layer` valid so Flyout/Floating panels never show
                    // "No layer selected." when the active level has layers.
                    if let Some(lid) = self.session.active_level {
                        let valid = self
                            .session
                            .active_layer
                            .is_some_and(|id| self.project.defs.layer(id).is_some());
                        if !valid {
                            let fallback = self
                                .project
                                .level(lid)
                                .and_then(|lvl| {
                                    lvl.ordered_layer_def_ids(&self.project.defs.layers)
                                        .into_iter()
                                        .next()
                                })
                                .or_else(|| self.project.defs.layers.first().map(|d| d.id));
                            self.session.active_layer = fallback;
                        }
                    }
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(
                            egui::Id::new("mapveil.asset_explorer.config"),
                            self.preferences.asset_explorer.clone(),
                        );
                    });
                    let mut dock_geometry =
                        crate::features::editor::dock_panels::DockGeometry::default();
                    const DOCK_MIN_WIDTH: f32 = 240.0;
                    // Panels are user-resizable but never auto-wide: content is clipped to the
                    // width the user chose, so the layout cannot shift as rows change.
                    const DOCK_MAX_WIDTH: f32 = 560.0;

                    // 3. Left dock panel
                    if !self.dock_layout.left.panels.is_empty() {
                        let left_panel = if self.dock_layout.left.iconic {
                            Panel::left("left_dock")
                                .resizable(false)
                                .show_separator_line(false)
                                .exact_size(crate::features::editor::dock_layout::ICONIC_RAIL_WIDTH)
                        } else {
                            Panel::left("left_dock")
                                .resizable(true)
                                .show_separator_line(false)
                                .default_size(
                                    self.dock_layout
                                        .left
                                        .width
                                        .clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH),
                                )
                                .min_size(DOCK_MIN_WIDTH)
                                .max_size(DOCK_MAX_WIDTH)
                        };
                        left_panel
                            .frame(
                                egui::Frame::new()
                                    .fill(tokens.panel)
                                    .inner_margin(egui::Margin::ZERO),
                            )
                            .show(ui, |ui| {
                                let panel_rect = ui.max_rect();
                                if !self.dock_layout.left.iconic {
                                    ui.set_min_width(DOCK_MIN_WIDTH);
                                    self.dock_layout.left.width =
                                        ui.max_rect().width().clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH);
                                    crate::shared::ui::split_panel::lock_panel_content_width(
                                        ui,
                                        |ui| {
                                            dock_geometry.left = Some(
                                            crate::features::editor::dock_panels::render_dock_slot(
                                                self,
                                                ui,
                                                DockSlotLocation::Left,
                                            ),
                                        );
                                        },
                                    );
                                } else {
                                    dock_geometry.left = Some(
                                        crate::features::editor::dock_panels::render_dock_slot(
                                            self,
                                            ui,
                                            DockSlotLocation::Left,
                                        ),
                                    );
                                }
                                ui.painter().rect_stroke(
                                    panel_rect,
                                    egui::CornerRadius::ZERO,
                                    tokens.outline(),
                                    egui::StrokeKind::Inside,
                                );
                            });
                    }
                    // 4. Right dock panel
                    if !self.dock_layout.right.panels.is_empty() {
                        let right_panel = if self.dock_layout.right.iconic {
                            Panel::right("right_dock")
                                .resizable(false)
                                .show_separator_line(false)
                                .exact_size(crate::features::editor::dock_layout::ICONIC_RAIL_WIDTH)
                        } else {
                            Panel::right("right_dock")
                                .resizable(true)
                                .show_separator_line(false)
                                .default_size(
                                    self.dock_layout
                                        .right
                                        .width
                                        .clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH),
                                )
                                .min_size(DOCK_MIN_WIDTH)
                                .max_size(DOCK_MAX_WIDTH)
                        };
                        right_panel
                            .frame(
                                egui::Frame::new()
                                    .fill(tokens.panel)
                                    .inner_margin(egui::Margin::ZERO),
                            )
                            .show(ui, |ui| {
                                let panel_rect = ui.max_rect();
                                if !self.dock_layout.right.iconic {
                                    ui.set_min_width(DOCK_MIN_WIDTH);
                                    self.dock_layout.right.width =
                                        ui.max_rect().width().clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH);
                                    crate::shared::ui::split_panel::lock_panel_content_width(
                                        ui,
                                        |ui| {
                                            dock_geometry.right = Some(
                                            crate::features::editor::dock_panels::render_dock_slot(
                                                self,
                                                ui,
                                                DockSlotLocation::Right,
                                            ),
                                        );
                                        },
                                    );
                                } else {
                                    dock_geometry.right = Some(
                                        crate::features::editor::dock_panels::render_dock_slot(
                                            self,
                                            ui,
                                            DockSlotLocation::Right,
                                        ),
                                    );
                                }
                                ui.painter().rect_stroke(
                                    panel_rect,
                                    egui::CornerRadius::ZERO,
                                    tokens.outline(),
                                    egui::StrokeKind::Inside,
                                );
                            });
                    }
                    // 5. Bottom dock (collapsible)
                    dock_geometry.bottom =
                        crate::features::editor::dock_panels::render_bottom_dock(self, ui);
                    // 6. Central document area (egui_dock)
                    CentralPanel::default()
                        .frame(
                            egui::Frame::new()
                                .fill(tokens.bg)
                                .inner_margin(egui::Margin::ZERO),
                        )
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            crate::features::editor::toolbar::render_editor_toolbar(self, ui);
                            self.render_central_documents(ui);
                        });

                    // 7. Floating Panels (side flyouts removed: clicking rail icons expands the dock)
                    crate::features::editor::dock_panels::render_floating_panels(
                        self,
                        ui.ctx(),
                        modal_open,
                    );

                    // 8. Drag preview, drop indicator and drop completion.
                    crate::features::editor::dock_panels::handle_drag_and_drop(
                        self,
                        ui,
                        &dock_geometry,
                    );

                    // 7b. Floating definition windows
                    crate::features::layers::window::render_layer_window(self, ui.ctx());
                    crate::features::entities::window::render_entities_window(self, ui.ctx());
                    crate::features::editor::level_fields_modal::render_level_fields_modal(
                        self,
                        ui.ctx(),
                    );
                    self.render_entity_field_tile_picker(ui.ctx());
                }
                crate::features::editor::app_mode::AppMode::Layers => {
                    crate::features::layers::view::render_layer_view(self, ui);
                }
                crate::features::editor::app_mode::AppMode::Entities => {
                    crate::features::entities::view::render_entity_view(self, ui);
                }
                crate::features::editor::app_mode::AppMode::Enums => {
                    crate::features::enums::view::render_enum_view(self, ui);
                }
                crate::features::editor::app_mode::AppMode::Tilesets => {
                    crate::features::tileset::view::render_tileset_view(self, ui);
                }
                crate::features::editor::app_mode::AppMode::Settings => {
                    crate::features::settings::view::render_settings_view(self, ui);
                }
            }
        });

        crate::features::editor::field_text_editor::render_field_text_editor(self, ui.ctx());
        self.render_unsaved_close_dialog(ui.ctx());
        crate::features::editor::disclaimer_dialog::render_disclaimer_dialog(self, ui.ctx());
        crate::features::editor::update_dialog::render_update_dialog(self, ui.ctx());
        crate::features::editor::export_window::render_export_window(self, ui.ctx());

        // Drain any log detail request emitted inside ConsolePanel (which lives inside `bottom_dock`).
        let pending_detail_id =
            egui::Id::new(crate::features::editor::console::panel::PENDING_LOG_DETAIL_ID);
        if let Some(req) = ui.ctx().data_mut(|d| {
            let v = d
                .get_temp::<crate::features::editor::console::CollapsedLogEntry>(pending_detail_id);
            if v.is_some() {
                d.remove::<crate::features::editor::console::CollapsedLogEntry>(pending_detail_id);
            }
            v
        }) {
            self.log_detail_modal = Some(req);
            self.session.modal_open = true;
        }
        if let Some(detail) = self.log_detail_modal.clone() {
            let mut cx = mv_ui_api::context::EditorCtx::new(
                &self.project,
                &self.undo_stack,
                &self.session,
                &mut self.events,
                &mut self.pending_commands,
                &*self.assets,
            );
            if crate::features::editor::console::detail_modal::render_log_detail_modal(
                ui.ctx(),
                &tokens,
                &detail,
                &mut cx,
            ) {
                self.log_detail_modal = None;
            }
        }

        crate::features::editor::search_palette::render_search_palette(self, ui.ctx());

        if self.preferences.system.auto_save_enabled && self.is_dirty && self.project_path.is_some()
        {
            let now = ui.input(|i| i.time);
            if self.last_auto_save_time <= 0.0 {
                self.last_auto_save_time = now;
            } else {
                let interval = self.preferences.system.auto_save_interval_secs.max(30) as f64;
                if now - self.last_auto_save_time >= interval {
                    self.last_auto_save_time = now;
                    self.events.push(EditorEvent::SaveProject);
                }
            }
        }

        // Sync `active_world_mode` from the active central document
        let prev_world_mode = self.session.active_world_mode;
        let active_doc = self.resolve_active_document();
        let unified = active_doc
            .and_then(|kind| self.open_documents.get(&kind))
            .and_then(|doc| doc.as_any())
            .and_then(|any| {
                any.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
            });
        let next_world_mode = match unified {
            Some(view) if view.in_world_mode => Some(view.world_id),
            Some(_) => None,
            None => active_doc.and_then(|kind| match kind {
                DocKind::World(wid) => Some(wid),
                _ => None,
            }),
        };
        self.session.active_world_mode = next_world_mode;

        // The tab key never changes once open, so derive the visible level (and a valid
        // layer) from the unified view itself; otherwise the Inspector describes the
        // level the tab was created for instead of the one on screen.
        if let Some(view) = unified {
            if view.in_world_mode {
                // World Mode has no active level of its own: the Inspector and Layers
                // follow whatever the world canvas has selected, including nothing.
                self.session.active_level = view.world_view.state().selected_level;
            } else {
                self.session.active_level = Some(view.level_view.level_id());
            }
        }
        // A layer kept from another world may not match this world's tag filter; keep any
        // matching project layer definition active even when the current level has not yet
        // created a per-level `LayerInstance` (layers instantiate lazily on first edit).
        if next_world_mode.is_none() {
            let layer_valid = self
                .session
                .active_level
                .and_then(|id| self.project.level_and_world(id))
                .zip(self.session.active_layer)
                .is_some_and(|((world, _level), layer_id)| {
                    self.project
                        .defs
                        .layer(layer_id)
                        .is_some_and(|def| world.layer_matches(def))
                });
            if !layer_valid {
                self.session.active_layer = None;
            }
        }

        if prev_world_mode.is_none() && next_world_mode.is_some() {
            self.dock_layout
                .right
                .set_active(mv_ui_api::view::PanelId::new("inspector"));
        }

        self.godot_sync.flush_pending(&self.project);
        // 8. Process deferred commands and events
        let had_pending = !self.pending_commands.is_empty() || !self.events.is_empty();
        self.process_commands_and_events();
        if had_pending {
            ui.ctx().request_repaint();
        }
    }
}
