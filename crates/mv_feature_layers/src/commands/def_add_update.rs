//! Commands for creating, updating, removing, and reordering Layer definitions and instances.

use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::error::CoreError;
use mv_core::grid::Grid;
use mv_core::id::{LevelId, WorldId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::project::Project;

/// Records the location where a matching layer instance was inserted into a level.
pub type InsertedLevelLayer = (WorldId, LevelId, usize);

/// Records a layer instance removed from a level during cascading deletion.
pub type RemovedLayerInstance = (WorldId, LevelId, usize, LayerInstance);

/// Adds a new `LayerDef` to the project and instantiates corresponding layer instances across levels.

#[derive(Debug, Clone)]
pub struct AddLayerDefCommand {
    def: LayerDef,
    inserted_index: Option<usize>,
    inserted_level_layers: Vec<InsertedLevelLayer>,
    prev_next_iid: Option<Option<u64>>,
    next_iid_after: Option<Option<u64>>,
}

impl AddLayerDefCommand {
    /// Creates a command to add a new layer definition.
    pub fn new(def: LayerDef) -> Self {
        Self {
            def,
            inserted_index: None,
            inserted_level_layers: Vec::new(),
            prev_next_iid: None,
            next_iid_after: None,
        }
    }

    /// Accessor for the definition to be added.
    pub fn def(&self) -> &LayerDef {
        &self.def
    }
}

impl Command for AddLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        if p.defs.layer(self.def.id).is_some() {
            return Err(CoreError::DefNotFound(format!(
                "LayerDef with id {:?} already exists",
                self.def.id
            )));
        }

        let idx = p.defs.layers.len();
        self.inserted_index = Some(idx);
        p.defs.layers.push(self.def.clone());

        self.prev_next_iid = Some(p.next_iid);
        let instance_count: usize = p
            .worlds
            .iter()
            .filter(|world| world.layer_matches(&self.def))
            .map(|world| world.levels.len())
            .sum();
        let mut new_iids = Vec::with_capacity(instance_count);
        for _ in 0..instance_count {
            new_iids.push(p.allocate_iid());
        }
        let mut new_iids = new_iids.into_iter();

        // Instantiate layer instance in each level matching LayerDef (filtered by World layer tags)
        self.inserted_level_layers.clear();
        for world in &mut p.worlds {
            if !world.layer_matches(&self.def) {
                continue;
            }
            for level in &mut world.levels {
                let cell_w = (level.size_px.x / self.def.grid_size.x.max(1)).max(1);
                let cell_h = (level.size_px.y / self.def.grid_size.y.max(1)).max(1);

                let data = match self.def.kind {
                    LayerKind::IntGrid => LayerData::IntGrid(Grid::new(cell_w, cell_h, 0)),
                    LayerKind::Tiles => LayerData::Tiles(Grid::new(cell_w, cell_h, None)),
                    LayerKind::Entities => LayerData::Entities(Vec::new()),
                    LayerKind::Auto => LayerData::Auto,
                    LayerKind::Parallax => LayerData::Parallax(Vec::new()),
                };

                let mut instance = LayerInstance::new(self.def.id, data);
                if self.def.layer_has_auto_rules() {
                    instance.auto_seed = mv_core::layer::random_auto_seed();
                }
                if let Some(iid) = new_iids.next() {
                    instance.iid = iid;
                }
                let inst_idx = level.layers.len();
                level.layers.push(instance);
                self.inserted_level_layers
                    .push((world.id, level.id, inst_idx));
            }
        }
        if self.next_iid_after.is_none() {
            self.next_iid_after = Some(p.next_iid);
        } else {
            p.next_iid = self.next_iid_after.flatten();
        }

        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(idx) = self.inserted_index.take() {
            if idx < p.defs.layers.len() && p.defs.layers[idx].id == self.def.id {
                p.defs.layers.remove(idx);
            } else if let Some(pos) = p.defs.layers.iter().position(|l| l.id == self.def.id) {
                p.defs.layers.remove(pos);
            }
        }

        for (world_id, level_id, idx) in self.inserted_level_layers.drain(..).rev() {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if idx < level.layers.len() && level.layers[idx].def_id == self.def.id {
                        level.layers.remove(idx);
                    } else if let Some(pos) =
                        level.layers.iter().position(|l| l.def_id == self.def.id)
                    {
                        level.layers.remove(pos);
                    }
                }
            }
        }

        if let Some(prev) = self.prev_next_iid.take() {
            p.next_iid = prev;
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Add Layer \"{}\"", self.def.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.def.id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates an existing `LayerDef` properties and syncs matching level layer instances on kind/grid changes.
#[derive(Debug, Clone)]
pub struct UpdateLayerDefCommand {
    updated: LayerDef,
    stroke_id: Option<u64>,
    previous: Option<LayerDef>,
    previous_index: Option<usize>,
    previous_instances: Vec<RemovedLayerInstance>,
}

impl UpdateLayerDefCommand {
    /// Creates a command to update an existing layer definition.
    pub fn new(updated: LayerDef) -> Self {
        Self {
            updated,
            stroke_id: None,
            previous: None,
            previous_index: None,
            previous_instances: Vec::new(),
        }
    }

    /// Creates a mergeable command tagged with a continuous UI stroke identifier.
    pub fn with_stroke(updated: LayerDef, stroke_id: u64) -> Self {
        Self {
            updated,
            stroke_id: Some(stroke_id),
            previous: None,
            previous_index: None,
            previous_instances: Vec::new(),
        }
    }

    /// Accessor for the updated definition.
    pub fn updated(&self) -> &LayerDef {
        &self.updated
    }
}

fn rebuild_layer_data_for_update(
    old_data: &LayerData,
    new_kind: LayerKind,
    cell_w: u32,
    cell_h: u32,
) -> LayerData {
    match (old_data, new_kind) {
        (LayerData::IntGrid(old_grid), LayerKind::IntGrid) => {
            let mut next = Grid::new(cell_w, cell_h, 0);
            let copy_w = old_grid.width().min(cell_w);
            let copy_h = old_grid.height().min(cell_h);
            for y in 0..copy_h {
                for x in 0..copy_w {
                    if let Some(&val) = old_grid.get(x, y) {
                        if val != 0 {
                            let _ = next.set(x, y, val);
                        }
                    }
                }
            }
            LayerData::IntGrid(next)
        }
        (LayerData::Tiles(old_grid), LayerKind::Tiles) => {
            let mut next = Grid::new(cell_w, cell_h, None);
            let copy_w = old_grid.width().min(cell_w);
            let copy_h = old_grid.height().min(cell_h);
            for y in 0..copy_h {
                for x in 0..copy_w {
                    if let Some(&tile) = old_grid.get(x, y) {
                        if tile.is_some() {
                            let _ = next.set(x, y, tile);
                        }
                    }
                }
            }
            LayerData::Tiles(next)
        }
        (LayerData::Entities(entities), LayerKind::Entities) => {
            LayerData::Entities(entities.clone())
        }
        (LayerData::Auto, LayerKind::Auto) => LayerData::Auto,
        (_, LayerKind::IntGrid) => LayerData::IntGrid(Grid::new(cell_w, cell_h, 0)),
        (_, LayerKind::Tiles) => LayerData::Tiles(Grid::new(cell_w, cell_h, None)),
        (_, LayerKind::Entities) => LayerData::Entities(Vec::new()),
        (_, LayerKind::Auto) => LayerData::Auto,
        (LayerData::Parallax(items), LayerKind::Parallax) => LayerData::Parallax(items.clone()),
        (_, LayerKind::Parallax) => LayerData::Parallax(Vec::new()),
    }
}

impl Command for UpdateLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let idx = p
            .defs
            .layers
            .iter()
            .position(|l| l.id == self.updated.id)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.updated.id)))?;

        let prev_def = p.defs.layers[idx].clone();
        let kind_changed = prev_def.kind != self.updated.kind;
        let grid_changed = prev_def.grid_size != self.updated.grid_size;

        self.previous = Some(prev_def);
        self.previous_index = Some(idx);
        self.previous_instances.clear();

        if kind_changed || grid_changed {
            let grid_w = self.updated.grid_size.x.max(1);
            let grid_h = self.updated.grid_size.y.max(1);
            for world in &mut p.worlds {
                for level in &mut world.levels {
                    let cell_w = (level.size_px.x / grid_w).max(1);
                    let cell_h = (level.size_px.y / grid_h).max(1);
                    if let Some((inst_idx, inst)) = level
                        .layers
                        .iter_mut()
                        .enumerate()
                        .find(|(_, l)| l.def_id == self.updated.id)
                    {
                        self.previous_instances
                            .push((world.id, level.id, inst_idx, inst.clone()));
                        inst.data = rebuild_layer_data_for_update(
                            &inst.data,
                            self.updated.kind,
                            cell_w,
                            cell_h,
                        );
                    }
                }
            }
        }

        p.defs.layers[idx] = self.updated.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let (Some(prev), Some(idx)) = (self.previous.take(), self.previous_index.take()) {
            if idx < p.defs.layers.len() && p.defs.layers[idx].id == self.updated.id {
                p.defs.layers[idx] = prev;
            } else if let Some(pos) = p.defs.layers.iter().position(|l| l.id == self.updated.id) {
                p.defs.layers[pos] = prev;
            }
        }

        for (world_id, level_id, inst_idx, prev_inst) in self.previous_instances.drain(..) {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if inst_idx < level.layers.len()
                        && level.layers[inst_idx].def_id == self.updated.id
                    {
                        level.layers[inst_idx] = prev_inst;
                    } else if let Some(pos) = level
                        .layers
                        .iter()
                        .position(|l| l.def_id == self.updated.id)
                    {
                        level.layers[pos] = prev_inst;
                    }
                }
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        if let Some(other) = next.as_any().downcast_ref::<Self>() {
            if self.updated.id == other.updated.id && self.stroke_id == other.stroke_id {
                if self.previous_instances.is_empty() && !other.previous_instances.is_empty() {
                    return false;
                }
                self.updated = other.updated.clone();
                return true;
            }
        }
        false
    }

    fn label(&self) -> String {
        format!("Edit Layer \"{}\"", self.updated.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.updated.id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
