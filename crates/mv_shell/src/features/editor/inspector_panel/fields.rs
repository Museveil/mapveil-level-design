//! Level custom fields group and single-field editor row for the right-dock Inspector.

use egui::{vec2, Id, RichText, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::collapsible_group;
use mv_core::fields::{FieldDef, FieldValue};
use mv_core::level::Level;
use mv_feature_entities::field_defs::{
    coerce_for_field_def, default_field_value, default_value_for_field,
};
use mv_feature_entities::field_editors::{entity_choices, field_value_editor, FieldEditorContext};
use mv_feature_world::SetLevelFieldValuesCommand;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;

use super::widgets::table_row;
use super::{ROW_GAP, ROW_H};

pub(super) fn render_level_custom_fields_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
) {
    let field_defs = cx.project().defs.level_fields.clone();
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_level_custom_fields", level.id)),
        "CUSTOM FIELDS",
        field_defs.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            if field_defs.is_empty() {
                ui.label(
                    RichText::new("No level custom fields defined.")
                        .small()
                        .color(t.muted),
                );
            } else {
                for fdef in &field_defs {
                    render_single_level_field_row(ui, cx, t, level, fdef);
                }
            }
            ui.add_space(6.0);
            if ui
                .add_sized(
                    [ui.available_width(), ROW_H],
                    egui::Button::new("EDIT CUSTOM FIELDS"),
                )
                .clicked()
            {
                cx.emit(EditorEvent::OpenLevelCustomFieldsModal);
            }
        },
    );
}

fn render_single_level_field_row(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
    fdef: &FieldDef,
) {
    let enum_defs = cx.project().defs.enums.clone();
    let choices = entity_choices(cx.project());
    let project_root = cx.assets().project_dir();
    let current = level.fields.get(&fdef.name).cloned();
    let mut val = current
        .clone()
        .unwrap_or_else(|| default_value_for_field(fdef, &enum_defs));

    let mut open_text_req: Option<Option<usize>> = None;
    table_row(ui, t, &fdef.name, |ui| {
        let w = ui.available_width();
        let can_inline_reset = current.is_some() && w >= 160.0;
        let reset_w = if can_inline_reset { ROW_H + 4.0 } else { 0.0 };
        let field_w = (w - reset_w).floor().max(48.0);

        if fdef.can_be_null && !fdef.is_array() {
            let mut is_null = matches!(val, FieldValue::Null);
            if ui
                .checkbox(&mut is_null, "null")
                .on_hover_text("Toggle null value")
                .changed()
            {
                let next = if is_null {
                    FieldValue::Null
                } else {
                    default_field_value(&fdef.field_type, &enum_defs)
                };
                cx.exec(SetLevelFieldValuesCommand::with_stroke(
                    level.id,
                    vec![(fdef.name.clone(), Some(next))],
                    level.id.0 ^ fdef.id.0,
                ));
                return;
            }
        }

        if !matches!(val, FieldValue::Null) {
            let mut pending_cmd: Option<SetLevelFieldValuesCommand> = None;
            {
                let mut editor_ctx = FieldEditorContext::new(&enum_defs, &choices)
                    .with_field_def(fdef)
                    .with_canvas_services(false, &cx.project().defs.tilesets, cx.assets());
                editor_ctx.width = field_w;

                if can_inline_reset {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_min_width(field_w);
                            ui.set_max_width(field_w);
                            let resp =
                                field_value_editor(ui, &mut val, &fdef.field_type, &editor_ctx);
                            if let Some(array_index) = resp.open_text_editor {
                                open_text_req = Some(array_index);
                            }
                            let browsed = crate::shared::file_dialog::browse_file_value(
                                resp.browse_file,
                                &fdef.accept_file_types,
                                project_root.as_deref(),
                                &mut val,
                            );
                            if resp.changed || browsed {
                                let coerced = coerce_for_field_def(&val, fdef, &enum_defs);
                                pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                    level.id,
                                    vec![(fdef.name.clone(), Some(coerced))],
                                    level.id.0 ^ fdef.id.0,
                                ));
                            }
                        });
                        ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
                        if ui
                            .add_sized(
                                [ROW_H, ROW_H],
                                egui::Button::new(mv_canvas::icons::Icon::Reset.rich(
                                    ui.ctx(),
                                    13.0,
                                    t.ink,
                                )),
                            )
                            .on_hover_text("Reset to default")
                            .clicked()
                        {
                            pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                level.id,
                                vec![(fdef.name.clone(), None)],
                                level.id.0 ^ fdef.id.0,
                            ));
                        }
                    });
                } else {
                    let resp = field_value_editor(ui, &mut val, &fdef.field_type, &editor_ctx);
                    if let Some(array_index) = resp.open_text_editor {
                        open_text_req = Some(array_index);
                    }
                    let browsed = crate::shared::file_dialog::browse_file_value(
                        resp.browse_file,
                        &fdef.accept_file_types,
                        project_root.as_deref(),
                        &mut val,
                    );
                    if resp.changed || browsed {
                        let coerced = coerce_for_field_def(&val, fdef, &enum_defs);
                        pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(coerced))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                    if current.is_some() {
                        ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
                        if ui
                            .add_sized(
                                [ROW_H, ROW_H],
                                egui::Button::new(mv_canvas::icons::Icon::Reset.rich(
                                    ui.ctx(),
                                    13.0,
                                    t.ink,
                                )),
                            )
                            .on_hover_text("Reset to default")
                            .clicked()
                        {
                            pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                level.id,
                                vec![(fdef.name.clone(), None)],
                                level.id.0 ^ fdef.id.0,
                            ));
                        }
                    }
                }
            }
            if let Some(cmd) = pending_cmd {
                cx.exec(cmd);
            }
            if let Some(array_index) = open_text_req {
                cx.emit(EditorEvent::OpenLevelFieldTextEditor {
                    level_id: level.id,
                    field_name: fdef.name.clone(),
                    array_index,
                });
            }
        } else if current.is_some() {
            ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
            if ui
                .add_sized(
                    [ROW_H, ROW_H],
                    egui::Button::new(mv_canvas::icons::Icon::Reset.rich(ui.ctx(), 13.0, t.ink)),
                )
                .on_hover_text("Reset to default")
                .clicked()
            {
                cx.exec(SetLevelFieldValuesCommand::with_stroke(
                    level.id,
                    vec![(fdef.name.clone(), None)],
                    level.id.0 ^ fdef.id.0,
                ));
            }
        }
    });
}
