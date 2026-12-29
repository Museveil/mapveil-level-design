//! World settings group rendered in the right-dock Inspector during World Mode.

use egui::{vec2, ComboBox, DragValue, Id, RichText, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::collapsible_group;
use mv_core::marking::known_tags;
use mv_core::world::{World, WorldLayout};
use mv_feature_world::layer_tag_commands::{
    PruneUnusedWorldLayersCommand, SetWorldLayerTagsCommand,
};
use mv_feature_world::UpdateWorldPropertiesCommand;
use mv_ui_api::context::EditorCtx;

use super::widgets::{render_iid_row, table_row, two_col_or_stack};
use super::{ROW_GAP, ROW_H, TWO_COL_MIN_W};
use crate::features::layers::visuals_card::apply_tag_event;
use crate::shared::ui::tag_row::tag_row;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_FORM;

/// Tags a world filter can reference: layer, entity and tileset tags plus the world's own.
/// Empty means there is nothing to pick, so the include/exclude rows stay disabled.
pub(super) fn world_tag_pool(
    project: &mv_core::Project,
    included: &[String],
    excluded: &[String],
) -> Vec<String> {
    let extra: Vec<String> = project
        .defs
        .layers
        .iter()
        .flat_map(|l| l.tags.iter().cloned())
        .chain(
            project
                .defs
                .entities
                .iter()
                .flat_map(|e| e.tags.iter().cloned()),
        )
        .chain(included.iter().cloned())
        .chain(excluded.iter().cloned())
        .collect();
    known_tags(&project.defs.tilesets, &extra)
}

pub(super) fn render_world_settings_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    world: &World,
) {
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_world_settings", world.id)),
        &format!("WORLD SETTINGS: \"{}\"", world.name),
        world.levels.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let mut name = world.name.clone();
            let mut layout = world.layout;
            let mut gv_grid = world.gridvania_grid_size();
            let mut new_lvl_size = world.default_new_level_size;
            let mut biome_enum_id = world.biome_enum_id;
            let mut changed = false;

            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &world.iid);
            });

            table_row(ui, t, "World identifier", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        theme::form_text_edit(&mut name).desired_width(w),
                    )
                    .changed()
                {
                    changed = true;
                }
            });

            table_row(ui, t, "World layout", |ui| {
                use mv_canvas::widgets::combo_item::ComboUiExt;
                let label = match layout {
                    WorldLayout::Free => "Free",
                    WorldLayout::GridVania => "GridVania",
                    WorldLayout::LinearHorizontal => "LinearHorizontal",
                    WorldLayout::LinearVertical => "LinearVertical",
                };
                ComboBox::from_id_salt(("world_layout_combo", world.id))
                    .selected_text(label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (opt, text) in [
                            (WorldLayout::Free, "Free"),
                            (WorldLayout::GridVania, "GridVania"),
                            (WorldLayout::LinearHorizontal, "LinearHorizontal"),
                            (WorldLayout::LinearVertical, "LinearVertical"),
                        ] {
                            if ui.combo_value(&mut layout, opt, text).changed() {
                                changed = true;
                            }
                        }
                    });
            });

            if layout == WorldLayout::GridVania {
                table_row(ui, t, "Gridvania grid", |ui| {
                    let mut gx = gv_grid.x.max(16);
                    let mut gy = gv_grid.y.max(16);
                    let (rx, ry) = two_col_or_stack(
                        ui,
                        TWO_COL_MIN_W,
                        |ui, w| {
                            ui.spacing_mut().interact_size = vec2(w, ROW_H);
                            ui.add_sized(
                                [w, ROW_H],
                                DragValue::new(&mut gx).range(16..=4096).prefix("W: "),
                            )
                        },
                        |ui, w| {
                            ui.spacing_mut().interact_size = vec2(w, ROW_H);
                            ui.add_sized(
                                [w, ROW_H],
                                DragValue::new(&mut gy).range(16..=4096).prefix("H: "),
                            )
                        },
                    );
                    if rx.changed() || ry.changed() {
                        gv_grid = glam::UVec2::new(gx, gy);
                        changed = true;
                    }
                });
            }

            table_row(ui, t, "Default level size", |ui| {
                let mut lw = new_lvl_size.x.max(16);
                let mut lh = new_lvl_size.y.max(16);
                let (rx, ry) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lw).range(16..=8192).prefix("W: "),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lh).range(16..=8192).prefix("H: "),
                        )
                    },
                );
                if rx.changed() || ry.changed() {
                    new_lvl_size = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            let project_enums: Vec<(mv_core::id::EnumDefId, String)> = cx
                .project()
                .defs
                .enums
                .iter()
                .map(|e| (e.id, e.name.clone()))
                .collect();
            table_row(ui, t, "Biome", |ui| {
                let label = match biome_enum_id {
                    Some(eid) => project_enums
                        .iter()
                        .find(|(id, _)| *id == eid)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| format!("Missing Enum #{}", eid.0)),
                    None => "No biome enum".to_string(),
                };
                ComboBox::from_id_salt(("world_biome_enum_combo", world.id))
                    .selected_text(label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        use mv_canvas::widgets::combo_item::ComboUiExt;
                        if ui
                            .combo_item(biome_enum_id.is_none(), "No biome enum")
                            .clicked()
                        {
                            biome_enum_id = None;
                            changed = true;
                        }
                        if project_enums.is_empty() {
                            ui.separator();
                            ui.label(
                                RichText::new("No project enums yet")
                                    .size(11.0)
                                    .color(t.muted),
                            );
                        } else {
                            ui.separator();
                            for (eid, ename) in &project_enums {
                                if ui.combo_item(biome_enum_id == Some(*eid), ename).clicked() {
                                    biome_enum_id = Some(*eid);
                                    changed = true;
                                }
                            }
                        }
                    });
            });

            if changed {
                cx.exec(UpdateWorldPropertiesCommand::with_stroke(
                    world.id,
                    name,
                    layout,
                    Some(gv_grid),
                    new_lvl_size,
                    biome_enum_id,
                    world.id.0 ^ 0x574F_524C,
                ));
            }

            // Layer Tags moved from floating toolbar into World Settings Inspector
            let mut inc_tags = world.included_layer_tags.clone();
            let mut exc_tags = world.excluded_layer_tags.clone();
            let mut tags_changed = false;
            let all_tags = world_tag_pool(cx.project(), &inc_tags, &exc_tags);
            let tags_available = !all_tags.is_empty();
            table_row(ui, t, "Include tags", |ui| {
                let row = ui.add_enabled_ui(tags_available, |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    for ev in tag_row(ui, &inc_tags, &all_tags) {
                        apply_tag_event(&mut inc_tags, ev, &mut tags_changed);
                    }
                });
                if !tags_available {
                    row.response
                        .on_hover_text("No tags in this project yet - tag a layer first");
                }
            });
            table_row(ui, t, "Exclude tags", |ui| {
                let row = ui.add_enabled_ui(tags_available, |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    for ev in tag_row(ui, &exc_tags, &all_tags) {
                        apply_tag_event(&mut exc_tags, ev, &mut tags_changed);
                    }
                });
                if !tags_available {
                    row.response
                        .on_hover_text("No tags in this project yet - tag a layer first");
                }
            });
            if tags_changed {
                cx.exec(SetWorldLayerTagsCommand::with_stroke(
                    world.id,
                    inc_tags,
                    exc_tags,
                    world.id.0.wrapping_add(0x5754_4701),
                ));
            }
            let unused = PruneUnusedWorldLayersCommand::count_unused(cx.project(), world.id);
            if unused > 0
                && ui
                    .add_sized(
                        [ui.available_width(), ROW_H],
                        egui::Button::new(format!("Prune {unused} unused layers")),
                    )
                    .clicked()
            {
                cx.exec(PruneUnusedWorldLayersCommand::new(world.id));
            }
        },
    );
}
