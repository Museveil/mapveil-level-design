//! Parallax layer data model and viewport repeat-range calculation.
//!
//! Designed for 1:1 export to **Godot 4.5+ `Parallax2D`**:
//! - `speed` → `scroll_scale`
//! - `offset` → `scroll_offset`
//! - resolved repeat size → `repeat_size`
//! - `auto_scroll` → `autoscroll`

use crate::id::{EntityId, LayerDefId, TilesetDefId};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Hard per-axis cap on editor viewport repeat copies to prevent freezes on tiny periods.
pub const MAX_PARALLAX_REPEATS_PER_AXIS: i32 = 64;
/// Minimum repeat period (in world pixels) accepted during editor rendering.
pub const MIN_PARALLAX_REPEAT_PX: f32 = 8.0;

fn default_camera_view_size() -> glam::UVec2 {
    glam::UVec2::new(320, 180)
}

/// Built-in non-deletable preview camera owned by each [`crate::level::Level`].
/// Drives all `Parallax` layers in that level instead of the editor canvas scroll.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallaxCamera {
    /// Manual position offset relative to the level center (`Vec2::ZERO` = centered).
    #[serde(default)]
    pub pos: Vec2,
    /// Virtual viewport frame dimensions in world pixels (default `320×180`).
    #[serde(default = "default_camera_view_size")]
    pub view_size: glam::UVec2,
    /// Optional entity in the same level that this camera follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_entity: Option<EntityId>,
}

impl Default for ParallaxCamera {
    fn default() -> Self {
        Self {
            pos: Vec2::ZERO,
            view_size: default_camera_view_size(),
            follow_entity: None,
        }
    }
}

impl ParallaxCamera {
    /// Returns `true` when the camera is in its default centered, unattached state.
    pub fn is_default(&self) -> bool {
        self.pos == Vec2::ZERO
            && self.view_size == default_camera_view_size()
            && self.follow_entity.is_none()
    }

    /// Resolves the effective camera offset relative to `level_size * 0.5`.
    /// When `follow_entity` points to an entity present in `level`, returns that
    /// entity's position relative to the level center; otherwise returns `self.pos`.
    pub fn resolved_delta(&self, level: &crate::level::Level) -> Vec2 {
        if let Some(eid) = self.follow_entity {
            if let Some(ent) = level.entity(eid) {
                let half = Vec2::new(level.size_px.x as f32 * 0.5, level.size_px.y as f32 * 0.5);
                return Vec2::new(ent.pos_px.x as f32, ent.pos_px.y as f32) - half;
            }
        }
        self.pos
    }
}

/// Source visual rendered by a [`ParallaxItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParallaxSource {
    /// Image picked from a Mapveil image-collection or atlas tileset.
    Image {
        tileset_id: TilesetDefId,
        tile_id: u32,
    },
    /// Specific layer in the same level (follows the level's own layer order).
    Layer { layer_def_id: LayerDefId },
    /// All layers matching `tag` in the same level.
    LayerTag { tag: String },
}

/// How the repeat period is determined when `loop_x` / `loop_y` is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum RepeatMode {
    /// Use the image's scaled natural pixel dimensions.
    #[default]
    AutoSource,
    /// Use the owning level's `size_px`.
    LevelSize,
    /// Explicit repeat period in pixels.
    Custom(Vec2),
}

/// Built-in presets for quickly configuring common parallax planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallaxPreset {
    Sky,
    FarMountains,
    MidHills,
    NearTreesForeground,
}

impl ParallaxPreset {
    pub const ALL: [Self; 4] = [
        Self::Sky,
        Self::FarMountains,
        Self::MidHills,
        Self::NearTreesForeground,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::FarMountains => "Far Mountains",
            Self::MidHills => "Mid Hills",
            Self::NearTreesForeground => "Near Trees (FG)",
        }
    }

    /// Applies this preset's speed, loop, and name defaults to `item`.
    pub fn apply(self, item: &mut ParallaxItem) {
        match self {
            Self::Sky => {
                item.speed = Vec2::ZERO;
                item.loop_x = true;
                item.loop_y = false;
                item.auto_scroll = Vec2::ZERO;
                item.opacity = 1.0;
            }
            Self::FarMountains => {
                item.speed = Vec2::new(0.2, 0.05);
                item.loop_x = true;
                item.loop_y = false;
                item.auto_scroll = Vec2::ZERO;
                item.opacity = 1.0;
            }
            Self::MidHills => {
                item.speed = Vec2::new(0.5, 0.1);
                item.loop_x = true;
                item.loop_y = false;
                item.auto_scroll = Vec2::ZERO;
                item.opacity = 1.0;
            }
            Self::NearTreesForeground => {
                item.speed = Vec2::new(1.25, 1.0);
                item.loop_x = true;
                item.loop_y = false;
                item.auto_scroll = Vec2::ZERO;
                item.opacity = 0.95;
            }
        }
    }
}

/// Prefix identifying Mapveil Parallax clipboard payloads across layers and levels.
pub const PARALLAX_CLIPBOARD_PREFIX: &str = "MAPVEIL_PARALLAX_V1:";

/// One parallax plane inside a [`crate::layer::LayerData::Parallax`] layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParallaxItem {
    /// Stable per-layer item identifier.
    pub id: u64,
    /// Human-readable item label.
    pub name: String,
    /// Optional collapsible UI group label inside the Parallax panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Whether this item is rendered.
    pub visible: bool,
    /// Visual source (image or reserved layer tag).
    pub source: ParallaxSource,
    /// Camera follow factor (`scroll_scale` in Godot `Parallax2D`).
    pub speed: Vec2,
    /// Repeat infinitely along the horizontal axis.
    pub loop_x: bool,
    /// Repeat infinitely along the vertical axis.
    pub loop_y: bool,
    /// Strategy for determining the repeat period.
    #[serde(default)]
    pub repeat_mode: RepeatMode,
    /// Extra gap between repeated copies in world pixels.
    #[serde(default)]
    pub repeat_gap: Vec2,
    /// Initial position offset relative to the level origin (`scroll_offset` in Godot `Parallax2D`).
    #[serde(default)]
    pub offset: Vec2,
    /// Image draw scale multiplier.
    #[serde(default = "default_scale")]
    pub scale: Vec2,
    /// Continuous drift speed in pixels per second (`autoscroll` in Godot `Parallax2D`).
    #[serde(default)]
    pub auto_scroll: Vec2,
    /// Alpha opacity in `0.0..=1.0`.
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// RGBA color tint multiplier.
    #[serde(default = "default_tint")]
    pub tint: [u8; 4],
}

fn default_scale() -> Vec2 {
    Vec2::ONE
}

fn default_opacity() -> f32 {
    1.0
}

fn default_tint() -> [u8; 4] {
    [255, 255, 255, 255]
}

impl ParallaxItem {
    /// Creates a new visible parallax item pointing to `(tileset_id, tile_id)`.
    pub fn new_image(
        id: u64,
        name: impl Into<String>,
        tileset_id: TilesetDefId,
        tile_id: u32,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            group: None,
            visible: true,
            source: ParallaxSource::Image {
                tileset_id,
                tile_id,
            },
            speed: Vec2::new(0.5, 0.0),
            loop_x: true,
            loop_y: false,
            repeat_mode: RepeatMode::AutoSource,
            repeat_gap: Vec2::ZERO,
            offset: Vec2::ZERO,
            scale: Vec2::ONE,
            auto_scroll: Vec2::ZERO,
            opacity: 1.0,
            tint: [255, 255, 255, 255],
        }
    }

    /// Creates a new visible parallax item driven by all layers matching `tag`.
    pub fn new_layer_tag(id: u64, name: impl Into<String>, tag: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            group: None,
            visible: true,
            source: ParallaxSource::LayerTag { tag: tag.into() },
            speed: Vec2::new(0.5, 0.0),
            loop_x: true,
            loop_y: false,
            repeat_mode: RepeatMode::LevelSize,
            repeat_gap: Vec2::ZERO,
            offset: Vec2::ZERO,
            scale: Vec2::ONE,
            auto_scroll: Vec2::ZERO,
            opacity: 1.0,
            tint: [255, 255, 255, 255],
        }
    }

    /// Resolves the repeat period in world pixels for `AutoSource` / `LevelSize` / `Custom`.
    pub fn resolved_repeat_size(&self, source_size_px: Vec2, level_size_px: Vec2) -> Vec2 {
        let base = match self.repeat_mode {
            RepeatMode::AutoSource => source_size_px * self.scale.max(Vec2::splat(0.01)),
            RepeatMode::LevelSize => level_size_px,
            RepeatMode::Custom(v) => v,
        };
        Vec2::new(
            (base.x + self.repeat_gap.x).max(MIN_PARALLAX_REPEAT_PX),
            (base.y + self.repeat_gap.y).max(MIN_PARALLAX_REPEAT_PX),
        )
    }
}

/// Computes the inclusive repeat-index range `[start..=end]` covering `[view_min, view_max]`.
/// When `enabled` is `false`, returns `(0, 0)`. Always clamped to [`MAX_PARALLAX_REPEATS_PER_AXIS`].
pub fn compute_repeat_range(
    enabled: bool,
    origin: f32,
    item_span: f32,
    period: f32,
    view_min: f32,
    view_max: f32,
) -> (i32, i32) {
    if !enabled {
        return (0, 0);
    }
    let safe_period = period.max(MIN_PARALLAX_REPEAT_PX);
    let safe_span = item_span.max(1.0);
    let start = ((view_min - origin - safe_span) / safe_period).floor() as i32;
    let end = ((view_max - origin) / safe_period).ceil() as i32;
    let span = end
        .saturating_sub(start)
        .clamp(0, MAX_PARALLAX_REPEATS_PER_AXIS);
    (start, start.saturating_add(span))
}

/// Returns clones of `items` reassigned fresh sequential IDs starting at `next_start_id`.
pub fn assign_fresh_ids(items: &[ParallaxItem], next_start_id: u64) -> Vec<ParallaxItem> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let mut copy = item.clone();
            copy.id = next_start_id.saturating_add(i as u64);
            copy
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeat_range_disabled_returns_single_instance() {
        assert_eq!(
            compute_repeat_range(false, 0.0, 64.0, 64.0, -500.0, 500.0),
            (0, 0)
        );
    }

    #[test]
    fn repeat_range_covers_negative_and_positive_viewport() {
        let (start, end) = compute_repeat_range(true, 10.0, 100.0, 100.0, -250.0, 250.0);
        assert!(start as f32 * 100.0 + 10.0 <= -250.0);
        assert!(end as f32 * 100.0 + 10.0 + 100.0 >= 250.0);
    }

    #[test]
    fn repeat_range_caps_tiny_period_to_safety_limit() {
        let (start, end) = compute_repeat_range(true, 0.0, 1.0, 1.0, -10000.0, 10000.0);
        assert!(end - start <= MAX_PARALLAX_REPEATS_PER_AXIS);
    }

    #[test]
    fn parallax_item_serde_round_trip() -> Result<(), ron::Error> {
        let mut item = ParallaxItem::new_image(7, "Mountains", TilesetDefId(2), 3);
        item.group = Some("Background".to_string());
        ParallaxPreset::FarMountains.apply(&mut item);
        let raw = ron::to_string(&item)?;
        let decoded: ParallaxItem = ron::from_str(&raw)?;
        assert_eq!(decoded, item);
        Ok(())
    }

    #[test]
    fn assign_fresh_ids_is_sequential() {
        let a = ParallaxItem::new_image(1, "Sky", TilesetDefId(1), 0);
        let b = ParallaxItem::new_layer_tag(2, "Clouds", "bg_far");
        let cloned = assign_fresh_ids(&[a, b], 10);
        assert_eq!(
            cloned.iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![10, 11]
        );
    }

    #[test]
    fn parallax_camera_defaults_and_serde_round_trip() -> Result<(), ron::Error> {
        let cam = ParallaxCamera::default();
        assert!(cam.is_default());
        assert_eq!(cam.view_size, glam::UVec2::new(320, 180));
        let custom = ParallaxCamera {
            pos: Vec2::new(40.0, -12.0),
            view_size: glam::UVec2::new(640, 360),
            follow_entity: Some(EntityId(7)),
        };
        assert!(!custom.is_default());
        let raw = ron::to_string(&custom)?;
        let decoded: ParallaxCamera = ron::from_str(&raw)?;
        assert_eq!(decoded, custom);
        Ok(())
    }
}
