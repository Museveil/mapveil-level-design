//! Collapsible bottom dock tray rendering.

use egui::{vec2, CursorIcon, Id, Panel, Rect, Sense, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::chevron;
use mv_ui_api::context::EditorCtx;

use super::geometry::{DockGroupGeometry, DockSlotGeometry};
use super::helpers::panel_title_and_drag;
use crate::features::editor::dock_layout::{BottomDockState, DockSlotLocation};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::dock_tabs::{
    craft_dock_tab, paint_craft_grip_ticks, paint_craft_header_bar,
};

/// Renders the collapsible bottom dock panel in the center column.
pub fn render_bottom_dock(app: &mut ShellApp, ui: &mut Ui) -> Option<DockSlotGeometry> {
    if app.dock_layout.bottom.panels.is_empty() {
        return None;
    }

    let t = Tokens::get(ui.ctx());
    let is_collapsed = app.dock_layout.bottom.collapsed;
    let available_height = ui.available_height();
    let max_height = BottomDockState::max_expanded_height(available_height);
    let min_height = BottomDockState::MIN_EXPANDED_HEIGHT.min(max_height);
    let desired_height = app
        .dock_layout
        .bottom
        .desired_expanded_height(available_height);

    let bar_id = Id::new("bottom_dock");
    if !is_collapsed {
        // `PanelState` is a rendering cache. It can be stale after a collapse
        // or after the window was resized, so normalise it before showing the
        // panel instead of trusting an old full-height rect.
        if let Some(mut state) = egui::panel::PanelState::load(ui.ctx(), bar_id) {
            let stored_height = state.outer_rect.height();
            let collapsed = BottomDockState::COLLAPSED_HEIGHT + 2.0;
            if stored_height < collapsed || stored_height > max_height + 0.5 {
                state.outer_rect.min.y = state.outer_rect.max.y - desired_height;
                ui.ctx().data_mut(|d| d.insert_persisted(bar_id, state));
            }
        }
    }

    let panel = if is_collapsed {
        Panel::bottom("bottom_dock")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(BottomDockState::COLLAPSED_HEIGHT)
    } else {
        Panel::bottom("bottom_dock")
            .resizable(true)
            .show_separator_line(false)
            .default_size(desired_height)
            .min_size(min_height)
            .max_size(max_height)
    };

    let pre_available_rect = ui.available_rect_before_wrap();
    let response = panel
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .inner_margin(egui::Margin::ZERO),
        )
        .show(ui, |ui| {
            let panel_height = ui.max_rect().height();
            let max_content_w = pre_available_rect
                .width()
                .min(ui.available_width())
                .max(0.0);
            // Header bar
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut tab_rects = Vec::new();
            let bar_rect = Rect::from_min_size(
                ui.cursor().min,
                vec2(max_content_w, BottomDockState::COLLAPSED_HEIGHT),
            );
            paint_craft_header_bar(ui, &t, bar_rect);
            let mut header_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            header_ui.set_clip_rect(bar_rect.intersect(ui.clip_rect()));
            header_ui.set_max_width(bar_rect.width());
            {
                let ui = &mut header_ui;
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 0.0;

                let chev = chevron(ui, !is_collapsed, t.muted);
                if chev.clicked() {
                    app.dock_layout.bottom.toggle_collapsed();
                }
                ui.add_space(2.0);

                let panels = app.dock_layout.bottom.panels.clone();
                let active = app.dock_layout.bottom.active.clone();

                for (idx, panel_id) in panels.iter().enumerate() {
                    let is_selected = active.as_ref() == Some(panel_id);
                    let (title, can_drag) = panel_title_and_drag(app, panel_id);
                    let tab_w = (title.chars().count() as f32 * 7.5 + 28.0).clamp(72.0, 140.0);

                    let btn = craft_dock_tab(
                        ui,
                        &t,
                        Id::new(("bottom_dock_tab", panel_id)),
                        &title,
                        is_selected && !is_collapsed,
                        if can_drag {
                            CursorIcon::Grab
                        } else {
                            CursorIcon::PointingHand
                        },
                        t.panel,
                        tab_w,
                        idx == 0,
                    );
                    tab_rects.push((panel_id.clone(), btn.rect));
                    if can_drag && btn.drag_started_by(egui::PointerButton::Primary) {
                        app.dock_layout.start_drag(panel_id.clone());
                    }
                    if btn.clicked() {
                        if is_selected {
                            // Clicking active tab toggles collapse
                            app.dock_layout.bottom.toggle_collapsed();
                        } else {
                            // Clicking inactive tab selects it and expands
                            app.dock_layout.bottom.active = Some(panel_id.clone());
                            app.dock_layout.bottom.collapsed = false;
                        }
                    }

                    // Context menu to move dock (only when `can_dragable` + scope match)
                    if can_drag {
                        let dock_items = [
                            MenuItem::action(
                                DockSlotLocation::Left,
                                "Move to Left Dock",
                                Icon::ChevronLeft,
                            ),
                            MenuItem::action(
                                DockSlotLocation::Right,
                                "Move to Right Dock",
                                Icon::ChevronRight,
                            ),
                        ];
                        if let Some(target) =
                            show_context_menu(ui, MenuAnchor::context_menu(&btn), &dock_items)
                        {
                            app.dock_layout.move_panel(panel_id, target);
                        }
                    }
                }

                let rem_w = ui.available_width();
                if rem_w > 0.0 {
                    let (grip_r, _) = ui.allocate_exact_size(
                        vec2(rem_w, BottomDockState::COLLAPSED_HEIGHT),
                        Sense::hover(),
                    );
                    paint_craft_grip_ticks(ui, &t, grip_r);
                }
            }
            ui.advance_cursor_after_rect(bar_rect);

            // Content (only if expanded): lock width and clip so wide children such as
            // `ProjectPanel`/`egui_ltreeview` can never widen `Panel::bottom`'s outer rect
            // into neighboring side docks.
            if !is_collapsed {
                ui.spacing_mut().item_spacing.y = 0.0;
                let body_h = (panel_height - BottomDockState::COLLAPSED_HEIGHT).max(0.0);
                let body_rect = Rect::from_min_size(ui.cursor().min, vec2(max_content_w, body_h));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(body_rect.intersect(ui.clip_rect()));
                child.set_max_width(body_rect.width());
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(theme::PANEL_PAD, 8))
                    .show(&mut child, |ui| {
                        // Use the panel's actual height rather than the
                        // remembered height so the console can grow while the
                        // user drags the divider.
                        ui.set_max_height((body_h - 16.0).max(0.0));
                        if let Some(active_id) = app.dock_layout.bottom.active.clone() {
                            if let Some(panel) = app.registry.find_panel_mut(&active_id) {
                                let mut cx = EditorCtx::new(
                                    &app.project,
                                    &app.undo_stack,
                                    &app.session,
                                    &mut app.events,
                                    &mut app.pending_commands,
                                    &*app.assets,
                                );
                                panel.ui(ui, &mut cx);
                            }
                        }
                    });
                ui.advance_cursor_after_rect(body_rect);
            }

            tab_rects
        });

    let slot_rect = response.response.rect.intersect(pre_available_rect);
    let border_painter = ui
        .ctx()
        .layer_painter(response.response.layer_id)
        .with_clip_rect(pre_available_rect);
    border_painter.rect_stroke(
        slot_rect,
        egui::CornerRadius::ZERO,
        t.outline(),
        egui::StrokeKind::Inside,
    );
    let tab_strip_rect = Rect::from_min_size(
        slot_rect.min,
        egui::vec2(slot_rect.width(), BottomDockState::COLLAPSED_HEIGHT),
    );
    let tab_rects = response.inner;

    // Update remembered expanded height, clamped to the current window.
    if !is_collapsed {
        let actual_height = response.response.rect.height();
        app.dock_layout.bottom.height = actual_height.clamp(min_height, max_height);
    }

    let groups = vec![DockGroupGeometry {
        rect: slot_rect,
        tab_strip_rect,
        tab_rects: tab_rects.clone(),
    }];
    Some(DockSlotGeometry {
        slot_rect,
        tab_strip_rect,
        tab_rects,
        groups,
    })
}
