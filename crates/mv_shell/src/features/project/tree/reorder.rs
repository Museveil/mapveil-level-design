//! World drag-and-drop reorder logic for the Asset Explorer tree.

use super::super::model::{AssetCategory, AssetNode};
use egui_ltreeview::{DirPosition, DragAndDrop};
use mv_core::id::WorldId;
use mv_core::project::Project;

/// Source input accepted by [`compute_world_reorder`].
pub trait AssetNodeSource {
    /// Returns the dragged node slice.
    fn as_asset_nodes(&self) -> &[AssetNode];
}

impl AssetNodeSource for [AssetNode] {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self
    }
}
impl AssetNodeSource for &[AssetNode] {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self
    }
}
impl AssetNodeSource for Vec<AssetNode> {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self.as_slice()
    }
}
impl AssetNodeSource for &Vec<AssetNode> {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self.as_slice()
    }
}
impl<const N: usize> AssetNodeSource for [AssetNode; N] {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self
    }
}
impl<const N: usize> AssetNodeSource for &[AssetNode; N] {
    fn as_asset_nodes(&self) -> &[AssetNode] {
        self.as_slice()
    }
}

/// Target input accepted by [`compute_world_reorder`].
pub trait AssetNodeRef {
    /// Returns the drop target node.
    fn as_asset_node(&self) -> &AssetNode;
}
impl AssetNodeRef for AssetNode {
    fn as_asset_node(&self) -> &AssetNode {
        self
    }
}
impl AssetNodeRef for &AssetNode {
    fn as_asset_node(&self) -> &AssetNode {
        self
    }
}

/// Position input accepted by [`compute_world_reorder`].
pub trait DirPositionRef {
    /// Returns the drop position.
    fn as_dir_position(&self) -> &DirPosition<AssetNode>;
}
impl DirPositionRef for DirPosition<AssetNode> {
    fn as_dir_position(&self) -> &DirPosition<AssetNode> {
        self
    }
}
impl DirPositionRef for &DirPosition<AssetNode> {
    fn as_dir_position(&self) -> &DirPosition<AssetNode> {
        self
    }
}

/// Computes the new world order for a valid world drag/drop move.
///
/// The only accepted move is a single [`AssetNode::World`] dropped into the
/// [`AssetNode::Category`] `Worlds` at `First`, `Last`, before a world or after
/// a world. Invalid and no-op moves return `None`.
pub fn compute_world_reorder(
    project: &Project,
    source: impl AssetNodeSource,
    target: impl AssetNodeRef,
    position: impl DirPositionRef,
) -> Option<Vec<WorldId>> {
    let source = source.as_asset_nodes();
    let target = target.as_asset_node();
    let position = position.as_dir_position();

    let [AssetNode::World(source_id)] = source else {
        return None;
    };
    if *target != AssetNode::Category(AssetCategory::Worlds) {
        return None;
    }
    project.world(*source_id)?;

    let original: Vec<WorldId> = project.worlds.iter().map(|world| world.id).collect();
    let mut order = original.clone();
    let source_idx = order.iter().position(|id| id == source_id)?;
    order.remove(source_idx);

    let insert_idx = match position {
        DirPosition::First => 0,
        DirPosition::Last => order.len(),
        DirPosition::Before(AssetNode::World(other)) => {
            let idx = order.iter().position(|id| id == other)?;
            idx
        }
        DirPosition::After(AssetNode::World(other)) => {
            let idx = order.iter().position(|id| id == other)?;
            idx + 1
        }
        _ => return None,
    };
    order.insert(insert_idx.min(order.len()), *source_id);
    if order == original {
        None
    } else {
        Some(order)
    }
}

pub(super) fn world_order_for_drag(
    project: &Project,
    drag: &DragAndDrop<AssetNode>,
) -> Option<Vec<WorldId>> {
    compute_world_reorder(project, &drag.source, &drag.target, &drag.position)
}
