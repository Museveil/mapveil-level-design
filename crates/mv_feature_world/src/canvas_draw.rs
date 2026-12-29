//! Level, drag-preview, footer, perf overlay, and pick-mode banner rendering for the world canvas.

use std::time::Instant;

use egui::{vec2, Align2, FontFamily, FontId, Rect, Stroke};
use glam::IVec2;
use mv_canvas::theme::{self, Tokens};
use mv_core::level::Level;
use mv_core::world::{World, WorldLayout};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::viewport::Viewport;

use crate::canvas::WorldPerfFrame;
use crate::canvas_tiles::render_world_level_tiles_batched;
use crate::view::WorldViewState;

pub(crate) fn draw_levels(
    painter: &egui::Painter,
    canvas_rect: Rect,
    world: &World,
    state: &WorldViewState,
    cx: &EditorCtx,
    t: &Tokens,
    perf: &mut WorldPerfFrame,
) {
    let mut visible: Vec<&Level> = world
        .levels
        .iter()
        .filter(|level| level_screen_rect(level, &state.viewport).intersects(canvas_rect))
        .collect();
    if perf.enabled {
        perf.levels_visible += visible.len() as u32;
    }
    // Paint order: unselected inactive -> unselected active -> selected inactive -> selected active,
    // so selected levels across any depth stay readable and are never covered by unselected levels.
    visible.sort_by_key(|level| {
        let is_active = level.world_depth == state.active_depth;
        let is_selected = state.is_level_selected(level.id);
        (is_selected, is_active)
    });

    for level in visible {
        let screen_rect = level_screen_rect(level, &state.viewport);
        let is_active = level.world_depth == state.active_depth;
        let is_selected = state.is_level_selected(level.id);
        let opaque = is_active || is_selected;
        let depth_alpha = if opaque { 1.0 } else { 0.45 };

        let bg = level
            .effective_bg_color(&cx.project().defs.level_fields, &cx.project().defs.enums)
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .unwrap_or(t.sunken);
        let fill = if opaque { bg } else { bg.gamma_multiply(0.55) };
        painter.rect_filled(screen_rect, 0.0, fill);

        // Render level contents according to `state.render_mode` (batched into 1 Mesh per tileset / 1 untextured Mesh).
        let level_clip = screen_rect.intersect(canvas_rect);
        if level_clip.is_positive() && screen_rect.width() >= 8.0 && screen_rect.height() >= 8.0 {
            let int_painter = painter.with_clip_rect(level_clip);
            let scale_x = screen_rect.width() / level.size_px.x.max(1) as f32;
            let scale_y = screen_rect.height() / level.size_px.y.max(1) as f32;

            match state.render_mode {
                crate::view::WorldRenderMode::IntGrid => {
                    let mut fill_mesh = egui::Mesh::default();
                    for layer_inst in &level.layers {
                        if !layer_inst.visible {
                            continue;
                        }
                        let Some(layer_def) = cx.project().defs.layer(layer_inst.def_id) else {
                            continue;
                        };
                        if !world.layer_renders_in_world(layer_def, &cx.project().defs.layers) {
                            continue;
                        }
                        if let mv_core::layer::LayerData::IntGrid(grid) = &layer_inst.data {
                            if perf.enabled {
                                perf.intgrid_cells +=
                                    u64::from(grid.width()) * u64::from(grid.height());
                            }
                            let mesh_timer = perf.enabled.then(Instant::now);
                            let mut color_lut =
                                std::collections::HashMap::<i32, egui::Color32>::new();
                            for v in &layer_def.int_grid_values {
                                color_lut.insert(
                                    v.value,
                                    egui::Color32::from_rgba_unmultiplied(
                                        v.color[0], v.color[1], v.color[2], v.color[3],
                                    ),
                                );
                            }
                            let cell_w = layer_def.grid_size.x.max(1) as f32 * scale_x;
                            let cell_h = layer_def.grid_size.y.max(1) as f32 * scale_y;
                            let alpha = depth_alpha * layer_inst.opacity * 0.85;
                            for gy in 0..grid.height() {
                                for gx in 0..grid.width() {
                                    let Some(&val) = grid.get(gx, gy) else {
                                        continue;
                                    };
                                    if val == 0 {
                                        continue;
                                    }
                                    let c = color_lut
                                        .get(&val)
                                        .copied()
                                        .unwrap_or_else(|| egui::Color32::from_rgb(90, 140, 200))
                                        .gamma_multiply(alpha);
                                    let r = Rect::from_min_size(
                                        egui::pos2(
                                            screen_rect.min.x + gx as f32 * cell_w,
                                            screen_rect.min.y + gy as f32 * cell_h,
                                        ),
                                        vec2(cell_w.max(1.0), cell_h.max(1.0)),
                                    );
                                    let base = fill_mesh.vertices.len() as u32;
                                    let uv = egui::Pos2::ZERO;
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.left_top(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.right_top(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.right_bottom(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.left_bottom(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.indices.extend_from_slice(&[
                                        base,
                                        base + 1,
                                        base + 2,
                                        base,
                                        base + 2,
                                        base + 3,
                                    ]);
                                }
                            }
                            if let Some(timer) = mesh_timer {
                                perf.mesh += timer.elapsed();
                            }
                        }
                    }
                    if !fill_mesh.is_empty() {
                        if perf.enabled {
                            perf.mesh_vertices += fill_mesh.vertices.len() as u64;
                        }
                        let submit_timer = perf.enabled.then(Instant::now);
                        int_painter.add(egui::Shape::mesh(fill_mesh));
                        if let Some(timer) = submit_timer {
                            perf.submit += timer.elapsed();
                        }
                    }
                }
                crate::view::WorldRenderMode::TileColor | crate::view::WorldRenderMode::Tiles => {
                    let flat_color_block =
                        state.render_mode == crate::view::WorldRenderMode::TileColor;
                    render_world_level_tiles_batched(
                        &int_painter,
                        world,
                        level,
                        screen_rect,
                        canvas_rect,
                        scale_x,
                        scale_y,
                        depth_alpha,
                        flat_color_block,
                        cx,
                        perf,
                    );
                }
            }
        }

        let overlay_timer = perf.enabled.then(Instant::now);
        let smart_col = mv_canvas::field_overlays::level_smart_color(cx.project(), level);
        let stroke = if is_selected {
            Stroke::new(1.5, smart_col.unwrap_or(t.accent))
        } else if let Some(col) = smart_col {
            Stroke::new(1.5, col.gamma_multiply(depth_alpha))
        } else if is_active {
            Stroke::new(1.0, t.line_strong)
        } else {
            Stroke::new(1.0, t.line)
        };
        painter.rect_stroke(screen_rect, 0.0, stroke, egui::StrokeKind::Inside);

        mv_canvas::field_overlays::render_level_field_overlays(
            painter,
            cx.project(),
            cx.assets(),
            level,
            screen_rect,
            state.viewport.zoom,
            depth_alpha,
            true,
        );

        if is_selected && is_active {
            for (_, h_rect) in level_resize_handle_rects(screen_rect) {
                painter.rect_filled(h_rect, 0.0, t.bg);
                painter.rect_stroke(
                    h_rect,
                    0.0,
                    Stroke::new(1.0, t.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }

        if screen_rect.height() >= 16.0 && screen_rect.width() >= 24.0 {
            let clip = screen_rect.intersect(canvas_rect);
            let label_painter = painter.with_clip_rect(clip);
            let ink = if is_active { t.ink } else { t.faint };
            label_painter.text(
                screen_rect.min + vec2(5.0, 4.0),
                Align2::LEFT_TOP,
                &level.name,
                FontId::new(11.0, FontFamily::Monospace),
                ink,
            );
            if screen_rect.height() >= 30.0 {
                label_painter.text(
                    screen_rect.left_bottom() + vec2(5.0, -4.0),
                    Align2::LEFT_BOTTOM,
                    format!("D{}", level.world_depth),
                    FontId::new(10.0, FontFamily::Monospace),
                    if is_active { t.muted } else { t.faint },
                );
            }
        }
        if let Some(timer) = overlay_timer {
            perf.overlay += timer.elapsed();
        }
    }
}

pub(crate) fn draw_perf_overlay(
    painter: &egui::Painter,
    canvas_rect: Rect,
    perf: &WorldPerfFrame,
    t: &Tokens,
) {
    let frame_ms = perf
        .start
        .map_or(0.0, |s| s.elapsed().as_secs_f64() * 1000.0);
    let text = format!(
        "PERF frame {frame_ms:.2}ms | levels {} | intgrid cells {} | verts {}\nhash {:.2}ms | mesh {:.2}ms | submit {:.2}ms | overlay {:.2}ms",
        perf.levels_visible,
        perf.intgrid_cells,
        perf.mesh_vertices,
        perf.hash.as_secs_f64() * 1000.0,
        perf.mesh.as_secs_f64() * 1000.0,
        perf.submit.as_secs_f64() * 1000.0,
        perf.overlay.as_secs_f64() * 1000.0,
    );
    painter.text(
        canvas_rect.left_top() + vec2(8.0, 8.0),
        Align2::LEFT_TOP,
        text,
        FontId::new(10.0, FontFamily::Monospace),
        t.warn,
    );
}

pub(crate) fn draw_drag_preview(
    painter: &egui::Painter,
    world: &World,
    state: &WorldViewState,
    t: &Tokens,
) {
    let Some(drag) = state.drag.as_ref() else {
        return;
    };
    if !drag.moved {
        return;
    }
    let Some(level) = world.level(drag.level_id) else {
        return;
    };
    let delta = drag.preview_pos - drag.original_pos;
    let draw_ghost = |lvl: &Level, pos: IVec2| -> Rect {
        let min = state.viewport.world_to_screen(pos);
        let max = state.viewport.world_to_screen(
            pos + IVec2::new(lvl.size_px.x.max(1) as i32, lvl.size_px.y.max(1) as i32),
        );
        let ghost = Rect::from_two_pos(min, max);
        painter.rect_filled(ghost, 0.0, theme::tint(t.accent, 0.16));
        painter.rect_stroke(
            ghost,
            0.0,
            Stroke::new(1.5, t.accent),
            egui::StrokeKind::Inside,
        );
        ghost
    };
    let ghost = draw_ghost(level, drag.preview_pos);
    for &(id, orig_pos) in &drag.extras {
        if let Some(extra_lvl) = world.level(id) {
            draw_ghost(extra_lvl, orig_pos + delta);
        }
    }

    if matches!(
        world.layout,
        WorldLayout::LinearHorizontal | WorldLayout::LinearVertical
    ) {
        let line_stroke = Stroke::new(1.0, t.accent);
        if matches!(world.layout, WorldLayout::LinearHorizontal) {
            painter.vline(ghost.left(), ghost.y_range(), line_stroke);
        } else {
            painter.hline(ghost.x_range(), ghost.top(), line_stroke);
        }
    }
}

pub(crate) fn draw_footer(
    painter: &egui::Painter,
    canvas_rect: Rect,
    world: &World,
    state: &WorldViewState,
    t: &Tokens,
) {
    let active = world
        .levels
        .iter()
        .filter(|level| level.world_depth == state.active_depth)
        .count();
    let text = format!(
        "{} levels · {} active · depth {} · {}",
        world.levels.len(),
        active,
        state.active_depth,
        layout_name(world.layout)
    );
    painter.text(
        canvas_rect.left_bottom() + vec2(12.0, -10.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::new(11.0, FontFamily::Monospace),
        t.faint,
    );
}

fn layout_name(layout: WorldLayout) -> &'static str {
    match layout {
        WorldLayout::Free => "Free",
        WorldLayout::GridVania => "GridVania",
        WorldLayout::LinearHorizontal => "Linear H",
        WorldLayout::LinearVertical => "Linear V",
    }
}

/// Screen-space rectangle covered by a level at the current zoom and pan.
pub fn level_screen_rect(level: &Level, viewport: &Viewport) -> Rect {
    let min = viewport.world_to_screen(level.world_pos);
    let max = viewport.world_to_screen(
        level.world_pos + IVec2::new(level.size_px.x.max(1) as i32, level.size_px.y.max(1) as i32),
    );
    Rect::from_two_pos(min, max)
}

pub(crate) fn level_resize_handle_rects(
    screen_rect: Rect,
) -> [(crate::layout::LevelResizeHandle, Rect); 8] {
    use crate::layout::LevelResizeHandle;
    let c = screen_rect.center();
    let hs = vec2(7.0, 7.0);
    [
        (
            LevelResizeHandle::TopLeft,
            Rect::from_center_size(screen_rect.left_top(), hs),
        ),
        (
            LevelResizeHandle::Top,
            Rect::from_center_size(egui::pos2(c.x, screen_rect.top()), hs),
        ),
        (
            LevelResizeHandle::TopRight,
            Rect::from_center_size(screen_rect.right_top(), hs),
        ),
        (
            LevelResizeHandle::Right,
            Rect::from_center_size(egui::pos2(screen_rect.right(), c.y), hs),
        ),
        (
            LevelResizeHandle::BottomRight,
            Rect::from_center_size(screen_rect.right_bottom(), hs),
        ),
        (
            LevelResizeHandle::Bottom,
            Rect::from_center_size(egui::pos2(c.x, screen_rect.bottom()), hs),
        ),
        (
            LevelResizeHandle::BottomLeft,
            Rect::from_center_size(screen_rect.left_bottom(), hs),
        ),
        (
            LevelResizeHandle::Left,
            Rect::from_center_size(egui::pos2(screen_rect.left(), c.y), hs),
        ),
    ]
}
