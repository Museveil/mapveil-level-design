//! Dockable Inspector panel on the right hosting World Settings, Level Properties,
//! Level Custom Fields, per-level Layer Properties, and Entity Inspector.

mod fields;
mod layer;
mod level;
mod widgets;
mod world;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_biome;

use egui::{RichText, ScrollArea, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_feature_entities::EntityInspectorSection;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::view::{PanelId, PanelView};

use self::fields::render_level_custom_fields_group;
use self::layer::render_layer_instance_group;
use self::level::render_level_properties_group;
pub(super) use self::widgets::{table_row, two_col_or_stack};
use self::world::render_world_settings_group;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_FORM;

/// Height shared by every field, button and drag value in the panel (matches workspace `tag_row` and `text_field`).
pub(super) const ROW_H: f32 = CONTROL_HEIGHT_FORM;
/// Vertical gap between rows.
pub(super) const ROW_GAP: f32 = 4.0;
/// Minimum value-column width before two-part numeric rows stack vertically.
pub(super) const TWO_COL_MIN_W: f32 = 168.0;

/// Dockable panel view for inspecting active worlds, levels, layers, and entity instances.
pub struct InspectorPanel {
    sections: Vec<Box<dyn InspectorSection>>,
}

impl Default for InspectorPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InspectorPanel {
    /// Panel ID constant for the inspector panel.
    pub const PANEL_ID: &'static str = "inspector";

    /// Constructs a new `InspectorPanel` seeded with entity inspection capabilities.
    pub fn new() -> Self {
        Self {
            sections: vec![Box::new(EntityInspectorSection::new())],
        }
    }
}

impl PanelView for InspectorPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Inspector"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let t = Tokens::get(ui.ctx());
        let mut scroll_style = egui::style::ScrollStyle::thin();
        scroll_style.floating_allocated_width = 0.0;
        ui.spacing_mut().scroll = scroll_style;

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                theme::apply_form_style(ui, &t);
                let content_w = (ui.available_width() - 4.0).max(80.0);
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);
                ui.add_space(4.0);

                // World mode owns the world and the level selected on the world canvas.
                if let Some(world_id) = cx.active_world_mode() {
                    if let Some(world) = cx.project().world(world_id).cloned() {
                        render_world_settings_group(ui, cx, &t, &world);
                        ui.add_space(6.0);
                    }
                    if let Some(level) = cx
                        .active_level()
                        .and_then(|id| cx.project().level(id))
                        .cloned()
                    {
                        render_level_properties_group(ui, cx, &t, &level);
                        ui.add_space(6.0);
                        render_level_custom_fields_group(ui, cx, &t, &level);
                    }
                    return;
                }

                // Level mode follows the current selection: entity, then layer, then level.
                // A session-wide selection can outlive the tab it was made in, so an entity
                // is only trusted here when it actually lives in the level on screen;
                // otherwise the section renders nothing and the panel would look empty.
                let sel = cx.selection().clone();
                let entities_here = match (sel.entities(), cx.active_level()) {
                    (Some(ids), Some(level_id)) if !ids.is_empty() => {
                        !mv_feature_entities::inspector::entities_in_level(
                            cx.project(),
                            level_id,
                            ids,
                        )
                        .is_empty()
                    }
                    _ => false,
                };
                if entities_here {
                    for section in self.sections.iter_mut() {
                        if section.applies(&sel) {
                            section.ui(ui, cx, &sel);
                            return;
                        }
                    }
                }

                if let (Some((layer_id, item_ids)), Some(level_id)) =
                    (sel.parallax_items(), cx.active_level())
                {
                    if !item_ids.is_empty() {
                        super::parallax_inspector::render_parallax_inspector(
                            ui, cx, &t, level_id, layer_id, item_ids,
                        );
                        return;
                    }
                }

                let Some(level) = cx
                    .active_level()
                    .and_then(|id| cx.project().level(id))
                    .cloned()
                else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(16.0);
                        ui.label(RichText::new("No active level selected.").color(t.muted));
                        ui.label(
                            RichText::new(
                                "Double-click a level in the Project panel to inspect properties.",
                            )
                            .size(11.0)
                            .color(t.faint),
                        );
                    });
                    return;
                };

                // The selected layer leads, because that is what the user last picked.
                // Level properties stay below it: the inspector is the only place that
                // edits a level's name, size and background. Level custom fields stay in
                // World Mode so one level never needs two property blocks here.
                if let Some(lay_id) = cx.active_layer() {
                    render_layer_instance_group(ui, cx, &t, &level, lay_id);
                    ui.add_space(6.0);
                }
                render_level_properties_group(ui, cx, &t, &level);
            });
    }
}
