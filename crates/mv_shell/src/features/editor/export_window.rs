//! Separate native OS window for exporting the active project to JSON.
//!
//! Uses `egui::Context::show_viewport_immediate` so Export runs in its own OS
//! window (frameless, sharing [`window_chrome_bar`] with the Editor). While
//! open, [`crate::features::editor::shell_app::ShellApp::is_modal_dialog_open`]
//! returns `true`, disabling the main Editor window and blocking global shortcuts.

use std::path::PathBuf;

use egui::{
    vec2, Align, Button, CornerRadius, Frame, Key, Layout, Margin, Modifiers, RichText,
    ScrollArea, Stroke, Ui, ViewportBuilder, ViewportId,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, form_text_edit, Tokens, FORM_CONTROL_H};
use mv_canvas::widgets::collapsible_group;
use mv_canvas::widgets::form::{split_row_widths, RowSlot};
use mv_io::{export_project_json, JsonExportOptions};

use super::inspector_panel::{table_row, ROW_GAP, ROW_H};
use super::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::window_chrome::{window_chrome_bar, WindowChromeSpec};

/// Persistent UI state for the separate JSON Export window.
#[derive(Debug, Clone)]
pub struct ExportWindowState {
    pub open: bool,
    pub output_dir: String,
    pub file_name: String,
    pub options: JsonExportOptions,
    /// Last export result: `Ok(summary)` or `Err(message)`.
    pub status: Option<Result<String, String>>,
    /// Tracks whether the viewport should auto-focus once after opening.
    pub focus_on_open: bool,
}

impl Default for ExportWindowState {
    fn default() -> Self {
        Self {
            open: false,
            output_dir: String::new(),
            file_name: "project.json".to_string(),
            options: JsonExportOptions::default(),
            status: None,
            focus_on_open: false,
        }
    }
}

impl ExportWindowState {
    /// Seeds defaults from the active project and opens the Export window.
    pub fn open_for_project(&mut self, project_name: &str, project_path: Option<&std::path::Path>) {
        self.open = true;
        self.focus_on_open = true;
        self.status = None;
        if self.output_dir.trim().is_empty() {
            if let Some(dir) = project_path.and_then(|p| p.parent()) {
                self.output_dir = dir.display().to_string();
            }
        }
        let slug: String = project_name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        let slug = slug.trim_matches('_');
        self.file_name = if slug.is_empty() {
            "project.json".to_string()
        } else {
            format!("{slug}.json")
        };
    }

    /// Resolves the normalized `.json` output path if directory and filename are non-empty.
    pub fn resolved_output_path(&self) -> Option<PathBuf> {
        let dir = self.output_dir.trim();
        let raw_name = self.file_name.trim();
        if dir.is_empty() || raw_name.is_empty() {
            return None;
        }
        let fname = if raw_name.to_ascii_lowercase().ends_with(".json") {
            raw_name.to_string()
        } else {
            format!("{raw_name}.json")
        };
        Some(PathBuf::from(dir).join(fname))
    }
}

/// Renders the separate native Export OS window if `app.export_window.open` is `true`.
pub fn render_export_window(app: &mut ShellApp, ctx: &egui::Context) {
    if !app.export_window.open {
        return;
    }

    let viewport_id = ViewportId::from_hash_of("mapveil_export_window");
    const EXPORT_W: f32 = 620.0;
    const EXPORT_H: f32 = 500.0;
    let centered_pos = ctx.input(|i| {
        let vp = i.viewport();
        if let Some(outer) = vp.outer_rect.or(vp.inner_rect) {
            Some(egui::pos2(
                (outer.center().x - EXPORT_W * 0.5).max(0.0),
                (outer.center().y - EXPORT_H * 0.5).max(0.0),
            ))
        } else {
            vp.monitor_size.map(|mon| {
                egui::pos2(
                    ((mon.x - EXPORT_W) * 0.5).max(0.0),
                    ((mon.y - EXPORT_H) * 0.5).max(0.0),
                )
            })
        }
    });
    let mut builder = ViewportBuilder::default()
        .with_title("Export JSON — Mapveil Level Design")
        .with_decorations(false)
        .with_inner_size([EXPORT_W, EXPORT_H])
        .with_min_inner_size([480.0, 400.0])
        .with_resizable(true)
        .with_always_on_top()
        .with_icon(crate::shared::branding::app_icon());
    if let Some(pos) = centered_pos {
        builder = builder.with_position(pos);
    }

    let mut close_requested = false;
    let mut browse_folder = false;
    let mut run_export = false;

    ctx.show_viewport_immediate(viewport_id, builder, |ui, _class| {
        if ui.input(|i| i.viewport().close_requested())
            || ui
                .ctx()
                .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            close_requested = true;
        }

        if app.export_window.focus_on_open {
            app.export_window.focus_on_open = false;
            if let Some(pos) = centered_pos {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        let t = Tokens::get(ui.ctx());
        theme::apply_form_style(ui, &t);

        let full_rect = ui.ctx().content_rect();
        // Outer window outline so frameless viewport reads crisply against any OS theme.
        Frame::new()
            .fill(t.bg)
            .stroke(t.outline())
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::ZERO)
            .show(ui, |ui| {
                ui.set_min_size(full_rect.size());
                ui.set_max_size(full_rect.size());

                // 1. Shared Editor-styled window chrome header
                let chrome = window_chrome_bar(
                    ui,
                    &t,
                    &WindowChromeSpec {
                        id_salt: "export_window_title_drag",
                        title: "Export JSON",
                        show_icon: true,
                        show_minimize: true,
                        show_maximize: true,
                    },
                );
                if chrome.close_clicked {
                    close_requested = true;
                }
                if chrome.minimize_clicked {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                if chrome.maximize_clicked {
                    let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }

                // 2. Scrollable advanced export configuration body
                let footer_h = FORM_CONTROL_H + 26.0;
                let body_h = (ui.available_height() - footer_h).max(120.0);

                Frame::new()
                    .fill(t.bg)
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        let inner_w = ui.available_width().max(200.0);
                        ScrollArea::vertical()
                            .id_salt("export_window_scroll")
                            .max_height(body_h - 24.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(inner_w);
                                ui.spacing_mut().item_spacing.y = 8.0;

                                // Summary stats strip
                                render_stats_card(ui, &t, &app.project);

                                // Group 1: Output Destination
                                collapsible_group(
                                    ui,
                                    &t,
                                    egui::Id::new("export_grp_dest"),
                                    "OUTPUT",
                                    1,
                                    Some(t.accent),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.y = ROW_GAP;
                                        table_row(ui, &t, "FOLDER", |ui| {
                                            let w = ui.available_width().max(80.0);
                                            let ws = split_row_widths(
                                                w,
                                                6.0,
                                                &[RowSlot::Flex(1.0), RowSlot::Fixed(84.0)],
                                            );
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.add_sized(
                                                    [ws[0], ROW_H],
                                                    form_text_edit(
                                                        &mut app.export_window.output_dir,
                                                    )
                                                    .hint_text("Select output folder…"),
                                                );
                                                if ui
                                                    .add_sized(
                                                        [ws[1], ROW_H],
                                                        Button::new(
                                                            RichText::new("Browse…")
                                                                .color(t.ink_strong),
                                                        )
                                                        .fill(t.sunken)
                                                        .stroke(t.hairline())
                                                        .corner_radius(CornerRadius::ZERO),
                                                    )
                                                    .clicked()
                                                {
                                                    browse_folder = true;
                                                }
                                            });
                                        });
                                        table_row(ui, &t, "FILE NAME", |ui| {
                                            let w = ui.available_width().max(80.0);
                                            ui.add_sized(
                                                [w, ROW_H],
                                                form_text_edit(&mut app.export_window.file_name)
                                                    .hint_text("project.json"),
                                            );
                                        });
                                        let preview = app
                                            .export_window
                                            .resolved_output_path()
                                            .map(|p| p.display().to_string())
                                            .unwrap_or_else(|| {
                                                "Choose a folder and file name…".to_string()
                                            });
                                        table_row(ui, &t, "DESTINATION", |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(preview)
                                                        .size(10.5)
                                                        .color(t.muted),
                                                )
                                                .truncate(),
                                            );
                                        });
                                    },
                                );

                                // Group 2: JSON Format & Scope Filters
                                collapsible_group(
                                    ui,
                                    &t,
                                    egui::Id::new("export_grp_options"),
                                    "JSON OPTIONS",
                                    1,
                                    Some(t.accent),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.y = ROW_GAP;
                                        table_row(ui, &t, "FORMAT", |ui| {
                                            styled_checkbox(
                                                ui,
                                                &t,
                                                &mut app.export_window.options.pretty,
                                                "Pretty print (indented JSON)",
                                            );
                                        });
                                        table_row(ui, &t, "WORLDS", |ui| {
                                            styled_checkbox(
                                                ui,
                                                &t,
                                                &mut app.export_window.options.include_worlds,
                                                "Include worlds & levels",
                                            );
                                        });
                                        table_row(ui, &t, "DEFINITIONS", |ui| {
                                            styled_checkbox(
                                                ui,
                                                &t,
                                                &mut app.export_window.options.include_defs,
                                                "Include layers, entities, enums & tilesets",
                                            );
                                        });
                                        table_row(ui, &t, "PARALLAX", |ui| {
                                            styled_checkbox(
                                                ui,
                                                &t,
                                                &mut app.export_window.options.include_parallax,
                                                "Include parallax layers & items",
                                            );
                                        });
                                        table_row(ui, &t, "EDITOR META", |ui| {
                                            styled_checkbox(
                                                ui,
                                                &t,
                                                &mut app.export_window.options.include_editor_meta,
                                                "Include UI tags, colors & notes",
                                            );
                                        });
                                    },
                                );

                                // Export status banner
                                if let Some(ref res) = app.export_window.status {
                                    let (color, icon, msg) = match res {
                                        Ok(m) => (t.accent, Icon::Check, m.as_str()),
                                        Err(m) => (t.bad, Icon::Warning, m.as_str()),
                                    };
                                    Frame::new()
                                        .fill(t.panel)
                                        .stroke(Stroke::new(1.0, color))
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.label(icon.rich(ui.ctx(), 14.0, color));
                                                ui.label(
                                                    RichText::new(msg).size(11.0).color(color),
                                                );
                                            });
                                        });
                                }
                            });
                    });

                // 3. Pinned bottom footer bar
                let can_export = app.export_window.resolved_output_path().is_some();
                Frame::new()
                    .fill(t.panel)
                    .stroke(t.hairline())
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    [92.0, FORM_CONTROL_H],
                                    Button::new(RichText::new("Close").color(t.ink))
                                        .fill(t.sunken)
                                        .stroke(t.hairline())
                                        .corner_radius(CornerRadius::ZERO),
                                )
                                .clicked()
                            {
                                close_requested = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let export_btn = ui.add_enabled(
                                    can_export,
                                    Button::new(
                                        RichText::new("Export JSON").strong().color(
                                            if can_export { t.invert_fg } else { t.muted },
                                        ),
                                    )
                                    .fill(if can_export { t.accent } else { t.sunken })
                                    .stroke(if can_export {
                                        Stroke::NONE
                                    } else {
                                        t.hairline()
                                    })
                                    .corner_radius(CornerRadius::ZERO)
                                    .min_size(vec2(128.0, FORM_CONTROL_H)),
                                );
                                if export_btn.clicked() {
                                    run_export = true;
                                }
                            });
                        });
                    });
            });
    });

    if browse_folder {
        app.request_pick_export_folder();
    }
    if run_export {
        if let Some(dest) = app.export_window.resolved_output_path() {
            match export_project_json(&app.project, &dest, &app.export_window.options) {
                Ok(bytes) => {
                    let kb = (bytes as f64) / 1024.0;
                    app.export_window.status = Some(Ok(format!(
                        "Exported {:.1} KB to {}",
                        kb,
                        dest.display()
                    )));
                    app.status_message = format!("Exported JSON to {}", dest.display());
                }
                Err(err) => {
                    app.export_window.status = Some(Err(format!("Export failed: {err}")));
                }
            }
        }
    }
    if close_requested {
        app.export_window.open = false;
    }
}

fn render_stats_card(ui: &mut Ui, t: &Tokens, project: &mv_core::project::Project) {
    let worlds = project.worlds.len();
    let levels: usize = project.worlds.iter().map(|w| w.levels.len()).sum();
    let layers = project.defs.layers.len();
    let entities = project.defs.entities.len();
    let enums = project.defs.enums.len();
    let tilesets = project.defs.tilesets.len();

    Frame::new()
        .fill(t.panel)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 4.0);
                for (label, count) in [
                    ("WORLDS", worlds),
                    ("LEVELS", levels),
                    ("LAYERS", layers),
                    ("ENTITIES", entities),
                    ("ENUMS", enums),
                    ("TILESETS", tilesets),
                ] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(label).size(9.5).color(t.faint));
                        ui.label(
                            RichText::new(count.to_string())
                                .size(11.0)
                                .strong()
                                .color(t.ink_strong),
                        );
                    });
                }
            });
        });
}
