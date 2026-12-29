//! Dock layout configuration and persistence for side and bottom panels.

mod slots;
#[cfg(test)]
mod tests;

use mv_ui_api::view::PanelId;
use serde::{Deserialize, Serialize};

pub use self::slots::{BottomDockState, DockSlotState};

/// Target slot location for dockable tool panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockSlotLocation {
    Left,
    Right,
    Bottom,
}

/// Target placement inside a dock slot during drag-and-drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockDropTarget {
    /// Insert as a tab inside an existing stacked group.
    Tab { group_idx: usize, tab_index: usize },
    /// Create a new stacked group inserted at `group_idx` (`0` = top, `len` = bottom).
    NewGroup { group_idx: usize },
}

/// Default width of a side dock column and flyout in pixels.
pub const DEFAULT_SIDE_DOCK_WIDTH: f32 = 260.0;
/// Fixed width of a side dock collapsed to its iconic rail.
pub const ICONIC_RAIL_WIDTH: f32 = 40.0;
/// Minimum height of one stacked vertical group inside a side dock.
pub const MIN_GROUP_HEIGHT: f32 = 96.0;
/// Default height of a newly split stacked group.
pub const DEFAULT_GROUP_HEIGHT: f32 = 220.0;

pub(super) fn default_flyout_width() -> f32 {
    DEFAULT_SIDE_DOCK_WIDTH
}

fn default_group_height() -> f32 {
    DEFAULT_GROUP_HEIGHT
}

/// One stacked tab group inside a side dock column (mirrors `craft_behavior::dock::Group`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockGroupState {
    /// Ordered panel IDs in this tab group.
    pub panels: Vec<PanelId>,
    /// Currently selected panel tab in this group.
    pub active: Option<PanelId>,
    /// Preferred vertical height when stacked with other groups.
    #[serde(default = "default_group_height")]
    pub height: f32,
    /// Whether this stacked group is collapsed to its tab header.
    #[serde(default)]
    pub collapsed: bool,
}

impl DockGroupState {
    /// Creates a new stacked group with the given panels and active selection.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        let active = active
            .filter(|id| panels.contains(id))
            .or_else(|| panels.first().cloned());
        Self {
            panels,
            active,
            height: DEFAULT_GROUP_HEIGHT,
            collapsed: false,
        }
    }

    /// Selects a panel tab if present in this group.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id);
        }
    }
}

/// A floating panel group rendered above the central workspace (`craft-libs` `FloatingGroup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloatingPanelGroup {
    /// Stable ID for egui `Area` persistence.
    pub id: u64,
    /// Panels contained in this floating window.
    pub panels: Vec<PanelId>,
    /// Active tab in this floating window.
    pub active: Option<PanelId>,
    /// Top-left position in screen coordinates.
    pub pos: [f32; 2],
    /// Window size `[width, height]`.
    pub size: [f32; 2],
    /// Preferred dock slot when docked back.
    #[serde(default = "default_float_return")]
    pub return_slot: DockSlotLocation,
}

fn default_float_return() -> DockSlotLocation {
    DockSlotLocation::Right
}

/// Complete shell panel docking layout configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShellDockLayout {
    /// Left dock slot (typically Project panel).
    pub left: DockSlotState,
    /// Right dock slot (typically Layers, Palette, Tools).
    pub right: DockSlotState,
    /// Bottom dock slot (typically Console).
    pub bottom: BottomDockState,
    /// Floating panel groups detached above the workspace.
    #[serde(default)]
    pub floating: Vec<FloatingPanelGroup>,
    /// Panels closed by the user that can be restored from the window/column menu.
    #[serde(default)]
    pub closed_panels: Vec<PanelId>,
    /// Monotonic ID counter for floating groups.
    #[serde(default = "default_next_float_id")]
    pub next_float_id: u64,
    /// Transient ID of the panel tab currently being dragged by the user, if any.
    #[serde(skip)]
    pub dragging_panel: Option<PanelId>,
}

fn default_next_float_id() -> u64 {
    1
}

impl Default for ShellDockLayout {
    fn default() -> Self {
        Self {
            left: DockSlotState::new(
                vec![PanelId::new("project"), PanelId::new("layers")],
                Some(PanelId::new("project")),
            ),
            right: DockSlotState::new(
                vec![PanelId::new("inspector"), PanelId::new("tileset")],
                Some(PanelId::new("inspector")),
            ),
            bottom: BottomDockState::new(
                vec![PanelId::new("console")],
                Some(PanelId::new("console")),
            ),
            floating: Vec::new(),
            closed_panels: Vec::new(),
            next_float_id: 1,
            dragging_panel: None,
        }
    }
}

impl ShellDockLayout {
    /// Begins dragging a panel tab.
    pub fn start_drag(&mut self, id: PanelId) {
        self.dragging_panel = Some(id);
    }

    /// Completes the drop of the currently dragged panel into `target`, returning true if moved.
    pub fn drop_dragged(&mut self, target: DockSlotLocation) -> bool {
        self.drop_dragged_at(target, usize::MAX)
    }

    /// Completes the drop at a specific tab index in `target`.
    pub fn drop_dragged_at(&mut self, target: DockSlotLocation, index: usize) -> bool {
        if let Some(id) = self.dragging_panel.take() {
            self.move_panel_to(&id, target, index);
            if target == DockSlotLocation::Bottom {
                self.bottom.collapsed = false;
            }
            true
        } else {
            false
        }
    }

    /// Completes the drop into a specific group tab strip or as a new stacked top/bottom group.
    pub fn drop_dragged_to_target(
        &mut self,
        location: DockSlotLocation,
        target: DockDropTarget,
    ) -> bool {
        let Some(id) = self.dragging_panel.take() else {
            return false;
        };
        self.move_panel_to_target(&id, location, target);
        if location == DockSlotLocation::Bottom {
            self.bottom.collapsed = false;
        }
        true
    }

    /// Moves `id` into `location` at the requested [`DockDropTarget`].
    pub fn move_panel_to_target(
        &mut self,
        id: &PanelId,
        location: DockSlotLocation,
        target: DockDropTarget,
    ) {
        self.remove_from_floating_and_closed(id);
        let source = self.slot_of(id);
        if source != Some(location) {
            self.left.remove_panel(id);
            self.right.remove_panel(id);
            self.bottom.remove_panel(id);
        }
        match (location, target) {
            (
                DockSlotLocation::Left,
                DockDropTarget::Tab {
                    group_idx,
                    tab_index,
                },
            ) => {
                self.left
                    .insert_panel_in_group(id.clone(), group_idx, tab_index);
            }
            (DockSlotLocation::Left, DockDropTarget::NewGroup { group_idx }) => {
                self.left.insert_panel_as_new_group(id.clone(), group_idx);
            }
            (
                DockSlotLocation::Right,
                DockDropTarget::Tab {
                    group_idx,
                    tab_index,
                },
            ) => {
                self.right
                    .insert_panel_in_group(id.clone(), group_idx, tab_index);
            }
            (DockSlotLocation::Right, DockDropTarget::NewGroup { group_idx }) => {
                self.right.insert_panel_as_new_group(id.clone(), group_idx);
            }
            (DockSlotLocation::Bottom, DockDropTarget::Tab { tab_index, .. }) => {
                self.bottom.insert_panel(id.clone(), tab_index);
            }
            (DockSlotLocation::Bottom, DockDropTarget::NewGroup { .. }) => {
                self.bottom.insert_panel(id.clone(), usize::MAX);
            }
        }
    }

    /// Cancels dragging without moving.
    pub fn cancel_drag(&mut self) {
        self.dragging_panel = None;
    }

    /// Returns the slot currently containing `id`.
    pub fn slot_of(&self, id: &PanelId) -> Option<DockSlotLocation> {
        if self.left.panels.contains(id) {
            Some(DockSlotLocation::Left)
        } else if self.right.panels.contains(id) {
            Some(DockSlotLocation::Right)
        } else if self.bottom.panels.contains(id) {
            Some(DockSlotLocation::Bottom)
        } else {
            None
        }
    }

    /// Moves a panel from its current slot to the specified target slot.
    pub fn move_panel(&mut self, id: &PanelId, target: DockSlotLocation) {
        self.move_panel_to(id, target, usize::MAX);
    }

    /// Moves a panel to a specific tab index in the target slot.
    pub fn move_panel_to(&mut self, id: &PanelId, target: DockSlotLocation, index: usize) {
        self.remove_from_floating_and_closed(id);
        let source = self.slot_of(id);
        if source != Some(target) {
            // Remove from every slot first; the target slot's insert handles
            // same-slot reordering without losing the source index.
            self.left.remove_panel(id);
            self.right.remove_panel(id);
            self.bottom.remove_panel(id);
        }

        match target {
            DockSlotLocation::Left => self.left.insert_panel(id.clone(), index),
            DockSlotLocation::Right => self.right.insert_panel(id.clone(), index),
            DockSlotLocation::Bottom => self.bottom.insert_panel(id.clone(), index),
        }
    }

    /// Removes `id` from any floating groups and from `closed_panels`.
    fn remove_from_floating_and_closed(&mut self, id: &PanelId) {
        self.closed_panels.retain(|p| p != id);
        for fg in &mut self.floating {
            fg.panels.retain(|p| p != id);
            if fg.active.as_ref() == Some(id) {
                fg.active = fg.panels.first().cloned();
            }
        }
        self.floating.retain(|fg| !fg.panels.is_empty());
    }

    /// Detaches a panel into a floating group window at `pos`.
    pub fn float_panel(&mut self, id: &PanelId, pos: [f32; 2]) {
        if self.floating.iter().any(|fg| fg.panels.contains(id)) {
            return;
        }
        let return_slot = self.slot_of(id).unwrap_or(DockSlotLocation::Right);
        self.left.remove_panel(id);
        self.right.remove_panel(id);
        self.bottom.remove_panel(id);
        self.closed_panels.retain(|p| p != id);

        let float_id = self.next_float_id.max(1);
        self.next_float_id = float_id + 1;
        self.floating.push(FloatingPanelGroup {
            id: float_id,
            panels: vec![id.clone()],
            active: Some(id.clone()),
            pos,
            size: [280.0, 360.0],
            return_slot,
        });
    }

    /// Closes/hides a panel into `closed_panels` so it can be restored later.
    pub fn close_panel(&mut self, id: &PanelId) {
        self.left.remove_panel(id);
        self.right.remove_panel(id);
        self.bottom.remove_panel(id);
        self.remove_from_floating_and_closed(id);
        self.closed_panels.push(id.clone());
    }

    /// Restores a closed panel to `target` (or its default slot).
    pub fn restore_panel(&mut self, id: &PanelId, target: DockSlotLocation) {
        self.move_panel_to(id, target, usize::MAX);
        if target == DockSlotLocation::Bottom {
            self.bottom.collapsed = false;
        }
    }

    /// Resets the entire dock layout back to Fleiya's default essentials arrangement.
    pub fn reset_default(&mut self) {
        *self = Self::default();
    }

    /// Toggles bottom dock collapsed state.
    pub fn toggle_bottom_dock(&mut self) {
        self.bottom.toggle_collapsed();
    }

    /// Ensures a panel is registered in a dock slot if not already present.
    pub fn ensure_panel(&mut self, id: PanelId, default_loc: DockSlotLocation) {
        if id.as_str() == "entities" {
            self.left.remove_panel(&id);
            self.right.remove_panel(&id);
            self.bottom.remove_panel(&id);
            return;
        }

        let mut loc = default_loc;
        if id.as_str() == "tileset" || id.as_str() == "tile_palette" || id.as_str() == "inspector" {
            loc = DockSlotLocation::Right;
        } else if id.as_str() == "layers" || id.as_str() == "project" {
            loc = DockSlotLocation::Left;
        }

        let is_present = self.left.panels.contains(&id)
            || self.right.panels.contains(&id)
            || self.bottom.panels.contains(&id)
            || self.floating.iter().any(|fg| fg.panels.contains(&id))
            || self.closed_panels.contains(&id)
            || (id.as_str() == "tile_palette"
                && (self.left.panels.contains(&PanelId::new("tileset"))
                    || self.right.panels.contains(&PanelId::new("tileset"))
                    || self.bottom.panels.contains(&PanelId::new("tileset"))
                    || self
                        .floating
                        .iter()
                        .any(|fg| fg.panels.contains(&PanelId::new("tileset")))
                    || self.closed_panels.contains(&PanelId::new("tileset"))))
            || (id.as_str() == "tileset"
                && (self.left.panels.contains(&PanelId::new("tile_palette"))
                    || self.right.panels.contains(&PanelId::new("tile_palette"))
                    || self.bottom.panels.contains(&PanelId::new("tile_palette"))
                    || self
                        .floating
                        .iter()
                        .any(|fg| fg.panels.contains(&PanelId::new("tile_palette")))
                    || self.closed_panels.contains(&PanelId::new("tile_palette"))));

        if !is_present {
            match loc {
                DockSlotLocation::Left => self.left.add_panel(id),
                DockSlotLocation::Right => self.right.add_panel(id),
                DockSlotLocation::Bottom => self.bottom.add_panel(id),
            }
        }
    }

    /// Persists layout state into egui context storage.
    pub fn save_to_memory(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| {
            d.insert_persisted(egui::Id::new("shell_dock_layout"), self.clone());
        });
    }

    /// Loads persisted layout state from egui context storage, if present.
    pub fn load_from_memory(ctx: &egui::Context) -> Option<Self> {
        ctx.data_mut(|d| d.get_persisted(egui::Id::new("shell_dock_layout")))
    }
}
