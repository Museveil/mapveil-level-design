//! Individual layer row card rendering for LayersPanel.

use egui::emath::GuiRounding;
use egui::load::TexturePoll;
use egui::{vec2, Align, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_core::command::DocKind;
use mv_core::defs::LayerDef;
use mv_core::id::LayerDefId;
use mv_core::layer::LayerKind;
use mv_core::level::Level;
use mv_ui_api::events::EditorEvent;
use crate::commands::ToggleLayerVisibilityCommand;
use crate::kind_icons::{layer_kind_color, layer_kind_svg};
use super::ActionQueue;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_layer_card(
    ui: &mut Ui,
    t: &Tokens,
    def: &LayerDef,
    active_layer_id: Option<LayerDefId>,
    level_opt: Option<&Level>,
    group_salt: &str,
    can_drag: bool,
    is_dragging: bool,
    actions: &mut ActionQueue,
) -> (Rect, bool) {
    let is_selected = active_layer_id == Some(def.id);
    let is_visible = level_opt
        .and_then(|lvl| lvl.layers.iter().find(|l| l.def_id == def.id))
        .map(|l| l.visible)
        .unwrap_or(true);

    let card_frame = Frame::new()
        .fill(if is_selected { t.sunken } else { t.panel })
        .stroke(if is_dragging {
            Stroke::new(1.5, theme::tint(t.accent, 0.5))
        } else if is_selected {
            Stroke::new(1.5, t.accent)
        } else {
            t.hairline()
        })
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6));

    let mut toggle_visibility = false;
    let mut eye_rect = None;
    let mut drag_rect = None;
    let mut started_drag = false;

    let card_resp = card_frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Dedicated drag handle for per-level reordering.
                let (h_rect, h_resp) = ui.allocate_exact_size(vec2(14.0, 22.0), Sense::drag());
                let h_resp = if can_drag {
                    h_resp
                        .on_hover_cursor(CursorIcon::Grab)
                        .on_hover_text("Drag to reorder layer on this level")
                } else {
                    h_resp.on_hover_text("Open a level to reorder layers")
                };
                mv_canvas::icons::paint_icon(
                    ui.painter(),
                    h_rect.center(),
                    Icon::Drag,
                    13.0,
                    if can_drag && (h_resp.hovered() || is_dragging) {
                        t.ink_strong
                    } else {
                        t.faint
                    },
                );
                if can_drag && h_resp.drag_started_by(egui::PointerButton::Primary) {
                    started_drag = true;
                }
                drag_rect = Some(h_rect);

                render_kind_icon(ui, t, def.kind, !is_visible);

                let text_color = if !is_visible {
                    t.faint
                } else if is_selected {
                    t.ink_strong
                } else {
                    t.ink
                };
                ui.add(
                    egui::Label::new(RichText::new(&def.name).strong().color(text_color))
                        .truncate()
                        .selectable(false),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (icon, tooltip, color) = if is_visible {
                        (Icon::Eye, "Hide layer", t.muted)
                    } else {
                        (Icon::EyeOff, "Show layer", t.faint)
                    };
                    let button = egui::Button::new(icon.rich(ui.ctx(), 14.0, color)).frame(false);
                    let can_toggle = level_opt.is_some();
                    let resp = ui.add_enabled(can_toggle, button);
                    let resp = if can_toggle {
                        resp.on_hover_text(tooltip)
                    } else {
                        resp.on_disabled_hover_text("Open a level to toggle visibility")
                    };
                    eye_rect = Some(resp.rect);
                    if resp.clicked() {
                        toggle_visibility = true;
                    }
                });
            });
        })
        .response;

    if toggle_visibility {
        if let Some(lvl) = level_opt {
            actions.exec(ToggleLayerVisibilityCommand::new(lvl.id, def.id));
        }
    } else if !started_drag {
        // Clickable region excludes both the drag handle and the eye button.
        let click_min_x = drag_rect.map_or(card_resp.rect.min.x, |r| r.right() + 2.0);
        let click_max_x = eye_rect.map_or(card_resp.rect.max.x, |r| {
            (r.left() - 4.0).max(click_min_x)
        });
        let click_rect = Rect::from_min_max(
            Pos2::new(click_min_x, card_resp.rect.min.y),
            Pos2::new(click_max_x, card_resp.rect.max.y),
        );
        let row_resp = ui.interact(
            click_rect,
            ui.id().with(("layer_row", group_salt, def.id)),
            Sense::click(),
        );
        if row_resp.clicked() {
            actions.emit(EditorEvent::SetActiveLayer(Some(def.id)));
        }
        if row_resp.double_clicked() {
            actions.emit(EditorEvent::OpenDocument(DocKind::LayerDef(def.id)));
        }
    }

    ui.add_space(5.0);
    (card_resp.rect, started_drag)
}


/// Paints the same 22x22 SVG kind icon used by the Layers workspace list.
fn render_kind_icon(ui: &mut Ui, t: &Tokens, kind: LayerKind, dimmed: bool) {
    let (icon_rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    if !ui.is_rect_visible(icon_rect) {
        return;
    }

    let ppp = ui.ctx().pixels_per_point();
    let icon_rect = icon_rect.round_to_pixels(ppp);

    let mut color = layer_kind_color(kind);
    if dimmed {
        color = color.gamma_multiply(0.45);
    }

    let p = ui.painter();
    p.rect_filled(icon_rect, CornerRadius::ZERO, t.sunken);

    let svg_rect = icon_rect.shrink(3.0).round_to_pixels(ppp);
    if let Ok(TexturePoll::Ready { texture }) =
        egui::Image::new(layer_kind_svg(kind)).load_for_size(ui.ctx(), svg_rect.size())
    {
        p.image(
            texture.id,
            svg_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    }

    p.rect_stroke(
        icon_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
}
