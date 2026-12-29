//! Asset Explorer data model, icon mapping, and persisted UI state.

mod entity_icon;
mod prefs;

pub use entity_icon::resolve_entity_tile_icon;
pub use prefs::{
    load_explorer_config, load_preferences, load_project_state, preferences_id,
    project_state_id, store_preferences, store_project_state, ContentMode,
    ExplorerPreferences, ExplorerView, ProjectExplorerState, PREFERENCES_ID,
    PROJECT_STATE_ID_PREFIX,
};

use egui::ImageSource;
use mv_core::command::DocKind;
use mv_core::id::{EntityDefId, EnumDefId, FieldDefId, LayerDefId, LevelId, TilesetDefId, WorldId};
use mv_core::project::Project;
use serde::{Deserialize, Serialize};
use crate::shared::file_icons;

/// Top-level asset category shown under the project root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AssetCategory {
    /// Worlds category; contains world directories and their levels.
    Worlds,
    /// Entity definitions category.
    Entities,
    /// Enum definitions category.
    Enums,
    /// Tileset definitions category.
    Tilesets,
    /// Layer definitions category.
    Layers,
    /// Level custom field schema category.
    LevelFields,
}

impl AssetCategory {
    /// All categories in display order.
    pub const ALL: [Self; 6] = [
        Self::Worlds,
        Self::Entities,
        Self::Enums,
        Self::Tilesets,
        Self::Layers,
        Self::LevelFields,
    ];

    /// Display label for this category.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Worlds => "Worlds",
            Self::Entities => "Entities",
            Self::Enums => "Enums",
            Self::Tilesets => "Tilesets",
            Self::Layers => "Layers",
            Self::LevelFields => "Level Fields",
        }
    }

    /// Number of direct child assets in this category for `project`.
    pub fn item_count(self, project: &Project) -> usize {
        match self {
            Self::Worlds => project.worlds.len(),
            Self::Entities => project.defs.entities.len(),
            Self::Enums => project.defs.enums.len(),
            Self::Tilesets => project.defs.tilesets.len(),
            Self::Layers => project.defs.layers.len(),
            Self::LevelFields => project.defs.level_fields.len(),
        }
    }
}

/// Stable node identifier inside the Asset Explorer tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AssetNode {
    /// Project root file (`.mvproj`).
    Root,
    /// One of the six top-level asset categories.
    Category(AssetCategory),
    /// A world directory (`.mvw`).
    World(WorldId),
    /// A level leaf nested under its world (`.mvlevel`).
    Level {
        /// Owning world identifier.
        world_id: WorldId,
        /// Level identifier.
        level_id: LevelId,
    },
    /// Entity definition leaf (`.mve`).
    EntityDef(EntityDefId),
    /// Enum definition leaf (`.mvn`).
    EnumDef(EnumDefId),
    /// Tileset definition leaf (`.mvt`).
    TilesetDef(TilesetDefId),
    /// Layer definition leaf (`.mvl`).
    LayerDef(LayerDefId),
    /// Level custom field definition leaf (`.mvproj` fallback icon).
    LevelField(FieldDefId),
}

impl AssetNode {
    /// Returns true when this node is rendered as an expandable directory.
    pub fn is_dir(&self) -> bool {
        matches!(self, Self::Root | Self::Category(_) | Self::World(_))
    }

    /// Mapveil file extension used for the node's icon, or `None` for
    /// categories which use the shared folder glyph.
    pub fn icon_extension(&self) -> Option<&'static str> {
        Some(match self {
            Self::Root => "mvproj",
            Self::Category(_) => return None,
            Self::World(_) => "mvw",
            Self::Level { .. } => "mvlevel",
            Self::EntityDef(_) => "mve",
            Self::EnumDef(_) => "mvn",
            Self::TilesetDef(_) => "mvt",
            Self::LayerDef(_) => "mvl",
            Self::LevelField(_) => "mvproj",
        })
    }

    /// Colored SVG source for file nodes; `None` for categories.
    pub fn icon_svg(&self) -> Option<ImageSource<'static>> {
        self.icon_extension().and_then(file_icons::file_format_svg)
    }

    /// Display title for this node in `project`.
    pub fn title(&self, project: &Project) -> String {
        match self {
            Self::Root => format!("{}.mvproj", project.name),
            Self::Category(category) => category.label().to_string(),
            Self::World(world_id) => project
                .world(*world_id)
                .map(|world| world.name.clone())
                .unwrap_or_default(),
            Self::Level { world_id, level_id } => project
                .world(*world_id)
                .and_then(|world| world.level(*level_id))
                .map(|level| level.name.clone())
                .unwrap_or_default(),
            Self::EntityDef(id) => project
                .defs
                .entity(*id)
                .map(|def| def.name.clone())
                .unwrap_or_default(),
            Self::EnumDef(id) => project
                .defs
                .enum_def(*id)
                .map(|def| def.name.clone())
                .unwrap_or_default(),
            Self::TilesetDef(id) => project
                .defs
                .tileset(*id)
                .map(|def| def.name.clone())
                .unwrap_or_default(),
            Self::LayerDef(id) => project
                .defs
                .layer(*id)
                .map(|def| def.name.clone())
                .unwrap_or_default(),
            Self::LevelField(id) => project
                .defs
                .level_fields
                .iter()
                .find(|field| field.id == *id)
                .map(|field| field.name.clone())
                .unwrap_or_default(),
        }
    }

    /// Returns true when the referenced asset still exists in `project`.
    pub fn exists(&self, project: &Project) -> bool {
        match self {
            Self::Root | Self::Category(_) => true,
            Self::World(id) => project.world(*id).is_some(),
            Self::Level { world_id, level_id } => project
                .world(*world_id)
                .is_some_and(|world| world.level(*level_id).is_some()),
            Self::EntityDef(id) => project.defs.entity(*id).is_some(),
            Self::EnumDef(id) => project.defs.enum_def(*id).is_some(),
            Self::TilesetDef(id) => project.defs.tileset(*id).is_some(),
            Self::LayerDef(id) => project.defs.layer(*id).is_some(),
            Self::LevelField(id) => project
                .defs
                .level_fields
                .iter()
                .any(|field| field.id == *id),
        }
    }

    /// Direct children of this node in project order.
    pub fn children(&self, project: &Project) -> Vec<AssetNode> {
        match self {
            Self::Root => AssetCategory::ALL.into_iter().map(Self::Category).collect(),
            Self::Category(category) => match category {
                AssetCategory::Worlds => project
                    .worlds
                    .iter()
                    .map(|world| Self::World(world.id))
                    .collect(),
                AssetCategory::Entities => project
                    .defs
                    .entities
                    .iter()
                    .map(|def| Self::EntityDef(def.id))
                    .collect(),
                AssetCategory::Enums => project
                    .defs
                    .enums
                    .iter()
                    .map(|def| Self::EnumDef(def.id))
                    .collect(),
                AssetCategory::Tilesets => project
                    .defs
                    .tilesets
                    .iter()
                    .map(|def| Self::TilesetDef(def.id))
                    .collect(),
                AssetCategory::Layers => project
                    .defs
                    .layers
                    .iter()
                    .map(|def| Self::LayerDef(def.id))
                    .collect(),
                AssetCategory::LevelFields => project
                    .defs
                    .level_fields
                    .iter()
                    .map(|field| Self::LevelField(field.id))
                    .collect(),
            },
            Self::World(world_id) => project
                .world(*world_id)
                .map(|world| {
                    world
                        .levels
                        .iter()
                        .map(|level| Self::Level {
                            world_id: *world_id,
                            level_id: level.id,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            Self::Level { .. }
            | Self::EntityDef(_)
            | Self::EnumDef(_)
            | Self::TilesetDef(_)
            | Self::LayerDef(_)
            | Self::LevelField(_) => Vec::new(),
        }
    }

    /// Document opened when this node is activated, if it targets a document.
    pub fn doc_kind(&self) -> Option<DocKind> {
        match self {
            Self::World(id) => Some(DocKind::World(*id)),
            Self::Level { level_id, .. } => Some(DocKind::Level(*level_id)),
            Self::EntityDef(id) => Some(DocKind::EntityDef(*id)),
            Self::EnumDef(id) => Some(DocKind::EnumDef(*id)),
            Self::TilesetDef(id) => Some(DocKind::TilesetDef(*id)),
            Self::LayerDef(id) => Some(DocKind::LayerDef(*id)),
            Self::Root | Self::Category(_) | Self::LevelField(_) => None,
        }
    }

    /// Parent directory node for this node, if any.
    pub fn parent_container(&self) -> Option<AssetNode> {
        match self {
            Self::Root => None,
            Self::Category(_) => Some(Self::Root),
            Self::World(_) => Some(Self::Category(AssetCategory::Worlds)),
            Self::Level { world_id, .. } => Some(Self::World(*world_id)),
            Self::EntityDef(_) => Some(Self::Category(AssetCategory::Entities)),
            Self::EnumDef(_) => Some(Self::Category(AssetCategory::Enums)),
            Self::TilesetDef(_) => Some(Self::Category(AssetCategory::Tilesets)),
            Self::LayerDef(_) => Some(Self::Category(AssetCategory::Layers)),
            Self::LevelField(_) => Some(Self::Category(AssetCategory::LevelFields)),
        }
    }
}

/// Resolves the folder/container shown in the Split view content area for
/// `selected`. Leaves show their parent folder with the leaf highlighted.
pub fn container_for(project: &Project, selected: Option<&AssetNode>) -> AssetNode {
    let Some(node) = selected else {
        return AssetNode::Root;
    };
    if !node.exists(project) {
        return AssetNode::Root;
    }
    if node.is_dir() {
        return node.clone();
    }
    match node.parent_container() {
        Some(parent) if parent.exists(project) => parent,
        _ => AssetNode::Root,
    }
}

/// Returns the breadcrumb path from [`AssetNode::Root`] down to `node`.
pub fn breadcrumb_path(project: &Project, node: &AssetNode) -> Vec<AssetNode> {
    let mut path = Vec::new();
    let mut current = if node.exists(project) {
        Some(node.clone())
    } else {
        Some(AssetNode::Root)
    };
    while let Some(item) = current {
        let next = item.parent_container();
        path.push(item);
        if path.len() > 8 {
            break;
        }
        current = next;
    }
    path.reverse();
    if path.is_empty() {
        path.push(AssetNode::Root);
    }
    path
}

/// Lists every directory node that exists in `project`.
pub fn existing_dir_nodes(project: &Project) -> Vec<AssetNode> {
    let mut dirs = Vec::with_capacity(2 + AssetCategory::ALL.len() + project.worlds.len());
    dirs.push(AssetNode::Root);
    dirs.extend(AssetCategory::ALL.into_iter().map(AssetNode::Category));
    dirs.extend(
        project
            .worlds
            .iter()
            .map(|world| AssetNode::World(world.id)),
    );
    dirs
}
