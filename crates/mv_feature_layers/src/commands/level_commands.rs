//! Commands for creating, updating, removing, and reordering Layer definitions and instances.

use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::project::Project;

#[derive(Debug, Clone)]
pub struct ReorderLevelLayersCommand {
    level_id: LevelId,
    new_order: Vec<LayerDefId>,
    group_update: Option<(LayerDefId, Option<String>)>,
    previous_order: Option<Vec<LayerDefId>>,
    previous_group: Option<(LayerDefId, Option<String>)>,
}

impl ReorderLevelLayersCommand {
    /// Creates a command to reorder layers on `level_id` only.
    pub fn new(level_id: LevelId, new_order: Vec<LayerDefId>) -> Self {
        Self {
            level_id,
            new_order,
            group_update: None,
            previous_order: None,
            previous_group: None,
        }
    }

    /// Also sets a per-level group override on `def_id` (`Some("")` = ungrouped).
    pub fn with_group(mut self, def_id: LayerDefId, group: Option<String>) -> Self {
        self.group_update = Some((def_id, group));
        self
    }
}

impl Command for ReorderLevelLayersCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let mut missing_kinds: Vec<(LayerDefId, LayerKind, glam::UVec2)> = Vec::new();
        {
            let level = p
                .level(self.level_id)
                .ok_or(CoreError::LevelNotFound(self.level_id))?;
            for &id in &self.new_order {
                if level.layer(id).is_none() {
                    if let Some(def) = p.defs.layer(id) {
                        let grid_w = (level.size_px.x / def.grid_size.x.max(1)).max(1);
                        let grid_h = (level.size_px.y / def.grid_size.y.max(1)).max(1);
                        missing_kinds.push((id, def.kind, glam::UVec2::new(grid_w, grid_h)));
                    }
                }
            }
        }

        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;

        self.previous_order = Some(level.layers.iter().map(|l| l.def_id).collect());

        for (id, kind, grid_sz) in missing_kinds {
            let data = match kind {
                LayerKind::IntGrid => LayerData::IntGrid(Grid::new(grid_sz.x, grid_sz.y, 0)),
                LayerKind::Tiles => LayerData::Tiles(Grid::new(grid_sz.x, grid_sz.y, None)),
                LayerKind::Entities => LayerData::Entities(Vec::new()),
                LayerKind::Auto => LayerData::Auto,
                LayerKind::Parallax => LayerData::Parallax(Vec::new()),
            };
            level
                .layers
                .push(mv_core::layer::LayerInstance::new(id, data));
        }

        let mut reordered = Vec::with_capacity(level.layers.len());
        for &id in &self.new_order {
            if let Some(pos) = level.layers.iter().position(|l| l.def_id == id) {
                reordered.push(level.layers.remove(pos));
            }
        }
        reordered.append(&mut level.layers);
        level.layers = reordered;

        if let Some((def_id, ref new_group)) = self.group_update {
            if let Some(inst) = level.layers.iter_mut().find(|l| l.def_id == def_id) {
                self.previous_group = Some((def_id, inst.ui_group.clone()));
                inst.ui_group = new_group.clone();
            }
        }

        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let Some(level) = p.level_mut(self.level_id) else {
            return;
        };
        if let Some((def_id, prev_group)) = self.previous_group.take() {
            if let Some(inst) = level.layers.iter_mut().find(|l| l.def_id == def_id) {
                inst.ui_group = prev_group;
            }
        }
        if let Some(prev) = self.previous_order.take() {
            let mut reordered = Vec::with_capacity(level.layers.len());
            for &id in &prev {
                if let Some(pos) = level.layers.iter().position(|l| l.def_id == id) {
                    reordered.push(level.layers.remove(pos));
                }
            }
            reordered.append(&mut level.layers);
            level.layers = reordered;
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Level Layers".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Toggles the visibility flag of a layer instance in a specific level.
///
/// `Auto` layers are derived from a source `IntGrid` layer, so a level can exist
/// without an instance for them; the canvas paints a virtual, visible instance in
/// that case. Toggling such a layer materialises the instance so the flag has a
/// home, and undo removes it again.
#[derive(Debug, Clone)]
pub struct ToggleLayerVisibilityCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    previous_visible: Option<bool>,
    created_instance: bool,
    prev_next_iid: Option<Option<u64>>,
    next_iid_after: Option<Option<u64>>,
}

impl ToggleLayerVisibilityCommand {
    /// Creates a command to toggle layer visibility in a level.
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId) -> Self {
        Self {
            level_id,
            layer_def_id,
            previous_visible: None,
            created_instance: false,
            prev_next_iid: None,
            next_iid_after: None,
        }
    }
}

impl Command for ToggleLayerVisibilityCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def_kind = p.defs.layer(self.layer_def_id).map(|d| d.kind);
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;

        if let Some(layer) = level.layer_mut(self.layer_def_id) {
            self.previous_visible = Some(layer.visible);
            layer.visible = !layer.visible;
            return Ok(());
        }

        // Only Auto layers render without an instance, so only they can be
        // toggled from the virtual, visible state.
        if def_kind != Some(LayerKind::Auto) {
            return Err(CoreError::LayerNotFound(self.layer_def_id));
        }

        self.prev_next_iid = Some(p.next_iid);
        let mut instance = LayerInstance::new(self.layer_def_id, LayerData::Auto);
        if p.defs
            .layer(self.layer_def_id)
            .is_some_and(|d| d.layer_has_auto_rules())
        {
            instance.auto_seed = mv_core::layer::random_auto_seed();
        }
        instance.iid = p.allocate_iid();
        if self.next_iid_after.is_none() {
            self.next_iid_after = Some(p.next_iid);
        } else {
            p.next_iid = self.next_iid_after.flatten();
        }
        instance.visible = false;
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        level.layers.push(instance);
        self.previous_visible = None;
        self.created_instance = true;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let Some(level) = p.level_mut(self.level_id) else {
            return;
        };

        if self.created_instance {
            self.created_instance = false;
            if let Some(idx) = level
                .layers
                .iter()
                .position(|l| l.def_id == self.layer_def_id)
            {
                level.layers.remove(idx);
            }
            if let Some(prev) = self.prev_next_iid.take() {
                p.next_iid = prev;
            }
            return;
        }

        if let Some(prev) = self.previous_visible.take() {
            if let Some(layer) = level.layer_mut(self.layer_def_id) {
                layer.visible = prev;
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Toggle Layer Visibility".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
