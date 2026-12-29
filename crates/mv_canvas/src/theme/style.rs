//! egui `Visuals`, form control styling, and theme application helpers.

use egui::{Color32, CornerRadius, FontFamily, FontId, Id, Stroke, TextStyle, Visuals};

use super::fonts::{display_for, medium_for, mono_for};
use super::{mix, shadow, ThemeMode, ThemeSelection, Tokens, ACTIVE_THEME_SELECTION, CONTROL_H};

/// Builds the egui visuals for one appearance.
fn visuals(t: &Tokens) -> Visuals {
    let mut v = if t.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.panel_fill = t.bg;
    v.window_fill = t.bg;
    v.extreme_bg_color = t.sunken;
    v.text_edit_bg_color = Some(t.sunken);
    v.faint_bg_color = t.sunken;
    v.code_bg_color = t.sunken;
    v.window_stroke = Stroke::new(1.0, t.line_strong);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = shadow(t);
    v.popup_shadow = shadow(t);
    v.override_text_color = Some(t.ink);
    v.hyperlink_color = t.accent_ink;
    v.selection.bg_fill = t.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.warn_fg_color = t.warn;
    v.error_fg_color = t.bad;
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = true;
    v.striped = false;

    for (w, fill, stroke, fg) in [
        (&mut v.widgets.noninteractive, t.bg, t.line, t.muted),
        (&mut v.widgets.inactive, t.panel, t.line_strong, t.ink),
        (
            &mut v.widgets.hovered,
            t.sunken,
            t.line_strong,
            t.ink_strong,
        ),
        (&mut v.widgets.active, t.sunken, t.line_strong, t.ink_strong),
        (&mut v.widgets.open, t.sunken, t.line_strong, t.ink_strong),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
        w.corner_radius = CornerRadius::ZERO;
        w.fg_stroke = Stroke::new(1.0, fg);
        w.expansion = 0.0;
    }

    v
}

/// Standard height for form, inspector, and modal input controls (`32.0 px`).
pub const FORM_CONTROL_H: f32 = 32.0;

/// Applies the 32 px rounded-3px form field style (`TextEdit`, `DragValue`,
/// `ComboBox`, `Button`, `Checkbox`) to `ui` using the active [`Tokens`].
pub fn apply_form_style(ui: &mut egui::Ui, t: &Tokens) {
    let style = ui.style_mut();
    style.spacing.interact_size.y = FORM_CONTROL_H;
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    let corner = CornerRadius::same(3);
    let visuals = &mut style.visuals;
    visuals.extreme_bg_color = t.sunken;
    visuals.widgets.noninteractive.bg_fill = t.sunken;
    visuals.widgets.noninteractive.bg_stroke = t.hairline();
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.inactive.bg_fill = t.sunken;
    visuals.widgets.inactive.weak_bg_fill = t.sunken;
    visuals.widgets.inactive.bg_stroke = t.outline();
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, t.ink);
    visuals.widgets.inactive.corner_radius = corner;
    let hover_stroke = Stroke::new(1.0, mix(t.line_strong, t.ink, 0.25));
    visuals.widgets.hovered.bg_fill = t.sunken;
    visuals.widgets.hovered.weak_bg_fill = t.panel;
    visuals.widgets.hovered.bg_stroke = hover_stroke;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.hovered.corner_radius = corner;
    visuals.widgets.active.bg_fill = t.sunken;
    visuals.widgets.active.weak_bg_fill = t.panel;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, t.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.active.corner_radius = corner;
    visuals.widgets.open.bg_fill = t.sunken;
    visuals.widgets.open.weak_bg_fill = t.panel;
    visuals.widgets.open.bg_stroke = hover_stroke;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.open.corner_radius = corner;
}

/// Single-line text edit locked to [`FORM_CONTROL_H`] (`32 px`) with vertical
/// centering, standard horizontal padding, and text clipping.
pub fn form_text_edit(buf: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(buf)
        .min_size(egui::vec2(0.0, FORM_CONTROL_H))
        .vertical_align(egui::Align::Center)
        .margin(egui::Margin::symmetric(8, 6))
        .clip_text(true)
}

/// Applies both appearances and the editor's typography/spacing.
///
/// `ctx.set_fonts` (called by [`crate::theme::install_fonts`]) only takes effect on the next
/// frame. Call this once during startup, before the first frame is drawn.
pub fn apply(ctx: &egui::Context, selection: impl Into<ThemeSelection>) {
    let selection = selection.into();
    ctx.data_mut(|d| d.insert_temp(Id::new(ACTIVE_THEME_SELECTION), selection));
    match selection.mode {
        ThemeMode::System => {
            ctx.set_visuals_of(egui::Theme::Dark, visuals(&selection.family.dark_tokens()));
            ctx.set_visuals_of(
                egui::Theme::Light,
                visuals(&selection.family.light_tokens()),
            );
            ctx.set_theme(egui::ThemePreference::System);
        }
        ThemeMode::Dark => {
            ctx.set_visuals_of(egui::Theme::Dark, visuals(&selection.family.dark_tokens()));
            ctx.set_theme(egui::ThemePreference::Dark);
        }
        ThemeMode::Light => {
            ctx.set_visuals_of(
                egui::Theme::Light,
                visuals(&selection.family.light_tokens()),
            );
            ctx.set_theme(egui::ThemePreference::Light);
        }
    }

    // Resolve families before taking the style lock: `all_styles_mut` holds the
    // context write lock, and the `*_for` helpers read context data.
    let heading_family = display_for(ctx);
    let button_family = medium_for(ctx);
    let mono_family = mono_for(ctx);

    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.icon_spacing = 8.0;
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = CONTROL_H;
        style.spacing.indent = 14.0;
        style.spacing.menu_margin = egui::Margin::same(4);
        style.spacing.window_margin = egui::Margin::same(4);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.foreground_color = true;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
        style.spacing.scroll.handle_min_length = 24.0;
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(20.0, heading_family.clone()),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(12.0, button_family.clone())),
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (TextStyle::Monospace, FontId::new(12.0, mono_family.clone())),
        ]
        .into();
    });
}
