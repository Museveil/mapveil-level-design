//! Resizable right-hand `LIVE PREVIEW` and `ENTITY VALUES` panels for Entities.

use egui::{Frame, Margin, Ui};
use mv_canvas::theme::Tokens;
use mv_core::defs::EntityDef;

use super::fields_editor::render_entity_values_list_panel;
use super::preview::{preview_samples_for_entity, render_entity_live_preview};
use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::side_dock::{show_independent_panel_pair, DockCorner};

/// Renders the `Live Preview` and `Entity Values` panels as two independent
/// dockable panels that can each be dragged to `LeftTop`, `LeftBottom`,
/// `RightTop`, or `RightBottom`.
pub fn render_right_preview_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    let samples = preview_samples_for_entity(app, def);

    show_independent_panel_pair(
        ui,
        t,
        "entity_right_dock",
        300.0,
        220.0,
        520.0,
        "entity_live_preview",
        "Live Preview",
        DockCorner::RightTop,
        "entity_values_panel_dock",
        "Entity Values",
        DockCorner::RightBottom,
        |idx, ui| {
            if idx == 0 {
                Frame::new()
                    .fill(t.panel)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let preview_h = ui.available_height().max(80.0);
                        render_entity_live_preview(app, ui, t, def, &samples, preview_h);
                    });
                if ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.pointer.any_pressed())
                {
                    state.focused_preview = true;
                }
            } else {
                render_entity_values_list_panel(app, ui, t, state, def);
            }
        },
    );
}
