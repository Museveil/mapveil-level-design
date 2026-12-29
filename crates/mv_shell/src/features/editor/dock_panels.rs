//! Panel dock rendering for side slots and collapsible bottom tray.

mod bottom;
mod drag_drop;
mod flyout;
mod geometry;
mod helpers;
mod side_chrome;

use egui::{pos2, vec2, CursorIcon, Id, Rect, Sense, Stroke, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::chevron;
use mv_ui_api::view::PanelId;

pub use bottom::render_bottom_dock;
pub use drag_drop::handle_drag_and_drop;
pub use flyout::render_side_flyout;
pub use geometry::{DockGeometry, DockGroupGeometry, DockSlotGeometry};
pub use helpers::panel_icon_for_id;
pub(super) use helpers::{panel_title_and_drag, render_panel_body};
use side_chrome::{render_column_bar, render_iconic_rail, render_inline_column_controls};

use crate::features::editor::dock_layout::{DockSlotLocation, MIN_GROUP_HEIGHT};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::dock_tabs::{
    craft_dock_tab, paint_craft_grip_ticks, paint_craft_header_bar, DOCK_TAB_HEADER_HEIGHT,
};

/// Re-export of the improved isolated floating panel renderer.
pub use super::floating_panels::render_floating_panels;

#[derive(Clone, PartialEq)]
pub(super) enum TabMenuAction {
    MoveTo(DockSlotLocation),
    MoveToTop,
    MoveToBottom,
    MergeGroups,
    FloatPanel,
    CollapseToIcons,
    ClosePanel,
}

#[derive(Clone, PartialEq)]
pub(super) enum ColumnMenuAction {
    ToggleIconic,
    MergeGroups,
    RestorePanel(PanelId),
    ResetLayout,
}

/// Renders a side dock slot (`Left` or `Right`), supporting `craft-libs` Iconic Rail,
/// `ColumnBar` collapse/menu, stacked vertical groups with splitters, and floating/closing.
pub fn render_dock_slot(
    app: &mut ShellApp,
    ui: &mut Ui,
    location: DockSlotLocation,
) -> DockSlotGeometry {
    let t = Tokens::get(ui.ctx());
    let slot_rect = ui.max_rect();

    match location {
        DockSlotLocation::Left => app.dock_layout.left.sync_groups(),
        DockSlotLocation::Right => app.dock_layout.right.sync_groups(),
        DockSlotLocation::Bottom => {}
    }

    let is_iconic = match location {
        DockSlotLocation::Left => app.dock_layout.left.iconic,
        DockSlotLocation::Right => app.dock_layout.right.iconic,
        DockSlotLocation::Bottom => false,
    };

    if is_iconic {
        render_column_bar(app, ui, &t, location, true);
        render_iconic_rail(app, ui, &t, location);
        return DockSlotGeometry {
            slot_rect,
            tab_strip_rect: Rect::NOTHING,
            tab_rects: Vec::new(),
            groups: Vec::new(),
        };
    }

    let groups = match location {
        DockSlotLocation::Left => app.dock_layout.left.groups.clone(),
        DockSlotLocation::Right => app.dock_layout.right.groups.clone(),
        DockSlotLocation::Bottom => {
            return DockSlotGeometry {
                slot_rect,
                tab_strip_rect: Rect::NOTHING,
                tab_rects: Vec::new(),
                groups: Vec::new(),
            }
        }
    };

    let mut all_tab_rects = Vec::new();
    let mut group_geometries = Vec::new();
    let mut first_tab_strip = Rect::from_min_size(
        pos2(slot_rect.min.x, ui.cursor().min.y),
        vec2(slot_rect.width(), theme::TAB_H),
    );
    let group_count = groups.len();
    let last_expanded_idx = groups.iter().rposition(|g| !g.collapsed);
    let mut move_to_group_req: Option<(PanelId, usize)> = None;
    let mut merge_groups_req = false;
    let mut toggle_iconic_req = false;
    let mut float_target: Option<(PanelId, [f32; 2])> = None;
    let mut close_target: Option<PanelId> = None;
    let mut move_target: Option<(PanelId, DockSlotLocation)> = None;

    for (g_idx, grp) in groups.iter().enumerate() {
        let strip_top = ui.cursor().min.y;
        let tab_strip_rect = Rect::from_min_size(
            pos2(slot_rect.min.x, strip_top),
            vec2(slot_rect.width(), DOCK_TAB_HEADER_HEIGHT),
        );
        if g_idx == 0 {
            first_tab_strip = tab_strip_rect;
        }
        paint_craft_header_bar(ui, &t, tab_strip_rect);

        // Full-width craft-libs DockGroup header: flush tabs + grip ticks + column/group controls
        let group_tabs = ui
            .allocate_ui_with_layout(
                vec2(ui.available_width(), DOCK_TAB_HEADER_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let mut rects = Vec::new();
                    let show_col_controls = g_idx == 0;
                    let right_controls_w = if show_col_controls { 48.0 } else { 0.0 };
                    let left_chevron_w = if group_count > 1 { 22.0 } else { 0.0 };
                    let tabs_budget =
                        (ui.available_width() - right_controls_w - left_chevron_w).max(64.0);
                    let tab_width =
                        (tabs_budget / grp.panels.len().max(1) as f32).clamp(56.0, 132.0);

                    if group_count > 1 {
                        let chev = chevron(ui, !grp.collapsed, t.muted);
                        if chev.clicked() {
                            let slot = match location {
                                DockSlotLocation::Left => &mut app.dock_layout.left,
                                DockSlotLocation::Right => &mut app.dock_layout.right,
                                DockSlotLocation::Bottom => unreachable!(),
                            };
                            if let Some(g) = slot.groups.get_mut(g_idx) {
                                g.collapsed = !g.collapsed;
                            }
                        }
                    }
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (t_idx, panel_id) in grp.panels.iter().enumerate() {
                        let is_selected = grp.active.as_ref() == Some(panel_id);
                        let (title, can_drag) = panel_title_and_drag(app, panel_id);
                        let btn = craft_dock_tab(
                            ui,
                            &t,
                            Id::new(("dock_slot_tab", location, g_idx, panel_id)),
                            &title,
                            is_selected && !grp.collapsed,
                            if can_drag {
                                CursorIcon::Grab
                            } else {
                                CursorIcon::PointingHand
                            },
                            t.panel,
                            tab_width,
                            t_idx == 0 && group_count > 1,
                        );
                        rects.push((panel_id.clone(), btn.rect));

                        if can_drag && btn.drag_started_by(egui::PointerButton::Primary) {
                            app.dock_layout.start_drag(panel_id.clone());
                        }
                        if btn.clicked() {
                            let slot = match location {
                                DockSlotLocation::Left => &mut app.dock_layout.left,
                                DockSlotLocation::Right => &mut app.dock_layout.right,
                                DockSlotLocation::Bottom => unreachable!(),
                            };
                            if let Some(g) = slot.groups.get_mut(g_idx) {
                                g.set_active(panel_id.clone());
                                g.collapsed = false;
                            }
                            slot.active = Some(panel_id.clone());
                        }

                        if can_drag {
                            let mut items = Vec::new();
                            if location != DockSlotLocation::Left {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Left),
                                    "Move to Left Dock",
                                    Icon::ChevronLeft,
                                ));
                            }
                            if location != DockSlotLocation::Right {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Right),
                                    "Move to Right Dock",
                                    Icon::ChevronRight,
                                ));
                            }
                            if location != DockSlotLocation::Bottom {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Bottom),
                                    "Move to Bottom Dock",
                                    Icon::ChevronDown,
                                ));
                            }
                            let can_move_top = grp.panels.len() > 1 || g_idx > 0;
                            let can_move_bottom = grp.panels.len() > 1 || g_idx + 1 < group_count;
                            if can_move_top || can_move_bottom || group_count > 1 {
                                items.push(MenuItem::separator());
                            }
                            if can_move_top {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveToTop,
                                    "Move to Top",
                                    Icon::ChevronUp,
                                ));
                            }
                            if can_move_bottom {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveToBottom,
                                    "Move to Bottom",
                                    Icon::ChevronDown,
                                ));
                            }
                            if group_count > 1 {
                                items.push(MenuItem::action(
                                    TabMenuAction::MergeGroups,
                                    "Merge Stacked Groups",
                                    Icon::Layer,
                                ));
                            }
                            items.push(MenuItem::separator());
                            items.push(MenuItem::action(
                                TabMenuAction::FloatPanel,
                                "Float Panel",
                                Icon::Window,
                            ));
                            items.push(MenuItem::action(
                                TabMenuAction::CollapseToIcons,
                                "Collapse to Icons",
                                Icon::Collapse,
                            ));
                            items.push(MenuItem::destructive(
                                TabMenuAction::ClosePanel,
                                "Close Panel",
                                Icon::Close,
                            ));

                            if let Some(action) =
                                show_context_menu(ui, MenuAnchor::context_menu(&btn), &items)
                            {
                                match action {
                                    TabMenuAction::MoveTo(loc) => {
                                        move_target = Some((panel_id.clone(), loc));
                                    }
                                    TabMenuAction::MoveToTop => {
                                        move_to_group_req = Some((panel_id.clone(), 0));
                                    }
                                    TabMenuAction::MoveToBottom => {
                                        move_to_group_req = Some((panel_id.clone(), group_count));
                                    }
                                    TabMenuAction::MergeGroups => {
                                        merge_groups_req = true;
                                    }
                                    TabMenuAction::FloatPanel => {
                                        let p = btn.rect.center();
                                        float_target = Some((
                                            panel_id.clone(),
                                            [(p.x - 140.0).max(24.0), (p.y + 12.0).max(48.0)],
                                        ));
                                    }
                                    TabMenuAction::CollapseToIcons => {
                                        toggle_iconic_req = true;
                                    }
                                    TabMenuAction::ClosePanel => {
                                        close_target = Some(panel_id.clone());
                                    }
                                }
                            }
                        }
                    }

                    // Grip ticks in remaining header room + right-aligned column controls
                    let rem_w = (ui.available_width() - right_controls_w).max(0.0);
                    if rem_w > 0.0 {
                        let (grip_r, _) = ui.allocate_exact_size(
                            vec2(rem_w, DOCK_TAB_HEADER_HEIGHT),
                            Sense::hover(),
                        );
                        paint_craft_grip_ticks(ui, &t, grip_r);
                    }
                    if show_col_controls {
                        render_inline_column_controls(app, ui, &t, location);
                    }
                    rects
                },
            )
            .inner;
        all_tab_rects.extend(group_tabs.iter().cloned());

        let mut group_bottom = tab_strip_rect.bottom();

        // Group body
        if !grp.collapsed {
            let active_panel = match location {
                DockSlotLocation::Left => app
                    .dock_layout
                    .left
                    .groups
                    .get(g_idx)
                    .and_then(|g| g.active.clone()),
                DockSlotLocation::Right => app
                    .dock_layout
                    .right
                    .groups
                    .get(g_idx)
                    .and_then(|g| g.active.clone()),
                DockSlotLocation::Bottom => None,
            };

            let is_fill_group = Some(g_idx) == last_expanded_idx;
            let remaining_h = ui.available_height().max(MIN_GROUP_HEIGHT);
            let body_h = if is_fill_group {
                remaining_h
            } else {
                let max_h = (remaining_h - MIN_GROUP_HEIGHT).max(MIN_GROUP_HEIGHT);
                grp.height.clamp(MIN_GROUP_HEIGHT, max_h)
            };
            group_bottom = tab_strip_rect.bottom() + body_h;

            if let Some(active_id) = active_panel {
                let body_rect = Rect::from_min_size(
                    pos2(slot_rect.min.x, tab_strip_rect.bottom()),
                    vec2(ui.available_width(), body_h),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                child.set_clip_rect(body_rect.intersect(ui.clip_rect()));
                child.set_min_height(body_h);
                child.set_max_height(body_h);
                render_panel_body(app, &mut child, &active_id);
                ui.advance_cursor_after_rect(body_rect);
            }

            // Draggable horizontal splitter between stacked groups
            if g_idx + 1 < group_count && !is_fill_group {
                let (sep_rect, sep_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::drag());
                let active_sep = sep_resp.hovered() || sep_resp.dragged();
                if active_sep {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }
                ui.painter().hline(
                    sep_rect.x_range(),
                    sep_rect.center().y,
                    if active_sep {
                        Stroke::new(1.5, t.accent)
                    } else {
                        t.outline()
                    },
                );
                if sep_resp.dragged_by(egui::PointerButton::Primary) {
                    let dy = sep_resp.drag_delta().y;
                    let slot = match location {
                        DockSlotLocation::Left => &mut app.dock_layout.left,
                        DockSlotLocation::Right => &mut app.dock_layout.right,
                        DockSlotLocation::Bottom => unreachable!(),
                    };
                    if let Some(g) = slot.groups.get_mut(g_idx) {
                        g.height = (g.height + dy).max(MIN_GROUP_HEIGHT);
                    }
                }
            }
        }

        group_geometries.push(DockGroupGeometry {
            rect: Rect::from_min_max(
                pos2(slot_rect.min.x, strip_top),
                pos2(slot_rect.max.x, group_bottom),
            ),
            tab_strip_rect,
            tab_rects: group_tabs,
        });
    }

    if let Some((pid, target)) = move_target {
        app.dock_layout.move_panel(&pid, target);
    }
    if let Some((pid, target_group_idx)) = move_to_group_req {
        match location {
            DockSlotLocation::Left => app
                .dock_layout
                .left
                .insert_panel_as_new_group(pid, target_group_idx),
            DockSlotLocation::Right => app
                .dock_layout
                .right
                .insert_panel_as_new_group(pid, target_group_idx),
            DockSlotLocation::Bottom => {}
        }
    }
    if merge_groups_req {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
            DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
            DockSlotLocation::Bottom => {}
        }
    }
    if toggle_iconic_req {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }
    if let Some((pid, pos)) = float_target {
        app.dock_layout.float_panel(&pid, pos);
    }
    if let Some(pid) = close_target {
        app.dock_layout.close_panel(&pid);
    }

    DockSlotGeometry {
        slot_rect,
        tab_strip_rect: first_tab_strip,
        tab_rects: all_tab_rects,
        groups: group_geometries,
    }
}
