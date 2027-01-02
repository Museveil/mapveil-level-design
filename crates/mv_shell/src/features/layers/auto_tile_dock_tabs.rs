//! Compact sub-tab switcher helper for the `AUTO TILE` right-hand dock slots.

use egui::{vec2, Align2, CornerRadius, CursorIcon, FontId, Sense, Stroke, StrokeKind, Ui};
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
        let gap = 4.0 * tabs.len().saturating_sub(1) as f32;
        let tab_w = ((ui.available_width() - gap) / tabs.len().max(1) as f32).max(40.0);
        for &(pid, label) in tabs {
            let active = slot.active.as_ref().is_some_and(|a| a.as_str() == pid);
            let (rect, resp) = ui.allocate_exact_size(vec2(tab_w, 22.0), Sense::click());
            let (bg, fg, stroke) = if active {
                (t.accent, t.bg, Stroke::new(1.0, t.accent))
            } else if resp.hovered() {
                (t.bg, t.ink_strong, t.hairline())
            } else {
                (t.sunken, t.ink, t.hairline())
            };
            ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
            ui.painter()
                .rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(10.5),
                fg,
            );
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                slot.active = Some(PanelId::new(pid));
            }
        }
    });
    ui.add_space(4.0);
}
