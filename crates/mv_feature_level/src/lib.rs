//! mv_feature_level: Level editor document view, canvas host, pan/zoom, grid, and inspector.

#![forbid(unsafe_code)]

pub mod canvas;
mod canvas_helpers;
mod canvas_overlays;
pub use canvas_helpers::neighbor_levels;
pub mod parallax_gizmo;
mod parallax_gizmo_cmds;
pub mod parallax_render;
pub mod ref_pick_overlay;
pub mod view;

pub use canvas::{render_level_canvas, LevelCanvasState};
pub use view::LevelDocumentView;

use mv_core::command::DocKind;
use mv_ui_api::registry::Registry;

/// Registers the level document factory with the application registry.
pub fn register(registry: &mut Registry) {
    registry.register_document_factory(|kind| match kind {
        DocKind::Level(level_id) => Some(Box::new(LevelDocumentView::new(level_id))),
        _ => None,
    });
}
