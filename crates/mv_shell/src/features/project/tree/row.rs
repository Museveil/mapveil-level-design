//! Row icon, closer, and truncated label rendering for the Asset Explorer tree.

use super::super::model::{resolve_entity_tile_icon, AssetCategory, AssetNode};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder_row::ROW_LAYOUT_CARD;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{pos2, vec2, Align, FontId, Image, Key, Layout, Pos2, Rect, Sense, TextEdit, Ui};
use egui_ltreeview::CloserState;
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_core::id::WorldId;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::AssetService;

/// Inner height of a `ROW_LAYOUT_CARD` row, shared by every world row control.
pub const WORLD_ROW_CONTROL_H: f32 = ROW_LAYOUT_CARD.height - 2.0 * ROW_LAYOUT_CARD.padding_y;

fn world_row_text_job(
    ui: &Ui,
    name: &str,
    level_count: usize,
    selected: bool,
    max_width: f32,
) -> LayoutJob {
    let t = Tokens::get(ui.ctx());
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width.max(0.0)),
        ..Default::default()
    };
    job.append(
        name,
        0.0,
        TextFormat {
            font_id: FontId::new(12.0, theme::medium_for(ui.ctx())),
            color: if selected { t.ink_strong } else { t.ink },
            ..Default::default()
        },
    );
    let count_suffix = if level_count == 1 {
        "  (1 level)".to_string()
    } else {
        format!("  ({level_count} levels)")
    };
    job.append(
        &count_suffix,
        0.0,
        TextFormat {
            font_id: FontId::new(11.0, theme::mono_for(ui.ctx())),
            color: t.muted,
            ..Default::default()
        },
    );
    job
}

pub(super) fn paint_node_icon(
    ui: &mut Ui,
    node: &AssetNode,
    project: &Project,
    assets: &dyn AssetService,
    show_entity_icons: bool,
    t: &Tokens,
    selected: bool,
) {
    let rect = ui.max_rect();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let size = 14.0_f32.min(rect.width().min(rect.height()));
    let icon_rect = Rect::from_center_size(rect.center(), vec2(size, size));
    if show_entity_icons {
        if let AssetNode::EntityDef(id) = node {
            if let Some(def) = project.defs.entity(*id) {
                if let Some(tile) = resolve_entity_tile_icon(ui.ctx(), project, assets, def) {
                    if ui.is_rect_visible(icon_rect) {
                        ui.painter().image(
                            tile.texture_id,
                            icon_rect,
                            tile.uv,
                            egui::Color32::WHITE,
                        );
                    }
                    return;
                }
            }
        }
    }
    if let Some(source) = node.icon_svg() {
        if ui.is_rect_visible(icon_rect) {
            Image::new(source)
                .fit_to_exact_size(vec2(size, size))
                .paint_at(ui, icon_rect);
        }
    } else {
        let color = if selected { t.ink_strong } else { t.accent_ink };
        paint_icon(ui.painter(), rect.center(), Icon::Folder, 13.0, color);
    }
}

pub(super) fn paint_closer(ui: &mut Ui, state: CloserState, t: &Tokens, selected: bool) {
    let icon = if state.is_open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let color = if state.is_hovered || selected {
        t.ink_strong
    } else {
        t.muted
    };
    paint_icon(ui.painter(), ui.max_rect().center(), icon, 12.0, color);
}

fn truncated_label_galley(
    ui: &Ui,
    text: &str,
    font_id: FontId,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width.max(1.0)),
        ..Default::default()
    };
    job.append(
        text,
        0.0,
        TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    ui.painter().layout_job(job)
}

pub(super) fn render_simple_label(ui: &mut Ui, title: &str, t: &Tokens, selected: bool) {
    let row_w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(row_w, theme::ROW_H), Sense::hover());
    if ui.is_rect_visible(rect) {
        let color = if selected { t.ink_strong } else { t.ink };
        let font = FontId::new(12.0, theme::medium_for(ui.ctx()));
        let galley = truncated_label_galley(ui, title, font, color, (row_w - 4.0).max(1.0));
        let pos = pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .galley(pos, galley, color);
    }
}

pub(super) fn render_category_label(
    ui: &mut Ui,
    category: AssetCategory,
    project: &Project,
    show_item_counts: bool,
    t: &Tokens,
    selected: bool,
) {
    let row_w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(row_w, theme::ROW_H), Sense::hover());
    if ui.is_rect_visible(rect) {
        let color = if selected { t.ink_strong } else { t.ink };
        let label_font = FontId::new(12.0, theme::medium_for(ui.ctx()));
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if show_item_counts {
            let count_text = category.item_count(project).to_string();
            let count_font = FontId::new(10.5, theme::mono_for(ui.ctx()));
            let count_galley = ui.painter().layout_no_wrap(count_text, count_font, t.muted);
            let gap = 6.0;
            let label_max_w = (row_w - count_galley.size().x - gap - 4.0).max(1.0);
            let label_galley =
                truncated_label_galley(ui, category.label(), label_font, color, label_max_w);
            let label_pos = pos2(rect.left(), rect.center().y - label_galley.size().y * 0.5);
            let count_x = (label_pos.x + label_galley.size().x + gap)
                .min(rect.right() - count_galley.size().x);
            let count_pos = pos2(
                count_x.max(rect.left()),
                rect.center().y - count_galley.size().y * 0.5,
            );
            painter.galley(label_pos, label_galley, color);
            painter.galley(count_pos, count_galley, t.muted);
        } else {
            let label_galley = truncated_label_galley(
                ui,
                category.label(),
                label_font,
                color,
                (row_w - 4.0).max(1.0),
            );
            let label_pos = pos2(rect.left(), rect.center().y - label_galley.size().y * 0.5);
            painter.galley(label_pos, label_galley, color);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_world_label(
    ui: &mut Ui,
    world: &World,
    t: &Tokens,
    selected: bool,
    is_renaming: bool,
    renaming_world: &mut Option<(WorldId, String)>,
    kebab_request: &mut Option<(WorldId, Pos2)>,
    rename_finished: &mut bool,
) {
    let row_w = ui.available_width().max(1.0);
    if is_renaming {
        if let Some((_, name_buf)) = renaming_world.as_mut() {
            ui.allocate_ui_with_layout(
                vec2(row_w, WORLD_ROW_CONTROL_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let edit_w = 120.0_f32.min((row_w - 2.0 * WORLD_ROW_CONTROL_H - 8.0).max(32.0));
                    let resp = ui.add(
                        TextEdit::singleline(name_buf)
                            .desired_width(edit_w)
                            .min_size(vec2(edit_w, WORLD_ROW_CONTROL_H))
                            .vertical_align(Align::Center)
                            .margin(egui::Margin::symmetric(4, 2))
                            .clip_text(true),
                    );
                    if resp.lost_focus() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        *rename_finished = true;
                    }
                    let confirm = icon_button(
                        ui,
                        Icon::Check,
                        WORLD_ROW_CONTROL_H,
                        IconButtonStyle::ghost(),
                    )
                    .on_hover_text("Confirm rename");
                    if confirm.clicked() {
                        *rename_finished = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let kebab = icon_button(
                            ui,
                            Icon::DotsThreeVertical,
                            WORLD_ROW_CONTROL_H,
                            IconButtonStyle::ghost(),
                        )
                        .on_hover_text("World actions");
                        let _ = kebab;
                    });
                },
            );
        }
        return;
    }

    ui.allocate_ui_with_layout(
        vec2(row_w, WORLD_ROW_CONTROL_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let kebab_w = WORLD_ROW_CONTROL_H;
            let label_w = (row_w - kebab_w - 2.0).max(0.0);
            let (label_rect, _) =
                ui.allocate_exact_size(vec2(label_w, WORLD_ROW_CONTROL_H), Sense::hover());
            let job = world_row_text_job(ui, &world.name, world.levels.len(), selected, label_w);
            let galley = ui.painter().layout_job(job);
            let text_pos = pos2(
                label_rect.left(),
                label_rect.center().y - galley.size().y * 0.5,
            );
            if ui.is_rect_visible(label_rect) {
                ui.painter().galley(
                    text_pos,
                    galley,
                    if selected { t.ink_strong } else { t.ink },
                );
            }
            let kebab = icon_button(
                ui,
                Icon::DotsThreeVertical,
                WORLD_ROW_CONTROL_H,
                IconButtonStyle::ghost(),
            )
            .on_hover_text("World actions");
            if kebab.clicked() {
                *kebab_request = Some((world.id, kebab.rect.left_bottom()));
            }
        },
    );
}
