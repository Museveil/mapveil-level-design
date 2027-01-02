//! Geometry helpers shared by the tile painting, rectangle, and selection tools.

use glam::{IVec2, UVec2};
use mv_core::layer::TileRef;
use mv_ui_api::session::TileSelection;

/// Expands a rectangular palette selection into absolute grid cells anchored at `origin`.
pub fn stamp_cells(
    ts: &TileSelection,
    origin: UVec2,
    flip_x: bool,
    flip_y: bool,
) -> Vec<(u32, u32, Option<TileRef>)> {
    let width = ts.width.max(1);
    ts.tiles
        .iter()
        .enumerate()
        .map(|(index, &tile_id)| {
            let dx = (index as u32) % width;
            let dy = (index as u32) / width;
            let mut tile_ref = TileRef::new(ts.tileset_id, tile_id);
            tile_ref.flip_x = flip_x;
            tile_ref.flip_y = flip_y;
            (origin.x + dx, origin.y + dy, Some(tile_ref))
        })
        .collect()
}

/// Expands a rectangular palette selection into empty (`None`) cells anchored at `origin`
/// for multi-tile erasing.
pub fn erase_stamp_cells(ts: &TileSelection, origin: UVec2) -> Vec<(u32, u32, Option<TileRef>)> {
    let width = ts.width.max(1);
    let count = ts.tiles.len().max(1);
    (0..count)
        .map(|index| {
            let dx = (index as u32) % width;
            let dy = (index as u32) / width;
            (origin.x + dx, origin.y + dy, None)
        })
        .collect()
}

/// Picks a single tile from `ts` using `seed`, applying flip and rotation flags.
pub fn pick_random_tile(
    ts: &TileSelection,
    flip_x: bool,
    flip_y: bool,
    rotation: u8,
    seed: u64,
) -> Option<TileRef> {
    if ts.tiles.is_empty() {
        return None;
    }
    let idx = (seed as usize) % ts.tiles.len();
    let mut tile_ref = TileRef::new(ts.tileset_id, ts.tiles[idx]);
    tile_ref.flip_x = flip_x;
    tile_ref.flip_y = flip_y;
    tile_ref.rotation = rotation % 4;
    Some(tile_ref)
}

/// Expands a dragged rectangle into random single-tile picks from `ts`, using `seed`.
pub fn random_rect_cells(
    ts: &TileSelection,
    a: UVec2,
    b: UVec2,
    flip_x: bool,
    flip_y: bool,
    rotation: u8,
    seed: u64,
) -> Vec<(u32, u32, Option<TileRef>)> {
    if ts.tiles.is_empty() {
        return Vec::new();
    }
    rect_cells(a, b)
        .into_iter()
        .enumerate()
        .map(|(idx, p)| {
            // Mix seed with cell index via splitmix64 finalizer so adjacent cells vary independently.
            let mut z = seed
                .wrapping_add((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                .wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let picked = pick_random_tile(ts, flip_x, flip_y, rotation, z);
            (p.x as u32, p.y as u32, picked)
        })
        .collect()
}

/// Expands a rectangular palette selection into flat tile refs, preserving row-major order.
pub fn pattern_tiles(ts: &TileSelection, flip_x: bool, flip_y: bool) -> Vec<TileRef> {
    ts.tiles
        .iter()
        .map(|&tile_id| {
            let mut tile_ref = TileRef::new(ts.tileset_id, tile_id);
            tile_ref.flip_x = flip_x;
            tile_ref.flip_y = flip_y;
            tile_ref
        })
        .collect()
}

/// Converts a rectangular grid drag into a row-major list of cell coordinates.
pub fn rect_cells(a: UVec2, b: UVec2) -> Vec<IVec2> {
    let min_x = a.x.min(b.x);
    let max_x = a.x.max(b.x);
    let min_y = a.y.min(b.y);
    let max_y = a.y.max(b.y);
    let mut cells = Vec::new();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            cells.push(IVec2::new(x as i32, y as i32));
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::TilesetDefId;

    fn selection(width: u32, tiles: &[u32]) -> TileSelection {
        TileSelection::rect(TilesetDefId::new(1), tiles.to_vec(), width)
    }

    #[test]
    fn stamp_cells_are_offset_by_selection_width() {
        let ts = selection(2, &[10, 11, 12, 13]);
        let cells = stamp_cells(&ts, UVec2::new(5, 7), false, false);
        let coords: Vec<(u32, u32, u32)> = cells
            .iter()
            .map(|(x, y, tile)| (*x, *y, tile.expect("tile").tile_id))
            .collect();
        assert_eq!(coords, vec![(5, 7, 10), (6, 7, 11), (5, 8, 12), (6, 8, 13)]);
    }

    #[test]
    fn stamp_cells_carry_flip_flags() {
        let ts = selection(1, &[3]);
        let cells = stamp_cells(&ts, UVec2::ZERO, true, true);
        let tile = cells[0].2.expect("tile");
        assert!(tile.flip_x);
        assert!(tile.flip_y);
    }

    #[test]
    fn rect_cells_normalize_corners_and_keep_row_major_order() {
        let cells = rect_cells(UVec2::new(3, 4), UVec2::new(1, 2));
        assert_eq!(
            cells,
            vec![
                IVec2::new(1, 2),
                IVec2::new(2, 2),
                IVec2::new(3, 2),
                IVec2::new(1, 3),
                IVec2::new(2, 3),
                IVec2::new(3, 3),
                IVec2::new(1, 4),
                IVec2::new(2, 4),
                IVec2::new(3, 4),
            ]
        );
    }

    #[test]
    fn pattern_tiles_preserve_row_major_order_and_flips() {
        let ts = selection(2, &[1, 2]);
        let tiles = pattern_tiles(&ts, true, false);
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].tile_id, 1);
        assert_eq!(tiles[1].tile_id, 2);
        assert!(tiles.iter().all(|t| t.flip_x && !t.flip_y));
    }

    #[test]
    fn erase_stamp_cells_matches_multi_tile_footprint() {
        let two_by_one = selection(2, &[10, 11]);
        assert_eq!(
            erase_stamp_cells(&two_by_one, UVec2::new(4, 3)),
            vec![(4, 3, None), (5, 3, None)]
        );

        let two_by_two = selection(2, &[0, 1, 2, 3]);
        assert_eq!(
            erase_stamp_cells(&two_by_two, UVec2::new(0, 0)),
            vec![(0, 0, None), (1, 0, None), (0, 1, None), (1, 1, None)]
        );
    }

    #[test]
    fn pick_random_tile_returns_member_with_transform() {
        let ts = selection(2, &[10, 11, 12, 13]);
        for seed in 0..8u64 {
            let tile = pick_random_tile(&ts, true, false, 3, seed).expect("tile");
            assert!(ts.tiles.contains(&tile.tile_id));
            assert!(tile.flip_x);
            assert!(!tile.flip_y);
            assert_eq!(tile.rotation, 3);
        }
        let empty = TileSelection::rect(TilesetDefId::new(1), Vec::new(), 1);
        assert!(pick_random_tile(&empty, false, false, 0, 1).is_none());
    }

    #[test]
    fn random_rect_cells_covers_rect_with_selection_members() {
        let ts = selection(2, &[10, 11, 12, 13]);
        let cells = random_rect_cells(
            &ts,
            UVec2::new(2, 3),
            UVec2::new(5, 6),
            true,
            true,
            2,
            12345,
        );
        assert_eq!(cells.len(), 16);
        let mut distinct = std::collections::HashSet::new();
        for (x, y, tile) in cells {
            assert!((2..=5).contains(&x));
            assert!((3..=6).contains(&y));
            let tr = tile.expect("tile");
            assert!(ts.tiles.contains(&tr.tile_id));
            assert!(tr.flip_x && tr.flip_y);
            assert_eq!(tr.rotation, 2);
            distinct.insert(tr.tile_id);
        }
        assert!(
            distinct.len() > 1,
            "random rect should pick varied tiles from selection"
        );
    }
}
