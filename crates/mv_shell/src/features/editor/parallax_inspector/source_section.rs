//! `SOURCE` Inspector section for a [`ParallaxItem`] with high-contrast type buttons,
//! an Image Collection thumbnail picker, and a full-width Level Layer / Tag selector.

use egui::{
    vec2, Button, Color32, ComboBox, CornerRadius, DragValue, Id, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui,
};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::collapsible_group;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::{LayerDef, TilesetDef};
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::LayerKind;
use mv_core::parallax::{ParallaxItem, ParallaxSource, RepeatMode};
use mv_core::project::Project;
use mv_ui_api::assets::AssetService;

use super::super::inspector_panel::{table_row, two_col_or_stack, ROW_GAP, ROW_H};
use super::image_picker_modal::{show_image_collection_picker, ImagePickerEvent};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_source_group(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    level_id: LevelId,
    layer_def_id: LayerDefId,
    draft: &mut ParallaxItem,
    changed: &mut bool,
) {
    let collections: Vec<&TilesetDef> = project
        .defs
        .tilesets
        .iter()
        .filter(|ts| ts.is_collection())
        .collect();
    let image_sources: Vec<&TilesetDef> = if !collections.is_empty() {
        collections
    } else {
        project.defs.tilesets.iter().collect()
    };

    // Non-parallax layers present in the current level (respecting level layer order).
    let level_layers: Vec<&LayerDef> = project
        .level(level_id)
        .map(|lvl| {
            lvl.ordered_layer_def_ids(&project.defs.layers)
                .into_iter()
                .filter_map(|id| project.defs.layer(id))
                .filter(|d| d.kind != LayerKind::Parallax)
                .collect()
        })
        .unwrap_or_default();

    let mut layer_tags: Vec<String> = project
        .defs
        .layers
        .iter()
        .filter(|d| d.kind != LayerKind::Parallax)
        .flat_map(|l| l.tags.iter().cloned())
        .collect();
    layer_tags.sort_by_key(|a| a.to_lowercase());
    layer_tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));

    collapsible_group(
        ui,
        t,
        Id::new(("insp_px_source", layer_def_id, draft.id)),
        "SOURCE",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let is_layer_mode = matches!(
                draft.source,
                ParallaxSource::Layer { .. } | ParallaxSource::LayerTag { .. }
            );

            // High-contrast TYPE toggle buttons (`t.bg` dark text on `t.accent` active fill).
            table_row(ui, t, "TYPE", |ui| {
                let (img_click, layer_click) = two_col_or_stack(
                    ui,
                    128.0,
                    |ui, w| type_toggle_btn(ui, t, "Image", !is_layer_mode, w).clicked(),
                    |ui, w| type_toggle_btn(ui, t, "Layer", is_layer_mode, w).clicked(),
                );
                if img_click && is_layer_mode {
                    if let Some(ts) = image_sources.first() {
                        draft.source = ParallaxSource::Image {
                            tileset_id: ts.id,
                            tile_id: 0,
                        };
                        draft.repeat_mode = RepeatMode::AutoSource;
                        *changed = true;
                    }
                } else if layer_click && !is_layer_mode {
                    if let Some(ld) = level_layers.first() {
                        draft.source = ParallaxSource::Layer {
                            layer_def_id: ld.id,
                        };
                    } else {
                        draft.source = ParallaxSource::LayerTag {
                            tag: layer_tags.first().cloned().unwrap_or_default(),
                        };
                    }
                    draft.repeat_mode = RepeatMode::LevelSize;
                    *changed = true;
                }
            });

            match &mut draft.source {
                ParallaxSource::Image {
                    tileset_id,
                    tile_id,
                } => {
                    let selected_ts = project.defs.tileset(*tileset_id);
                    let cur_name = selected_ts
                        .map(|ts| ts.name.as_str())
                        .unwrap_or("Select collection...");

                    table_row(ui, t, "COLLECTION", |ui| {
                        let w = ui.available_width().max(40.0);
                        ComboBox::from_id_salt(("insp_px_col", layer_def_id, draft.id))
                            .selected_text(cur_name)
                            .width(w)
                            .show_ui(ui, |ui| {
                                for ts in &image_sources {
                                    let lbl = if ts.is_collection() {
                                        ts.name.clone()
                                    } else {
                                        format!("{} (Atlas)", ts.name)
                                    };
                                    if ui.combo_value(tileset_id, ts.id, lbl).changed() {
                                        *tile_id = 0;
                                        *changed = true;
                                    }
                                }
                            });
                    });

                    // Compact preview + button that opens the floating Image Collection grid modal.
                    if let Some(ts) = project.defs.tileset(*tileset_id) {
                        let images = ts.images();
                        if !images.is_empty() {
                            let modal_id =
                                Id::new(("parallax_img_picker_open", layer_def_id, draft.id));
                            let was_open = ui
                                .data(|d| d.get_temp::<bool>(modal_id))
                                .unwrap_or(false);
                            let mut is_open = was_open;
                            let cur_img = images.get(*tile_id as usize);
                            let cur_label = cur_img
                                .and_then(|im| {
                                    std::path::Path::new(&im.path)
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                })
                                .unwrap_or("Pick image...");

                            table_row(ui, t, "IMAGE", |ui| {
                                let w = ui.available_width().max(40.0);
                                let thumb = ROW_H;
                                let gap = 6.0;
                                let btn_w = (w - thumb - gap).max(40.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    let (rect, _) = ui.allocate_exact_size(
                                        vec2(thumb, thumb),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
                                    if let Some(im) = cur_img {
                                        if let Ok(tex) = assets.load_texture(ui.ctx(), &im.path) {
                                            let uv = Rect::from_min_max(
                                                Pos2::ZERO,
                                                Pos2::new(1.0, 1.0),
                                            );
                                            ui.painter().image(
                                                tex.id(),
                                                rect.shrink(2.0),
                                                uv,
                                                Color32::WHITE,
                                            );
                                        }
                                    }
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::ZERO,
                                        t.hairline(),
                                        StrokeKind::Inside,
                                    );

                                    if ui
                                        .add_sized(
                                            [btn_w, ROW_H],
                                            Button::new(
                                                RichText::new(cur_label).color(t.ink_strong),
                                            )
                                            .fill(t.sunken)
                                            .stroke(t.hairline())
                                            .corner_radius(CornerRadius::ZERO)
                                            .truncate(),
                                        )
                                        .on_hover_text("Open floating Image Collection picker")
                                        .clicked()
                                    {
                                        is_open = true;
                                    }
                                });
                            });

                            if is_open && was_open {
                                match show_image_collection_picker(
                                    ui.ctx(),
                                    t,
                                    assets,
                                    ts,
                                    *tile_id,
                                ) {
                                    ImagePickerEvent::Selected(idx) => {
                                        *tile_id = idx;
                                        *changed = true;
                                        is_open = false;
                                    }
                                    ImagePickerEvent::Closed => {
                                        is_open = false;
                                    }
                                    ImagePickerEvent::None => {}
                                }
                            } else if is_open && !was_open {
                                // Skip backdrop-click check on the opening click frame.
                                ui.ctx().request_repaint();
                            }
                            ui.data_mut(|d| d.insert_temp(modal_id, is_open));
                        } else if !ts.is_collection() {
                            table_row(ui, t, "NOTE", |ui| {
                                ui.label(
                                    RichText::new("No image collection found; using atlas tile.")
                                        .size(10.0)
                                        .color(t.muted),
                                );
                            });
                        }
                    }

                    table_row(ui, t, "INDEX", |ui| {
                        let w = ui.available_width().max(40.0);
                        if ui
                            .add_sized([w, ROW_H], DragValue::new(tile_id).prefix("# "))
                            .changed()
                        {
                            *changed = true;
                        }
                    });
                }
                ParallaxSource::Layer { .. } | ParallaxSource::LayerTag { .. } => {
                    let selected_label = match &draft.source {
                        ParallaxSource::Layer { layer_def_id: lid } => project
                            .defs
                            .layer(*lid)
                            .map(|d| d.name.clone())
                            .unwrap_or_else(|| "Missing layer".to_string()),
                        ParallaxSource::LayerTag { tag } if !tag.trim().is_empty() => {
                            format!("#{}", tag.trim())
                        }
                        _ => "Select layer or tag...".to_string(),
                    };

                    // Single full-width ComboBox — never overflows the right border.
                    table_row(ui, t, "LAYER / TAG", |ui| {
                        let w = ui.available_width().max(40.0);
                        ComboBox::from_id_salt(("insp_px_layer_pick", layer_def_id, draft.id))
                            .selected_text(selected_label)
                            .width(w)
                            .show_ui(ui, |ui| {
                                if !level_layers.is_empty() {
                                    ui.label(
                                        RichText::new("LEVEL LAYERS")
                                            .size(9.5)
                                            .strong()
                                            .color(t.accent_ink),
                                    );
                                    for ld in &level_layers {
                                        let active = matches!(
                                            draft.source,
                                            ParallaxSource::Layer { layer_def_id: id }
                                                if id == ld.id
                                        );
                                        let tag_suffix = if ld.tags.is_empty() {
                                            String::new()
                                        } else {
                                            format!("  [{}]", ld.tags.join(", "))
                                        };
                                        if ui
                                            .combo_item(
                                                active,
                                                format!("{}{tag_suffix}", ld.name),
                                            )
                                            .clicked()
                                        {
                                            draft.source = ParallaxSource::Layer {
                                                layer_def_id: ld.id,
                                            };
                                            *changed = true;
                                        }
                                    }
                                }
                                if !layer_tags.is_empty() {
                                    if !level_layers.is_empty() {
                                        ui.separator();
                                    }
                                    ui.label(
                                        RichText::new("BY TAG")
                                            .size(9.5)
                                            .strong()
                                            .color(t.accent_ink),
                                    );
                                    for cand in &layer_tags {
                                        let active = matches!(
                                            &draft.source,
                                            ParallaxSource::LayerTag { tag }
                                                if tag.eq_ignore_ascii_case(cand)
                                        );
                                        if ui
                                            .combo_item(active, format!("#{cand}"))
                                            .clicked()
                                        {
                                            draft.source =
                                                ParallaxSource::LayerTag { tag: cand.clone() };
                                            *changed = true;
                                        }
                                    }
                                }
                            });
                    });

                    let match_text = match &draft.source {
                        ParallaxSource::Layer { layer_def_id: lid } => {
                            if let Some(ld) = project.defs.layer(*lid) {
                                if ld.is_parallax {
                                    "1 layer (Parallax source ✓)".to_string()
                                } else {
                                    "1 layer (enable 'Parallax source')".to_string()
                                }
                            } else {
                                "0 layers (missing)".to_string()
                            }
                        }
                        ParallaxSource::LayerTag { tag } => {
                            let cnt = if tag.trim().is_empty() {
                                0
                            } else {
                                project
                                    .defs
                                    .layers
                                    .iter()
                                    .filter(|l| {
                                        l.kind != LayerKind::Parallax
                                            && l.tags
                                                .iter()
                                                .any(|tg| tg.eq_ignore_ascii_case(tag.trim()))
                                    })
                                    .count()
                            };
                            format!("{cnt} layer(s) match")
                        }
                        _ => String::new(),
                    };
                    table_row(ui, t, "MATCHES", |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(match_text).size(10.5).color(t.muted),
                            )
                            .truncate(),
                        );
                    });
                }
            }
        },
    );
}

/// High-contrast segmented toggle button (`t.bg` dark ink on `t.accent` active fill).
fn type_toggle_btn(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    active: bool,
    width: f32,
) -> egui::Response {
    let (fill, text_col, stroke) = if active {
        (t.accent, t.bg, Stroke::new(1.0, t.accent))
    } else {
        (t.sunken, t.ink, t.hairline())
    };
    ui.add_sized(
        [width.max(24.0), ROW_H],
        Button::new(RichText::new(label).strong().color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::ZERO),
    )
}
