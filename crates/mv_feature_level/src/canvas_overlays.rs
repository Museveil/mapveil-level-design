//! Neighbor level rendering, tile/brush hover footprint, and parallax preview bar for the level canvas.

use egui::{vec2, CursorIcon, Rect, StrokeKind, Ui};
use glam::IVec2;
use mv_canvas::grid::selection_rect;
use mv_canvas::theme::{self, Tokens};
use mv_core::level::Level;
use mv_ui_api::canvas::{LayerHandler, LayerRenderCtx};
use mv_ui_api::context::EditorCtx;

use crate::canvas::LevelCanvasState;
use crate::canvas_helpers::neighbor_levels;

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_neighbor_levels(
    painter: &egui::Painter,
    available_rect: Rect,
    level: &Level,
    state: &LevelCanvasState,
    layer_handlers: &[Box<dyn LayerHandler>],
    active_ref_pick: Option<&Result<crate::ref_pick_overlay::ActiveRefPick, ()>>,
    pointer_pos: Option<egui::Pos2>,
    pointer_activated: bool,
    cx: &EditorCtx,
    t: &Tokens,
) -> (Option<mv_core::id::LevelId>, bool) {
    let mut clicked_neighbor: Option<mv_core::id::LevelId> = None;
    let mut pointer_over_neighbor = false;
    let active_min = state.viewport.world_to_screen(level.world_pos);
    let active_max = state.viewport.world_to_screen(
        level.world_pos + IVec2::new(level.size_px.x as i32, level.size_px.y as i32),
    );
    let active_rect = Rect::from_two_pos(active_min, active_max);
    let active_world = cx.project().level_and_world(level.id).map(|(w, _)| w);

    for neighbor in neighbor_levels(cx.project(), level) {
        let n_min = state.viewport.world_to_screen(neighbor.world_pos);
        let n_max = state.viewport.world_to_screen(
            neighbor.world_pos + IVec2::new(neighbor.size_px.x as i32, neighbor.size_px.y as i32),
        );
        let n_rect = Rect::from_two_pos(n_min, n_max);
        let n_clipped = n_rect.intersect(available_rect);
        if !n_clipped.is_positive() {
            continue;
        }
        let n_surface = theme::mix(t.sunken, t.ink_strong, if t.dark { 0.03 } else { 0.02 });
        painter.rect_filled(n_clipped, 0.0, n_surface);
        let n_painter = painter.with_clip_rect(n_clipped);
        for layer_inst in neighbor.layers.iter().rev() {
            if !layer_inst.visible {
                continue;
            }
            if let Some(def) = cx.project().defs.layer(layer_inst.def_id) {
                if !active_world
                    .is_none_or(|w| w.layer_renders_in_world(def, &cx.project().defs.layers))
                {
                    continue;
                }
            }
            for handler in layer_handlers {
                if handler.kind() == layer_inst.kind() {
                    let mut layer_ctx = LayerRenderCtx {
                        painter: &n_painter,
                        viewport: &state.viewport,
                        layer: layer_inst,
                        level: neighbor,
                        project: cx.project(),
                        selection: cx.selection(),
                        is_active: false,
                        show_intgrid_overlay: false,
                        show_collisions: false,
                        show_auto_rules: state.auto_rules_visible,
                        erased_cells: None,
                        opacity: (layer_inst.opacity * 0.45).clamp(0.0, 1.0),
                        assets: cx.assets(),
                    };
                    handler.render(&mut layer_ctx);
                }
            }
        }
        // Dim neighbor level so the active level remains clearly in focus.
        painter.rect_filled(n_clipped, 0.0, t.sunken.gamma_multiply(0.55));
        painter.rect_stroke(n_rect, 0.0, t.hairline(), egui::StrokeKind::Inside);
        let neighbor_label = if let Some(Ok(ref pick)) = active_ref_pick {
            let n = crate::ref_pick_overlay::count_candidates_in_level(
                cx.project(),
                neighbor,
                pick.owner_def_id,
                pick.field_def.as_ref(),
            );
            if n > 0 {
                format!(
                    "{} \u{00b7} {n} candidate{}",
                    neighbor.name,
                    if n == 1 { "" } else { "s" }
                )
            } else {
                neighbor.name.clone()
            }
        } else {
            neighbor.name.clone()
        };
        painter.text(
            n_rect.min + vec2(6.0, 4.0),
            egui::Align2::LEFT_TOP,
            neighbor_label,
            egui::FontId::proportional(11.0),
            t.muted,
        );
        if let Some(pos) = pointer_pos {
            if n_clipped.contains(pos) && !active_rect.contains(pos) {
                pointer_over_neighbor = true;
                if pointer_activated {
                    clicked_neighbor = Some(neighbor.id);
                }
            }
        }
    }

    (clicked_neighbor, pointer_over_neighbor)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_hover_footprint(
    ui: &Ui,
    painter: &egui::Painter,
    state: &LevelCanvasState,
    level: &Level,
    gpos: IVec2,
    layer_def: &mv_core::defs::LayerDef,
    active_grid_size: IVec2,
    clipped_level_rect: Rect,
    cx: &EditorCtx,
    t: &Tokens,
) {
    if !matches!(
        layer_def.kind,
        mv_core::layer::LayerKind::Tiles
            | mv_core::layer::LayerKind::Auto
            | mv_core::layer::LayerKind::IntGrid
    ) || gpos.x < 0
        || gpos.y < 0
    {
        return;
    }

    let secondary_down = ui.input(|i| i.pointer.secondary_down());
    let modifiers = ui.input(|i| i.modifiers);
    let is_select_mode = modifiers.command && modifiers.shift;
    let is_pick_mode = modifiers.alt && !modifiers.command && !modifiers.shift;
    if is_pick_mode {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    let brush_cfg = ui.ctx().data(|d| {
        d.get_temp::<mv_ui_api::session::TileBrushTransform>(egui::Id::new(
            mv_ui_api::session::TILE_BRUSH_CFG_ID,
        ))
        .unwrap_or_else(|| mv_ui_api::session::TileBrushTransform {
            random_mode: d
                .get_temp::<bool>(egui::Id::new(mv_ui_api::session::TILE_BRUSH_RANDOM_ID))
                .unwrap_or(false),
            ..Default::default()
        })
    });
    let random_mode = brush_cfg.random_mode;
    let (brush_w, brush_h) =
        if layer_def.kind == mv_core::layer::LayerKind::Tiles && !is_select_mode && !is_pick_mode {
            if let Some(ts) = cx.tile_selection() {
                if random_mode && ts.tiles.len() > 1 {
                    (1, 1)
                } else {
                    let w = ts.width.max(1) as i32;
                    let h = ((ts.tiles.len() as u32).div_ceil(ts.width.max(1))).max(1) as i32;
                    (w, h)
                }
            } else {
                (1, 1)
            }
        } else {
            (1, 1)
        };
    let tl = state
        .viewport
        .grid_to_screen(gpos, level.world_pos, active_grid_size)
        .min;
    let br = state
        .viewport
        .grid_to_screen(
            gpos + IVec2::new(brush_w, brush_h),
            level.world_pos,
            active_grid_size,
        )
        .min;
    let hover_rect = Rect::from_two_pos(tl, br).intersect(clipped_level_rect);
    if !hover_rect.is_positive() {
        return;
    }

    if secondary_down {
        painter.rect_filled(hover_rect, 0.0, theme::tint(t.bad, 0.18));
        painter.rect_stroke(
            hover_rect,
            0.0,
            egui::Stroke::new(1.5, t.bad),
            StrokeKind::Inside,
        );
    } else if is_select_mode {
        painter.rect_filled(hover_rect, 0.0, theme::tint(t.accent, 0.14));
        painter.rect_stroke(
            hover_rect,
            0.0,
            egui::Stroke::new(1.5, t.accent),
            StrokeKind::Inside,
        );
    } else if !is_pick_mode {
        match layer_def.kind {
            mv_core::layer::LayerKind::Tiles => {
                if let Some(ts_sel) = cx.tile_selection() {
                    if let Some(ts_def) = cx.project().defs.tileset(ts_sel.tileset_id) {
                        if let Ok(tex) = cx.assets().load_texture(ui.ctx(), &ts_def.path) {
                            let tex_w = tex.size()[0].max(1) as f32;
                            let tex_h = tex.size()[1].max(1) as f32;
                            let tile_w = ts_def.tile_size.x.max(1) as f32;
                            let tile_h = ts_def.tile_size.y.max(1) as f32;
                            let stride_x = ts_def.tile_size.x.max(1) + ts_def.spacing;
                            let eff_w = (tex.size()[0] as u32).saturating_sub(ts_def.padding * 2);
                            let cols = (eff_w + ts_def.spacing)
                                .checked_div(stride_x)
                                .unwrap_or(1)
                                .max(1);
                            let sel_w = ts_sel.width.max(1);
                            let preview_count = if random_mode && ts_sel.tiles.len() > 1 {
                                1
                            } else {
                                ts_sel.tiles.len()
                            };
                            let tint = egui::Color32::from_white_alpha(160);
                            for (idx, &tile_id) in
                                ts_sel.tiles.iter().take(preview_count).enumerate()
                            {
                                let dx = (idx as u32 % sel_w) as i32;
                                let dy = (idx as u32 / sel_w) as i32;
                                let cell_rect = state
                                    .viewport
                                    .grid_to_screen(
                                        gpos + IVec2::new(dx, dy),
                                        level.world_pos,
                                        active_grid_size,
                                    )
                                    .intersect(clipped_level_rect);
                                if !cell_rect.is_positive() {
                                    continue;
                                }
                                let tx = tile_id % cols;
                                let ty = tile_id / cols;
                                let px_x = ts_def.padding as f32
                                    + tx as f32 * (tile_w + ts_def.spacing as f32);
                                let px_y = ts_def.padding as f32
                                    + ty as f32 * (tile_h + ts_def.spacing as f32);
                                draw_preview_tile_quad(
                                    painter,
                                    tex.id(),
                                    cell_rect,
                                    px_x / tex_w,
                                    (px_x + tile_w) / tex_w,
                                    px_y / tex_h,
                                    (px_y + tile_h) / tex_h,
                                    brush_cfg.flip_x,
                                    brush_cfg.flip_y,
                                    brush_cfg.rotation,
                                    tint,
                                );
                            }
                        }
                    }
                }
            }
            mv_core::layer::LayerKind::IntGrid | mv_core::layer::LayerKind::Auto => {
                let source_def = if layer_def.kind == mv_core::layer::LayerKind::Auto {
                    layer_def
                        .auto_source_layer_def_id
                        .and_then(|sid| cx.project().defs.layer(sid))
                } else {
                    Some(layer_def)
                };
                if let (Some(val), Some(src_def)) = (cx.active_intgrid_value(), source_def) {
                    if let Some(ig_val) = src_def.int_grid_values.iter().find(|v| v.value == val) {
                        let c = ig_val.color;
                        painter.rect_filled(
                            hover_rect,
                            0.0,
                            egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 140),
                        );
                    }
                }
            }
            _ => {}
        }
        selection_rect(painter, hover_rect, t);
    }
}

pub(crate) fn render_parallax_preview_bar(
    ui: &mut Ui,
    available_rect: Rect,
    level: &Level,
    state: &mut LevelCanvasState,
    cx: &mut EditorCtx,
    t: &Tokens,
) {
    let has_parallax_layer = level.layers.iter().any(|l| {
        matches!(l.data, mv_core::layer::LayerData::Parallax(_))
            && cx
                .project()
                .defs
                .layer(l.def_id)
                .is_some_and(|d| d.kind == mv_core::layer::LayerKind::Parallax)
    });
    if !has_parallax_layer {
        return;
    }

    let bar_rect = egui::Rect::from_min_max(
        available_rect.right_top() + vec2(-220.0, 10.0),
        available_rect.right_top() + vec2(-10.0, 46.0),
    )
    .intersect(available_rect);
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Min)),
    );
    bar_ui.set_clip_rect(available_rect);
    bar_ui.scope(|ui| {
        egui::Frame::new()
            .fill(t.panel)
            .stroke(t.hairline())
            .corner_radius(egui::CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mode_lbl = if state.parallax_preview {
                        "Parallax"
                    } else {
                        "Flat"
                    };
                    let (mode_bg, mode_fg, mode_stroke) = if state.parallax_preview {
                        (t.accent, t.bg, egui::Stroke::NONE)
                    } else {
                        (t.sunken, t.ink, t.hairline())
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(mode_lbl).size(11.0).color(mode_fg),
                            )
                            .fill(mode_bg)
                            .stroke(mode_stroke)
                            .corner_radius(egui::CornerRadius::ZERO),
                        )
                        .on_hover_text("Toggle Flat vs Parallax preview")
                        .clicked()
                    {
                        state.parallax_preview = !state.parallax_preview;
                    }
                    let play_icon = if state.parallax_playing {
                        mv_canvas::icons::Icon::Pause
                    } else {
                        mv_canvas::icons::Icon::Play
                    };
                    if ui
                        .add_enabled(
                            state.parallax_preview,
                            egui::Button::new(play_icon.rich(ui.ctx(), 12.0, t.ink)).frame(false),
                        )
                        .on_hover_text("Play / Pause auto-scroll preview")
                        .clicked()
                    {
                        state.parallax_playing = !state.parallax_playing;
                    }
                    if ui
                        .add(
                            egui::Button::new(mv_canvas::icons::Icon::Reset.rich(
                                ui.ctx(),
                                12.0,
                                t.ink,
                            ))
                            .frame(false),
                        )
                        .on_hover_text("Reset Mini Camera to level center")
                        .clicked()
                    {
                        let mut cam = level.parallax_camera;
                        cam.pos = glam::Vec2::ZERO;
                        cam.view_size = cx.project().settings.default_camera_size;
                        cam.follow_entity = None;
                        cx.exec(crate::parallax_gizmo::MoveParallaxCameraCmd::new(
                            level.id, cam, None,
                        ));
                    }
                });
            });
    });
}

/// Computes UV corner coordinates ordered `[left_top, right_top, right_bottom, left_bottom]`
/// matching `TilesLayerHandler`'s flip and 90° clockwise rotation steps (`0..=3`).
fn transformed_tile_uv_corners(
    mut u0: f32,
    mut u1: f32,
    mut v0: f32,
    mut v1: f32,
    flip_x: bool,
    flip_y: bool,
    rotation: u8,
) -> [egui::Pos2; 4] {
    if flip_x {
        std::mem::swap(&mut u0, &mut u1);
    }
    if flip_y {
        std::mem::swap(&mut v0, &mut v1);
    }
    let steps = (rotation % 4) as usize;
    let corners = [
        egui::pos2(u0, v0),
        egui::pos2(u1, v0),
        egui::pos2(u1, v1),
        egui::pos2(u0, v1),
    ];
    std::array::from_fn(|i| corners[(i + 4 - steps) % 4])
}

#[allow(clippy::too_many_arguments)]
fn draw_preview_tile_quad(
    painter: &egui::Painter,
    tex_id: egui::TextureId,
    rect: Rect,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    flip_x: bool,
    flip_y: bool,
    rotation: u8,
    tint: egui::Color32,
) {
    let steps = rotation % 4;
    let uvs = transformed_tile_uv_corners(u0, u1, v0, v1, flip_x, flip_y, steps);
    if steps == 0 {
        let uv = Rect::from_min_max(uvs[0], uvs[2]);
        painter.image(tex_id, rect, uv, tint);
        return;
    }
    let positions = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let mut mesh = egui::epaint::Mesh::with_texture(tex_id);
    for (pos, uv) in positions.into_iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv,
            color: tint,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::transformed_tile_uv_corners;
    use egui::pos2;

    #[test]
    fn preview_uv_corners_match_flip_and_rotation() {
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, false, false, 0),
            [
                pos2(0.0, 0.0),
                pos2(1.0, 0.0),
                pos2(1.0, 1.0),
                pos2(0.0, 1.0)
            ]
        );
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, true, false, 0),
            [
                pos2(1.0, 0.0),
                pos2(0.0, 0.0),
                pos2(0.0, 1.0),
                pos2(1.0, 1.0)
            ]
        );
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, false, true, 0),
            [
                pos2(0.0, 1.0),
                pos2(1.0, 1.0),
                pos2(1.0, 0.0),
                pos2(0.0, 0.0)
            ]
        );
        // 90° clockwise: top-left receives old bottom-left UV (0, 1).
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, false, false, 1),
            [
                pos2(0.0, 1.0),
                pos2(0.0, 0.0),
                pos2(1.0, 0.0),
                pos2(1.0, 1.0)
            ]
        );
        // 180° clockwise with flip_x.
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, true, false, 2),
            [
                pos2(0.0, 1.0),
                pos2(1.0, 1.0),
                pos2(1.0, 0.0),
                pos2(0.0, 0.0)
            ]
        );
        // 270° clockwise: top-left receives old top-right UV (1, 0).
        assert_eq!(
            transformed_tile_uv_corners(0.0, 1.0, 0.0, 1.0, false, false, 3),
            [
                pos2(1.0, 0.0),
                pos2(1.0, 1.0),
                pos2(0.0, 1.0),
                pos2(0.0, 0.0)
            ]
        );
    }
}
