//! Canvas rendering and pointer interaction for the world overview tab.

use std::time::{Duration, Instant};

use egui::{CursorIcon, Key, PointerButton, Rect, Sense, Stroke, Ui};
use glam::IVec2;
use mv_canvas::grid::draw_grid;
use mv_canvas::theme::Tokens;
use mv_core::level::Level;
use mv_core::world::{World, WorldLayout};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;

pub use crate::canvas_draw::level_screen_rect;
use crate::canvas_draw::{draw_drag_preview, draw_footer, draw_levels, draw_perf_overlay};
use crate::canvas_interaction::{
    clear_selection, commit_drag, handle_pan_and_zoom, hit_level_resize_handle,
    level_resize_cursor, select_level, show_empty_context_menu, show_level_context_menu,
    toggle_level_selection, update_drag,
};
use crate::layout::pick_level_at;
use crate::view::WorldViewState;

/// Opt-in per-frame timing/counts for the world canvas (`MAPVEIL_PERF=1`).
#[derive(Default)]
pub(crate) struct WorldPerfFrame {
    pub(crate) enabled: bool,
    pub(crate) start: Option<Instant>,
    pub(crate) hash: Duration,
    pub(crate) mesh: Duration,
    pub(crate) submit: Duration,
    pub(crate) overlay: Duration,
    pub(crate) levels_visible: u32,
    pub(crate) intgrid_cells: u64,
    pub(crate) mesh_vertices: u64,
}

impl WorldPerfFrame {
    pub(crate) fn start() -> Self {
        fn env_enabled() -> bool {
            static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            *ENABLED.get_or_init(|| {
                std::env::var("MAPVEIL_PERF")
                    .map(|v| v == "1")
                    .unwrap_or(false)
            })
        }
        if env_enabled() {
            Self {
                enabled: true,
                start: Some(Instant::now()),
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }
}

/// Renders the world canvas and dispatches pointer input for the active depth.
pub fn render_world_canvas(
    ui: &mut Ui,
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    let mut perf = WorldPerfFrame::start();
    let rect = ui.available_rect_before_wrap();
    state.viewport.screen_rect = rect;

    let input_enabled = ui.is_enabled() && !cx.is_modal_open();
    let response = ui.allocate_rect(rect, Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, t.canvas);

    if input_enabled {
        handle_pan_and_zoom(ui, &response, state);
    }

    if (matches!(world.layout, WorldLayout::GridVania) || state.grid_snap) && grid.x == grid.y {
        draw_grid(&painter, rect, &state.viewport, grid.x, &t);
    }

    let pointer_world = if input_enabled {
        response
            .hover_pos()
            .map(|pos| state.viewport.screen_to_world(pos))
    } else {
        None
    };
    let press_origin = if input_enabled {
        ui.input(|i| i.pointer.press_origin())
    } else {
        None
    };
    let hovered =
        pointer_world.and_then(|pos| pick_level_at(&world.levels, state.active_depth, pos));
    let is_panning = input_enabled
        && ((ui.input(|i| i.key_down(Key::Space)) && response.dragged_by(PointerButton::Primary))
            || response.dragged_by(PointerButton::Middle));

    if input_enabled {
        update_drag(
            world,
            state,
            grid,
            &response,
            pointer_world,
            press_origin,
            hovered,
            is_panning,
            cx,
        );
    }

    draw_levels(&painter, rect, world, state, cx, &t, &mut perf);

    if input_enabled && !is_panning {
        if let Some(sel_id) = state.selected_level {
            if let Some(sel_lvl) = world.level(sel_id) {
                if sel_lvl.world_depth == state.active_depth {
                    if let Some(pointer_screen) = response.hover_pos() {
                        if let Some(handle) =
                            hit_level_resize_handle(sel_lvl, &state.viewport, pointer_screen)
                        {
                            ui.ctx().set_cursor_icon(level_resize_cursor(handle));
                        }
                    }
                }
            }
        }
        if hovered.is_some() && state.resize.is_none() {
            let icon = if state.drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(icon);
        }

        if response.secondary_clicked() {
            if let Some(level_id) = hovered {
                select_level(state, cx, level_id);
                state.context_menu_level = Some(level_id);
                state.context_menu_empty_pos = None;
            } else {
                state.context_menu_level = None;
                state.context_menu_empty_pos = pointer_world;
            }
        }

        if let Some(ctx_level_id) = state.context_menu_level {
            show_level_context_menu(&response, ctx_level_id, world, state, grid, cx, &t);
        } else if let Some(empty_world_pos) = state.context_menu_empty_pos {
            show_empty_context_menu(&response, empty_world_pos, world, state, grid, rect, cx);
        }

        let now = ui.input(|i| i.time);
        let on_resize_handle = ui
            .input(|i| i.pointer.interact_pos())
            .zip(state.selected_level)
            .and_then(|(pos, sel_id)| {
                world
                    .level(sel_id)
                    .and_then(|lvl| hit_level_resize_handle(lvl, &state.viewport, pos))
            })
            .is_some();

        if response.drag_stopped() {
            let had_drag = state.drag.as_ref().is_some_and(|d| d.moved);
            let had_resize = state.resize.is_some();
            if let Some(drag) = state.drag.take() {
                if drag.moved {
                    commit_drag(world, state, drag, cx);
                }
            }
            state.resize = None;
            if had_drag || had_resize {
                state.suppress_open_until = now + 0.45;
            }
        } else if response.double_clicked() {
            if now >= state.suppress_open_until
                && state.drag.is_none()
                && state.resize.is_none()
                && !on_resize_handle
            {
                if let Some(level_id) = hovered {
                    cx.emit(EditorEvent::SetActiveLevel(Some(level_id)));
                    cx.emit(EditorEvent::SelectionChanged(Selection::Level(level_id)));
                    cx.emit(EditorEvent::OpenDocument(mv_core::command::DocKind::Level(
                        level_id,
                    )));
                }
            }
        } else if response.clicked() && now >= state.suppress_open_until {
            let additive = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            match hovered {
                Some(level_id) if additive => toggle_level_selection(state, cx, level_id),
                Some(level_id) => select_level(state, cx, level_id),
                None => clear_selection(state, cx),
            }
        }
    }

    draw_drag_preview(&painter, world, state, &t);
    draw_footer(&painter, rect, world, state, &t);
    if perf.enabled {
        draw_perf_overlay(&painter, rect, &perf, &t);
    }

    render_entity_ref_pick_banner(ui, rect, cx, &t);
}

/// Keeps `EntityRef` pick mode visible and cancellable while browsing World mode.
fn render_entity_ref_pick_banner(
    ui: &mut egui::Ui,
    rect: Rect,
    cx: &mut EditorCtx,
    t: &Tokens,
) {
    let Some(mv_ui_api::session::CanvasPickMode::EntityRef {
        level_id: src_lvl_id,
        entity_id: src_ent_id,
        field_name,
        ..
    }) = cx.pick_mode().cloned()
    else {
        return;
    };

    if ui.input(|i| i.key_pressed(Key::Escape)) {
        cx.emit(EditorEvent::SetCanvasPickMode(None));
        cx.status("Cancelled pick mode");
        return;
    }

    let Some(src_lvl) = cx.project().level(src_lvl_id) else {
        return;
    };
    let Some(src_ent) = src_lvl.entity(src_ent_id) else {
        cx.emit(EditorEvent::SetCanvasPickMode(None));
        cx.status("Source entity no longer exists");
        return;
    };
    let field_def = cx
        .project()
        .defs
        .entity(src_ent.def_id)
        .and_then(|d| d.field_def(&field_name));
    let mut levels_with_candidates: Vec<(mv_core::id::LevelId, usize)> = Vec::new();
    for w in &cx.project().worlds {
        let mut lvls: Vec<&Level> = w.levels.iter().collect();
        lvls.sort_by_key(|l| (l.world_depth, l.world_pos.y, l.world_pos.x, l.id.0));
        for l in lvls {
            let count = l
                .layers
                .iter()
                .filter_map(|lay| match &lay.data {
                    mv_core::layer::LayerData::Entities(ents) => Some(ents),
                    _ => None,
                })
                .flatten()
                .filter(|e| {
                    let Some(tdef) = cx.project().defs.entity(e.def_id) else {
                        return false;
                    };
                    match field_def {
                        None => true,
                        Some(f) => match f.allowed_refs {
                            mv_core::fields::AllowedRefs::Any => true,
                            mv_core::fields::AllowedRefs::OnlySame => e.def_id == src_ent.def_id,
                            mv_core::fields::AllowedRefs::OnlySpecificEntity => {
                                f.allowed_refs_entity_id == Some(e.def_id)
                            }
                            mv_core::fields::AllowedRefs::OnlyTags => {
                                f.allowed_ref_tags.iter().any(|tag| {
                                    tdef.tags.iter().any(|tg| tg.eq_ignore_ascii_case(tag))
                                })
                            }
                        },
                    }
                })
                .count();
            if count > 0 {
                levels_with_candidates.push((l.id, count));
            }
        }
    }
    let total: usize = levels_with_candidates.iter().map(|(_, n)| *n).sum();
    let msg = if total == 0 {
        format!("No valid targets in project for '{field_name}'")
    } else {
        format!(
            "Pick entity for '{field_name}' \u{00b7} {total} in project (from {})",
            src_lvl.name
        )
    };
    let banner_pos = rect.center_top() + egui::vec2(-200.0, 10.0);
    egui::Area::new(ui.id().with("world_entity_ref_pick_banner"))
        .fixed_pos(banner_pos)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).color(t.ink_strong).size(12.0));
                        if let Some(&(first_lvl, _)) = levels_with_candidates.first() {
                            if ui.button("Next level with candidates").clicked() {
                                cx.emit(EditorEvent::OpenDocument(
                                    mv_core::command::DocKind::Level(first_lvl),
                                ));
                            }
                        }
                        if ui
                            .button(egui::RichText::new("CANCEL").color(t.bad))
                            .clicked()
                        {
                            cx.emit(EditorEvent::SetCanvasPickMode(None));
                            cx.status("Cancelled pick mode");
                        }
                    });
                });
        });
}
