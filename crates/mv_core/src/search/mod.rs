//! Pure-Rust search and ranking engine for Mapveil projects.
//!
//! Searches worlds, levels, entity instances (def name, ID/IID, tags, and
//! optional field values), and project definitions (entities, layers, enums,
//! tilesets, level custom fields) with zero UI or filesystem dependencies.

mod engine;
mod scoring;

#[cfg(test)]
mod tests;

pub use engine::search_project;
pub use scoring::score_match;

use crate::id::{
    EntityDefId, EntityId, EnumDefId, FieldDefId, LayerDefId, LevelId, TilesetDefId, WorldId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchScope {
    /// Search everything in the project.
    #[default]
    All,
    /// Restrict results to entities inside `level_id` (and that level itself).
    CurrentLevel(LevelId),
    /// Restrict results to levels and entities inside `world_id` (and that world itself).
    CurrentWorld(WorldId),
    /// Search only project definitions (entities, layers, enums, tilesets, level fields).
    Definitions,
    /// Search only worlds and levels.
    LevelsAndWorlds,
    /// Search only levels across all worlds.
    LevelsOnly,
    /// Search only worlds.
    WorldsOnly,
}

/// Logical category of a search hit, used for grouped display and icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SearchCategory {
    /// Worlds (`.mvw`).
    World,
    /// Levels (`.mvlevel`).
    Level,
    /// Concrete entity instances placed in levels.
    EntityInstance,
    /// Entity / Layer / Enum / Tileset / LevelField definitions.
    Definition,
}

impl SearchCategory {
    /// Human-readable category heading.
    pub const fn label(self) -> &'static str {
        match self {
            Self::World => "Worlds",
            Self::Level => "Levels",
            Self::EntityInstance => "Entities in Levels",
            Self::Definition => "Definitions",
        }
    }
}

/// Specific object referenced by a [`SearchHit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchHitKind {
    World(WorldId),
    Level {
        world_id: WorldId,
        level_id: LevelId,
    },
    EntityInstance {
        world_id: WorldId,
        level_id: LevelId,
        entity_id: EntityId,
        def_id: EntityDefId,
    },
    EntityDef(EntityDefId),
    LayerDef(LayerDefId),
    EnumDef(EnumDefId),
    TilesetDef(TilesetDefId),
    LevelField(FieldDefId),
}

impl SearchHitKind {
    /// Category bucket for grouped display.
    pub const fn category(self) -> SearchCategory {
        match self {
            Self::World(_) => SearchCategory::World,
            Self::Level { .. } => SearchCategory::Level,
            Self::EntityInstance { .. } => SearchCategory::EntityInstance,
            Self::EntityDef(_)
            | Self::LayerDef(_)
            | Self::EnumDef(_)
            | Self::TilesetDef(_)
            | Self::LevelField(_) => SearchCategory::Definition,
        }
    }
}

/// One ranked search match returned by [`search_project`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub kind: SearchHitKind,
    pub title: String,
    pub subtitle: String,
    pub score: i32,
}

/// Options controlling [`search_project`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    pub scope: SearchScope,
    pub active_level: Option<LevelId>,
    pub active_world: Option<WorldId>,
    pub include_field_values: bool,
    pub prioritize_active_context: bool,
    pub max_results: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            scope: SearchScope::All,
            active_level: None,
            active_world: None,
            include_field_values: true,
            prioritize_active_context: true,
            max_results: 50,
        }
    }
}
