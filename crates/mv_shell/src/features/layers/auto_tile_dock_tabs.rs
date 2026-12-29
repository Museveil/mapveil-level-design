//! Compact sub-tab switcher helper for the `AUTO TILE` right-hand dock slots.

use egui::{CornerRadius, RichText, Stroke, Ui};
use mv_canvas::theme::Tokens;
use mv_ui_api::view::PanelId;

use crate::features::editor::dock_layout::DockSlotState;

/// Renders high-contrast sharp tab buttons to switch between panels sharing a slot
/// (e.g. `Layer | Group Props` or `Preview | Rule Props`).
pub(super) fn render_mini_slot_tabs(
    ui: &mut Ui,
    t: &Tokens,
    slot: &mut DockSlotState,
    tabs: &[(&str, &str)],
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let tab_w = ((ui.available_width() - 4.0 * tabs.len().saturating_sub(1) as f32)
            / tabs.len().max(1) as f32)
            .max(40.0);
        for &(pid, label) in tabs {
            let active = slot.active.as_ref().is_some_and(|a| a.as_str() == pid);
            let (bg, fg, stroke) = if active {
                (t.accent, t.bg, Stroke::NONE)
            } else {
                (t.sunken, t.ink, t.hairline())
            };
            if ui
                .add_sized(
                    [tab_w, 22.0],
                    egui::Button::new(RichText::new(label).size(10.5).strong().color(fg))
                        .fill(bg)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::ZERO)
                        .truncate(),
                )
                .clicked()
            {
                slot.active = Some(PanelId::new(pid));
            }
        }
    });
    ui.add_space(4.0);
}
