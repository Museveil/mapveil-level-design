//! Drag-and-drop target resolution and reorder command builder for Parallax items.

use egui::{Pos2, Rect};
use mv_core::id::{LayerDefId, LevelId};
use mv_core::parallax::ParallaxItem;
use mv_feature_layers::ReorderParallaxItemsCommand;

/// Drop target resolved while dragging a Parallax item row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ParallaxDropTarget {
    /// Insert directly before `item_id` (adopting its group).
    BeforeItem(u64),
    /// Insert directly after `item_id` (adopting its group).
    AfterItem(u64),
    /// Drop onto a group header to move the dragged item into `group`.
    IntoGroup(Option<String>),
}

/// Computes the closest [`ParallaxDropTarget`] for `pointer` given the item and group rects
/// captured during this frame.
pub(super) fn compute_drop_target(
    pointer: Pos2,
    drag_id: u64,
    item_rects: &[(u64, Rect)],
    group_rects: &[(Option<String>, Rect)],
) -> Option<ParallaxDropTarget> {
    for (group, rect) in group_rects {
        if rect.contains(pointer) {
            return Some(ParallaxDropTarget::IntoGroup(group.clone()));
        }
    }
    for (target_id, rect) in item_rects {
        if *target_id != drag_id && rect.contains(pointer) {
            return if pointer.y < rect.center().y {
                Some(ParallaxDropTarget::BeforeItem(*target_id))
            } else {
                Some(ParallaxDropTarget::AfterItem(*target_id))
            };
        }
    }
    None
}

/// Builds an undoable [`ReorderParallaxItemsCommand`] moving `drag_id` to `target`.
pub(super) fn build_reorder_command(
    level_id: LevelId,
    layer_def_id: LayerDefId,
    items: &[ParallaxItem],
    drag_id: u64,
    target: ParallaxDropTarget,
) -> Option<ReorderParallaxItemsCommand> {
    let dragged = items.iter().find(|it| it.id == drag_id)?;
    let mut new_order: Vec<u64> = items.iter().map(|it| it.id).collect();
    new_order.retain(|&id| id != drag_id);

    let new_group: Option<String> = match target {
        ParallaxDropTarget::BeforeItem(target_id) => {
            let target_item = items.iter().find(|it| it.id == target_id)?;
            if let Some(pos) = new_order.iter().position(|&id| id == target_id) {
                new_order.insert(pos, drag_id);
            } else {
                new_order.push(drag_id);
            }
            target_item.group.clone()
        }
        ParallaxDropTarget::AfterItem(target_id) => {
            let target_item = items.iter().find(|it| it.id == target_id)?;
            if let Some(pos) = new_order.iter().position(|&id| id == target_id) {
                new_order.insert((pos + 1).min(new_order.len()), drag_id);
            } else {
                new_order.push(drag_id);
            }
            target_item.group.clone()
        }
        ParallaxDropTarget::IntoGroup(ref grp) => {
            let first_in_group = items
                .iter()
                .find(|it| it.id != drag_id && it.group == *grp)
                .map(|it| it.id);
            if let Some(first_id) = first_in_group {
                if let Some(pos) = new_order.iter().position(|&id| id == first_id) {
                    new_order.insert(pos, drag_id);
                } else {
                    new_order.push(drag_id);
                }
            } else {
                new_order.push(drag_id);
            }
            grp.clone()
        }
    };

    let current_order: Vec<u64> = items.iter().map(|it| it.id).collect();
    let group_changed = dragged.group != new_group;
    if new_order == current_order && !group_changed {
        return None;
    }

    let mut cmd = ReorderParallaxItemsCommand::new(level_id, layer_def_id, new_order);
    if group_changed {
        cmd = cmd.with_group(drag_id, new_group);
    }
    Some(cmd)
}
