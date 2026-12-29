//! Project panel: Mapveil Asset Explorer.

mod actions;
mod breadcrumb;
mod context_menu;

use super::content::{render_content, ContentOutcome};
use super::model::{
    container_for, load_explorer_config, load_preferences, load_project_state, project_state_id,
    store_preferences, store_project_state, AssetNode, ExplorerPreferences, ExplorerView,
    ProjectExplorerState,
};
use super::tree::{render_tree, TreeRenderOutcome};
use crate::shared::file_icons;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::split_panel::ResizableSplitPanel;
use egui::{vec2, Align, FontId, Id, Image, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, hline, ButtonKind};
use mv_core::command::{Command, DocKind};
use mv_core::commands::{AddWorldCommand, RenameWorldCommand, ReorderWorldsCommand};
use mv_core::id::WorldId;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::{EditorCtx, EditorEvent, PanelId, PanelView};
use std::collections::BTreeSet;

/// avoiding borrow conflicts with `cx.project()`.
#[derive(Default)]
pub(super) struct ActionQueue {
    commands: Vec<Box<dyn Command>>,
    events: Vec<EditorEvent>,
    status: Option<String>,
}

impl ActionQueue {
    pub(super) fn exec(&mut self, cmd: impl Command + 'static) {
        self.commands.push(Box::new(cmd));
    }

    pub(super) fn emit(&mut self, event: EditorEvent) {
        self.events.push(event);
    }

    pub(super) fn status(&mut self, msg: impl Into<String>) {
        self.status = Some(msg.into());
    }
}

/// Project panel displaying the project's assets in the Asset Explorer.

#[derive(Default)]
pub struct ProjectPanel {
    pub(super) selected_doc: Option<DocKind>,
    pub(super) renaming_world: Option<(WorldId, String)>,
    pub(super) context_menu: Option<(AssetNode, Pos2)>,
    pub(super) tree_state: egui_ltreeview::TreeViewState<AssetNode>,
    tree_project_key: Option<Id>,
    stored_closed_nodes: BTreeSet<AssetNode>,
    preferences: ExplorerPreferences,
    preferences_loaded: bool,
    split_tree_width: Option<f32>,
    /// Active folder displayed in Split view's content pane. Kept separate from
    /// tree selection so single-clicking a folder card only selects it instead
    /// of immediately navigating into it.
    pub(super) content_container: Option<AssetNode>,
}

impl ProjectPanel {
    /// Creates a new project panel.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the ltreeview state from the persisted closed set while
    /// preserving the current selection.
    ///
    /// `egui_ltreeview` remembers the widest content it has rendered. Because
    /// Mapveil asset rows span the full pane width (for the trailing kebab),
    /// that cached width would otherwise keep the tree as wide as the File
    /// Tree view and push the Split view content pane off-screen.
    fn reset_tree_state(&mut self, project: &Project) {
        let closed = ProjectExplorerState::collect_closed(project, &self.tree_state);
        let selected = self.tree_state.selected().clone();
        let mut state = egui_ltreeview::TreeViewState::default();
        ProjectExplorerState {
            closed_nodes: closed,
        }
        .apply_to(&mut state);
        if !selected.is_empty() {
            state.set_selected(selected);
        }
        self.tree_state = state;
    }

    #[allow(clippy::too_many_arguments)]
    fn render_tree_area(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        project: &Project,
        assets: &dyn mv_ui_api::AssetService,
        cfg: &mv_io::AssetExplorerPreferences,
        world_rows: &mut Vec<(WorldId, Rect)>,
    ) -> TreeRenderOutcome {
        render_tree(
            ui,
            t,
            project,
            assets,
            cfg,
            &mut self.tree_state,
            &mut self.renaming_world,
            world_rows,
        )
    }
}

impl PanelView for ProjectPanel {
    fn id(&self) -> PanelId {
        PanelId::new("project")
    }

    fn title(&self) -> &str {
        "Project"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        egui_extras::install_image_loaders(ui.ctx());
        let t = Tokens::get(ui.ctx());

        if !self.preferences_loaded {
            self.preferences = load_preferences(ui.ctx());
            self.preferences_loaded = true;
        }

        let project = cx.project();
        let assets = cx.assets();
        let explorer_cfg = load_explorer_config(ui.ctx());
        let project_key = project_state_id(project);
        if self.tree_project_key != Some(project_key) {
            self.tree_project_key = Some(project_key);
            self.tree_state = egui_ltreeview::TreeViewState::default();
            let saved = load_project_state(ui.ctx(), project);
            saved.apply_to(&mut self.tree_state);
            self.stored_closed_nodes = saved.closed_nodes;
            self.selected_doc = None;
            self.renaming_world = None;
            self.context_menu = None;
            self.split_tree_width = None;
            self.content_container = Some(AssetNode::Root);
        }

        let mut actions = ActionQueue::default();
        let previous_context_menu = self.context_menu.clone();

        // Header: root `.mvproj` icon, Asset Explorer label, and File Tree / Split view icons.
        let previous_view = self.preferences.view;
        ui.horizontal(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            if let Some(source) = file_icons::file_format_svg("mvproj") {
                if ui.is_rect_visible(icon_rect) {
                    Image::new(source)
                        .fit_to_exact_size(vec2(14.0, 14.0))
                        .paint_at(ui, icon_rect);
                }
            }
            ui.label(
                RichText::new("ASSET EXPLORER")
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ui.ctx())))
                    .color(t.ink_strong),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let icon_sz = 22.0;
                if icon_button(
                    ui,
                    Icon::SplitHorizontal,
                    icon_sz,
                    IconButtonStyle::ghost()
                        .square()
                        .selected(self.preferences.view == ExplorerView::SplitFileTree),
                )
                .on_hover_text("Split File Tree")
                .clicked()
                {
                    self.preferences.view = ExplorerView::SplitFileTree;
                }
                if icon_button(
                    ui,
                    Icon::Tree,
                    icon_sz,
                    IconButtonStyle::ghost()
                        .square()
                        .selected(self.preferences.view == ExplorerView::FileTree),
                )
                .on_hover_text("File Tree")
                .clicked()
                {
                    self.preferences.view = ExplorerView::FileTree;
                }
            });
        });
        if self.preferences.view != previous_view {
            store_preferences(ui.ctx(), self.preferences);
            self.reset_tree_state(project);
            self.split_tree_width = None;
        }
        hline(ui);

        // File-explorer-style breadcrumb path bar for quick parent folder navigation.
        if explorer_cfg.show_breadcrumb_bar {
            self.render_breadcrumb_bar(ui, &t, project);
        }

        // Empty project banner; the tree categories still render below.
        if project.worlds.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("No worlds in project.").color(t.muted));
                if button(ui, "+ Add First World", ButtonKind::Secondary, true).clicked() {
                    let cmd = AddWorldCommand::new(World::new(WorldId(1), "World_1".to_string()));
                    actions.exec(cmd);
                    actions.status("Added World_1");
                }
                ui.add_space(4.0);
            });
        }

        let mut tree_outcome = TreeRenderOutcome::default();
        let mut content_outcome = ContentOutcome::default();
        let mut world_rows: Vec<(WorldId, Rect)> = Vec::new();
        let mut content_mode_changed = false;

        match self.preferences.view {
            ExplorerView::FileTree => {
                self.split_tree_width = None;
                let max_w = ui.available_width().max(1.0);
                ScrollArea::vertical()
                    .id_salt("project_asset_explorer_tree_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(max_w);
                        ui.set_max_width(max_w);
                        tree_outcome = self.render_tree_area(
                            ui,
                            &t,
                            project,
                            assets,
                            &explorer_cfg,
                            &mut world_rows,
                        );
                    });
            }
            ExplorerView::SplitFileTree => {
                let split = ResizableSplitPanel::new("project_asset_explorer_split")
                    .min_left_width(140.0)
                    .min_right_width(100.0);
                let mut mode = self.preferences.content_mode;
                let (left_width, right_width, max_left, total_height) = split.measure(ui);
                if self
                    .split_tree_width
                    .is_none_or(|width| (width - left_width).abs() > 0.5)
                {
                    self.reset_tree_state(project);
                    self.split_tree_width = Some(left_width);
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    ui.allocate_ui_with_layout(
                        vec2(left_width, total_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_width);
                            ui.set_max_width(left_width);
                            ScrollArea::vertical()
                                .id_salt("project_asset_explorer_split_tree_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(left_width);
                                    ui.set_max_width(left_width);
                                    tree_outcome = self.render_tree_area(
                                        ui,
                                        &t,
                                        project,
                                        assets,
                                        &explorer_cfg,
                                        &mut world_rows,
                                    );
                                });
                        },
                    );

                    split.splitter(ui, left_width, max_left, total_height);

                    ui.allocate_ui_with_layout(
                        vec2(right_width, total_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(right_width);
                            ui.set_max_width(right_width);
                            ui.push_id("project_asset_explorer_content_pane", |ui| {
                                let selected_node = self.tree_state.selected().last().cloned();
                                let container = self
                                    .content_container
                                    .clone()
                                    .filter(|n| n.exists(project))
                                    .unwrap_or_else(|| {
                                        container_for(project, selected_node.as_ref())
                                    });
                                content_outcome = render_content(
                                    ui,
                                    &t,
                                    project,
                                    assets,
                                    explorer_cfg.show_entity_icons,
                                    &container,
                                    selected_node.as_ref(),
                                    &mut mode,
                                );
                            });
                        },
                    );
                });
                if mode != self.preferences.content_mode {
                    self.preferences.content_mode = mode;
                    content_mode_changed = true;
                }
            }
        }

        if content_mode_changed {
            store_preferences(ui.ctx(), self.preferences);
        }

        // Handle inline rename commit.
        if tree_outcome.rename_finished {
            if let Some((world_id, name_buf)) = self.renaming_world.take() {
                let trimmed = name_buf.trim();
                let current_name = project
                    .world(world_id)
                    .map(|world| world.name.as_str())
                    .unwrap_or("");
                if !trimmed.is_empty() && trimmed != current_name {
                    actions.exec(RenameWorldCommand::new(world_id, trimmed.to_string()));
                    actions.status(format!("Renamed world to {trimmed}"));
                }
            }
        }

        // Kebab request from a world row.
        if let Some((world_id, pos)) = tree_outcome.kebab_request {
            let is_renaming = self
                .renaming_world
                .as_ref()
                .is_some_and(|(id, _)| *id == world_id);
            if !is_renaming {
                self.context_menu = Some((AssetNode::World(world_id), pos));
            }
        }

        // Content area secondary-click request.
        if let Some((node, pos)) = content_outcome.context_request.take() {
            self.context_menu = Some((node, pos));
        }

        // Opening folders in Split view requires left double-click when configured.
        let open_folder_event = if explorer_cfg.double_click_to_open_folders {
            ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            })
        } else {
            ui.input(|i| i.pointer.primary_clicked())
        };
        if open_folder_event {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if let Some((node, _)) = tree_outcome
                    .node_rows
                    .iter()
                    .rev()
                    .find(|(n, rect)| n.is_dir() && rect.contains(pos))
                {
                    self.content_container = Some(node.clone());
                }
            }
        }

        // Manual tree node / world row secondary-click detection.
        if ui.input(|i| i.pointer.secondary_clicked()) && self.context_menu.is_none() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if let Some((node, _)) = tree_outcome
                    .node_rows
                    .iter()
                    .rev()
                    .find(|(_, rect)| rect.contains(pos))
                {
                    let is_renaming = matches!(node, AssetNode::World(world_id)
                        if self.renaming_world.as_ref().is_some_and(|(id, _)| id == world_id));
                    if !is_renaming {
                        self.context_menu = Some((node.clone(), pos));
                    }
                } else if ui.max_rect().contains(pos) {
                    let selected_node = self.tree_state.selected().last().cloned();
                    let container = container_for(project, selected_node.as_ref());
                    self.context_menu = Some((container, pos));
                }
            }
        }

        // World drag/drop reorder.
        if let Some(order) = tree_outcome.world_reorder.take() {
            actions.exec(ReorderWorldsCommand::new(order));
        }

        // Selection sync from the tree, then content single-click selection.
        self.selected_doc = self
            .tree_state
            .selected()
            .last()
            .and_then(AssetNode::doc_kind);
        if let Some(node) = content_outcome.clicked.take() {
            self.selected_doc = node.doc_kind();
            self.tree_state.set_one_selected(node);
        }

        // Activation from either tree double-click/Enter or content double-click.
        let activation = tree_outcome
            .activated
            .take()
            .or_else(|| content_outcome.activated.take());
        if let Some(node) = activation {
            self.activate_node(&node, project, &mut actions);
        }

        // Persist per-project closed directories when they changed.
        let closed = ProjectExplorerState::collect_closed(project, &self.tree_state);
        if closed != self.stored_closed_nodes {
            store_project_state(
                ui.ctx(),
                project,
                &ProjectExplorerState {
                    closed_nodes: closed.clone(),
                },
            );
            self.stored_closed_nodes = closed;
        }

        let menu_preexisting =
            self.context_menu.is_some() && self.context_menu == previous_context_menu;
        self.render_context_menu(ui, &mut actions, project, &t, menu_preexisting);

        // Apply deferred actions to EditorCtx.
        for event in actions.events {
            cx.emit(event);
        }
        for cmd in actions.commands {
            cx.exec_boxed(cmd);
        }
        if let Some(msg) = actions.status {
            cx.status(msg);
        }
    }
}
