//! Enum draft lifecycle helpers and `TileRect` <-> `TilesetRect` conversions.

use mv_core::defs::EnumDef;

use super::{EnumDraft, ShellApp};

impl ShellApp {
    /// Retrieves the `TileRect` for an enum value, with backward compatibility for old data (single tile read as 1x1).
    pub fn get_enum_value_tile_rect(
        &self,
        enum_id: mv_core::id::EnumDefId,
        val_id: &str,
        tile: Option<&mv_core::layer::TileRef>,
        cols: u32,
    ) -> Option<crate::shared::ui::tile_bounds::TileRect> {
        if let Some(rect) = self
            .enum_value_tile_rects
            .get(&(enum_id, val_id.to_string()))
            .copied()
        {
            return Some(rect);
        }
        tile.map(|tr| {
            let col = tr.tile_id.checked_rem(cols).unwrap_or(0);
            let row = tr.tile_id.checked_div(cols).unwrap_or(0);
            crate::shared::ui::tile_bounds::TileRect::single(col, row)
        })
    }

    /// Ensures an EnumDraft exists for the given ID and returns a mutable reference.
    pub fn ensure_enum_draft(&mut self, enum_id: mv_core::id::EnumDefId) -> &mut EnumDraft {
        if !self.enum_drafts.contains_key(&enum_id) {
            let def = self
                .enum_draft
                .iter()
                .find(|e| e.id == enum_id)
                .cloned()
                .or_else(|| {
                    self.project
                        .defs
                        .enums
                        .iter()
                        .find(|e| e.id == enum_id)
                        .cloned()
                })
                .unwrap_or_else(|| EnumDef::new(enum_id, format!("Enum_{}", enum_id.0)));
            let mut draft = EnumDraft::new(def);
            for ((eid, vid), rect) in &self.enum_value_tile_rects {
                if *eid == enum_id {
                    draft.tile_rects.insert(vid.clone(), *rect);
                }
            }
            self.enum_drafts.insert(enum_id, draft);
        }
        self.enum_drafts.get_mut(&enum_id).unwrap()
    }

    /// Gets an immutable reference to the EnumDraft for the given EnumDefId.
    pub fn get_enum_draft(&self, enum_id: mv_core::id::EnumDefId) -> Option<&EnumDraft> {
        self.enum_drafts.get(&enum_id)
    }

    /// Checks if the draft for a specific enum is dirty (modified since last save).
    pub fn is_enum_draft_dirty(&self, enum_id: mv_core::id::EnumDefId) -> bool {
        if let Some(draft) = self.enum_drafts.get(&enum_id) {
            if draft.is_dirty() {
                return true;
            }
            if let Some(saved) = self.enum_saved_defs.get(&enum_id) {
                if draft.def != *saved {
                    return true;
                }
            }
        }
        if let Some(draft_def) = self.enum_draft.iter().find(|e| e.id == enum_id) {
            if let Some(saved_def) = self.enum_saved.iter().find(|e| e.id == enum_id) {
                if draft_def != saved_def {
                    return true;
                }
            }
        }
        false
    }

    /// Whether there are unsaved enum modifications between draft and saved.
    pub fn enum_is_dirty(&self) -> bool {
        if let Some(sel_id) = self.selected_enum_def {
            self.is_enum_draft_dirty(sel_id)
        } else {
            self.enum_drafts.values().any(|d| d.is_dirty())
                || self.enum_draft_revision != self.enum_saved_revision
        }
    }

    /// Number of unsaved enum modifications.
    pub fn unsaved_changes_count(&self) -> u64 {
        self.enum_draft_revision
            .saturating_sub(self.enum_saved_revision)
    }

    /// Resolves the width and height of a tileset's image asset.
    pub fn resolve_tileset_image_size(&self, id: mv_core::id::TilesetDefId) -> Option<(u32, u32)> {
        let ts = self.project.defs.tileset(id)?;
        let full_path = self.assets.resolve_path(&ts.path);
        if full_path.exists() {
            if let Some(dims) = crate::features::enums::file::read_png_dimensions(&full_path) {
                return Some(dims);
            }
        }
        let candidate_paths = [
            std::path::PathBuf::from(&ts.path),
            std::path::PathBuf::from("examples/sample_project").join(&ts.path),
            std::path::PathBuf::from("examples").join(&ts.path),
        ];
        for p in &candidate_paths {
            if p.exists() {
                if let Some(dims) = crate::features::enums::file::read_png_dimensions(p) {
                    return Some(dims);
                }
            }
        }
        Some((256, 256))
    }

    /// Duplicates an enum definition and places it directly below the original.
    pub fn duplicate_enum(
        &mut self,
        original_id: mv_core::id::EnumDefId,
    ) -> Option<mv_core::id::EnumDefId> {
        let orig_idx = self.enum_draft.iter().position(|e| e.id == original_id)?;
        let orig = self.enum_draft[orig_idx].clone();

        let base_name = &orig.name;
        let mut candidate_name = format!("{base_name}_Copy");
        let mut counter = 2;
        while self.enum_draft.iter().any(|e| e.name == candidate_name) {
            candidate_name = format!("{base_name}_Copy{counter}");
            counter += 1;
        }

        let next_id =
            mv_core::id::EnumDefId(self.enum_draft.iter().map(|e| e.id.0).max().unwrap_or(0) + 1);

        let mut dup_def = orig;
        dup_def.id = next_id;
        dup_def.name = candidate_name;

        self.enum_draft.insert(orig_idx + 1, dup_def);

        // Copy tileset mapping
        if let Some(ts_id) = self.enum_tileset_map.get(&original_id).copied() {
            self.enum_tileset_map.insert(next_id, ts_id);
        }

        self.selected_enum_def = Some(next_id);
        self.enum_draft_revision += 1;
        Some(next_id)
    }
}

/// Converts a grid-based [`crate::shared::ui::tile_bounds::TileRect`] to pixel [`mv_core::defs::TilesetRect`].
pub(crate) fn tile_rect_to_tileset_rect(
    tile_rect: crate::shared::ui::tile_bounds::TileRect,
    ts: &mv_core::defs::TilesetDef,
) -> mv_core::defs::TilesetRect {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let px_x = ts.padding + tile_rect.col * (tw + ts.spacing);
    let px_y = ts.padding + tile_rect.row * (th + ts.spacing);
    let px_w = tile_rect.w * tw + tile_rect.w.saturating_sub(1) * ts.spacing;
    let px_h = tile_rect.h * th + tile_rect.h.saturating_sub(1) * ts.spacing;
    mv_core::defs::TilesetRect::new(ts.id, px_x, px_y, px_w, px_h)
}

/// Converts a pixel [`mv_core::defs::TilesetRect`] back to a grid-based [`crate::shared::ui::tile_bounds::TileRect`].
pub(crate) fn tileset_rect_to_tile_rect(
    rect: mv_core::defs::TilesetRect,
    ts: &mv_core::defs::TilesetDef,
) -> crate::shared::ui::tile_bounds::TileRect {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let stride_x = tw + ts.spacing;
    let stride_y = th + ts.spacing;
    let col = rect.x.saturating_sub(ts.padding) / stride_x;
    let row = rect.y.saturating_sub(ts.padding) / stride_y;
    let w = ((rect.w + ts.spacing) / stride_x).max(1);
    let h = ((rect.h + ts.spacing) / stride_y).max(1);
    crate::shared::ui::tile_bounds::TileRect { col, row, w, h }
}

#[cfg(test)]
mod tile_rect_tests {
    use super::*;

    #[test]
    fn tile_rect_and_tileset_rect_round_trip() {
        let ts = mv_core::defs::TilesetDef {
            id: mv_core::id::TilesetDefId(7),
            tile_size: glam::UVec2::new(16, 20),
            padding: 2,
            spacing: 1,
            ..Default::default()
        };
        let orig = crate::shared::ui::tile_bounds::TileRect {
            col: 3,
            row: 2,
            w: 2,
            h: 3,
        };
        let px = tile_rect_to_tileset_rect(orig, &ts);
        assert_eq!(px.tileset_id, ts.id);
        assert_eq!(px.x, 2 + 3 * 17);
        assert_eq!(px.y, 2 + 2 * 21);
        assert_eq!(px.w, 2 * 16 + 1);
        assert_eq!(px.h, 3 * 20 + 2);
        assert_eq!(tileset_rect_to_tile_rect(px, &ts), orig);
    }
}
