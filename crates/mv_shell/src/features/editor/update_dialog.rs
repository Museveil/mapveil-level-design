//! Optional blocking modal dialog for GitHub Releases auto-updates
//! (Golden Rule #12 / `docs/WORKSPACE_STANDARDS.md` §8).
//!
//! While open, both the Editor and the Launcher behind it are disabled and
//! global shortcuts are blocked. Only this dialog remains interactive.

use egui::{
    vec2, Align, Align2, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Order,
    RichText, Stroke,
};
use mv_canvas::theme::{self, Tokens};
use mv_io::updater::format_asset_size;

use crate::features::editor::i18n::keys as ek;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;
use crate::shared::ui::window_chrome::dialog_header_bar_with_right;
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

    crate::features::editor::i18n::register();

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
    let mut action_install = false;
    let mut action_restart = false;
    let mut open_url: Option<String> = None;

    let is_busy = app.updater.is_busy();
    let header_title = match &app.updater.state {
        UpdateState::Available { .. }
        | UpdateState::Downloading { .. }
        | UpdateState::ReadyToInstall { .. }
        | UpdateState::Installing { .. }
        | UpdateState::ReadyToRestart { .. }
        | UpdateState::DownloadedManual { .. } => tr(ek::UPDATE_TITLE_AVAILABLE),
        _ => tr(ek::UPDATE_TITLE_CHECK),
    };
    let header_revision = app
        .updater
        .release_info()
        .map(|r| format!("v{APP_VERSION}  →  {}", r.revision_label()));

    egui::Area::new(Id::new("mv_update_dialog"))
        .order(Order::Foreground)
        .fade_in(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let dialog_w = 620.0_f32.min((screen.width() - 32.0).max(340.0));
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

                    // Revision sits right inside the header bar alongside UPDATE AVAILABLE.
                    dialog_header_bar_with_right(ui, &t, header_title, |ui| {
                        if let Some(ref rev) = header_revision {
                            ui.label(
                                RichText::new(rev)
                                    .font(FontId::new(11.0, theme::mono_bold_for(ui.ctx())))
                                    .color(t.accent_ink),
                            );
                        }
                    });

                    Frame::new()
                        .inner_margin(Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.spacing_mut().item_spacing.y = 10.0;

                            // Main content: tall, roomy scrollable patch notes box.
                            match app.updater.release_info().cloned() {
                                Some(release) => {
                                    ui.label(
                                        RichText::new(tr(ek::UPDATE_PATCH_NOTES))
                                            .size(10.0)
                                            .strong()
                                            .color(t.muted),
                                    );
                                    let notes_h = (screen.height() * 0.50).clamp(240.0, 460.0);
                                    Frame::new()
                                        .fill(t.bg)
                                        .stroke(t.hairline())
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            ui.set_width(inner_w - 24.0);
                                            egui::ScrollArea::vertical()
                                                .id_salt("mv_update_patch_notes_scroll")
                                                .max_height(notes_h)
                                                .min_scrolled_height(notes_h)
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    ui.set_width(inner_w - 34.0);
                                                    ui.spacing_mut().item_spacing.y = 4.0;
                                                    for line in release.display_notes().lines() {
                                                        render_patch_note_line(
                                                            ui,
                                                            &t,
                                                            line,
                                                            &mut open_url,
                                                        );
                                                    }
                                                });
                                        });

                                    // Detected system package format & asset info
                                    let fmt = app.updater.current_format();
                                    let pkg_info = match &app.updater.state {
                                        UpdateState::Available {
                                            asset: Some(asset), ..
                                        }
                                        | UpdateState::Downloading { asset, .. } => format!(
                                            "Format: {}  ·  Package: {} ({})",
                                            fmt.label(),
                                            asset.name,
                                            format_asset_size(asset.size)
                                        ),
                                        UpdateState::Available { asset: None, .. } => format!(
                                            "Format: {}  ·  {}",
                                            fmt.label(),
                                            tr(ek::UPDATE_NO_MATCHING_PKG)
                                        ),
                                        UpdateState::ReadyToInstall { file_path, .. }
                                        | UpdateState::Installing { file_path, .. }
                                        | UpdateState::DownloadedManual { file_path, .. } => {
                                            let name = file_path
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or("package");
                                            format!("Format: {}  ·  File: {name}", fmt.label())
                                        }
                                        _ => format!("Format: {}", fmt.label()),
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(pkg_info).size(11.0).color(t.muted),
                                        )
                                        .wrap(),
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} v{APP_VERSION}",
                                            tr(ek::UPDATE_CURRENT_VERSION)
                                        ))
                                        .size(12.0)
                                        .strong()
                                        .color(t.ink_strong),
                                    );
                                    let status = if app.updater.status_line.is_empty() {
                                        tr(ek::UPDATE_IDLE_HINT)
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

                            if matches!(
                                app.updater.state,
                                UpdateState::Downloading { .. } | UpdateState::Installing { .. }
                            ) {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&app.updater.status_line)
                                            .size(11.5)
                                            .color(t.accent_ink),
                                    )
                                    .wrap(),
                                );
                            } else if matches!(
                                app.updater.state,
                                UpdateState::ReadyToInstall { .. }
                                    | UpdateState::ReadyToRestart { .. }
                                    | UpdateState::DownloadedManual { .. }
                            ) {
                                let status_color = if app
                                    .updater
                                    .status_line
                                    .starts_with("Auto-install failed:")
                                {
                                    t.bad
                                } else {
                                    t.good
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&app.updater.status_line)
                                            .size(11.5)
                                            .color(status_color),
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
                                                RichText::new(tr(ek::UPDATE_CHECK_AGAIN))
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
                                        UpdateState::Available {
                                            asset: Some(_),
                                            format,
                                            ..
                                        } => {
                                            let dl_label = if format.short_ext().is_empty() {
                                                tr(ek::UPDATE_BUTTON).to_string()
                                            } else {
                                                format!(
                                                    "{} ({})",
                                                    tr(ek::UPDATE_BUTTON),
                                                    format.short_ext()
                                                )
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(dl_label)
                                                            .size(11.5)
                                                            .strong()
                                                            .color(t.invert_fg),
                                                    )
                                                    .fill(t.accent)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(148.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                action_download = true;
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(tr(ek::UPDATE_LATER))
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
                                            ..
                                        } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(tr(ek::UPDATE_OPEN_RELEASE))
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
                                                        RichText::new(tr(ek::UPDATE_LATER))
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
                                        UpdateState::ReadyToInstall {
                                            release, format, ..
                                        } => {
                                            let install_label = if format.short_ext().is_empty() {
                                                tr(ek::UPDATE_BUTTON).to_string()
                                            } else {
                                                format!(
                                                    "{} ({})",
                                                    tr(ek::UPDATE_BUTTON),
                                                    format.short_ext()
                                                )
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(install_label)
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
                                                action_install = true;
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(tr(ek::UPDATE_OPEN_RELEASE))
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(128.0, 28.0)),
                                                )
                                                .clicked()
                                            {
                                                open_url = Some(release.html_url.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(tr(ek::UPDATE_LATER))
                                                            .size(11.5)
                                                            .color(t.ink),
                                                    )
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .min_size(vec2(72.0, 28.0)),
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
                                                        RichText::new(tr(ek::UPDATE_RESTART_APPLY))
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
                                                        RichText::new(tr(ek::UPDATE_LATER))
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
                                                        RichText::new(tr(ek::UPDATE_OPEN_RELEASE))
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
                                                        RichText::new(tr(ek::UPDATE_CLOSE))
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
                                                        RichText::new(tr(ek::UPDATE_CLOSE))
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
    } else if action_install {
        match app.updater.start_package_install() {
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

enum InlineSpan<'a> {
    Text(&'a str),
    Bold(&'a str),
    Code(&'a str),
    Link { label: &'a str, url: &'a str },
}

fn parse_inline_markdown(input: &str) -> Vec<InlineSpan<'_>> {
    let mut out = Vec::new();
    let mut rest = input;
    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        let next_md_link = rest.find('[');
        let next_http = rest.find("https://").or_else(|| rest.find("http://"));

        let next = [
            next_bold.map(|i| (i, 0u8)),
            next_code.map(|i| (i, 1u8)),
            next_md_link.map(|i| (i, 2u8)),
            next_http.map(|i| (i, 3u8)),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|(i, _)| *i);

        let Some((idx, kind)) = next else {
            out.push(InlineSpan::Text(rest));
            break;
        };

        if idx > 0 {
            out.push(InlineSpan::Text(&rest[..idx]));
            rest = &rest[idx..];
        }

        match kind {
            0 => {
                if let Some(end) = rest[2..].find("**") {
                    out.push(InlineSpan::Bold(&rest[2..2 + end]));
                    rest = &rest[2 + end + 2..];
                } else {
                    out.push(InlineSpan::Text("**"));
                    rest = &rest[2..];
                }
            }
            1 => {
                if let Some(end) = rest[1..].find('`') {
                    out.push(InlineSpan::Code(&rest[1..1 + end]));
                    rest = &rest[1 + end + 1..];
                } else {
                    out.push(InlineSpan::Text("`"));
                    rest = &rest[1..];
                }
            }
            2 => {
                if let Some(close_bracket) = rest[1..].find("](") {
                    let label_end = 1 + close_bracket;
                    let url_start = label_end + 2;
                    if let Some(close_paren) = rest[url_start..].find(')') {
                        let url_end = url_start + close_paren;
                        let url = &rest[url_start..url_end];
                        if url.starts_with("https://") || url.starts_with("http://") {
                            out.push(InlineSpan::Link {
                                label: &rest[1..label_end],
                                url,
                            });
                            rest = &rest[url_end + 1..];
                            continue;
                        }
                    }
                }
                out.push(InlineSpan::Text("["));
                rest = &rest[1..];
            }
            _ => {
                let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                let raw_url = &rest[..end];
                let trimmed_url = raw_url.trim_end_matches(['.', ',', ')', ';']);
                out.push(InlineSpan::Link {
                    label: trimmed_url,
                    url: trimmed_url,
                });
                rest = &rest[trimmed_url.len()..];
            }
        }
    }
    out
}

fn render_inline_spans(
    ui: &mut egui::Ui,
    t: &Tokens,
    text: &str,
    size: f32,
    open_url: &mut Option<String>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for span in parse_inline_markdown(text) {
            match span {
                InlineSpan::Text(s) => {
                    ui.label(RichText::new(s).size(size).color(t.ink));
                }
                InlineSpan::Bold(s) => {
                    ui.label(RichText::new(s).size(size).strong().color(t.ink_strong));
                }
                InlineSpan::Code(s) => {
                    ui.label(
                        RichText::new(s)
                            .font(FontId::new(
                                (size - 0.5).max(9.5),
                                theme::mono_for(ui.ctx()),
                            ))
                            .color(t.accent_ink),
                    );
                }
                InlineSpan::Link { label, url } => {
                    let resp = ui
                        .add(
                            egui::Label::new(
                                RichText::new(label)
                                    .size(size)
                                    .color(t.accent_ink)
                                    .underline(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if resp.clicked() {
                        *open_url = Some(url.to_string());
                    }
                }
            }
        }
    });
}

fn render_patch_note_line(
    ui: &mut egui::Ui,
    t: &Tokens,
    raw_line: &str,
    open_url: &mut Option<String>,
) {
    let trimmed = raw_line.trim_end();
    if trimmed.is_empty() {
        ui.add_space(6.0);
        return;
    }
    if let Some(heading) = trimmed
        .strip_prefix("### ")
        .or_else(|| trimmed.strip_prefix("## "))
        .or_else(|| trimmed.strip_prefix("# "))
    {
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(heading)
                    .size(12.0)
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
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("•").size(11.5).color(t.accent_ink));
            render_inline_spans(ui, t, bullet, 11.5, open_url);
        });
    } else {
        render_inline_spans(ui, t, trimmed, 11.5, open_url);
    }
}
