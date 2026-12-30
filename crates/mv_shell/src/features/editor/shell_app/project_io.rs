//! Project loading, saving, reloading, sub-file routing, and level importing.

use egui_dock::DockState;
use mv_core::command::DocKind;

use super::{EnumDraft, ShellApp};

/// Derives a non-zero IID seed for a real project created from the launcher.
///
/// `SystemTime` lives only in the shell; `mv_core` stays wall-clock-free. The
/// process-local counter and PID keep two projects created in the same
/// nanosecond from sharing an IID sequence.
pub(super) fn fresh_iid_seed() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = u64::from(std::process::id());
    let seed = nanos ^ pid.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if seed == 0 {
        1
    } else {
        seed
    }
}

impl ShellApp {
    /// Saves the active project to the given directory path using `mv_io`.
    pub fn save_project_to_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        mv_io::save_project(&self.project, path)?;
        self.project_path = Some(path.to_path_buf());
        self.assets
            .set_project_dir(path.parent().map(|p| p.to_path_buf()));
        self.clear_dirty();
        self.launcher.opened_settings_from_launcher = false;
        self.preferences.general.last_project_path = Some(path.display().to_string());
        self.record_recent_project(path);
        self.save_preferences();
        self.status_message = format!("Project saved to {}", path.display());
        self.godot_sync.notify_saved(path);
        tracing::info!(path = %path.display(), "Saved project");
        Ok(())
    }

    /// Shows the startup project launcher and clears any prior launcher error.
    pub fn open_launcher(&mut self) {
        self.launcher.open();
    }

    /// Clears the persisted recent-projects list and saves preferences.
    pub fn clear_recent_projects(&mut self) {
        self.preferences.general.recent_projects.clear();
        self.save_preferences();
    }

    /// Removes a single entry from the launcher's recent-projects list without
    /// deleting any files from disk.
    pub fn remove_recent_project(&mut self, path: &str) -> bool {
        let removed =
            mv_io::remove_recent_project(&mut self.preferences.general.recent_projects, path);
        if self.preferences.general.last_project_path.as_deref() == Some(path) {
            self.preferences.general.last_project_path = self
                .preferences
                .general
                .recent_projects
                .first()
                .map(|e| e.path.clone());
        }
        if removed {
            self.save_preferences();
        }
        removed
    }

    /// Renames a project both in the launcher's recent-projects list and inside
    /// its `project.mvproj` file (`Project::name`), leaving its folder untouched.
    ///
    /// If another project in the **same parent location** already uses `new_name`,
    /// appends ` (1)`, ` (2)`, etc. Same names in different locations are allowed.
    pub fn rename_recent_project(
        &mut self,
        path: &str,
        new_name: &str,
    ) -> Result<String, mv_io::IoError> {
        let trimmed = new_name.trim();
        let path_buf = std::path::PathBuf::from(path);
        if trimmed.is_empty() {
            return Err(mv_io::IoError::Corrupt {
                details: "Project name cannot be empty".to_string(),
                path: path_buf,
            });
        }

        let mut project = mv_io::load_project(&path_buf)?;
        let dir_key = mv_io::project_parent_key(&path_buf);
        let project_iid = if project.iid.is_empty() {
            None
        } else {
            Some(project.iid.as_str())
        };
        let final_name = mv_io::unique_project_name_in_dir(
            trimmed,
            &dir_key,
            &self.preferences.general.recent_projects,
            Some(path),
            project_iid,
        );

        project.name = final_name.clone();
        mv_io::save_project(&project, &path_buf)?;

        if let Some(entry) = self
            .preferences
            .general
            .recent_projects
            .iter_mut()
            .find(|e| e.path == path || (project_iid.is_some() && e.iid.as_deref() == project_iid))
        {
            entry.name = final_name.clone();
            if entry.iid.is_none() {
                entry.iid = project_iid.map(str::to_string);
            }
        }
        if self.project_path.as_deref() == Some(path_buf.as_path()) {
            self.project.name = final_name.clone();
        }
        self.save_preferences();
        self.status_message = format!("Renamed project to \"{final_name}\"");
        Ok(final_name)
    }

    /// Opens a project from the launcher, focuses its first level, enters the
    /// Editor workspace, and closes the launcher.
    ///
    /// In standalone launcher mode, queues a subprocess hand-off without loading
    /// editor state inside the launcher process.
    pub fn open_recent_project(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        if self.launcher.standalone {
            self.launcher.pending_editor_launch = Some(Some(path.to_path_buf()));
            return Ok(());
        }
        self.open_project_from_path(path)?;
        if !self.restore_project_session_tabs() {
            self.open_first_level();
        }
        self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
        self.launcher.opened_settings_from_launcher = false;
        self.launcher.close();
        Ok(())
    }

    /// Opens a project or any Mapveil sub-file (`.mvproj`, `.mvw`, `.mvlevel`,
    /// `.mve`, `.mvn`, `.mvt`, `.mvl`), locates the owning project file, loads
    /// it, and routes directly to the matching workspace or document.
    pub fn open_target_from_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        let Some((project_path, kind)) = mv_io::resolve_project_for_file(path) else {
            self.open_project_from_path(path)?;
            self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
            if !self.restore_project_session_tabs() {
                self.open_first_level();
            }
            return Ok(());
        };
        self.open_project_from_path(&project_path)?;
        match kind {
            mv_io::OpenedFileKind::Project => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                if !self.restore_project_session_tabs() {
                    self.open_first_level();
                }
            }
            mv_io::OpenedFileKind::Enum => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Enums;
                self.status_message = "Opened Enums workspace".to_string();
            }
            mv_io::OpenedFileKind::Entity => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Entities;
                self.status_message = "Opened Entities workspace".to_string();
            }
            mv_io::OpenedFileKind::Tileset(tileset_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Tilesets;
                if let Some(ts_id) = tileset_id {
                    self.selected_tileset_def = Some(ts_id);
                    self.tileset_view_state.select_tileset(ts_id);
                }
                self.status_message = "Opened Tilesets workspace".to_string();
            }
            mv_io::OpenedFileKind::Layer(layer_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Layers;
                if let Some(lay_id) = layer_id {
                    self.selected_layer_def = Some(lay_id);
                    self.layer_view_state.select_layer(lay_id);
                }
                self.status_message = "Opened Layers workspace".to_string();
            }
            mv_io::OpenedFileKind::World(world_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                let target_world = world_id
                    .filter(|wid| self.project.worlds.iter().any(|w| w.id == *wid))
                    .or_else(|| self.project.worlds.first().map(|w| w.id));
                if let Some(wid) = target_world {
                    self.session.active_world_mode = Some(wid);
                    self.open_document(DocKind::World(wid));
                    self.session.active_document = Some(DocKind::World(wid));
                    self.session.active_level = None;
                } else {
                    self.open_first_level();
                }
            }
            mv_io::OpenedFileKind::Level(level_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                let target_level = level_id.filter(|lid| self.project.level(*lid).is_some());
                if let Some(lid) = target_level {
                    self.open_document(DocKind::Level(lid));
                    self.session.active_level = Some(lid);
                    self.session.active_document = Some(DocKind::Level(lid));
                    self.session.active_world_mode = None;
                    if let Some(first_layer) =
                        self.project.level(lid).and_then(|l| l.layers.first())
                    {
                        self.session.active_layer = Some(first_layer.def_id);
                    }
                } else {
                    self.open_first_level();
                }
            }
        }
        Ok(())
    }

    pub fn open_project_from_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        self.save_project_session_tabs();
        let loaded = mv_io::load_project(path)?;
        self.project = loaded;
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.enum_saved_revision = 0;
        self.enum_draft_revision = 0;
        self.enum_tileset_map.clear();
        self.enum_drafts.clear();
        self.enum_saved_defs.clear();
        let has_ts1 = self
            .project
            .defs
            .tileset(mv_core::id::TilesetDefId(1))
            .is_some();
        let has_ts2 = self
            .project
            .defs
            .tileset(mv_core::id::TilesetDefId(2))
            .is_some();
        for enum_def in &mut self.project.defs.enums {
            if enum_def.tileset_id.is_none() {
                enum_def.tileset_id = enum_def
                    .values
                    .iter()
                    .find_map(|v| v.tile.map(|t| t.tileset_id));
            }
            if enum_def.name == "BiomeType" && enum_def.tileset_id.is_none() && has_ts1 {
                enum_def.tileset_id = Some(mv_core::id::TilesetDefId(1));
            }
            if enum_def.name == "WeaponType" && enum_def.tileset_id.is_none() && has_ts2 {
                enum_def.tileset_id = Some(mv_core::id::TilesetDefId(2));
            }
            if let Some(ts_id) = enum_def.tileset_id {
                self.enum_tileset_map.insert(enum_def.id, ts_id);
            }
            self.enum_drafts
                .insert(enum_def.id, EnumDraft::new(enum_def.clone()));
            self.enum_saved_defs.insert(enum_def.id, enum_def.clone());
        }
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.project_path = Some(path.to_path_buf());
        self.assets
            .set_project_dir(path.parent().map(|p| p.to_path_buf()));
        self.undo_stack.clear();
        self.open_documents.clear();
        self.session.pick_mode = None;
        self.dock_state = DockState::new(Vec::new());
        self.clear_dirty();
        self.launcher.opened_settings_from_launcher = false;
        self.preferences.general.last_project_path = Some(path.display().to_string());
        self.record_recent_project(path);
        self.save_preferences();
        self.status_message = format!("Opened project from {}", path.display());
        tracing::info!(path = %path.display(), "Opened project");
        Ok(())
    }

    /// Reloads the currently open project from disk while keeping open tabs,
    /// active workspace, and current selections when they still exist.
    pub fn reload_project(&mut self) {
        let Some(path) = self.project_path.clone() else {
            self.status_message = "No project loaded to refresh".to_string();
            return;
        };
        let prev_mode = self.active_mode;
        let prev_layer = self.selected_layer_def;
        let prev_entity = self.selected_entity_def;
        let prev_tileset = self.selected_tileset_def;

        if let Err(err) = self.open_project_from_path(&path) {
            tracing::error!(path = %path.display(), error = %err, "Failed to refresh project");
            self.status_message = format!("Failed to refresh project: {err}");
            return;
        }

        self.active_mode = prev_mode;
        if let Some(id) = prev_layer.filter(|id| self.project.defs.layer(*id).is_some()) {
            self.selected_layer_def = Some(id);
            self.layer_view_state.select_layer(id);
        }
        if let Some(id) = prev_entity.filter(|id| self.project.defs.entity(*id).is_some()) {
            self.selected_entity_def = Some(id);
            self.entity_view_state.select_entity(id);
        }
        if let Some(id) = prev_tileset.filter(|id| self.project.defs.tileset(*id).is_some()) {
            self.selected_tileset_def = Some(id);
            self.tileset_view_state.select_tileset(id);
        }
        if !self.restore_project_session_tabs() {
            self.open_first_level();
        }
        self.status_message = format!("Refreshed project from {}", path.display());
    }

    /// Imports a `.mvlevel` file into `world_id`.
    ///
    /// Only a file that already lives inside the target world's own `levels`
    /// folder is rejected. Any id / iid clash is resolved by allocating fresh
    /// values, so levels can be imported into a world that already has levels.
    pub(crate) fn import_level_from_path(
        &mut self,
        world_id: mv_core::id::WorldId,
        path: &std::path::Path,
        world_pos: Option<glam::IVec2>,
    ) -> Option<glam::UVec2> {
        use mv_core::layer::LayerData;
        use std::collections::HashMap;

        let mut imported = match mv_io::load_level(path) {
            Ok(level) => level,
            Err(e) => {
                tracing::error!(path = %path.display(), error = %e, "Failed to import level");
                self.status_message = format!("Failed to import level: {e}");
                return None;
            }
        };

        let Some(world) = self.project.world(world_id) else {
            self.status_message = "Target world not found".to_string();
            return None;
        };
        let world_name = world.name.clone();

        let owned_by_path = self
            .project_path
            .as_deref()
            .and_then(|p| p.parent())
            .is_some_and(|project_dir| {
                let world_levels_dir = project_dir
                    .join("worlds")
                    .join(format!("world_{}", world_id.raw()))
                    .join("levels");
                let picked_canon = mv_io::canonicalize_lossy(path);
                let dir_canon = mv_io::canonicalize_lossy(&world_levels_dir);
                picked_canon.starts_with(&dir_canon)
            });
        if owned_by_path {
            self.status_message = format!(
                "Cannot import '{}': file already belongs to world '{}'",
                imported.name, world_name
            );
            return None;
        }

        // LevelId must be unique across the whole project.
        let id_used = self
            .project
            .worlds
            .iter()
            .any(|w| w.levels.iter().any(|l| l.id == imported.id));
        if id_used {
            let next_id = self
                .project
                .worlds
                .iter()
                .flat_map(|w| &w.levels)
                .map(|l| l.id.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            imported.id = mv_core::id::LevelId(next_id);
        }

        // Clear every iid so AddLevelCommand allocates fresh unique ones.
        imported.iid = mv_core::iid::Iid::nil();
        for layer in &mut imported.layers {
            layer.iid = mv_core::iid::Iid::nil();
            if let LayerData::Entities(entities) = &mut layer.data {
                for entity in entities {
                    entity.iid = mv_core::iid::Iid::nil();
                }
            }
        }

        // Entity ids must not collide with entities already in the project.
        let used_entity_ids: std::collections::HashSet<_> = self
            .project
            .worlds
            .iter()
            .flat_map(|w| &w.levels)
            .flat_map(|l| &l.layers)
            .filter_map(|layer| match &layer.data {
                LayerData::Entities(es) => Some(es.iter().map(|e| e.id)),
                _ => None,
            })
            .flatten()
            .collect();
        let mut entity_map: HashMap<mv_core::id::EntityId, mv_core::id::EntityId> = HashMap::new();
        for layer in &mut imported.layers {
            if let LayerData::Entities(entities) = &mut layer.data {
                for entity in entities {
                    if used_entity_ids.contains(&entity.id) {
                        let new_id = self.project.allocate_entity_id();
                        entity_map.insert(entity.id, new_id);
                        entity.id = new_id;
                    }
                }
            }
        }
        if !entity_map.is_empty() {
            imported.fields.remap_entity_refs(&entity_map);
            for layer in &mut imported.layers {
                if let LayerData::Entities(entities) = &mut layer.data {
                    for entity in entities {
                        entity.fields.remap_entity_refs(&entity_map);
                    }
                }
            }
        }

        if let Some(pos) = world_pos {
            imported.world_pos = pos;
        }

        let level_name = imported.name.clone();
        let size_px = imported.size_px;
        self.execute_command(Box::new(mv_core::commands::AddLevelCommand::new(
            world_id, imported,
        )));
        self.status_message = format!("Imported level '{level_name}' into '{world_name}'");
        Some(size_px)
    }
}
