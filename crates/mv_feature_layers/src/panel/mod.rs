//! Dockable panel listing the active level's layers in its own render order,
//! with a drag handle on every layer item for per-level reordering (including
//! moving layers between groups) without affecting the Layers workspace.

mod card;
mod drag;

use card::render_layer_card;
use drag::{build_reorder_command, compute_drop_target, LayerDropTarget};
use egui::{
    vec2, CornerRadius, CursorIcon, FontId, Frame, Id, LayerId, Margin, Order, Pos2, Rect,
    RichText, ScrollArea, Stroke, StrokeKind, TextEdit, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{collapsible_group, hline};
use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::id::LayerDefId;
use mv_core::level::Level;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::view::{PanelId, PanelView};

/// Deferred actions emitted during UI traversal to prevent borrow conflicts with `cx.project()`.
#[derive(Default)]
pub(super) struct ActionQueue {
    commands: Vec<Box<dyn Command>>,
    events: Vec<EditorEvent>,
}

impl ActionQueue {
    pub(super) fn exec(&mut self, cmd: impl Command + 'static) {
        self.commands.push(Box::new(cmd));
    }

    pub(super) fn emit(&mut self, event: EditorEvent) {
        self.events.push(event);
    }
}

/// Dockable panel view for inspecting, selecting, and reordering the layers of a level.
#[derive(Default)]
pub struct LayersPanel {
    search_query: String,
    dragging_layer: Option<LayerDefId>,
}

impl LayersPanel {
    /// Identifier constant for the Layers dockable panel.
    pub const PANEL_ID: &'static str = "layers";

    /// Creates a new `LayersPanel`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Resolves the effective group shown for `def` on `level_opt`.
/// Uses `LayerInstance::ui_group` when set (`Some("")` = ungrouped), otherwise
/// falls back to `def.ui_tags.first()`.
fn effective_group<'a>(def: &'a LayerDef, level_opt: Option<&'a Level>) -> Option<&'a str> {
    if let Some(ov) = level_opt
        .and_then(|lvl| lvl.layer(def.id))
        .and_then(|inst| inst.ui_group.as_deref())
    {
        if ov.is_empty() {
            None
        } else {
            Some(ov)
        }
    } else {
        def.ui_tags.first().map(String::as_str)
    }
}

impl PanelView for LayersPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Layers"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let t = Tokens::get(ui.ctx());
        if cx.active_world_mode().is_some() {
            self.dragging_layer = None;
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("World mode active").size(11.5).color(t.muted));
                ui.label(
                    RichText::new("Edit World & Level properties in Inspector.")
                        .size(10.5)
                        .color(t.faint),
                );
            });
            return;
        }
        let project = cx.project();
        let active_level_id = cx.active_level().or_else(|| match cx.active_document() {
            Some(DocKind::Level(id) | DocKind::IsolatedLevel(id)) => Some(id),
            _ => None,
        });
        let Some(lvl) = active_level_id.and_then(|lid| project.level(lid)) else {
            self.dragging_layer = None;
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("No level open").size(11.5).color(t.muted));
                ui.label(
                    RichText::new("Open a level tab to view its layers.")
                        .size(10.5)
                        .color(t.faint),
                );
            });
            return;
        };
        let level_opt = Some(lvl);
        let active_layer_id = cx.active_layer();
        let mut actions = ActionQueue::default();

        let active_world = active_level_id
            .and_then(|lid| project.level_and_world(lid))
            .map(|(w, _)| w);

        // Use the active level's own layer order so reordering in the Layers
        // workspace does not affect this panel or canvas.
        let ordered_ids: Vec<LayerDefId> = lvl.ordered_layer_def_ids(&project.defs.layers);

        let all_layer_defs: Vec<LayerDef> = ordered_ids
            .iter()
            .filter_map(|id| project.defs.layer(*id))
            .filter(|def| !def.hide_in_list)
            .filter(|def| active_world.is_none_or(|w| w.layer_matches(def)))
            .cloned()
            .collect();
        let total_count = all_layer_defs.len();
        let has_project_layers = !project.defs.layers.is_empty();

        // Single header: icon + title + count.
        ui.horizontal(|ui| {
            ui.label(Icon::Layer.rich(ui.ctx(), 14.0, t.accent_ink));
            ui.label(
                RichText::new("LAYERS")
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ui.ctx())))
                    .color(t.ink_strong),
            );
            ui.label(
                RichText::new(format!("{total_count}"))
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_for(ui.ctx())))
                    .color(t.muted),
            );
        });

        hline(ui);

        // Search input.
        ui.horizontal(|ui| {
            ui.label(Icon::Search.rich(ui.ctx(), 12.0, t.faint));
            ui.add(
                TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search layers...")
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(4.0);

        let query = self.search_query.trim().to_lowercase();
        let filtered_layers: Vec<LayerDef> = all_layer_defs
            .into_iter()
            .filter(|def| query.is_empty() || def.name.to_lowercase().contains(&query))
            .collect();

        // Collect all unique group names across the level's layers (both overrides and ui_tags).
        let mut group_names: Vec<String> = Vec::new();
        for def in &filtered_layers {
            if let Some(g) = effective_group(def, level_opt) {
                if !group_names
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(g))
                {
                    group_names.push(g.to_string());
                }
            }
        }

        let mut card_geoms: Vec<(LayerDefId, Rect, Option<String>)> = Vec::new();
        let mut group_geoms: Vec<(String, Option<LayerDefId>, Rect)> = Vec::new();
        let mut started_drag: Option<LayerDefId> = None;

        let can_drag = level_opt.is_some();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered_layers.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        if !has_project_layers {
                            ui.label(RichText::new("No layers in project.").color(t.muted));
                            ui.label(
                                RichText::new("Create layer definitions in the Layers workspace.")
                                    .color(t.faint),
                            );
                        } else if query.is_empty() {
                            ui.label(
                                RichText::new("No layers available for this world.").color(t.muted),
                            );
                        } else {
                            ui.label(RichText::new("No layers match the search.").color(t.muted));
                        }
                    });
                    return;
                }

                if group_names.is_empty() {
                    for def in &filtered_layers {
                        let (rect, drag_start) = render_layer_card(
                            ui,
                            &t,
                            def,
                            active_layer_id,
                            level_opt,
                            "",
                            can_drag,
                            self.dragging_layer == Some(def.id),
                            &mut actions,
                        );
                        card_geoms.push((def.id, rect, None));
                        if drag_start {
                            started_drag = Some(def.id);
                        }
                    }
                } else {
                    for def in filtered_layers
                        .iter()
                        .filter(|d| effective_group(d, level_opt).is_none())
                    {
                        let (rect, drag_start) = render_layer_card(
                            ui,
                            &t,
                            def,
                            active_layer_id,
                            level_opt,
                            "__untagged__",
                            can_drag,
                            self.dragging_layer == Some(def.id),
                            &mut actions,
                        );
                        card_geoms.push((def.id, rect, None));
                        if drag_start {
                            started_drag = Some(def.id);
                        }
                    }
                    for tag in &group_names {
                        let group_layers: Vec<&LayerDef> = filtered_layers
                            .iter()
                            .filter(|d| {
                                effective_group(d, level_opt)
                                    .is_some_and(|g| g.eq_ignore_ascii_case(tag))
                            })
                            .collect();
                        if group_layers.is_empty() {
                            continue;
                        }
                        let first_member = group_layers.first().map(|d| d.id);
                        let hdr_top = ui.cursor().min.y;
                        let width = ui.available_width().max(1.0);
                        group_geoms.push((
                            tag.clone(),
                            first_member,
                            Rect::from_min_size(
                                Pos2::new(ui.cursor().min.x, hdr_top),
                                vec2(width, 28.0),
                            ),
                        ));
                        collapsible_group(
                            ui,
                            &t,
                            Id::new(("layers_panel_ui_tag", tag.to_lowercase())),
                            tag,
                            group_layers.len(),
                            Some(t.accent),
                            |ui| {
                                for def in group_layers {
                                    let (rect, drag_start) = render_layer_card(
                                        ui,
                                        &t,
                                        def,
                                        active_layer_id,
                                        level_opt,
                                        tag,
                                        can_drag,
                                        self.dragging_layer == Some(def.id),
                                        &mut actions,
                                    );
                                    card_geoms.push((def.id, rect, Some(tag.clone())));
                                    if drag_start {
                                        started_drag = Some(def.id);
                                    }
                                }
                            },
                        );
                        ui.add_space(6.0);
                    }
                }
            });

        if let Some(id) = started_drag {
            self.dragging_layer = Some(id);
        }

        // Drag preview, drop indicator, and drop commit (per-level only).
        if let Some(drag_id) = self.dragging_layer {
            let ctx = ui.ctx();
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || level_opt.is_none() {
                self.dragging_layer = None;
            } else if let Some(pointer) = ctx.pointer_interact_pos() {
                ctx.set_cursor_icon(CursorIcon::Grabbing);

                // Floating drag ghost pill.
                let drag_name = project
                    .defs
                    .layer(drag_id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("Layer");
                egui::Area::new(Id::new("layers_panel_drag_ghost"))
                    .order(Order::Tooltip)
                    .fixed_pos(pointer + vec2(12.0, 12.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(t.panel)
                            .stroke(Stroke::new(1.0, t.accent))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(drag_name)
                                        .size(11.5)
                                        .strong()
                                        .color(t.ink_strong),
                                );
                            });
                    });

                let drop_target = compute_drop_target(pointer, drag_id, &card_geoms, &group_geoms);
                if let Some(ref target) = drop_target {
                    let painter = ctx.layer_painter(LayerId::new(
                        Order::Foreground,
                        Id::new("layers_panel_drop_indicator"),
                    ));
                    match target {
                        LayerDropTarget::Card {
                            line_y, x_range, ..
                        } => {
                            painter.hline(*x_range, *line_y, Stroke::new(2.0, t.accent));
                        }
                        LayerDropTarget::GroupHeader { rect, .. } => {
                            painter.rect(
                                *rect,
                                CornerRadius::same(3),
                                theme::tint(t.accent, 0.14),
                                Stroke::new(1.5, t.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }

                if ctx.input(|i| i.pointer.any_released()) {
                    self.dragging_layer = None;
                    if let (Some(lvl), Some(target)) = (level_opt, drop_target) {
                        let cmd = build_reorder_command(
                            lvl.id,
                            drag_id,
                            &ordered_ids,
                            target,
                            project
                                .defs
                                .layer(drag_id)
                                .zip(Some(level_opt))
                                .and_then(|(d, lo)| effective_group(d, lo).map(str::to_string)),
                        );
                        actions.exec(cmd);
                    }
                }
            } else if ctx.input(|i| i.pointer.any_released()) {
                self.dragging_layer = None;
            }
        }

        // Apply deferred actions.
        for event in actions.events {
            cx.emit(event);
        }
        for cmd in actions.commands {
            cx.exec_boxed(cmd);
        }
    }
}
