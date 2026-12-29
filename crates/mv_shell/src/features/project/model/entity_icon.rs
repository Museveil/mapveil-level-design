//! Entity preview tile icon resolver for the Asset Explorer.

use egui::Context;
use mv_core::project::Project;

/// texture handle and UV rect for rendering in the Asset Explorer.
pub fn resolve_entity_tile_icon(
    ctx: &Context,
    project: &Project,
    assets: &dyn mv_ui_api::AssetService,
    def: &mv_core::defs::EntityDef,
) -> Option<crate::shared::ui::swatch::TileIconData> {
    let tile_rect = def
        .ui_tile_rect
        .or_else(|| {
            if def.render_mode == mv_core::defs::EntityRenderMode::Tile || def.tile_rect.is_some() {
                def.tile_rect
            } else {
                None
            }
        })
        .or_else(|| {
            let legacy = def.tile?;
            let ts = project.defs.tileset(legacy.tileset_id)?;
            let tex = assets.load_texture(ctx, &ts.path).ok()?;
            let sz = tex.size_vec2();
            let tw = ts.tile_size.x.max(1);
            let th = ts.tile_size.y.max(1);
            let eff_w = (sz.x as u32).saturating_sub(ts.padding * 2);
            let cols = (eff_w + ts.spacing)
                .checked_div(tw + ts.spacing)
                .unwrap_or(1)
                .max(1);
            let col = legacy.tile_id % cols;
            let row = legacy.tile_id / cols;
            Some(mv_core::defs::TilesetRect::new(
                legacy.tileset_id,
                ts.padding + col * (tw + ts.spacing),
                ts.padding + row * (th + ts.spacing),
                tw,
                th,
            ))
        });

    if let Some(tr) = tile_rect {
        if let Some(ts) = project.defs.tileset(tr.tileset_id) {
            if let Ok(tex) = assets.load_texture(ctx, &ts.path) {
                let sz = tex.size_vec2();
                if sz.x > 0.0 && sz.y > 0.0 {
                    let uv = egui::Rect::from_min_max(
                        egui::pos2(tr.x as f32 / sz.x, tr.y as f32 / sz.y),
                        egui::pos2((tr.x + tr.w) as f32 / sz.x, (tr.y + tr.h) as f32 / sz.y),
                    );
                    return Some(crate::shared::ui::swatch::TileIconData::new(tex.id(), uv));
                }
            }
        }
    }

    let tr = def.tile?;
    let ts = project.defs.tileset(tr.tileset_id)?;
    let (path, _rect) = ts.image_source(tr.tile_id)?;
    let tex = assets.load_texture(ctx, path).ok()?;
    Some(crate::shared::ui::swatch::TileIconData::new(
        tex.id(),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
    ))
}
