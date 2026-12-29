//! Asset Explorer tree rendering using egui_ltreeview.

mod reorder;
mod row;

pub use reorder::{compute_world_reorder, AssetNodeRef, AssetNodeSource, DirPositionRef};
pub use row::WORLD_ROW_CONTROL_H;

use super::model::{AssetCategory, AssetNode};
use egui::{pos2, CornerRadius, Id, Pos2, Rect, Stroke, Ui};
use egui_ltreeview::{
    Action, IndentHintStyle, NodeBuilder, RowLayout, TreeView, TreeViewBuilder, TreeViewState,
};
use mv_canvas::theme::{self, Tokens};
use mv_core::id::WorldId;
use mv_core::project::Project;
use mv_ui_api::AssetService;
use reorder::world_order_for_drag;
use row::{
    paint_closer, paint_node_icon, render_category_label, render_simple_label, render_world_label,
};

/// Result of rendering the asset tree for the current frame.
#[derive(Debug, Default)]
pub struct TreeRenderOutcome {
    /// Node explicitly activated by double-click / Enter.
    pub activated: Option<AssetNode>,
    /// New world order requested by a valid drag/drop move.
    pub world_reorder: Option<Vec<WorldId>>,
    /// Kebab menu requested for a world, anchored at the button's left-bottom.
    pub kebab_request: Option<(WorldId, Pos2)>,
    /// Inline rename was committed by Enter, lost focus or Check click.
    pub rename_finished: bool,
    /// Rendered node hit rectangles for secondary-click context menus.
    pub node_rows: Vec<(AssetNode, Rect)>,
}

#[allow(clippy::too_many_arguments)]
fn build_node(
    builder: &mut TreeViewBuilder<'_, AssetNode>,
    node: AssetNode,
    project: &Project,
    assets: &dyn AssetService,
    cfg: &mv_io::AssetExplorerPreferences,
    t: &Tokens,
    selected_nodes: &[AssetNode],
    renaming_world: &mut Option<(WorldId, String)>,
    world_rows: &mut Vec<(WorldId, Rect)>,
    node_rows: &mut Vec<(AssetNode, Rect)>,
    kebab_request: &mut Option<(WorldId, Pos2)>,
    rename_finished: &mut bool,
) {
    if !node.exists(project) {
        return;
    }

    let selected = selected_nodes.contains(&node);
    let drop_allowed = matches!(node, AssetNode::Category(AssetCategory::Worlds));
    let show_entity_icons = cfg.show_entity_icons;
    let show_item_counts = cfg.show_item_counts;

    let icon_node = node.clone();
    let closer_tokens = *t;

    if node.is_dir() {
        let label_node = node.clone();
        let label_tokens = *t;
        let renaming_for_label = &mut *renaming_world;
        let rows_for_label = &mut *world_rows;
        let node_rows_for_label = &mut *node_rows;
        let kebab_for_label = &mut *kebab_request;
        let finished_for_label = &mut *rename_finished;
        let mut builder_cfg = NodeBuilder::dir(node.clone())
            .drop_allowed(drop_allowed)
            .activatable(false)
            .icon(move |ui| {
                paint_node_icon(
                    ui,
                    &icon_node,
                    project,
                    assets,
                    show_entity_icons,
                    &label_tokens,
                    selected,
                )
            })
            .closer(move |ui, state| paint_closer(ui, state, &closer_tokens, selected));
        builder_cfg = builder_cfg.label_ui(move |ui| {
            let row_hit = ui.max_rect();
            let expanded_rect = Rect::from_min_max(
                pos2(row_hit.left().min(ui.cursor().left()) - 48.0, row_hit.top()),
                row_hit.max,
            );
            node_rows_for_label.push((label_node.clone(), expanded_rect));
            match &label_node {
                AssetNode::Root => {
                    let root_title = label_node.title(project);
                    render_simple_label(ui, &root_title, &label_tokens, selected);
                }
                AssetNode::Category(category) => {
                    render_category_label(
                        ui,
                        *category,
                        project,
                        show_item_counts,
                        &label_tokens,
                        selected,
                    );
                }
                AssetNode::World(world_id) => {
                    if let Some(world) = project.world(*world_id) {
                        let is_renaming = renaming_for_label
                            .as_ref()
                            .is_some_and(|(id, _)| *id == *world_id);
                        rows_for_label.push((*world_id, expanded_rect));
                        render_world_label(
                            ui,
                            world,
                            &label_tokens,
                            selected,
                            is_renaming,
                            renaming_for_label,
                            kebab_for_label,
                            finished_for_label,
                        );
                    }
                }
                _ => {}
            }
        });
        let is_open = builder.node(builder_cfg);
        if is_open {
            for child in node.children(project) {
                build_node(
                    builder,
                    child,
                    project,
                    assets,
                    cfg,
                    t,
                    selected_nodes,
                    renaming_world,
                    world_rows,
                    node_rows,
                    kebab_request,
                    rename_finished,
                );
            }
        }
        builder.close_dir();
    } else {
        let label_node = node.clone();
        let label_tokens = *t;
        let node_rows_for_label = &mut *node_rows;
        let builder_cfg = NodeBuilder::leaf(node)
            .drop_allowed(false)
            .icon(move |ui| {
                paint_node_icon(
                    ui,
                    &icon_node,
                    project,
                    assets,
                    show_entity_icons,
                    &label_tokens,
                    selected,
                )
            })
            .label_ui(move |ui| {
                let row_hit = ui.max_rect();
                node_rows_for_label.push((
                    label_node.clone(),
                    Rect::from_min_max(
                        pos2(row_hit.left().min(ui.cursor().left()) - 32.0, row_hit.top()),
                        row_hit.max,
                    ),
                ));
                render_simple_label(ui, &label_node.title(project), &label_tokens, selected);
            });
        let _ = builder.node(builder_cfg);
    }
}

/// Renders the Asset Explorer tree into `ui` using the supplied state.
///
/// The caller owns `tree_state` and persists closed directories outside this
/// function; `world_rows` is cleared and filled with each rendered world row's
/// hit rectangle for manual context-menu hit testing.
#[allow(clippy::too_many_arguments)]
pub fn render_tree(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    cfg: &mv_io::AssetExplorerPreferences,
    tree_state: &mut TreeViewState<AssetNode>,
    renaming_world: &mut Option<(WorldId, String)>,
    world_rows: &mut Vec<(WorldId, Rect)>,
) -> TreeRenderOutcome {
    world_rows.clear();
    let selected_nodes = tree_state.selected().clone();
    let mut kebab_request = None;
    let mut rename_finished = false;
    let mut outcome = TreeRenderOutcome::default();
    let mut node_rows = Vec::new();

    ui.scope(|ui| {
        let tree_w = ui.available_width().max(1.0);
        ui.set_max_width(tree_w);
        // Do NOT clip vertically to `available_height()` here: inside a
        // `ScrollArea::vertical()`, that clips scrolled rows below the initial
        // viewport height. Horizontal overflow is prevented by `set_max_width`
        // and per-label truncation.
        {
            let style = ui.style_mut();
            style.visuals.selection.bg_fill = t.selection_fill;
            style.visuals.selection.stroke = Stroke::new(1.0, t.selection_stroke);
            style.visuals.widgets.inactive.weak_bg_fill = t.selection_fill;
            style.visuals.widgets.noninteractive.bg_stroke = t.hairline();
            for widget in [
                &mut style.visuals.widgets.noninteractive,
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
                &mut style.visuals.widgets.open,
            ] {
                widget.corner_radius = CornerRadius::ZERO;
            }
        }

        let (_, actions) = TreeView::new(Id::new("project_asset_explorer_tree"))
            .row_layout(RowLayout::AlignedIconsAndLabels)
            .indent_hint_style(IndentHintStyle::Line)
            .override_striped(Some(false))
            .override_indent(Some(cfg.tree_indent.clamp(8.0, 28.0)))
            .default_node_height(Some(theme::ROW_H))
            .allow_multi_selection(false)
            .show_state(ui, tree_state, |builder| {
                build_node(
                    builder,
                    AssetNode::Root,
                    project,
                    assets,
                    cfg,
                    t,
                    &selected_nodes,
                    renaming_world,
                    world_rows,
                    &mut node_rows,
                    &mut kebab_request,
                    &mut rename_finished,
                );
            });

        for action in actions {
            match action {
                Action::Activate(activate) => {
                    if outcome.activated.is_none() {
                        outcome.activated = activate.selected.into_iter().next();
                    }
                }
                Action::Move(drag) => {
                    if let Some(order) = world_order_for_drag(project, &drag) {
                        outcome.world_reorder = Some(order);
                    } else {
                        drag.remove_drop_marker(ui);
                    }
                }
                Action::Drag(drag) => {
                    if world_order_for_drag(project, &drag).is_none() {
                        drag.remove_drop_marker(ui);
                    }
                }
                Action::SetSelected(_) | Action::DragExternal(_) | Action::MoveExternal(_) => {}
            }
        }
    });

    outcome.kebab_request = kebab_request;
    outcome.rename_finished = rename_finished;
    outcome.node_rows = node_rows;
    outcome
}
