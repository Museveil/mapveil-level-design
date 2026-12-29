//! Row and toolbar button widgets matching the `Layers` panel card style.

use egui::{
    vec2, Align, Button, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_core::parallax::{ParallaxItem, ParallaxSource};

use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

pub(super) enum RowAction {
    None,
    Select,
    ToggleVisible,
    StartDrag,
    ContextMenu(egui::Pos2),
}

pub(super) fn render_item_row(
    ui: &mut Ui,
    t: &Tokens,
    item: &ParallaxItem,
    selected: bool,
    dragging: bool,
) -> (Rect, RowAction) {
    let mut action = RowAction::None;
    let fill = if selected { t.sunken } else { t.panel };
    let stroke = if dragging {
        Stroke::new(1.5, theme::tint(t.accent, 0.5))
    } else if selected {
        Stroke::new(1.5, t.accent)
    } else {
        t.hairline()
    };

    let mut drag_rect = None;
    let mut eye_rect = None;

    let frame = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Dedicated 6-dot drag handle matching `LayersPanel`.
                let (h_rect, h_resp) = ui.allocate_exact_size(vec2(14.0, 22.0), Sense::drag());
                let h_resp = h_resp
                    .on_hover_cursor(CursorIcon::Grab)
                    .on_hover_text("Drag to reorder or move between groups");
                paint_icon(
                    ui.painter(),
                    h_rect.center(),
                    Icon::Drag,
                    13.0,
                    if h_resp.hovered() || dragging {
                        t.ink_strong
                    } else {
                        t.faint
                    },
                );
                if h_resp.drag_started_by(egui::PointerButton::Primary) {
                    action = RowAction::StartDrag;
                }
                drag_rect = Some(h_rect);

                // Framed square source icon badge matching `render_kind_icon`.
                let (icon, accent_col) = match item.source {
                    ParallaxSource::Image { .. } => (Icon::Image, Color32::from_rgb(56, 189, 248)),
                    ParallaxSource::Layer { .. } | ParallaxSource::LayerTag { .. } => {
                        (Icon::Layer, Color32::from_rgb(192, 132, 252))
                    }
                };
                render_source_badge(ui, t, icon, accent_col, !item.visible);

                let text_col = if !item.visible {
                    t.faint
                } else if selected {
                    t.ink_strong
                } else {
                    t.ink
                };
                let speed_badge = format!("{:.1}×", item.speed.x);
                let text_w = (ui.available_width() - 56.0).max(24.0);
                ui.allocate_ui_with_layout(
                    vec2(text_w, 22.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&item.name).strong().color(text_col))
                                .truncate()
                                .selectable(false),
                        );
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (eye, tip, eye_col) = if item.visible {
                        (Icon::Eye, "Hide parallax item", t.muted)
                    } else {
                        (Icon::EyeOff, "Show parallax item", t.faint)
                    };
                    let btn_resp = ui
                        .add(
                            Button::new(eye.rich(ui.ctx(), 13.0, eye_col))
                                .frame(false)
                                .min_size(vec2(20.0, 20.0)),
                        )
                        .on_hover_text(tip);
                    eye_rect = Some(btn_resp.rect);
                    if btn_resp.clicked() {
                        action = RowAction::ToggleVisible;
                    }
                    ui.label(RichText::new(speed_badge).size(9.5).color(t.muted));
                });
            });
        });

    let card_rect = frame.response.rect;
    let resp = ui.interact(
        card_rect,
        Id::new(("parallax_row_interact", item.id)),
        Sense::click(),
    );
    if matches!(action, RowAction::None) && resp.clicked() {
        let on_handle = drag_rect.is_some_and(|r| {
            resp.interact_pointer_pos()
                .is_some_and(|p| r.contains(p))
        });
        let on_eye = eye_rect.is_some_and(|r| {
            resp.interact_pointer_pos()
                .is_some_and(|p| r.contains(p))
        });
        if !on_handle && !on_eye {
            action = RowAction::Select;
        }
    }
    if resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            action = RowAction::ContextMenu(pos);
        }
    }
    (card_rect, action)
}

fn render_source_badge(ui: &mut Ui, t: &Tokens, icon: Icon, base_color: Color32, dimmed: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    let bg = if dimmed {
        t.sunken
    } else {
        theme::tint(base_color, 0.22)
    };
    let border = if dimmed { t.faint } else { base_color };
    let fg = if dimmed { t.faint } else { base_color };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0, border), StrokeKind::Inside);
    paint_icon(ui.painter(), rect.center(), icon, 13.0, fg);
}

pub(super) fn toolbar_icon_btn(
    ui: &mut Ui,
    t: &Tokens,
    icon: Icon,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let col = if enabled { t.ink } else { t.faint };
    ui.add_enabled(
        enabled,
        Button::new(icon.rich(ui.ctx(), 13.0, col))
            .fill(t.sunken)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(CONTROL_HEIGHT_COMPACT, CONTROL_HEIGHT_COMPACT)),
    )
    .on_hover_text(tooltip)
}
