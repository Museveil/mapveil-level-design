//! Node activation handlers for `ProjectPanel`.

use mv_core::command::DocKind;
use mv_core::project::Project;
use mv_ui_api::EditorEvent;

use super::super::model::AssetNode;
use super::{ActionQueue, ProjectPanel};

impl ProjectPanel {
    pub(super) fn activate_node(
        &mut self,
        node: &AssetNode,
        project: &Project,
        actions: &mut ActionQueue,
    ) {
        match node {
            AssetNode::Root | AssetNode::Category(_) => {
                self.tree_state.set_one_selected(node.clone());
                self.tree_state.set_openness(node.clone(), true);
                self.content_container = Some(node.clone());
            }
            AssetNode::World(world_id) => {
                if project.world(*world_id).is_none() {
                    return;
                }
                self.tree_state.set_one_selected(node.clone());
                let is_open = self.tree_state.is_open(node).unwrap_or(true);
                self.tree_state.set_openness(node.clone(), !is_open);
                self.content_container = Some(node.clone());
            }
            AssetNode::Level { world_id, level_id } => {
                let Some(level) = project
                    .world(*world_id)
                    .and_then(|world| world.level(*level_id))
                else {
                    return;
                };
                self.selected_doc = Some(DocKind::IsolatedLevel(*level_id));
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenDocument(DocKind::IsolatedLevel(*level_id)));
                actions.status(format!("Opened level {}", level.name));
            }
            AssetNode::EntityDef(id) => {
                let Some(def) = project.defs.entity(*id) else {
                    return;
                };
                self.selected_doc = Some(DocKind::EntityDef(*id));
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenDocument(DocKind::EntityDef(*id)));
                actions.status(format!("Opened entity {}", def.name));
            }
            AssetNode::EnumDef(id) => {
                let Some(def) = project.defs.enum_def(*id) else {
                    return;
                };
                self.selected_doc = Some(DocKind::EnumDef(*id));
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenDocument(DocKind::EnumDef(*id)));
                actions.status(format!("Opened enum {}", def.name));
            }
            AssetNode::TilesetDef(id) => {
                let Some(def) = project.defs.tileset(*id) else {
                    return;
                };
                self.selected_doc = Some(DocKind::TilesetDef(*id));
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenDocument(DocKind::TilesetDef(*id)));
                actions.status(format!("Opened tileset {}", def.name));
            }
            AssetNode::LayerDef(id) => {
                let Some(def) = project.defs.layer(*id) else {
                    return;
                };
                self.selected_doc = Some(DocKind::LayerDef(*id));
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenDocument(DocKind::LayerDef(*id)));
                actions.status(format!("Opened layer {}", def.name));
            }
            AssetNode::LevelField(_) => {
                self.tree_state.set_one_selected(node.clone());
                actions.emit(EditorEvent::OpenLevelCustomFieldsModal);
                actions.status("Opened level fields");
            }
        }
    }
}
