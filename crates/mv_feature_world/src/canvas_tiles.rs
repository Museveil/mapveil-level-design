//! Batched `Tiles`, `Auto`, and `IntGrid` renderer for the World View canvas.

use std::cell::RefCell;
use std::collections::{hash_map::DefaultHasher, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{vec2, Rect};
use mv_core::auto_rules::EvaluatedAutoTile;
use mv_core::auto_rules_eval::evaluate_auto_rules_with_tile_filters;
use mv_core::id::{LayerDefId, LevelId, TilesetDefId};
use mv_core::layer::{LayerData, LayerKind};
use mv_core::level::Level;
use mv_core::world::World;
use mv_ui_api::context::EditorCtx;

use crate::canvas::WorldPerfFrame;

type WorldAutoCache = HashMap<(LevelId, LayerDefId), (u64, Arc<Vec<EvaluatedAutoTile>>)>;

thread_local! {
    static WORLD_AUTO_CACHE: RefCell<WorldAutoCache> = RefCell::new(HashMap::new());
}

struct TexBatch {
    tex: egui::TextureHandle,
    tex_size: egui::Vec2,
    tw: u32,
    th: u32,
    padding: u32,
    stride_x: u32,
    stride_y: u32,
    cols: u32,
    mesh: egui::Mesh,
}

/// Renders a level's `Tiles`, `Auto`, and `IntGrid` layers in World view batched into
/// one `egui::Mesh` per tileset. When `flat_color_block` is `true` (`TileColor` mode),
/// horizontal runs of identical tiles merge into single quads using center-UV sampling.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_world_level_tiles_batched(
    painter: &egui::Painter,
    world: &World,
    level: &Level,
    screen_rect: Rect,
    canvas_rect: Rect,
    scale_x: f32,
    scale_y: f32,
    depth_alpha: f32,
    flat_color_block: bool,
    cx: &EditorCtx,
    perf: &mut WorldPerfFrame,
) {
    let push_tile = |batches: &mut HashMap<TilesetDefId, Option<TexBatch>>,
                     draw_order: &mut Vec<TilesetDefId>,
                     ts_id: TilesetDefId,
                     tile_id: u32,
                     flip_x: bool,
                     flip_y: bool,
                     r: Rect,
                     tint: egui::Color32| {
        let entry = batches.entry(ts_id).or_insert_with(|| {
            let ts = cx.project().defs.tileset(ts_id)?;
            let tex = cx.assets().load_texture(painter.ctx(), &ts.path).ok()?;
            let tex_size = tex.size_vec2();
            if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
                return None;
            }
            let tw = ts.tile_size.x.max(1);
            let th = ts.tile_size.y.max(1);
            let stride_x = tw + ts.spacing;
            let stride_y = th + ts.spacing;
            let eff_w = (tex_size.x as u32).saturating_sub(ts.padding * 2);
            let cols = (eff_w + ts.spacing)
                .checked_div(stride_x)
                .unwrap_or(1)
                .max(1);
            draw_order.push(ts_id);
            Some(TexBatch {
                mesh: egui::Mesh::with_texture(tex.id()),
                tex,
                tex_size,
                tw,
                th,
                padding: ts.padding,
                stride_x,
                stride_y,
                cols,
            })
        });
        let Some(b) = entry.as_mut() else {
            return;
        };
        let col = tile_id % b.cols;
        let row = tile_id / b.cols;
        let px = (b.padding + col * b.stride_x) as f32;
        let py = (b.padding + row * b.stride_y) as f32;
        let mut u0 = px / b.tex_size.x;
        let mut u1 = (px + b.tw as f32) / b.tex_size.x;
        let mut v0 = py / b.tex_size.y;
        let mut v1 = (py + b.th as f32) / b.tex_size.y;
        if flat_color_block {
            let uc = (u0 + u1) * 0.5;
            let vc = (v0 + v1) * 0.5;
            u0 = uc;
            u1 = uc;
            v0 = vc;
            v1 = vc;
        } else {
            if flip_x {
                std::mem::swap(&mut u0, &mut u1);
            }
            if flip_y {
                std::mem::swap(&mut v0, &mut v1);
            }
        }
        let base = b.mesh.vertices.len() as u32;
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.left_top(),
            uv: egui::pos2(u0, v0),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.right_top(),
            uv: egui::pos2(u1, v0),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.right_bottom(),
            uv: egui::pos2(u1, v1),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.left_bottom(),
            uv: egui::pos2(u0, v1),
            color: tint,
        });
        b.mesh
            .indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        let _ = &b.tex;
    };

    let mut fallback_mesh = egui::Mesh::default();
    let mut batches: HashMap<TilesetDefId, Option<TexBatch>> = HashMap::new();
    let mut draw_order: Vec<TilesetDefId> = Vec::new();
    let mut hash_time = Duration::ZERO;
    let mesh_timer = perf.enabled.then(Instant::now);

    let ordered_ids = level.ordered_layer_def_ids(&cx.project().defs.layers);
    for def_id in ordered_ids.into_iter().rev() {
        let Some(def) = cx.project().defs.layer(def_id) else {
            continue;
        };
        if !world.layer_renders_in_world(def, &cx.project().defs.layers) {
            continue;
        }
        let layer_inst = level.layer(def.id);
        if let Some(inst) = layer_inst {
            if !inst.visible {
                continue;
            }
        } else if def.kind != LayerKind::Auto {
            continue;
        }
        let opacity = layer_inst.map_or(1.0, |i| i.opacity.clamp(0.0, 1.0));
        let alpha = (depth_alpha * opacity).clamp(0.0, 1.0);
        let tint = egui::Color32::WHITE.gamma_multiply(alpha);
        let cell_w = def.grid_size.x.max(1) as f32 * scale_x;
        let cell_h = def.grid_size.y.max(1) as f32 * scale_y;

        match def.kind {
            LayerKind::Tiles => {
                if let Some(LayerData::Tiles(grid)) = layer_inst.map(|i| &i.data) {
                    let Some((x0, x1, y0, y1)) = crate::world_tile_cache::visible_grid_range(
                        grid.width(),
                        grid.height(),
                        screen_rect.min.x,
                        screen_rect.min.y,
                        cell_w,
                        cell_h,
                        canvas_rect,
                    ) else {
                        continue;
                    };
                    if flat_color_block {
                        let stride = crate::world_tile_cache::tile_color_lod_stride(cell_w, cell_h);
                        let mut runs = Vec::new();
                        let mut gy = y0;
                        while gy < y1 {
                            runs.clear();
                            crate::world_tile_cache::push_flat_row_runs(
                                &mut runs,
                                gy,
                                x0,
                                x1,
                                stride,
                                |gx| {
                                    grid.get(gx, gy)
                                        .and_then(|c| c.as_ref())
                                        .map(|tr| (tr.tileset_id, tr.tile_id))
                                },
                            );
                            let run_h = (cell_h * stride as f32).max(1.0);
                            for run in &runs {
                                let r = Rect::from_min_size(
                                    egui::pos2(
                                        screen_rect.min.x + run.x as f32 * cell_w,
                                        screen_rect.min.y + run.y as f32 * cell_h,
                                    ),
                                    vec2((run.len as f32 * cell_w).max(1.0), run_h),
                                );
                                push_tile(
                                    &mut batches,
                                    &mut draw_order,
                                    run.tileset_id,
                                    run.tile_id,
                                    false,
                                    false,
                                    r,
                                    tint,
                                );
                            }
                            gy = gy.saturating_add(stride);
                        }
                    } else {
                        for gy in y0..y1 {
                            for gx in x0..x1 {
                                if let Some(Some(tr)) = grid.get(gx, gy) {
                                    let r = Rect::from_min_size(
                                        egui::pos2(
                                            screen_rect.min.x + gx as f32 * cell_w,
                                            screen_rect.min.y + gy as f32 * cell_h,
                                        ),
                                        vec2(cell_w.max(1.0), cell_h.max(1.0)),
                                    );
                                    push_tile(
                                        &mut batches,
                                        &mut draw_order,
                                        tr.tileset_id,
                                        tr.tile_id,
                                        tr.flip_x,
                                        tr.flip_y,
                                        r,
                                        tint,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            LayerKind::Auto | LayerKind::IntGrid => {
                if def.layer_has_auto_rules() {
                    let (src_grid, src_vals) = if def.kind == LayerKind::Auto {
                        let Some(src_id) = def.auto_source_layer_def_id else {
                            continue;
                        };
                        let Some(src_def) = cx.project().defs.layer(src_id) else {
                            continue;
                        };
                        let Some(LayerData::IntGrid(g)) = level.layer(src_id).map(|i| &i.data)
                        else {
                            continue;
                        };
                        (g, src_def.int_grid_values.as_slice())
                    } else {
                        let Some(LayerData::IntGrid(g)) = layer_inst.map(|i| &i.data) else {
                            continue;
                        };
                        (g, def.int_grid_values.as_slice())
                    };
                    let auto_seed = layer_inst.map_or(0, |i| i.auto_seed);
                    if perf.enabled {
                        perf.intgrid_cells +=
                            u64::from(src_grid.width()) * u64::from(src_grid.height());
                    }
                    let hash_timer = perf.enabled.then(Instant::now);
                    let mut h = DefaultHasher::new();
                    level.id.hash(&mut h);
                    def.id.hash(&mut h);
                    let seed = h
                        .finish()
                        .wrapping_add(auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    let mut fp_h = DefaultHasher::new();
                    seed.hash(&mut fp_h);
                    src_grid.width().hash(&mut fp_h);
                    src_grid.height().hash(&mut fp_h);
                    for y in 0..src_grid.height() {
                        for x in 0..src_grid.width() {
                            src_grid.get(x, y).hash(&mut fp_h);
                        }
                    }
                    def.auto_rule_groups.len().hash(&mut fp_h);
                    for g in &def.auto_rule_groups {
                        g.id.hash(&mut fp_h);
                        g.active.hash(&mut fp_h);
                        g.rules.len().hash(&mut fp_h);
                        for r in &g.rules {
                            r.id.hash(&mut fp_h);
                            r.active.hash(&mut fp_h);
                            r.size.hash(&mut fp_h);
                            r.pattern.hash(&mut fp_h);
                            r.exclude_pattern.hash(&mut fp_h);
                            r.require_pattern.hash(&mut fp_h);
                            r.tile_rects.hash(&mut fp_h);
                            r.tile_mode.hash(&mut fp_h);
                            r.pivot_x.to_bits().hash(&mut fp_h);
                            r.pivot_y.to_bits().hash(&mut fp_h);
                            r.chance.to_bits().hash(&mut fp_h);
                            r.break_on_match.hash(&mut fp_h);
                            r.flip_x.hash(&mut fp_h);
                            r.flip_y.hash(&mut fp_h);
                            r.x_modulo.hash(&mut fp_h);
                            r.y_modulo.hash(&mut fp_h);
                            r.x_offset.hash(&mut fp_h);
                            r.y_offset.hash(&mut fp_h);
                            r.checker.hash(&mut fp_h);
                            r.out_of_bounds_value.hash(&mut fp_h);
                            r.perlin_active.hash(&mut fp_h);
                            r.perlin_seed.hash(&mut fp_h);
                            r.perlin_scale.to_bits().hash(&mut fp_h);
                            r.perlin_octaves.hash(&mut fp_h);
                        }
                    }
                    for ex in &def.exclude_tiles {
                        ex.uid.hash(&mut fp_h);
                        ex.tiles.hash(&mut fp_h);
                    }
                    for rq in &def.require_tiles {
                        rq.uid.hash(&mut fp_h);
                        rq.tiles.hash(&mut fp_h);
                    }
                    let fp = fp_h.finish();
                    if let Some(timer) = hash_timer {
                        let elapsed = timer.elapsed();
                        hash_time += elapsed;
                        perf.hash += elapsed;
                    }
                    let tiles = WORLD_AUTO_CACHE.with(|c| {
                        let cached = c
                            .borrow()
                            .get(&(level.id, def.id))
                            .filter(|(cfp, _)| *cfp == fp)
                            .map(|(_, t)| Arc::clone(t));
                        if let Some(t) = cached {
                            t
                        } else {
                            let biomes: Vec<String> = level.biome.iter().cloned().collect();
                            let t = Arc::new(evaluate_auto_rules_with_tile_filters(
                                src_grid,
                                src_vals,
                                &def.auto_rule_groups,
                                &def.exclude_tiles,
                                &def.require_tiles,
                                None,
                                &biomes,
                                None,
                                seed,
                            ));
                            c.borrow_mut()
                                .insert((level.id, def.id), (fp, Arc::clone(&t)));
                            t
                        }
                    });
                    let fallback_ts = def.primary_tileset_id();
                    for tile in tiles.iter().rev() {
                        let Some(ts_id) = tile.tileset_id.or(fallback_ts) else {
                            continue;
                        };
                        let r = Rect::from_min_size(
                            egui::pos2(
                                screen_rect.min.x + tile.x as f32 * cell_w,
                                screen_rect.min.y + tile.y as f32 * cell_h,
                            ),
                            vec2(cell_w.max(1.0), cell_h.max(1.0)),
                        );
                        if !r.intersects(canvas_rect) {
                            continue;
                        }
                        push_tile(
                            &mut batches,
                            &mut draw_order,
                            ts_id,
                            tile.tile_id,
                            tile.flip_x,
                            tile.flip_y,
                            r,
                            egui::Color32::WHITE
                                .gamma_multiply((tile.alpha * alpha).clamp(0.0, 1.0)),
                        );
                    }
                } else if let Some(LayerData::IntGrid(grid)) = layer_inst.map(|i| &i.data) {
                    if perf.enabled {
                        perf.intgrid_cells += u64::from(grid.width()) * u64::from(grid.height());
                    }
                    let mut color_lut = HashMap::<i32, egui::Color32>::new();
                    for v in &def.int_grid_values {
                        color_lut.insert(
                            v.value,
                            egui::Color32::from_rgba_unmultiplied(
                                v.color[0], v.color[1], v.color[2], v.color[3],
                            ),
                        );
                    }
                    for gy in 0..grid.height() {
                        for gx in 0..grid.width() {
                            let Some(&val) = grid.get(gx, gy) else {
                                continue;
                            };
                            if val == 0 {
                                continue;
                            }
                            let c = color_lut
                                .get(&val)
                                .copied()
                                .unwrap_or_else(|| egui::Color32::from_rgb(90, 140, 200))
                                .gamma_multiply(alpha * 0.85);
                            let r = Rect::from_min_size(
                                egui::pos2(
                                    screen_rect.min.x + gx as f32 * cell_w,
                                    screen_rect.min.y + gy as f32 * cell_h,
                                ),
                                vec2(cell_w.max(1.0), cell_h.max(1.0)),
                            );
                            let base = fallback_mesh.vertices.len() as u32;
                            let uv = egui::Pos2::ZERO;
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.left_top(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.right_top(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.right_bottom(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.left_bottom(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.indices.extend_from_slice(&[
                                base,
                                base + 1,
                                base + 2,
                                base,
                                base + 2,
                                base + 3,
                            ]);
                        }
                    }
                }
            }
            LayerKind::Entities | LayerKind::Parallax => {}
        }
    }

    if let Some(timer) = mesh_timer {
        perf.mesh += timer.elapsed().saturating_sub(hash_time);
    }
    if perf.enabled {
        perf.mesh_vertices += fallback_mesh.vertices.len() as u64;
    }
    let submit_timer = perf.enabled.then(Instant::now);
    if !fallback_mesh.is_empty() {
        painter.add(egui::Shape::mesh(fallback_mesh));
    }
    for ts_id in draw_order {
        if let Some(Some(b)) = batches.remove(&ts_id) {
            if perf.enabled {
                perf.mesh_vertices += b.mesh.vertices.len() as u64;
            }
            if !b.mesh.is_empty() {
                painter.add(egui::Shape::mesh(b.mesh));
            }
        }
    }
    if let Some(timer) = submit_timer {
        perf.submit += timer.elapsed();
    }
}
