//! Level properties group and biome enum value badge renderer.

use egui::{vec2, Color32, ComboBox, DragValue, Id, Sense, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::collapsible_group;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::{EnumDef, EnumValueDef};
use mv_core::level::Level;
use mv_feature_world::{LevelPropertiesSnapshot, UpdateLevelPropertiesCommand};
use mv_ui_api::context::EditorCtx;

use super::widgets::{render_iid_row, table_row, two_col_or_stack};
use super::{ROW_GAP, ROW_H, TWO_COL_MIN_W};
use crate::features::layers::rule_pattern_widget::draw_tile_in_rect;

/// Bound tile (or color fallback) for a biome Enum value in the Level Properties combo.
pub(super) fn paint_biome_value_badge(
    ui: &mut Ui,
    cx: &EditorCtx<'_>,
    enum_def: &EnumDef,
    val: &EnumValueDef,
    size_px: f32,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(size_px, size_px), Sense::hover());
    if let Some(tile_ref) = val.tile {
        let tileset_id = enum_def.tileset_id.unwrap_or(tile_ref.tileset_id);
        if let Some(tileset) = cx.project().defs.tileset(tileset_id) {
            if let Ok(texture) = cx.assets().load_texture(ui.ctx(), &tileset.path) {
                draw_tile_in_rect(
                    ui.painter(),
                    rect,
                    Some(tileset),
                    Some(&texture),
                    tile_ref.tile_id,
                    tile_ref.flip_x,
                    tile_ref.flip_y,
                    Color32::WHITE,
                );
                return;
            }
        }
    }
    let col = Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);
    ui.painter()
        .circle_filled(rect.center(), (size_px * 0.25).clamp(3.5, 5.0), col);
}

pub(super) fn render_level_properties_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
) {
    let biome_enum = cx
        .project()
        .worlds
        .iter()
        .find(|w| w.levels.iter().any(|l| l.id == level.id))
        .and_then(|w| w.biome_enum_id)
        .and_then(|eid| {
            cx.project()
                .defs
                .enums
                .iter()
                .find(|e| e.id == eid)
                .cloned()
        });
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_level_grp", level.id)),
        &format!("LEVEL PROPERTIES: \"{}\"", level.name),
        level.layers.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let mut snap = LevelPropertiesSnapshot {
                name: level.name.clone(),
                use_auto_identifier: level.use_auto_identifier,
                world_depth: level.world_depth,
                world_pos: level.world_pos,
                size_px: level.size_px,
                bg_color: level.bg_color,
                bg_rel_path: level.bg_rel_path.clone(),
                biome: level.biome.clone(),
            };
            let mut changed = false;

            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &level.iid);
            });

            table_row(ui, t, "Level identifier", |ui| {
                let w = ui.available_width();
                let check_w = 64.0;
                if w >= 165.0 {
                    let text_w = (w - check_w - 4.0).floor().max(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.add_enabled_ui(!snap.use_auto_identifier, |ui| {
                            if ui
                                .add_sized(
                                    [text_w, ROW_H],
                                    theme::form_text_edit(&mut snap.name).desired_width(text_w),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        if ui.checkbox(&mut snap.use_auto_identifier, "auto").changed() {
                            if snap.use_auto_identifier {
                                snap.name = format!("Level_{}", level.id.raw());
                            }
                            changed = true;
                        }
                    });
                } else {
                    ui.add_enabled_ui(!snap.use_auto_identifier, |ui| {
                        if ui
                            .add_sized(
                                [w, ROW_H],
                                theme::form_text_edit(&mut snap.name).desired_width(w),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    if ui.checkbox(&mut snap.use_auto_identifier, "auto").changed() {
                        if snap.use_auto_identifier {
                            snap.name = format!("Level_{}", level.id.raw());
                        }
                        changed = true;
                    }
                }
            });

            table_row(ui, t, "World depth", |ui| {
                let w = ui.available_width();
                let btn_w = ROW_H;
                if w >= 136.0 {
                    let dv_w = (w - 2.0 * btn_w - 8.0).floor().max(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().button_padding = vec2(2.0, 2.0);
                        ui.spacing_mut().interact_size = vec2(dv_w, ROW_H);
                        if ui
                            .add_sized(
                                [dv_w, ROW_H],
                                DragValue::new(&mut snap.world_depth).range(-64..=64),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.spacing_mut().interact_size = vec2(btn_w, ROW_H);
                        if ui
                            .add_sized([btn_w, ROW_H], egui::Button::new("↑"))
                            .clicked()
                        {
                            snap.world_depth += 1;
                            changed = true;
                        }
                        if ui
                            .add_sized([btn_w, ROW_H], egui::Button::new("↓"))
                            .clicked()
                        {
                            snap.world_depth -= 1;
                            changed = true;
                        }
                    });
                } else {
                    ui.spacing_mut().interact_size = vec2(w, ROW_H);
                    if ui
                        .add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_depth).range(-64..=64),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().button_padding = vec2(2.0, 2.0);
                        ui.spacing_mut().interact_size = vec2(btn_w, ROW_H);
                        if ui
                            .add_sized([btn_w, ROW_H], egui::Button::new("↑"))
                            .clicked()
                        {
                            snap.world_depth += 1;
                            changed = true;
                        }
                        if ui
                            .add_sized([btn_w, ROW_H], egui::Button::new("↓"))
                            .clicked()
                        {
                            snap.world_depth -= 1;
                            changed = true;
                        }
                    });
                }
            });

            table_row(ui, t, "World coords", |ui| {
                let (rx, ry) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_pos.x)
                                .speed(4.0)
                                .prefix("X: ")
                                .suffix(" px"),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_pos.y)
                                .speed(4.0)
                                .prefix("Y: ")
                                .suffix(" px"),
                        )
                    },
                );
                if rx.changed() || ry.changed() {
                    changed = true;
                }
            });

            table_row(ui, t, "Size", |ui| {
                let mut lw = snap.size_px.x.max(16);
                let mut lh = snap.size_px.y.max(16);
                let (rw, rh) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lw)
                                .range(16..=8192)
                                .speed(8.0)
                                .prefix("W: ")
                                .suffix(" px"),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lh)
                                .range(16..=8192)
                                .speed(8.0)
                                .prefix("H: ")
                                .suffix(" px"),
                        )
                    },
                );
                if rw.changed() || rh.changed() {
                    snap.size_px = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            if let Some(enum_def) = biome_enum.as_ref() {
                table_row(ui, t, "Biome", |ui| {
                    let selected_val = snap.biome.as_deref().and_then(|id| enum_def.value(id));
                    let label = match snap.biome.as_deref() {
                        Some(id) => selected_val
                            .map(|v| v.name.clone())
                            .unwrap_or_else(|| format!("Missing value '{id}'")),
                        None => "No biome".to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if let Some(val) = selected_val {
                            paint_biome_value_badge(ui, cx, enum_def, val, 18.0);
                        }
                        ComboBox::from_id_salt(("level_biome_combo", level.id))
                            .selected_text(label)
                            .width(ui.available_width())
                            .truncate()
                            .show_ui(ui, |ui| {
                                if ui.combo_value(&mut snap.biome, None, "No biome").changed() {
                                    changed = true;
                                }
                                ui.separator();
                                for val in &enum_def.values {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        paint_biome_value_badge(ui, cx, enum_def, val, 16.0);
                                        if ui
                                            .combo_value(
                                                &mut snap.biome,
                                                Some(val.id.clone()),
                                                &val.name,
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    });
                                }
                            });
                    });
                });
            }

            if changed {
                cx.exec(UpdateLevelPropertiesCommand::with_stroke(
                    level.id,
                    snap,
                    level.id.0 ^ 0x4C45_564C,
                ));
            }
        },
    );
}
