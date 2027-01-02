//! Helper routines extracted from `canvas.rs`: floating inspector window,
//! same-depth neighbor lookup, and cached `erase_rules_below` cell map.

use std::cell::RefCell;
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};

use egui::{vec2, Rect, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::floating_window::{floating_window, FloatingWindowState};
use mv_canvas::widgets::primitives::hud;
use mv_core::auto_rules_eval::evaluate_auto_rules_with_tile_filters;
use mv_core::id::{AutoRuleId, LayerDefId, LevelId};
use mv_core::layer::{LayerData, LayerKind};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::viewport::Viewport;

/// Transient state for level canvas view, managing viewport and floating properties.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelCanvasState {
    /// 2D coordinate viewport.
    pub viewport: Viewport,
    /// Floating inspector window state.
    pub floating_window: FloatingWindowState,
    /// Whether the floating properties panel is rendered on the canvas (defaults to false).
    pub show_floating_properties: bool,
    /// Whether grid snapping is enabled for tools.
    pub grid_snap: bool,
    /// Whether the visual grid is displayed.
    pub grid_visible: bool,
    pub intgrid_overlay: bool,
    pub collisions_visible: bool,
    pub auto_rules_visible: bool,
    /// When `true`, Parallax layers react to camera pan and `auto_scroll`.
    /// When `false`, they render flat (`speed = 1.0`, no drift) for alignment.
    pub parallax_preview: bool,
    /// Advances `parallax_time` for live `auto_scroll` preview.
    pub parallax_playing: bool,
    /// Accumulated preview time in seconds for parallax `auto_scroll`.
    pub parallax_time: f64,
    /// Whether initial auto-fit has completed.
    pub initialized: bool,
    /// When `true`, this level view is strictly isolated: no neighbor levels are
    /// rendered and clicking outside the level never jumps to another level.
    pub isolated: bool,
    /// Optional entity to focus/center on the next frame with a valid canvas rect.
    pub pending_focus_entity: Option<mv_core::id::EntityId>,
}

impl Default for LevelCanvasState {
    fn default() -> Self {
        Self {
            viewport: Viewport::default(),
            floating_window: FloatingWindowState::default(),
            show_floating_properties: false,
            grid_snap: true,
            grid_visible: true,
            intgrid_overlay: true,
            collisions_visible: false,
            auto_rules_visible: true,
            parallax_preview: true,
            parallax_playing: false,
            parallax_time: 0.0,
            initialized: false,
            isolated: false,
            pending_focus_entity: None,
        }
    }
}

impl LevelCanvasState {
    /// Fits the viewport to frame the given level within `canvas_rect`.
    pub fn fit_to_level(&mut self, level: &Level, canvas_rect: Rect) {
        if canvas_rect.width() <= 0.0 || canvas_rect.height() <= 0.0 {
            return;
        }

        let level_w = (level.size_px.x as f32).max(1.0);
        let level_h = (level.size_px.y as f32).max(1.0);

        let pad_w = (canvas_rect.width() - 64.0).max(32.0);
        let pad_h = (canvas_rect.height() - 64.0).max(32.0);

        let scale_x = pad_w / level_w;
        let scale_y = pad_h / level_h;
        let target_zoom = scale_x.min(scale_y).clamp(self.viewport.min_zoom, 2.0);

        self.viewport.set_zoom(target_zoom);

        // Center level bounding box inside canvas rect
        let level_center_world = glam::vec2(
            level.world_pos.x as f32 + level_w * 0.5,
            level.world_pos.y as f32 + level_h * 0.5,
        );
        let center_offset = (canvas_rect.center() - canvas_rect.min)
            - vec2(level_center_world.x, level_center_world.y) * target_zoom;
        self.viewport.pan = center_offset;
        self.viewport.screen_rect = canvas_rect;
        self.initialized = true;
    }

    /// Centers the viewport onto `entity_id` inside `level` within `canvas_rect`.
    /// Returns `true` when the entity was found and focused.
    pub fn focus_entity(
        &mut self,
        level: &Level,
        entity_id: mv_core::id::EntityId,
        canvas_rect: Rect,
    ) -> bool {
        if canvas_rect.width() <= 0.0 || canvas_rect.height() <= 0.0 {
            self.pending_focus_entity = Some(entity_id);
            return false;
        }
        let Some(entity) = level.entity(entity_id) else {
            return false;
        };

        let target_zoom = self
            .viewport
            .zoom
            .max(1.0)
            .clamp(self.viewport.min_zoom, 2.5);
        self.viewport.set_zoom(target_zoom);

        let entity_center_world = glam::vec2(
            (level.world_pos.x + entity.pos_px.x) as f32 + entity.size_px.x as f32 * 0.5,
            (level.world_pos.y + entity.pos_px.y) as f32 + entity.size_px.y as f32 * 0.5,
        );
        let center_offset = (canvas_rect.center() - canvas_rect.min)
            - vec2(entity_center_world.x, entity_center_world.y) * target_zoom;
        self.viewport.pan = center_offset;
        self.viewport.screen_rect = canvas_rect;
        self.initialized = true;
        self.pending_focus_entity = None;
        true
    }
}

/// Renders the floating properties window hosting applicable inspector sections.
pub(crate) fn render_floating_inspector(
    ui: &mut Ui,
    canvas_rect: Rect,
    level: &Level,
    state: &mut LevelCanvasState,
    inspector_sections: &mut [Box<dyn InspectorSection>],
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    floating_window(
        ui,
        level.id,
        "PROPERTIES",
        canvas_rect,
        &mut state.floating_window,
        |ui| {
            let sel = cx.selection().clone();
            let mut any_rendered = false;

            for section in inspector_sections.iter_mut() {
                if section.applies(&sel) {
                    section.ui(ui, cx, &sel);
                    any_rendered = true;
                }
            }

            if !any_rendered {
                ui.horizontal(|ui| {
                    hud(ui, "LEVEL", t.faint);
                    ui.label(
                        egui::RichText::new(&level.name)
                            .strong()
                            .color(t.ink_strong),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    hud(ui, "POSITION", t.faint);
                    ui.label(format!("{}, {}", level.world_pos.x, level.world_pos.y));
                });
                ui.horizontal(|ui| {
                    hud(ui, "SIZE", t.faint);
                    ui.label(format!("{} x {} px", level.size_px.x, level.size_px.y));
                });
                ui.horizontal(|ui| {
                    hud(ui, "DEPTH", t.faint);
                    ui.label(format!("{}", level.world_depth));
                });
                ui.horizontal(|ui| {
                    hud(ui, "LAYERS", t.faint);
                    ui.label(format!("{}", level.layers.len()));
                });
            }
        },
    );
}

/// Returns all sibling levels in the same world and at the same `world_depth` as `active`.
pub fn neighbor_levels<'a>(project: &'a Project, active: &Level) -> Vec<&'a Level> {
    let Some(world) = project
        .worlds
        .iter()
        .find(|w| w.levels.iter().any(|l| l.id == active.id))
    else {
        return Vec::new();
    };
    world
        .levels
        .iter()
        .filter(|l| l.id != active.id && l.world_depth == active.world_depth)
        .collect()
}

/// Computes, for each layer in `project.defs.layers`, the set of grid cells `(x, y)` erased
/// by **higher** visible layers whose active auto-rules have `erase_rules_below == true`.
pub(crate) fn compute_erased_above_map(
    level: &Level,
    project: &Project,
    active_world: Option<&World>,
) -> HashMap<LayerDefId, HashSet<(i32, i32)>> {
    type ErasedMap = HashMap<LayerDefId, HashSet<(i32, i32)>>;
    thread_local! {
        static ERASED_CACHE: RefCell<HashMap<LevelId, (u64, ErasedMap)>> =
            RefCell::new(HashMap::new());
    }

    let any_erase = project.defs.layers.iter().any(|d| {
        d.layer_has_auto_rules()
            && d.auto_rule_groups
                .iter()
                .filter(|g| g.active)
                .flat_map(|g| &g.rules)
                .any(|r| r.active && r.erase_rules_below)
    });
    if !any_erase {
        return HashMap::new();
    }

    let ordered_ids = level.ordered_layer_def_ids(&project.defs.layers);
    let mut fp_hasher = DefaultHasher::new();
    level.id.hash(&mut fp_hasher);
    level.biome.hash(&mut fp_hasher);
    for &def_id in &ordered_ids {
        let Some(def) = project.defs.layer(def_id) else {
            continue;
        };
        def.id.hash(&mut fp_hasher);
        active_world
            .is_none_or(|w| w.layer_renders_in_world(def, &project.defs.layers))
            .hash(&mut fp_hasher);
        if let Some(inst) = level.layer(def.id) {
            inst.visible.hash(&mut fp_hasher);
            inst.auto_seed.hash(&mut fp_hasher);
            if let LayerData::IntGrid(ref g) = inst.data {
                g.width().hash(&mut fp_hasher);
                g.height().hash(&mut fp_hasher);
                for y in 0..g.height() {
                    for x in 0..g.width() {
                        g.get(x, y).hash(&mut fp_hasher);
                    }
                }
            }
        }
        let has_erase = def
            .auto_rule_groups
            .iter()
            .filter(|g| g.active)
            .flat_map(|g| &g.rules)
            .any(|r| r.active && r.erase_rules_below);
        has_erase.hash(&mut fp_hasher);
        if has_erase {
            for g in &def.auto_rule_groups {
                g.id.hash(&mut fp_hasher);
                g.active.hash(&mut fp_hasher);
                for r in &g.rules {
                    r.id.hash(&mut fp_hasher);
                    r.active.hash(&mut fp_hasher);
                    r.erase_rules_below.hash(&mut fp_hasher);
                    r.pattern.hash(&mut fp_hasher);
                    r.exclude_pattern.hash(&mut fp_hasher);
                    r.require_pattern.hash(&mut fp_hasher);
                    r.size.hash(&mut fp_hasher);
                    r.chance.to_bits().hash(&mut fp_hasher);
                    r.break_on_match.hash(&mut fp_hasher);
                    r.flip_x.hash(&mut fp_hasher);
                    r.flip_y.hash(&mut fp_hasher);
                    r.x_modulo.hash(&mut fp_hasher);
                    r.y_modulo.hash(&mut fp_hasher);
                    r.x_offset.hash(&mut fp_hasher);
                    r.y_offset.hash(&mut fp_hasher);
                    r.tile_rects.hash(&mut fp_hasher);
                    r.tile_mode.hash(&mut fp_hasher);
                    r.pivot_x.to_bits().hash(&mut fp_hasher);
                    r.pivot_y.to_bits().hash(&mut fp_hasher);
                    r.out_of_bounds_value.hash(&mut fp_hasher);
                    r.perlin_active.hash(&mut fp_hasher);
                    r.perlin_seed.hash(&mut fp_hasher);
                    r.perlin_scale.to_bits().hash(&mut fp_hasher);
                    r.perlin_octaves.hash(&mut fp_hasher);
                }
            }
            for ex in &def.exclude_tiles {
                ex.uid.hash(&mut fp_hasher);
                ex.tiles.hash(&mut fp_hasher);
            }
            for rq in &def.require_tiles {
                rq.uid.hash(&mut fp_hasher);
                rq.tiles.hash(&mut fp_hasher);
            }
        }
    }
    let fingerprint = fp_hasher.finish();

    if let Some(hit) = ERASED_CACHE.with(|cache| {
        cache
            .borrow()
            .get(&level.id)
            .filter(|(fp, _)| *fp == fingerprint)
            .map(|(_, map)| map.clone())
    }) {
        return hit;
    }

    let mut cumulative: HashSet<(i32, i32)> = HashSet::new();
    let mut out: ErasedMap = HashMap::new();

    for &def_id in &ordered_ids {
        let Some(def) = project.defs.layer(def_id) else {
            continue;
        };
        if !cumulative.is_empty() {
            out.insert(def.id, cumulative.clone());
        }
        if !active_world.is_none_or(|w| w.layer_renders_in_world(def, &project.defs.layers)) {
            continue;
        }
        let Some(inst) = level.layer(def.id) else {
            continue;
        };
        if !inst.visible || !def.layer_has_auto_rules() {
            continue;
        }
        let erase_rule_ids: HashSet<AutoRuleId> = def
            .auto_rule_groups
            .iter()
            .filter(|g| g.active)
            .flat_map(|g| &g.rules)
            .filter(|r| r.active && r.erase_rules_below)
            .map(|r| r.id)
            .collect();
        if erase_rule_ids.is_empty() {
            continue;
        }

        let (src_grid, src_vals) = if def.kind == LayerKind::Auto {
            let Some(src_id) = def.auto_source_layer_def_id else {
                continue;
            };
            let Some(src_def) = project.defs.layers.iter().find(|l| l.id == src_id) else {
                continue;
            };
            let Some(src_inst) = level.layer(src_id) else {
                continue;
            };
            let LayerData::IntGrid(ref g) = src_inst.data else {
                continue;
            };
            (g, src_def.int_grid_values.as_slice())
        } else {
            let LayerData::IntGrid(ref g) = inst.data else {
                continue;
            };
            (g, def.int_grid_values.as_slice())
        };

        let mut hasher = DefaultHasher::new();
        level.id.hash(&mut hasher);
        def.id.hash(&mut hasher);
        let seed = hasher
            .finish()
            .wrapping_add(inst.auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let biomes: Vec<String> = level.biome.iter().cloned().collect();
        let tiles = evaluate_auto_rules_with_tile_filters(
            src_grid,
            src_vals,
            &def.auto_rule_groups,
            &def.exclude_tiles,
            &def.require_tiles,
            None,
            &biomes,
            None,
            seed,
        );
        for tile in tiles {
            if erase_rule_ids.contains(&tile.rule_id) {
                cumulative.insert((tile.x, tile.y));
            }
        }
    }

    ERASED_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(level.id, (fingerprint, out.clone()));
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::WorldId;

    #[test]
    fn neighbor_levels_filters_by_same_world_and_depth() {
        let mut project = Project::new("Test");
        let mut world = World::new(WorldId(1), "World");
        let sz = glam::UVec2::new(256, 256);
        let mut l1 = Level::new(LevelId(1), "L1", sz);
        l1.world_depth = 0;
        let mut l2 = Level::new(LevelId(2), "L2", sz);
        l2.world_depth = 0;
        let mut l3 = Level::new(LevelId(3), "L3_OtherDepth", sz);
        l3.world_depth = 1;
        world.levels.push(l1.clone());
        world.levels.push(l2);
        world.levels.push(l3);
        project.worlds.push(world);

        let neighbors = neighbor_levels(&project, &l1);
        assert_eq!(neighbors.len(), 1);
        assert_eq!(neighbors[0].id, LevelId(2));
    }
}
