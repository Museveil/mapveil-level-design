//! Canvas host for level documents, providing interactive pan/zoom, grid, layer rendering and tool dispatch.

use egui::{CursorIcon, Key, PointerButton, Rect, Sense, StrokeKind, Ui};
use glam::IVec2;
use mv_canvas::grid::{draw_grid, selection_rect};
use mv_canvas::theme::{self, Tokens};
use mv_core::level::Level;
use mv_ui_api::canvas::{CanvasCtx, CanvasTool, LayerHandler, LayerRenderCtx};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;

use crate::canvas_helpers::{compute_erased_above_map, render_floating_inspector};
pub use crate::canvas_helpers::{neighbor_levels, LevelCanvasState};
use crate::canvas_overlays::{
    render_hover_footprint, render_neighbor_levels, render_parallax_preview_bar,
};

/// Renders the level canvas host.
pub fn render_level_canvas(
    ui: &mut Ui,
    level: &Level,
    state: &mut LevelCanvasState,
    layer_handlers: &[Box<dyn LayerHandler>],
    inspector_sections: &mut [Box<dyn InspectorSection>],
    active_tool: &mut Option<Box<dyn CanvasTool>>,
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    let available_rect = ui.available_rect_before_wrap();
    state.viewport.screen_rect = available_rect;

    if let Some(entity_id) = state.pending_focus_entity.take() {
        if !state.focus_entity(level, entity_id, available_rect) && !state.initialized {
            state.fit_to_level(level, available_rect);
        }
    } else if !state.initialized {
        state.fit_to_level(level, available_rect);
    }

    // Allocate interactive canvas surface
    let input_enabled = ui.is_enabled() && !cx.is_modal_open();
    let response = ui.allocate_rect(available_rect, Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(available_rect);

    // Fill outer workspace well (matches atlas canvas background)
    painter.rect_filled(available_rect, 0.0, t.sunken);

    // 1. Pan & Zoom Input Handling (blocked while any modal dialog/window is open)
    let is_space = input_enabled && ui.input(|i| i.key_down(Key::Space));
    let middle_down = input_enabled && response.dragged_by(PointerButton::Middle);
    let primary_drag = input_enabled && response.dragged_by(PointerButton::Primary);
    let is_panning = middle_down || (is_space && primary_drag);

    if is_panning {
        let delta = response.drag_delta();
        state.viewport.pan_by(delta);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if is_space && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    // Zooming via scroll wheel focused at cursor position
    if input_enabled && response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y != 0.0 {
            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
            if let Some(mouse_pos) = response.hover_pos() {
                state.viewport.zoom_at(factor, mouse_pos);
            }
        }
    }

    // Keyboard shortcuts for zoom
    if input_enabled && (response.hovered() || response.has_focus()) {
        if ui.input(|i| i.key_pressed(Key::Equals)) {
            state.viewport.zoom_at(1.2, available_rect.center());
        }
        if ui.input(|i| i.key_pressed(Key::Minus)) {
            state.viewport.zoom_at(1.0 / 1.2, available_rect.center());
        }
        if ui.input(|i| {
            i.key_pressed(Key::Num0) || (i.modifiers.command && i.key_pressed(Key::Num0))
        }) {
            state.viewport.set_zoom(1.0);
        }
    }

    // 2. Draw Neighbor Levels (same world & same world_depth, dimmed like LDtk)
    let active_ref_pick = cx
        .pick_mode()
        .and_then(|pm| crate::ref_pick_overlay::resolve_active_ref_pick(cx.project(), pm));
    let is_entity_ref_pick = matches!(active_ref_pick, Some(Ok(_)));
    if matches!(active_ref_pick, Some(Err(()))) {
        cx.emit(mv_ui_api::events::EditorEvent::SetCanvasPickMode(None));
        cx.status("Source entity no longer exists");
    }

    let pointer_activated = input_enabled
        && (response.double_clicked()
            || (is_entity_ref_pick && response.clicked_by(egui::PointerButton::Primary)))
        && !is_panning;
    let pointer_pos = if input_enabled {
        response
            .interact_pointer_pos()
            .or_else(|| ui.ctx().input(|i| i.pointer.interact_pos()))
    } else {
        None
    };
    let (clicked_neighbor, pointer_over_neighbor) = if state.isolated {
        (None, false)
    } else {
        render_neighbor_levels(
            &painter,
            available_rect,
            level,
            state,
            layer_handlers,
            active_ref_pick.as_ref(),
            pointer_pos,
            pointer_activated,
            cx,
            &t,
        )
    };

    if let Some(nid) = clicked_neighbor {
        cx.emit(mv_ui_api::events::EditorEvent::OpenDocument(
            mv_core::command::DocKind::Level(nid),
        ));
    }

    // 3. Draw Active Level Bounds with theme-matched surface & shadow
    let level_min_world = level.world_pos;
    let level_max_world =
        level.world_pos + IVec2::new(level.size_px.x as i32, level.size_px.y as i32);
    let level_screen_min = state.viewport.world_to_screen(level_min_world);
    let level_screen_max = state.viewport.world_to_screen(level_max_world);
    let level_screen_rect = Rect::from_two_pos(level_screen_min, level_screen_max);
    let clipped_level_rect = level_screen_rect.intersect(available_rect);

    let active_layer_def = cx.active_layer().and_then(|id| cx.project().defs.layer(id));
    let active_grid_size = active_layer_def
        .map(|d| IVec2::new(d.grid_size.x.max(1) as i32, d.grid_size.y.max(1) as i32))
        .unwrap_or_else(|| {
            let dg = cx.project().settings.default_grid_size;
            IVec2::new(dg.x.max(1) as i32, dg.y.max(1) as i32)
        });

    if clipped_level_rect.is_positive() {
        painter.add(theme::shadow(&t).as_shape(level_screen_rect, 0.0));
        painter.rect_stroke(
            level_screen_rect,
            0.0,
            egui::Stroke::new(2.0, t.accent),
            egui::StrokeKind::Outside,
        );
        let level_surface = theme::mix(t.sunken, t.ink_strong, if t.dark { 0.055 } else { 0.035 });
        painter.rect_filled(clipped_level_rect, 0.0, level_surface);
    }

    // Level border outline
    painter.rect_stroke(
        level_screen_rect,
        0.0,
        egui::Stroke::new(1.5, t.line_strong),
        StrokeKind::Outside,
    );

    // 3. Layer Render Loop with Viewport Culling
    let (vis_min, vis_max) = state.viewport.visible_world_bounds();
    let level_offscreen = level_max_world.x < vis_min.x
        || level_min_world.x > vis_max.x
        || level_max_world.y < vis_min.y
        || level_min_world.y > vis_max.y;

    if !level_offscreen {
        let active_world = cx.project().level_and_world(level.id).map(|(w, _)| w);
        let erased_above = if state.auto_rules_visible {
            compute_erased_above_map(level, cx.project(), active_world)
        } else {
            std::collections::HashMap::new()
        };
        // Render layers in this level's own bottom-to-top order (`rev()`) so
        // reordering layers in the Layers workspace does not affect canvas order.
        let ordered_ids = level.ordered_layer_def_ids(&cx.project().defs.layers);
        for def_id in ordered_ids.into_iter().rev() {
            let Some(def) = cx.project().defs.layer(def_id) else {
                continue;
            };
            if !active_world
                .is_none_or(|w| w.layer_renders_in_world(def, &cx.project().defs.layers))
            {
                continue;
            }
            let virtual_auto;
            let layer: &mv_core::layer::LayerInstance = if let Some(inst) = level.layer(def.id) {
                inst
            } else if def.kind == mv_core::layer::LayerKind::Auto {
                virtual_auto =
                    mv_core::layer::LayerInstance::new(def.id, mv_core::layer::LayerData::Auto);
                &virtual_auto
            } else {
                continue;
            };

            if !layer.visible {
                continue;
            }

            // During Parallax preview, layers flagged as `is_parallax` are driven
            // by their matching `ParallaxSource::LayerTag` items instead of the static pass.
            if state.parallax_preview
                && def.is_parallax
                && def.kind != mv_core::layer::LayerKind::Parallax
            {
                continue;
            }

            if let mv_core::layer::LayerData::Parallax(items) = &layer.data {
                let rcx = crate::parallax_render::ParallaxRenderCtx {
                    ctx: ui.ctx(),
                    painter: &painter,
                    project: cx.project(),
                    assets: cx.assets(),
                    level,
                    viewport: &state.viewport,
                    canvas_rect: available_rect,
                    layer_opacity: layer.opacity.clamp(0.0, 1.0),
                    parallax_preview: state.parallax_preview,
                    parallax_time: state.parallax_time,
                    layer_handlers,
                    selection: cx.selection(),
                    active_layer: cx.active_layer(),
                    show_intgrid_overlay: state.intgrid_overlay,
                    show_collisions: state.collisions_visible,
                    show_auto_rules: state.auto_rules_visible,
                    erased_above: &erased_above,
                };
                crate::parallax_render::render_parallax_items(&rcx, items);
                if state.parallax_preview
                    && state.parallax_playing
                    && items
                        .iter()
                        .any(|it| it.visible && it.auto_scroll != glam::Vec2::ZERO)
                {
                    let dt = ui.input(|i| i.stable_dt) as f64;
                    state.parallax_time += dt.clamp(0.0, 0.1);
                    ui.ctx().request_repaint();
                }
                continue;
            }

            let kind = layer.kind();
            if let Some(handler) = layer_handlers.iter().find(|h| h.kind() == kind) {
                let is_active = cx.active_layer() == Some(layer.def_id);
                let mut offset_level;
                let render_level = if layer.px_offset != IVec2::ZERO {
                    offset_level = level.clone();
                    offset_level.world_pos += layer.px_offset;
                    &offset_level
                } else {
                    level
                };
                let mut layer_ctx = LayerRenderCtx {
                    painter: &painter,
                    viewport: &state.viewport,
                    layer,
                    level: render_level,
                    project: cx.project(),
                    selection: cx.selection(),
                    is_active,
                    show_intgrid_overlay: state.intgrid_overlay,
                    show_collisions: state.collisions_visible,
                    show_auto_rules: state.auto_rules_visible,
                    erased_cells: erased_above.get(&def.id),
                    opacity: layer.opacity.clamp(0.0, 1.0),
                    assets: cx.assets(),
                };
                handler.render(&mut layer_ctx);
            }
        }
    }

    // 4. Grid Drawing (always on top of tiles, strictly inside level bounds)
    if state.grid_visible && clipped_level_rect.is_positive() {
        draw_grid(
            &painter,
            clipped_level_rect,
            &state.viewport,
            active_grid_size.x.max(1),
            &t,
        );
    }

    // 4a. Level custom field overlays & smart-color border
    if !level_offscreen {
        if let Some(smart_col) = mv_canvas::field_overlays::level_smart_color(cx.project(), level) {
            painter.rect_stroke(
                level_screen_rect,
                0.0,
                egui::Stroke::new(2.0, smart_col),
                egui::StrokeKind::Inside,
            );
        }
        mv_canvas::field_overlays::render_level_field_overlays(
            &painter,
            cx.project(),
            cx.assets(),
            level,
            level_screen_rect,
            state.viewport.zoom,
            1.0,
            false,
        );
    }

    // 4b. Canvas Tile Selection & Hover Indicator
    if let mv_ui_api::selection::Selection::Tiles { layer_id, cells } = cx.selection() {
        if cx.active_layer() == Some(*layer_id) {
            for cell in cells {
                let cell_rect =
                    state
                        .viewport
                        .grid_to_screen(*cell, level.world_pos, active_grid_size);
                selection_rect(&painter, cell_rect, &t);
            }
        }
    }

    // 5. Tool Input Dispatch & Overlay (raw input completely skipped while modal is open)
    if input_enabled
        && !is_panning
        && (response.hovered()
            || response.dragged_by(PointerButton::Primary)
            || response.dragged_by(PointerButton::Secondary))
    {
        let pointer_pos = response
            .hover_pos()
            .or_else(|| ui.input(|i| i.pointer.latest_pos()));
        let world_pos = pointer_pos.map(|p| state.viewport.screen_to_world(p));
        let grid_pos = pointer_pos.map(|p| {
            state
                .viewport
                .screen_to_grid(p, level.world_pos, active_grid_size)
        });

        if let (Some(gpos), Some(layer_def)) = (grid_pos, active_layer_def) {
            render_hover_footprint(
                ui,
                &painter,
                state,
                level,
                gpos,
                layer_def,
                active_grid_size,
                clipped_level_rect,
                cx,
                &t,
            );
        }

        if let Some(tool) = active_tool {
            let mut cv = CanvasCtx {
                viewport: &state.viewport,
                pointer_pos,
                world_pos,
                grid_pos,
                modifiers: ui.input(|i| i.modifiers),
                response: &response,
                active_layer_id: cx.active_layer(),
                active_level_id: level.id,
                grid_snap: state.grid_snap,
            };

            let is_parallax_layer = cx
                .active_layer()
                .and_then(|id| cx.project().defs.layer(id))
                .is_some_and(|d| d.kind == mv_core::layer::LayerKind::Parallax);
            tool.render_overlay(&painter, &cv, cx, clipped_level_rect);
            if !pointer_over_neighbor && !is_entity_ref_pick && !is_parallax_layer {
                tool.on_input(&mut cv, cx);
            }
        }
    }

    // 5b. Cross-level EntityRef pick overlay & banner (works with any active tool/layer)
    if let Some(Ok(ref pick)) = active_ref_pick {
        let primary_clicked =
            input_enabled && response.clicked_by(egui::PointerButton::Primary) && !is_panning;
        crate::ref_pick_overlay::render_entity_ref_pick_overlay(
            ui,
            &painter,
            &state.viewport,
            level,
            available_rect,
            pointer_pos,
            pointer_over_neighbor,
            primary_clicked,
            pick,
            cx,
            &t,
        );
        crate::ref_pick_overlay::render_entity_ref_pick_banner(
            ui,
            available_rect,
            Some(level.id),
            pick,
            cx,
            &t,
        );
    } else {
        // 5c. Built-in Mini Camera & direct Parallax item transform gizmo (only when a Parallax layer is active).
        if let Some(active_id) = cx.active_layer() {
            if cx
                .project()
                .defs
                .layer(active_id)
                .is_some_and(|d| d.kind == mv_core::layer::LayerKind::Parallax)
            {
                crate::parallax_gizmo::render_and_handle_parallax_gizmo(
                    ui,
                    &painter,
                    available_rect,
                    &state.viewport,
                    level,
                    active_id,
                    cx,
                    &t,
                    state.parallax_preview,
                    is_panning || !input_enabled,
                );
            }
        }
        render_parallax_preview_bar(ui, available_rect, level, state, cx, &t);
    }

    // 6. Floating Properties Window (if enabled)
    if state.show_floating_properties {
        render_floating_inspector(ui, available_rect, level, state, inspector_sections, cx);
    }
}
