//! General settings tab.

use egui::{ComboBox, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{button, meta_row, ButtonKind, ComboUiExt};
use mv_io::WorkspaceStartupMode;

use super::state::SettingsViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

pub fn render_general_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    super::i18n::register();
    use super::i18n::keys as sk;
    use crate::shared::i18n::tr;
    let mut changed = false;
    let mut collapsed = false;
    SectionContainer::new(tr(sk::GEN_SECTION_STARTUP)).show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            ui.horizontal(|ui| {
                card_label(ui, tr(sk::GEN_STARTUP_MODE), t);
                let current = app.preferences.general.default_workspace;
                ComboBox::from_id_salt("settings_startup_workspace")
                    .selected_text(current.label())
                    .show_ui(ui, |ui| {
                        for mode in WorkspaceStartupMode::ALL {
                            if ui.combo_item(current == mode, mode.label()).clicked() {
                                app.preferences.general.default_workspace = mode;
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(6.0);

            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.show_launcher_on_startup,
                tr(sk::GEN_SHOW_LAUNCHER),
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.show_disclaimer_on_startup,
                tr(sk::GEN_SHOW_DISCLAIMER),
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.enable_editor_workspace,
                tr(sk::GEN_ENABLE_EDITOR),
            )
            .changed()
            {
                changed = true;
                if !app.preferences.general.enable_editor_workspace
                    && app.active_mode == crate::features::editor::app_mode::AppMode::Editor
                {
                    app.active_mode = crate::features::editor::app_mode::AppMode::Enums;
                }
            }
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, tr(sk::GEN_LANGUAGE), t);
                let current_lang = app.preferences.general.language.clone();
                let lang_label = match current_lang.as_str() {
                    "id-ID" => "Bahasa Indonesia (id-ID)",
                    _ => "English (en-US)",
                };
                ComboBox::from_id_salt("settings_language")
                    .selected_text(lang_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .combo_item(current_lang == "en-US", "English (en-US)")
                            .clicked()
                        {
                            app.preferences.general.language = "en-US".to_string();
                            mv_ui_api::i18n::set_language("en-US");
                            changed = true;
                        }
                        if ui
                            .combo_item(current_lang == "id-ID", "Bahasa Indonesia (id-ID)")
                            .clicked()
                        {
                            app.preferences.general.language = "id-ID".to_string();
                            mv_ui_api::i18n::set_language("id-ID");
                            changed = true;
                        }
                    });
            });
            ui.add_space(6.0);

            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.auto_open_last_project,
                tr(sk::GEN_AUTO_OPEN_LAST),
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.confirm_before_exit_unsaved,
                tr(sk::GEN_CONFIRM_DISCARD),
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(tr(sk::GEN_ZOOM_THRESHOLD)).color(t.ink))
                        .truncate(),
                );
                ui.add_space(8.0);
                let mut pct = app
                    .preferences
                    .general
                    .world_zoom_out_threshold_pct
                    .clamp(10, 80);
                ui.spacing_mut().slider_width = 140.0;
                if crate::shared::ui::slider::themed_slider(
                    ui,
                    egui::Slider::new(&mut pct, 10..=80).show_value(false),
                )
                .changed()
                {
                    app.preferences.general.world_zoom_out_threshold_pct = pct;
                    changed = true;
                }
                if ui
                    .add_sized(
                        [52.0, 22.0],
                        egui::DragValue::new(&mut pct).range(10..=80).suffix("%"),
                    )
                    .changed()
                {
                    app.preferences.general.world_zoom_out_threshold_pct = pct;
                    changed = true;
                }
            });

            if let Some(last) = app.preferences.general.last_project_path.clone() {
                ui.add_space(8.0);
                meta_row(ui, tr(sk::GEN_LAST_PROJECT), &last);
                ui.add_space(4.0);
                if button(ui, tr(sk::GEN_CLEAR_RECENT_PATH), ButtonKind::Ghost, true).clicked() {
                    app.preferences.general.last_project_path = None;
                    state.notice = Some("Cleared recent project path.".to_string());
                    changed = true;
                }
            }
            ui.add_space(4.0);
            let has_recent = !app.preferences.general.recent_projects.is_empty();
            if button(
                ui,
                tr(sk::GEN_CLEAR_RECENT_PROJECTS),
                ButtonKind::Ghost,
                has_recent,
            )
            .clicked()
            {
                app.clear_recent_projects();
            }
        },
    );

    if changed {
        app.apply_preferences(ui.ctx());
        app.save_preferences();
    }
}
