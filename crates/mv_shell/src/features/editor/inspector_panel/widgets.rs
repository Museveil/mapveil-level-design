//! Shared inspector layout primitives: two-column table rows, responsive split, and IID copy row.

use egui::{vec2, RichText, Ui};
use mv_canvas::theme::Tokens;

use super::{ROW_GAP, ROW_H};

/// Fixed width of the label column so every row is a table cell.
const LABEL_W: f32 = 92.0;

/// Read-only IID row: monospace muted text truncated to fit with the full value
/// on hover, plus a `Copy` button that wraps below when the column is narrow.
pub(super) fn render_iid_row(ui: &mut Ui, t: &Tokens, iid: &mv_core::Iid) {
    let iid_str = iid.as_str();
    let w = ui.available_width();
    let btn_w = 52.0;
    if w >= 115.0 {
        let text_w = (w - btn_w - 6.0).max(24.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding = vec2(4.0, 2.0);
            ui.allocate_ui_with_layout(
                vec2(text_w, ROW_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(text_w);
                    ui.set_max_width(text_w);
                    ui.add(
                        egui::Label::new(RichText::new(iid_str).monospace().color(t.muted))
                            .truncate()
                            .selectable(false),
                    )
                    .on_hover_text(iid_str);
                },
            );
            ui.spacing_mut().interact_size = vec2(btn_w, ROW_H);
            if ui
                .add_sized([btn_w, ROW_H], egui::Button::new("Copy"))
                .clicked()
            {
                ui.ctx().copy_text(iid_str.to_string());
            }
        });
    } else {
        ui.allocate_ui_with_layout(
            vec2(w, ROW_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(w);
                ui.set_max_width(w);
                ui.add(
                    egui::Label::new(RichText::new(iid_str).monospace().color(t.muted))
                        .truncate()
                        .selectable(false),
                )
                .on_hover_text(iid_str);
            },
        );
        ui.spacing_mut().interact_size = vec2(w, ROW_H);
        if ui
            .add_sized([w, ROW_H], egui::Button::new("Copy"))
            .clicked()
        {
            ui.ctx().copy_text(iid_str.to_string());
        }
    }
}

/// One inspector row: fixed label cell followed by a value column strictly
/// constrained to the remaining group width (`panel > margin > group > fields`).
/// Grows vertically when controls wrap or stack onto multiple lines.
pub(crate) fn table_row(ui: &mut Ui, t: &Tokens, label: &str, add: impl FnOnce(&mut Ui)) {
    let row_w = ui.available_width().max(80.0);
    let label_w = (row_w * 0.34).clamp(56.0, LABEL_W);
    let val_w = (row_w - label_w - 6.0).max(32.0);
    ui.horizontal_top(|ui| {
        ui.set_min_width(row_w);
        ui.set_max_width(row_w);
        ui.spacing_mut().item_spacing.x = 6.0;
        left_label(ui, label_w, label, t.faint);
        ui.vertical(|ui| {
            ui.set_min_width(val_w);
            ui.set_max_width(val_w);
            ui.spacing_mut().interact_size = vec2(24.0, ROW_H);
            ui.spacing_mut().text_edit_width = val_w;
            ui.spacing_mut().item_spacing = vec2(4.0, ROW_GAP);
            ui.push_id(label, |ui| add(ui));
        });
    });
}

/// Renders two widgets side-by-side when `available_width >= min_inline_w`,
/// or stacked vertically when the column is narrower.
pub(crate) fn two_col_or_stack<R>(
    ui: &mut Ui,
    min_inline_w: f32,
    first: impl FnOnce(&mut Ui, f32) -> R,
    second: impl FnOnce(&mut Ui, f32) -> R,
) -> (R, R) {
    let w = ui.available_width();
    if w >= min_inline_w {
        let half = ((w - 4.0) / 2.0).floor().max(24.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let r1 = first(ui, half);
            let r2 = second(ui, half);
            (r1, r2)
        })
        .inner
    } else {
        let r1 = first(ui, w);
        let r2 = second(ui, w);
        (r1, r2)
    }
}

fn left_label(ui: &mut Ui, width: f32, text: &str, color: egui::Color32) {
    ui.allocate_ui_with_layout(
        vec2(width, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            // Truncate instead of wrapping: a wrapped label would make its row taller
            // than every other row and break the two-column alignment.
            ui.add(
                egui::Label::new(RichText::new(text).size(10.5).color(color))
                    .truncate()
                    .selectable(false),
            )
            .on_hover_text(text);
        },
    );
}
