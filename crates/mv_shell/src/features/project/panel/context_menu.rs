//! Context menu definitions and rendering for ProjectPanel.

use egui::{Id, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::command::DocKind;
use mv_core::commands::{AddLevelCommand, AddWorldCommand, RemoveLevelCommand, RemoveWorldCommand};
use mv_core::id::LevelId;
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_core::id::WorldId;
use mv_ui_api::EditorEvent;
use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};
use super::super::model::{AssetCategory, AssetNode};
use super::{ActionQueue, ProjectPanel};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ExplorerMenuAction {
    OpenNode,
    OpenFolder,
    AddWorld,
    AddLevel,
    ImportLevel,
    RenameWorld,
    DeleteWorld,
    DeleteLevel,
    EditLevelFields,
}

fn menu_items_for_node(node: &AssetNode) -> Vec<MenuItem<ExplorerMenuAction>> {
    match node {
        AssetNode::Root => vec![MenuItem::action(
            ExplorerMenuAction::AddWorld,
            "Add World",
            Icon::Add,
        )],
        AssetNode::Category(AssetCategory::Worlds) => vec![
            MenuItem::action(ExplorerMenuAction::OpenFolder, "Open Folder", Icon::Folder),
            MenuItem::separator(),
            MenuItem::action(ExplorerMenuAction::AddWorld, "Add World", Icon::Add),
        ],
        AssetNode::Category(_) => vec![MenuItem::action(
            ExplorerMenuAction::OpenFolder,
            "Open Folder",
            Icon::Folder,
        )],
        AssetNode::World(_) => vec![
            MenuItem::action(ExplorerMenuAction::OpenNode, "Open World Tab", Icon::World),
            MenuItem::action(ExplorerMenuAction::AddLevel, "Add Level", Icon::Add),
            MenuItem::action(
                ExplorerMenuAction::ImportLevel,
                "Import Level...",
                Icon::Import,
            ),
            MenuItem::action(
                ExplorerMenuAction::RenameWorld,
                "Rename World",
                Icon::Pencil,
            ),
            MenuItem::separator(),
            MenuItem::destructive(
                ExplorerMenuAction::DeleteWorld,
                "Delete World",
                Icon::Delete,
            ),
        ],
        AssetNode::Level { .. } => vec![
            MenuItem::action(ExplorerMenuAction::OpenNode, "Open Level", Icon::Level),
            MenuItem::separator(),
            MenuItem::destructive(
                ExplorerMenuAction::DeleteLevel,
                "Delete Level",
                Icon::Delete,
            ),
        ],
        AssetNode::EntityDef(_) => vec![MenuItem::action(
            ExplorerMenuAction::OpenNode,
            "Open Entity",
            Icon::Entity,
        )],
        AssetNode::EnumDef(_) => vec![MenuItem::action(
            ExplorerMenuAction::OpenNode,
            "Open Enum",
            Icon::Enum,
        )],
        AssetNode::TilesetDef(_) => vec![MenuItem::action(
            ExplorerMenuAction::OpenNode,
            "Open Tileset",
            Icon::Tileset,
        )],
        AssetNode::LayerDef(_) => vec![MenuItem::action(
            ExplorerMenuAction::OpenNode,
            "Open Layer",
            Icon::Layer,
        )],
        AssetNode::LevelField(_) => vec![MenuItem::action(
            ExplorerMenuAction::EditLevelFields,
            "Edit Level Fields",
            Icon::Sliders,
        )],
    }
}

/// Internal action queue to defer event and command emissions during UI rendering,

impl ProjectPanel {
    pub(super) 
fn render_context_menu(
        &mut self,
        ui: &mut Ui,
        actions: &mut ActionQueue,
        project: &Project,
        t: &Tokens,
        menu_preexisting: bool,
    ) {
        let Some((target_node, pos)) = self.context_menu.clone() else {
            return;
        };

        let menu_items = menu_items_for_node(&target_node);
        let theme = ContextMenuTheme::default();
        let menu_w = theme.compute_menu_width(ui.ctx(), &menu_items);
        let popup_id = Id::new(("project_explorer_context_menu", &target_node));
        let mut closed = false;
        let mut selected_action: Option<ExplorerMenuAction> = None;

        let area_resp = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                theme.frame(t).show(ui, |ui| {
                    if let Some(action) =
                        show_context_menu_contents(ui, &theme, t, menu_w, &menu_items)
                    {
                        selected_action = Some(action);
                        closed = true;
                    }
                });
            });

        if menu_preexisting {
            if let Some(pointer_pos) = ui.input(|i| i.pointer.interact_pos()) {
                if ui.input(|i| i.pointer.any_pressed())
                    && !area_resp.response.rect.contains(pointer_pos)
                {
                    closed = true;
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            closed = true;
        }

        if closed {
            self.context_menu = None;
        }

        if let Some(action) = selected_action {
            match action {
                ExplorerMenuAction::OpenNode => {
                    if let AssetNode::World(world_id) = target_node {
                        if let Some(world) = project.world(world_id) {
                            self.selected_doc = Some(DocKind::World(world_id));
                            self.tree_state.set_one_selected(target_node.clone());
                            actions.emit(EditorEvent::OpenDocument(DocKind::World(world_id)));
                            actions.status(format!("Opened world {}", world.name));
                        }
                    } else {
                        self.activate_node(&target_node, project, actions);
                    }
                }
                ExplorerMenuAction::OpenFolder => {
                    self.tree_state.set_one_selected(target_node.clone());
                    self.tree_state.set_openness(target_node.clone(), true);
                    self.content_container = Some(target_node);
                }
                ExplorerMenuAction::AddWorld => {
                    let next_id = project.worlds.iter().map(|w| w.id.0).max().unwrap_or(0) + 1;
                    let new_world_name = format!("World_{next_id}");
                    let cmd = AddWorldCommand::new(World::new(WorldId(next_id), new_world_name));
                    actions.exec(cmd);
                    actions.status(format!("Added World_{next_id}"));
                }
                ExplorerMenuAction::AddLevel => {
                    if let AssetNode::World(world_id) = target_node {
                        let next_id = project
                            .worlds
                            .iter()
                            .flat_map(|world| &world.levels)
                            .map(|level| level.id.0)
                            .max()
                            .unwrap_or(0)
                            + 1;
                        let level_name = project
                            .world(world_id)
                            .map(|w| w.next_level_name())
                            .unwrap_or_else(|| "Level_1".to_string());
                        let level =
                            Level::new(LevelId(next_id), level_name, glam::UVec2::new(32, 32));
                        actions.exec(AddLevelCommand::new(world_id, level));
                    }
                }
                ExplorerMenuAction::ImportLevel => {
                    if let AssetNode::World(world_id) = target_node {
                        actions.emit(EditorEvent::ImportLevel {
                            world_id,
                            world_pos: None,
                        });
                    }
                }
                ExplorerMenuAction::RenameWorld => {
                    if let AssetNode::World(world_id) = target_node {
                        if let Some(world) = project.world(world_id) {
                            self.renaming_world = Some((world_id, world.name.clone()));
                        }
                    }
                }
                ExplorerMenuAction::DeleteWorld => {
                    if let AssetNode::World(world_id) = target_node {
                        actions.exec(RemoveWorldCommand::new(world_id));
                    }
                }
                ExplorerMenuAction::DeleteLevel => {
                    if let AssetNode::Level { world_id, level_id } = target_node {
                        actions.exec(RemoveLevelCommand::new(world_id, level_id));
                    }
                }
                ExplorerMenuAction::EditLevelFields => {
                    self.tree_state.set_one_selected(target_node);
                    actions.emit(EditorEvent::OpenLevelCustomFieldsModal);
                    actions.status("Opened level fields");
                }
            }
        }
    }
}
