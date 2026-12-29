//! Undoable local commands used by [`super::parallax_gizmo`].
//! Keeps `mv_feature_level` free of cross-feature dependencies (Golden Rule 5).

use glam::Vec2;
use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::LayerData;
use mv_core::parallax::ParallaxCamera;
use mv_core::project::Project;

/// Local undoable command for moving a level's built-in [`ParallaxCamera`].
#[derive(Debug, Clone)]
pub struct MoveParallaxCameraCmd {
    level_id: LevelId,
    new_camera: ParallaxCamera,
    previous_camera: Option<ParallaxCamera>,
    stroke_id: Option<u64>,
}

impl MoveParallaxCameraCmd {
    pub fn new(level_id: LevelId, new_camera: ParallaxCamera, stroke_id: Option<u64>) -> Self {
        Self {
            level_id,
            new_camera,
            previous_camera: None,
            stroke_id,
        }
    }
}

impl Command for MoveParallaxCameraCmd {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let lvl = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        if self.previous_camera.is_none() {
            self.previous_camera = Some(lvl.parallax_camera);
        }
        lvl.parallax_camera = self.new_camera;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.previous_camera {
            if let Some(lvl) = p.level_mut(self.level_id) {
                lvl.parallax_camera = prev;
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == other.level_id
            && self.stroke_id.is_some()
            && self.stroke_id == other.stroke_id
        {
            self.new_camera = other.new_camera;
            return true;
        }
        false
    }

    fn label(&self) -> String {
        "Move Parallax Camera".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Undoable command for dragging or resizing a [`mv_core::parallax::ParallaxItem`]'s `offset` and `scale`.
#[derive(Debug, Clone)]
pub struct TransformParallaxItemCmd {
    pub(super) level_id: LevelId,
    pub(super) layer_def_id: LayerDefId,
    pub(super) item_id: u64,
    pub(super) new_offset: Vec2,
    pub(super) new_scale: Vec2,
    pub(super) previous: Option<(Vec2, Vec2)>,
    pub(super) stroke_id: Option<u64>,
}

impl Command for TransformParallaxItemCmd {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let lvl = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        let inst = lvl
            .layers
            .iter_mut()
            .find(|l| l.def_id == self.layer_def_id)
            .ok_or(CoreError::LayerNotFound(self.layer_def_id))?;
        if let LayerData::Parallax(items) = &mut inst.data {
            if let Some(it) = items.iter_mut().find(|i| i.id == self.item_id) {
                if self.previous.is_none() {
                    self.previous = Some((it.offset, it.scale));
                }
                it.offset = self.new_offset;
                it.scale = self.new_scale;
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some((prev_off, prev_scale)) = self.previous {
            if let Some(lvl) = p.level_mut(self.level_id) {
                if let Some(inst) = lvl
                    .layers
                    .iter_mut()
                    .find(|l| l.def_id == self.layer_def_id)
                {
                    if let LayerData::Parallax(items) = &mut inst.data {
                        if let Some(it) = items.iter_mut().find(|i| i.id == self.item_id) {
                            it.offset = prev_off;
                            it.scale = prev_scale;
                        }
                    }
                }
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == other.level_id
            && self.layer_def_id == other.layer_def_id
            && self.item_id == other.item_id
            && self.stroke_id.is_some()
            && self.stroke_id == other.stroke_id
        {
            self.new_offset = other.new_offset;
            self.new_scale = other.new_scale;
            return true;
        }
        false
    }

    fn label(&self) -> String {
        "Transform Parallax Item".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
