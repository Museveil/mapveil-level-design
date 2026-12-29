//! Centered floating grid modal for picking an image from an Image Collection tileset.
//!
//! Styled identically to the theme-aware `TilePicker` modal (`t.panel`, `t.outline()`,
//! `CornerRadius::ZERO`, `t.bg.gamma_multiply(0.65)` backdrop).

use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Layout, Margin, Modifiers,
    Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_ui_api::assets::AssetService;

/// Outcome emitted by [`show_image_collection_picker`].
pub(super) enum ImagePickerEvent {
    None,
    Selected(u32),
    Closed,
}

/// Renders the floating Image Collection grid picker centered over the viewport.
pub(super) fn show_image_collection_picker(
    ctx: &egui::Context,
    t: &Tokens,
    assets: &dyn AssetService,
    tileset: &TilesetDef,
    selected_tile_id: u32,
) -> ImagePickerEvent {
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        return ImagePickerEvent::Closed;
    }

    let screen_rect = ctx.viewport_rect();
    let popup_w = (screen_rect.width() * 0.72).clamp(360.0, 960.0).round();
    let popup_h = (screen_rect.height() * 0.72).clamp(260.0, 720.0).round();
    let popup_min = Pos2::new(
        screen_rect.min.x + ((screen_rect.width() - popup_w) / 2.0).round(),
        screen_rect.min.y + ((screen_rect.height() - popup_h) / 2.0).round(),
    );
    let popup_rect = Rect::from_min_size(popup_min, vec2(popup_w, popup_h));

    ctx.data_mut(|d| {
        d.insert_temp(
            Id::new("mv_floating_modal_frame"),
            ctx.cumulative_frame_nr(),
        );
    });

    // Theme-aware backdrop
    egui::Area::new(Id::new("parallax_img_picker_backdrop"))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            ui.painter().rect_filled(
                screen_rect,
                CornerRadius::ZERO,
                t.bg.gamma_multiply(0.65),
            );
        });

    let mut event = ImagePickerEvent::None;

    if ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary)) {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !popup_rect.contains(pos) {
                return ImagePickerEvent::Closed;
            }
        }
    }

    let images = tileset.images();

    egui::Area::new(Id::new("parallax_img_picker_window"))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(popup_min)
        .show(ctx, |ui| {
            Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_width(popup_w);
                    ui.set_height(popup_h);

                    // Header bar
                    Frame::new()
                        .fill(t.sunken)
                        .stroke(t.hairline())
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(popup_w - 24.0);
                            ui.horizontal(|ui| {
                                ui.label(Icon::Image.rich(ui.ctx(), 14.0, t.accent_ink));
                                ui.label(
                                    RichText::new(format!(
                                        "{}  ({})",
                                        tileset.name,
                                        images.len()
                                    ))
                                    .size(12.0)
                                    .strong()
                                    .color(t.ink_strong),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Close.rich(ui.ctx(), 13.0, t.ink),
                                            )
                                            .fill(t.panel)
                                            .stroke(t.hairline())
                                            .corner_radius(CornerRadius::ZERO)
                                            .min_size(vec2(24.0, 24.0)),
                                        )
                                        .on_hover_text("Close (Esc)")
                                        .clicked()
                                    {
                                        event = ImagePickerEvent::Closed;
                                    }
                                });
                            });
                        });

                    // Scrollable grid of thumbnails
                    let inner_pad = 12.0;
                    let thumb = 104.0;
                    let gap = 10.0;
                    ScrollArea::vertical()
                        .id_salt(("parallax_img_picker_scroll", tileset.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin::same(inner_pad as i8))
                                .show(ui, |ui| {
                                    let avail_w = (popup_w - inner_pad * 2.0 - 8.0).max(thumb);
                                    ui.set_width(avail_w);
                                    if images.is_empty() {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(40.0);
                                            ui.label(
                                                RichText::new("This collection has no images yet.")
                                                    .color(t.muted),
                                            );
                                        });
                                        return;
                                    }

                                    let cols =
                                        ((avail_w + gap) / (thumb + gap)).floor().max(1.0) as usize;
                                    ui.spacing_mut().item_spacing = vec2(gap, gap);
                                    for (row_idx, chunk) in images.chunks(cols).enumerate() {
                                        ui.horizontal(|ui| {
                                            for (col_idx, img) in chunk.iter().enumerate() {
                                                let idx = (row_idx * cols + col_idx) as u32;
                                                let is_sel = idx == selected_tile_id;
                                                let card_h = thumb + 34.0;
                                                let (card_rect, resp) = ui.allocate_exact_size(
                                                    vec2(thumb, card_h),
                                                    Sense::click(),
                                                );
                                                let resp = resp
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text(format!(
                                                        "#{idx}: {} ({}×{} px)",
                                                        img.path, img.size.x, img.size.y
                                                    ));

                                                let p = ui.painter();
                                                let fill = if is_sel {
                                                    mv_canvas::theme::tint(t.accent, 0.16)
                                                } else if resp.hovered() {
                                                    t.sunken
                                                } else {
                                                    t.bg
                                                };
                                                let stroke = if is_sel {
                                                    Stroke::new(2.0, t.accent)
                                                } else if resp.hovered() {
                                                    Stroke::new(1.0, t.line_strong)
                                                } else {
                                                    t.hairline()
                                                };
                                                p.rect_filled(card_rect, CornerRadius::ZERO, fill);

                                                let img_rect = Rect::from_min_size(
                                                    card_rect.min + vec2(4.0, 4.0),
                                                    vec2(thumb - 8.0, thumb - 8.0),
                                                );
                                                p.rect_filled(
                                                    img_rect,
                                                    CornerRadius::ZERO,
                                                    t.sunken,
                                                );
                                                if let Ok(tex) =
                                                    assets.load_texture(ctx, &img.path)
                                                {
                                                    let uv = Rect::from_min_max(
                                                        Pos2::ZERO,
                                                        Pos2::new(1.0, 1.0),
                                                    );
                                                    p.image(tex.id(), img_rect, uv, Color32::WHITE);
                                                }

                                                let file_label = std::path::Path::new(&img.path)
                                                    .file_name()
                                                    .and_then(|s| s.to_str())
                                                    .unwrap_or(&img.path);
                                                let meta_rect = Rect::from_min_max(
                                                    Pos2::new(
                                                        card_rect.min.x + 5.0,
                                                        img_rect.max.y + 3.0,
                                                    ),
                                                    Pos2::new(
                                                        card_rect.max.x - 5.0,
                                                        card_rect.max.y - 3.0,
                                                    ),
                                                );
                                                let mut child = ui.new_child(
                                                    egui::UiBuilder::new().max_rect(meta_rect),
                                                );
                                                child.vertical(|ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(file_label)
                                                                .size(10.0)
                                                                .color(if is_sel {
                                                                    t.ink_strong
                                                                } else {
                                                                    t.ink
                                                                }),
                                                        )
                                                        .truncate(),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "#{idx} · {}×{}",
                                                            img.size.x, img.size.y
                                                        ))
                                                        .size(9.0)
                                                        .color(t.muted),
                                                    );
                                                });

                                                ui.painter().rect_stroke(
                                                    card_rect,
                                                    CornerRadius::ZERO,
                                                    stroke,
                                                    StrokeKind::Inside,
                                                );
                                                if resp.clicked() {
                                                    event = ImagePickerEvent::Selected(idx);
                                                }
                                            }
                                        });
                                    }
                                });
                        });
                });
        });

    event
}
