//! Dedicated 2-column Inspector sections for selected [`ParallaxItem`] entries.
//!
//! Reuses `InspectorPanel`'s invisible 2-column table helpers (`table_row`,
//! `two_col_or_stack`, `collapsible_group`) so every field aligns identically
//! with `LAYER (LEVEL)` and `LEVEL PROPERTIES`.

mod image_picker_modal;
mod sections;
mod source_section;

use egui::{Button, CornerRadius, Id, RichText, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::collapsible_group;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::LayerData;
use mv_core::parallax::{assign_fresh_ids, ParallaxItem};
use mv_feature_layers::{
    InsertParallaxItemsCommand, RemoveParallaxItemCommand, UpdateParallaxItemCommand,
};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;

use self::sections::{render_item_meta_group, render_motion_group, render_transform_group};
use self::source_section::render_source_group;
use super::inspector_panel::{two_col_or_stack, ROW_GAP, ROW_H};

const CLIPBOARD_TEMP_ID: &str = "mv_parallax_clipboard_items";

/// Renders the Inspector groups for `selected_ids` inside `(level_id, layer_def_id)`.
pub(super) fn render_parallax_inspector(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level_id: LevelId,
    layer_def_id: LayerDefId,
    selected_ids: &[u64],
) {
    let items: Vec<ParallaxItem> = cx
        .project()
        .level(level_id)
        .and_then(|l| l.layer(layer_def_id))
        .and_then(|inst| match &inst.data {
            LayerData::Parallax(v) => Some(v.clone()),
            _ => None,
        })
        .unwrap_or_default();

    let selected: Vec<ParallaxItem> = items
        .iter()
        .filter(|it| selected_ids.contains(&it.id))
        .cloned()
        .collect();

    if selected.is_empty() {
        return;
    }

    let next_id = items.iter().map(|i| i.id).max().unwrap_or(0) + 1;

    // Multi-select summary view
    if selected.len() > 1 {
        render_multi_select(ui, cx, t, level_id, layer_def_id, &selected, next_id);
        return;
    }

    // Single-item 4-group inspector
    let item = &selected[0];
    let mut draft = item.clone();
    let mut changed = false;
    let mut copy_now = false;
    let mut dup_now = false;
    let mut del_now = false;

    let mut existing_groups: Vec<String> = items
        .iter()
        .filter_map(|i| i.group.clone())
        .filter(|s| !s.trim().is_empty())
        .collect();
    existing_groups.sort_by_key(|a| a.to_lowercase());
    existing_groups.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    render_item_meta_group(
        ui,
        t,
        layer_def_id,
        &mut draft,
        &existing_groups,
        &mut changed,
        &mut copy_now,
        &mut dup_now,
        &mut del_now,
    );
    ui.add_space(6.0);
    render_source_group(
        ui,
        t,
        cx.project(),
        cx.assets(),
        level_id,
        layer_def_id,
        &mut draft,
        &mut changed,
    );
    ui.add_space(6.0);
    render_motion_group(ui, t, layer_def_id, &mut draft, &mut changed);
    ui.add_space(6.0);
    render_transform_group(ui, t, layer_def_id, &mut draft, &mut changed);

    if copy_now {
        copy_to_clipboard(ui.ctx(), &[draft.clone()]);
    }
    if changed {
        cx.exec(UpdateParallaxItemCommand::new(
            level_id,
            layer_def_id,
            draft,
        ));
    }
    if dup_now {
        let clones = assign_fresh_ids(std::slice::from_ref(item), next_id);
        let new_ids: Vec<u64> = clones.iter().map(|i| i.id).collect();
        let at = items.iter().position(|i| i.id == item.id).map(|i| i + 1);
        cx.exec(InsertParallaxItemsCommand::new(
            level_id,
            layer_def_id,
            at,
            clones,
        ));
        cx.emit(EditorEvent::SelectionChanged(Selection::ParallaxItems {
            layer_id: layer_def_id,
            item_ids: new_ids,
        }));
    }
    if del_now {
        cx.exec(RemoveParallaxItemCommand::new(
            level_id,
            layer_def_id,
            item.id,
        ));
        cx.emit(EditorEvent::SelectionChanged(Selection::None));
    }
}

fn render_multi_select(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level_id: LevelId,
    layer_def_id: LayerDefId,
    selected: &[ParallaxItem],
    next_id: u64,
) {
    let mut insert_cmd: Option<InsertParallaxItemsCommand> = None;
    let mut remove_cmds: Vec<RemoveParallaxItemCommand> = Vec::new();
    let mut clear_sel = false;

    collapsible_group(
        ui,
        t,
        Id::new(("insp_parallax_multi", layer_def_id)),
        &format!("PARALLAX ITEMS ({})", selected.len()),
        selected.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            ui.label(
                RichText::new("Multiple parallax items selected.")
                    .size(11.0)
                    .color(t.muted),
            );
            let (copy_clicked, dup_clicked) = two_col_or_stack(
                ui,
                150.0,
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
            if copy_clicked {
                copy_to_clipboard(ui.ctx(), selected);
            }
            if dup_clicked {
                let clones = assign_fresh_ids(selected, next_id);
                insert_cmd = Some(InsertParallaxItemsCommand::new(
                    level_id,
                    layer_def_id,
                    None,
                    clones,
                ));
            }
            let del_w = ui.available_width();
            if ui
                .add_sized(
                    [del_w, ROW_H],
                    Button::new(RichText::new("Delete Selected").color(t.bad))
                        .corner_radius(CornerRadius::ZERO),
                )
                .clicked()
            {
                for it in selected {
                    remove_cmds.push(RemoveParallaxItemCommand::new(
                        level_id,
                        layer_def_id,
                        it.id,
                    ));
                }
                clear_sel = true;
            }
        },
    );
    if let Some(cmd) = insert_cmd {
        cx.exec(cmd);
    }
    for cmd in remove_cmds {
        cx.exec(cmd);
    }
    if clear_sel {
        cx.emit(EditorEvent::SelectionChanged(Selection::None));
    }
}

fn copy_to_clipboard(ctx: &egui::Context, items: &[ParallaxItem]) {
    if !items.is_empty() {
        ctx.data_mut(|d| d.insert_temp(Id::new(CLIPBOARD_TEMP_ID), items.to_vec()));
    }
}
