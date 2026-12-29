//! Inline column controls, column bar, and iconic rail for side docks.

use egui::{pos2, vec2, CornerRadius, CursorIcon, Id, Rect, Sense, Ui};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::Tokens;

use super::helpers::{panel_icon_for_id, panel_title_and_drag};
use super::{ColumnMenuAction, TabMenuAction};
use crate::features::editor::dock_layout::{DockSlotLocation, ICONIC_RAIL_WIDTH};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::dock_tabs::DOCK_TAB_HEADER_HEIGHT;

/// Renders the inline collapse-to-icons chevron and `⋮` column menu inside the top group header.
pub(super) fn render_inline_column_controls(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    location: DockSlotLocation,
) {
    let arrow_icon = match location {
        DockSlotLocation::Left => Icon::ChevronLeft,
        DockSlotLocation::Right => Icon::ChevronRight,
        DockSlotLocation::Bottom => Icon::ChevronDown,
    };
    let (arrow_rect, arrow_resp) =
        ui.allocate_exact_size(vec2(24.0, DOCK_TAB_HEADER_HEIGHT), Sense::click());
    let arrow_resp = arrow_resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Collapse to icons");
    if arrow_resp.hovered() {
        ui.painter()
            .rect_filled(arrow_rect, CornerRadius::ZERO, t.bg);
    }
    paint_icon(
        ui.painter(),
        arrow_rect.center(),
        arrow_icon,
        12.0,
        if arrow_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );
    if arrow_resp.clicked() {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }

    let (menu_rect, menu_resp) =
        ui.allocate_exact_size(vec2(24.0, DOCK_TAB_HEADER_HEIGHT), Sense::click());
    let menu_resp = menu_resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Column options");
    if menu_resp.hovered() {
        ui.painter()
            .rect_filled(menu_rect, CornerRadius::ZERO, t.bg);
    }
    paint_icon(
        ui.painter(),
        menu_rect.center(),
        Icon::DotsThreeVertical,
        12.0,
        if menu_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );

    let group_len = match location {
        DockSlotLocation::Left => app.dock_layout.left.groups.len(),
        DockSlotLocation::Right => app.dock_layout.right.groups.len(),
        DockSlotLocation::Bottom => 1,
    };
    let mut items = vec![MenuItem::action(
        ColumnMenuAction::ToggleIconic,
        "Collapse to Icons",
        Icon::Collapse,
    )];
    if group_len > 1 {
        items.push(MenuItem::action(
            ColumnMenuAction::MergeGroups,
            "Merge Stacked Groups",
            Icon::Layer,
        ));
    }
    if !app.dock_layout.closed_panels.is_empty() {
        let restore_items: Vec<MenuItem<ColumnMenuAction>> = app
            .dock_layout
            .closed_panels
            .iter()
            .map(|pid| {
                let (title, _) = panel_title_and_drag(app, pid);
                MenuItem::action(
                    ColumnMenuAction::RestorePanel(pid.clone()),
                    title,
                    panel_icon_for_id(pid),
                )
            })
            .collect();
        items.push(MenuItem::submenu(
            ColumnMenuAction::ToggleIconic,
            "Restore Closed Panel",
            Icon::Add,
            restore_items,
        ));
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::action(
        ColumnMenuAction::ResetLayout,
        "Reset Dock Layout",
        Icon::Reset,
    ));

    if let Some(action) = show_context_menu(ui, MenuAnchor::button(&menu_resp), &items) {
        match action {
            ColumnMenuAction::ToggleIconic => match location {
                DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                DockSlotLocation::Bottom => {}
            },
            ColumnMenuAction::MergeGroups => match location {
                DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
                DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
                DockSlotLocation::Bottom => {}
            },
            ColumnMenuAction::RestorePanel(pid) => {
                app.dock_layout.restore_panel(&pid, location);
            }
            ColumnMenuAction::ResetLayout => {
                app.dock_layout.reset_default();
            }
        }
    }
}

pub(super) fn render_column_bar(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    location: DockSlotLocation,
    is_iconic: bool,
) {
    let bar_h = DOCK_TAB_HEADER_HEIGHT;
    let (bar_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bar_h), Sense::hover());
    ui.painter().rect_filled(bar_rect, CornerRadius::ZERO, t.bg);
    ui.painter()
        .hline(bar_rect.x_range(), bar_rect.bottom() - 0.5, t.hairline());

    let arrow_icon = match (location, is_iconic) {
        (DockSlotLocation::Left, false) => Icon::ChevronLeft,
        (DockSlotLocation::Left, true) => Icon::ChevronRight,
        (DockSlotLocation::Right, false) => Icon::ChevronRight,
        (DockSlotLocation::Right, true) => Icon::ChevronLeft,
        (DockSlotLocation::Bottom, _) => Icon::ChevronDown,
    };
    let arrow_tip = if is_iconic {
        "Expand panel column"
    } else {
        "Collapse to icons"
    };

    let arrow_rect = Rect::from_center_size(
        pos2(bar_rect.left() + 14.0, bar_rect.center().y),
        vec2(20.0, 20.0),
    );
    let arrow_resp = ui
        .interact(
            arrow_rect,
            Id::new(("dock_col_arrow", location)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(arrow_tip);
    if arrow_resp.hovered() {
        ui.painter()
            .rect_filled(arrow_rect, CornerRadius::ZERO, t.sunken);
    }
    paint_icon(
        ui.painter(),
        arrow_rect.center(),
        arrow_icon,
        12.0,
        if arrow_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );
    if arrow_resp.clicked() {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }

    if !is_iconic {
        let menu_rect = Rect::from_center_size(
            pos2(bar_rect.right() - 14.0, bar_rect.center().y),
            vec2(20.0, 20.0),
        );
        let menu_resp = ui
            .interact(
                menu_rect,
                Id::new(("dock_col_menu", location)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Column options");
        if menu_resp.hovered() {
            ui.painter()
                .rect_filled(menu_rect, CornerRadius::ZERO, t.sunken);
        }
        paint_icon(
            ui.painter(),
            menu_rect.center(),
            Icon::DotsThreeVertical,
            12.0,
            if menu_resp.hovered() {
                t.ink_strong
            } else {
                t.muted
            },
        );

        let group_len = match location {
            DockSlotLocation::Left => app.dock_layout.left.groups.len(),
            DockSlotLocation::Right => app.dock_layout.right.groups.len(),
            DockSlotLocation::Bottom => 1,
        };
        let mut items = vec![MenuItem::action(
            ColumnMenuAction::ToggleIconic,
            "Collapse to Icons",
            Icon::Collapse,
        )];
        if group_len > 1 {
            items.push(MenuItem::action(
                ColumnMenuAction::MergeGroups,
                "Merge Stacked Groups",
                Icon::Layer,
            ));
        }
        if !app.dock_layout.closed_panels.is_empty() {
            let restore_items: Vec<MenuItem<ColumnMenuAction>> = app
                .dock_layout
                .closed_panels
                .iter()
                .map(|pid| {
                    let (title, _) = panel_title_and_drag(app, pid);
                    MenuItem::action(
                        ColumnMenuAction::RestorePanel(pid.clone()),
                        title,
                        panel_icon_for_id(pid),
                    )
                })
                .collect();
            items.push(MenuItem::submenu(
                ColumnMenuAction::ToggleIconic,
                "Restore Closed Panel",
                Icon::Add,
                restore_items,
            ));
        }
        items.push(MenuItem::separator());
        items.push(MenuItem::action(
            ColumnMenuAction::ResetLayout,
            "Reset Dock Layout",
            Icon::Reset,
        ));

        if let Some(action) = show_context_menu(ui, MenuAnchor::button(&menu_resp), &items) {
            match action {
                ColumnMenuAction::ToggleIconic => match location {
                    DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                    DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                    DockSlotLocation::Bottom => {}
                },
                ColumnMenuAction::MergeGroups => match location {
                    DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
                    DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
                    DockSlotLocation::Bottom => {}
                },
                ColumnMenuAction::RestorePanel(pid) => {
                    app.dock_layout.restore_panel(&pid, location);
                }
                ColumnMenuAction::ResetLayout => {
                    app.dock_layout.reset_default();
                }
            }
        }
    }
}

pub(super) fn render_iconic_rail(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    location: DockSlotLocation,
) {
    let (groups, active_flyout) = match location {
        DockSlotLocation::Left => (
            app.dock_layout.left.groups.clone(),
            app.dock_layout.left.flyout_panel.clone(),
        ),
        DockSlotLocation::Right => (
            app.dock_layout.right.groups.clone(),
            app.dock_layout.right.flyout_panel.clone(),
        ),
        DockSlotLocation::Bottom => return,
    };

    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(4.0);

    for (g_idx, grp) in groups.iter().enumerate() {
        if g_idx > 0 {
            ui.add_space(2.0);
            let (sep_r, _) = ui.allocate_exact_size(vec2(ICONIC_RAIL_WIDTH, 1.0), Sense::hover());
            ui.painter()
                .hline(sep_r.x_range(), sep_r.center().y, t.hairline());
            ui.add_space(2.0);
        }

        for panel_id in &grp.panels {
            let (title, can_drag) = panel_title_and_drag(app, panel_id);
            let is_open = active_flyout.as_ref() == Some(panel_id);
            let (cell_rect, cell_resp) =
                ui.allocate_exact_size(vec2(ICONIC_RAIL_WIDTH, 36.0), Sense::click());
            let hovered = cell_resp.hovered();

            if is_open || hovered {
                ui.painter()
                    .rect_filled(cell_rect, CornerRadius::ZERO, t.sunken);
            }
            if is_open {
                let bar_x = if location == DockSlotLocation::Left {
                    cell_rect.right() - 2.0
                } else {
                    cell_rect.left()
                };
                let bar_rect =
                    Rect::from_min_size(pos2(bar_x, cell_rect.top() + 4.0), vec2(2.0, 28.0));
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::ZERO, t.accent);
            }

            paint_icon(
                ui.painter(),
                cell_rect.center(),
                panel_icon_for_id(panel_id),
                16.0,
                if is_open || hovered {
                    t.ink_strong
                } else {
                    t.muted
                },
            );

            let cell_resp = cell_resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&title);

            if can_drag && cell_resp.drag_started_by(egui::PointerButton::Primary) {
                app.dock_layout.start_drag(panel_id.clone());
            }

            if cell_resp.clicked() {
                let slot = match location {
                    DockSlotLocation::Left => &mut app.dock_layout.left,
                    DockSlotLocation::Right => &mut app.dock_layout.right,
                    DockSlotLocation::Bottom => unreachable!(),
                };
                // Option A: directly expand the dock column instead of opening a flyout.
                slot.iconic = false;
                slot.flyout_panel = None;
                slot.set_active(panel_id.clone());
            }

            let items = [
                MenuItem::action(
                    TabMenuAction::CollapseToIcons,
                    "Expand Column",
                    Icon::Expand,
                ),
                MenuItem::action(TabMenuAction::FloatPanel, "Float Panel", Icon::Window),
                MenuItem::destructive(TabMenuAction::ClosePanel, "Close Panel", Icon::Close),
            ];
            if let Some(action) =
                show_context_menu(ui, MenuAnchor::context_menu(&cell_resp), &items)
            {
                match action {
                    TabMenuAction::CollapseToIcons => match location {
                        DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                        DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                        DockSlotLocation::Bottom => {}
                    },
                    TabMenuAction::FloatPanel => {
                        let p = cell_rect.center();
                        app.dock_layout
                            .float_panel(panel_id, [(p.x + 24.0).min(800.0), p.y.max(48.0)]);
                    }
                    TabMenuAction::ClosePanel => app.dock_layout.close_panel(panel_id),
                    _ => {}
                }
            }
        }
    }
}
