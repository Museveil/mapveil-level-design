//! Shared custom window title bar matching the Editor chrome (`TOP_BAR_H`, brand font,
//! drag region excluding buttons, and right-aligned Minimize / optional Maximize / Close).

use egui::{
    vec2, Align, CornerRadius, CursorIcon, Id, Layout, Margin, PointerButton, Response, RichText,
    Sense, Stroke, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};

/// Configuration for [`window_chrome_bar`].
pub struct WindowChromeSpec<'a> {
    /// Unique egui ID salt for this window's drag handle.
    pub id_salt: &'a str,
    /// Title rendered in the app's brand font.
    pub title: &'a str,
    /// Whether to display the app icon on the left side of the title.
    pub show_icon: bool,
    /// Whether to display a Maximize/Restore button between Minimize and Close.
    pub show_maximize: bool,
    /// Whether to display a Minimize button.
    pub show_minimize: bool,
}

/// Actions emitted by [`window_chrome_bar`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowChromeOutcome {
    pub close_clicked: bool,
    pub minimize_clicked: bool,
    pub maximize_clicked: bool,
}

/// Renders an Editor-styled frameless window header bar.
///
/// The drag interaction excludes the right-hand window control buttons so clicks
/// on Minimize, Maximize, and Close are never swallowed by `StartDrag`.
pub fn window_chrome_bar(
    ui: &mut Ui,
    t: &Tokens,
    spec: &WindowChromeSpec<'_>,
) -> WindowChromeOutcome {
    let mut outcome = WindowChromeOutcome::default();

    let mut btn_count: f32 = 1.0; // Close is always rendered
    if spec.show_minimize {
        btn_count += 1.0;
    }
    if spec.show_maximize {
        btn_count += 1.0;
    }

    egui::Frame::new()
        .fill(t.bg)
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            let bar_resp = ui
                .allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), theme::TOP_BAR_H),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(10.0);
                        if spec.show_icon {
                            if let Some(tex) = crate::shared::branding::icon_texture(ui.ctx()) {
                                ui.add(
                                    egui::Image::new(&tex)
                                        .fit_to_exact_size(egui::vec2(18.0, 18.0)),
                                );
                                ui.add_space(8.0);
                            }
                        }
                        ui.label(
                            RichText::new(spec.title)
                                .font(egui::FontId::new(15.0, theme::brand_for(ui.ctx())))
                                .color(t.ink_strong),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            if window_control_button(ui, t, Icon::Close, "Close", true).clicked() {
                                outcome.close_clicked = true;
                            }

                            if spec.show_maximize {
                                let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                                let win_icon = if is_max {
                                    Icon::Duplicate
                                } else {
                                    Icon::Square
                                };
                                let tip = if is_max { "Restore" } else { "Maximize" };
                                if window_control_button(ui, t, win_icon, tip, false).clicked() {
                                    outcome.maximize_clicked = true;
                                }
                            }

                            if spec.show_minimize
                                && window_control_button(ui, t, Icon::Remove, "Minimize", false)
                                    .clicked()
                            {
                                outcome.minimize_clicked = true;
                            }
                        });
                    },
                )
                .response;

            let mut drag_rect = bar_resp.rect;
            drag_rect.max.x =
                (drag_rect.max.x - theme::TOP_BAR_H * btn_count - 2.0).max(drag_rect.min.x);
            if drag_rect.width() > 4.0 {
                let drag = ui.interact(drag_rect, Id::new(spec.id_salt), Sense::drag());
                if drag.drag_started_by(PointerButton::Primary) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }

            // Bottom separator hairline matching the editor top bar
            ui.painter().line_segment(
                [bar_resp.rect.left_bottom(), bar_resp.rect.right_bottom()],
                Stroke::new(1.0, t.line),
            );
        });

    outcome
}

/// Renders a full-width Editor-styled header bar **without** window control buttons,
/// suitable for sharp-cornered modal dialogs (`NOTICE & DISCLAIMER`, `LOG DETAIL`, etc.).
pub fn dialog_header_bar(ui: &mut Ui, t: &Tokens, title: &str) {
    dialog_header_bar_with_right(ui, t, title, |_| {});
}

/// Renders a full-width Editor-styled modal header bar with optional right-aligned content
/// (such as a revision badge inside `UPDATE AVAILABLE`).
///
/// The top accent stripe and bottom hairline always span the full allocated width `w`
/// rather than shrinking to the inner text width inside an `egui::Area`.
pub fn dialog_header_bar_with_right(
    ui: &mut Ui,
    t: &Tokens,
    title: &str,
    right_fn: impl FnOnce(&mut Ui),
) {
    let w = ui.available_width();
    let frame_resp = egui::Frame::new()
        .fill(t.bg)
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(w);
            ui.set_max_width(w);
            ui.allocate_ui_with_layout(
                egui::vec2(w, theme::TOP_BAR_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(w);
                    ui.set_max_width(w);
                    ui.add_space(12.0);
                    if let Some(tex) = crate::shared::branding::icon_texture(ui.ctx()) {
                        ui.add(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(18.0, 18.0)));
                        ui.add_space(8.0);
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .font(egui::FontId::new(14.0, theme::brand_for(ui.ctx())))
                                .color(t.ink_strong),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.0);
                        right_fn(ui);
                    });
                },
            );
        });
    let r = frame_resp.response.rect;
    let full_rect = egui::Rect::from_min_size(r.min, egui::vec2(w.max(r.width()), r.height()));
    ui.painter().line_segment(
        [full_rect.left_top(), full_rect.right_top()],
        Stroke::new(2.0, t.accent),
    );
    ui.painter().line_segment(
        [full_rect.left_bottom(), full_rect.right_bottom()],
        Stroke::new(1.0, t.line),
    );
}

/// Renders a flat, borderless window control button (`Minimize` / `Maximize` / `Close`)
/// matching the Launcher title bar, with crisp hover/press feedback and zero box outline.
pub(crate) fn window_control_button(
    ui: &mut Ui,
    t: &Tokens,
    icon: Icon,
    tooltip: &str,
    danger: bool,
) -> Response {
    let size = theme::TOP_BAR_H;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let pressed = resp.is_pointer_button_down_on();

        let (bg, fg) = if danger && (hovered || pressed) {
            let fill = if pressed {
                theme::mix(t.bad, egui::Color32::BLACK, 0.18)
            } else {
                t.bad
            };
            (Some(fill), egui::Color32::WHITE)
        } else if hovered || pressed {
            let fill = if pressed {
                theme::mix(t.sunken, t.ink_strong, 0.12)
            } else {
                t.sunken
            };
            (Some(fill), t.ink_strong)
        } else {
            (None, t.ink)
        };

        let painter = ui.painter();
        if let Some(fill) = bg {
            painter.rect_filled(rect, CornerRadius::ZERO, fill);
        }
        paint_icon(painter, rect.center(), icon, 13.0, fg);
    }

    resp
}
