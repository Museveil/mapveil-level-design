//! Focused full-height Create Project view for the standalone Launcher.
//!
//! Displays the vertical branding sidebar banner (`splash-illustration.png`)
//! locked to the launcher's full height on the left, and a clean project
//! configuration form on the right (Name, Location, automatic subfolder, Grid Size).

use std::path::{Path, PathBuf};

use egui::{
    vec2, Align, Button, Color32, CornerRadius, DragValue, Frame, Key, Layout, Margin, Modifiers,
    RichText, ScrollArea, Sense, Stroke, Ui,
};
use glam::UVec2;
use mv_canvas::theme::{self, form_text_edit, Tokens, FORM_CONTROL_H};
use mv_canvas::widgets::form::{form_drag_value, split_row_widths, RowSlot};

use super::launcher::{cover_uv, LauncherView};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::branding;
use crate::shared::ui::checkbox::styled_checkbox;

/// State of the advanced Create Project form inside [`super::launcher::LauncherState`].
#[derive(Debug, Clone)]
pub struct CreateProjectForm {
    pub name: String,
    pub location: String,
    /// When `true`, automatically creates `<location>/<folder_slug>/project.mvproj`.
    pub create_subfolder: bool,
    pub grid_size: UVec2,
    pub error: Option<String>,
}

impl Default for CreateProjectForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            location: String::new(),
            create_subfolder: true,
            grid_size: UVec2::splat(16),
            error: None,
        }
    }
}

impl CreateProjectForm {
    /// Resets transient errors and seeds `location` from the latest recent project if empty.
    pub fn seed_location_from(&mut self, recent_path: Option<&str>) {
        self.error = None;
        if !self.location.trim().is_empty() {
            return;
        }
        if let Some(raw) = recent_path {
            let p = Path::new(raw);
            // Recent entries look like `<projects_dir>/<project_name>/project.mvproj`.
            let candidate = p.parent().and_then(Path::parent).or_else(|| p.parent());
            if let Some(dir) = candidate {
                self.location = dir.display().to_string();
            }
        }
    }

    /// Computes a safe folder name derived from `raw`.
    pub fn sanitize_folder_name(raw: &str) -> String {
        let trimmed = raw.trim();
        let cleaned: String = trimmed
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric()
                    || c == '-'
                    || c == '_'
                    || c == ' '
                    || c == '('
                    || c == ')'
                {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        cleaned.trim().to_string()
    }

    /// Computes a safe folder name derived from `name`.
    pub fn folder_name(&self) -> String {
        Self::sanitize_folder_name(&self.name)
    }

    /// Resolves the target `project.mvproj` path (or `None` if name/location is incomplete).
    pub fn resolved_project_path(&self) -> Option<PathBuf> {
        let base = self.location.trim();
        let name = self.name.trim();
        if base.is_empty() || name.is_empty() {
            return None;
        }
        let mut dir = PathBuf::from(base);
        if self.create_subfolder {
            let slug = self.folder_name();
            if slug.is_empty() {
                return None;
            }
            dir = dir.join(slug);
        }
        Some(dir.join("project.mvproj"))
    }

    /// Resolves a unique `(project_name, project_mvproj_path)` in the target location.
    ///
    /// If a project with the same name already exists in the **same location**
    /// (either on disk or in `existing_recent`), automatically appends ` (1)`,
    /// ` (2)`, etc. Identical names in different locations keep their original name.
    pub fn resolve_unique_name_and_path(
        &self,
        existing_recent: &[mv_io::RecentProject],
    ) -> Option<(String, PathBuf)> {
        let base = self.location.trim();
        let raw_name = self.name.trim();
        if base.is_empty() || raw_name.is_empty() {
            return None;
        }
        let base_dir = PathBuf::from(base);
        let dir_key = base_dir
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase();

        let name_taken = |candidate: &str| -> bool {
            let recent_clash = existing_recent.iter().any(|e| {
                mv_io::project_parent_key(Path::new(&e.path)) == dir_key
                    && e.name.trim().eq_ignore_ascii_case(candidate)
            });
            if recent_clash {
                return true;
            }
            if self.create_subfolder {
                let slug = Self::sanitize_folder_name(candidate);
                if slug.is_empty() {
                    return true;
                }
                base_dir.join(slug).exists()
            } else {
                false
            }
        };

        let final_name = if !name_taken(raw_name) {
            raw_name.to_string()
        } else {
            let mut n: u64 = 1;
            loop {
                let candidate = format!("{raw_name} ({n})");
                if !name_taken(&candidate) {
                    break candidate;
                }
                n += 1;
            }
        };

        let target_dir = if self.create_subfolder {
            let slug = Self::sanitize_folder_name(&final_name);
            if slug.is_empty() {
                return None;
            }
            base_dir.join(slug)
        } else {
            base_dir
        };
        Some((final_name, target_dir.join("project.mvproj")))
    }
}

/// Renders the full-height Create Project view (vertical sidebar banner + form).
pub fn render_create_project_view(app: &mut ShellApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    theme::apply_form_style(ui, &t);

    if ui
        .ctx()
        .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        app.launcher.create_form.error = None;
        app.launcher.view = LauncherView::Home;
        return;
    }

    let total_rect = ui.available_rect_before_wrap();
    let total_h = total_rect.height().max(240.0);
    let total_w = total_rect.width().max(320.0);

    let sidebar_tex = branding::launcher_sidebar_banner_texture(ui.ctx());
    let sidebar_w = match &sidebar_tex {
        Some(tex) => {
            let sz = tex.size_vec2();
            if sz.x > 0.0 && sz.y > 0.0 {
                (total_h * (sz.x / sz.y)).clamp(150.0, 280.0).round()
            } else {
                196.0
            }
        }
        None => 196.0,
    };

    let mut go_back = false;
    let mut browse_folder = false;
    let mut submit_create = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

        // 1. Left vertical sidebar banner matched strictly to the launcher height.
        let (banner_rect, _) = ui.allocate_exact_size(vec2(sidebar_w, total_h), Sense::hover());
        match &sidebar_tex {
            Some(tex) => {
                let uv = cover_uv(tex.size_vec2(), banner_rect);
                ui.painter()
                    .image(tex.id(), banner_rect, uv, Color32::WHITE);
            }
            None => {
                ui.painter()
                    .rect_filled(banner_rect, CornerRadius::ZERO, t.panel);
            }
        }
        ui.painter().line_segment(
            [banner_rect.right_top(), banner_rect.right_bottom()],
            Stroke::new(1.0, t.line),
        );

        // 2. Right form column
        let form_w = (total_w - sidebar_w).max(220.0);
        let (form_rect, _) = ui.allocate_exact_size(vec2(form_w, total_h), Sense::hover());
        let mut form_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(form_rect)
                .layout(Layout::top_down(Align::Min)),
        );

        Frame::new()
            .fill(t.bg)
            .inner_margin(Margin::symmetric(28, 22))
            .show(&mut form_ui, |ui| {
                let inner_w = (form_w - 56.0).max(160.0);
                let inner_h = (total_h - 44.0).max(160.0);
                ui.set_width(inner_w);
                ui.set_height(inner_h);

                // Header
                ui.label(
                    RichText::new("Create New Project")
                        .font(egui::FontId::new(22.0, theme::brand_for(ui.ctx())))
                        .color(t.ink_strong),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Choose a name, folder location, and default grid size for your project.",
                    )
                    .size(11.5)
                    .color(t.muted),
                );
                ui.add_space(16.0);

                // Scrollable body leaving room for footer actions
                let footer_h = FORM_CONTROL_H + 16.0;
                let body_h = (ui.available_height() - footer_h).max(80.0);
                ScrollArea::vertical()
                    .id_salt("launcher_create_project_scroll")
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        // Project Name
                        field_label(ui, &t, "PROJECT NAME");
                        if ui
                            .add_sized(
                                [ui.available_width(), FORM_CONTROL_H],
                                form_text_edit(&mut app.launcher.create_form.name)
                                    .hint_text("My Awesome Game"),
                            )
                            .changed()
                        {
                            app.launcher.create_form.error = None;
                        }
                        ui.add_space(12.0);

                        // Location + Browse
                        field_label(ui, &t, "LOCATION");
                        let avail_loc = ui.available_width();
                        let ws = split_row_widths(
                            avail_loc,
                            8.0,
                            &[RowSlot::Flex(1.0), RowSlot::Fixed(92.0)],
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui
                                .add_sized(
                                    [ws[0], FORM_CONTROL_H],
                                    form_text_edit(&mut app.launcher.create_form.location)
                                        .hint_text("D:\\Projects"),
                                )
                                .changed()
                            {
                                app.launcher.create_form.error = None;
                            }
                            if ui
                                .add_sized(
                                    [ws[1], FORM_CONTROL_H],
                                    Button::new(RichText::new("Browse…").color(t.ink_strong))
                                        .fill(t.sunken)
                                        .stroke(t.hairline())
                                        .corner_radius(CornerRadius::ZERO),
                                )
                                .clicked()
                            {
                                browse_folder = true;
                            }
                        });
                        ui.add_space(6.0);
                        styled_checkbox(
                            ui,
                            &t,
                            &mut app.launcher.create_form.create_subfolder,
                            "Automatically create project folder",
                        );

                        // Live Destination Preview
                        ui.add_space(8.0);
                        let preview_text = app
                            .launcher
                            .create_form
                            .resolve_unique_name_and_path(&app.preferences.general.recent_projects)
                            .map(|(_, p)| p.display().to_string())
                            .unwrap_or_else(|| "Enter a project name and location…".to_string());
                        Frame::new()
                            .fill(t.panel)
                            .stroke(t.hairline())
                            .corner_radius(CornerRadius::ZERO)
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("DESTINATION")
                                        .size(9.5)
                                        .strong()
                                        .color(t.faint),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(preview_text).size(11.0).color(t.muted),
                                    )
                                    .truncate(),
                                );
                            });

                        ui.add_space(14.0);
                        // Default Grid Size
                        field_label(ui, &t, "DEFAULT GRID SIZE");
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            for sz in [8_u32, 16, 24, 32] {
                                let active = app.launcher.create_form.grid_size == UVec2::splat(sz);
                                let (fill, fg, stroke) = if active {
                                    (t.accent, t.bg, Stroke::new(1.0, t.accent))
                                } else {
                                    (t.sunken, t.ink, t.hairline())
                                };
                                let btn = Button::new(
                                    RichText::new(format!("{sz}×{sz}")).strong().color(fg),
                                )
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::ZERO)
                                .min_size(vec2(56.0, 28.0));
                                if ui.add(btn).clicked() {
                                    app.launcher.create_form.grid_size = UVec2::splat(sz);
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let gws = split_row_widths(
                            ui.available_width().min(280.0),
                            8.0,
                            &[RowSlot::Flex(1.0), RowSlot::Flex(1.0)],
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let mut gx = app.launcher.create_form.grid_size.x.max(4);
                            let mut gy = app.launcher.create_form.grid_size.y.max(4);
                            if form_drag_value(ui, gws[0], &mut gx, |dv: DragValue<'_>| {
                                dv.range(4..=512).prefix("W: ").suffix(" px")
                            })
                            .changed()
                            {
                                app.launcher.create_form.grid_size.x = gx;
                            }
                            if form_drag_value(ui, gws[1], &mut gy, |dv: DragValue<'_>| {
                                dv.range(4..=512).prefix("H: ").suffix(" px")
                            })
                            .changed()
                            {
                                app.launcher.create_form.grid_size.y = gy;
                            }
                        });

                        if let Some(err) = &app.launcher.create_form.error {
                            ui.add_space(12.0);
                            Frame::new()
                                .fill(t.panel)
                                .stroke(Stroke::new(1.0, t.bad))
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(err).size(11.5).color(t.bad));
                                });
                        }
                    });

                // Footer actions pinned to bottom
                ui.add_space(10.0);
                let can_create = app.launcher.create_form.resolved_project_path().is_some();
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [96.0, FORM_CONTROL_H],
                            Button::new(RichText::new("Back").color(t.ink))
                                .fill(t.sunken)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO),
                        )
                        .clicked()
                    {
                        go_back = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let create_btn = ui.add_enabled(
                            can_create,
                            Button::new(
                                RichText::new("Create Project")
                                    .strong()
                                    .color(if can_create { t.invert_fg } else { t.muted }),
                            )
                            .fill(if can_create { t.accent } else { t.sunken })
                            .stroke(if can_create {
                                Stroke::NONE
                            } else {
                                t.hairline()
                            })
                            .corner_radius(CornerRadius::ZERO)
                            .min_size(vec2(136.0, FORM_CONTROL_H)),
                        );
                        if create_btn.clicked() {
                            submit_create = true;
                        }
                    });
                });
            });
    });

    if go_back {
        app.launcher.create_form.error = None;
        app.launcher.view = LauncherView::Home;
    } else if browse_folder {
        app.request_pick_project_folder();
    } else if submit_create {
        if let Err(err) = app.create_project_from_form() {
            app.launcher.create_form.error = Some(format!("Failed to create project: {err}"));
        }
    }
}

fn field_label(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.label(RichText::new(text).size(10.5).strong().color(t.muted));
    ui.add_space(4.0);
}
