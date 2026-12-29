//! Viewport-culled renderer for [`LayerData::Parallax`] items on the level canvas.
//!
//! Supports both [`ParallaxSource::Image`] (Phase 1) and [`ParallaxSource::LayerTag`] (Phase 2).

use std::collections::{HashMap, HashSet};

use egui::{Color32, Painter, Pos2, Rect};
use glam::{IVec2, Vec2};
use mv_core::id::LayerDefId;
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::level::Level;
use mv_core::parallax::{compute_repeat_range, ParallaxItem, ParallaxSource};
use mv_core::project::Project;
use mv_ui_api::assets::AssetService;
use mv_ui_api::canvas::{LayerHandler, LayerRenderCtx};
use mv_ui_api::selection::Selection;
use mv_ui_api::viewport::Viewport;

/// Shared rendering context passed to [`render_parallax_items`].
pub struct ParallaxRenderCtx<'a> {
    pub ctx: &'a egui::Context,
    pub painter: &'a Painter,
    pub project: &'a Project,
    pub assets: &'a dyn AssetService,
    pub level: &'a Level,
    pub viewport: &'a Viewport,
    pub canvas_rect: Rect,
    pub layer_opacity: f32,
    pub parallax_preview: bool,
    pub parallax_time: f64,
    pub layer_handlers: &'a [Box<dyn LayerHandler>],
    pub selection: &'a Selection,
    pub active_layer: Option<LayerDefId>,
    pub show_intgrid_overlay: bool,
    pub show_collisions: bool,
    pub show_auto_rules: bool,
    pub erased_above: &'a HashMap<LayerDefId, HashSet<(i32, i32)>>,
}

/// Renders every visible [`ParallaxItem`] in `items` clipped to `rcx.canvas_rect`.
///
/// When `rcx.parallax_preview` is `false`, items render flat (`speed = 1.0`, zero
/// auto-scroll) so artists can align art with gameplay tiles cleanly.
pub fn render_parallax_items(rcx: &ParallaxRenderCtx<'_>, items: &[ParallaxItem]) {
    let clipped = rcx.painter.with_clip_rect(rcx.canvas_rect);
    let level_pos = Vec2::new(rcx.level.world_pos.x as f32, rcx.level.world_pos.y as f32);
    let level_size = Vec2::new(rcx.level.size_px.x as f32, rcx.level.size_px.y as f32);

    // Parallax strictly follows the level's built-in Mini Camera (or attached entity),
    // never the editor canvas pan/scroll.
    let cam_delta = rcx.level.parallax_camera.resolved_delta(rcx.level);

    let view_min_w = rcx.viewport.screen_to_world(rcx.canvas_rect.min);
    let view_max_w = rcx.viewport.screen_to_world(rcx.canvas_rect.max);
    let view_min = Vec2::new(view_min_w.x as f32, view_min_w.y as f32);
    let view_max = Vec2::new(view_max_w.x as f32, view_max_w.y as f32);

    for item in items {
        if !item.visible {
            continue;
        }
        let (speed, scroll_drift) = if rcx.parallax_preview {
            (item.speed, item.auto_scroll * rcx.parallax_time as f32)
        } else {
            (Vec2::ONE, Vec2::ZERO)
        };
        let shift = cam_delta * (Vec2::ONE - speed) + scroll_drift;

        match &item.source {
            ParallaxSource::Image {
                tileset_id,
                tile_id,
            } => {
                render_image_item(
                    rcx,
                    &clipped,
                    item,
                    *tileset_id,
                    *tile_id,
                    level_pos,
                    level_size,
                    shift,
                    view_min,
                    view_max,
                );
            }
            ParallaxSource::Layer { layer_def_id } => {
                render_matched_layers_item(
                    rcx,
                    &clipped,
                    item,
                    |def| def.id == *layer_def_id,
                    level_pos,
                    level_size,
                    shift,
                    view_min,
                    view_max,
                );
            }
            ParallaxSource::LayerTag { tag } => {
                let trimmed = tag.trim();
                if !trimmed.is_empty() {
                    render_matched_layers_item(
                        rcx,
                        &clipped,
                        item,
                        |def| {
                            def.kind != LayerKind::Parallax
                                && def.tags.iter().any(|t| t.eq_ignore_ascii_case(trimmed))
                        },
                        level_pos,
                        level_size,
                        shift,
                        view_min,
                        view_max,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_image_item(
    rcx: &ParallaxRenderCtx<'_>,
    clipped: &Painter,
    item: &ParallaxItem,
    tileset_id: mv_core::id::TilesetDefId,
    tile_id: u32,
    level_pos: Vec2,
    level_size: Vec2,
    shift: Vec2,
    view_min: Vec2,
    view_max: Vec2,
) {
    let Some(ts) = rcx.project.defs.tileset(tileset_id) else {
        return;
    };

    let (tex_path, sub_rect_px) = if let Some((path, rect_opt)) = ts.image_source(tile_id) {
        (path, Some(rect_opt))
    } else {
        (ts.path.as_str(), None)
    };
    let Ok(tex) = rcx.assets.load_texture(rcx.ctx, tex_path) else {
        return;
    };
    let tex_sz = tex.size_vec2();
    if tex_sz.x <= 0.0 || tex_sz.y <= 0.0 {
        return;
    }

    // Compute UV & natural pixel size for atlas tile vs collection image.
    let (uv, src_size) = if let Some(r) = sub_rect_px {
        let uv = Rect::from_min_max(
            Pos2::new(r.x as f32 / tex_sz.x, r.y as f32 / tex_sz.y),
            Pos2::new((r.x + r.w) as f32 / tex_sz.x, (r.y + r.h) as f32 / tex_sz.y),
        );
        (uv, Vec2::new(r.w as f32, r.h as f32))
    } else if ts.collection.is_some() {
        (
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Vec2::new(tex_sz.x, tex_sz.y),
        )
    } else {
        let tw = ts.tile_size.x.max(1);
        let th = ts.tile_size.y.max(1);
        let eff_w = (tex_sz.x as u32).saturating_sub(ts.padding * 2);
        let cols = (eff_w + ts.spacing)
            .checked_div(tw + ts.spacing)
            .unwrap_or(1)
            .max(1);
        let col = tile_id % cols;
        let row = tile_id / cols;
        let px_x = (ts.padding + col * (tw + ts.spacing)) as f32;
        let px_y = (ts.padding + row * (th + ts.spacing)) as f32;
        let uv = Rect::from_min_max(
            Pos2::new(px_x / tex_sz.x, px_y / tex_sz.y),
            Pos2::new((px_x + tw as f32) / tex_sz.x, (px_y + th as f32) / tex_sz.y),
        );
        (uv, Vec2::new(tw as f32, th as f32))
    };

    let draw_size = src_size * item.scale.max(Vec2::splat(0.01));
    let period = item.resolved_repeat_size(src_size, level_size);
    let origin = level_pos + item.offset + shift;

    let (rx0, rx1) = compute_repeat_range(
        item.loop_x,
        origin.x,
        draw_size.x,
        period.x,
        view_min.x,
        view_max.x,
    );
    let (ry0, ry1) = compute_repeat_range(
        item.loop_y,
        origin.y,
        draw_size.y,
        period.y,
        view_min.y,
        view_max.y,
    );

    let alpha = (item.opacity * rcx.layer_opacity).clamp(0.0, 1.0);
    let tint = Color32::from_rgba_unmultiplied(
        item.tint[0],
        item.tint[1],
        item.tint[2],
        ((item.tint[3] as f32) * alpha).round().clamp(0.0, 255.0) as u8,
    );

    for ry in ry0..=ry1 {
        let wy = origin.y + ry as f32 * period.y;
        for rx in rx0..=rx1 {
            let wx = origin.x + rx as f32 * period.x;
            let s_min = rcx
                .viewport
                .world_to_screen(IVec2::new(wx as i32, wy as i32));
            let s_max = rcx.viewport.world_to_screen(IVec2::new(
                (wx + draw_size.x) as i32,
                (wy + draw_size.y) as i32,
            ));
            let rect = Rect::from_two_pos(s_min, s_max);
            if rect.intersects(rcx.canvas_rect) {
                clipped.image(tex.id(), rect, uv, tint);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_matched_layers_item(
    rcx: &ParallaxRenderCtx<'_>,
    clipped: &Painter,
    item: &ParallaxItem,
    predicate: impl Fn(&mv_core::defs::LayerDef) -> bool,
    level_pos: Vec2,
    level_size: Vec2,
    shift: Vec2,
    view_min: Vec2,
    view_max: Vec2,
) {
    // Respect the level's own bottom-to-top layer order.
    let ordered_ids = rcx.level.ordered_layer_def_ids(&rcx.project.defs.layers);
    let matched_defs: Vec<_> = ordered_ids
        .into_iter()
        .rev()
        .filter_map(|id| rcx.project.defs.layer(id))
        .filter(|def| def.kind != LayerKind::Parallax && predicate(def))
        .collect();
    if matched_defs.is_empty() {
        return;
    }

    let period = item.resolved_repeat_size(level_size, level_size);
    let origin = level_pos + item.offset + shift;
    let (rx0, rx1) = compute_repeat_range(
        item.loop_x,
        origin.x,
        level_size.x,
        period.x,
        view_min.x,
        view_max.x,
    );
    let (ry0, ry1) = compute_repeat_range(
        item.loop_y,
        origin.y,
        level_size.y,
        period.y,
        view_min.y,
        view_max.y,
    );

    for def in matched_defs {
        let virtual_auto;
        let layer: &LayerInstance = if let Some(inst) = rcx.level.layer(def.id) {
            inst
        } else if def.kind == LayerKind::Auto {
            virtual_auto = LayerInstance::new(def.id, LayerData::Auto);
            &virtual_auto
        } else {
            continue;
        };
        if !layer.visible {
            continue;
        }
        let kind = layer.kind();
        let Some(handler) = rcx.layer_handlers.iter().find(|h| h.kind() == kind) else {
            continue;
        };
        let opacity = (layer.opacity * item.opacity * rcx.layer_opacity).clamp(0.0, 1.0);
        let is_active = rcx.active_layer == Some(layer.def_id);

        for ry in ry0..=ry1 {
            let off_y = (item.offset.y + shift.y + ry as f32 * period.y).round() as i32;
            for rx in rx0..=rx1 {
                let off_x = (item.offset.x + shift.x + rx as f32 * period.x).round() as i32;
                let mut offset_level = rcx.level.clone();
                offset_level.world_pos += layer.px_offset + IVec2::new(off_x, off_y);
                let mut layer_ctx = LayerRenderCtx {
                    painter: clipped,
                    viewport: rcx.viewport,
                    layer,
                    level: &offset_level,
                    project: rcx.project,
                    selection: rcx.selection,
                    is_active,
                    show_intgrid_overlay: rcx.show_intgrid_overlay,
                    show_collisions: rcx.show_collisions,
                    show_auto_rules: rcx.show_auto_rules,
                    erased_cells: rcx.erased_above.get(&def.id),
                    opacity,
                    assets: rcx.assets,
                };
                handler.render(&mut layer_ctx);
            }
        }
    }
}
