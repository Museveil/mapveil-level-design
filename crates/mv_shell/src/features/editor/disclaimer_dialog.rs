//! Sharp-rectangle startup disclaimer modal (Golden Rule #12 / WORKSPACE_STANDARDS §8).
//!
//! Shown when entering the Editor workspace while `preferences.general.show_disclaimer_on_startup`
//! is enabled and the dialog has not yet been dismissed for this session.

use egui::{vec2, Align2, CornerRadius, Frame, Id, Margin, Order, RichText, Stroke};
use mv_canvas::theme::{self, Tokens};

use crate::features::editor::i18n::keys as ek;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::window_chrome::dialog_header_bar;

/// Returns `true` while the startup disclaimer dialog should block editor input.
pub fn is_disclaimer_open(app: &ShellApp) -> bool {
    !app.launcher.visible
        && app.preferences.general.show_disclaimer_on_startup
        && !app.disclaimer_dismissed_this_session
}

/// Renders the sharp-cornered startup disclaimer dialog above the disabled editor UI.
pub fn render_disclaimer_dialog(app: &mut ShellApp, ctx: &egui::Context) {
    if !is_disclaimer_open(app) {
        return;
    }
    crate::features::editor::i18n::register();
    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();

    // Theme-aware blocking backdrop
    egui::Area::new(Id::new("mv_disclaimer_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(r, CornerRadius::ZERO, t.bg.gamma_multiply(0.65));
        });

    let mut dont_show_again = false;
    let mut dismissed = false;

    egui::Area::new(Id::new("mv_disclaimer_dialog"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let dialog_w = 500.0_f32.min((screen.width() - 32.0).max(300.0));
            Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(&t))
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_width(dialog_w);
                    ui.set_max_width(dialog_w);

                    // Shared full-width Editor header without window buttons
                    dialog_header_bar(ui, &t, tr(ek::DISCLAIMER_TITLE));

                    // Body
                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_width(dialog_w - 32.0);
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr(ek::DISCLAIMER_INTRO))
                                        .size(12.0)
                                        .color(t.ink_strong),
                                )
                                .wrap(),
                            );
                            for item_key in [
                                ek::DISCLAIMER_ITEM_AI_DEV,
                                ek::DISCLAIMER_ITEM_BUGS,
                                ek::DISCLAIMER_ITEM_AI_ASSETS,
                                ek::DISCLAIMER_ITEM_DOCS,
                            ] {
                                ui.horizontal_top(|ui| {
                                    ui.label(RichText::new("•").color(t.accent_ink).strong());
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr(item_key)).size(11.5).color(t.ink),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(2.0);

                            let mut hide = !app.preferences.general.show_disclaimer_on_startup;
                            if styled_checkbox(ui, &t, &mut hide, tr(ek::DISCLAIMER_DONT_SHOW))
                                .changed()
                            {
                                dont_show_again = hide;
                                app.preferences.general.show_disclaimer_on_startup = !hide;
                                app.save_preferences();
                            }

                            ui.add_space(6.0);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(tr(ek::DISCLAIMER_ACCEPT))
                                                    .size(12.0)
                                                    .strong()
                                                    .color(t.bg),
                                            )
                                            .fill(t.accent)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::ZERO)
                                            .min_size(vec2(120.0, 30.0)),
                                        )
                                        .clicked()
                                    {
                                        dismissed = true;
                                    }
                                },
                            );
                        });
                });
        });

    if dismissed || dont_show_again && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.disclaimer_dismissed_this_session = true;
    } else if ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)) {
        app.disclaimer_dismissed_this_session = true;
    }
}
