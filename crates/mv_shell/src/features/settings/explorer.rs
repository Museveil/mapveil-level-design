//! Asset Explorer settings tab.

use egui::{ComboBox, Slider, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::ComboUiExt;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

pub fn render_explorer_section(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    let mut changed = false;
    let mut layout_collapsed = false;
    let mut behavior_collapsed = false;

    SectionContainer::new("DEFAULT VIEW & LAYOUT").show(
        ui,
        t,
        &mut layout_collapsed,
        |_| {},
        |ui| {
            ui.horizontal(|ui| {
                card_label(ui, "Default View", t);
                let mode = &mut app.preferences.asset_explorer.default_view;
                ComboBox::from_id_salt("settings_explorer_default_view")
                    .selected_text(mode.label())
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for val in mv_io::ExplorerViewPreference::ALL {
                            if ui.combo_value(mode, val, val.label()).changed() {
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Content Mode", t);
                let mode = &mut app.preferences.asset_explorer.default_content_mode;
                ComboBox::from_id_salt("settings_explorer_default_content_mode")
                    .selected_text(mode.label())
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for val in mv_io::ExplorerContentModePreference::ALL {
                            if ui.combo_value(mode, val, val.label()).changed() {
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Tree Indent", t);
                if crate::shared::ui::slider::themed_slider(
                    ui,
                    Slider::new(&mut app.preferences.asset_explorer.tree_indent, 8.0..=28.0)
                        .step_by(1.0)
                        .suffix(" px"),
                )
                .changed()
                {
                    changed = true;
                }
            });
        },
    );

    ui.add_space(10.0);

    SectionContainer::new("BEHAVIOR & DISPLAY").show(
        ui,
        t,
        &mut behavior_collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.asset_explorer.double_click_to_open_folders,
                "Require double-click to open folders",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.asset_explorer.show_breadcrumb_bar,
                "Show breadcrumb path bar",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.asset_explorer.show_item_counts,
                "Show item counts on category folders",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.asset_explorer.show_entity_icons,
                "Show custom entity preview icons",
            )
            .changed()
            {
                changed = true;
            }
        },
    );

    if changed {
        app.save_preferences();
    }
}
