//! Full-window startup project launcher chrome.

use std::path::PathBuf;

use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};

use super::launcher_create::{render_create_project_view, CreateProjectForm};
use crate::features::editor::app_mode::AppMode;
use crate::features::editor::shell_app::ShellApp;
use crate::features::project::recent::visible_recent_projects;
use crate::shared::branding;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::row_menu::{row_menu, RowMenuItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecentRowAction {
    Rename,
    Remove,
}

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
    /// Project path currently in inline-rename mode inside Recent Projects.
    pub renaming_project_path: Option<String>,
    /// Text buffer for the active inline project rename.
    pub rename_buffer: String,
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
        self.renaming_project_path = None;
        self.rename_buffer.clear();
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
    let mut remove_path: Option<String> = None;
    let mut start_rename: Option<(String, String)> = None;
    let mut commit_rename: Option<(String, String)> = None;
    let mut cancel_rename = false;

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

            if let Some(release) = app.updater.release_info().cloned() {
                ui.add_space(10.0);
                Frame::new()
                    .fill(t.panel)
                    .stroke(egui::Stroke::new(1.0, t.accent))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width((col_w - 22.0).max(180.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Update available: {}",
                                    release.revision_label()
                                ))
                                .size(11.5)
                                .strong()
                                .color(t.accent_ink),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("View Update")
                                                .size(11.0)
                                                .strong()
                                                .color(t.invert_fg),
                                        )
                                        .fill(t.accent)
                                        .stroke(egui::Stroke::NONE)
                                        .corner_radius(CornerRadius::ZERO)
                                        .min_size(vec2(92.0, 24.0)),
                                    )
                                    .clicked()
                                {
                                    app.updater.dialog_open = true;
                                }
                            });
                        });
                    });
            }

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
                let menu_items = vec![
                    RowMenuItem::new(RecentRowAction::Rename, "Rename").with_icon(Icon::Pencil),
                    RowMenuItem::danger(RecentRowAction::Remove, "Remove from list")
                        .with_icon(Icon::Delete),
                ];
                egui::ScrollArea::vertical()
                    .id_salt("launcher_recent_projects_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let item_w = (col_w - 28.0).max(180.0);
                        for (name, path) in &recent_owned {
                            let is_renaming = app.launcher.renaming_project_path.as_deref()
                                == Some(path.as_str());
                            let mut row_clicked = false;
                            let mut menu_action: Option<RecentRowAction> = None;

                            let frame_resp = Frame::new()
                                .fill(t.panel)
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(item_w);
                                    if is_renaming {
                                        ui.horizontal(|ui| {
                                            let edit_w = (item_w - 64.0).max(120.0);
                                            let resp = ui.add_sized(
                                                [edit_w, 24.0],
                                                theme::form_text_edit(
                                                    &mut app.launcher.rename_buffer,
                                                ),
                                            );
                                            if resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                commit_rename = Some((
                                                    path.clone(),
                                                    app.launcher.rename_buffer.clone(),
                                                ));
                                            }
                                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                cancel_rename = true;
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Check,
                                                24.0,
                                                IconButtonStyle::bordered(),
                                            )
                                            .on_hover_text("Save name")
                                            .clicked()
                                            {
                                                commit_rename = Some((
                                                    path.clone(),
                                                    app.launcher.rename_buffer.clone(),
                                                ));
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Close,
                                                24.0,
                                                IconButtonStyle::ghost(),
                                            )
                                            .on_hover_text("Cancel")
                                            .clicked()
                                            {
                                                cancel_rename = true;
                                            }
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            let text_w = (item_w - 36.0).max(100.0);
                                            let (text_rect, text_resp) = ui.allocate_exact_size(
                                                vec2(text_w, 24.0),
                                                Sense::click(),
                                            );
                                            let text_resp = text_resp
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            ui.scope_builder(
                                                egui::UiBuilder::new().max_rect(text_rect),
                                                |ui| {
                                                    ui.horizontal_centered(|ui| {
                                                        ui.label(
                                                            RichText::new(name)
                                                                .size(13.0)
                                                                .strong()
                                                                .color(t.ink_strong),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(path)
                                                                    .size(11.0)
                                                                    .color(t.muted),
                                                            )
                                                            .truncate(),
                                                        );
                                                    });
                                                },
                                            );
                                            if can_switch && text_resp.clicked() {
                                                row_clicked = true;
                                            }
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    menu_action = row_menu(
                                                        ui,
                                                        egui::Id::new("launcher_recent_menu")
                                                            .with(path),
                                                        Some(&text_resp),
                                                        &menu_items,
                                                    );
                                                },
                                            );
                                        });
                                    }
                                })
                                .response;

                            if let Some(action) = menu_action {
                                match action {
                                    RecentRowAction::Rename => {
                                        start_rename = Some((path.clone(), name.clone()));
                                    }
                                    RecentRowAction::Remove => {
                                        remove_path = Some(path.clone());
                                    }
                                }
                            } else if row_clicked && frame_resp.rect.is_positive() {
                                open_path = Some(PathBuf::from(path));
                            }
                            ui.add_space(4.0);
                        }
                    });
            }
        });

    if let Some((path, new_name)) = commit_rename {
        match app.rename_recent_project(&path, &new_name) {
            Ok(_) => {
                app.launcher.error = None;
                app.launcher.renaming_project_path = None;
                app.launcher.rename_buffer.clear();
            }
            Err(err) => {
                app.launcher.error = Some(format!("Failed to rename project: {err}"));
            }
        }
    } else if cancel_rename {
        app.launcher.renaming_project_path = None;
        app.launcher.rename_buffer.clear();
    } else if let Some((path, current_name)) = start_rename {
        app.launcher.renaming_project_path = Some(path);
        app.launcher.rename_buffer = current_name;
    } else if let Some(path) = remove_path {
        app.remove_recent_project(&path);
        if app.launcher.renaming_project_path.as_deref() == Some(path.as_str()) {
            app.launcher.renaming_project_path = None;
            app.launcher.rename_buffer.clear();
        }
    } else if go_settings {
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
