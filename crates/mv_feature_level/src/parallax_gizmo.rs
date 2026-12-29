//! Built-in Mini Camera gizmo and 8-handle transform gizmo for the primary
//! Parallax image (`rx = 0, ry = 0`) on the level canvas.
//!
//! Only rendered and interactive when the active layer is `LayerKind::Parallax`.
//! Dragging the Mini Camera takes priority over Parallax items. Dragging a
//! selected Parallax item's body moves `offset`; dragging any of its 8 handles
//! resizes `scale` (and anchors the opposite edge via `offset`), and looping
//! copies automatically follow the updated size tightly.

use egui::{
    pos2, vec2, Color32, CornerRadius, CursorIcon, Id, Painter, PointerButton, Pos2, Rect, Stroke,
    StrokeKind, Ui,
};
use glam::{IVec2, Vec2};
use mv_canvas::theme::Tokens;
use mv_core::id::LayerDefId;
use mv_core::layer::LayerData;
use mv_core::level::Level;
use mv_core::parallax::{ParallaxItem, ParallaxSource};
use mv_core::project::Project;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::selection::Selection;
use mv_ui_api::viewport::Viewport;

pub use super::parallax_gizmo_cmds::{MoveParallaxCameraCmd, TransformParallaxItemCmd};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResizeHandle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

impl ResizeHandle {
    const ALL: [Self; 8] = [
        Self::Nw,
        Self::N,
        Self::Ne,
        Self::E,
        Self::Se,
        Self::S,
        Self::Sw,
        Self::W,
    ];

    fn pos_on(self, r: Rect) -> Pos2 {
        match self {
            Self::Nw => r.left_top(),
            Self::N => pos2(r.center().x, r.top()),
            Self::Ne => r.right_top(),
            Self::E => pos2(r.right(), r.center().y),
            Self::Se => r.right_bottom(),
            Self::S => pos2(r.center().x, r.bottom()),
            Self::Sw => r.left_bottom(),
            Self::W => pos2(r.left(), r.center().y),
        }
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Self::Nw | Self::Se => CursorIcon::ResizeNwSe,
            Self::Ne | Self::Sw => CursorIcon::ResizeNeSw,
            Self::N | Self::S => CursorIcon::ResizeVertical,
            Self::E | Self::W => CursorIcon::ResizeHorizontal,
        }
    }
}

#[derive(Clone, Copy)]
enum GizmoDrag {
    Camera {
        start_pos: Vec2,
        stroke: u64,
    },
    ItemMove {
        item_id: u64,
        start_offset: Vec2,
        scale: Vec2,
        stroke: u64,
    },
    ItemResize {
        item_id: u64,
        handle: ResizeHandle,
        start_offset: Vec2,
        start_scale: Vec2,
        src_size: Vec2,
        repeat: (i32, i32),
        stroke: u64,
    },
}

/// Returns the single repeat copy index `(rx, ry)` whose center is closest to `cam_center`.
fn closest_repeat_index(
    item: &ParallaxItem,
    origin: Vec2,
    draw_size: Vec2,
    period: Vec2,
    cam_center: Vec2,
) -> (i32, i32) {
    let rx = if item.loop_x && period.x > 0.0 {
        ((cam_center.x - (origin.x + draw_size.x * 0.5)) / period.x).round() as i32
    } else {
        0
    };
    let ry = if item.loop_y && period.y > 0.0 {
        ((cam_center.y - (origin.y + draw_size.y * 0.5)) / period.y).round() as i32
    } else {
        0
    };
    (rx, ry)
}

/// Resolves the natural unscaled pixel size of a [`ParallaxItem`]'s source image/layer.
fn item_source_size(
    ctx: &egui::Context,
    assets: &dyn mv_ui_api::assets::AssetService,
    project: &Project,
    level: &Level,
    item: &ParallaxItem,
) -> Vec2 {
    match item.source {
        ParallaxSource::Image {
            tileset_id,
            tile_id,
        } => {
            if let Some(ts) = project.defs.tileset(tileset_id) {
                if let Some(r) = ts.image_rect(tile_id) {
                    return Vec2::new(r.w.max(1) as f32, r.h.max(1) as f32);
                }
                if ts.collection.is_some() {
                    let tex_path = ts
                        .image_source(tile_id)
                        .map(|(p, _)| p)
                        .unwrap_or(ts.path.as_str());
                    if let Ok(tex) = assets.load_texture(ctx, tex_path) {
                        let sz = tex.size_vec2();
                        if sz.x > 0.0 && sz.y > 0.0 {
                            return Vec2::new(sz.x, sz.y);
                        }
                    }
                }
                return Vec2::new(ts.tile_size.x.max(1) as f32, ts.tile_size.y.max(1) as f32);
            }
            Vec2::new(
                level.size_px.x.max(16) as f32,
                level.size_px.y.max(16) as f32,
            )
        }
        ParallaxSource::Layer { .. } | ParallaxSource::LayerTag { .. } => Vec2::new(
            level.size_px.x.max(16) as f32,
            level.size_px.y.max(16) as f32,
        ),
    }
}

/// Draws a crisp dashed rectangle around `rect` (matching the object transform gizmo).
fn draw_dashed_rect(painter: &Painter, rect: Rect, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    let dash = 5.0;
    let gap = 4.0;
    let edges = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (a, b) in edges {
        let len = (b - a).length();
        if len <= 0.5 {
            continue;
        }
        let dir = (b - a) / len;
        let mut d = 0.0;
        while d < len {
            let end = (d + dash).min(len);
            painter.line_segment([a + dir * d, a + dir * end], stroke);
            d += dash + gap;
        }
    }
}

/// Renders the non-deletable Mini Camera frame and the 8-handle primary-image
/// transform gizmo for the selected Parallax item.
#[allow(clippy::too_many_arguments)]
pub fn render_and_handle_parallax_gizmo(
    ui: &mut Ui,
    painter: &Painter,
    canvas_rect: Rect,
    viewport: &Viewport,
    level: &Level,
    layer_def_id: LayerDefId,
    cx: &mut EditorCtx,
    t: &Tokens,
    parallax_preview: bool,
    is_panning: bool,
) {
    let cam = level.parallax_camera;
    let cam_delta = cam.resolved_delta(level);
    let level_pos = Vec2::new(level.world_pos.x as f32, level.world_pos.y as f32);
    let level_center =
        level_pos + Vec2::new(level.size_px.x as f32 * 0.5, level.size_px.y as f32 * 0.5);
    let half_view = Vec2::new(cam.view_size.x as f32 * 0.5, cam.view_size.y as f32 * 0.5);
    let cam_wmin = level_center + cam_delta - half_view;
    let cam_wmax = level_center + cam_delta + half_view;
    let cam_rect = Rect::from_two_pos(
        viewport.world_to_screen(IVec2::new(cam_wmin.x as i32, cam_wmin.y as i32)),
        viewport.world_to_screen(IVec2::new(cam_wmax.x as i32, cam_wmax.y as i32)),
    );

    let clipped = painter.with_clip_rect(canvas_rect);
    let center_s = cam_rect.center();

    // Mini Camera frame & crosshair
    clipped.rect_stroke(
        cam_rect,
        CornerRadius::ZERO,
        Stroke::new(2.0, t.accent),
        StrokeKind::Inside,
    );
    clipped.line_segment(
        [center_s - vec2(7.0, 0.0), center_s + vec2(7.0, 0.0)],
        Stroke::new(1.5, t.accent),
    );
    clipped.line_segment(
        [center_s - vec2(0.0, 7.0), center_s + vec2(0.0, 7.0)],
        Stroke::new(1.5, t.accent),
    );

    let badge_text = if let Some(eid) = cam.follow_entity {
        let name = level
            .entity(eid)
            .and_then(|e| cx.project().defs.entity(e.def_id))
            .map(|d| d.name.as_str())
            .unwrap_or("Entity");
        format!("CAMERA · {name}")
    } else {
        "CAMERA".to_string()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(badge_text, egui::FontId::monospace(10.0), t.bg);
    let badge_size = galley.size() + vec2(12.0, 6.0);
    let badge_rect = Rect::from_min_size(cam_rect.left_top() - vec2(0.0, badge_size.y), badge_size);
    clipped.rect_filled(badge_rect, CornerRadius::ZERO, t.accent);
    clipped.galley(badge_rect.min + vec2(6.0, 3.0), galley, t.bg);

    let drag_id = Id::new(("parallax_gizmo_drag", level.id, layer_def_id));
    let origin_id = Id::new(("parallax_gizmo_origin", level.id, layer_def_id));
    let mut active_drag: Option<GizmoDrag> = ui.data(|d| d.get_temp(drag_id));
    let mut drag_origin: Option<Pos2> = ui.data(|d| d.get_temp(origin_id));

    // Direct pointer hit-testing avoids being shadowed by the canvas's earlier
    // `allocate_rect(available_rect, Sense::click_and_drag())`.
    let input_enabled = ui.is_enabled() && !cx.is_modal_open();
    let can_hit = input_enabled && !is_panning && active_drag.is_none();
    let hover_pos = if input_enabled {
        ui.input(|i| i.pointer.hover_pos())
    } else {
        None
    };
    let press_pos = if input_enabled {
        ui.input(|i| i.pointer.press_origin())
    } else {
        None
    };
    let primary_pressed =
        input_enabled && ui.input(|i| i.pointer.button_pressed(PointerButton::Primary));
    let in_canvas = |p: Pos2| canvas_rect.contains(p);

    // Priority 1: Dragging the Mini Camera header badge or frame
    let cam_hit_rect = badge_rect.union(cam_rect);
    let cam_hovered = hover_pos.is_some_and(|p| in_canvas(p) && cam_hit_rect.contains(p));
    let mut claimed_press = false;
    if can_hit && primary_pressed {
        if let Some(p) = press_pos.or(hover_pos) {
            if in_canvas(p) && cam_hit_rect.contains(p) {
                active_drag = Some(GizmoDrag::Camera {
                    start_pos: cam_delta,
                    stroke: ui.ctx().cumulative_frame_nr().max(1),
                });
                drag_origin = Some(p);
                claimed_press = true;
            }
        }
    }
    if can_hit && cam_hovered {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    // Priority 2: Selected Parallax item primary image (`rx = 0, ry = 0`) with 8 resize handles
    let selected_item = match cx.selection() {
        Selection::ParallaxItems { layer_id, item_ids } if *layer_id == layer_def_id => {
            item_ids.first().copied().and_then(|sid| {
                level.layer(layer_def_id).and_then(|inst| match &inst.data {
                    LayerData::Parallax(items) => items.iter().find(|i| i.id == sid).cloned(),
                    _ => None,
                })
            })
        }
        _ => None,
    };

    if let Some(ref item) = selected_item {
        let src_size = item_source_size(ui.ctx(), cx.assets(), cx.project(), level, item);
        let draw_size = src_size * item.scale.max(Vec2::splat(0.01));
        let level_size = Vec2::new(level.size_px.x as f32, level.size_px.y as f32);
        let period = item.resolved_repeat_size(src_size, level_size);
        let speed = if parallax_preview {
            item.speed
        } else {
            Vec2::ONE
        };
        let shift = cam_delta * (Vec2::ONE - speed);
        let origin = level_pos + item.offset + shift;
        let cam_center = level_center + cam_delta;
        let (rx, ry) = match active_drag {
            Some(GizmoDrag::ItemResize {
                item_id, repeat, ..
            }) if item_id == item.id => repeat,
            _ => closest_repeat_index(item, origin, draw_size, period, cam_center),
        };
        let w_min = origin + Vec2::new(rx as f32 * period.x, ry as f32 * period.y);
        let w_max = w_min + draw_size;
        let item_rect = Rect::from_two_pos(
            viewport.world_to_screen(IVec2::new(w_min.x as i32, w_min.y as i32)),
            viewport.world_to_screen(IVec2::new(w_max.x as i32, w_max.y as i32)),
        );

        draw_dashed_rect(&clipped, item_rect, t.ink_strong, 1.5);

        // Draw & hit-test the 8 resize handles around the closest image copy.
        let handle_sz = 10.0;
        for h in ResizeHandle::ALL {
            let hp = h.pos_on(item_rect);
            let hr = Rect::from_center_size(hp, vec2(handle_sz, handle_sz));
            clipped.rect_filled(hr, CornerRadius::ZERO, t.ink_strong);
            clipped.rect_stroke(
                hr,
                CornerRadius::ZERO,
                Stroke::new(1.0, t.bg),
                StrokeKind::Inside,
            );

            let hit_r = hr.expand(5.0);
            if can_hit
                && !claimed_press
                && !cam_hovered
                && hover_pos.is_some_and(|p| in_canvas(p) && hit_r.contains(p))
            {
                ui.ctx().set_cursor_icon(h.cursor());
            }
            if can_hit && !claimed_press && primary_pressed {
                if let Some(p) = press_pos.or(hover_pos) {
                    if in_canvas(p) && hit_r.contains(p) {
                        active_drag = Some(GizmoDrag::ItemResize {
                            item_id: item.id,
                            handle: h,
                            start_offset: item.offset,
                            start_scale: item.scale,
                            src_size,
                            repeat: (rx, ry),
                            stroke: ui.ctx().cumulative_frame_nr().max(1),
                        });
                        drag_origin = Some(p);
                        claimed_press = true;
                    }
                }
            }
        }

        // Priority 3: Body drag to move `item.offset`
        let body_hovered = hover_pos.is_some_and(|p| in_canvas(p) && item_rect.contains(p));
        if can_hit && !claimed_press && !cam_hovered && body_hovered && active_drag.is_none() {
            ui.ctx().set_cursor_icon(CursorIcon::AllScroll);
        }
        if can_hit && !claimed_press && active_drag.is_none() && primary_pressed {
            if let Some(p) = press_pos.or(hover_pos) {
                if in_canvas(p) && item_rect.contains(p) {
                    active_drag = Some(GizmoDrag::ItemMove {
                        item_id: item.id,
                        start_offset: item.offset,
                        scale: item.scale,
                        stroke: ui.ctx().cumulative_frame_nr().max(1),
                    });
                    drag_origin = Some(p);
                }
            }
        }
    }

    // Apply active drag
    if let (Some(drag), Some(origin)) = (active_drag, drag_origin) {
        if let Some(curr) = ui.input(|i| i.pointer.interact_pos()) {
            let zoom = viewport.zoom.max(0.01);
            let mut wd = Vec2::new((curr.x - origin.x) / zoom, (curr.y - origin.y) / zoom);
            if ui.input(|i| i.modifiers.shift) {
                if wd.x.abs() >= wd.y.abs() {
                    wd.y = 0.0;
                } else {
                    wd.x = 0.0;
                }
            }
            match drag {
                GizmoDrag::Camera { start_pos, stroke } => {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    let mut next_cam = cam;
                    next_cam.pos = start_pos + wd;
                    next_cam.follow_entity = None;
                    cx.exec(MoveParallaxCameraCmd::new(level.id, next_cam, Some(stroke)));
                }
                GizmoDrag::ItemMove {
                    item_id,
                    start_offset,
                    scale,
                    stroke,
                } => {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    cx.exec(TransformParallaxItemCmd {
                        level_id: level.id,
                        layer_def_id,
                        item_id,
                        new_offset: start_offset + wd,
                        new_scale: scale,
                        previous: None,
                        stroke_id: Some(stroke),
                    });
                }
                GizmoDrag::ItemResize {
                    item_id,
                    handle,
                    start_offset,
                    start_scale,
                    src_size,
                    repeat,
                    stroke,
                } => {
                    ui.ctx().set_cursor_icon(handle.cursor());
                    let start_sz = src_size * start_scale.max(Vec2::splat(0.01));
                    let mut new_off = start_offset;
                    let mut new_sz = start_sz;

                    if matches!(
                        handle,
                        ResizeHandle::E | ResizeHandle::Ne | ResizeHandle::Se
                    ) {
                        new_sz.x = (start_sz.x + wd.x).max(8.0);
                    }
                    if matches!(
                        handle,
                        ResizeHandle::W | ResizeHandle::Nw | ResizeHandle::Sw
                    ) {
                        let clamped = wd.x.min(start_sz.x - 8.0);
                        new_off.x = start_offset.x + clamped;
                        new_sz.x = (start_sz.x - clamped).max(8.0);
                    }
                    if matches!(
                        handle,
                        ResizeHandle::S | ResizeHandle::Se | ResizeHandle::Sw
                    ) {
                        new_sz.y = (start_sz.y + wd.y).max(8.0);
                    }
                    if matches!(
                        handle,
                        ResizeHandle::N | ResizeHandle::Nw | ResizeHandle::Ne
                    ) {
                        let clamped = wd.y.min(start_sz.y - 8.0);
                        new_off.y = start_offset.y + clamped;
                        new_sz.y = (start_sz.y - clamped).max(8.0);
                    }
                    let new_scale = Vec2::new(
                        (new_sz.x / src_size.x.max(1.0)).clamp(0.05, 16.0),
                        (new_sz.y / src_size.y.max(1.0)).clamp(0.05, 16.0),
                    );
                    // If resizing a looped copy (`rx/ry != 0`) with AutoSource repeat,
                    // compensate offset so the grabbed copy stays anchored under the cursor.
                    if repeat.0 != 0 || repeat.1 != 0 {
                        if let Some(base_item) = selected_item.as_ref().filter(|i| i.id == item_id)
                        {
                            let level_size =
                                Vec2::new(level.size_px.x as f32, level.size_px.y as f32);
                            let mut start_it = base_item.clone();
                            start_it.scale = start_scale;
                            let mut next_it = base_item.clone();
                            next_it.scale = new_scale;
                            let dp = next_it.resolved_repeat_size(src_size, level_size)
                                - start_it.resolved_repeat_size(src_size, level_size);
                            new_off -= Vec2::new(repeat.0 as f32 * dp.x, repeat.1 as f32 * dp.y);
                        }
                    }
                    cx.exec(TransformParallaxItemCmd {
                        level_id: level.id,
                        layer_def_id,
                        item_id,
                        new_offset: new_off,
                        new_scale,
                        previous: None,
                        stroke_id: Some(stroke),
                    });
                }
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            active_drag = None;
            drag_origin = None;
        }
    }

    ui.data_mut(|d| {
        if let Some(drag) = active_drag {
            d.insert_temp(drag_id, drag);
        } else {
            d.remove::<GizmoDrag>(drag_id);
        }
        if let Some(origin) = drag_origin {
            d.insert_temp(origin_id, origin);
        } else {
            d.remove::<Pos2>(origin_id);
        }
    });
}
