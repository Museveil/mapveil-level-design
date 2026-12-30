//! Optional blocking modal dialog for GitHub Releases auto-updates
//! (Golden Rule #12 / `docs/WORKSPACE_STANDARDS.md` §8).
//!
//! While open, both the Editor and the Launcher behind it are disabled and
//! global shortcuts are blocked. Only this dialog remains interactive.

use egui::{vec2, Align, Align2, CornerRadius, Frame, Id, Layout, Margin, Order, RichText, Stroke};
use mv_canvas::theme::{self, Tokens};
use mv_io::updater::format_asset_size;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::window_chrome::dialog_header_bar;
use crate::shared::updater::{UpdateState, APP_VERSION};

/// Returns `true` when the optional Update modal dialog is open.
pub fn is_update_dialog_open(app: &ShellApp) -> bool {
    app.updater.dialog_open
}

/// Renders the sharp-cornered blocking Update modal above the disabled Editor/Launcher UI.
pub fn render_update_dialog(app: &mut ShellApp, ctx: &egui::Context) {
    if !is_update_dialog_open(app) {
        return;
    }

    // Register with ShellApp's modal blocking guard (Golden Rule #12).
    let frame_nr = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(Id::new("mv_floating_modal_frame"), frame_nr);
    });

    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();

    // Full-screen blocking backdrop capturing all pointer input.
    egui::Area::new(Id::new("mv_update_backdrop"))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(r, CornerRadius::ZERO, t.bg.gamma_multiply(0.65));
        });

    let mut action_close = false;
    let mut action_check = false;
    let mut action_download = false;
    let mut action_restart = false;
    let mut open_url: Option<String> = None;

    let is_busy = app.updater.is_busy();
    let header_title = match &app.updater.state {
        UpdateState::Available { .. }
        | UpdateState::Downloading { .. }
        | UpdateState::ReadyToRestart { .. }
        | UpdateState::DownloadedManual { .. } => "UPDATE AVAILABLE",
        _ => "CHECK FOR UPDATES",
    };

    egui::Area::new(Id::new("mv_update_dialog"))
        .order(Order::Foreground)
        .fade_in(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let dialog_w = 540.0_f32.min((screen.width() - 32.0).max(320.0));
            let inner_w = dialog_w - 32.0;

            Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(&t))
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_width(dialog_w);
                    ui.set_max_width(dialog_w);

                    dialog_header_bar(ui, &t, header_title);

                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.spacing_mut().item_spacing.y = 10.0;

                            // Version / revision summary box
                            match app.updater.release_info().cloned() {
                                Some(release) => {
                                    Frame::new()
                                        .fill(t.canvas)
                                        .stroke(t.hairline())
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(inner_w - 20.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new("REVISION")
                                                        .size(9.5)
                                                        .strong()
                                                        .color(t.faint),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "v{APP_VERSION}  ->  {}",
                                                        release.revision_label()
                                                    ))
                                                    .size(12.0)
                                                    .strong()
                                                    .color(t.accent_ink),
                                                );
                                            });
                                            if let UpdateState::Available {
                                                asset: Some(asset),
                                                ..
                                            }
                                            | UpdateState::Downloading { asset, .. } =
                                                &app.updater.state
                                            {
                                                ui.add_space(2.0);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Package: {} ({})",
                                                        asset.name,
                                                        format_asset_size(asset.size)
                                                    ))
                                                    .size(11.0)
                                                    .color(t.muted),
                                                );
                                            }
                                        });

                                    // Scrollable patch notes section
                                    ui.label(
                                        RichText::new("PATCH NOTES / WHAT'S NEW")
                                            .size(10.0)
                                            .strong()
                                            .color(t.muted),
                                    );
                                    let notes_h = (screen.height() * 0.34).clamp(120.0, 260.0);
                                    Frame::new()
                                        .fill(t.bg)
                                        .stroke(t.hairline())
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(inner_w - 20.0);
                                            egui::ScrollArea::vertical()
                                                .id_salt("mv_update_patch_notes_scroll")
                                                .max_height(notes_h)
                                                .auto_shrink([false, true])
                                                .show(ui, |ui| {
                                                    ui.set_width(inner_w - 30.0);
                                                    for line in release.display_notes().lines() {
                                                        render_patch_note_line(ui, &t, line);
                                                    }
                                                });
                                        });
                                }
                                None => {
                                    ui.label(
                                        RichText::new(format!("Current version: v{APP_VERSION}"))
                                            .size(12.0)
                                            .strong()
                                            .color(t.ink_strong),
                                    );
                                    let status = if app.updater.status_line.is_empty() {
                                        "Click Check for Updates to query GitHub Releases."
                                    } else {
                                        app.updater.status_line.as_str()
                                    };
                                    ui.add(
                                        egui::Label::new(RichText::new(status).size(11.5).color(
                                            if matches!(app.updater.state, UpdateState::Error(_)) {
                                                t.bad
                                            } else {
                                                t.muted
                                            },
                                        ))
                                        .wrap(),
                                    );
                                }
                            }

                            if matches!(app.updater.state, UpdateState::Downloading { .. }) {
                                ui.label(
                                    RichText::new(&app.updater.status_line)
                                        .size(11.5)
                                        .color(t.accent_ink),
                                );
                            } else if matches!(
                                app.updater.state,
                                UpdateState::ReadyToRestart { .. }
                                    | UpdateState::DownloadedManual { .. }
                            ) {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&app.updater.status_line)
                                            .size(11.5)
                                            .color(t.good),
                                    )
                                    .wrap(),
                                );
                            }

                            ui.separator();

                            // Footer action buttons (always optional)
                            ui.horizontal(|ui| {
                                if !is_busy
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Check Again")
                                                    .size(11.5)
                                                    .color(t.ink),
                                            )
                                            .fill(t.sunken)
                                            .stroke(t.hairline())
                                            .corner_radius(CornerRadius::ZERO)
                                            .min_size(vec2(104.0, 28.0)),
                                        )
                                        .clicked()
                                {
                                    action_check = true;
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;

                                    match &app.updater.state {
                                        UpdateState::Available { asset: Some(_), .. } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Update Now")
                                                            .size(11.5)
                                                            .strong()
                                                            .color(t.invert_fg),
                                                    )
                                                    .fill(t.accent)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(116.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_download = true;
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Later")
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(84.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_close = true;
                                            }
                                        }
                                        UpdateState::Available {
                                            release,
                                            asset: None,
                                        } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Open Release Page")
                                                            .size(11.5)
                                                            .strong()
                                                            .color(t.invert_fg),
                                                    )
                                                    .fill(t.accent)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(138.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                open_url = Some(release.html_url.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Later")
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(84.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_close = true;
                                            }
                                        }
                                        UpdateState::ReadyToRestart { .. } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Restart & Apply")
                                                            .size(11.5)
                                                            .strong()
                                                            .color(t.invert_fg),
                                                    )
                                                    .fill(t.accent)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(132.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_restart = true;
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Later")
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(84.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_close = true;
                                            }
                                        }
                                        UpdateState::DownloadedManual { release, .. } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Open Release Page")
                                                            .size(11.5)
                                                            .strong()
                                                            .color(t.invert_fg),
                                                    )
                                                    .fill(t.accent)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(138.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                open_url = Some(release.html_url.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Close")
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(84.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_close = true;
                                            }
                                        }
                                        _ => {
                                            if ui
                                                .add_enabled(
                                                    !is_busy,
                                                    egui::Button::new(
                                                        RichText::new("Close")
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(84.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_close = true;
                                            }
                                        }
                                    }
                                });
                            });
                        });
                });
        });

    if let Some(url) = open_url {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    if action_check {
        app.updater.start_check(false);
    } else if action_download {
        app.updater.start_download();
    } else if action_restart {
        match app.updater.apply_and_restart() {
            Ok(true) => {
                app.allow_close_with_unsaved = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(false) => {}
            Err(err) => {
                app.updater.status_line = err.clone();
                app.updater.state = UpdateState::Error(err);
            }
        }
    } else if action_close || (!is_busy && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        app.updater.dismiss_dialog();
    }
}

fn render_patch_note_line(ui: &mut egui::Ui, t: &Tokens, raw_line: &str) {
    let trimmed = raw_line.trim_end();
    if trimmed.is_empty() {
        ui.add_space(4.0);
        return;
    }
    if let Some(heading) = trimmed
        .strip_prefix("### ")
        .or_else(|| trimmed.strip_prefix("## "))
        .or_else(|| trimmed.strip_prefix("# "))
    {
        ui.add(
            egui::Label::new(
                RichText::new(heading)
                    .size(11.5)
                    .strong()
                    .color(t.ink_strong),
            )
            .wrap(),
        );
    } else if let Some(bullet) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        ui.horizontal_top(|ui| {
            ui.label(RichText::new("•").size(11.0).color(t.accent_ink));
            ui.add(egui::Label::new(RichText::new(bullet).size(11.0).color(t.ink)).wrap());
        });
    } else {
        ui.add(egui::Label::new(RichText::new(trimmed).size(11.0).color(t.ink)).wrap());
    }
}
