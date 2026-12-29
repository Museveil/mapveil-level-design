//! Pan/zoom, drag/resize, selection, resize handle hit-testing, and context menus for the world canvas.

use egui::{CursorIcon, Key, PointerButton, Rect, Ui};
use glam::IVec2;
use mv_canvas::theme::Tokens;
use mv_core::commands::MoveLevelCommand;
use mv_core::id::LevelId;
use mv_core::level::Level;
use mv_core::world::{World, WorldLayout};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;
use mv_ui_api::viewport::Viewport;

use crate::canvas_draw::{level_resize_handle_rects, level_screen_rect};
use crate::commands::{SetLevelPositionsCommand, WorldScopedCommand};
use crate::layout::{arrange_linear, linear_order, pick_level_at, snap_position, LINEAR_SPACING};
use crate::view::{LevelDrag, WorldViewState};

pub(crate) fn handle_pan_and_zoom(
    ui: &mut Ui,
    response: &egui::Response,
    state: &mut WorldViewState,
) {
    let is_space = ui.input(|i| i.key_down(Key::Space));
    let middle_down = response.dragged_by(PointerButton::Middle);
    let primary_drag = response.dragged_by(PointerButton::Primary);
    let is_panning = middle_down || (is_space && primary_drag);

    if is_panning {
        state.viewport.pan_by(response.drag_delta());
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if is_space && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y != 0.0 {
            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
            if let Some(mouse_pos) = response.hover_pos() {
                state.viewport.zoom_at(factor, mouse_pos);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_drag(
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    response: &egui::Response,
    pointer_world: Option<IVec2>,
    press_origin: Option<egui::Pos2>,
    hovered: Option<LevelId>,
    is_panning: bool,
    cx: &mut EditorCtx,
) {
    if is_panning {
        state.drag = None;
        return;
    }

    if response.drag_started_by(PointerButton::Primary) {
        if let (Some(sel_id), Some(press_screen)) = (state.selected_level, press_origin) {
            if let Some(sel_lvl) = world.level(sel_id) {
                if sel_lvl.world_depth == state.active_depth {
                    if let Some(handle) =
                        hit_level_resize_handle(sel_lvl, &state.viewport, press_screen)
                    {
                        let start_world = state.viewport.screen_to_world(press_screen);
                        state.resize = Some(crate::view::LevelResizeDrag {
                            level_id: sel_id,
                            handle,
                            start_world,
                            original_pos: sel_lvl.world_pos,
                            original_size: sel_lvl.size_px,
                            stroke_id: (sel_id.0 << 16) ^ 0x5245_535A,
                        });
                        return;
                    }
                }
            }
        }
        let start_level = press_origin
            .map(|pos| {
                let world_pos = state.viewport.screen_to_world(pos);
                pick_level_at(&world.levels, state.active_depth, world_pos)
            })
            .unwrap_or(hovered);
        if let Some(level_id) = start_level {
            if let Some(level) = world.level(level_id) {
                let start_world = press_origin
                    .map(|pos| state.viewport.screen_to_world(pos))
                    .or(pointer_world)
                    .unwrap_or(level.world_pos);
                let keep_multi = state.is_level_selected(level_id);
                if !keep_multi {
                    select_level(state, cx, level_id);
                }
                let extras: Vec<(LevelId, IVec2)> = if keep_multi {
                    state
                        .selected_levels
                        .iter()
                        .copied()
                        .filter(|id| *id != level_id)
                        .filter_map(|id| world.level(id).map(|l| (id, l.world_pos)))
                        .collect()
                } else {
                    Vec::new()
                };
                state.drag = Some(LevelDrag {
                    level_id,
                    start_world,
                    original_pos: level.world_pos,
                    preview_pos: level.world_pos,
                    extras,
                    moved: false,
                });
            }
        }
    }

    if let Some(resize) = state.resize {
        if !response.dragged_by(PointerButton::Primary) {
            return;
        }
        let Some(pointer) = pointer_world else {
            return;
        };
        let alt_down = response.ctx.input(|i| i.modifiers.alt);
        let snap = state.grid_snap && !alt_down;
        let delta = pointer - resize.start_world;
        let (new_pos, new_size) = crate::layout::compute_resized_level_bounds(
            resize.original_pos,
            resize.original_size,
            resize.handle,
            delta,
            world.layout,
            grid,
            snap,
        );
        cx.exec(crate::inspector_commands::ResizeLevelCommand::with_stroke(
            resize.level_id,
            new_pos,
            new_size,
            resize.stroke_id,
        ));
        return;
    }

    let alt_down = response.ctx.input(|i| i.modifiers.alt);
    let grid_snap = state.grid_snap && !alt_down;
    let layout = world.layout;
    let Some(drag) = state.drag.as_mut() else {
        return;
    };
    if !response.dragged_by(PointerButton::Primary) {
        return;
    }
    let Some(pointer) = pointer_world else {
        return;
    };

    let delta = pointer - drag.start_world;
    if delta != IVec2::ZERO {
        drag.moved = true;
    }
    drag.preview_pos = snap_position(layout, grid, drag.original_pos + delta, grid_snap);
}

pub(crate) fn commit_drag(
    world: &World,
    state: &WorldViewState,
    drag: LevelDrag,
    cx: &mut EditorCtx,
) {
    match world.layout {
        WorldLayout::Free | WorldLayout::GridVania => {
            let delta = drag.preview_pos - drag.original_pos;
            if delta == IVec2::ZERO {
                return;
            }
            if drag.extras.is_empty() {
                let depth = world
                    .level(drag.level_id)
                    .map(|level| level.world_depth)
                    .unwrap_or(state.active_depth);
                cx.exec(WorldScopedCommand::new(
                    MoveLevelCommand::new(drag.level_id, drag.preview_pos, depth),
                    world.id,
                ));
                if let Some(level) = world.level(drag.level_id) {
                    cx.status(format!(
                        "Moved {} to {}, {}",
                        level.name, drag.preview_pos.x, drag.preview_pos.y
                    ));
                }
            } else {
                let mut positions = Vec::with_capacity(1 + drag.extras.len());
                positions.push((drag.level_id, drag.preview_pos));
                for (id, orig_pos) in drag.extras {
                    positions.push((id, orig_pos + delta));
                }
                let count = positions.len();
                cx.exec(SetLevelPositionsCommand::new(world.id, positions));
                cx.status(format!("Moved {count} levels"));
            }
        }
        WorldLayout::LinearHorizontal | WorldLayout::LinearVertical => {
            let order = linear_order(&world.levels, world.layout, drag.level_id, drag.preview_pos);
            let positions = arrange_linear(&world.levels, &order, world.layout, LINEAR_SPACING);
            if positions.is_empty() {
                return;
            }
            cx.exec(SetLevelPositionsCommand::new(world.id, positions));
            if let Some(level) = world.level(drag.level_id) {
                cx.status(format!("Reordered {}", level.name));
            }
        }
    }
}

pub(crate) fn select_level(state: &mut WorldViewState, cx: &mut EditorCtx, level_id: LevelId) {
    state.selected_levels.clear();
    state.selected_levels.insert(level_id);
    state.selected_level = Some(level_id);
    cx.emit(EditorEvent::SelectionChanged(Selection::Level(level_id)));
    cx.emit(EditorEvent::SetActiveLevel(Some(level_id)));
}

pub(crate) fn toggle_level_selection(
    state: &mut WorldViewState,
    cx: &mut EditorCtx,
    level_id: LevelId,
) {
    if state.selected_levels.is_empty() {
        if let Some(prev) = state.selected_level {
            state.selected_levels.insert(prev);
        }
    }
    if state.selected_levels.contains(&level_id) {
        state.selected_levels.remove(&level_id);
        state.selected_level = state.selected_levels.iter().next().copied();
    } else {
        state.selected_levels.insert(level_id);
        state.selected_level = Some(level_id);
    }
    match state.selected_level {
        Some(primary) => {
            cx.emit(EditorEvent::SelectionChanged(Selection::Level(primary)));
            cx.emit(EditorEvent::SetActiveLevel(Some(primary)));
        }
        None => {
            cx.emit(EditorEvent::SelectionChanged(Selection::None));
        }
    }
}

pub(crate) fn clear_selection(state: &mut WorldViewState, cx: &mut EditorCtx) {
    if state.selected_level.is_none() && state.selected_levels.is_empty() {
        return;
    }
    state.selected_level = None;
    state.selected_levels.clear();
    cx.emit(EditorEvent::SelectionChanged(Selection::None));
}

pub(crate) fn hit_level_resize_handle(
    level: &Level,
    viewport: &Viewport,
    pointer_screen: egui::Pos2,
) -> Option<crate::layout::LevelResizeHandle> {
    let screen_rect = level_screen_rect(level, viewport);
    for (handle, rect) in level_resize_handle_rects(screen_rect) {
        if rect.expand(3.0).contains(pointer_screen) {
            return Some(handle);
        }
    }
    None
}

pub(crate) fn level_resize_cursor(handle: crate::layout::LevelResizeHandle) -> CursorIcon {
    use crate::layout::LevelResizeHandle;
    match handle {
        LevelResizeHandle::TopLeft | LevelResizeHandle::BottomRight => CursorIcon::ResizeNwSe,
        LevelResizeHandle::TopRight | LevelResizeHandle::BottomLeft => CursorIcon::ResizeNeSw,
        LevelResizeHandle::Top | LevelResizeHandle::Bottom => CursorIcon::ResizeVertical,
        LevelResizeHandle::Left | LevelResizeHandle::Right => CursorIcon::ResizeHorizontal,
    }
}

pub(crate) fn show_level_context_menu(
    response: &egui::Response,
    ctx_level_id: LevelId,
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    cx: &mut EditorCtx,
    t: &Tokens,
) {
    response.context_menu(|ui| {
        if ui.button("Open Level").clicked() {
            cx.emit(EditorEvent::SetActiveLevel(Some(ctx_level_id)));
            cx.emit(EditorEvent::SelectionChanged(Selection::Level(
                ctx_level_id,
            )));
            cx.emit(EditorEvent::OpenDocument(mv_core::command::DocKind::Level(
                ctx_level_id,
            )));
            state.context_menu_level = None;
            ui.close();
        }
        if ui.button("Isolate in New Tab").clicked() {
            cx.emit(EditorEvent::OpenDocument(
                mv_core::command::DocKind::IsolatedLevel(ctx_level_id),
            ));
            state.context_menu_level = None;
            ui.close();
        }
        ui.separator();
        if ui.button("Duplicate Level").clicked() {
            if let Some(level) = world.level(ctx_level_id) {
                let new_id = crate::helpers::next_level_id(cx.project());
                let new_name = format!("{}_copy", level.name);
                let offset = IVec2::new(grid.x.max(16) * 2, grid.y.max(16) * 2);
                cx.exec(crate::commands::DuplicateLevelCommand::new(
                    world.id,
                    ctx_level_id,
                    new_id,
                    new_name,
                    offset,
                ));
            }
            state.context_menu_level = None;
            ui.close();
        }
        if ui.button("Move to Active Depth").clicked() {
            if let Some(level) = world.level(ctx_level_id) {
                cx.exec(WorldScopedCommand::new(
                    MoveLevelCommand::new(ctx_level_id, level.world_pos, state.active_depth),
                    world.id,
                ));
            }
            state.context_menu_level = None;
            ui.close();
        }
        ui.separator();
        if ui
            .button(egui::RichText::new("Delete Level").color(t.bad))
            .clicked()
        {
            let deleted_name = world
                .level(ctx_level_id)
                .map(|l| l.name.clone())
                .unwrap_or_else(|| format!("Level {}", ctx_level_id.0));
            cx.exec(WorldScopedCommand::new(
                mv_core::commands::RemoveLevelCommand::new(world.id, ctx_level_id),
                world.id,
            ));
            state.selected_levels.remove(&ctx_level_id);
            if state.selected_level == Some(ctx_level_id) {
                state.selected_level = state.selected_levels.iter().next().copied();
            }
            if state.selected_level.is_none() {
                cx.emit(EditorEvent::SelectionChanged(Selection::None));
                cx.emit(EditorEvent::SetActiveLevel(None));
            }
            cx.emit(EditorEvent::CloseDocument(
                mv_core::command::DocKind::Level(ctx_level_id),
            ));
            cx.emit(EditorEvent::CloseDocument(
                mv_core::command::DocKind::IsolatedLevel(ctx_level_id),
            ));
            cx.emit(EditorEvent::Status(format!(
                "Deleted level '{deleted_name}'"
            )));
            state.context_menu_level = None;
            ui.close();
        }
    });
}

pub(crate) fn show_empty_context_menu(
    response: &egui::Response,
    empty_world_pos: IVec2,
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    rect: Rect,
    cx: &mut EditorCtx,
) {
    response.context_menu(|ui| {
        if ui.button("Add Level Here").clicked() {
            let new_id = crate::helpers::next_level_id(cx.project());
            let new_name = world.next_level_name();
            let size = world.default_new_level_size;
            let snapped = snap_position(world.layout, grid, empty_world_pos, state.grid_snap);
            let mut level = Level::new(new_id, new_name, size);
            level.world_pos = snapped;
            level.world_depth = state.active_depth;
            cx.exec(WorldScopedCommand::new(
                mv_core::commands::AddLevelCommand::new(world.id, level),
                world.id,
            ));
            select_level(state, cx, new_id);
            state.context_menu_empty_pos = None;
            ui.close();
        }
        if ui.button("Import Level...").clicked() {
            let snapped = snap_position(world.layout, grid, empty_world_pos, state.grid_snap);
            cx.emit(EditorEvent::ImportLevel {
                world_id: world.id,
                world_pos: Some(snapped),
            });
            state.context_menu_empty_pos = None;
            ui.close();
        }
        ui.separator();
        if ui.button("Fit All Levels").clicked() {
            state.fit_to_world(world, rect);
            state.context_menu_empty_pos = None;
            ui.close();
        }
        if ui.button("Snap All Levels to Grid").clicked() {
            let positions: Vec<(LevelId, IVec2)> = world
                .levels
                .iter()
                .filter_map(|lvl| {
                    let pos = snap_position(world.layout, grid, lvl.world_pos, true);
                    (pos != lvl.world_pos).then_some((lvl.id, pos))
                })
                .collect();
            if !positions.is_empty() {
                cx.exec(SetLevelPositionsCommand::new(world.id, positions));
            }
            state.context_menu_empty_pos = None;
            ui.close();
        }
    });
}
