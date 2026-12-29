//! Portable Copy/Paste clipboard helpers for Parallax items across layers and levels.

use egui::Id;
use mv_core::parallax::{assign_fresh_ids, ParallaxItem};

const CLIPBOARD_TEMP_ID: &str = "mv_parallax_clipboard_items";

/// Stores cloned `items` in the shared editor clipboard buffer.
pub(crate) fn copy_items(ctx: &egui::Context, items: &[ParallaxItem]) {
    if items.is_empty() {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(Id::new(CLIPBOARD_TEMP_ID), items.to_vec()));
}

/// Returns `true` when the shared clipboard holds copied Parallax items.
pub(super) fn has_clipboard_items(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<Vec<ParallaxItem>>(Id::new(CLIPBOARD_TEMP_ID))
            .is_some_and(|v| !v.is_empty())
    })
}

/// Reads copied items from the shared clipboard and assigns fresh IDs starting at `next_id`.
pub(super) fn read_paste_items(ctx: &egui::Context, next_id: u64) -> Option<Vec<ParallaxItem>> {
    let items = ctx.data(|d| d.get_temp::<Vec<ParallaxItem>>(Id::new(CLIPBOARD_TEMP_ID)))?;
    if items.is_empty() {
        return None;
    }
    Some(assign_fresh_ids(&items, next_id))
}
