//! Reusable modal text-editor dialog.
//!
//! Presents a scrim-backed modal window with an info banner, line-numbered
//! monospace editor and Delete/Cancel/Save actions. Used for tile custom data
//! and every multi-line field value/default editor in the application.

use egui::{
    vec2, Area, Color32, Context, CornerRadius, FontId, Frame, Id, Key, Margin, Order, RichText,
    Sense, Ui,
};
use mv_canvas::theme::Tokens;

use super::info_banner::info_banner;

/// Guidance shown by the tile custom-data dialog.
pub const CUSTOM_DATA_INFO: &str = "You can enter any kind of data here, which will be associated to this tile and stored in the project JSON. This data could either be numbers, text, JSON, XML etc. Basically, any tile related info you would like to pass to your game engine.";

/// Guidance shown by multi-line field value/default dialogs.
pub const MULTILINE_FIELD_INFO: &str = "You can enter multi-line text here. Line breaks and tabs are preserved in the project data and passed to your game engine.";

/// State for a modal text-editor dialog.
#[derive(Debug, Clone, Default)]
pub struct TextEditorDialogState {
    pub is_open: bool,
    pub title: String,
    pub info: String,
    pub delete_tooltip: String,
    pub text_buffer: String,
    pub original_text: String,
    pub should_focus: bool,
}

impl TextEditorDialogState {
    /// Opens the dialog with the given title/info and current text.
    pub fn open(
        &mut self,
        title: impl Into<String>,
        info: impl Into<String>,
        current_text: Option<&str>,
    ) {
        self.is_open = true;
        self.title = title.into();
        self.info = info.into();
        let text = current_text.unwrap_or("").to_string();
        self.text_buffer = text.clone();
        self.original_text = text;
        self.should_focus = true;
    }

    /// Re-opens the dialog against a target while preserving its configured
    /// title, info and delete tooltip. Callers that need a different title set
    /// it after this call.
    pub fn reopen(&mut self, current_text: Option<&str>) {
        self.is_open = true;
        let text = current_text.unwrap_or("").to_string();
        self.text_buffer = text.clone();
        self.original_text = text;
        self.should_focus = true;
    }

    /// Closes the dialog and clears transient focus state.
    pub fn close(&mut self) {
        self.is_open = false;
        self.should_focus = false;
    }
}

/// Action resulting from interacting with the text-editor modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEditorOutcome {
    /// Save edited text and close the dialog.
    Save(String),
    /// Delete/clear the value and close the dialog.
    Delete,
    /// Cancel and close without saving.
    Cancel,
}

/// Renders the shared text-editor modal dialog while `state.is_open`.
pub fn render_text_editor_dialog<F>(
    ctx: &Context,
    t: &Tokens,
    id_salt: &str,
    state: &mut TextEditorDialogState,
    preview: Option<F>,
) -> Option<TextEditorOutcome>
where
    F: FnOnce(&mut Ui),
{
    if !state.is_open {
        return None;
    }

    let mut outcome = None;

    // 1. Semi-transparent dark background scrim in Middle order so the Foreground
    // modal window always stays strictly above it and never loses clicks.
    let screen_rect = ctx.viewport_rect();
    Area::new(Id::new((id_salt, "scrim")))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (scrim_rect, response) =
                ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                scrim_rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(140),
            );
            if response.clicked() {
                outcome = Some(TextEditorOutcome::Cancel);
            }
        });

    // Handle Escape key.
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.close();
        return Some(TextEditorOutcome::Cancel);
    }

    // 2. Centered modal dialog window with sharp rectangular styling.
    let modal_width = 680.0_f32.min(screen_rect.width() - 32.0);
    let modal_height = 460.0_f32.min(screen_rect.height() - 32.0);

    Area::new(Id::new((id_salt, "window")))
        .order(Order::Foreground)
        .fade_in(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(modal_width);
            crate::shared::ui::modal::dialog_shell(ui, t, modal_width, &state.title, |ui| {
                // Top info callout banner.
                info_banner(ui, t, &state.info, preview);

                ui.add_space(12.0);

                // Multi-line editor with rectangular styling.
                let editor_frame = Frame::new()
                    .fill(t.canvas)
                    .stroke(t.hairline())
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(8));

                let editor_height = (modal_height - 210.0).max(140.0);

                editor_frame.show(ui, |ui| {
                    ui.set_height(editor_height);
                    let editor_rect = ui.available_rect_before_wrap();

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                // Line numbers gutter.
                                let count = state.text_buffer.split('\n').count().max(1);
                                let digits = count.max(9).to_string().len().max(2);
                                let mut gutter_str = String::with_capacity(count * (digits + 2));
                                for idx in 1..=count {
                                    use std::fmt::Write;
                                    let _ = writeln!(gutter_str, "{:>width$}", idx, width = digits);
                                }

                                let gutter_resp = ui.label(
                                    RichText::new(gutter_str.trim_end())
                                        .font(FontId::monospace(12.0))
                                        .color(t.faint),
                                );

                                let divider_x = gutter_resp.rect.max.x + 6.0;

                                // Draw vertical divider spanning the entire content height.
                                let line_top = gutter_resp.rect.min.y;
                                let line_bottom =
                                    gutter_resp.rect.max.y.max(line_top + editor_height);
                                ui.painter()
                                    .vline(divider_x, line_top..=line_bottom, t.hairline());

                                // Also draw vertical divider across the full visible
                                // editor frame so it stays visible while scrolling.
                                ui.painter().vline(
                                    divider_x,
                                    editor_rect.min.y..=editor_rect.max.y,
                                    t.hairline(),
                                );

                                ui.add_space(14.0);

                                // Actual editable text buffer.
                                let text_edit = egui::TextEdit::multiline(&mut state.text_buffer)
                                    .id_salt((id_salt, "multiline_edit"))
                                    .font(FontId::monospace(12.0))
                                    .text_color(t.ink)
                                    .desired_width(f32::INFINITY)
                                    .frame(Frame::new());
                                let edit_resp = ui.add(text_edit);
                                if state.should_focus {
                                    edit_resp.request_focus();
                                    state.should_focus = false;
                                }
                                if !edit_resp.has_focus() {
                                    ui.ctx().input_mut(|i| {
                                        i.consume_key(egui::Modifiers::NONE, Key::F);
                                        i.consume_key(egui::Modifiers::NONE, Key::Home);
                                        i.consume_key(egui::Modifiers::NONE, Key::Space);
                                        i.consume_key(egui::Modifiers::NONE, Key::Enter);
                                    });
                                }
                            });
                        });
                });

                ui.add_space(14.0);

                // Bottom action buttons matching standard Fleiya desktop dialogs.
                ui.horizontal(|ui| {
                    let has_data = !state.original_text.is_empty() || !state.text_buffer.is_empty();
                    ui.spacing_mut().item_spacing.x = crate::shared::ui::modal::DIALOG_BUTTON_GAP;
                    let count = if has_data { 3 } else { 2 };
                    let widths = crate::shared::ui::modal::button_widths(
                        ui.available_width(),
                        count,
                        crate::shared::ui::modal::DIALOG_BUTTON_GAP,
                    );
                    let mut width_index = 0;

                    if has_data {
                        let del_btn = egui::Button::new(
                            RichText::new("Delete").size(11.5).color(t.invert_fg),
                        )
                        .fill(t.bad)
                        .corner_radius(CornerRadius::ZERO);

                        if ui
                            .add_sized([widths[width_index], 26.0], del_btn)
                            .on_hover_text(&state.delete_tooltip)
                            .clicked()
                        {
                            state.text_buffer.clear();
                            outcome = Some(TextEditorOutcome::Delete);
                        }
                        width_index += 1;
                    }

                    let cancel_btn =
                        egui::Button::new(RichText::new("Cancel").size(11.5).color(t.ink))
                            .fill(t.sunken)
                            .stroke(t.hairline())
                            .corner_radius(CornerRadius::ZERO);
                    if ui
                        .add_sized([widths[width_index], 26.0], cancel_btn)
                        .clicked()
                    {
                        outcome = Some(TextEditorOutcome::Cancel);
                    }
                    width_index += 1;

                    let save_btn = egui::Button::new(
                        RichText::new("Save").size(11.5).strong().color(t.invert_fg),
                    )
                    .fill(t.accent)
                    .corner_radius(CornerRadius::ZERO);
                    if ui
                        .add_sized([widths[width_index], 26.0], save_btn)
                        .clicked()
                    {
                        outcome = Some(TextEditorOutcome::Save(state.text_buffer.clone()));
                    }
                });
            });
        });

    if outcome.is_some() {
        state.close();
    }

    outcome
}
