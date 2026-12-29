//! Custom Data right panel for the Tileset workspace.
//!
//! Uses the shared resizable [`SidePanelShell`] with optional header and footer,
//! [`DragListState`] + [`paint_placeholder`] for variable-height card reordering,
//! and [`super::custom_data_item`] for Tileset-specific Value / Array editing.

use egui::{vec2, CornerRadius, Pos2, RichText, ScrollArea, Sense, Ui};
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_core::fields::FieldType;
use mv_core::id::EnumDefId;
use mv_core::project::Project;
use mv_core::Command;
use mv_feature_tileset::SetTileCustomDataCommand;
use mv_ui_api::AssetService;

use super::custom_data_item::{
    icon_for_type, join_array_values, render_custom_data_card, split_array_values,
    type_contains_multilines, TileCustomDataEntry,
};
use super::entry_menu::entries_context_menu;
use super::state::{TileTextEditorTarget, TilesetViewState};
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};
use crate::shared::ui::split_panel::{PanelSide, SidePanelShell};
use crate::shared::ui::text_editor_dialog::MULTILINE_FIELD_INFO;

fn type_tag(ft: &FieldType) -> String {
    match ft {
        FieldType::Int => "int".to_string(),
        FieldType::Float => "float".to_string(),
        FieldType::Bool => "bool".to_string(),
        FieldType::String => "str".to_string(),
        FieldType::Multilines => "txt".to_string(),
        FieldType::Color => "color".to_string(),
        FieldType::Enum(id) => format!("enum:{}", id.0),
        FieldType::Point => "point".to_string(),
        FieldType::EntityRef => "entity".to_string(),
        FieldType::FilePath => "file".to_string(),
        FieldType::Tile => "tile".to_string(),
        FieldType::Array(inner) => format!("arr:{}", type_tag(inner)),
    }
}

fn parse_type_tag(tag: &str) -> FieldType {
    if let Some(rest) = tag.strip_prefix("arr:") {
        return FieldType::Array(Box::new(parse_type_tag(rest)));
    }
    if let Some(rest) = tag.strip_prefix("enum:") {
        let id = rest.parse::<u64>().unwrap_or(0);
        return FieldType::Enum(EnumDefId(id));
    }
    match tag {
        "int" => FieldType::Int,
        "float" => FieldType::Float,
        "bool" => FieldType::Bool,
        "txt" => FieldType::Multilines,
        "color" => FieldType::Color,
        "point" => FieldType::Point,
        "entity" => FieldType::EntityRef,
        "file" => FieldType::FilePath,
        "tile" => FieldType::Tile,
        _ => FieldType::String,
    }
}

/// Escapes characters that would otherwise break the line/tab custom-data format.
pub(super) fn escape_multiline_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

/// Reverses [`escape_multiline_value`] for multi-line typed custom data.
pub(super) fn unescape_multiline_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub(super) fn parse_entries(raw: Option<&String>) -> Vec<TileCustomDataEntry> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        if parts.len() == 3 {
            let field_type = parse_type_tag(parts[0]);
            let value = if type_contains_multilines(&field_type) {
                unescape_multiline_value(parts[2])
            } else {
                parts[2].to_string()
            };
            out.push(TileCustomDataEntry {
                key: parts[1].to_string(),
                field_type,
                value,
            });
        } else if !line.trim().is_empty() {
            out.push(TileCustomDataEntry {
                key: format!("prop_{}", out.len() + 1),
                field_type: FieldType::String,
                value: line.to_string(),
            });
        }
    }
    out
}

pub(super) fn serialize_entries(entries: &[TileCustomDataEntry]) -> Option<String> {
    if entries.is_empty() {
        None
    } else {
        let lines: Vec<String> = entries
            .iter()
            .map(|e| {
                let clean_key = e.key.replace(['\t', '\n', '\r'], " ");
                let clean_val = if type_contains_multilines(&e.field_type) {
                    escape_multiline_value(&e.value)
                } else {
                    e.value.replace(['\t', '\n', '\r'], " ")
                };
                format!("{}\t{}\t{}", type_tag(&e.field_type), clean_key, clean_val)
            })
            .collect();
        Some(lines.join("\n"))
    }
}

/// Mutates one custom-data entry (or one array element) to `text`.
pub(super) fn update_entry_text(
    entries: &mut [TileCustomDataEntry],
    entry_idx: usize,
    elem_idx: Option<usize>,
    text: String,
) -> bool {
    let Some(entry) = entries.get_mut(entry_idx) else {
        return false;
    };
    if let Some(e_idx) = elem_idx {
        let mut elems = split_array_values(&entry.value);
        if let Some(slot) = elems.get_mut(e_idx) {
            *slot = text;
        } else if e_idx == elems.len() {
            elems.push(text);
        } else {
            return false;
        }
        entry.value = join_array_values(&elems);
    } else {
        entry.value = text;
    }
    true
}

/// Reads the current text for a custom-data entry or array element.
pub(super) fn entry_text_at(
    entries: &[TileCustomDataEntry],
    entry_idx: usize,
    elem_idx: Option<usize>,
) -> Option<String> {
    let entry = entries.get(entry_idx)?;
    match elem_idx {
        Some(e_idx) => Some(
            split_array_values(&entry.value)
                .get(e_idx)
                .cloned()
                .unwrap_or_default(),
        ),
        None => Some(entry.value.clone()),
    }
}

/// Opens the shared multi-line text editor targeting a typed custom-data value.
pub(super) fn open_tileset_text_editor(
    state: &mut TilesetViewState,
    target: TileTextEditorTarget,
    title: String,
    current_text: String,
) {
    state.text_editor_dialog.delete_tooltip = "Clear this value".to_string();
    state
        .text_editor_dialog
        .open(title, MULTILINE_FIELD_INFO, Some(current_text.as_str()));
    state.text_editor_target = Some(target);
}

/// Renders the scrollable list of custom data / custom property cards with drag-and-drop.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_entries_scroll(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    scroll_salt: impl std::hash::Hash + std::fmt::Debug,
    entries: &mut Vec<TileCustomDataEntry>,
    dirty: &mut bool,
    drag: &mut crate::shared::ui::drag_list::DragListState,
    tile_pick_req: &mut Option<(usize, Option<usize>)>,
    text_edit_req: &mut Option<(usize, Option<usize>)>,
) {
    let drag_theme = DragTheme::from_accent(t.accent);
    let mut slot_rects = Vec::with_capacity(entries.len());
    let mut pending_delete: Option<usize> = None;

    // Thin floating scrollbar: no reserved width, so left and right margins match.
    let mut scroll_style = egui::style::ScrollStyle::thin();
    scroll_style.floating_allocated_width = 0.0;
    ui.spacing_mut().scroll = scroll_style;

    let scroll_output = ScrollArea::vertical()
        .id_salt(scroll_salt)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(1.0);
            ui.set_min_width(avail_w);
            ui.set_max_width(avail_w);
            ui.spacing_mut().item_spacing.y = 6.0;
            let display_slots = drag.layout(entries.len());

            for slot in display_slots {
                match slot {
                    DragSlot::Placeholder => {
                        let ph_h = drag
                            .row_size()
                            .map_or(mv_canvas::theme::FORM_CONTROL_H * 2.0, |s| s.y);
                        let (ph_rect, _) =
                            ui.allocate_exact_size(vec2(avail_w, ph_h), Sense::hover());
                        paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                        if let Some(drag_idx) = drag.dragging_index() {
                            if let Some(dragged) = entries.get(drag_idx) {
                                let ghost_fg = t.ink_strong.gamma_multiply(0.45);
                                let icon = icon_for_type(&dragged.field_type);
                                ui.painter().text(
                                    Pos2::new(ph_rect.min.x + 12.0, ph_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}  {}", icon.glyph(), dragged.key),
                                    egui::FontId::proportional(13.0),
                                    ghost_fg,
                                );
                            }
                        }
                        slot_rects.push(ph_rect);
                    }
                    DragSlot::Item(idx) => {
                        let outcome =
                            render_custom_data_card(ui, t, project, idx, &mut entries[idx]);
                        if outcome.changed {
                            *dirty = true;
                        }
                        if outcome.delete_requested {
                            pending_delete = Some(idx);
                        }
                        if let Some(elem_opt) = outcome.open_text_editor {
                            *text_edit_req = Some((idx, elem_opt));
                        }
                        if let Some(elem_opt) = outcome.pick_tile {
                            *tile_pick_req = Some((idx, elem_opt));
                        }
                        if let Some(elem_opt) = outcome.browse_file {
                            let root = assets.project_dir();
                            if let Some(picked) = crate::shared::file_dialog::pick_file_relative_to(
                                root.as_deref(),
                                &[],
                            ) {
                                let entry = &mut entries[idx];
                                let updated = match elem_opt {
                                    None => {
                                        entry.value = picked;
                                        true
                                    }
                                    Some(e_idx) => {
                                        let mut elems = split_array_values(&entry.value);
                                        if let Some(slot) = elems.get_mut(e_idx) {
                                            *slot = picked;
                                            entry.value = join_array_values(&elems);
                                            true
                                        } else {
                                            false
                                        }
                                    }
                                };
                                if updated {
                                    *dirty = true;
                                }
                            }
                        }
                        if outcome
                            .drag_handle_resp
                            .drag_started_by(egui::PointerButton::Primary)
                        {
                            drag.begin(ui.ctx(), idx, outcome.card_rect);
                        }
                        slot_rects.push(outcome.card_rect);
                    }
                }
            }

            drag.update(ui, &slot_rects, &drag_theme);
            if let DragOutcome::Dropped { from, to } = drag.finish(ui) {
                if reorder_item(entries, from, to) {
                    *dirty = true;
                }
            }
        });

    entries_context_menu(ui, t, scroll_output.inner_rect, &slot_rects, entries, dirty);

    if let Some(del_idx) = pending_delete {
        if del_idx < entries.len() {
            entries.remove(del_idx);
            *dirty = true;
        }
    }
}

/// Renders the `Value` / `Array` footer controls for custom data or collision properties.
pub(super) fn render_entries_footer(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    entries: &mut Vec<TileCustomDataEntry>,
    dirty: &mut bool,
) -> Option<(usize, Option<usize>)> {
    let avail_w = ui.available_width().max(1.0);
    let footer_h = mv_canvas::theme::FORM_CONTROL_H;
    let open_req = None;

    ui.horizontal(|ui| {
        ui.set_min_width(avail_w);
        ui.set_max_width(avail_w);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.allocate_ui(vec2(avail_w, footer_h), |ui| {
            if let Some(ft) =
                crate::features::entities::field_type_grid::render_add_field_buttons_for_enums(
                    ui,
                    &project.defs.enums,
                    t,
                    avail_w,
                    "ts_cd_grid",
                    false,
                    false,
                )
            {
                let is_multiline_array = matches!(
                    &ft,
                    FieldType::Array(inner) if matches!(inner.as_ref(), FieldType::Multilines)
                );
                let key = if matches!(ft, FieldType::Array(_)) {
                    format!("arr_{}", entries.len() + 1)
                } else {
                    format!("prop_{}", entries.len() + 1)
                };
                let mut entry = TileCustomDataEntry::new(key, ft);
                if is_multiline_array {
                    entry.value = join_array_values(&[String::new()]);
                }
                entries.push(entry);
                *dirty = true;
            }
        });
    });
    open_req
}

/// Computes tile grid columns for `tileset` given an optional texture width in pixels.
fn tileset_cols(tileset: &TilesetDef, tex_width: Option<f32>) -> u32 {
    let Some(w) = tex_width else {
        return 1;
    };
    let tw = tileset.tile_size.x.max(1);
    let eff_w = (w as u32).saturating_sub(tileset.padding * 2);
    ((eff_w + tileset.spacing) / (tw + tileset.spacing)).max(1)
}

/// Handles the shared `TilePicker` modal for `Tile` / `Array(Tile)` entries.
/// Used by both Custom Data and Collision Custom Data panels.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_entries_tile_picker(
    ctx: &egui::Context,
    dialog_salt: &str,
    tileset_id: mv_core::id::TilesetDefId,
    project: &Project,
    project_root: Option<&std::path::Path>,
    assets: &dyn AssetService,
    tile_pick_req: Option<(usize, Option<usize>)>,
    entries: &mut [TileCustomDataEntry],
    dirty: &mut bool,
) {
    use crate::shared::ui::tile_picker::{TilePicker, TilePickerEvent, TilesetData};

    let picker_id = egui::Id::new(("shared_tile_picker", dialog_salt));
    let mut picker = ctx.data_mut(|d| d.get_temp::<TilePicker>(picker_id).unwrap_or_default());
    picker.set_project_root(project_root);

    let Some(tileset_def) = project.defs.tileset(tileset_id) else {
        ctx.data_mut(|d| d.insert_temp(picker_id, picker));
        return;
    };
    let tex_width = assets
        .load_texture(ctx, &tileset_def.path)
        .ok()
        .map(|tex| tex.size_vec2().x);
    let cols = tileset_cols(tileset_def, tex_width);

    if let Some((entry_idx, elem_opt)) = tile_pick_req {
        let target_key = match elem_opt {
            Some(e_idx) => format!("{entry_idx}:{e_idx}"),
            None => format!("{entry_idx}"),
        };
        let existing_tile_id = entries.get(entry_idx).and_then(|entry| match elem_opt {
            Some(e_idx) => split_array_values(&entry.value)
                .get(e_idx)
                .and_then(|s| s.trim().parse::<u32>().ok()),
            None => entry.value.trim().parse::<u32>().ok(),
        });
        picker.open_tile_id(Some(target_key), Some(tileset_id), existing_tile_id, cols);
    }

    if picker.is_open {
        let ts_data = TilesetData::from(tileset_def);
        let current_sel = picker.selected_tile_rect;
        match picker.show(ctx, &ts_data, current_sel) {
            TilePickerEvent::Selected(tile_rect) => {
                if let Some(target_key) = picker.target_val_id.clone() {
                    let tile_id = tile_rect.row * cols + tile_rect.col;
                    let mut parts = target_key.split(':');
                    if let Some(Ok(entry_idx)) = parts.next().map(str::parse::<usize>) {
                        if let Some(entry) = entries.get_mut(entry_idx) {
                            let new_val = tile_id.to_string();
                            if let Some(Ok(e_idx)) = parts.next().map(str::parse::<usize>) {
                                let mut elems = split_array_values(&entry.value);
                                if let Some(el) = elems.get_mut(e_idx) {
                                    *el = new_val;
                                    entry.value = join_array_values(&elems);
                                    *dirty = true;
                                }
                            } else {
                                entry.value = new_val;
                                *dirty = true;
                            }
                        }
                    }
                }
                picker.close();
            }
            TilePickerEvent::Closed => {
                picker.close();
            }
            TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
        }
    }

    ctx.data_mut(|d| d.insert_temp(picker_id, picker));
}

/// Renders the Custom Data body + footer directly inside a shared workspace dock slot.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_custom_data_dock_body(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    project_root: Option<&std::path::Path>,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let selected_tile = state.selected_tile;
    let raw = selected_tile.and_then(|tid| tileset.custom_data.get(&tid));
    let mut entries = parse_entries(raw);
    let mut dirty = false;
    let mut drag = std::mem::take(&mut state.custom_data_drag);
    let mut pick_req: Option<(usize, Option<usize>)> = None;
    let mut text_edit_req: Option<(usize, Option<usize>)> = None;

    egui::Panel::bottom("tileset_custom_data_dock_footer")
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .inner_margin(egui::Margin::symmetric(10, 8)),
        )
        .show(ui, |ui| {
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.max_rect().top(),
                egui::Stroke::new(1.0, t.line),
            );
            ui.add_enabled_ui(selected_tile.is_some(), |ui| {
                render_entries_footer(ui, t, project, &mut entries, &mut dirty);
            });
        });

    egui::Frame::new()
        .fill(t.panel)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let Some(tile_id) = selected_tile else {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Select a tile in the atlas to edit custom data.")
                            .size(12.0)
                            .color(t.muted),
                    );
                });
                return;
            };
            if entries.is_empty() {
                ui.add_space(16.0);
                ui.label(
                    RichText::new("No custom data yet. Use Value or Array below.")
                        .size(11.5)
                        .color(t.muted),
                );
            }
            render_entries_scroll(
                ui,
                t,
                project,
                assets,
                ("tileset_custom_data_scroll", tile_id),
                &mut entries,
                &mut dirty,
                &mut drag,
                &mut pick_req,
                &mut text_edit_req,
            );
        });

    state.custom_data_drag = drag;
    handle_entries_tile_picker(
        ui.ctx(),
        "ts_cd_tile_picker_dialog",
        tileset.id,
        project,
        project_root,
        assets,
        pick_req,
        &mut entries,
        &mut dirty,
    );
    if let (Some(tile_id), Some((entry_idx, elem_idx))) = (selected_tile, text_edit_req) {
        if let (Some(entry), Some(current)) = (
            entries.get(entry_idx),
            entry_text_at(&entries, entry_idx, elem_idx),
        ) {
            let mut title = format!("TILE #{} CUSTOM DATA · {}", tile_id, entry.key);
            if let Some(e) = elem_idx {
                title.push_str(&format!(" [{e}]"));
            }
            open_tileset_text_editor(
                state,
                TileTextEditorTarget::Tile {
                    tileset_id: tileset.id,
                    tile_id,
                    entry_idx,
                    elem_idx,
                },
                title,
                current,
            );
        }
    }
    if dirty {
        if let Some(tile_id) = selected_tile {
            commands.push(Box::new(SetTileCustomDataCommand::new(
                tileset.id,
                tile_id,
                serialize_entries(&entries),
            )));
        }
    }
}

/// Renders the resizable Custom Data right panel using [`SidePanelShell`].
#[allow(clippy::too_many_arguments)]
pub fn render_custom_data_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    project_root: Option<&std::path::Path>,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let selected_tile = state.selected_tile;
    let raw = selected_tile.and_then(|tid| tileset.custom_data.get(&tid));
    let cell = std::cell::RefCell::new((parse_entries(raw), false));
    let drag_cell = std::cell::RefCell::new(std::mem::take(&mut state.custom_data_drag));
    let tile_pick_req: std::cell::RefCell<Option<(usize, Option<usize>)>> =
        std::cell::RefCell::new(None);
    let text_edit_req: std::cell::RefCell<Option<(usize, Option<usize>)>> =
        std::cell::RefCell::new(None);
    let footer_open_req: std::cell::RefCell<Option<(usize, Option<usize>)>> =
        std::cell::RefCell::new(None);

    SidePanelShell::new("tileset_custom_data_panel", PanelSide::Right)
        .dockable("tileset_custom_data_side_panel", "Custom Data")
        .default_width(300.0)
        .min_width(220.0)
        .max_width(520.0)
        .use_header(true)
        .use_footer(true)
        .show(
            ui,
            t.panel,
            t.line,
            |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge = match selected_tile {
                            Some(tid) => format!("#{}", tid),
                            None => "No tile".to_string(),
                        };
                        ui.label(RichText::new(badge).size(11.0).color(t.muted));
                    });
                });
            },
            |ui| {
                let Some(tile_id) = selected_tile else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Select a tile in the atlas to edit custom data.")
                                .size(12.0)
                                .color(t.muted),
                        );
                    });
                    return;
                };

                let mut borrow = cell.borrow_mut();
                let (entries, dirty) = &mut *borrow;
                if entries.is_empty() {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("No custom data yet. Use Value or Array below.")
                            .size(11.5)
                            .color(t.muted),
                    );
                }

                let mut drag = drag_cell.borrow_mut();
                let mut pick_req = tile_pick_req.borrow_mut();
                let mut edit_req = text_edit_req.borrow_mut();
                render_entries_scroll(
                    ui,
                    t,
                    project,
                    assets,
                    ("tileset_custom_data_scroll", tile_id),
                    entries,
                    dirty,
                    &mut drag,
                    &mut pick_req,
                    &mut edit_req,
                );
            },
            |ui| {
                ui.add_enabled_ui(selected_tile.is_some(), |ui| {
                    let mut borrow = cell.borrow_mut();
                    let (entries, dirty) = &mut *borrow;
                    let open = render_entries_footer(ui, t, project, entries, dirty);
                    if open.is_some() {
                        *footer_open_req.borrow_mut() = open;
                    }
                });
            },
        );

    state.custom_data_drag = drag_cell.into_inner();
    let (mut entries, mut dirty) = cell.into_inner();

    handle_entries_tile_picker(
        ui.ctx(),
        "ts_cd_tile_picker_dialog",
        tileset.id,
        project,
        project_root,
        assets,
        tile_pick_req.into_inner(),
        &mut entries,
        &mut dirty,
    );

    let _ = CornerRadius::ZERO;

    if let (Some(tile_id), Some((entry_idx, elem_idx))) = (
        selected_tile,
        text_edit_req
            .into_inner()
            .or_else(|| footer_open_req.into_inner()),
    ) {
        if let (Some(entry), Some(current)) = (
            entries.get(entry_idx),
            entry_text_at(&entries, entry_idx, elem_idx),
        ) {
            let mut title = format!("TILE #{} CUSTOM DATA · {}", tile_id, entry.key);
            if let Some(e) = elem_idx {
                title.push_str(&format!(" [{e}]"));
            }
            open_tileset_text_editor(
                state,
                TileTextEditorTarget::Tile {
                    tileset_id: tileset.id,
                    tile_id,
                    entry_idx,
                    elem_idx,
                },
                title,
                current,
            );
        }
    }

    if dirty {
        if let Some(tile_id) = selected_tile {
            commands.push(Box::new(SetTileCustomDataCommand::new(
                tileset.id,
                tile_id,
                serialize_entries(&entries),
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_escape_round_trips_special_characters() {
        for raw in [
            "plain",
            "line one\nline two",
            "trailing newline\n",
            "\r\nwindows\r\n",
            "tabs\there\t",
            "back\\slash and \\n literal",
            "\\\\\n\r\t",
            "",
        ] {
            let escaped = escape_multiline_value(raw);
            assert_eq!(
                unescape_multiline_value(&escaped),
                raw,
                "round-trip failed for {raw:?}"
            );
            assert!(
                !escaped.contains(['\n', '\r', '\t']),
                "escaped value must stay on one line: {escaped:?}"
            );
        }
    }

    #[test]
    fn serialize_and_parse_round_trip_scalar_and_array_multilines() {
        let entries = vec![
            TileCustomDataEntry {
                key: "notes".into(),
                field_type: FieldType::Multilines,
                value: "first\nsecond\twith tab\\".into(),
            },
            TileCustomDataEntry {
                key: "lines".into(),
                field_type: FieldType::Array(Box::new(FieldType::Multilines)),
                value: join_array_values(&["a\nb".into(), "c\\d\re".into(), "line\n".into()]),
            },
        ];

        let serialized = serialize_entries(&entries).expect("entries serialize");
        let parsed = parse_entries(Some(&serialized));
        assert_eq!(parsed, entries);
    }

    #[test]
    fn update_entry_text_edits_scalar_and_array_elements() {
        let mut entries = vec![
            TileCustomDataEntry::new("notes".into(), FieldType::Multilines),
            TileCustomDataEntry::new(
                "lines".into(),
                FieldType::Array(Box::new(FieldType::Multilines)),
            ),
        ];
        entries[1].value = join_array_values(&["one".into(), "two".into()]);

        assert!(update_entry_text(
            &mut entries,
            0,
            None,
            "scalar\ntext".into()
        ));
        assert_eq!(
            entry_text_at(&entries, 0, None).as_deref(),
            Some("scalar\ntext")
        );

        assert!(update_entry_text(
            &mut entries,
            1,
            Some(1),
            "replaced".into()
        ));
        assert_eq!(entry_text_at(&entries, 1, Some(0)).as_deref(), Some("one"));
        assert_eq!(
            entry_text_at(&entries, 1, Some(1)).as_deref(),
            Some("replaced")
        );

        assert!(update_entry_text(
            &mut entries,
            1,
            Some(2),
            "appended".into()
        ));
        assert_eq!(
            split_array_values(&entries[1].value),
            vec![
                "one".to_string(),
                "replaced".to_string(),
                "appended".to_string()
            ]
        );

        assert!(!update_entry_text(&mut entries, 9, None, "missing".into()));
        assert!(!update_entry_text(&mut entries, 1, Some(7), "gap".into()));
        assert_eq!(entry_text_at(&entries, 9, None), None);
    }
}
