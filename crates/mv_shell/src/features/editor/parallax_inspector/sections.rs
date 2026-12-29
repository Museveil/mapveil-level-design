//! Individual collapsible 2-column Inspector sections for a single [`ParallaxItem`].

use egui::{vec2, Button, ComboBox, CornerRadius, DragValue, Id, RichText, Ui};
use mv_canvas::theme::{form_text_edit, Tokens};
use mv_canvas::widgets::collapsible_group;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::id::LayerDefId;
use mv_core::parallax::{ParallaxItem, ParallaxPreset, RepeatMode};

use super::super::inspector_panel::{table_row, two_col_or_stack, ROW_GAP, ROW_H, TWO_COL_MIN_W};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_item_meta_group(
    ui: &mut Ui,
    t: &Tokens,
    layer_def_id: LayerDefId,
    draft: &mut ParallaxItem,
    existing_groups: &[String],
    changed: &mut bool,
    copy_now: &mut bool,
    dup_now: &mut bool,
    del_now: &mut bool,
) {
    collapsible_group(
        ui,
        t,
        Id::new(("insp_px_item", layer_def_id, draft.id)),
        "PARALLAX ITEM",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            table_row(ui, t, "ID", |ui| {
                ui.add(egui::Label::new(
                    RichText::new(format!("#{}", draft.id)).color(t.muted),
                ));
            });
            table_row(ui, t, "NAME", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized([w, ROW_H], form_text_edit(&mut draft.name))
                    .changed()
                {
                    *changed = true;
                }
            });
            table_row(ui, t, "VISIBLE", |ui| {
                if ui.checkbox(&mut draft.visible, "").changed() {
                    *changed = true;
                }
            });
            table_row(ui, t, "GROUP", |ui| {
                let w = ui.available_width();
                let mut grp_buf = draft.group.clone().unwrap_or_default();
                let mut grp_changed = false;
                if existing_groups.is_empty() {
                    if ui
                        .add_sized(
                            [w, ROW_H],
                            form_text_edit(&mut grp_buf).hint_text("Ungrouped"),
                        )
                        .changed()
                    {
                        grp_changed = true;
                    }
                } else {
                    let drop_w = 28.0;
                    let text_w = (w - drop_w - 4.0).max(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add_sized(
                                [text_w, ROW_H],
                                form_text_edit(&mut grp_buf).hint_text("Ungrouped"),
                            )
                            .changed()
                        {
                            grp_changed = true;
                        }
                        ComboBox::from_id_salt(("insp_px_grp", layer_def_id, draft.id))
                            .selected_text("")
                            .width(drop_w)
                            .show_ui(ui, |ui| {
                                if ui.combo_item(grp_buf.is_empty(), "(None)").clicked() {
                                    grp_buf.clear();
                                    grp_changed = true;
                                }
                                for g in existing_groups {
                                    if ui
                                        .combo_item(grp_buf.eq_ignore_ascii_case(g), g)
                                        .clicked()
                                    {
                                        grp_buf = g.clone();
                                        grp_changed = true;
                                    }
                                }
                            });
                    });
                }
                if grp_changed {
                    let trimmed = grp_buf.trim();
                    draft.group = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                    *changed = true;
                }
            });
            table_row(ui, t, "PRESETS", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for preset in ParallaxPreset::ALL {
                        let btn = Button::new(RichText::new(preset.label()).size(10.5))
                            .corner_radius(CornerRadius::ZERO);
                        if ui.add(btn).clicked() {
                            preset.apply(draft);
                            *changed = true;
                        }
                    }
                });
            });
            table_row(ui, t, "ACTIONS", |ui| {
                let (c, d) = two_col_or_stack(
                    ui,
                    140.0,
                    |ui, w| {
                        ui.add_sized(
                            [w, ROW_H],
                            Button::new("Copy").corner_radius(CornerRadius::ZERO),
                        )
                        .clicked()
                    },
                    |ui, w| {
                        ui.add_sized(
                            [w, ROW_H],
                            Button::new("Duplicate").corner_radius(CornerRadius::ZERO),
                        )
                        .clicked()
                    },
                );
                if c {
                    *copy_now = true;
                }
                if d {
                    *dup_now = true;
                }
                let del_w = ui.available_width();
                if ui
                    .add_sized(
                        [del_w, ROW_H],
                        Button::new(RichText::new("Delete").color(t.bad))
                            .corner_radius(CornerRadius::ZERO),
                    )
                    .clicked()
                {
                    *del_now = true;
                }
            });
        },
    );
}

pub(super) fn render_motion_group(
    ui: &mut Ui,
    t: &Tokens,
    layer_def_id: LayerDefId,
    draft: &mut ParallaxItem,
    changed: &mut bool,
) {
    collapsible_group(
        ui,
        t,
        Id::new(("insp_px_motion", layer_def_id, draft.id)),
        "MOTION & REPEAT",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            vec2_table_row(ui, t, "SPEED", &mut draft.speed, 0.05, None, changed);
            table_row(ui, t, "LOOP", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if ui.checkbox(&mut draft.loop_x, "X").changed() {
                        *changed = true;
                    }
                    if ui.checkbox(&mut draft.loop_y, "Y").changed() {
                        *changed = true;
                    }
                });
            });
            let rm_label = match draft.repeat_mode {
                RepeatMode::AutoSource => "Auto (Image)",
                RepeatMode::LevelSize => "Level Size",
                RepeatMode::Custom(_) => "Custom",
            };
            table_row(ui, t, "REPEAT", |ui| {
                let w = ui.available_width();
                ComboBox::from_id_salt(("insp_px_rm", layer_def_id, draft.id))
                    .selected_text(rm_label)
                    .width(w)
                    .show_ui(ui, |ui| {
                        if ui
                            .combo_value(
                                &mut draft.repeat_mode,
                                RepeatMode::AutoSource,
                                "Auto (Image)",
                            )
                            .changed()
                        {
                            *changed = true;
                        }
                        if ui
                            .combo_value(
                                &mut draft.repeat_mode,
                                RepeatMode::LevelSize,
                                "Level Size",
                            )
                            .changed()
                        {
                            *changed = true;
                        }
                        if ui
                            .combo_value(
                                &mut draft.repeat_mode,
                                RepeatMode::Custom(glam::Vec2::new(256.0, 256.0)),
                                "Custom",
                            )
                            .changed()
                        {
                            *changed = true;
                        }
                    });
            });
            if let RepeatMode::Custom(ref mut custom) = draft.repeat_mode {
                vec2_table_row(ui, t, "SIZE", custom, 1.0, Some(8.0..=8192.0), changed);
            }
            vec2_table_row(ui, t, "GAP", &mut draft.repeat_gap, 1.0, None, changed);
            vec2_table_row(ui, t, "SCROLL", &mut draft.auto_scroll, 1.0, None, changed);
        },
    );
}

pub(super) fn render_transform_group(
    ui: &mut Ui,
    t: &Tokens,
    layer_def_id: LayerDefId,
    draft: &mut ParallaxItem,
    changed: &mut bool,
) {
    collapsible_group(
        ui,
        t,
        Id::new(("insp_px_xform", layer_def_id, draft.id)),
        "TRANSFORM & STYLE",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            vec2_table_row(ui, t, "OFFSET", &mut draft.offset, 1.0, None, changed);
            vec2_table_row(
                ui,
                t,
                "SCALE",
                &mut draft.scale,
                0.05,
                Some(0.05..=16.0),
                changed,
            );
            let mut opacity_pct = (draft.opacity * 100.0).round() as u32;
            table_row(ui, t, "OPACITY", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        DragValue::new(&mut opacity_pct).range(0..=100).suffix(" %"),
                    )
                    .changed()
                {
                    draft.opacity = (opacity_pct as f32 / 100.0).clamp(0.0, 1.0);
                    *changed = true;
                }
            });
        },
    );
}

fn vec2_table_row(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    val: &mut glam::Vec2,
    speed: f64,
    range: Option<std::ops::RangeInclusive<f32>>,
    changed: &mut bool,
) {
    table_row(ui, t, label, |ui| {
        let rx = range.clone();
        let (cx_chg, cy_chg) = two_col_or_stack(
            ui,
            TWO_COL_MIN_W,
            |ui, w| {
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let mut dv = DragValue::new(&mut val.x).speed(speed).prefix("X: ");
                if let Some(r) = rx {
                    dv = dv.range(r);
                }
                ui.add_sized([w, ROW_H], dv).changed()
            },
            |ui, w| {
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let mut dv = DragValue::new(&mut val.y).speed(speed).prefix("Y: ");
                if let Some(r) = range {
                    dv = dv.range(r);
                }
                ui.add_sized([w, ROW_H], dv).changed()
            },
        );
        if cx_chg || cy_chg {
            *changed = true;
        }
    });
}
