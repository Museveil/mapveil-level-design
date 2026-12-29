//! Side-dock floating flyout renderer (kept for compatibility with iconic rail state).

use egui::{pos2, vec2, CornerRadius, CursorIcon, FontId, Id, Order, Rect, RichText, Sense};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};

use super::helpers::{panel_icon_for_id, panel_title_and_drag, render_panel_body};
use crate::features::editor::dock_layout::DockSlotLocation;
use crate::features::editor::shell_app::ShellApp;

/// Renders the `craft-libs`-style floating Flyout when a side dock is in iconic mode.
pub fn render_side_flyout(
    app: &mut ShellApp,
    ctx: &egui::Context,
    location: DockSlotLocation,
    rail_rect: Rect,
) {
    let (is_iconic, flyout_id, flyout_w) = match location {
        DockSlotLocation::Left => (
            app.dock_layout.left.iconic,
            app.dock_layout.left.flyout_panel.clone(),
            app.dock_layout.left.flyout_width,
        ),
        DockSlotLocation::Right => (
            app.dock_layout.right.iconic,
            app.dock_layout.right.flyout_panel.clone(),
            app.dock_layout.right.flyout_width,
        ),
        DockSlotLocation::Bottom => return,
    };
    if !is_iconic {
        return;
    }
    let Some(panel_id) = flyout_id else {
        return;
    };

    let t = Tokens::get(ctx);
    let w = flyout_w.clamp(220.0, 460.0);
    let h = rail_rect.height().max(200.0);
    let pos = match location {
        DockSlotLocation::Left => pos2(rail_rect.right(), rail_rect.top()),
        DockSlotLocation::Right => pos2((rail_rect.left() - w).max(0.0), rail_rect.top()),
        DockSlotLocation::Bottom => return,
    };

    let (title, _) = panel_title_and_drag(app, &panel_id);
    let mut close_flyout = false;
    let mut expand_col = false;
    let mut float_now = false;

    let resp = egui::Area::new(Id::new(("dock_flyout_area", location)))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(&t))
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.set_height(h);

                    // Flyout header
                    ui.allocate_ui_with_layout(
                        vec2(w, theme::TAB_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add_space(10.0);
                            paint_icon(
                                ui.painter(),
                                pos2(ui.cursor().min.x + 6.0, ui.max_rect().center().y),
                                panel_icon_for_id(&panel_id),
                                13.0,
                                t.accent_ink,
                            );
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new(title.to_uppercase())
                                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ctx)))
                                    .color(t.ink_strong),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(6.0);
                                    if ui
                                        .add(
                                            egui::Button::new(Icon::Close.rich(ctx, 12.0, t.muted))
                                                .frame(false),
                                        )
                                        .on_hover_text("Close flyout")
                                        .clicked()
                                    {
                                        close_flyout = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Expand.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Expand column")
                                        .clicked()
                                    {
                                        expand_col = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Window.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Float panel")
                                        .clicked()
                                    {
                                        float_now = true;
                                    }
                                },
                            );
                        },
                    );
                    let div_y = ui.min_rect().bottom() - 0.5;
                    ui.painter()
                        .hline(ui.max_rect().x_range(), div_y, t.hairline());

                    let body_rect = Rect::from_min_max(
                        pos2(ui.max_rect().left(), div_y + 0.5),
                        pos2(ui.max_rect().right(), ui.max_rect().bottom()),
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
                    body_ui.push_id(("flyout_panel_content", location, &panel_id), |ui| {
                        render_panel_body(app, ui, &panel_id);
                    });
                });
        });

    let flyout_rect = resp.response.rect;
    // Outer edge resize handle (`FlyoutResize` in craft-libs)
    let resize_x = if location == DockSlotLocation::Left {
        flyout_rect.right() - 4.0
    } else {
        flyout_rect.left()
    };
    let resize_rect = Rect::from_min_size(pos2(resize_x, flyout_rect.top()), vec2(6.0, h));
    let resize_resp = ctx.read_response(Id::new(("dock_flyout_resize", location)));
    let _ = resize_resp;
    egui::Area::new(Id::new(("dock_flyout_resize_area", location)))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(resize_rect.min)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_exact_size(resize_rect.size(), Sense::drag());
            if r.hovered() || r.dragged() {
                ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            if r.dragged_by(egui::PointerButton::Primary) {
                let dx = r.drag_delta().x;
                let signed_dx = if location == DockSlotLocation::Left {
                    dx
                } else {
                    -dx
                };
                match location {
                    DockSlotLocation::Left => {
                        app.dock_layout.left.flyout_width =
                            (app.dock_layout.left.flyout_width + signed_dx).clamp(220.0, 460.0);
                    }
                    DockSlotLocation::Right => {
                        app.dock_layout.right.flyout_width =
                            (app.dock_layout.right.flyout_width + signed_dx).clamp(220.0, 460.0);
                    }
                    DockSlotLocation::Bottom => {}
                }
            }
        });

    // Click outside both rail and flyout closes flyout
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            if !flyout_rect.contains(pos)
                && !rail_rect.contains(pos)
                && !egui::Popup::is_any_open(ctx)
            {
                close_flyout = true;
            }
        }
    }

    if expand_col {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    } else if float_now {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.flyout_panel = None,
            DockSlotLocation::Right => app.dock_layout.right.flyout_panel = None,
            DockSlotLocation::Bottom => {}
        }
        app.dock_layout
            .float_panel(&panel_id, [pos.x.max(24.0), pos.y.max(48.0)]);
    } else if close_flyout || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.flyout_panel = None,
            DockSlotLocation::Right => app.dock_layout.right.flyout_panel = None,
            DockSlotLocation::Bottom => {}
        }
    }
}
