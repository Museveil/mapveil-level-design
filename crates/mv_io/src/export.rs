//! Standalone JSON export helpers for Mapveil projects.

use std::fs;
use std::path::{Path, PathBuf};

use mv_core::layer::{LayerData, LayerKind};
use mv_core::project::Project;

use crate::error::IoError;

/// Options controlling what is written by [`export_project_json`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonExportOptions {
    /// Emit indented human-readable JSON (`true`) or compact single-line JSON (`false`).
    pub pretty: bool,
    /// Include `worlds` and their levels in the exported JSON.
    pub include_worlds: bool,
    /// Include `defs` (tilesets, enums, entities, layers) in the exported JSON.
    pub include_defs: bool,
    /// Keep `Parallax` layer definitions and level instances (`false` strips them).
    pub include_parallax: bool,
    /// Keep editor-only metadata (`ui_tags`, `ui_color`, `doc` notes).
    pub include_editor_meta: bool,
}

impl Default for JsonExportOptions {
    fn default() -> Self {
        Self {
            pretty: true,
            include_worlds: true,
            include_defs: true,
            include_parallax: true,
            include_editor_meta: true,
        }
    }
}

/// Builds a filtered clone of `project` according to `options` without mutating the source.
pub fn filter_project_for_export(project: &Project, options: &JsonExportOptions) -> Project {
    let mut out = project.clone();

    if !options.include_defs {
        out.defs.tilesets.clear();
        out.defs.enums.clear();
        out.defs.entities.clear();
        out.defs.layers.clear();
    } else {
        if !options.include_parallax {
            out.defs.layers.retain(|l| l.kind != LayerKind::Parallax);
        }
        if !options.include_editor_meta {
            for layer in &mut out.defs.layers {
                layer.ui_tags.clear();
                layer.ui_color = None;
                layer.doc = None;
            }
            for ent in &mut out.defs.entities {
                ent.doc = None;
            }
        }
    }

    if !options.include_worlds {
        out.worlds.clear();
    } else {
        for world in &mut out.worlds {
            for level in &mut world.levels {
                if !options.include_parallax {
                    level
                        .layers
                        .retain(|inst| !matches!(inst.data, LayerData::Parallax(_)));
                }
                if !options.include_editor_meta {
                    for inst in &mut level.layers {
                        inst.doc = None;
                        inst.ui_group = None;
                    }
                }
            }
        }
    }

    out
}

/// Serializes an in-memory [`Project`] as compact JSON for Live Sync snapshots.
pub fn serialize_live_project_json(project: &Project) -> Result<String, IoError> {
    serde_json::to_string(project).map_err(|source| IoError::Json {
        path: PathBuf::from("<live_sync:project>"),
        source,
    })
}

/// Serializes an in-memory [`mv_core::level::Level`] as compact JSON for Live Sync patches.
pub fn serialize_live_level_json(
    project: &Project,
    level_id: mv_core::id::LevelId,
) -> Result<Option<String>, IoError> {
    let Some(level) = project.level(level_id) else {
        return Ok(None);
    };
    let json = serde_json::to_string(level).map_err(|source| IoError::Json {
        path: PathBuf::from("<live_sync:level>"),
        source,
    })?;
    Ok(Some(json))
}

/// Serializes in-memory [`mv_core::defs::Defs`] as compact JSON for Live Sync patches.
pub fn serialize_live_defs_json(project: &Project) -> Result<String, IoError> {
    serde_json::to_string(&project.defs).map_err(|source| IoError::Json {
        path: PathBuf::from("<live_sync:defs>"),
        source,
    })
}

/// Exports `project` to a single JSON file at `dest` and returns the number of bytes written.
pub fn export_project_json(
    project: &Project,
    dest: &Path,
    options: &JsonExportOptions,
) -> Result<usize, IoError> {
    let filtered = filter_project_for_export(project, options);
    let json = if options.pretty {
        serde_json::to_string_pretty(&filtered)
    } else {
        serde_json::to_string(&filtered)
    }
    .map_err(|source| IoError::Json {
        path: dest.to_path_buf(),
        source,
    })?;

    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| IoError::Fs {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }

    let bytes = json.into_bytes();
    let len = bytes.len();
    fs::write(dest, &bytes).map_err(|source| IoError::Fs {
        path: dest.to_path_buf(),
        source,
    })?;
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::UVec2;
    use mv_core::defs::LayerDef;
    use mv_core::id::{LayerDefId, LevelId, WorldId};
    use mv_core::layer::LayerInstance;
    use mv_core::level::Level;
    use mv_core::world::World;

    #[test]
    fn export_project_json_respects_filters_and_writes_valid_json() {
        let mut p = Project::new("ExportTest");
        let mut ld = LayerDef::new(LayerDefId(1), "ParallaxBG", LayerKind::Parallax);
        ld.ui_tags = vec!["Background".to_string()];
        ld.doc = Some("Editor note".to_string());
        p.defs.layers.push(ld);

        let mut w = World::new(WorldId(1), "Main");
        let mut lvl = Level::new(LevelId(1), "Stage1", UVec2::new(320, 180));
        lvl.layers.push(LayerInstance::new(
            LayerDefId(1),
            LayerData::Parallax(Vec::new()),
        ));
        w.levels.push(lvl);
        p.worlds.push(w);

        let tmp = std::env::temp_dir().join(format!("mv_export_test_{}.json", std::process::id()));
        let opts = JsonExportOptions {
            pretty: false,
            include_worlds: true,
            include_defs: true,
            include_parallax: false,
            include_editor_meta: false,
        };
        let bytes = export_project_json(&p, &tmp, &opts).unwrap_or(0);
        assert!(bytes > 0);
        let raw = fs::read_to_string(&tmp).unwrap_or_default();
        let _ = fs::remove_file(&tmp);
        let val: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
        assert_eq!(
            val.get("name").and_then(serde_json::Value::as_str),
            Some("ExportTest")
        );
        assert!(val
            .get("defs")
            .and_then(|d| d.get("layers"))
            .and_then(serde_json::Value::as_array)
            .is_some_and(Vec::is_empty));
        assert!(val
            .get("worlds")
            .and_then(|w| w.get(0))
            .and_then(|w| w.get("levels"))
            .and_then(|l| l.get(0))
            .and_then(|l| l.get("layers"))
            .and_then(serde_json::Value::as_array)
            .is_some_and(Vec::is_empty));
    }
}
