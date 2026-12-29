//! Lightweight in-app floating panel groups (`egui::Area`).
//!
//! Renders detached dock panels with explicit `new_child` + `clip_rect` bounds,
//! form style tokens, bring-to-front on click, multi-tab switching, drag/resize,
//! and full persistence across layer and workspace switches.

use egui::{pos2, vec2, CornerRadius, CursorIcon, FontId, Id, Order, Rect, RichText, Sense};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_ui_api::view::PanelId;

use super::dock_layout::DockSlotLocation;
use super::dock_panels::{panel_icon_for_id, panel_title_and_drag, render_panel_body};
use super::shell_app::ShellApp;

/// Renders all detached floating panel groups.
///
/// When `modal_open` is `true`, floating panels remain visible behind the modal
/// backdrop but are disabled (`add_enabled_ui(false)`) per `WORKSPACE_STANDARDS.md` Section 8.
pub fn render_floating_panels(app: &mut ShellApp, ctx: &egui::Context, modal_open: bool) {
    let float_count = app.dock_layout.floating.len();
    if float_count == 0 {
        return;
    }

    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let mut dock_back: Option<(PanelId, DockSlotLocation)> = None;
    let mut bring_to_top: Option<egui::LayerId> = None;

    for idx in 0..float_count {
        let Some(mut fg) = app.dock_layout.floating.get(idx).cloned() else {
            continue;
        };
        let active_id = fg
            .active
            .clone()
            .or_else(|| fg.panels.first().cloned())
            .unwrap_or_else(|| PanelId::new("project"));
        let w = fg.size[0].clamp(220.0, (screen.width() - 32.0).max(220.0));
        let h = fg.size[1].clamp(180.0, (screen.height() - 48.0).max(180.0));
        let x = fg
            .pos[0]
            .clamp(screen.left(), (screen.right() - w).max(screen.left()));
        let y = fg
            .pos[1]
            .clamp(screen.top(), (screen.bottom() - h).max(screen.top()));

        let area_resp = egui::Area::new(Id::new(("floating_panel_group", fg.id)))
            .order(Order::Middle)
            .fade_in(false)
            .fixed_pos(pos2(x, y))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal_open, |ui| {
                    egui::Frame::new()
                        .fill(t.panel)
                        .stroke(t.outline())
                        .corner_radius(CornerRadius::ZERO)
                        .shadow(theme::shadow(&t))
                        .show(ui, |ui| {
                            let win_rect =
                                Rect::from_min_size(ui.cursor().min, vec2(w, h));
                            ui.set_min_size(vec2(w, h));
                            ui.set_max_size(vec2(w, h));

                            // 1. Draggable header / tab bar
                            let hdr_rect = Rect::from_min_size(
                                win_rect.min,
                                vec2(w, theme::TAB_H),
                            );
                            ui.painter()
                                .rect_filled(hdr_rect, CornerRadius::ZERO, t.bg);
                            ui.painter().hline(
                                hdr_rect.x_range(),
                                hdr_rect.bottom() - 0.5,
                                t.hairline(),
                            );

                            let mut drag_rect = hdr_rect;
                            drag_rect.max.x = (drag_rect.max.x - 52.0).max(drag_rect.min.x);
                            if drag_rect.width() > 4.0 && fg.panels.len() <= 1 {
                                let hdr_resp = ui.interact(
                                    drag_rect,
                                    Id::new(("floating_panel_hdr_drag", fg.id)),
                                    Sense::drag(),
                                );
                                if hdr_resp.hovered() || hdr_resp.dragged() {
                                    ctx.set_cursor_icon(if hdr_resp.dragged() {
                                        CursorIcon::Grabbing
                                    } else {
                                        CursorIcon::Grab
                                    });
                                }
                                if hdr_resp.dragged_by(egui::PointerButton::Primary) {
                                    let d = hdr_resp.drag_delta();
                                    fg.pos[0] += d.x;
                                    fg.pos[1] += d.y;
                                }
                            }

                            let mut hdr_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(hdr_rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            hdr_ui.set_clip_rect(hdr_rect);
                            hdr_ui.add_space(8.0);
                            if fg.panels.len() <= 1 {
                                paint_icon(
                                    hdr_ui.painter(),
                                    pos2(hdr_ui.cursor().min.x + 6.0, hdr_rect.center().y),
                                    panel_icon_for_id(&active_id),
                                    12.0,
                                    t.accent_ink,
                                );
                                hdr_ui.add_space(16.0);
                                let (title, _) = panel_title_and_drag(app, &active_id);
                                hdr_ui.add(
                                    egui::Label::new(
                                        RichText::new(title.to_uppercase())
                                            .font(FontId::new(
                                                theme::HUD_SIZE,
                                                theme::mono_bold_for(ctx),
                                            ))
                                            .color(t.ink_strong),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            } else {
                                for pid in &fg.panels {
                                    let is_act = *pid == active_id;
                                    let (title, _) = panel_title_and_drag(app, pid);
                                    let btn = egui::Button::new(
                                        RichText::new(title.to_uppercase())
                                            .font(FontId::new(
                                                theme::HUD_SIZE,
                                                theme::mono_bold_for(ctx),
                                            ))
                                            .color(if is_act { t.ink_strong } else { t.muted }),
                                    )
                                    .fill(if is_act { t.panel } else { t.bg })
                                    .stroke(if is_act {
                                        egui::Stroke::new(1.0, t.accent)
                                    } else {
                                        egui::Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::ZERO);
                                    if hdr_ui.add(btn).clicked() {
                                        fg.active = Some(pid.clone());
                                    }
                                }
                            }

                            hdr_ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(6.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Close.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Close floating (dock back)")
                                        .clicked()
                                    {
                                        dock_back = Some((active_id.clone(), fg.return_slot));
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Collapse.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Dock back")
                                        .clicked()
                                    {
                                        dock_back = Some((active_id.clone(), fg.return_slot));
                                    }
                                },
                            );

                            // 2. Strictly bounded & clipped body container so every panel
                            // (`Inspector`, `Layers`, `Entities`, `Tileset`/`Auto`/`IntGrid`/`Parallax`,
                            // `Project`, `Console`) renders identically to when docked.
                            let body_rect = Rect::from_min_max(
                                pos2(win_rect.left(), hdr_rect.bottom()),
                                pos2(win_rect.right(), win_rect.bottom() - 4.0),
                            );
                            let mut body_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(body_rect)
                                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
                            );
                            body_ui.set_clip_rect(body_rect);
                            body_ui.set_min_size(body_rect.size());
                            body_ui.set_max_size(body_rect.size());
                            theme::apply_form_style(&mut body_ui, &t);
                            body_ui.push_id(
                                ("floating_panel_content", fg.id, &active_id),
                                |ui| {
                                    render_panel_body(app, ui, &active_id);
                                },
                            );

                            // 3. Bottom-right resize grip
                            let grip_rect = Rect::from_min_size(
                                pos2(win_rect.right() - 14.0, win_rect.bottom() - 14.0),
                                vec2(14.0, 14.0),
                            );
                            let grip_resp = ui.interact(
                                grip_rect,
                                Id::new(("floating_panel_resize", fg.id)),
                                Sense::drag(),
                            );
                            if grip_resp.hovered() || grip_resp.dragged() {
                                ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                            }
                            if grip_resp.dragged_by(egui::PointerButton::Primary) {
                                let d = grip_resp.drag_delta();
                                fg.size[0] = (fg.size[0] + d.x).max(220.0);
                                fg.size[1] = (fg.size[1] + d.y).max(180.0);
                            }
                            ui.painter().line_segment(
                                [
                                    pos2(grip_rect.left() + 4.0, grip_rect.bottom() - 2.0),
                                    pos2(grip_rect.right() - 2.0, grip_rect.top() + 4.0),
                                ],
                                t.hairline(),
                            );
                            ui.painter().line_segment(
                                [
                                    pos2(grip_rect.left() + 9.0, grip_rect.bottom() - 2.0),
                                    pos2(grip_rect.right() - 2.0, grip_rect.top() + 9.0),
                                ],
                                t.hairline(),
                            );
                        });
                });
            });

        if !modal_open && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if area_resp.response.rect.contains(pos) {
                    bring_to_top = Some(area_resp.response.layer_id);
                }
            }
        }

        if let Some(slot_fg) = app.dock_layout.floating.get_mut(idx) {
            slot_fg.pos = fg.pos;
            slot_fg.size = fg.size;
            slot_fg.active = fg.active;
        }
    }

    if let Some(layer_id) = bring_to_top {
        ctx.move_to_top(layer_id);
    }
    if let Some((pid, loc)) = dock_back {
        app.dock_layout.move_panel(&pid, loc);
    }
}
