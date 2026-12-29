//! Global Search Engine settings tab.

use egui::{DragValue, Ui};
use mv_canvas::theme::Tokens;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

pub fn render_search_section(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    let mut changed = false;
    let mut collapsed = false;

    SectionContainer::new("SEARCH RESULTS & MATCHING").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.search.group_by_category,
                "Group results by category with headers (when off, flat list with left icons)",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.search.include_field_values,
                "Search inside entity field values (strings, enums, integers)",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.search.prioritize_active_context,
                "Prioritize results in the active level and world",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                card_label(ui, "Max Results", t);
                let mut max_r = app.preferences.search.max_results.clamp(10, 200) as u32;
                if ui
                    .add(DragValue::new(&mut max_r).range(10..=200))
                    .changed()
                {
                    app.preferences.search.max_results = max_r as usize;
                    changed = true;
                }
            });
        },
    );

    if changed {
        app.save_preferences();
    }
}
