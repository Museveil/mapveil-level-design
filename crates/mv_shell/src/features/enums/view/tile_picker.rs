//! Tile picker modal integration for enum values.

use egui::{
    vec2, Context, CornerRadius, Frame, Id, Margin, Order, RichText, ScrollArea, Sense, Stroke,
};
use mv_canvas::theme::Tokens;
use mv_core::layer::TileRef;
use mv_ui_api::AssetService;

use super::types::EnumViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::tile_bounds::TileGrid;
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};

/// Renders the tile picker modal popup and updates tile bindings if a tile is chosen.
pub fn render_tile_picker_modal(app: &mut ShellApp, ctx: &Context, state: &mut EnumViewState) {
    let target_enum_id = state
        .tile_picker
        .target
        .as_ref()
        .map(|t| t.enum_id)
        .or(app.selected_enum_def);

    let active_ts_id = target_enum_id.and_then(|eid| {
        app.enum_draft
            .iter()
            .find(|e| e.id == eid)
            .and_then(|e| e.tileset_id)
    });

    if state.tile_picker.is_open {
        if let (Some(ts_id), Some(ts)) = (
            active_ts_id,
            active_ts_id.and_then(|id| app.project.defs.tileset(id)),
        ) {
            if ts.is_collection() {
                render_enum_collection_picker(
                    app,
                    ctx,
                    state,
                    ts_id,
                    ts.name.clone(),
                    ts.images().to_vec(),
                );
                return;
            }
        }
    }

    let active_tileset_data = active_ts_id
        .and_then(|id| app.project.defs.tileset(id))
        .map(TilesetData::from)
        .unwrap_or_else(TilesetData::empty);

    let current_bound_tile_rect = if let Some(target) = state.tile_picker.target.as_ref() {
        app.enum_draft
            .iter()
            .find(|e| e.id == target.enum_id)
            .and_then(|ed| ed.values.iter().find(|v| v.id == target.value_id))
            .and_then(|v| {
                let img_w = app
                    .resolve_tileset_image_size(active_tileset_data.id)
                    .map(|(w, _)| w)
                    .unwrap_or(256);
                let tile_w = active_tileset_data.tile_size.x.max(1);
                let padding = active_tileset_data.padding;
                let spacing = active_tileset_data.spacing;
                let eff_w = img_w.saturating_sub(padding * 2);
                let stride_x = tile_w + spacing;
                let cols = (eff_w + spacing).checked_div(stride_x).unwrap_or(1).max(1);
                app.get_enum_value_tile_rect(target.enum_id, &v.id, v.tile.as_ref(), cols)
            })
    } else {
        None
    };

    state
        .tile_picker
        .set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
    match state
        .tile_picker
        .show(ctx, &active_tileset_data, current_bound_tile_rect)
    {
        TilePickerEvent::Selected(picked_rect) => {
            if let Some(target) = state.tile_picker.target.clone() {
                let target_enum_id = target.enum_id;
                let target_val_id = target.value_id;

                let target_ts_id = app
                    .enum_draft
                    .iter()
                    .find(|e| e.id == target_enum_id)
                    .and_then(|e| e.tileset_id)
                    .or(active_ts_id);

                if let Some(ts_id) = target_ts_id {
                    let img_w = app
                        .resolve_tileset_image_size(ts_id)
                        .map(|(w, _)| w)
                        .unwrap_or(256);
                    let tile_w = active_tileset_data.tile_size.x.max(1);
                    let tile_h = active_tileset_data.tile_size.y.max(1);
                    let padding = active_tileset_data.padding;
                    let spacing = active_tileset_data.spacing;
                    let eff_w = img_w.saturating_sub(padding * 2);
                    let stride_x = tile_w + spacing;
                    let cols = (eff_w + spacing).checked_div(stride_x).unwrap_or(1).max(1);
                    let grid = TileGrid::new(tile_w, tile_h, spacing, padding, cols, 1000);
                    let top_left_id = picked_rect.top_left_id(&grid);

                    if let Some(ed) = app.enum_draft.iter_mut().find(|e| e.id == target_enum_id) {
                        if let Some(v) = ed.values.iter_mut().find(|v| v.id == target_val_id) {
                            v.tile = Some(TileRef::new(ts_id, top_left_id));
                        }
                    }
                    if let Some(draft) = app.enum_drafts.get_mut(&target_enum_id) {
                        if let Some(v) = draft.def.values.iter_mut().find(|v| v.id == target_val_id)
                        {
                            v.tile = Some(TileRef::new(ts_id, top_left_id));
                        }
                        draft.tile_rects.insert(target_val_id.clone(), picked_rect);
                        draft.revision += 1;
                    }
                    app.enum_value_tile_rects
                        .insert((target_enum_id, target_val_id), picked_rect);
                    app.enum_draft_revision += 1;
                }
                ctx.request_repaint();
            }
        }
        TilePickerEvent::Closed => {
            state.tile_picker.target = None;
            state.tile_picker.target_val_id = None;
        }
        TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
    }
}

fn render_enum_collection_picker(
    app: &mut ShellApp,
    ctx: &Context,
    state: &mut EnumViewState,
    tileset_id: mv_core::id::TilesetDefId,
    tileset_name: String,
    images: Vec<mv_core::defs::TilesetImage>,
) {
    let t = Tokens::get(ctx);
    let esc_pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if esc_pressed {
        state.tile_picker.is_open = false;
        state.tile_picker.target = None;
        state.tile_picker.target_val_id = None;
        return;
    }

    let frame_nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(Id::new("mv_floating_modal_frame"), frame_nr);
    });

    let open_frame_id = Id::new("enum_collection_picker_open_frame");
    let opened_frame = ctx.data(|d| d.get_temp::<u64>(open_frame_id));
    let is_opening_frame = match opened_frame {
        None => {
            ctx.data_mut(|d| d.insert_temp(open_frame_id, frame_nr));
            true
        }
        Some(f) => f == frame_nr,
    };

    let screen = ctx.viewport_rect();
    egui::Area::new(Id::new("enum_collection_picker_backdrop"))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (bg_rect, _) =
                ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(bg_rect, CornerRadius::ZERO, t.bg.gamma_multiply(0.65));
        });

    let current_tile_id = state.tile_picker.target.as_ref().and_then(|target| {
        app.enum_draft
            .iter()
            .find(|e| e.id == target.enum_id)
            .and_then(|ed| ed.values.iter().find(|v| v.id == target.value_id))
            .and_then(|v| v.tile)
            .filter(|tr| tr.tileset_id == tileset_id)
            .map(|tr| tr.tile_id)
    });

    let mut close = false;
    let mut picked_id: Option<u32> = None;

    let win_resp = egui::Window::new(format!("Pick Image — {tileset_name}"))
        .id(Id::new("enum_collection_picker_window"))
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(520.0, 380.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .frame(
            Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.line_strong))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(12)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} image(s)", images.len()))
                        .size(11.0)
                        .color(t.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            if images.is_empty() {
                ui.label(
                    RichText::new("No images in this collection yet.")
                        .size(11.0)
                        .color(t.muted),
                );
                return;
            }

            ScrollArea::vertical()
                .id_salt("enum_collection_picker_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for (idx, img) in images.iter().enumerate() {
                            let file_name = std::path::Path::new(&img.path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(img.path.as_str());
                            let is_current = current_tile_id == Some(idx as u32);
                            let (card_rect, resp) =
                                ui.allocate_exact_size(vec2(80.0, 78.0), Sense::click());
                            if ui.is_rect_visible(card_rect) {
                                let p = ui.painter();
                                let border = if resp.hovered() || is_current {
                                    Stroke::new(1.5, t.accent)
                                } else {
                                    t.hairline()
                                };
                                p.rect_filled(card_rect, CornerRadius::same(2), t.sunken);
                                p.rect_stroke(
                                    card_rect,
                                    CornerRadius::same(2),
                                    border,
                                    egui::StrokeKind::Inside,
                                );
                                let thumb_rect = egui::Rect::from_center_size(
                                    egui::pos2(card_rect.center().x, card_rect.min.y + 30.0),
                                    vec2(48.0, 48.0),
                                );
                                if let Ok(tex) = app.assets.load_texture(ctx, &img.path) {
                                    let uv = egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    );
                                    p.image(tex.id(), thumb_rect, uv, egui::Color32::WHITE);
                                }
                                p.text(
                                    egui::pos2(card_rect.center().x, card_rect.max.y - 10.0),
                                    egui::Align2::CENTER_CENTER,
                                    file_name,
                                    egui::FontId::proportional(9.5),
                                    t.ink,
                                );
                            }
                            if resp
                                .on_hover_text(format!(
                                    "{}\n{}x{} px",
                                    img.path, img.size.x, img.size.y
                                ))
                                .clicked()
                            {
                                picked_id = Some(idx as u32);
                            }
                        }
                    });
                });
        });

    if !is_opening_frame
        && !egui::Popup::is_any_open(ctx)
        && ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
    {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if let Some(resp) = &win_resp {
                if !resp.response.rect.contains(pos) {
                    close = true;
                }
            }
        }
    }

    if let Some(tile_id) = picked_id {
        if let Some(target) = state.tile_picker.target.clone() {
            let target_enum_id = target.enum_id;
            let target_val_id = target.value_id;
            if let Some(ed) = app.enum_draft.iter_mut().find(|e| e.id == target_enum_id) {
                if let Some(v) = ed.values.iter_mut().find(|v| v.id == target_val_id) {
                    v.tile = Some(TileRef::new(tileset_id, tile_id));
                }
            }
            if let Some(draft) = app.enum_drafts.get_mut(&target_enum_id) {
                if let Some(v) = draft.def.values.iter_mut().find(|v| v.id == target_val_id) {
                    v.tile = Some(TileRef::new(tileset_id, tile_id));
                }
                draft.tile_rects.remove(&target_val_id);
                draft.revision += 1;
            }
            app.enum_value_tile_rects
                .remove(&(target_enum_id, target_val_id));
            app.enum_draft_revision += 1;
            ctx.request_repaint();
        }
    }
    if close {
        ctx.data_mut(|d| d.remove::<u64>(open_frame_id));
        state.tile_picker.is_open = false;
        state.tile_picker.target = None;
        state.tile_picker.target_val_id = None;
    }
}
