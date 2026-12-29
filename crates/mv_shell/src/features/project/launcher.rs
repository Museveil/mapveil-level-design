//! Full-window startup project launcher chrome.

use std::path::PathBuf;

use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Ui,
};
use mv_canvas::theme::{self, Tokens};

use super::launcher_create::{render_create_project_view, CreateProjectForm};
use crate::features::editor::app_mode::AppMode;
use crate::features::editor::shell_app::ShellApp;
use crate::features::project::recent::visible_recent_projects;
use crate::shared::branding;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};

/// Active screen inside the Launcher window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LauncherView {
    /// Banner, quick actions, and recent projects list.
    #[default]
    Home,
    /// Full-height Create Project view with vertical sidebar banner.
    CreateProject,
}

/// UI state for the startup project launcher window.
#[derive(Debug, Clone, Default)]
pub struct LauncherState {
    pub visible: bool,
    /// Active view (`Home` vs focused `CreateProject`).
    pub view: LauncherView,
    /// Form state for the dedicated Create Project screen.
    pub create_form: CreateProjectForm,
    /// `true` when hosted in the standalone Launcher window (`LauncherWindowApp`).
    /// Prevents editor project-loading/workspace state from running inside the launcher.
    pub standalone: bool,
    /// Explicit hand-off request emitted by the standalone launcher to spawn the Editor process.
    pub pending_editor_launch: Option<Option<PathBuf>>,
    pub new_project_name: String,
    pub discard_unsaved: bool,
    pub error: Option<String>,
    pub opened_settings_from_launcher: bool,
}

impl LauncherState {
    /// Opens the launcher and resets transient confirmation/error state.
    pub fn open(&mut self) {
        self.visible = true;
        self.view = LauncherView::Home;
        self.pending_editor_launch = None;
        self.discard_unsaved = false;
        self.error = None;
        self.opened_settings_from_launcher = false;
    }

    /// Closes the launcher and clears transient confirmation/error state.
    pub fn close(&mut self) {
        self.visible = false;
        self.discard_unsaved = false;
        self.error = None;
    }

    /// Returns true when switching/replacing the current project is allowed.
    pub fn can_switch_project(&self, is_dirty: bool) -> bool {
        !is_dirty || self.discard_unsaved
    }
}

/// Computes normalized UV coordinates (`0..1`) that cover-crop `image_size` into `target`.
pub fn cover_uv(image_size: egui::Vec2, target: Rect) -> Rect {
    if image_size.x <= 0.0 || image_size.y <= 0.0 || target.width() <= 0.0 || target.height() <= 0.0
    {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let img_aspect = image_size.x / image_size.y;
    let target_aspect = target.width() / target.height();
    if target_aspect > img_aspect {
        let uv_h = (img_aspect / target_aspect).clamp(0.0, 1.0);
        let y0 = (1.0 - uv_h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + uv_h))
    } else {
        let uv_w = (target_aspect / img_aspect).clamp(0.0, 1.0);
        let x0 = (1.0 - uv_w) * 0.5;
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + uv_w, 1.0))
    }
}

/// Renders the full-window launcher: either the Home view (banner + recent projects)
/// or the focused Create Project view (vertical sidebar banner + form only).
pub fn render_launcher(app: &mut ShellApp, ui: &mut Ui) {
    if app.launcher.view == LauncherView::CreateProject {
        render_create_project_view(app, ui);
        return;
    }

    let t = Tokens::get(ui.ctx());
    theme::apply_form_style(ui, &t);

    // 1. Full-bleed banner with zero margin/padding, preserving full banner width/aspect.
    let avail_w = ui.available_width().max(320.0);
    let banner_tex = branding::launcher_banner_texture(ui.ctx());
    let banner_h = match &banner_tex {
        Some(texture) => {
            let sz = texture.size_vec2();
            if sz.x > 0.0 && sz.y > 0.0 {
                (avail_w * (sz.y / sz.x)).clamp(150.0, 320.0).round()
            } else {
                (ui.available_height() * 0.32).clamp(150.0, 300.0)
            }
        }
        None => (ui.available_height() * 0.32).clamp(150.0, 300.0),
    };
    let (banner_rect, _) = ui.allocate_exact_size(vec2(avail_w, banner_h), Sense::hover());
    match banner_tex {
        Some(texture) => {
            ui.painter().image(
                texture.id(),
                banner_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            ui.painter()
                .rect_filled(banner_rect, CornerRadius::ZERO, t.panel);
        }
    }

    // 2. Centered padded column below the banner with matching left/right/bottom margin.
    let col_w = (ui.available_width() - 48.0).clamp(240.0, 860.0);
    let side_pad = ((ui.available_width() - col_w) * 0.5).max(24.0);
    let can_switch = app.launcher.can_switch_project(app.is_dirty);

    let mut open_path: Option<PathBuf> = None;
    let mut open_dialog = false;
    let mut create_new = false;
    let mut go_settings = false;

    let pad_i8 = side_pad.round().clamp(16.0, 127.0) as i8;
    Frame::new()
        .inner_margin(Margin {
            left: pad_i8,
            right: pad_i8,
            top: 24,
            bottom: pad_i8,
        })
        .show(ui, |ui| {
            ui.set_width(col_w);

            let recent_owned: Vec<(String, String)> =
                visible_recent_projects(&app.preferences.general.recent_projects)
                    .into_iter()
                    .map(|e| (e.name.clone(), e.path.clone()))
                    .collect();

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Mapveil Level Design")
                        .font(egui::FontId::new(22.0, theme::brand_for(ui.ctx())))
                        .color(t.ink_strong),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_sized(
                            [84.0, theme::FORM_CONTROL_H],
                            egui::Button::new(RichText::new("Settings").color(t.ink)),
                        )
                        .clicked()
                    {
                        go_settings = true;
                    }
                    ui.add_space(4.0);
                    let social_style = IconButtonStyle::ghost();
                    if icon_button(
                        ui,
                        mv_canvas::icons::Icon::GitHub,
                        theme::FORM_CONTROL_H,
                        social_style,
                    )
                    .on_hover_text("GitHub")
                    .clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(branding::GITHUB_URL));
                    }
                    if icon_button(
                        ui,
                        mv_canvas::icons::Icon::Discord,
                        theme::FORM_CONTROL_H,
                        social_style,
                    )
                    .on_hover_text("Discord")
                    .clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(branding::DISCORD_URL));
                    }
                    ui.add_space(4.0);
                    if let Some((_, first_path)) = recent_owned.first() {
                        if ui
                            .add_enabled(
                                can_switch,
                                egui::Button::new(
                                    RichText::new("Continue").strong().color(t.invert_fg),
                                )
                                .fill(t.accent)
                                .stroke(egui::Stroke::NONE)
                                .min_size(vec2(96.0, theme::FORM_CONTROL_H)),
                            )
                            .clicked()
                        {
                            open_path = Some(PathBuf::from(first_path));
                        }
                    } else if app.project_path.is_some()
                        && ui
                            .add_sized(
                                [96.0, theme::FORM_CONTROL_H],
                                egui::Button::new(RichText::new("Continue").color(t.ink)),
                            )
                            .clicked()
                    {
                        app.launcher.close();
                    }
                });
            });

            if app.is_dirty {
                ui.add_space(8.0);
                ui.checkbox(&mut app.launcher.discard_unsaved, "Discard unsaved changes");
            }

            if let Some(err) = &app.launcher.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).size(12.0).color(t.bad));
            }

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        can_switch,
                        egui::Button::new(
                            RichText::new("Create project…").strong().color(t.invert_fg),
                        )
                        .fill(t.accent)
                        .stroke(egui::Stroke::NONE)
                        .min_size(vec2(126.0, theme::FORM_CONTROL_H)),
                    )
                    .clicked()
                {
                    create_new = true;
                }
                if ui
                    .add_enabled(
                        can_switch,
                        egui::Button::new(RichText::new("Open project…").color(t.ink))
                            .min_size(vec2(116.0, theme::FORM_CONTROL_H)),
                    )
                    .clicked()
                {
                    open_dialog = true;
                }
                let sample_path = PathBuf::from("examples/sample_project/project.mvproj");
                if sample_path.is_file()
                    && ui
                        .add_enabled(
                            can_switch,
                            egui::Button::new(RichText::new("Sample project").color(t.muted))
                                .min_size(vec2(116.0, theme::FORM_CONTROL_H)),
                        )
                        .clicked()
                {
                    open_path = Some(sample_path);
                }
            });

            ui.add_space(20.0);
            ui.label(
                RichText::new("RECENT PROJECTS")
                    .size(11.0)
                    .strong()
                    .color(t.muted),
            );
            ui.add_space(6.0);

            if recent_owned.is_empty() {
                ui.label(
                    RichText::new("No recent projects yet.")
                        .size(12.0)
                        .color(t.muted),
                );
            } else {
                let scroll_h = ui.available_height().max(80.0);
                egui::ScrollArea::vertical()
                    .id_salt("launcher_recent_projects_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let item_w = (col_w - 28.0).max(180.0);
                        for (name, path) in &recent_owned {
                            let resp = Frame::new()
                                .fill(t.panel)
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(item_w);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(name)
                                                .size(13.0)
                                                .strong()
                                                .color(t.ink_strong),
                                        );
                                        ui.label(RichText::new(path).size(11.0).color(t.muted));
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if can_switch && resp.clicked() {
                                open_path = Some(PathBuf::from(path));
                            }
                            ui.add_space(4.0);
                        }
                    });
            }
        });

    if go_settings {
        app.launcher.close();
        app.launcher.opened_settings_from_launcher = true;
        app.active_mode = AppMode::Settings;
    } else if create_new {
        let latest = app
            .preferences
            .general
            .recent_projects
            .first()
            .map(|r| r.path.as_str());
        app.launcher.create_form.seed_location_from(latest);
        if !app.launcher.new_project_name.trim().is_empty()
            && app.launcher.create_form.name.trim().is_empty()
        {
            app.launcher.create_form.name = app.launcher.new_project_name.trim().to_string();
        }
        app.launcher.view = LauncherView::CreateProject;
    } else if open_dialog {
        app.request_open_project_dialog();
    } else if let Some(path) = open_path {
        if app.launcher.standalone {
            // Standalone launcher never loads the project or editor workspace in-process;
            // hand off the path directly to the Editor subprocess.
            app.launcher.pending_editor_launch = Some(Some(path));
        } else if let Err(err) = app.open_recent_project(&path) {
            app.launcher.error = Some(format!("Failed to open {}: {err}", path.display()));
        }
    }
}
