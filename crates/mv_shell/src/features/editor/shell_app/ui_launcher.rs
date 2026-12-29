//! Standalone Project Launcher window chrome and body renderer.

use egui::{CentralPanel, Panel, Ui};
use mv_canvas::theme;

use super::ShellApp;

impl ShellApp {
    /// Renders the standalone Launcher window UI (minimal launcher-only title bar,
    /// zero editor FILE menu / workspace rail / status bar).
    pub fn ui_standalone_launcher(&mut self, ui: &mut Ui) {
        self.poll_file_dialogs();
        if !self.pending_file_dialogs.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }

        let tokens = theme::Tokens::get(ui.ctx());
        let in_launcher_settings = self.active_mode
            == crate::features::editor::app_mode::AppMode::Settings
            && self.launcher.opened_settings_from_launcher;

        Panel::top("launcher_title_bar")
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                let mut back_to_launcher = false;
                let bar_resp = ui
                    .allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), theme::TOP_BAR_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add_space(10.0);
                            if in_launcher_settings {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("Back to Launcher")
                                                .size(11.0)
                                                .color(tokens.ink_strong),
                                        )
                                        .fill(tokens.sunken)
                                        .stroke(tokens.hairline())
                                        .corner_radius(egui::CornerRadius::ZERO),
                                    )
                                    .clicked()
                                {
                                    back_to_launcher = true;
                                }
                                ui.add_space(8.0);
                            }
                            ui.label(
                                egui::RichText::new("Mapveil Level Design")
                                    .font(egui::FontId::new(15.0, theme::brand_for(ui.ctx())))
                                    .color(tokens.ink_strong),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    if crate::shared::ui::window_chrome::window_control_button(
                                        ui,
                                        &tokens,
                                        mv_canvas::icons::Icon::Close,
                                        "Close",
                                        true,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    if crate::shared::ui::window_chrome::window_control_button(
                                        ui,
                                        &tokens,
                                        mv_canvas::icons::Icon::Remove,
                                        "Minimize",
                                        false,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().send_viewport_cmd(
                                            egui::ViewportCommand::Minimized(true),
                                        );
                                    }
                                },
                            );
                        },
                    )
                    .response;
                // Exclude the right-hand Minimize/Close buttons (and optional Back button)
                // so the drag area never steals clicks from title bar controls.
                let mut drag_rect = bar_resp.rect;
                drag_rect.max.x =
                    (drag_rect.max.x - theme::TOP_BAR_H * 2.0 - 2.0).max(drag_rect.min.x);
                if in_launcher_settings {
                    drag_rect.min.x = (drag_rect.min.x + 150.0).min(drag_rect.max.x);
                }
                if drag_rect.width() > 4.0 {
                    let drag = ui.interact(
                        drag_rect,
                        egui::Id::new("launcher_title_drag"),
                        egui::Sense::drag(),
                    );
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                }
                if back_to_launcher {
                    self.launcher.open();
                    self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                }
            });

        if in_launcher_settings {
            crate::features::settings::view::render_settings_view(self, ui);
        } else {
            CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::project::launcher::render_launcher(self, ui);
                });
        }
    }
}
