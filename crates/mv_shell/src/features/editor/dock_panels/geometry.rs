//! Geometry types for custom dock slots used by drag/drop hit-testing.

use egui::Rect;
use mv_ui_api::view::PanelId;

use crate::features::editor::dock_layout::DockSlotLocation;

/// Geometry of one stacked vertical group inside a side dock slot.
#[derive(Debug, Clone)]
pub struct DockGroupGeometry {
    /// Full outer rect of this stacked group (header + body).
    pub rect: Rect,
    /// Rect of this group's horizontal tab strip.
    pub tab_strip_rect: Rect,
    /// Panel id and rect for each tab in this group, in display order.
    pub tab_rects: Vec<(PanelId, Rect)>,
}

/// Geometry of one custom dock slot for drag/drop hit-testing.
#[derive(Debug, Clone)]
pub struct DockSlotGeometry {
    /// Full outer rect of the slot.
    pub slot_rect: Rect,
    /// Rect of the horizontal tab strip (first group for side docks).
    pub tab_strip_rect: Rect,
    /// Panel id and rect for each tab, in display order.
    pub tab_rects: Vec<(PanelId, Rect)>,
    /// Per-group geometry for stacked side docks (`Left` / `Right`).
    pub groups: Vec<DockGroupGeometry>,
}

impl Default for DockSlotGeometry {
    fn default() -> Self {
        Self {
            slot_rect: Rect::NOTHING,
            tab_strip_rect: Rect::NOTHING,
            tab_rects: Vec::new(),
            groups: Vec::new(),
        }
    }
}

/// Geometry of all custom dock slots for the current frame.
#[derive(Debug, Clone, Default)]
pub struct DockGeometry {
    /// Left dock geometry, if visible.
    pub left: Option<DockSlotGeometry>,
    /// Right dock geometry, if visible.
    pub right: Option<DockSlotGeometry>,
    /// Bottom dock geometry, if visible.
    pub bottom: Option<DockSlotGeometry>,
}

impl DockGeometry {
    pub(super) fn slot(&self, location: DockSlotLocation) -> Option<&DockSlotGeometry> {
        match location {
            DockSlotLocation::Left => self.left.as_ref(),
            DockSlotLocation::Right => self.right.as_ref(),
            DockSlotLocation::Bottom => self.bottom.as_ref(),
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (DockSlotLocation, &DockSlotGeometry)> {
        [
            (DockSlotLocation::Left, self.left.as_ref()),
            (DockSlotLocation::Right, self.right.as_ref()),
            (DockSlotLocation::Bottom, self.bottom.as_ref()),
        ]
        .into_iter()
        .filter_map(|(location, geometry)| geometry.map(|geometry| (location, geometry)))
    }
}
