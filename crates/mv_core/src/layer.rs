//! Layer instances, kinds, and entity instances.

use crate::fields::FieldValues;
use crate::grid::Grid;
use crate::id::{EntityDefId, EntityId, LayerDefId, TilesetDefId};
use crate::iid::Iid;
use glam::{IVec2, UVec2};
use serde::{Deserialize, Serialize};

/// Type classification for layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LayerKind {
    /// Integer-based collision or logic grid.
    IntGrid,
    /// Vector layer containing arbitrary positioned entities.
    Entities,
    /// Tile placement grid referencing tileset cells.
    Tiles,
    /// Reserved rule-based automatic layer (deferred in v1 per ADR-0001).
    Auto,
    /// Multi-item parallax background/foreground layer (Godot 4.5+ `Parallax2D`).
    Parallax,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

/// Reference to a specific tile in a tileset with transformation flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileRef {
    /// Source tileset definition ID.
    pub tileset_id: TilesetDefId,
    /// Index of the tile within the tileset.
    pub tile_id: u32,
    /// Horizontally flipped.
    pub flip_x: bool,
    /// Vertically flipped.
    pub flip_y: bool,
    /// Clockwise 90-degree rotation steps (`0` = 0°, `1` = 90°, `2` = 180°, `3` = 270°).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub rotation: u8,
}

impl TileRef {
    /// Constructs a simple tile reference with no flipping or rotation.
    pub const fn new(tileset_id: TilesetDefId, tile_id: u32) -> Self {
        Self {
            tileset_id,
            tile_id,
            flip_x: false,
            flip_y: false,
            rotation: 0,
        }
    }

    /// Returns a copy rotated 90° clockwise.
    pub const fn rotated_cw(self) -> Self {
        Self {
            rotation: (self.rotation + 1) % 4,
            ..self
        }
    }

    /// Returns a copy rotated 90° counter-clockwise.
    pub const fn rotated_ccw(self) -> Self {
        Self {
            rotation: (self.rotation + 3) % 4,
            ..self
        }
    }

    /// Returns `true` when two tile refs represent the exact same tile and transform.
    pub const fn same_visual(self, other: Self) -> bool {
        self.tileset_id.0 == other.tileset_id.0
            && self.tile_id == other.tile_id
            && self.flip_x == other.flip_x
            && self.flip_y == other.flip_y
            && (self.rotation % 4) == (other.rotation % 4)
    }
}

fn is_zero_f32(v: &f32) -> bool {
    v.abs() <= f32::EPSILON
}

fn is_false_bool(v: &bool) -> bool {
    !*v
}

/// Placed entity instance within an Entities layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityInstance {
    /// Stable entity instance ID.
    pub id: EntityId,
    /// Stable string IID for this entity instance (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Identifier of the entity template definition.
    pub def_id: EntityDefId,
    /// Position in level pixel coordinates.
    pub pos_px: IVec2,
    /// Dimensions in level pixels.
    pub size_px: UVec2,
    /// Entity-specific field values.
    pub fields: FieldValues,
    /// Horizontal flip around the entity pivot (Tiled parity).
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub flip_x: bool,
    /// Vertical flip around the entity pivot (Tiled parity).
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub flip_y: bool,
    /// Clockwise rotation in degrees around the entity pivot, normalized to `[0, 360)`.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub rotation: f32,
}

impl Default for EntityInstance {
    fn default() -> Self {
        Self {
            id: EntityId(0),
            iid: Iid::nil(),
            def_id: EntityDefId(0),
            pos_px: IVec2::ZERO,
            size_px: UVec2::new(16, 16),
            fields: FieldValues::new(),
            flip_x: false,
            flip_y: false,
            rotation: 0.0,
        }
    }
}

/// Content payload carried by a layer instance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LayerData {
    /// Integer grid storing values per cell.
    IntGrid(Grid<i32>),
    /// Tile grid storing optional tile references per cell.
    Tiles(Grid<Option<TileRef>>),
    /// Unordered collection of entity instances.
    Entities(Vec<EntityInstance>),
    /// Reserved data payload for auto-layers (deferred in v1).
    Auto,
    /// Ordered list of parallax items rendered back-to-front within this layer.
    Parallax(Vec<crate::parallax::ParallaxItem>),
}

fn default_one_f32() -> f32 {
    1.0
}

fn is_one_f32(v: &f32) -> bool {
    (*v - 1.0).abs() <= f32::EPSILON
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_zero_ivec2(v: &IVec2) -> bool {
    *v == IVec2::ZERO
}

/// Generates a non-zero pseudo-random seed for auto-layer rendering using `std` only.
pub fn random_auto_seed() -> u64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(nanos);
    hasher.write_u64(seq);
    let val = hasher.finish();
    if val == 0 {
        1
    } else {
        val
    }
}

/// Concrete layer instance attached to a level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerInstance {
    /// Stable string IID for this layer instance (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Identifier of the defining layer template.
    pub def_id: LayerDefId,
    /// Visibility toggle state.
    pub visible: bool,
    /// Per-level opacity multiplier in `0.0..=1.0`.
    #[serde(default = "default_one_f32", skip_serializing_if = "is_one_f32")]
    pub opacity: f32,
    /// Per-level pixel rendering offset.
    #[serde(default, skip_serializing_if = "is_zero_ivec2")]
    pub px_offset: IVec2,
    /// Per-level random seed for auto-layer rendering (`0` = unset/default).
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub auto_seed: u64,
    /// Per-level documentation note (does not modify `LayerDef::doc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Optional per-level group override used by the Editor Layers panel.
    /// `None` inherits from `LayerDef::ui_tags.first()`, `Some("")` means ungrouped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_group: Option<String>,
    /// Additional stacked tiles per `(x, y)` cell for `LayerData::Tiles`.
    /// Distinct tiles may stack on the same cell; identical tiles are rejected.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tile_overlays: std::collections::BTreeMap<(u32, u32), Vec<TileRef>>,
    /// Monotonic per-layer change signal persisted to disk so Live Sync and importers
    /// can detect which layer(s) need updating.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub sync_rev: u64,
    /// Layer cell or entity data.
    pub data: LayerData,
}

/// Increments a monotonic sync revision counter, skipping `0` (unset).
pub fn bump_sync_rev(rev: &mut u64) {
    *rev = rev.wrapping_add(1);
    if *rev == 0 {
        *rev = 1;
    }
}

/// Returns `true` when two layer instances differ in any content or metadata field
/// other than `sync_rev`.
pub fn layer_content_changed(a: &LayerInstance, b: &LayerInstance) -> bool {
    a.iid != b.iid
        || a.def_id != b.def_id
        || a.visible != b.visible
        || a.opacity != b.opacity
        || a.px_offset != b.px_offset
        || a.auto_seed != b.auto_seed
        || a.doc != b.doc
        || a.ui_group != b.ui_group
        || a.tile_overlays != b.tile_overlays
        || a.data != b.data
}

impl LayerInstance {
    /// Creates a new layer instance.
    pub fn new(def_id: LayerDefId, data: LayerData) -> Self {
        Self {
            iid: Iid::nil(),
            def_id,
            visible: true,
            opacity: 1.0,
            px_offset: IVec2::ZERO,
            auto_seed: 0,
            doc: None,
            ui_group: None,
            tile_overlays: std::collections::BTreeMap::new(),
            sync_rev: 0,
            data,
        }
    }

    /// Returns the kind corresponding to the current layer data payload.
    pub fn kind(&self) -> LayerKind {
        match &self.data {
            LayerData::IntGrid(_) => LayerKind::IntGrid,
            LayerData::Tiles(_) => LayerKind::Tiles,
            LayerData::Entities(_) => LayerKind::Entities,
            LayerData::Auto => LayerKind::Auto,
            LayerData::Parallax(_) => LayerKind::Parallax,
        }
    }
}

#[cfg(test)]
mod transform_serde_tests {
    use super::*;

    #[test]
    fn entity_transform_round_trips_and_defaults_for_legacy_ron() -> Result<(), ron::Error> {
        let ent = EntityInstance {
            id: EntityId(7),
            def_id: EntityDefId(3),
            flip_x: true,
            flip_y: false,
            rotation: 90.0,
            ..Default::default()
        };
        let encoded = ron::to_string(&ent)?;
        let decoded: EntityInstance = ron::from_str(&encoded)?;
        assert!(decoded.flip_x);
        assert!(!decoded.flip_y);
        assert_eq!(decoded.rotation, 90.0);

        let legacy = "(id:(7),def_id:(3),pos_px:(0,0),size_px:(16,16),fields:(values:{}))";
        let legacy_ent: EntityInstance = ron::from_str(legacy)?;
        assert!(!legacy_ent.flip_x);
        assert!(!legacy_ent.flip_y);
        assert_eq!(legacy_ent.rotation, 0.0);
        Ok(())
    }
}
