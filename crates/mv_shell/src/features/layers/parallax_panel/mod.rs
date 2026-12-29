//! Compact Parallax component list panel with collapsible groups, drag-and-drop
//! reordering across groups, selection sync with the Inspector, and portable Copy/Paste.

mod camera_card;
mod clipboard;
mod drag;
mod row;

use std::collections::BTreeMap;

use egui::{vec2, Align, CornerRadius, Id, Layout, Rect, RichText, ScrollArea, Stroke, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{collapsible_group, hline};
use mv_core::defs::LayerDef;
use mv_core::id::TilesetDefId;
use mv_core::layer::LayerData;
use mv_core::parallax::{assign_fresh_ids, ParallaxItem};
use mv_feature_layers::{
    AddParallaxItemCommand, InsertParallaxItemsCommand, RemoveParallaxItemCommand,
    UpdateParallaxItemCommand,
};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;

use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};

use self::clipboard::{copy_items, has_clipboard_items, read_paste_items};
use self::drag::{build_reorder_command, compute_drop_target, ParallaxDropTarget};
use self::row::{render_item_row, toolbar_icon_btn, RowAction};

/// Renders the Parallax item component list inside the editor dock.
/// Selecting an item shows its 2-column grouped properties in the Inspector panel.
pub fn render_parallax_panel(ui: &mut Ui, cx: &mut EditorCtx, layer_def: &LayerDef) {
    let t = Tokens::get(ui.ctx());
    let Some(level_id) = cx.active_level() else {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.label(RichText::new("Open a level to edit parallax items.").color(t.muted));
        });
        return;
    };

    let items: Vec<ParallaxItem> = cx
        .project()
        .level(level_id)
        .and_then(|l| l.layer(layer_def.id))
        .and_then(|inst| match &inst.data {
            LayerData::Parallax(v) => Some(v.clone()),
            _ => None,
        })
        .unwrap_or_default();

    let first_tileset: Option<TilesetDefId> = cx
        .project()
        .defs
        .tilesets
        .iter()
        .find(|ts| ts.is_collection())
        .or_else(|| cx.project().defs.tilesets.first())
        .map(|ts| ts.id);
    let first_tag: String = cx
        .project()
        .defs
        .layers
        .iter()
        .flat_map(|l| l.tags.iter().cloned())
        .next()
        .unwrap_or_default();

    let selected_ids: Vec<u64> = match cx.selection() {
        Selection::ParallaxItems { layer_id, item_ids } if *layer_id == layer_def.id => {
            item_ids.clone()
        }
        _ => Vec::new(),
    };

    let can_paste = has_clipboard_items(ui.ctx());
    let mut add_cmd: Option<AddParallaxItemCommand> = None;
    let mut insert_cmd: Option<InsertParallaxItemsCommand> = None;
    let mut update_cmd: Option<UpdateParallaxItemCommand> = None;
    let mut remove_cmds: Vec<RemoveParallaxItemCommand> = Vec::new();
    let mut new_selection: Option<Vec<u64>> = None;

    let next_id = items.iter().map(|i| i.id).max().unwrap_or(0) + 1;

    // Toolbar
    ui.horizontal(|ui| {
        ui.label(Icon::Image.rich(ui.ctx(), 14.0, t.accent_ink));
        ui.label(
            RichText::new(format!("PARALLAX ({})", items.len()))
                .size(11.5)
                .strong()
                .color(t.ink_strong),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if toolbar_icon_btn(ui, &t, Icon::Add, true, "Add parallax item").clicked() {
                let item = if let Some(ts_id) = first_tileset {
                    ParallaxItem::new_image(next_id, format!("Layer {next_id}"), ts_id, 0)
                } else {
                    ParallaxItem::new_layer_tag(
                        next_id,
                        format!("Tag Layer {next_id}"),
                        first_tag.clone(),
                    )
                };
                add_cmd = Some(AddParallaxItemCommand::new(level_id, layer_def.id, item));
                new_selection = Some(vec![next_id]);
            }
            if toolbar_icon_btn(
                ui,
                &t,
                Icon::Paste,
                can_paste,
                "Paste parallax item(s) from clipboard",
            )
            .clicked()
            {
                if let Some(pasted) = read_paste_items(ui.ctx(), next_id) {
                    let at = last_selected_insert_index(&items, &selected_ids);
                    new_selection = Some(pasted.iter().map(|i| i.id).collect());
                    insert_cmd = Some(InsertParallaxItemsCommand::new(
                        level_id,
                        layer_def.id,
                        at,
                        pasted,
                    ));
                }
            }
            if toolbar_icon_btn(
                ui,
                &t,
                Icon::Copy,
                !items.is_empty(),
                "Copy all parallax items (for pasting into another level)",
            )
            .clicked()
            {
                copy_items(ui.ctx(), &items);
            }
        });
    });
    hline(ui);
    camera_card::render_mini_camera_card(ui, &t, cx, level_id);
    ui.add_space(4.0);
    ui.label(
        RichText::new("Select an item to edit in Inspector · Drag handle to reorder")
            .size(9.5)
            .color(t.faint),
    );
    ui.add_space(4.0);

    // Drag state stored per-layer in egui temp data.
    let drag_state_id = Id::new(("parallax_drag_item", layer_def.id));
    let mut dragging_id: Option<u64> = ui.data(|d| d.get_temp(drag_state_id));
    let ctx_menu_id = Id::new(("parallax_ctx_menu", layer_def.id));
    let mut ctx_menu: Option<(u64, egui::Pos2)> = ui.data(|d| d.get_temp(ctx_menu_id));

    let mut item_rects: Vec<(u64, Rect)> = Vec::new();
    let mut group_rects: Vec<(Option<String>, Rect)> = Vec::new();
    let mut started_drag: Option<u64> = None;

    // Preserve first-seen group order; ungrouped items go under `None` at the end.
    let mut grouped: BTreeMap<Option<String>, Vec<&ParallaxItem>> = BTreeMap::new();
    for item in &items {
        grouped.entry(item.group.clone()).or_default().push(item);
    }

    ScrollArea::vertical()
        .id_salt(("parallax_list_scroll", layer_def.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let content_w = ui.available_width().max(60.0);
            ui.set_width(content_w);
            if items.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new("No parallax items yet.").color(t.muted));
                });
                return;
            }

            let ctrl_down = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);

            for (group_key, members) in &grouped {
                let title = group_key
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_uppercase)
                    .unwrap_or_else(|| "UNGROUPED".to_string());
                let grp_id = Id::new((
                    "parallax_group_collapse",
                    layer_def.id,
                    group_key.as_deref().unwrap_or("__ungrouped__"),
                ));
                let header_top = ui.cursor().min;
                collapsible_group(
                    ui,
                    &t,
                    grp_id,
                    &title,
                    members.len(),
                    Some(t.accent),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for item in members {
                            let is_selected = selected_ids.contains(&item.id);
                            let is_dragging = dragging_id == Some(item.id);
                            let (rect, row_action) =
                                render_item_row(ui, &t, item, is_selected, is_dragging);
                            item_rects.push((item.id, rect));
                            match row_action {
                                RowAction::Select => {
                                    if ctrl_down {
                                        let mut next = selected_ids.clone();
                                        if let Some(pos) =
                                            next.iter().position(|&id| id == item.id)
                                        {
                                            next.remove(pos);
                                        } else {
                                            next.push(item.id);
                                        }
                                        new_selection = Some(next);
                                    } else {
                                        new_selection = Some(vec![item.id]);
                                    }
                                }
                                RowAction::ToggleVisible => {
                                    let mut updated = (*item).clone();
                                    updated.visible = !updated.visible;
                                    update_cmd = Some(UpdateParallaxItemCommand::new(
                                        level_id,
                                        layer_def.id,
                                        updated,
                                    ));
                                }
                                RowAction::StartDrag => {
                                    started_drag = Some(item.id);
                                }
                                RowAction::ContextMenu(pos) => {
                                    if !selected_ids.contains(&item.id) {
                                        new_selection = Some(vec![item.id]);
                                    }
                                    ctx_menu = Some((item.id, pos));
                                }
                                RowAction::None => {}
                            }
                        }
                    },
                );
                // Header drop zone for moving items across groups.
                let header_rect =
                    Rect::from_min_size(header_top, vec2(content_w, 26.0));
                group_rects.push((group_key.clone(), header_rect));
                ui.add_space(4.0);
            }
        });

    if let Some(id) = started_drag {
        dragging_id = Some(id);
    }

    // Visual drop indicator & commit on pointer release.
    let mut reorder_cmd = None;
    if let Some(drag_id) = dragging_id {
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let target = pointer.and_then(|p| compute_drop_target(p, drag_id, &item_rects, &group_rects));
        if let Some(ref tgt) = target {
            let p = ui.painter();
            match tgt {
                ParallaxDropTarget::BeforeItem(tid) => {
                    if let Some((_, r)) = item_rects.iter().find(|(id, _)| id == tid) {
                        p.line_segment(
                            [r.left_top(), r.right_top()],
                            Stroke::new(2.0, t.accent),
                        );
                    }
                }
                ParallaxDropTarget::AfterItem(tid) => {
                    if let Some((_, r)) = item_rects.iter().find(|(id, _)| id == tid) {
                        p.line_segment(
                            [r.left_bottom(), r.right_bottom()],
                            Stroke::new(2.0, t.accent),
                        );
                    }
                }
                ParallaxDropTarget::IntoGroup(grp) => {
                    if let Some((_, r)) = group_rects.iter().find(|(g, _)| g == grp) {
                        p.rect_stroke(
                            *r,
                            CornerRadius::ZERO,
                            Stroke::new(2.0, t.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(tgt) = target {
                reorder_cmd =
                    build_reorder_command(level_id, layer_def.id, &items, drag_id, tgt);
            }
            dragging_id = None;
        }
    }
    ui.data_mut(|d| d.insert_temp(drag_state_id, dragging_id));

    // Context menu
    if let Some((menu_item_id, pos)) = ctx_menu {
        let menu_items = [
            MenuItem::action("duplicate", "Duplicate", Icon::Duplicate),
            MenuItem::action("copy", "Copy", Icon::Copy),
            MenuItem::action("paste", "Paste", Icon::Paste),
            MenuItem::destructive("delete", "Delete", Icon::Delete),
        ];
        let theme = ContextMenuTheme::default();
        let menu_w = theme.compute_menu_width(ui.ctx(), &menu_items);
        let mut closed = false;
        let area_resp = egui::Area::new(Id::new(("parallax_item_ctx", menu_item_id)))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                theme.frame(&t).show(ui, |ui| {
                    if let Some(act) =
                        show_context_menu_contents(ui, &theme, &t, menu_w, &menu_items)
                    {
                        match act {
                            "duplicate" => {
                                let target_items: Vec<ParallaxItem> = items
                                    .iter()
                                    .filter(|i| {
                                        if selected_ids.contains(&menu_item_id) {
                                            selected_ids.contains(&i.id)
                                        } else {
                                            i.id == menu_item_id
                                        }
                                    })
                                    .cloned()
                                    .collect();
                                let clones = assign_fresh_ids(&target_items, next_id);
                                new_selection = Some(clones.iter().map(|i| i.id).collect());
                                let at = items
                                    .iter()
                                    .position(|i| i.id == menu_item_id)
                                    .map(|idx| idx + 1);
                                insert_cmd = Some(InsertParallaxItemsCommand::new(
                                    level_id,
                                    layer_def.id,
                                    at,
                                    clones,
                                ));
                            }
                            "copy" => {
                                let target_items: Vec<ParallaxItem> = items
                                    .iter()
                                    .filter(|i| {
                                        if selected_ids.contains(&menu_item_id) {
                                            selected_ids.contains(&i.id)
                                        } else {
                                            i.id == menu_item_id
                                        }
                                    })
                                    .cloned()
                                    .collect();
                                copy_items(ui.ctx(), &target_items);
                            }
                            "paste" => {
                                if let Some(pasted) = read_paste_items(ui.ctx(), next_id) {
                                    let at = items
                                        .iter()
                                        .position(|i| i.id == menu_item_id)
                                        .map(|idx| idx + 1);
                                    new_selection = Some(pasted.iter().map(|i| i.id).collect());
                                    insert_cmd = Some(InsertParallaxItemsCommand::new(
                                        level_id,
                                        layer_def.id,
                                        at,
                                        pasted,
                                    ));
                                }
                            }
                            "delete" => {
                                let to_del: Vec<u64> = if selected_ids.contains(&menu_item_id) {
                                    selected_ids.clone()
                                } else {
                                    vec![menu_item_id]
                                };
                                for id in to_del {
                                    remove_cmds.push(RemoveParallaxItemCommand::new(
                                        level_id,
                                        layer_def.id,
                                        id,
                                    ));
                                }
                                new_selection = Some(Vec::new());
                            }
                            _ => {}
                        }
                        closed = true;
                    }
                });
            });
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            if ui.input(|i| i.pointer.any_pressed()) && !area_resp.response.rect.contains(p) {
                closed = true;
            }
        }
        ctx_menu = if closed { None } else { Some((menu_item_id, pos)) };
    }
    ui.data_mut(|d| d.insert_temp(ctx_menu_id, ctx_menu));

    if let Some(cmd) = add_cmd {
        cx.exec(cmd);
    }
    if let Some(cmd) = insert_cmd {
        cx.exec(cmd);
    }
    if let Some(cmd) = update_cmd {
        cx.exec(cmd);
    }
    if let Some(cmd) = reorder_cmd {
        cx.exec(cmd);
    }
    for cmd in remove_cmds {
        cx.exec(cmd);
    }
    if let Some(ids) = new_selection {
        let sel = if ids.is_empty() {
            Selection::None
        } else {
            Selection::ParallaxItems {
                layer_id: layer_def.id,
                item_ids: ids,
            }
        };
        cx.emit(EditorEvent::SelectionChanged(sel));
    }
}

fn last_selected_insert_index(items: &[ParallaxItem], selected_ids: &[u64]) -> Option<usize> {
    items
        .iter()
        .rposition(|it| selected_ids.contains(&it.id))
        .map(|i| i + 1)
}
