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

        self.updater
            .maybe_check_on_startup(self.preferences.system.check_updates_on_startup);
        if self.updater.poll() || self.updater.is_busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
        }
        if self.updater.take_pending_close() {
            self.allow_close_with_unsaved = false;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let frame_nr = ui.ctx().cumulative_frame_nr();
        let floating_modal_open = ui.ctx().data(|d| {
            d.get_temp::<u64>(egui::Id::new("mv_floating_modal_frame"))
                .is_some_and(|f| f + 1 >= frame_nr)
        });
        let modal_open = self.is_modal_dialog_open() || floating_modal_open;
        self.session.modal_open = modal_open;

        let tokens = theme::Tokens::get(ui.ctx());
        let in_launcher_settings = self.active_mode
            == crate::features::editor::app_mode::AppMode::Settings
            && self.launcher.opened_settings_from_launcher;

        ui.add_enabled_ui(!modal_open, |ui| {
            Panel::top("launcher_title_bar")
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    let mut back_to_launcher = false;
                    let mut social_rect = egui::Rect::NOTHING;
                    let bar_resp = ui
                        .allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), theme::TOP_BAR_H),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add_space(10.0);
                                if in_launcher_settings {
                                    // Rule #11: icon-led ghost header button (icon font + UI font).
                                    let mut job = egui::text::LayoutJob::default();
                                    job.append(
                                        mv_canvas::icons::Icon::ChevronLeft.glyph(),
                                        0.0,
                                        egui::TextFormat {
                                            font_id: egui::FontId::new(
                                                13.0,
                                                mv_canvas::icons::family(ui.ctx()),
                                            ),
                                            color: tokens.ink,
                                            ..Default::default()
                                        },
                                    );
                                    job.append(
                                        "  Back to Launcher",
                                        0.0,
                                        egui::TextFormat {
                                            font_id: egui::FontId::new(
                                                11.5,
                                                egui::FontFamily::Proportional,
                                            ),
                                            color: tokens.ink,
                                            ..Default::default()
                                        },
                                    );
                                    let back_h = theme::TOP_BAR_H - 6.0;
                                    let back_resp = ui
                                        .add(
                                            egui::Button::new(job)
                                                .fill(egui::Color32::TRANSPARENT)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(egui::CornerRadius::same(2))
                                                .min_size(egui::vec2(0.0, back_h)),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Back to Launcher");
                                    if back_resp.clicked() {
                                        back_to_launcher = true;
                                    }
                                    ui.add_space(6.0);
                                } else {
                                    // App icon matching the Editor top menu bar wordmark (Launcher only).
                                    if let Some(texture) =
                                        crate::shared::branding::icon_texture(ui.ctx())
                                    {
                                        ui.add(
                                            egui::Image::new(&texture)
                                                .fit_to_exact_size(egui::vec2(22.0, 22.0))
                                                .corner_radius(6.0),
                                        );
                                    } else {
                                        let (mark, _) = ui.allocate_exact_size(
                                            egui::vec2(7.0, 7.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            mark,
                                            egui::CornerRadius::ZERO,
                                            tokens.accent,
                                        );
                                    }
                                    ui.add_space(6.0);
                                }
                                ui.label(
                                    egui::RichText::new("Mapveil Level Design")
                                        .font(egui::FontId::new(15.0, theme::brand_for(ui.ctx())))
                                        .color(tokens.ink_strong),
                                );
                                ui.add_space(8.0);
                                social_rect =
                                    crate::shared::branding::render_header_social_icons(ui, 14.0);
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
                                            ui.ctx()
                                                .send_viewport_cmd(egui::ViewportCommand::Close);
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
                    // Exclude both left-side controls (wordmark + social icons) and
                    // right-side window buttons so drag never steals clicks.
                    let mut drag_rect = bar_resp.rect;
                    drag_rect.max.x =
                        (drag_rect.max.x - theme::TOP_BAR_H * 2.0 - 2.0).max(drag_rect.min.x);
                    if social_rect != egui::Rect::NOTHING {
                        drag_rect.min.x = (social_rect.max.x + 6.0).min(drag_rect.max.x);
                    } else if in_launcher_settings {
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
        });

        crate::features::editor::update_dialog::render_update_dialog(self, ui.ctx());
    }
}
