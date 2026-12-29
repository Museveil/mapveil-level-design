//! Undoable commands for managing [`ParallaxItem`] entries on a level's Parallax layer.

use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::{LayerData, LayerInstance};
use mv_core::parallax::ParallaxItem;
use mv_core::project::Project;

fn ensure_parallax_vec(
    p: &mut Project,
    level_id: LevelId,
    layer_def_id: LayerDefId,
) -> Result<&mut Vec<ParallaxItem>, CoreError> {
    let level = p
        .level_mut(level_id)
        .ok_or(CoreError::LevelNotFound(level_id))?;
    if level.layer(layer_def_id).is_none() {
        level.layers.push(LayerInstance::new(
            layer_def_id,
            LayerData::Parallax(Vec::new()),
        ));
    }
    let inst = level
        .layers
        .iter_mut()
        .find(|l| l.def_id == layer_def_id)
        .ok_or(CoreError::LayerNotFound(layer_def_id))?;
    if !matches!(inst.data, LayerData::Parallax(_)) {
        inst.data = LayerData::Parallax(Vec::new());
    }
    match &mut inst.data {
        LayerData::Parallax(items) => Ok(items),
        _ => Err(CoreError::LayerNotFound(layer_def_id)),
    }
}

/// Adds a new [`ParallaxItem`] to a level's Parallax layer.
#[derive(Debug, Clone)]
pub struct AddParallaxItemCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    item: ParallaxItem,
    inserted_index: Option<usize>,
}

impl AddParallaxItemCommand {
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId, item: ParallaxItem) -> Self {
        Self {
            level_id,
            layer_def_id,
            item,
            inserted_index: None,
        }
    }
}

impl Command for AddParallaxItemCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let items = ensure_parallax_vec(p, self.level_id, self.layer_def_id)?;
        let idx = items.len();
        items.push(self.item.clone());
        self.inserted_index = Some(idx);
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(level) = p.level_mut(self.level_id) {
            if let Some(inst) = level
                .layers
                .iter_mut()
                .find(|l| l.def_id == self.layer_def_id)
            {
                if let LayerData::Parallax(items) = &mut inst.data {
                    if let Some(idx) = self.inserted_index.take() {
                        if idx < items.len() {
                            items.remove(idx);
                        }
                    } else {
                        items.retain(|it| it.id != self.item.id);
                    }
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Add Parallax Item '{}'", self.item.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates an existing [`ParallaxItem`] in place (full undo/redo).
#[derive(Debug, Clone)]
pub struct UpdateParallaxItemCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    updated: ParallaxItem,
    previous: Option<ParallaxItem>,
}

impl UpdateParallaxItemCommand {
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId, updated: ParallaxItem) -> Self {
        Self {
            level_id,
            layer_def_id,
            updated,
            previous: None,
        }
    }
}

impl Command for UpdateParallaxItemCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let items = ensure_parallax_vec(p, self.level_id, self.layer_def_id)?;
        let slot = items
            .iter_mut()
            .find(|it| it.id == self.updated.id)
            .ok_or(CoreError::LayerNotFound(self.layer_def_id))?;
        self.previous = Some(slot.clone());
        *slot = self.updated.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.previous.take() {
            if let Some(level) = p.level_mut(self.level_id) {
                if let Some(inst) = level
                    .layers
                    .iter_mut()
                    .find(|l| l.def_id == self.layer_def_id)
                {
                    if let LayerData::Parallax(items) = &mut inst.data {
                        if let Some(slot) = items.iter_mut().find(|it| it.id == prev.id) {
                            *slot = prev;
                        }
                    }
                }
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        if let Some(other) = next.as_any().downcast_ref::<Self>() {
            if other.level_id == self.level_id
                && other.layer_def_id == self.layer_def_id
                && other.updated.id == self.updated.id
            {
                self.updated = other.updated.clone();
                return true;
            }
        }
        false
    }

    fn label(&self) -> String {
        format!("Update Parallax Item '{}'", self.updated.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Removes a [`ParallaxItem`] by ID with undo/redo restoring its exact index.
#[derive(Debug, Clone)]
pub struct RemoveParallaxItemCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    item_id: u64,
    removed: Option<(usize, ParallaxItem)>,
}

impl RemoveParallaxItemCommand {
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId, item_id: u64) -> Self {
        Self {
            level_id,
            layer_def_id,
            item_id,
            removed: None,
        }
    }
}

impl Command for RemoveParallaxItemCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let items = ensure_parallax_vec(p, self.level_id, self.layer_def_id)?;
        let pos = items
            .iter()
            .position(|it| it.id == self.item_id)
            .ok_or(CoreError::LayerNotFound(self.layer_def_id))?;
        self.removed = Some((pos, items.remove(pos)));
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some((pos, item)) = self.removed.take() {
            if let Ok(items) = ensure_parallax_vec(p, self.level_id, self.layer_def_id) {
                items.insert(pos.min(items.len()), item);
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Remove Parallax Item".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Reorders [`ParallaxItem`] entries within a level's Parallax layer, optionally
/// updating one item's `group` label atomically (used for drag-and-drop across groups).
#[derive(Debug, Clone)]
pub struct ReorderParallaxItemsCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    new_order: Vec<u64>,
    previous_order: Option<Vec<u64>>,
    group_override: Option<(u64, Option<String>)>,
    previous_group: Option<(u64, Option<String>)>,
}

impl ReorderParallaxItemsCommand {
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId, new_order: Vec<u64>) -> Self {
        Self {
            level_id,
            layer_def_id,
            new_order,
            previous_order: None,
            group_override: None,
            previous_group: None,
        }
    }

    /// Sets `item_id`'s `group` field as part of this reorder command.
    pub fn with_group(mut self, item_id: u64, group: Option<String>) -> Self {
        self.group_override = Some((item_id, group));
        self
    }
}

impl Command for ReorderParallaxItemsCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let items = ensure_parallax_vec(p, self.level_id, self.layer_def_id)?;
        self.previous_order = Some(items.iter().map(|it| it.id).collect());
        if let Some((target_id, ref new_group)) = self.group_override {
            if let Some(it) = items.iter_mut().find(|it| it.id == target_id) {
                self.previous_group = Some((target_id, it.group.clone()));
                it.group = new_group.clone();
            }
        }
        let mut reordered = Vec::with_capacity(items.len());
        for &id in &self.new_order {
            if let Some(pos) = items.iter().position(|it| it.id == id) {
                reordered.push(items.remove(pos));
            }
        }
        reordered.append(items);
        *items = reordered;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Ok(items) = ensure_parallax_vec(p, self.level_id, self.layer_def_id) {
            if let Some((target_id, prev_group)) = self.previous_group.take() {
                if let Some(it) = items.iter_mut().find(|it| it.id == target_id) {
                    it.group = prev_group;
                }
            }
            if let Some(prev) = self.previous_order.take() {
                let mut reordered = Vec::with_capacity(items.len());
                for &id in &prev {
                    if let Some(pos) = items.iter().position(|it| it.id == id) {
                        reordered.push(items.remove(pos));
                    }
                }
                reordered.append(items);
                *items = reordered;
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Parallax Items".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Inserts one or more [`ParallaxItem`] values at `insert_index` in a single undoable step.
/// Used for Paste and Duplicate actions across layers and levels.
#[derive(Debug, Clone)]
pub struct InsertParallaxItemsCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    insert_index: Option<usize>,
    items: Vec<ParallaxItem>,
    inserted_ids: Vec<u64>,
}

impl InsertParallaxItemsCommand {
    pub fn new(
        level_id: LevelId,
        layer_def_id: LayerDefId,
        insert_index: Option<usize>,
        items: Vec<ParallaxItem>,
    ) -> Self {
        Self {
            level_id,
            layer_def_id,
            insert_index,
            items,
            inserted_ids: Vec::new(),
        }
    }
}

impl Command for InsertParallaxItemsCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let dest = ensure_parallax_vec(p, self.level_id, self.layer_def_id)?;
        let at = self.insert_index.map_or(dest.len(), |i| i.min(dest.len()));
        self.inserted_ids = self.items.iter().map(|it| it.id).collect();
        for (offset, item) in self.items.iter().cloned().enumerate() {
            dest.insert(at + offset, item);
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(level) = p.level_mut(self.level_id) {
            if let Some(inst) = level
                .layers
                .iter_mut()
                .find(|l| l.def_id == self.layer_def_id)
            {
                if let LayerData::Parallax(dest) = &mut inst.data {
                    dest.retain(|it| !self.inserted_ids.contains(&it.id));
                }
            }
        }
        self.inserted_ids.clear();
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        if self.items.len() == 1 {
            "Insert Parallax Item".to_string()
        } else {
            format!("Insert {} Parallax Items", self.items.len())
        }
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{UVec2, Vec2};
    use mv_core::defs::LayerDef;
    use mv_core::id::{TilesetDefId, WorldId};
    use mv_core::layer::LayerKind;
    use mv_core::level::Level;
    use mv_core::world::World;

    fn setup() -> (Project, LevelId, LayerDefId) {
        let mut p = Project::new("ParallaxTest");
        let ldef = LayerDef::new(LayerDefId(1), "BG", LayerKind::Parallax);
        p.defs.layers.push(ldef);
        let mut w = World::new(WorldId(1), "W");
        let l = Level::new(LevelId(1), "L", UVec2::new(256, 256));
        w.levels.push(l);
        p.worlds.push(w);
        (p, LevelId(1), LayerDefId(1))
    }

    #[test]
    fn add_update_reorder_remove_round_trip() {
        let (mut p, lid, def_id) = setup();
        let a = ParallaxItem::new_image(1, "Sky", TilesetDefId(1), 0);
        let b = ParallaxItem::new_image(2, "Hills", TilesetDefId(1), 1);

        let mut add_a = AddParallaxItemCommand::new(lid, def_id, a.clone());
        let mut add_b = AddParallaxItemCommand::new(lid, def_id, b.clone());
        add_a.apply(&mut p).expect("add a");
        add_b.apply(&mut p).expect("add b");

        let mut updated = a.clone();
        updated.speed = Vec2::new(0.1, 0.0);
        let mut upd = UpdateParallaxItemCommand::new(lid, def_id, updated);
        upd.apply(&mut p).expect("update a");

        let mut reorder = ReorderParallaxItemsCommand::new(lid, def_id, vec![2, 1]);
        reorder.apply(&mut p).expect("reorder");

        if let Some(LayerData::Parallax(items)) =
            p.level(lid).and_then(|l| l.layer(def_id)).map(|i| &i.data)
        {
            assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![2, 1]);
            assert_eq!(items[1].speed, Vec2::new(0.1, 0.0));
        } else {
            panic!("expected parallax data");
        }

        let mut rem = RemoveParallaxItemCommand::new(lid, def_id, 2);
        rem.apply(&mut p).expect("remove 2");
        rem.revert(&mut p);
        reorder.revert(&mut p);
        upd.revert(&mut p);
        add_b.revert(&mut p);
        add_a.revert(&mut p);

        if let Some(LayerData::Parallax(items)) =
            p.level(lid).and_then(|l| l.layer(def_id)).map(|i| &i.data)
        {
            assert!(items.is_empty());
        } else {
            panic!("expected empty parallax data");
        }
    }
}
