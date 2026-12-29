//! Drag-and-drop hit-testing, ghost preview, drop indicator, and unit tests for docks.

use egui::{pos2, CornerRadius, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_ui_api::view::PanelId;

use super::geometry::{DockGeometry, DockSlotGeometry};
use crate::features::editor::dock_layout::{DockDropTarget, DockSlotLocation};
use crate::features::editor::shell_app::ShellApp;

/// Handles the drag preview, the drop indicator and the final drop.
pub fn handle_drag_and_drop(app: &mut ShellApp, ui: &mut Ui, geometry: &DockGeometry) {
    let Some(panel_id) = app.dock_layout.dragging_panel.clone() else {
        return;
    };

    let ctx = ui.ctx();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.dock_layout.cancel_drag();
        return;
    }

    let Some(pointer) = ctx.pointer_interact_pos() else {
        if ctx.input(|i| i.pointer.any_released()) {
            app.dock_layout.cancel_drag();
        }
        return;
    };

    let target = drop_target(geometry, pointer);
    paint_drag_ghost(ui, &panel_id, pointer, app);

    if let Some((location, drop)) = target {
        if let Some(slot) = geometry.slot(location) {
            paint_drop_indicator(ui, slot, drop);
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    } else {
        ctx.set_cursor_icon(egui::CursorIcon::NoDrop);
    }

    if ctx.input(|i| i.pointer.any_released()) {
        if let Some((location, drop)) = target {
            app.dock_layout.drop_dragged_to_target(location, drop);
            app.status_message = match drop {
                DockDropTarget::NewGroup { group_idx: 0 } => {
                    format!("Stacked panel at top of {location:?} dock")
                }
                DockDropTarget::NewGroup { .. } => {
                    format!("Stacked panel in {location:?} dock")
                }
                DockDropTarget::Tab { .. } => format!("Moved panel to {location:?} dock"),
            };
        } else {
            app.dock_layout.cancel_drag();
        }
    }
}

fn drop_target(
    geometry: &DockGeometry,
    pointer: Pos2,
) -> Option<(DockSlotLocation, DockDropTarget)> {
    geometry.iter().find_map(|(location, slot)| {
        if !slot.slot_rect.contains(pointer) {
            return None;
        }
        if location == DockSlotLocation::Bottom || slot.groups.is_empty() {
            return Some((
                location,
                DockDropTarget::Tab {
                    group_idx: 0,
                    tab_index: insertion_index_in_tabs(
                        &slot.tab_strip_rect,
                        &slot.tab_rects,
                        pointer,
                    ),
                },
            ));
        }

        // Find the hovered group (or closest group if pointer is in trailing gap).
        let (group_idx, grp) = slot
            .groups
            .iter()
            .enumerate()
            .find(|(_, g)| g.rect.contains(pointer))
            .unwrap_or_else(|| {
                if pointer.y < slot.groups[0].rect.top() {
                    (0, &slot.groups[0])
                } else {
                    let last = slot.groups.len() - 1;
                    (last, &slot.groups[last])
                }
            });

        // Pointer in the group's tab strip always merges/reorders as a tab.
        if grp.tab_strip_rect.y_range().contains(pointer.y) {
            return Some((
                location,
                DockDropTarget::Tab {
                    group_idx,
                    tab_index: insertion_index_in_tabs(
                        &grp.tab_strip_rect,
                        &grp.tab_rects,
                        pointer,
                    ),
                },
            ));
        }

        // Inside the group body: top 35% stacks above, bottom 35% stacks below,
        // middle 30% merges as a tab in that group.
        let body_top = grp.tab_strip_rect.bottom();
        let body_h = (grp.rect.bottom() - body_top).max(1.0);
        let rel_y = ((pointer.y - body_top) / body_h).clamp(0.0, 1.0);
        if rel_y < 0.35 {
            Some((location, DockDropTarget::NewGroup { group_idx }))
        } else if rel_y > 0.65 {
            Some((
                location,
                DockDropTarget::NewGroup {
                    group_idx: group_idx + 1,
                },
            ))
        } else {
            Some((
                location,
                DockDropTarget::Tab {
                    group_idx,
                    tab_index: grp.tab_rects.len(),
                },
            ))
        }
    })
}

fn insertion_index_in_tabs(
    tab_strip_rect: &Rect,
    tab_rects: &[(PanelId, Rect)],
    pointer: Pos2,
) -> usize {
    if !tab_strip_rect.y_range().contains(pointer.y) {
        return tab_rects.len();
    }

    for (index, (_, rect)) in tab_rects.iter().enumerate() {
        if pointer.x < rect.center().x {
            return index;
        }
    }

    tab_rects.len()
}

#[cfg(test)]
fn insertion_index(slot: &DockSlotGeometry, pointer: Pos2) -> usize {
    insertion_index_in_tabs(&slot.tab_strip_rect, &slot.tab_rects, pointer)
}

fn paint_drag_ghost(ui: &Ui, panel_id: &PanelId, pointer: Pos2, app: &ShellApp) {
    let t = Tokens::get(ui.ctx());
    let title = app
        .registry
        .find_panel(panel_id)
        .map(|panel| panel.title())
        .unwrap_or_else(|| panel_id.as_str());

    egui::Area::new(Id::new("dock_drag_ghost"))
        .order(Order::Tooltip)
        .fixed_pos(pointer + egui::vec2(14.0, 14.0))
        .interactable(false)
        .constrain_to(ui.ctx().content_rect())
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_max_width(220.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title.to_uppercase())
                                .font(egui::FontId::new(
                                    theme::HUD_SIZE,
                                    theme::mono_for(ui.ctx()),
                                ))
                                .color(t.ink_strong),
                        )
                        .truncate(),
                    );
                });
        });
}

fn paint_drop_indicator(ui: &Ui, slot: &DockSlotGeometry, target: DockDropTarget) {
    let t = Tokens::get(ui.ctx());
    let painter = ui.ctx().layer_painter(LayerId::new(
        Order::Foreground,
        Id::new("dock_drop_indicator"),
    ));

    match target {
        DockDropTarget::Tab {
            group_idx,
            tab_index,
        } => {
            let (area_rect, strip_rect, tabs) = slot
                .groups
                .get(group_idx)
                .map(|g| (g.rect, g.tab_strip_rect, g.tab_rects.as_slice()))
                .unwrap_or((
                    slot.slot_rect,
                    slot.tab_strip_rect,
                    slot.tab_rects.as_slice(),
                ));

            painter.rect(
                area_rect.shrink(1.0),
                CornerRadius::ZERO,
                theme::tint(t.accent, 0.08),
                Stroke::new(1.0, t.accent),
                StrokeKind::Inside,
            );

            let x = if tabs.is_empty() {
                strip_rect.left() + 8.0
            } else if tab_index >= tabs.len() {
                tabs.last()
                    .map(|(_, rect)| rect.right() + 2.0)
                    .unwrap_or(strip_rect.right() - 8.0)
            } else {
                tabs[tab_index].1.left()
            };
            let y0 = strip_rect.top() + 3.0;
            let y1 = strip_rect.bottom() - 3.0;
            let stroke = Stroke::new(2.0, t.accent);
            painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
            // Small end caps make the insertion point readable even when it lands on
            // a tab boundary or the right edge of the strip.
            painter.line_segment([Pos2::new(x - 3.0, y0), Pos2::new(x + 3.0, y0)], stroke);
            painter.line_segment([Pos2::new(x - 3.0, y1), Pos2::new(x + 3.0, y1)], stroke);
        }
        DockDropTarget::NewGroup { group_idx } => {
            let (preview_rect, split_y) = if group_idx < slot.groups.len() {
                let g = &slot.groups[group_idx];
                let mid_y = g.rect.center().y;
                (
                    Rect::from_min_max(g.rect.min, pos2(g.rect.max.x, mid_y)),
                    g.rect.top() + 1.0,
                )
            } else if let Some(last) = slot.groups.last() {
                let mid_y = last.rect.center().y;
                (
                    Rect::from_min_max(pos2(last.rect.min.x, mid_y), last.rect.max),
                    last.rect.bottom() - 1.0,
                )
            } else {
                (slot.slot_rect, slot.slot_rect.center().y)
            };

            painter.rect(
                preview_rect.shrink(1.0),
                CornerRadius::ZERO,
                theme::tint(t.accent, 0.14),
                Stroke::new(1.5, t.accent),
                StrokeKind::Inside,
            );
            painter.hline(preview_rect.x_range(), split_y, Stroke::new(2.0, t.accent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::editor::dock_panels::geometry::DockGroupGeometry;
    use crate::features::editor::dock_panels::helpers::tileset_panel_title;
    use egui::vec2;

    fn slot() -> DockSlotGeometry {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
        let tab_strip_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 28.0));
        let tab_rects = vec![
            (
                PanelId::new("a"),
                Rect::from_min_size(pos2(8.0, 0.0), vec2(90.0, 28.0)),
            ),
            (
                PanelId::new("b"),
                Rect::from_min_size(pos2(98.0, 0.0), vec2(90.0, 28.0)),
            ),
            (
                PanelId::new("c"),
                Rect::from_min_size(pos2(188.0, 0.0), vec2(90.0, 28.0)),
            ),
        ];
        DockSlotGeometry {
            slot_rect: rect,
            tab_strip_rect,
            tab_rects: tab_rects.clone(),
            groups: vec![DockGroupGeometry {
                rect,
                tab_strip_rect,
                tab_rects,
            }],
        }
    }

    #[test]
    fn insertion_index_uses_tab_centres_and_appends_outside_the_strip() {
        let slot = slot();
        assert_eq!(insertion_index(&slot, pos2(50.0, 10.0)), 0);
        assert_eq!(insertion_index(&slot, pos2(100.0, 10.0)), 1);
        assert_eq!(insertion_index(&slot, pos2(150.0, 10.0)), 2);
        assert_eq!(insertion_index(&slot, pos2(250.0, 10.0)), 3);
        assert_eq!(insertion_index(&slot, pos2(290.0, 10.0)), 3);
        assert_eq!(insertion_index(&slot, pos2(150.0, 100.0)), 3);
    }

    #[test]
    fn tileset_tab_title_follows_the_active_layer_kind() {
        use mv_core::layer::LayerKind;
        assert_eq!(tileset_panel_title(Some(LayerKind::Tiles)), "Tileset");
        assert_eq!(tileset_panel_title(Some(LayerKind::IntGrid)), "IntGrid");
        assert_eq!(tileset_panel_title(Some(LayerKind::Entities)), "Entities");
        assert_eq!(tileset_panel_title(Some(LayerKind::Auto)), "Auto Layer");
        assert_eq!(tileset_panel_title(None), "Tileset");
    }

    #[test]
    fn drop_target_finds_top_bottom_and_tab_zones_and_rejects_central_area() {
        let geometry = DockGeometry {
            left: Some(slot()),
            right: None,
            bottom: None,
        };

        // Tab strip drops as a tab reorder/merge.
        assert_eq!(
            drop_target(&geometry, pos2(150.0, 10.0)),
            Some((
                DockSlotLocation::Left,
                DockDropTarget::Tab {
                    group_idx: 0,
                    tab_index: 2
                }
            ))
        );
        // Upper body stacks on top (group 0).
        assert_eq!(
            drop_target(&geometry, pos2(150.0, 50.0)),
            Some((
                DockSlotLocation::Left,
                DockDropTarget::NewGroup { group_idx: 0 }
            ))
        );
        // Middle body merges as a tab.
        assert_eq!(
            drop_target(&geometry, pos2(150.0, 114.0)),
            Some((
                DockSlotLocation::Left,
                DockDropTarget::Tab {
                    group_idx: 0,
                    tab_index: 3
                }
            ))
        );
        // Lower body stacks on bottom (group 1).
        assert_eq!(
            drop_target(&geometry, pos2(150.0, 180.0)),
            Some((
                DockSlotLocation::Left,
                DockDropTarget::NewGroup { group_idx: 1 }
            ))
        );
        assert_eq!(drop_target(&geometry, pos2(500.0, 100.0)), None);
    }
}
