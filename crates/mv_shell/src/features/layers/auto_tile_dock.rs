//! Scoped draggable dock slots (`Left`, `RightTop`, `RightBottom`, `Bottom`) for the `AUTO TILE` workspace.

use egui::{vec2, ComboBox, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::chevron;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::LayerDef;
use mv_core::layer::LayerKind;
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use super::auto_tile_groups_col::render_groups_and_rules_col;
use super::auto_tile_modifiers::{
    render_group_properties_tab, render_intgrid_value_palette, render_right_preview_tab,
};
use super::auto_tile_rule_props::render_right_properties_tab;
use super::auto_tile_tab::{prepare_auto_tile_context, AutoTileResolved};
use super::left_panel::layer_kind_label;
use super::state::{
    CenterAutoMode, LayerViewState, AUTO_PANEL_GROUP_PROPS, AUTO_PANEL_LAYER, AUTO_PANEL_PREVIEW,
    AUTO_PANEL_RULES, AUTO_PANEL_RULE_PROPS,
};
use crate::features::editor::dock_layout::BottomDockState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::workspace_dock::{
    render_scoped_tab_strip, WorkspaceDockGeometry, WorkspaceDockSlot,
};
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Renders all visible dock slots for the `AUTO TILE` workspace (`PanelWorkspaceScope::AutoTile`)
/// and captures their geometry for scoped drag-and-drop.
pub(super) fn render_auto_tile_workspace_docks(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) -> WorkspaceDockGeometry {
    let ctx = prepare_auto_tile_context(app, ui, state, def);
    let mut geometry = WorkspaceDockGeometry {
        scope: PanelWorkspaceScope::AutoTile,
        ..Default::default()
    };

    let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
    let modal_open = state.group_color_modal.is_some()
        || state.group_oob_modal.is_some()
        || state.group_remap_modal.is_some();
    let panels_enabled = ctx.interactive && !wizard_open && !modal_open;

    // Unified dock columns for Auto-Tile: Rules (LeftTop), Exclude/Require Tiles (LeftBottom),
    // Layer/Group Props (RightTop), and Preview/Rule Props (RightBottom). Sharing one call
    // guarantees panels moved across sides always stack vertically instead of side-by-side.
    let mut specs = Vec::with_capacity(7);
    let mut slot_kinds: Vec<u8> = Vec::with_capacity(7);
    if !state.auto_dock_layout.left.panels.is_empty() {
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_rules_panel",
            title: "Rules",
            default_corner: crate::shared::ui::side_dock::DockCorner::LeftTop,
        });
        slot_kinds.push(0);
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_exclude_tiles_dock",
            title: "Exclude Tiles",
            default_corner: crate::shared::ui::side_dock::DockCorner::LeftBottom,
        });
        slot_kinds.push(1);
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_require_tiles_dock",
            title: "Require Tiles",
            default_corner: crate::shared::ui::side_dock::DockCorner::LeftBottom,
        });
        slot_kinds.push(4);
    }
    if !state.auto_dock_layout.right_top.panels.is_empty() {
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_layer_dock",
            title: "Layer",
            default_corner: crate::shared::ui::side_dock::DockCorner::RightTop,
        });
        slot_kinds.push(2);
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_group_props_dock",
            title: "Group Props",
            default_corner: crate::shared::ui::side_dock::DockCorner::RightTop,
        });
        slot_kinds.push(5);
    }
    if !state.auto_dock_layout.right_bottom.panels.is_empty() {
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_preview_dock",
            title: "Preview",
            default_corner: crate::shared::ui::side_dock::DockCorner::RightBottom,
        });
        slot_kinds.push(3);
        specs.push(crate::shared::ui::side_dock::DockPanelSpec {
            id: "layer_auto_rule_props_dock",
            title: "Rule Props",
            default_corner: crate::shared::ui::side_dock::DockCorner::RightBottom,
        });
        slot_kinds.push(6);
    }

    if !specs.is_empty() {
        let mut left_rect = egui::Rect::NOTHING;
        crate::shared::ui::side_dock::show_workspace_docks(
            ui,
            t,
            "layer_auto_workspace",
            310.0,
            240.0,
            520.0,
            &specs,
            |idx, ui| match slot_kinds.get(idx).copied().unwrap_or(0) {
                0 => {
                    left_rect = ui.max_rect();
                    geometry.slots.insert(
                        WorkspaceDockSlot::Left,
                        crate::shared::ui::workspace_dock::ScopedSlotGeometry {
                            slot_rect: left_rect,
                            tab_strip_rect: egui::Rect::NOTHING,
                            tab_rects: Vec::new(),
                        },
                    );
                    if let Some(active_id) = state.auto_dock_layout.left.active.clone() {
                        render_slot_body(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            &ctx,
                            &active_id,
                            panels_enabled,
                            "left",
                        );
                    }
                }
                1 => {
                    super::exclude_tiles_col::render_exclude_tiles_panel(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        ctx.interactive,
                    );
                }
                4 => {
                    super::exclude_tiles_col::render_require_tiles_panel(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        ctx.interactive,
                    );
                }
                2 => {
                    render_slot_body(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        &ctx,
                        &PanelId::new(AUTO_PANEL_LAYER),
                        panels_enabled,
                        "right_top_layer",
                    );
                }
                5 => {
                    render_slot_body(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        &ctx,
                        &PanelId::new(AUTO_PANEL_GROUP_PROPS),
                        panels_enabled,
                        "right_top_group_props",
                    );
                }
                3 => {
                    render_slot_body(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        &ctx,
                        &PanelId::new(AUTO_PANEL_PREVIEW),
                        panels_enabled,
                        "right_bottom_preview",
                    );
                }
                _ => {
                    render_slot_body(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        &ctx,
                        &PanelId::new(AUTO_PANEL_RULE_PROPS),
                        panels_enabled,
                        "right_bottom_rule_props",
                    );
                }
            },
        );
        if let Some(slot_geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Left) {
            slot_geom.slot_rect = left_rect;
        }
    }

    // 3. Optional Bottom Dock Slot inside Center area (only when panels were docked here)
    if !state.auto_dock_layout.bottom.panels.is_empty() {
        let is_collapsed = state.auto_dock_layout.bottom.collapsed;
        let avail_h = ui.available_height();
        let max_h = BottomDockState::max_expanded_height(avail_h);
        let min_h = BottomDockState::MIN_EXPANDED_HEIGHT.min(max_h);
        let desired_h = state
            .auto_dock_layout
            .bottom
            .desired_expanded_height(avail_h);

        let bar_id = Id::new("auto_tile_bottom_dock");
        if !is_collapsed {
            if let Some(mut pstate) = egui::panel::PanelState::load(ui.ctx(), bar_id) {
                let stored_h = pstate.outer_rect.height();
                if stored_h < BottomDockState::COLLAPSED_HEIGHT + 2.0 || stored_h > max_h + 0.5 {
                    pstate.outer_rect.min.y = pstate.outer_rect.max.y - desired_h;
                    ui.ctx().data_mut(|d| d.insert_persisted(bar_id, pstate));
                }
            }
        }

        let panel = if is_collapsed {
            egui::Panel::bottom("auto_tile_bottom_dock")
                .resizable(false)
                .exact_size(BottomDockState::COLLAPSED_HEIGHT)
        } else {
            egui::Panel::bottom("auto_tile_bottom_dock")
                .resizable(true)
                .default_size(desired_h)
                .min_size(min_h)
                .max_size(max_h)
        };
        let bot_resp = panel
            .frame(Frame::new().fill(t.panel).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().top(),
                    Stroke::new(1.0, t.line),
                );
                let panel_h = ui.max_rect().height();
                let mut tab_geom = None;
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if chevron(ui, !is_collapsed, t.muted).clicked() {
                        state.auto_dock_layout.bottom.toggle_collapsed();
                    }
                    let slot_rect = ui.max_rect();
                    tab_geom = Some(render_scoped_tab_strip(
                        ui,
                        t,
                        &mut state.auto_dock_layout,
                        WorkspaceDockSlot::Bottom,
                        slot_rect,
                    ));
                });
                if let Some(g) = tab_geom {
                    geometry.slots.insert(WorkspaceDockSlot::Bottom, g);
                }

                if !is_collapsed {
                    ui.set_max_height((panel_h - theme::TAB_H - 8.0).max(0.0));
                    if let Some(active_id) = state.auto_dock_layout.bottom.active.clone() {
                        render_slot_body(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            &ctx,
                            &active_id,
                            panels_enabled,
                            "bottom",
                        );
                    }
                }
            });
        let actual_rect = bot_resp.response.rect;
        if !is_collapsed {
            state.auto_dock_layout.bottom.height = actual_rect.height().clamp(min_h, max_h);
        }
        if let Some(slot_geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Bottom) {
            slot_geom.slot_rect = actual_rect;
        }
    }

    super::auto_tile_context_menu::render_auto_tile_context_menu(
        app,
        ui.ctx(),
        t,
        state,
        def,
        &ctx,
    );

    geometry
}

#[allow(clippy::too_many_arguments)]
fn render_slot_body(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    ctx: &AutoTileResolved,
    panel_id: &PanelId,
    panels_enabled: bool,
    slot_salt: &str,
) {
    let lock_id = Id::new(("auto_tile_slot_lock", slot_salt, def.id));
    let mut body_rect = ui.available_rect_before_wrap();
    let pad = if panel_id.as_str() == AUTO_PANEL_RULES {
        Margin::same(WORKSPACE_PADDING as i8)
    } else {
        Margin::symmetric(10, 8)
    };

    Frame::new().inner_margin(pad).show(ui, |ui| {
        let body_w = ui.available_width().max(120.0);
        ui.set_width(body_w);
        ui.set_max_width(body_w);
        body_rect = ui.available_rect_before_wrap();

        ui.add_enabled_ui(panels_enabled, |ui| {
            let mut scroll = egui::style::ScrollStyle::thin();
            scroll.floating_allocated_width = 0.0;
            ui.style_mut().spacing.scroll = scroll;

            if panel_id.as_str() == AUTO_PANEL_RULES {
                render_auto_panel_content(app, ui, t, state, def, ctx, panel_id, panels_enabled);
            } else {
                ScrollArea::vertical()
                    .id_salt(("auto_panel_scroll", slot_salt, panel_id.as_str(), def.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        render_auto_panel_content(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            ctx,
                            panel_id,
                            panels_enabled,
                        );
                    });
            }
        });
    });

    if !panels_enabled {
        let _ = ui.interact(body_rect, lock_id, Sense::click_and_drag());
    }
}

#[allow(clippy::too_many_arguments)]
fn render_auto_panel_content(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    ctx: &AutoTileResolved,
    panel_id: &PanelId,
    interactive: bool,
) {
    let selected_group = state
        .selected_group_id
        .and_then(|gid| def.rule_group(gid))
        .cloned();
    let selected_rule = selected_group
        .as_ref()
        .and_then(|g| state.selected_rule_id.and_then(|rid| g.rule(rid)))
        .cloned();

    match panel_id.as_str() {
        AUTO_PANEL_RULES => {
            render_groups_and_rules_col(
                app,
                ui,
                t,
                state,
                def,
                &ctx.source_values,
                &ctx.source_groups,
                ctx.tileset.as_ref(),
                ctx.tileset_tex.as_ref(),
                interactive,
            );
        }
        AUTO_PANEL_LAYER => {
            let inner_w = ui.available_width().max(120.0);
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new("Target Layer (IntGrid / Auto Rules)")
                        .size(10.5)
                        .color(t.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            let auto_layers: Vec<(mv_core::id::LayerDefId, String, LayerKind)> = app
                .project
                .defs
                .layers
                .iter()
                .filter(|l| matches!(l.kind, LayerKind::IntGrid | LayerKind::Auto))
                .map(|l| (l.id, l.name.clone(), l.kind))
                .collect();

            let selected_label = if matches!(def.kind, LayerKind::IntGrid | LayerKind::Auto) {
                format!("{} ({})", def.name, layer_kind_label(def.kind))
            } else {
                "Pick IntGrid / Auto layer...".to_string()
            };

            ui.spacing_mut().interact_size.y = 22.0;
            ui.allocate_ui(vec2(inner_w, 22.0), |ui| {
                ComboBox::from_id_salt("auto_tile_target_layer_combo")
                    .selected_text(selected_label)
                    .width(inner_w)
                    .truncate()
                    .show_ui(ui, |ui| {
                        if auto_layers.is_empty() {
                            ui.label(
                                RichText::new("No IntGrid or Auto layers yet.")
                                    .size(11.0)
                                    .color(t.muted),
                            );
                        } else {
                            for (lid, lname, lkind) in &auto_layers {
                                let label = format!("{lname} ({})", layer_kind_label(*lkind));
                                if ui.combo_item(def.id == *lid, label).clicked() {
                                    app.selected_layer_def = Some(*lid);
                                    state.select_layer(*lid);
                                }
                            }
                        }
                    });
            });

            ui.add_space(6.0);
            let src_text = match def.kind {
                LayerKind::Auto => ctx
                    .source_layer
                    .as_ref()
                    .map(|l| format!("Source: {}", l.name))
                    .unwrap_or_else(|| "Source: (Unbound IntGrid)".to_string()),
                LayerKind::IntGrid => format!("Source: {} (Self)", def.name),
                _ => "Source: N/A".to_string(),
            };
            ui.label(RichText::new(src_text).size(11.0).color(t.muted));
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            render_intgrid_value_palette(
                ui,
                t,
                state,
                &ctx.source_values,
                &ctx.source_groups,
                &def.exclude_tiles,
                &def.require_tiles,
                ctx.icon_tileset.as_ref(),
                ctx.icon_tex.as_ref(),
                interactive,
            );
        }
        AUTO_PANEL_GROUP_PROPS => {
            render_group_properties_tab(
                app,
                ui,
                t,
                state,
                def,
                selected_group.as_ref(),
                interactive,
            );
        }
        AUTO_PANEL_PREVIEW => {
            render_right_preview_tab(app, ui, t, state, def, &ctx.source_values, interactive);
        }
        AUTO_PANEL_RULE_PROPS => {
            render_right_properties_tab(
                app,
                ui,
                t,
                state,
                def,
                selected_group.as_ref(),
                selected_rule.as_ref(),
                &ctx.source_values,
                interactive,
            );
        }
        _ => {}
    }
}
