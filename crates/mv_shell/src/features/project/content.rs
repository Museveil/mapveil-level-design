//! Split File Tree content area for the Mapveil Asset Explorer.
//!
//! Shows the selected folder/container's direct children as either a fixed
//! Grid of asset cards or full-width List rows, using Mapveil selection and
//! hover tokens.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    pos2, vec2, Align, CornerRadius, FontId, Image, Layout, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::hline;
use mv_core::project::Project;
use mv_ui_api::AssetService;

use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};

use super::model::{resolve_entity_tile_icon, AssetNode, ContentMode};

const GRID_CARD_W: f32 = 88.0;
const GRID_CARD_H: f32 = 74.0;
const GRID_GAP: f32 = 6.0;
const LIST_ROW_H: f32 = 28.0;
const LIST_ROW_GAP: f32 = 2.0;

/// Outcome of one content-area render.
#[derive(Debug, Default)]
pub struct ContentOutcome {
    /// Node single-clicked (panel updates tree selection).
    pub clicked: Option<AssetNode>,
    /// Node double-clicked (panel activates it).
    pub activated: Option<AssetNode>,
    /// Context menu requested for a node in the content area.
    pub context_request: Option<(AssetNode, egui::Pos2)>,
    /// Grid/List mode changed this frame.
    pub mode_changed: bool,
}

#[allow(clippy::too_many_arguments)]
fn paint_node_icon_at(
    ui: &mut Ui,
    node: &AssetNode,
    project: &Project,
    assets: &dyn AssetService,
    show_entity_icons: bool,
    rect: Rect,
    t: &Tokens,
    selected: bool,
) {
    if show_entity_icons {
        if let AssetNode::EntityDef(id) = node {
            if let Some(def) = project.defs.entity(*id) {
                if let Some(tile) = resolve_entity_tile_icon(ui.ctx(), project, assets, def) {
                    if ui.is_rect_visible(rect) {
                        ui.painter()
                            .image(tile.texture_id, rect, tile.uv, egui::Color32::WHITE);
                    }
                    return;
                }
            }
        }
    }
    if let Some(source) = node.icon_svg() {
        if ui.is_rect_visible(rect) {
            Image::new(source)
                .fit_to_exact_size(rect.size())
                .paint_at(ui, rect);
        }
    } else {
        paint_icon(
            ui.painter(),
            rect.center(),
            Icon::Folder,
            rect.width() * 0.85,
            if selected { t.ink_strong } else { t.accent_ink },
        );
    }
}

fn truncated_title_galley(
    ui: &Ui,
    title: &str,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width.max(1.0)),
        ..Default::default()
    };
    let mut job = job;
    job.append(
        title,
        0.0,
        TextFormat {
            font_id: FontId::new(11.5, theme::medium_for(ui.ctx())),
            color,
            ..Default::default()
        },
    );
    ui.painter().layout_job(job)
}

fn paint_item_background(ui: &Ui, t: &Tokens, rect: Rect, selected: bool, hovered: bool) {
    let (fill, stroke) = if selected {
        (t.selection_fill, Stroke::new(1.0, t.selection_stroke))
    } else if hovered {
        (t.sunken, t.hairline())
    } else {
        (t.panel, t.hairline())
    };
    ui.painter()
        .rect(rect, CornerRadius::ZERO, fill, stroke, StrokeKind::Inside);
}

#[allow(clippy::too_many_arguments)]
fn render_grid_card(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    show_entity_icons: bool,
    node: &AssetNode,
    selected: bool,
    outcome: &mut ContentOutcome,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(GRID_CARD_W, GRID_CARD_H), Sense::click());
    let hovered = response.hovered();
    paint_item_background(ui, t, rect, selected, hovered);

    let icon_rect =
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 27.0), vec2(26.0, 26.0));
    paint_node_icon_at(
        ui,
        node,
        project,
        assets,
        show_entity_icons,
        icon_rect,
        t,
        selected,
    );

    let color = if selected { t.ink_strong } else { t.ink };
    let title = node.title(project);
    let galley = truncated_title_galley(ui, &title, color, GRID_CARD_W - 8.0);
    let title_pos = pos2(rect.center().x - galley.size().x * 0.5, rect.top() + 48.0);
    if ui.is_rect_visible(rect) {
        ui.painter().galley(title_pos, galley, color);
    }

    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            outcome.context_request = Some((node.clone(), pos));
        }
    } else if response.double_clicked_by(egui::PointerButton::Primary)
        || response.triple_clicked_by(egui::PointerButton::Primary)
    {
        outcome.clicked = Some(node.clone());
        outcome.activated = Some(node.clone());
    } else if response.clicked_by(egui::PointerButton::Primary) {
        outcome.clicked = Some(node.clone());
    }
}

#[allow(clippy::too_many_arguments)]
fn render_list_row(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    show_entity_icons: bool,
    node: &AssetNode,
    selected: bool,
    outcome: &mut ContentOutcome,
) {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, LIST_ROW_H), Sense::click());
    let hovered = response.hovered();
    paint_item_background(ui, t, rect, selected, hovered);

    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(16.0, 16.0));
    paint_node_icon_at(
        ui,
        node,
        project,
        assets,
        show_entity_icons,
        icon_rect,
        t,
        selected,
    );

    let color = if selected { t.ink_strong } else { t.ink };
    let title = node.title(project);
    let galley = truncated_title_galley(ui, &title, color, (width - 36.0).max(1.0));
    let title_pos = pos2(rect.left() + 30.0, rect.center().y - galley.size().y * 0.5);
    if ui.is_rect_visible(rect) {
        ui.painter().galley(title_pos, galley, color);
    }

    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            outcome.context_request = Some((node.clone(), pos));
        }
    } else if response.double_clicked_by(egui::PointerButton::Primary)
        || response.triple_clicked_by(egui::PointerButton::Primary)
    {
        outcome.clicked = Some(node.clone());
        outcome.activated = Some(node.clone());
    } else if response.clicked_by(egui::PointerButton::Primary) {
        outcome.clicked = Some(node.clone());
    }
}

/// Renders the Split File Tree folder contents for `container`.
///
/// `mode` is updated in place when the Grid/List icon buttons are clicked and
/// `outcome.mode_changed` reports that the panel must persist preferences.
#[allow(clippy::too_many_arguments)]
pub fn render_content(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    show_entity_icons: bool,
    container: &AssetNode,
    selected: Option<&AssetNode>,
    mode: &mut ContentMode,
) -> ContentOutcome {
    let mut outcome = ContentOutcome::default();

    let header_title = container.title(project);
    let header_w = ui.available_width().max(1.0);
    let icon_sz = 22.0;
    let controls_w = icon_sz * 2.0 + 4.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let title_w = (header_w - controls_w - 8.0).max(16.0);
        let (title_rect, _) = ui.allocate_exact_size(vec2(title_w, icon_sz), Sense::hover());
        let title_galley = truncated_title_galley(ui, &header_title, t.ink_strong, title_w);
        let title_pos = pos2(
            title_rect.left(),
            title_rect.center().y - title_galley.size().y * 0.5,
        );
        ui.painter()
            .with_clip_rect(title_rect.intersect(ui.clip_rect()))
            .galley(title_pos, title_galley, t.ink_strong);

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let list_resp = icon_button(
                ui,
                Icon::Enum,
                icon_sz,
                IconButtonStyle::ghost()
                    .square()
                    .selected(*mode == ContentMode::List),
            )
            .on_hover_text("List view");
            if list_resp.clicked() && *mode != ContentMode::List {
                *mode = ContentMode::List;
                outcome.mode_changed = true;
            }
            let grid_resp = icon_button(
                ui,
                Icon::Grid,
                icon_sz,
                IconButtonStyle::ghost()
                    .square()
                    .selected(*mode == ContentMode::Grid),
            )
            .on_hover_text("Grid view");
            if grid_resp.clicked() && *mode != ContentMode::Grid {
                *mode = ContentMode::Grid;
                outcome.mode_changed = true;
            }
        });
    });
    hline(ui);

    let children: Vec<AssetNode> = container
        .children(project)
        .into_iter()
        .filter(|node| node.exists(project))
        .collect();

    ScrollArea::vertical()
        .id_salt("project_asset_explorer_content_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if children.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("This folder is empty.").color(t.muted));
                return;
            }
            match *mode {
                ContentMode::Grid => {
                    let avail_w = ui.available_width().max(1.0);
                    let cols =
                        (((avail_w + GRID_GAP) / (GRID_CARD_W + GRID_GAP)).floor() as usize).max(1);
                    for chunk in children.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(GRID_GAP, GRID_GAP);
                            for node in chunk {
                                let is_selected = selected.is_some_and(|s| s == node);
                                render_grid_card(
                                    ui,
                                    t,
                                    project,
                                    assets,
                                    show_entity_icons,
                                    node,
                                    is_selected,
                                    &mut outcome,
                                );
                            }
                        });
                        ui.add_space(GRID_GAP);
                    }
                }
                ContentMode::List => {
                    for node in &children {
                        let is_selected = selected.is_some_and(|s| s == node);
                        render_list_row(
                            ui,
                            t,
                            project,
                            assets,
                            show_entity_icons,
                            node,
                            is_selected,
                            &mut outcome,
                        );
                        ui.add_space(LIST_ROW_GAP);
                    }
                }
            }
        });

    outcome
}
