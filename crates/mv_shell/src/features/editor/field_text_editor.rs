//! Shell-owned modal text editor for every multi-line field value and default.
//!
//! Panels and inspectors only render a concise summary plus `Edit...` and emit
//! an [`EditorEvent`]. The shell opens the shared text-editor dialog, reads the
//! current value from the applying [`Project`], and applies the outcome through
//! the existing entity/level/field-definition commands.

use egui::{Context, Ui};
use mv_canvas::theme::Tokens;
use mv_core::fields::{FieldDef, FieldValue};
use mv_core::id::{EntityDefId, EntityId, LevelId};
use mv_core::project::Project;
use mv_feature_entities::{
    default_value_for_field, EntityFieldUpdate, SetEntityFieldValuesCommand,
    UpdateEntityFieldCommand,
};
use mv_feature_world::{SetLevelFieldValuesCommand, UpdateLevelFieldDefCommand};
use mv_ui_api::events::EditorEvent;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::text_editor_dialog::{
    render_text_editor_dialog, TextEditorDialogState, TextEditorOutcome, MULTILINE_FIELD_INFO,
};

/// What a saved/deleted text-editor value should be written to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldTextEditorTarget {
    /// A multi-line field value on one or more entity instances in a level.
    EntityField {
        level_id: LevelId,
        entity_ids: Vec<EntityId>,
        field_name: String,
        array_index: Option<usize>,
    },
    /// A multi-line custom field value on a level.
    LevelField {
        level_id: LevelId,
        field_name: String,
        array_index: Option<usize>,
    },
    /// A multi-line field default value on an entity definition.
    EntityFieldDefault {
        entity_def_id: EntityDefId,
        field_name: String,
        array_index: Option<usize>,
    },
    /// A multi-line field default value in `Definitions::level_fields`.
    LevelFieldDefault {
        field_name: String,
        array_index: Option<usize>,
    },
}

/// Shell state for the global multi-line field text editor.
#[derive(Default)]
pub struct FieldTextEditorState {
    /// Shared modal dialog state.
    pub dialog: TextEditorDialogState,
    /// Target receiving the dialog's Save/Delete outcome.
    pub target: Option<FieldTextEditorTarget>,
}

impl FieldTextEditorState {
    /// Returns whether the modal is currently open.
    pub fn is_open(&self) -> bool {
        self.dialog.is_open
    }
}

/// Opens the dialog for an entity field value event.
pub fn open_entity_field(
    app: &mut ShellApp,
    level_id: LevelId,
    entity_ids: Vec<EntityId>,
    field_name: String,
    array_index: Option<usize>,
) {
    open_target(
        app,
        FieldTextEditorTarget::EntityField {
            level_id,
            entity_ids,
            field_name,
            array_index,
        },
    );
}

/// Opens the dialog for a level field value event.
pub fn open_level_field(
    app: &mut ShellApp,
    level_id: LevelId,
    field_name: String,
    array_index: Option<usize>,
) {
    open_target(
        app,
        FieldTextEditorTarget::LevelField {
            level_id,
            field_name,
            array_index,
        },
    );
}

/// Opens the dialog for an entity field default value event.
pub fn open_entity_def_field_default(
    app: &mut ShellApp,
    entity_def_id: EntityDefId,
    field_name: String,
    array_index: Option<usize>,
) {
    open_target(
        app,
        FieldTextEditorTarget::EntityFieldDefault {
            entity_def_id,
            field_name,
            array_index,
        },
    );
}

/// Opens the dialog for a level field default value event.
pub fn open_level_field_def_default(
    app: &mut ShellApp,
    field_name: String,
    array_index: Option<usize>,
) {
    open_target(
        app,
        FieldTextEditorTarget::LevelFieldDefault {
            field_name,
            array_index,
        },
    );
}

/// Dispatches an open-dialog editor event to the matching field target helper.
pub fn handle_open_event(app: &mut ShellApp, event: &EditorEvent) {
    match event {
        EditorEvent::OpenEntityFieldTextEditor {
            level_id,
            entity_ids,
            field_name,
            array_index,
        } => open_entity_field(
            app,
            *level_id,
            entity_ids.clone(),
            field_name.clone(),
            *array_index,
        ),
        EditorEvent::OpenLevelFieldTextEditor {
            level_id,
            field_name,
            array_index,
        } => open_level_field(app, *level_id, field_name.clone(), *array_index),
        EditorEvent::OpenEntityDefFieldDefaultTextEditor {
            entity_def_id,
            field_name,
            array_index,
        } => open_entity_def_field_default(app, *entity_def_id, field_name.clone(), *array_index),
        EditorEvent::OpenLevelFieldDefDefaultTextEditor {
            field_name,
            array_index,
        } => open_level_field_def_default(app, field_name.clone(), *array_index),
        _ => {}
    }
}

fn index_suffix(array_index: Option<usize>) -> String {
    array_index
        .map(|idx| format!(" [{idx}]"))
        .unwrap_or_default()
}

fn open_target(app: &mut ShellApp, target: FieldTextEditorTarget) {
    let Some((title, current)) = current_text_and_title(&app.project, &target) else {
        return;
    };
    app.field_text_editor.dialog.delete_tooltip = "Clear this multi-line value".to_string();
    app.field_text_editor
        .dialog
        .open(title, MULTILINE_FIELD_INFO, Some(current.as_str()));
    app.field_text_editor.target = Some(target);
}

fn current_text_and_title(
    project: &Project,
    target: &FieldTextEditorTarget,
) -> Option<(String, String)> {
    match target {
        FieldTextEditorTarget::EntityField {
            level_id,
            entity_ids,
            field_name,
            array_index,
        } => {
            let level = project.level(*level_id)?;
            let entity_id = *entity_ids.first()?;
            let entity = level.entity(entity_id)?;
            let def = project.defs.entity(entity.def_id)?;
            let field = def.field_def(field_name)?;
            let value = entity
                .fields
                .get(field_name)
                .cloned()
                .unwrap_or_else(|| default_value_for_field(field, &project.defs.enums));
            let current = value_text_for_target(&value, *array_index);
            let suffix = index_suffix(*array_index);
            let title = format!(
                "ENTITY #{} MULTILINE FIELD · {}{}",
                entity_id.0, field_name, suffix
            );
            Some((title, current))
        }
        FieldTextEditorTarget::LevelField {
            level_id,
            field_name,
            array_index,
        } => {
            let level = project.level(*level_id)?;
            let field = project
                .defs
                .level_fields
                .iter()
                .find(|f| f.name == *field_name)?;
            let value = level
                .fields
                .get(field_name)
                .cloned()
                .unwrap_or_else(|| default_value_for_field(field, &project.defs.enums));
            let current = value_text_for_target(&value, *array_index);
            let suffix = index_suffix(*array_index);
            let title = format!(
                "LEVEL #{} CUSTOM FIELD · {}{}",
                level_id.0, field_name, suffix
            );
            Some((title, current))
        }
        FieldTextEditorTarget::EntityFieldDefault {
            entity_def_id,
            field_name,
            array_index,
        } => {
            let def = project.defs.entity(*entity_def_id)?;
            let field = def.field_def(field_name)?;
            let value = field
                .default_value
                .clone()
                .unwrap_or_else(|| default_multiline_value(field, *array_index));
            let current = value_text_for_target(&value, *array_index);
            let suffix = index_suffix(*array_index);
            let title = format!("ENTITY FIELD DEFAULT · {}{}", field_name, suffix);
            Some((title, current))
        }
        FieldTextEditorTarget::LevelFieldDefault {
            field_name,
            array_index,
        } => {
            let field = project
                .defs
                .level_fields
                .iter()
                .find(|f| f.name == *field_name)?;
            let value = field
                .default_value
                .clone()
                .unwrap_or_else(|| default_multiline_value(field, *array_index));
            let current = value_text_for_target(&value, *array_index);
            let suffix = index_suffix(*array_index);
            let title = format!("LEVEL FIELD DEFAULT · {}{}", field_name, suffix);
            Some((title, current))
        }
    }
}

fn default_multiline_value(field: &FieldDef, array_index: Option<usize>) -> FieldValue {
    if field.is_array() || array_index.is_some() {
        FieldValue::Array(Vec::new())
    } else {
        FieldValue::Multilines(String::new())
    }
}

fn field_value_text(value: &FieldValue) -> String {
    match value {
        FieldValue::Multilines(text) | FieldValue::String(text) | FieldValue::FilePath(text) => {
            text.clone()
        }
        _ => String::new(),
    }
}

fn value_text_for_target(value: &FieldValue, array_index: Option<usize>) -> String {
    match array_index {
        Some(idx) => match value {
            FieldValue::Array(items) => items.get(idx).map(field_value_text).unwrap_or_default(),
            other if idx == 0 => field_value_text(other),
            _ => String::new(),
        },
        None => field_value_text(value),
    }
}

fn updated_multiline_value(
    field: &FieldDef,
    current: Option<&FieldValue>,
    array_index: Option<usize>,
    text: &str,
) -> FieldValue {
    if field.is_array() || array_index.is_some() {
        let idx = array_index.unwrap_or(0);
        let mut items = match current {
            Some(FieldValue::Array(items)) => items.clone(),
            Some(other) if idx == 0 => vec![FieldValue::Multilines(field_value_text(other))],
            _ => Vec::new(),
        };
        while items.len() <= idx {
            items.push(FieldValue::Multilines(String::new()));
        }
        items[idx] = FieldValue::Multilines(text.to_string());
        FieldValue::Array(items)
    } else {
        FieldValue::Multilines(text.to_string())
    }
}

/// Renders the global multi-line field text-editor modal when open and applies
/// its outcome as a queued command.
pub fn render_field_text_editor(app: &mut ShellApp, ctx: &Context) {
    if !app.field_text_editor.dialog.is_open {
        return;
    }
    let t = Tokens::get(ctx);
    let outcome = render_text_editor_dialog(
        ctx,
        &t,
        "field_multiline_text_editor",
        &mut app.field_text_editor.dialog,
        None::<fn(&mut Ui)>,
    );
    let Some(outcome) = outcome else {
        return;
    };
    let Some(target) = app.field_text_editor.target.take() else {
        return;
    };
    let text = match outcome {
        TextEditorOutcome::Save(text) => text,
        TextEditorOutcome::Delete => String::new(),
        TextEditorOutcome::Cancel => return,
    };
    apply_field_text_editor(app, target, text);
}

fn apply_field_text_editor(app: &mut ShellApp, target: FieldTextEditorTarget, text: String) {
    match target {
        FieldTextEditorTarget::EntityField {
            level_id,
            entity_ids,
            field_name,
            array_index,
        } => {
            let updates: Vec<EntityFieldUpdate> = {
                let Some(level) = app.project.level(level_id) else {
                    return;
                };
                let mut updates = Vec::new();
                for entity_id in entity_ids {
                    let Some(entity) = level.entity(entity_id) else {
                        continue;
                    };
                    let Some(def) = app.project.defs.entity(entity.def_id) else {
                        continue;
                    };
                    let Some(field) = def.field_def(&field_name) else {
                        continue;
                    };
                    let value = updated_multiline_value(
                        field,
                        entity.fields.get(&field_name),
                        array_index,
                        &text,
                    );
                    updates.push(EntityFieldUpdate {
                        entity_id,
                        field_name: field_name.clone(),
                        value,
                    });
                }
                updates
            };
            if !updates.is_empty() {
                app.execute_command(Box::new(SetEntityFieldValuesCommand::new(
                    level_id, updates,
                )));
            }
        }
        FieldTextEditorTarget::LevelField {
            level_id,
            field_name,
            array_index,
        } => {
            let next = {
                let Some(field_idx) = app
                    .project
                    .defs
                    .level_fields
                    .iter()
                    .position(|f| f.name == field_name)
                else {
                    return;
                };
                let field = &app.project.defs.level_fields[field_idx];
                let current = app
                    .project
                    .level(level_id)
                    .and_then(|level| level.fields.get(&field_name));
                updated_multiline_value(field, current, array_index, &text)
            };
            app.execute_command(Box::new(SetLevelFieldValuesCommand::with_stroke(
                level_id,
                vec![(field_name, Some(next))],
                level_id.0 ^ 0x4C56_4C46,
            )));
        }
        FieldTextEditorTarget::EntityFieldDefault {
            entity_def_id,
            field_name,
            array_index,
        } => {
            let updated = {
                let Some(def) = app.project.defs.entity(entity_def_id) else {
                    return;
                };
                let Some(field) = def.field_def(&field_name) else {
                    return;
                };
                let mut updated = field.clone();
                let next = updated_multiline_value(
                    field,
                    field.default_value.as_ref(),
                    array_index,
                    &text,
                );
                updated.default_value = Some(next);
                updated
            };
            app.execute_command(Box::new(UpdateEntityFieldCommand::new(
                entity_def_id,
                field_name,
                updated,
            )));
        }
        FieldTextEditorTarget::LevelFieldDefault {
            field_name,
            array_index,
        } => {
            let Some(idx) = app
                .project
                .defs
                .level_fields
                .iter()
                .position(|f| f.name == field_name)
            else {
                return;
            };
            let Some(field) = app.project.defs.level_fields.get(idx) else {
                return;
            };
            let mut updated = field.clone();
            let next =
                updated_multiline_value(field, field.default_value.as_ref(), array_index, &text);
            updated.default_value = Some(next);
            app.execute_command(Box::new(UpdateLevelFieldDefCommand::new(idx, updated)));
        }
    }
}
