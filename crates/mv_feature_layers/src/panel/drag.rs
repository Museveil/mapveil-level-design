//! Drag-and-drop hit testing and reorder command builder for LayersPanel.

use egui::{Pos2, Rect};
use mv_core::id::LayerDefId;
use crate::commands::ReorderLevelLayersCommand;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum LayerDropTarget {
    /// Insert before or after a specific layer card (adopting that card's group).
    Card {
        target_id: LayerDefId,
        after: bool,
        group: Option<String>,
        line_y: f32,
        x_range: egui::Rangef,
    },
    /// Drop onto a group header to move the dragged layer into that group.
    GroupHeader {
        group: String,
        first_member: Option<LayerDefId>,
        rect: Rect,
    },
}

/// Dockable panel view for inspecting, selecting, and reordering the layers of a level.

pub(super) 
fn compute_drop_target(
    pointer: Pos2,
    drag_id: LayerDefId,
    card_geoms: &[(LayerDefId, Rect, Option<String>)],
    group_geoms: &[(String, Option<LayerDefId>, Rect)],
) -> Option<LayerDropTarget> {
    for (group, first_member, rect) in group_geoms {
        if rect.contains(pointer) {
            return Some(LayerDropTarget::GroupHeader {
                group: group.clone(),
                first_member: *first_member,
                rect: *rect,
            });
        }
    }
    for (target_id, rect, group) in card_geoms {
        if rect.contains(pointer) && *target_id != drag_id {
            let after = pointer.y >= rect.center().y;
            let line_y = if after {
                rect.bottom() + 2.0
            } else {
                rect.top() - 2.0
            };
            return Some(LayerDropTarget::Card {
                target_id: *target_id,
                after,
                group: group.clone(),
                line_y,
                x_range: rect.x_range(),
            });
        }
    }
    None
}

pub(super) 
fn build_reorder_command(
    level_id: mv_core::id::LevelId,
    drag_id: LayerDefId,
    ordered_ids: &[LayerDefId],
    target: LayerDropTarget,
    current_group: Option<String>,
) -> ReorderLevelLayersCommand {
    let mut new_order = ordered_ids.to_vec();
    new_order.retain(|id| *id != drag_id);

    let desired_group: Option<String> = match target {
        LayerDropTarget::Card {
            target_id,
            after,
            group,
            ..
        } => {
            if let Some(pos) = new_order.iter().position(|id| *id == target_id) {
                let idx = if after { pos + 1 } else { pos };
                new_order.insert(idx.min(new_order.len()), drag_id);
            } else {
                new_order.push(drag_id);
            }
            group
        }
        LayerDropTarget::GroupHeader {
            group,
            first_member,
            ..
        } => {
            if let Some(first_id) = first_member.filter(|id| *id != drag_id) {
                if let Some(pos) = new_order.iter().position(|id| *id == first_id) {
                    new_order.insert(pos, drag_id);
                } else {
                    new_order.push(drag_id);
                }
            } else {
                new_order.push(drag_id);
            }
            Some(group)
        }
    };

    let mut cmd = ReorderLevelLayersCommand::new(level_id, new_order);
    if desired_group != current_group {
        // Store `Some("")` for explicitly ungrouped so it overrides `LayerDef::ui_tags`.
        let override_val = Some(desired_group.unwrap_or_default());
        cmd = cmd.with_group(drag_id, override_val);
    }
    cmd
}
