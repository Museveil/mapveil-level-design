//! Undoable command for updating a level's built-in [`ParallaxCamera`].

use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::id::LevelId;
use mv_core::parallax::ParallaxCamera;
use mv_core::project::Project;

/// Updates a level's built-in non-deletable [`ParallaxCamera`].
/// Supports stroke-based merging so continuous dragging produces one undo step.
#[derive(Debug, Clone)]
pub struct UpdateParallaxCameraCommand {
    level_id: LevelId,
    new_camera: ParallaxCamera,
    previous_camera: Option<ParallaxCamera>,
    stroke_id: Option<u64>,
}

impl UpdateParallaxCameraCommand {
    pub fn new(level_id: LevelId, new_camera: ParallaxCamera) -> Self {
        Self {
            level_id,
            new_camera,
            previous_camera: None,
            stroke_id: None,
        }
    }

    /// Attaches a merge stroke ID so consecutive drag updates coalesce into one undo step.
    pub fn with_stroke(mut self, stroke_id: u64) -> Self {
        self.stroke_id = Some(stroke_id);
        self
    }
}

impl Command for UpdateParallaxCameraCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        if self.previous_camera.is_none() {
            self.previous_camera = Some(level.parallax_camera);
        }
        level.parallax_camera = self.new_camera;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.previous_camera {
            if let Some(level) = p.level_mut(self.level_id) {
                level.parallax_camera = prev;
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id != other.level_id {
            return false;
        }
        if self.stroke_id.is_some() && self.stroke_id == other.stroke_id {
            self.new_camera = other.new_camera;
            return true;
        }
        false
    }

    fn label(&self) -> String {
        "Update Parallax Camera".to_string()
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
    use mv_core::id::WorldId;
    use mv_core::level::Level;
    use mv_core::world::World;

    #[test]
    fn apply_merge_and_revert_parallax_camera() {
        let mut p = Project::new("CamTest");
        let mut w = World::new(WorldId(1), "W");
        w.levels
            .push(Level::new(LevelId(1), "L", UVec2::new(640, 360)));
        p.worlds.push(w);

        let mut c1 = UpdateParallaxCameraCommand::new(
            LevelId(1),
            ParallaxCamera {
                pos: Vec2::new(10.0, 20.0),
                ..Default::default()
            },
        )
        .with_stroke(42);
        let c2 = UpdateParallaxCameraCommand::new(
            LevelId(1),
            ParallaxCamera {
                pos: Vec2::new(50.0, -30.0),
                ..Default::default()
            },
        )
        .with_stroke(42);

        c1.apply(&mut p).expect("apply c1");
        assert!(c1.merge(&c2));
        c1.apply(&mut p).expect("re-apply merged");
        assert_eq!(
            p.level(LevelId(1)).expect("lvl").parallax_camera.pos,
            Vec2::new(50.0, -30.0)
        );
        c1.revert(&mut p);
        assert_eq!(
            p.level(LevelId(1)).expect("lvl").parallax_camera.pos,
            Vec2::ZERO
        );
    }
}
