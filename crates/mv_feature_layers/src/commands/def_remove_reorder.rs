//! Commands for creating, updating, removing, and reordering Layer definitions and instances.

use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::error::CoreError;
use mv_core::id::{LayerDefId, LevelId, WorldId};
use mv_core::layer::{LayerData, LayerInstance};
use mv_core::project::Project;

/// Records a layer instance removed from a level during cascading deletion.
pub type RemovedLayerInstance = (WorldId, LevelId, usize, LayerInstance);

#[derive(Debug, Clone)]
pub struct RemoveLayerDefCommand {
    layer_def_id: LayerDefId,
    cascade: bool,
    removed_def: Option<LayerDef>,
    removed_index: Option<usize>,
    removed_instances: Vec<RemovedLayerInstance>,
    cleared_source_refs: Vec<LayerDefId>,
    cleared_killer_refs: Vec<LayerDefId>,
}

impl RemoveLayerDefCommand {
    /// Creates a command to remove a layer definition with cascade.
    pub fn new(layer_def_id: LayerDefId) -> Self {
        Self::with_cascade(layer_def_id, true)
    }

    /// Creates a command with explicit cascade setting.
    pub fn with_cascade(layer_def_id: LayerDefId, cascade: bool) -> Self {
        Self {
            layer_def_id,
            cascade,
            removed_def: None,
            removed_index: None,
            removed_instances: Vec::new(),
            cleared_source_refs: Vec::new(),
            cleared_killer_refs: Vec::new(),
        }
    }

    /// Checks if any instances of this layer have non-empty data.
    pub fn has_data(p: &Project, id: LayerDefId) -> bool {
        for world in &p.worlds {
            for level in &world.levels {
                if let Some(instance) = level.layer(id) {
                    match &instance.data {
                        LayerData::IntGrid(grid) => {
                            if grid.cells().iter().any(|&v| v != 0) {
                                return true;
                            }
                        }
                        LayerData::Tiles(grid) => {
                            if grid.cells().iter().any(|t| t.is_some()) {
                                return true;
                            }
                        }
                        LayerData::Entities(entities) => {
                            if !entities.is_empty() {
                                return true;
                            }
                        }
                        LayerData::Auto => {}
                        LayerData::Parallax(items) => {
                            if !items.is_empty() {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }
}

impl Command for RemoveLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let idx = p
            .defs
            .layers
            .iter()
            .position(|l| l.id == self.layer_def_id)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.layer_def_id)))?;

        if !self.cascade && Self::has_data(p, self.layer_def_id) {
            return Err(CoreError::DefNotFound(format!(
                "LayerDef {:?} contains placed tiles or entities and cannot be removed without cascade",
                self.layer_def_id
            )));
        }

        // Remove instances from all levels
        self.removed_instances.clear();
        for world in &mut p.worlds {
            for level in &mut world.levels {
                if let Some(inst_idx) = level
                    .layers
                    .iter()
                    .position(|l| l.def_id == self.layer_def_id)
                {
                    let removed = level.layers.remove(inst_idx);
                    self.removed_instances
                        .push((world.id, level.id, inst_idx, removed));
                }
            }
        }

        self.removed_index = Some(idx);
        self.removed_def = Some(p.defs.layers.remove(idx));

        // Cascade-clear Auto-Layer references pointing to the removed layer
        self.cleared_source_refs.clear();
        self.cleared_killer_refs.clear();
        for other in &mut p.defs.layers {
            if other.auto_source_layer_def_id == Some(self.layer_def_id) {
                other.auto_source_layer_def_id = None;
                self.cleared_source_refs.push(other.id);
            }
            if other.auto_tiles_killed_by_other_layer_id == Some(self.layer_def_id) {
                other.auto_tiles_killed_by_other_layer_id = None;
                self.cleared_killer_refs.push(other.id);
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        for other_id in self.cleared_source_refs.drain(..) {
            if let Some(other) = p.defs.layer_mut(other_id) {
                other.auto_source_layer_def_id = Some(self.layer_def_id);
            }
        }
        for other_id in self.cleared_killer_refs.drain(..) {
            if let Some(other) = p.defs.layer_mut(other_id) {
                other.auto_tiles_killed_by_other_layer_id = Some(self.layer_def_id);
            }
        }

        if let (Some(def), Some(idx)) = (self.removed_def.take(), self.removed_index.take()) {
            if idx <= p.defs.layers.len() {
                p.defs.layers.insert(idx, def);
            } else {
                p.defs.layers.push(def);
            }
        }

        // Restore instances to levels at original indices
        for (world_id, level_id, idx, instance) in self.removed_instances.drain(..) {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if idx <= level.layers.len() {
                        level.layers.insert(idx, instance);
                    } else {
                        level.layers.push(instance);
                    }
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        let name = self
            .removed_def
            .as_ref()
            .map(|l| l.name.as_str())
            .unwrap_or("Layer");
        format!("Remove Layer \"{name}\"")
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Reorders `LayerDef`s in the Layers workspace **without** altering any
/// level's own `level.layers` render order.
#[derive(Debug, Clone)]
pub struct ReorderLayerDefsCommand {
    new_order: Vec<LayerDefId>,
    previous_order: Option<Vec<LayerDefId>>,
}

impl ReorderLayerDefsCommand {
    /// Creates a command to reorder layer definitions according to `new_order`.
    pub fn new(new_order: Vec<LayerDefId>) -> Self {
        Self {
            new_order,
            previous_order: None,
        }
    }
}

impl Command for ReorderLayerDefsCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        self.previous_order = Some(p.defs.layers.iter().map(|l| l.id).collect());

        // Reorder project defs only; canvas render order stays owned per level.
        let mut reordered_defs = Vec::with_capacity(p.defs.layers.len());
        for &id in &self.new_order {
            if let Some(pos) = p.defs.layers.iter().position(|l| l.id == id) {
                reordered_defs.push(p.defs.layers.remove(pos));
            }
        }
        reordered_defs.append(&mut p.defs.layers);
        p.defs.layers = reordered_defs;

        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.previous_order.take() {
            let mut reordered_defs = Vec::with_capacity(p.defs.layers.len());
            for &id in &prev {
                if let Some(pos) = p.defs.layers.iter().position(|l| l.id == id) {
                    reordered_defs.push(p.defs.layers.remove(pos));
                }
            }
            reordered_defs.append(&mut p.defs.layers);
            p.defs.layers = reordered_defs;
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Layers".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
