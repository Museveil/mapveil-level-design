//! Per-level layer instance group and inline auto-rule controls for the right-dock Inspector.

use egui::{vec2, ComboBox, CornerRadius, DragValue, Id, RichText, Stroke, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::collapsible_group;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::level::Level;
use mv_feature_layers::{RerollAutoSeedCommand, UpdateAutoRuleCommand, UpdateLayerInstanceCommand};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;

use super::widgets::{render_iid_row, table_row, two_col_or_stack};
use super::{ROW_GAP, ROW_H};
use crate::features::layers::auto_tile_rule_props::render_rule_offset_modulo_perlin_groups;

fn render_layer_auto_controls(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level_id: mv_core::id::LevelId,
    layer_def: &mv_core::defs::LayerDef,
    layer_inst: Option<&mv_core::layer::LayerInstance>,
) {
    let lay_id = layer_def.id;
    let current_seed = layer_inst.map(|inst| inst.auto_seed);

    table_row(ui, t, "RANDOMIZE", |ui| {
        let w = ui.available_width();
        let rand_btn = egui::Button::new(RichText::new("Randomize").size(11.0).color(t.ink_strong))
            .fill(t.accent.gamma_multiply(0.75))
            .stroke(Stroke::new(1.0, t.accent))
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(w, ROW_H));
        if ui.add_sized([w, ROW_H], rand_btn).clicked() {
            let next = mv_core::layer::random_auto_seed();
            cx.exec(RerollAutoSeedCommand::new(level_id, lay_id, next));
        }
    });

    table_row(ui, t, "AUTO SEED", |ui| {
        let w = ui.available_width();
        let seed_buf_id = Id::new(("inspector_auto_seed_buf", level_id, lay_id));
        let mut seed_buf = ui
            .ctx()
            .data_mut(|d| d.get_temp::<String>(seed_buf_id))
            .unwrap_or_else(|| current_seed.map(|s| s.to_string()).unwrap_or_default());

        let resp = ui.add_sized(
            [w, ROW_H],
            theme::form_text_edit(&mut seed_buf)
                .desired_width(w)
                .hint_text("-"),
        );

        let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if resp.has_focus() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(seed_buf_id, seed_buf.clone()));
        } else if enter_pressed || resp.lost_focus() {
            if let Ok(parsed) = seed_buf.trim().parse::<u64>() {
                if parsed != 0 && current_seed != Some(parsed) {
                    cx.exec(RerollAutoSeedCommand::new(level_id, lay_id, parsed));
                }
            }
            ui.ctx().data_mut(|d| d.remove::<String>(seed_buf_id));
        } else {
            ui.ctx().data_mut(|d| d.remove::<String>(seed_buf_id));
        }
    });

    // Two-way synced Group & Rule selectors (defaults to first group / first rule).
    let groups = &layer_def.auto_rule_groups;
    let selected_group_idx = cx
        .session()
        .selected_auto_rule_group
        .and_then(|gid| groups.iter().position(|g| g.id == gid))
        .unwrap_or(0);
    let Some(selected_group) = groups.get(selected_group_idx) else {
        return;
    };
    let selected_rule_idx = cx
        .session()
        .selected_auto_rule
        .and_then(|rid| selected_group.rules.iter().position(|r| r.id == rid))
        .unwrap_or(0);
    let mut next_group_id = selected_group.id;
    let mut next_rule_id = selected_group.rules.get(selected_rule_idx).map(|r| r.id);
    let mut selection_changed = false;

    table_row(ui, t, "GROUP", |ui| {
        let w = ui.available_width();
        ComboBox::from_id_salt(("inspector_auto_rule_group", level_id, lay_id))
            .selected_text(&selected_group.name)
            .width(w)
            .truncate()
            .show_ui(ui, |ui| {
                for grp in groups {
                    if ui.combo_item(grp.id == next_group_id, &grp.name).clicked()
                        && grp.id != next_group_id
                    {
                        next_group_id = grp.id;
                        next_rule_id = grp.rules.first().map(|r| r.id);
                        selection_changed = true;
                    }
                }
            });
    });

    let active_group = groups
        .iter()
        .find(|g| g.id == next_group_id)
        .unwrap_or(selected_group);

    table_row(ui, t, "RULE", |ui| {
        let w = ui.available_width();
        let rule_label = active_group
            .rules
            .iter()
            .find(|r| Some(r.id) == next_rule_id)
            .map(|r| format!("Rule #{}", r.id.0))
            .unwrap_or_else(|| "No rules".to_string());
        ComboBox::from_id_salt(("inspector_auto_rule", level_id, lay_id))
            .selected_text(rule_label)
            .width(w)
            .truncate()
            .show_ui(ui, |ui| {
                for rule in &active_group.rules {
                    let lbl = format!("Rule #{}", rule.id.0);
                    if ui.combo_item(Some(rule.id) == next_rule_id, lbl).clicked()
                        && Some(rule.id) != next_rule_id
                    {
                        next_rule_id = Some(rule.id);
                        selection_changed = true;
                    }
                }
            });
    });

    if selection_changed {
        cx.emit(EditorEvent::SetSelectedAutoRule {
            group_id: Some(next_group_id),
            rule_id: next_rule_id,
        });
    }

    if let Some(rule) = active_group
        .rules
        .iter()
        .find(|r| Some(r.id) == next_rule_id)
    {
        let mut draft = rule.clone();
        let mut rule_changed = false;
        let link_x_id = Id::new(("inspector_rule_link_x", rule.id));
        let link_y_id = Id::new(("inspector_rule_link_y", rule.id));
        let mut link_x = ui
            .ctx()
            .data_mut(|d| d.get_temp::<bool>(link_x_id))
            .unwrap_or(false);
        let mut link_y = ui
            .ctx()
            .data_mut(|d| d.get_temp::<bool>(link_y_id))
            .unwrap_or(false);

        ui.add_space(6.0);
        render_rule_offset_modulo_perlin_groups(
            ui,
            t,
            &mut draft,
            &mut rule_changed,
            &mut link_x,
            &mut link_y,
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Berlaku di semua level")
                .size(10.5)
                .color(t.muted),
        );

        ui.ctx().data_mut(|d| {
            d.insert_temp(link_x_id, link_x);
            d.insert_temp(link_y_id, link_y);
        });

        if rule_changed && draft != *rule {
            let stroke = rule.id.0.wrapping_add(0x4155_5401);
            cx.exec(UpdateAutoRuleCommand::with_stroke(
                layer_def.id,
                active_group.id,
                draft,
                stroke,
            ));
        }
    }
}

pub(super) fn render_layer_instance_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
    lay_id: mv_core::id::LayerDefId,
) {
    let Some(layer_def) = cx.project().defs.layer(lay_id).cloned() else {
        return;
    };
    let Some(layer_inst) = level.layer(lay_id).cloned() else {
        collapsible_group(
            ui,
            t,
            Id::new("inspector_layer_inst_grp"),
            "LAYER (LEVEL)",
            1,
            Some(t.accent),
            |ui| {
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                table_row(ui, t, "NAME", |ui| {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    ui.add(
                        egui::Label::new(
                            RichText::new(&layer_def.name).strong().color(t.ink_strong),
                        )
                        .truncate(),
                    );
                });
                table_row(ui, t, "KIND", |ui| {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    ui.add(egui::Label::new(format!("{:?}", layer_def.kind)).truncate());
                });
                ui.label(
                    RichText::new("Layer instance not present in this level.")
                        .size(11.0)
                        .color(t.muted),
                );
            },
        );
        if layer_def.layer_has_auto_rules() {
            ui.add_space(6.0);
            collapsible_group(
                ui,
                t,
                Id::new("inspector_layer_auto_rules_grp"),
                "AUTO RULES",
                layer_def.auto_rule_groups.len(),
                Some(t.accent),
                |ui| {
                    ui.spacing_mut().item_spacing.y = ROW_GAP;
                    render_layer_auto_controls(ui, cx, t, level.id, &layer_def, None);
                },
            );
        }
        return;
    };
    collapsible_group(
        ui,
        t,
        Id::new("inspector_layer_inst_grp"),
        "LAYER (LEVEL)",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &layer_inst.iid);
            });
            table_row(ui, t, "NAME", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.add(
                    egui::Label::new(RichText::new(&layer_def.name).strong().color(t.ink_strong))
                        .truncate(),
                );
            });
            table_row(ui, t, "KIND", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.add(egui::Label::new(format!("{:?}", layer_def.kind)).truncate());
            });
            table_row(ui, t, "GRID SIZE", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.add(
                    egui::Label::new(format!(
                        "{} × {} px",
                        layer_def.grid_size.x, layer_def.grid_size.y
                    ))
                    .truncate(),
                );
            });

            let mut visible = layer_inst.visible;
            let mut opacity_pct = (layer_inst.opacity * 100.0).round() as u32;
            let mut offset = layer_inst.px_offset;
            let mut doc_buf = layer_inst.doc.clone().unwrap_or_default();
            let doc_hint = layer_def
                .doc
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Per-level layer note...");
            let mut changed = false;

            table_row(ui, t, "VISIBLE", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                if ui.checkbox(&mut visible, "").changed() {
                    changed = true;
                }
            });
            table_row(ui, t, "OPACITY", |ui| {
                let w = ui.available_width();
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                if ui
                    .add_sized(
                        [w, ROW_H],
                        DragValue::new(&mut opacity_pct).range(0..=100).suffix(" %"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            table_row(ui, t, "OFFSET", |ui| {
                let (ox, oy) = two_col_or_stack(
                    ui,
                    150.0,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut offset.x).speed(1.0).prefix("X: "),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut offset.y).speed(1.0).prefix("Y: "),
                        )
                    },
                );
                if ox.changed() || oy.changed() {
                    changed = true;
                }
            });
            table_row(ui, t, "DOC", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        theme::form_text_edit(&mut doc_buf)
                            .desired_width(w)
                            .hint_text(doc_hint),
                    )
                    .changed()
                {
                    changed = true;
                }
            });

            if changed {
                let next_doc = if doc_buf.trim().is_empty() {
                    None
                } else {
                    Some(doc_buf)
                };
                cx.exec(UpdateLayerInstanceCommand::with_stroke(
                    level.id,
                    lay_id,
                    visible,
                    (opacity_pct.min(100) as f32) / 100.0,
                    offset,
                    next_doc,
                    (level.id.0 << 16) ^ lay_id.0 ^ 0x4C41_5952,
                ));
            }
        },
    );

    if layer_def.layer_has_auto_rules() {
        ui.add_space(6.0);
        collapsible_group(
            ui,
            t,
            Id::new("inspector_layer_auto_rules_grp"),
            "AUTO RULES",
            layer_def.auto_rule_groups.len(),
            Some(t.accent),
            |ui| {
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                render_layer_auto_controls(ui, cx, t, level.id, &layer_def, Some(&layer_inst));
            },
        );
    }
}
