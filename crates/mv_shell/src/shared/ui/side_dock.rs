//! Dockable side panels with compact, non-full-width draggable tab headers.
//!
//! All panels in a workspace share one left column (`LeftTop` / `LeftBottom`)
//! and one right column (`RightTop` / `RightBottom`), so dragging any panel to
//! the opposite side always stacks vertically instead of side-by-side.

use egui::{
    pos2, vec2, Align2, CornerRadius, CursorIcon, FontId, Frame, Id, LayerId, Order, Panel, Rect,
    Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::theme::{self, Tokens};

use super::dock_tabs::{paint_craft_grip_ticks, paint_craft_header_bar, DOCK_TAB_HEADER_HEIGHT};

/// Which horizontal edge of the workspace a dockable side panel is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PanelSide {
    /// Attached to the left edge.
    Left,
    /// Attached to the right edge.
    Right,
}

impl PanelSide {
    /// Returns the opposite edge.
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Which vertical quadrant a dockable panel occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum DockCorner {
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

impl DockCorner {
    /// Returns the horizontal side of this corner.
    pub fn side(self) -> PanelSide {
        match self {
            Self::LeftTop | Self::LeftBottom => PanelSide::Left,
            Self::RightTop | Self::RightBottom => PanelSide::Right,
        }
    }

    /// Returns true if this corner is the top slot of its column.
    pub fn is_top(self) -> bool {
        matches!(self, Self::LeftTop | Self::RightTop)
    }

    /// Maps a pointer position inside `workspace_rect` to one of the four dock quadrants.
    pub fn from_pointer(workspace_rect: Rect, pos: egui::Pos2) -> Self {
        let is_left = pos.x < workspace_rect.center().x;
        let is_top = pos.y < workspace_rect.center().y;
        match (is_left, is_top) {
            (true, true) => Self::LeftTop,
            (true, false) => Self::LeftBottom,
            (false, true) => Self::RightTop,
            (false, false) => Self::RightBottom,
        }
    }

    /// Computes the drop-preview rect for this quadrant inside `workspace_rect`.
    pub fn preview_rect(self, workspace_rect: Rect, width: f32) -> Rect {
        let w = width.min(workspace_rect.width() * 0.35);
        let mid_y = workspace_rect.center().y;
        match self {
            Self::LeftTop => {
                Rect::from_min_max(workspace_rect.min, pos2(workspace_rect.min.x + w, mid_y))
            }
            Self::LeftBottom => Rect::from_min_max(
                pos2(workspace_rect.min.x, mid_y),
                pos2(workspace_rect.min.x + w, workspace_rect.max.y),
            ),
            Self::RightTop => Rect::from_min_max(
                pos2(workspace_rect.max.x - w, workspace_rect.min.y),
                pos2(workspace_rect.max.x, mid_y),
            ),
            Self::RightBottom => {
                Rect::from_min_max(pos2(workspace_rect.max.x - w, mid_y), workspace_rect.max)
            }
        }
    }
}

/// Static specification for one panel participating in [`show_workspace_docks`].
#[derive(Debug, Clone, Copy)]
pub struct DockPanelSpec {
    /// Stable unique panel identifier.
    pub id: &'static str,
    /// Short tab label.
    pub title: &'static str,
    /// Initial quadrant before the user drags the panel.
    pub default_corner: DockCorner,
}

/// Configuration for [`show_dockable_side_panel`].
pub struct DockableSidePanel<'a> {
    /// Stable egui identifier for the panel and persisted side state.
    pub id: &'a str,
    /// Short label shown on the non-full-width header tab.
    pub title: &'a str,
    /// Initial edge before the user drags the panel.
    pub default_side: PanelSide,
    /// Default width in logical pixels.
    pub default_width: f32,
    /// Minimum width in logical pixels.
    pub min_width: f32,
    /// Maximum width in logical pixels.
    pub max_width: f32,
    /// Outer panel frame.
    pub frame: Frame,
}

/// Reads the persisted side for `id`, falling back to `default_side`.
pub fn load_panel_side(ctx: &egui::Context, id: Id, default_side: PanelSide) -> PanelSide {
    ctx.data_mut(|d| d.get_persisted::<PanelSide>(id))
        .unwrap_or(default_side)
}

/// Reads the persisted quadrant for `panel_id`, falling back to `default_corner`.
pub fn load_panel_corner(
    ctx: &egui::Context,
    panel_id: &str,
    default_corner: DockCorner,
) -> DockCorner {
    let key = Id::new(("dock_panel_corner", panel_id));
    ctx.data_mut(|d| d.get_persisted::<DockCorner>(key))
        .unwrap_or(default_corner)
}

/// Persists the quadrant for `panel_id`.
pub fn store_panel_corner(ctx: &egui::Context, panel_id: &str, corner: DockCorner) {
    let key = Id::new(("dock_panel_corner", panel_id));
    ctx.data_mut(|d| d.insert_persisted(key, corner));
}

fn load_active_tab(ctx: &egui::Context, slot_key: Id, fallback: usize) -> usize {
    ctx.data_mut(|d| d.get_persisted::<usize>(slot_key))
        .unwrap_or(fallback)
}

fn store_active_tab(ctx: &egui::Context, slot_key: Id, idx: usize) {
    ctx.data_mut(|d| d.insert_persisted(slot_key, idx));
}

/// Renders a compact, non-full-width tab header for stacked sub-panels.
pub fn render_panel_tab_header(
    ui: &mut Ui,
    t: &Tokens,
    title: &str,
    right_fn: impl FnOnce(&mut Ui),
) {
    let header_w = ui.available_width().max(1.0);
    let (bar_rect, _) =
        ui.allocate_exact_size(vec2(header_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    paint_craft_header_bar(ui, t, bar_rect);

    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), font.clone(), t.ink_strong);
    let tab_w = (galley.size().x + 24.0).clamp(72.0, (header_w - 24.0).max(72.0));
    let tab_rect = Rect::from_min_size(bar_rect.min, vec2(tab_w, DOCK_TAB_HEADER_HEIGHT));

    ui.painter().rect_filled(
        Rect::from_min_max(tab_rect.min, pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
        CornerRadius::ZERO,
        t.panel,
    );
    ui.painter().hline(
        tab_rect.x_range(),
        tab_rect.min.y + 1.0,
        Stroke::new(2.0, t.accent),
    );
    ui.painter().vline(
        tab_rect.max.x,
        tab_rect.y_range(),
        Stroke::new(1.0, t.line_strong),
    );
    ui.painter().text(
        tab_rect.center(),
        Align2::CENTER_CENTER,
        title,
        font,
        t.ink_strong,
    );

    if tab_rect.max.x < bar_rect.max.x {
        ui.painter().hline(
            tab_rect.max.x..=bar_rect.max.x,
            bar_rect.bottom() - 0.5,
            Stroke::new(1.0, t.line_strong),
        );
    }

    let right_rect = Rect::from_min_max(
        pos2(tab_rect.max.x + 6.0, bar_rect.min.y),
        pos2(bar_rect.max.x - 8.0, bar_rect.max.y),
    );
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right_fn(&mut right_ui);
}

/// Renders a strip of one or more compact draggable tabs inside a quadrant.
/// Returns `(selected_panel_idx, Option<(dragged_panel_id, target_corner)>)`.
fn render_quadrant_tab_strip(
    ui: &mut Ui,
    t: &Tokens,
    ctx: &egui::Context,
    workspace_rect: Rect,
    slot_key: Id,
    items: &[(usize, DockPanelSpec, DockCorner)],
    preview_width: f32,
) -> (usize, Option<(&'static str, DockCorner)>) {
    let header_w = ui.available_width().max(1.0);
    let (bar_rect, _) =
        ui.allocate_exact_size(vec2(header_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    paint_craft_header_bar(ui, t, bar_rect);

    let stored = load_active_tab(ctx, slot_key, items[0].0);
    let mut active_idx = if items.iter().any(|(idx, _, _)| *idx == stored) {
        stored
    } else {
        items[0].0
    };

    let font = FontId::proportional(11.5);
    let mut x = bar_rect.min.x;
    let mut dropped = None;

    for (panel_idx, spec, current_corner) in items {
        let galley = ui
            .painter()
            .layout_no_wrap(spec.title.to_owned(), font.clone(), t.ink_strong);
        let remaining = (bar_rect.max.x - x).max(0.0);
        let tab_w = (galley.size().x + 24.0).clamp(64.0, remaining.max(64.0)).min(remaining);
        if tab_w <= 1.0 {
            break;
        }
        let tab_rect = Rect::from_min_size(pos2(x, bar_rect.min.y), vec2(tab_w, DOCK_TAB_HEADER_HEIGHT));
        x += tab_w;

        let drag_id = Id::new(("dock_panel_corner_drag", spec.id));
        let tab_resp = ui
            .interact(tab_rect, drag_id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);

        let is_active = *panel_idx == active_idx;
        if tab_resp.clicked() {
            active_idx = *panel_idx;
            store_active_tab(ctx, slot_key, active_idx);
        }

        if is_active {
            ui.painter().rect_filled(
                Rect::from_min_max(tab_rect.min, pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
                CornerRadius::ZERO,
                t.panel,
            );
            ui.painter().hline(
                tab_rect.x_range(),
                tab_rect.min.y + 1.0,
                Stroke::new(2.0, t.accent),
            );
        } else if tab_resp.hovered() {
            ui.painter()
                .rect_filled(tab_rect, CornerRadius::ZERO, t.bg);
        }

        ui.painter().vline(
            tab_rect.max.x,
            tab_rect.y_range(),
            Stroke::new(1.0, t.line_strong),
        );
        ui.painter().text(
            tab_rect.center(),
            Align2::CENTER_CENTER,
            spec.title,
            font.clone(),
            if is_active {
                t.ink_strong
            } else if tab_resp.hovered() {
                t.ink
            } else {
                t.muted
            },
        );

        if tab_resp.dragged() || tab_resp.drag_stopped() {
            if let Some(pointer) = ctx.pointer_interact_pos() {
                let target = DockCorner::from_pointer(workspace_rect, pointer);
                if tab_resp.dragged() && target != *current_corner {
                    let preview = target.preview_rect(workspace_rect, preview_width);
                    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, drag_id));
                    painter.rect_filled(
                        preview,
                        CornerRadius::ZERO,
                        theme::tint(t.accent, 0.14),
                    );
                    painter.rect_stroke(
                        preview,
                        CornerRadius::ZERO,
                        Stroke::new(2.0, t.accent),
                        StrokeKind::Inside,
                    );
                }
                if tab_resp.drag_stopped() && target != *current_corner {
                    dropped = Some((spec.id, target));
                }
            }
        }
    }

    // Subtle grip ticks in the remaining header space.
    let grip_rect = Rect::from_min_max(pos2(x + 4.0, bar_rect.min.y), pos2(bar_rect.max.x - 6.0, bar_rect.max.y));
    paint_craft_grip_ticks(ui, t, grip_rect);

    if x < bar_rect.max.x {
        ui.painter().hline(
            x..=bar_rect.max.x,
            bar_rect.bottom() - 0.5,
            Stroke::new(1.0, t.line_strong),
        );
    }

    (active_idx, dropped)
}

/// Renders all dockable panels for a workspace using **one** shared left column
/// and **one** shared right column, so panels dropped onto the same side always
/// stack vertically (`Top` / `Bottom`) instead of sitting side-by-side.
#[allow(clippy::too_many_arguments)]
pub fn show_workspace_docks(
    ui: &mut Ui,
    t: &Tokens,
    workspace_id: &str,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    specs: &[DockPanelSpec],
    mut render_body: impl FnMut(usize, &mut Ui),
) {
    let ctx = ui.ctx().clone();
    let workspace_rect = ui.max_rect();
    let mut pending_move: Option<(&'static str, DockCorner)> = None;

    let corners: Vec<DockCorner> = specs
        .iter()
        .map(|s| load_panel_corner(&ctx, s.id, s.default_corner))
        .collect();

    for side in [PanelSide::Left, PanelSide::Right] {
        let mut top_items: Vec<(usize, DockPanelSpec, DockCorner)> = Vec::new();
        let mut bot_items: Vec<(usize, DockPanelSpec, DockCorner)> = Vec::new();

        for (idx, (spec, corner)) in specs.iter().zip(corners.iter()).enumerate() {
            if corner.side() == side {
                if corner.is_top() {
                    top_items.push((idx, *spec, *corner));
                } else {
                    bot_items.push((idx, *spec, *corner));
                }
            }
        }

        if top_items.is_empty() && bot_items.is_empty() {
            continue;
        }

        let side_suffix = if side == PanelSide::Left { "l" } else { "r" };
        let panel = match side {
            PanelSide::Left => Panel::left(format!("{workspace_id}_dock_{side_suffix}")),
            PanelSide::Right => Panel::right(format!("{workspace_id}_dock_{side_suffix}")),
        }
        .default_size(default_width)
        .min_size(min_width)
        .max_size(max_width)
        .resizable(true)
        .frame(Frame::new().fill(t.panel));

        panel.show(ui, |ui| {
            super::split_panel::lock_panel_content_width(ui, |ui| {
                let panel_w = ui.available_width();
                ui.set_max_width(panel_w);

                let has_top = !top_items.is_empty();
                let has_bot = !bot_items.is_empty();

                if has_top && has_bot {
                    let avail_h = ui.available_height();
                    let max_bot_h = (avail_h - 110.0).max(120.0);
                    let default_bot_h = (avail_h * 0.48).clamp(120.0, max_bot_h);
                    Panel::bottom(format!("{workspace_id}_dock_{side_suffix}_bot"))
                        .default_size(default_bot_h)
                        .min_size(120.0)
                        .max_size(max_bot_h)
                        .resizable(true)
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            super::split_panel::lock_panel_content_width(ui, |ui| {
                                ui.painter().hline(
                                    ui.max_rect().x_range(),
                                    ui.max_rect().top(),
                                    Stroke::new(1.0, t.line),
                                );
                                let slot_key = Id::new((workspace_id, side_suffix, "bot"));
                                let (active_idx, drop) = render_quadrant_tab_strip(
                                    ui,
                                    t,
                                    &ctx,
                                    workspace_rect,
                                    slot_key,
                                    &bot_items,
                                    default_width,
                                );
                                if drop.is_some() {
                                    pending_move = drop;
                                }
                                render_body(active_idx, ui);
                            });
                        });

                    egui::CentralPanel::default()
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            super::split_panel::lock_panel_content_width(ui, |ui| {
                                let slot_key = Id::new((workspace_id, side_suffix, "top"));
                                let (active_idx, drop) = render_quadrant_tab_strip(
                                    ui,
                                    t,
                                    &ctx,
                                    workspace_rect,
                                    slot_key,
                                    &top_items,
                                    default_width,
                                );
                                if drop.is_some() {
                                    pending_move = drop;
                                }
                                render_body(active_idx, ui);
                            });
                        });
                } else {
                    let (items, tag) = if has_top {
                        (top_items, "top")
                    } else {
                        (bot_items, "bot")
                    };
                    let slot_key = Id::new((workspace_id, side_suffix, tag));
                    let (active_idx, drop) = render_quadrant_tab_strip(
                        ui,
                        t,
                        &ctx,
                        workspace_rect,
                        slot_key,
                        &items,
                        default_width,
                    );
                    if drop.is_some() {
                        pending_move = drop;
                    }
                    render_body(active_idx, ui);
                }
            });
        });
    }

    if let Some((pid, target)) = pending_move {
        store_panel_corner(&ctx, pid, target);
        // Make the newly dropped panel the active tab in its target quadrant.
        let side_suffix = if target.side() == PanelSide::Left {
            "l"
        } else {
            "r"
        };
        let tag = if target.is_top() { "top" } else { "bot" };
        if let Some(pos) = specs.iter().position(|s| s.id == pid) {
            store_active_tab(&ctx, Id::new((workspace_id, side_suffix, tag)), pos);
        }
        ctx.request_repaint();
    }
}

/// Renders a pair of independent panels that default to a top/bottom split on one
/// side (legacy wrapper over [`show_workspace_docks`]).
#[allow(clippy::too_many_arguments)]
pub fn show_independent_panel_pair(
    ui: &mut Ui,
    t: &Tokens,
    column_id: &str,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    first_id: &'static str,
    first_title: &'static str,
    first_default: DockCorner,
    second_id: &'static str,
    second_title: &'static str,
    second_default: DockCorner,
    render_body: impl FnMut(usize, &mut Ui),
) {
    let specs = [
        DockPanelSpec {
            id: first_id,
            title: first_title,
            default_corner: first_default,
        },
        DockPanelSpec {
            id: second_id,
            title: second_title,
            default_corner: second_default,
        },
    ];
    show_workspace_docks(
        ui,
        t,
        column_id,
        default_width,
        min_width,
        max_width,
        &specs,
        render_body,
    );
}

/// Renders a resizable side panel with a compact draggable tab header (no swap arrow button).
pub fn show_dockable_side_panel(
    ui: &mut Ui,
    t: &Tokens,
    cfg: DockableSidePanel<'_>,
    add_contents: impl FnOnce(&mut Ui),
) {
    let ctx = ui.ctx().clone();
    let workspace_rect = ui.max_rect();
    let state_id = Id::new(("dockable_side_panel_side", cfg.id));
    let side = load_panel_side(&ctx, state_id, cfg.default_side);

    let panel_id = format!(
        "{}_{}",
        cfg.id,
        if side == PanelSide::Left { "l" } else { "r" }
    );
    let panel = match side {
        PanelSide::Left => Panel::left(panel_id),
        PanelSide::Right => Panel::right(panel_id),
    }
    .default_size(cfg.default_width)
    .min_size(cfg.min_width)
    .max_size(cfg.max_width)
    .resizable(true)
    .frame(cfg.frame);

    let drag_id = Id::new(("dockable_side_panel_drag", cfg.id));
    let mut new_side = side;

    panel.show(ui, |ui| {
        let header_w = ui.available_width().max(1.0);
        let (bar_rect, _) =
            ui.allocate_exact_size(vec2(header_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
        paint_craft_header_bar(ui, t, bar_rect);

        let font = FontId::proportional(11.5);
        let galley = ui
            .painter()
            .layout_no_wrap(cfg.title.to_owned(), font.clone(), t.ink_strong);
        let tab_w = (galley.size().x + 24.0).clamp(72.0, (header_w - 16.0).max(72.0));
        let tab_rect = Rect::from_min_size(bar_rect.min, vec2(tab_w, DOCK_TAB_HEADER_HEIGHT));
        let tab_resp = ui
            .interact(tab_rect, drag_id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);

        ui.painter().rect_filled(
            Rect::from_min_max(tab_rect.min, pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
            CornerRadius::ZERO,
            t.panel,
        );
        ui.painter().hline(
            tab_rect.x_range(),
            tab_rect.min.y + 1.0,
            Stroke::new(2.0, t.accent),
        );
        ui.painter().vline(
            tab_rect.max.x,
            tab_rect.y_range(),
            Stroke::new(1.0, t.line_strong),
        );
        ui.painter().text(
            tab_rect.center(),
            Align2::CENTER_CENTER,
            cfg.title,
            font,
            t.ink_strong,
        );

        let grip_rect = Rect::from_min_max(
            pos2(tab_rect.max.x + 4.0, bar_rect.min.y),
            pos2(bar_rect.max.x - 6.0, bar_rect.max.y),
        );
        paint_craft_grip_ticks(ui, t, grip_rect);

        if tab_rect.max.x < bar_rect.max.x {
            ui.painter().hline(
                tab_rect.max.x..=bar_rect.max.x,
                bar_rect.bottom() - 0.5,
                Stroke::new(1.0, t.line_strong),
            );
        }

        if tab_resp.dragged() || tab_resp.drag_stopped() {
            let mid_x = workspace_rect.center().x;
            if let Some(pointer) = ctx.pointer_interact_pos() {
                let target = if pointer.x < mid_x {
                    PanelSide::Left
                } else {
                    PanelSide::Right
                };
                if tab_resp.dragged() && target != side {
                    let preview_w = cfg.default_width.min(workspace_rect.width() * 0.35);
                    let preview_rect = match target {
                        PanelSide::Left => Rect::from_min_size(
                            workspace_rect.min,
                            vec2(preview_w, workspace_rect.height()),
                        ),
                        PanelSide::Right => Rect::from_min_max(
                            pos2(workspace_rect.max.x - preview_w, workspace_rect.min.y),
                            workspace_rect.max,
                        ),
                    };
                    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, drag_id));
                    painter.rect_filled(
                        preview_rect,
                        CornerRadius::ZERO,
                        theme::tint(t.accent, 0.14),
                    );
                    painter.rect_stroke(
                        preview_rect,
                        CornerRadius::ZERO,
                        Stroke::new(2.0, t.accent),
                        StrokeKind::Inside,
                    );
                }
                if tab_resp.drag_stopped() {
                    new_side = target;
                }
            }
        }

        add_contents(ui);
    });

    if new_side != side {
        ctx.data_mut(|d| d.insert_persisted(state_id, new_side));
        ctx.request_repaint();
    }
}
