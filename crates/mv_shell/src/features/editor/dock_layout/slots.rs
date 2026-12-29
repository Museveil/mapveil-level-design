//! Side and bottom dock slot state containers and group/tab manipulation helpers.

use mv_ui_api::view::PanelId;
use serde::{Deserialize, Serialize};

use super::{default_flyout_width, DockGroupState, DEFAULT_SIDE_DOCK_WIDTH};

/// State of a single dock slot containing a collection of panel tabs and optional stacked groups.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockSlotState {
    /// Ordered list of panels docked in this slot.
    pub panels: Vec<PanelId>,
    /// Identifier of the currently active panel tab.
    pub active: Option<PanelId>,
    /// Whether this side column is collapsed to an iconic rail (`craft-libs` `IconicColumn`).
    #[serde(default)]
    pub iconic: bool,
    /// Stacked vertical groups inside this column (`craft-libs` `Column.groups`).
    #[serde(default)]
    pub groups: Vec<DockGroupState>,
    /// Remembered flyout width when collapsed to icons.
    #[serde(default = "default_flyout_width")]
    pub flyout_width: f32,
    /// Remembered docked column width when expanded.
    #[serde(default = "default_flyout_width")]
    pub width: f32,
    /// Currently open flyout panel when `iconic` is true.
    #[serde(skip)]
    pub flyout_panel: Option<PanelId>,
}

impl DockSlotState {
    /// Creates a new slot with the given panels and active selection.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        let active = active
            .filter(|id| panels.contains(id))
            .or_else(|| panels.first().cloned());
        let groups = if panels.is_empty() {
            Vec::new()
        } else {
            vec![DockGroupState::new(panels.clone(), active.clone())]
        };
        Self {
            panels,
            active,
            iconic: false,
            groups,
            flyout_width: DEFAULT_SIDE_DOCK_WIDTH,
            width: DEFAULT_SIDE_DOCK_WIDTH,
            flyout_panel: None,
        }
    }

    /// Reconciles `groups` with `panels` and `active` after direct field edits or deserialization.
    pub fn sync_groups(&mut self) {
        if self.panels.is_empty() {
            self.groups.clear();
            self.active = None;
            self.flyout_panel = None;
            return;
        }

        // Prune panels from groups that are no longer in `self.panels`, and drop empty groups.
        for g in &mut self.groups {
            g.panels.retain(|p| self.panels.contains(p));
            if let Some(ref a) = g.active {
                if !g.panels.contains(a) {
                    g.active = g.panels.first().cloned();
                }
            } else {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());

        // Ensure every panel in `self.panels` appears in at least one group.
        if self.groups.is_empty() {
            self.groups.push(DockGroupState::new(
                self.panels.clone(),
                self.active.clone(),
            ));
        } else {
            for p in &self.panels {
                if !self.groups.iter().any(|g| g.panels.contains(p)) {
                    if let Some(first) = self.groups.first_mut() {
                        first.panels.push(p.clone());
                        if first.active.is_none() {
                            first.active = Some(p.clone());
                        }
                    }
                }
            }
        }

        // Keep `self.active` valid.
        if self
            .active
            .as_ref()
            .is_none_or(|a| !self.panels.contains(a))
        {
            self.active = self.panels.first().cloned();
        }
        if let Some(ref fp) = self.flyout_panel {
            if !self.panels.contains(fp) {
                self.flyout_panel = None;
            }
        }
    }

    /// Rebuilds flat `panels` from `groups` order.
    fn rebuild_panels_from_groups(&mut self) {
        self.panels = self
            .groups
            .iter()
            .flat_map(|g| g.panels.iter().cloned())
            .collect();
        if self
            .active
            .as_ref()
            .is_none_or(|a| !self.panels.contains(a))
        {
            self.active = self
                .groups
                .first()
                .and_then(|g| g.active.clone())
                .or_else(|| self.panels.first().cloned());
        }
    }

    /// Selects a panel tab if present.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id.clone());
            self.sync_groups();
            for g in &mut self.groups {
                if g.panels.contains(&id) {
                    g.active = Some(id.clone());
                }
            }
        }
    }

    /// Returns the index of a panel in this slot, if present.
    pub fn position(&self, id: &PanelId) -> Option<usize> {
        self.panels.iter().position(|panel| panel == id)
    }

    /// Inserts a panel at `index` and focuses it.
    ///
    /// If the panel already belongs to this slot it is removed first and the
    /// index is adjusted, so dropping a tab onto its own position is a no-op.
    pub fn insert_panel(&mut self, id: PanelId, index: usize) {
        let mut index = index;
        if let Some(current) = self.position(&id) {
            self.panels.remove(current);
            if current < index {
                index -= 1;
            }
        }

        let index = index.min(self.panels.len());
        self.panels.insert(index, id.clone());
        self.active = Some(id.clone());
        if self.groups.is_empty() {
            self.sync_groups();
        }
        if let Some(g) = self.groups.first_mut() {
            if !g.panels.contains(&id) {
                g.panels.insert(index.min(g.panels.len()), id.clone());
            }
            g.active = Some(id);
        }
        self.sync_groups();
    }

    /// Moves or inserts `id` as a tab inside the stacked group at `group_idx`.
    pub fn insert_panel_in_group(
        &mut self,
        id: PanelId,
        mut group_idx: usize,
        mut tab_index: usize,
    ) {
        self.sync_groups();
        // Track whether `id` is already in this slot so same-group/earlier-group
        // removals keep `group_idx` and `tab_index` accurate.
        if let Some((src_g, src_t)) = self
            .groups
            .iter()
            .enumerate()
            .find_map(|(gi, g)| g.panels.iter().position(|p| p == &id).map(|ti| (gi, ti)))
        {
            let src_will_empty = self.groups[src_g].panels.len() == 1;
            if src_g == group_idx && src_t < tab_index {
                tab_index -= 1;
            }
            if src_g == group_idx && src_will_empty {
                self.groups[src_g].active = Some(id.clone());
                self.groups[src_g].collapsed = false;
                self.active = Some(id);
                return;
            }
            self.groups[src_g].panels.remove(src_t);
            if self.groups[src_g].active.as_ref() == Some(&id) {
                self.groups[src_g].active = self.groups[src_g].panels.first().cloned();
            }
            if src_will_empty {
                self.groups.remove(src_g);
                if src_g < group_idx {
                    group_idx = group_idx.saturating_sub(1);
                }
            }
        }

        if self.groups.is_empty() {
            self.groups
                .push(DockGroupState::new(vec![id.clone()], Some(id.clone())));
        } else {
            let gi = group_idx.min(self.groups.len() - 1);
            let g = &mut self.groups[gi];
            let ti = tab_index.min(g.panels.len());
            g.panels.insert(ti, id.clone());
            g.active = Some(id.clone());
            g.collapsed = false;
        }
        self.active = Some(id);
        self.rebuild_panels_from_groups();
    }

    /// Moves or inserts `id` into its own stacked vertical group at `group_idx`
    /// (`0` = top of column, `groups.len()` = bottom of column).
    pub fn insert_panel_as_new_group(&mut self, id: PanelId, mut group_idx: usize) {
        self.sync_groups();
        if let Some(src_g) = self.groups.iter().position(|g| g.panels.contains(&id)) {
            let src_will_empty = self.groups[src_g].panels.len() == 1;
            if src_will_empty && (group_idx == src_g || group_idx == src_g + 1) {
                self.groups[src_g].active = Some(id.clone());
                self.groups[src_g].collapsed = false;
                self.active = Some(id);
                return;
            }
            self.groups[src_g].panels.retain(|p| p != &id);
            if self.groups[src_g].active.as_ref() == Some(&id) {
                self.groups[src_g].active = self.groups[src_g].panels.first().cloned();
            }
            if src_will_empty {
                self.groups.remove(src_g);
                if src_g < group_idx {
                    group_idx = group_idx.saturating_sub(1);
                }
            }
        }

        let gi = group_idx.min(self.groups.len());
        self.groups
            .insert(gi, DockGroupState::new(vec![id.clone()], Some(id.clone())));
        self.active = Some(id);
        self.rebuild_panels_from_groups();
    }

    /// Adds a panel to this slot and focuses it.
    pub fn add_panel(&mut self, id: PanelId) {
        if !self.panels.contains(&id) {
            self.panels.push(id.clone());
        }
        self.active = Some(id.clone());
        self.sync_groups();
        for g in &mut self.groups {
            if g.panels.contains(&id) {
                g.active = Some(id.clone());
            }
        }
    }

    /// Removes a panel from this slot.
    pub fn remove_panel(&mut self, id: &PanelId) {
        self.panels.retain(|p| p != id);
        for g in &mut self.groups {
            g.panels.retain(|p| p != id);
            if g.active.as_ref() == Some(id) {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());
        if self.active.as_ref() == Some(id) {
            self.active = self.panels.first().cloned();
        }
        if self.flyout_panel.as_ref() == Some(id) {
            self.flyout_panel = None;
        }
    }

    /// Splits `id` out into its own stacked vertical group in this slot.
    pub fn split_into_new_group(&mut self, id: &PanelId) {
        self.sync_groups();
        if self.panels.len() <= 1 || !self.panels.contains(id) {
            return;
        }
        for g in &mut self.groups {
            g.panels.retain(|p| p != id);
            if g.active.as_ref() == Some(id) {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());
        self.groups
            .push(DockGroupState::new(vec![id.clone()], Some(id.clone())));
        self.active = Some(id.clone());
        self.rebuild_panels_from_groups();
    }

    /// Merges all stacked groups in this slot back into a single tab group.
    pub fn merge_groups(&mut self) {
        self.sync_groups();
        if self.groups.len() <= 1 {
            return;
        }
        let active = self.active.clone();
        self.rebuild_panels_from_groups();
        self.groups = vec![DockGroupState::new(self.panels.clone(), active)];
    }

    /// Toggles collapse-to-icons (`IconicColumn`) state.
    pub fn toggle_iconic(&mut self) {
        self.iconic = !self.iconic;
        if !self.iconic {
            self.flyout_panel = None;
        }
    }
}

/// State of the bottom dock slot with collapse toggle and height memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BottomDockState {
    /// Ordered list of panels docked in the bottom slot.
    pub panels: Vec<PanelId>,
    /// Identifier of the currently active panel tab.
    pub active: Option<PanelId>,
    /// Whether the dock is collapsed to a thin header bar.
    pub collapsed: bool,
    /// Height in pixels when expanded.
    pub height: f32,
}

impl BottomDockState {
    /// Default height of the bottom dock in pixels.
    pub const DEFAULT_HEIGHT: f32 = 180.0;
    /// Collapsed header bar height in pixels.
    pub const COLLAPSED_HEIGHT: f32 = 28.0;
    /// Smallest useful expanded height in pixels.
    pub const MIN_EXPANDED_HEIGHT: f32 = 96.0;
    /// Maximum expanded height as a fraction of the central area.
    pub const MAX_HEIGHT_FRACTION: f32 = 0.55;

    /// Maximum expanded height for the available central area.
    pub fn max_expanded_height(available_height: f32) -> f32 {
        (available_height * Self::MAX_HEIGHT_FRACTION).max(Self::COLLAPSED_HEIGHT + 1.0)
    }

    /// Height to use when expanding, clamped to the available central area.
    pub fn desired_expanded_height(&self, available_height: f32) -> f32 {
        let max = Self::max_expanded_height(available_height);
        self.height.clamp(Self::MIN_EXPANDED_HEIGHT.min(max), max)
    }

    /// Creates a new bottom dock state.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        Self {
            panels,
            active,
            collapsed: false,
            height: Self::DEFAULT_HEIGHT,
        }
    }

    /// Selects a panel tab if present.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id);
        }
    }

    /// Returns the index of a panel in this slot, if present.
    pub fn position(&self, id: &PanelId) -> Option<usize> {
        self.panels.iter().position(|panel| panel == id)
    }

    /// Inserts a panel at `index` and focuses it.
    pub fn insert_panel(&mut self, id: PanelId, index: usize) {
        let mut index = index;
        if let Some(current) = self.position(&id) {
            self.panels.remove(current);
            if current < index {
                index -= 1;
            }
        }

        let index = index.min(self.panels.len());
        self.panels.insert(index, id.clone());
        self.active = Some(id);
    }

    /// Adds a panel to the bottom slot and focuses it.
    pub fn add_panel(&mut self, id: PanelId) {
        if !self.panels.contains(&id) {
            self.panels.push(id.clone());
        }
        self.active = Some(id);
    }

    /// Removes a panel from the bottom slot.
    pub fn remove_panel(&mut self, id: &PanelId) {
        self.panels.retain(|p| p != id);
        if self.active.as_ref() == Some(id) {
            self.active = self.panels.first().cloned();
        }
    }

    /// Toggles the collapsed state.
    pub fn toggle_collapsed(&mut self) {
        self.collapsed = !self.collapsed;
    }
}
