//! Console panel UI implementing `PanelView`.

use super::detail_modal::format_log_entry;
use super::ring_buffer::{CollapsedLogEntry, ConsoleFilter, LogEntry, SharedRingBuffer};
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use egui::{vec2, Align, CornerRadius, FontId, Id, Layout, Rect, RichText, ScrollArea, Sense, TextEdit, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, hud, hud_elided, tag, toggle_chip, ButtonKind};
use mv_ui_api::{EditorCtx, EditorEvent, PanelId, PanelView};

/// Temp context slot used to hand a log entry from `ConsolePanel` up to `ShellApp::ui`
/// so the modal renders outside `bottom_dock` and `add_enabled_ui(!modal_open, ...)`.
pub const PENDING_LOG_DETAIL_ID: &str = "mv_pending_log_detail";
const LOG_ROW_H: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogCtxAction {
    Detail,
    CopyMessage,
    CopyFull,
    Delete,
    ClearAll,
}

/// Godot-style console panel displaying real-time structured logs.
pub struct ConsolePanel {
    buffer: SharedRingBuffer,
    filter: ConsoleFilter,
    auto_scroll: bool,
    selected_entry: Option<LogEntry>,
}

impl ConsolePanel {
    /// Creates a new console panel attached to the given ring buffer.
    pub fn new(buffer: SharedRingBuffer) -> Self {
        Self {
            buffer,
            filter: ConsoleFilter::default(),
            auto_scroll: true,
            selected_entry: None,
        }
    }

    /// Access to the underlying shared ring buffer.
    pub fn buffer(&self) -> &SharedRingBuffer {
        &self.buffer
    }
}

impl PanelView for ConsolePanel {
    fn id(&self) -> PanelId {
        PanelId::new("console")
    }

    fn title(&self) -> &str {
        "Console"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let t = Tokens::get(ui.ctx());
        let (err_c, warn_c, info_c, debug_c, trace_c) = self.buffer.counts_by_level();

        // 1. Toolbar
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);

            if toggle_chip(ui, &format!("ERR {err_c}"), self.filter.show_error, t.bad).clicked() {
                self.filter.show_error = !self.filter.show_error;
            }
            if toggle_chip(ui, &format!("WARN {warn_c}"), self.filter.show_warn, t.warn).clicked() {
                self.filter.show_warn = !self.filter.show_warn;
            }
            if toggle_chip(
                ui,
                &format!("INFO {info_c}"),
                self.filter.show_info,
                t.accent_ink,
            )
            .clicked()
            {
                self.filter.show_info = !self.filter.show_info;
            }
            if toggle_chip(
                ui,
                &format!("DBG {debug_c}"),
                self.filter.show_debug,
                t.muted,
            )
            .clicked()
            {
                self.filter.show_debug = !self.filter.show_debug;
            }
            if toggle_chip(
                ui,
                &format!("TRACE {trace_c}"),
                self.filter.show_trace,
                t.faint,
            )
            .clicked()
            {
                self.filter.show_trace = !self.filter.show_trace;
            }

            ui.add_space(2.0);

            // Search query filter
            ui.add(
                TextEdit::singleline(&mut self.filter.search_query)
                    .hint_text("SEARCH")
                    .desired_width(88.0)
                    .font(FontId::new(11.0, theme::mono_for(ui.ctx())))
                    .text_color(t.ink)
                    .margin(egui::Margin::symmetric(6, 4)),
            );

            // Collapse identical toggle
            if toggle_chip(ui, "DEDUPE", self.filter.collapse_duplicates, t.accent_ink).clicked() {
                self.filter.collapse_duplicates = !self.filter.collapse_duplicates;
            }

            // Auto-scroll toggle
            if toggle_chip(ui, "FOLLOW", self.auto_scroll, t.accent_ink).clicked() {
                self.auto_scroll = !self.auto_scroll;
            }

            ui.add_space(2.0);

            if button(ui, "CLEAR", ButtonKind::Ghost, true).clicked() {
                self.buffer.clear();
            }

            if button(ui, "COPY", ButtonKind::Ghost, true).clicked() {
                let items = self.buffer.filtered_entries(&self.filter);
                let mut text = String::new();
                for item in items {
                    let repeat_suffix = if item.count > 1 {
                        format!(" (x{})", item.count)
                    } else {
                        String::new()
                    };
                    text.push_str(&format!(
                        "[{}] [{}] [{}] {}{}\n",
                        item.entry.timestamp,
                        item.entry.level.as_str(),
                        item.entry.target,
                        item.entry.message,
                        repeat_suffix
                    ));
                }
                ui.ctx().copy_text(text);
                cx.status("Copied console logs to clipboard");
            }
        });

        // 2. Log message listing
        let entries = self.buffer.filtered_entries(&self.filter);

        ScrollArea::vertical()
            .stick_to_bottom(self.auto_scroll)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                if entries.is_empty() {
                    ui.add_space(16.0);
                    ui.vertical_centered(|ui| {
                        hud(ui, "NO LOG MESSAGES MATCH ACTIVE FILTERS", t.faint);
                    });
                    return;
                }

                let mut remove_target: Option<LogEntry> = None;
                let mut clear_all = false;
                let mut open_detail: Option<CollapsedLogEntry> = None;
                for (row_idx, item) in entries.iter().enumerate() {
                    let is_selected = self.selected_entry.as_ref() == Some(&item.entry);
                    let row_w = ui.available_width().max(1.0);
                    let row_rect = Rect::from_min_size(ui.cursor().min, vec2(row_w, LOG_ROW_H));
                    let row_id = ui.id().with(("console_log_row", row_idx));
                    let row_resp = ui.interact(row_rect, row_id, Sense::click());

                    if is_selected {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            theme::tint(t.accent, 0.16),
                        );
                    } else if row_resp.hovered() {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            theme::tint(t.ink_strong, 0.05),
                        );
                    }

                    ui.allocate_ui_with_layout(
                        row_rect.size(),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add_space(4.0);
                            ui.spacing_mut().item_spacing.x = 6.0;

                            hud(ui, &item.entry.timestamp, t.faint);

                            let color = item.entry.level.color(&t);
                            tag(
                                ui,
                                item.entry.level.as_str(),
                                theme::tint(color, 0.14),
                                color,
                            );

                            hud_elided(ui, &format!("[{}]", item.entry.target), t.faint, 150.0);

                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.entry.message)
                                        .font(FontId::new(11.5, theme::medium_for(ui.ctx())))
                                        .color(if is_selected { t.ink_strong } else { t.ink }),
                                )
                                .truncate(),
                            );

                            if item.count > 1 {
                                tag(
                                    ui,
                                    &format!("x{}", item.count),
                                    theme::tint(t.warn, 0.14),
                                    t.warn,
                                );
                            }

                            if let Some(doc_kind) = item.entry.doc_target {
                                if button(ui, &format!("-> {doc_kind:?}"), ButtonKind::Ghost, true)
                                    .clicked()
                                {
                                    cx.emit(EditorEvent::OpenDocument(doc_kind));
                                    cx.status(format!("Navigated to {doc_kind:?}"));
                                }
                            }
                        },
                    );

                    if row_resp.clicked() || row_resp.secondary_clicked() {
                        self.selected_entry = Some(item.entry.clone());
                    }
                    if row_resp.double_clicked() {
                        self.selected_entry = Some(item.entry.clone());
                        open_detail = Some(item.clone());
                    }

                    let menu_items = [
                        MenuItem::action(LogCtxAction::Detail, "Detail…", Icon::Search),
                        MenuItem::action(LogCtxAction::CopyMessage, "Copy Message", Icon::Copy),
                        MenuItem::action(LogCtxAction::CopyFull, "Copy Full Entry", Icon::Copy),
                        MenuItem::destructive(LogCtxAction::Delete, "Delete Entry", Icon::Delete),
                        MenuItem::destructive(LogCtxAction::ClearAll, "Clear All", Icon::Delete),
                    ];
                    if let Some(act) = show_context_menu(
                        ui,
                        MenuAnchor::context_menu(&row_resp),
                        &menu_items,
                    ) {
                        match act {
                            LogCtxAction::Detail => open_detail = Some(item.clone()),
                            LogCtxAction::CopyMessage => {
                                ui.ctx().copy_text(item.entry.message.clone());
                                cx.status("Copied log message");
                            }
                            LogCtxAction::CopyFull => {
                                ui.ctx().copy_text(format_log_entry(item));
                                cx.status("Copied full log entry");
                            }
                            LogCtxAction::Delete => remove_target = Some(item.entry.clone()),
                            LogCtxAction::ClearAll => clear_all = true,
                        }
                    }
                }
                if clear_all {
                    self.buffer.clear();
                    self.selected_entry = None;
                } else if let Some(target) = remove_target {
                    self.buffer.remove_matching(&target);
                    if self.selected_entry.as_ref() == Some(&target) {
                        self.selected_entry = None;
                    }
                }
                if let Some(detail) = open_detail {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(Id::new(PENDING_LOG_DETAIL_ID), detail);
                    });
                }
            });
    }
}
