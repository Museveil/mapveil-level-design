//! Sharp-rectangle `LOG DETAIL` modal dialog using the shared full-width dialog header.

use egui::{vec2, Align2, CornerRadius, Frame, Id, Margin, Order, RichText, ScrollArea, Stroke};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, tag, ButtonKind};
use mv_ui_api::{EditorCtx, EditorEvent};

use super::ring_buffer::CollapsedLogEntry;
use crate::shared::ui::window_chrome::dialog_header_bar;

/// Formats a single [`CollapsedLogEntry`] into a standard clipboard line.
pub fn format_log_entry(item: &CollapsedLogEntry) -> String {
    let repeat_suffix = if item.count > 1 {
        format!(" (x{})", item.count)
    } else {
        String::new()
    };
    format!(
        "[{}] [{}] [{}] {}{}",
        item.entry.timestamp,
        item.entry.level.as_str(),
        item.entry.target,
        item.entry.message,
        repeat_suffix
    )
}

/// Renders the sharp-cornered `LOG DETAIL` modal above the disabled editor UI.
/// Returns `true` when the user closes the modal.
pub fn render_log_detail_modal(
    ctx: &egui::Context,
    t: &Tokens,
    item: &CollapsedLogEntry,
    cx: &mut EditorCtx,
) -> bool {
    // Register with ShellApp's modal blocking guard (Golden Rule #12).
    ctx.data_mut(|d| {
        d.insert_temp(
            Id::new("mv_floating_modal_frame"),
            ctx.cumulative_frame_nr(),
        );
    });

    let screen = ctx.content_rect();
    // Backdrop captures all pointer clicks so the editor behind stays inert.
    egui::Area::new(Id::new("mv_log_detail_backdrop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(r, CornerRadius::ZERO, t.bg.gamma_multiply(0.65));
            let _ = resp.clicked();
        });

    let mut close_now = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let dialog_w = 540.0_f32.min((screen.width() - 40.0).max(300.0));
    let body_w = (dialog_w - 28.0).max(200.0);
    let msg_inner_w = (body_w - 16.0).max(160.0);

    egui::Area::new(Id::new("mv_log_detail_modal"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(t))
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_width(dialog_w);
                    ui.set_max_width(dialog_w);

                    // Shared full-width header without window buttons
                    dialog_header_bar(ui, t, "LOG DETAIL");

                    Frame::new()
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(body_w);
                            ui.spacing_mut().item_spacing.y = 8.0;

                            // Metadata grid
                            let lvl_col = item.entry.level.color(t);
                            egui::Grid::new("log_detail_meta_grid")
                                .num_columns(2)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label(RichText::new("TIMESTAMP").size(10.5).color(t.muted));
                                    ui.label(
                                        RichText::new(&item.entry.timestamp)
                                            .monospace()
                                            .size(11.5)
                                            .color(t.ink_strong),
                                    );
                                    ui.end_row();

                                    ui.label(RichText::new("LEVEL").size(10.5).color(t.muted));
                                    ui.horizontal(|ui| {
                                        tag(
                                            ui,
                                            item.entry.level.as_str(),
                                            theme::tint(lvl_col, 0.14),
                                            lvl_col,
                                        );
                                        if item.count > 1 {
                                            tag(
                                                ui,
                                                &format!("x{}", item.count),
                                                theme::tint(t.warn, 0.14),
                                                t.warn,
                                            );
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("TARGET").size(10.5).color(t.muted));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.entry.target)
                                                .monospace()
                                                .size(11.5)
                                                .color(t.ink),
                                        )
                                        .wrap(),
                                    );
                                    ui.end_row();
                                });

                            ui.separator();
                            ui.label(RichText::new("MESSAGE").size(10.5).color(t.muted));

                            Frame::new()
                                .fill(t.sunken)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(msg_inner_w);
                                    ScrollArea::vertical()
                                        .id_salt("mv_log_detail_msg_scroll")
                                        .max_height(180.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.entry.message)
                                                        .font(egui::FontId::new(
                                                            11.5,
                                                            theme::mono_for(ctx),
                                                        ))
                                                        .color(t.ink_strong),
                                                )
                                                .wrap()
                                                .selectable(true),
                                            );
                                        });
                                });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if button(ui, "COPY MESSAGE", ButtonKind::Ghost, true).clicked() {
                                    ctx.copy_text(item.entry.message.clone());
                                    cx.status("Copied log message");
                                }
                                if button(ui, "COPY FULL ENTRY", ButtonKind::Ghost, true).clicked()
                                {
                                    ctx.copy_text(format_log_entry(item));
                                    cx.status("Copied full log entry");
                                }
                                if let Some(doc_kind) = item.entry.doc_target {
                                    if button(ui, "OPEN DOCUMENT", ButtonKind::Ghost, true)
                                        .clicked()
                                    {
                                        cx.emit(EditorEvent::OpenDocument(doc_kind));
                                        close_now = true;
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Close")
                                                        .size(11.5)
                                                        .strong()
                                                        .color(t.bg),
                                                )
                                                .fill(t.accent)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::ZERO)
                                                .min_size(vec2(76.0, 26.0)),
                                            )
                                            .clicked()
                                        {
                                            close_now = true;
                                        }
                                    },
                                );
                            });
                        });
                });
        });

    close_now
}
