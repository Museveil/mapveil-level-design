//! Core inspector panel layout and IID tests.

use egui::{Context, Shape};
use glam::UVec2;
use mv_core::command::UndoStack;
use mv_core::defs::LayerDef;
use mv_core::id::{EntityId, LayerDefId, LevelId, WorldId};
use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::assets::NoopAssetService;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::selection::Selection;
use mv_ui_api::session::SessionState;
use mv_ui_api::view::PanelView;

use super::world::world_tag_pool;
use super::InspectorPanel;

pub(super) const LEVEL: LevelId = LevelId(1);
pub(super) const LAYER: LayerDefId = LayerDefId(1);
pub(super) const WORLD: WorldId = WorldId(1);

pub(super) fn fixture() -> Project {
    let mut project = Project::new("Inspector");
    project.defs.layers.push(LayerDef::new(
        LAYER,
        "Entities",
        mv_core::layer::LayerKind::Entities,
    ));
    let mut level = Level::new(LEVEL, "Level_1", UVec2::new(256, 256));
    level
        .layers
        .push(LayerInstance::new(LAYER, LayerData::Entities(Vec::new())));
    let mut world = World::new(WORLD, "World_1");
    world.levels.push(level);
    project.worlds.push(world);
    project.ensure_iids();
    project
}

pub(super) fn render(project: &Project, session: &SessionState) -> String {
    let ctx = Context::default();
    render_with_ctx(&ctx, project, session)
}

fn render_with_ctx(ctx: &Context, project: &Project, session: &SessionState) -> String {
    let undo = UndoStack::new();
    let assets = NoopAssetService;
    let mut events = Vec::new();
    let mut pending = Vec::new();
    let mut panel = InspectorPanel::new();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(project, &undo, session, &mut events, &mut pending, &assets);
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    let mut text = String::new();
    fn walk(shape: &Shape, out: &mut String) {
        match shape {
            Shape::Text(t) => {
                out.push_str(t.galley.text());
                out.push('\n');
            }
            Shape::Vec(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            _ => {}
        }
    }
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut text);
    }
    text
}

#[test]
fn world_tag_pool_uses_project_tags_and_keeps_own_tags() {
    let mut project = fixture();
    project.defs.layers[0].tags.push("Tundra".to_string());
    // The world's own value must survive so a chip can still be removed.
    let pool = world_tag_pool(&project, &["tundra".to_string()], &[]);
    assert_eq!(pool, vec!["Tundra".to_string()]);
    // Nothing to pick from: the inspector disables both tag rows.
    assert!(world_tag_pool(&Project::new("Empty"), &[], &[]).is_empty());
}

#[test]
fn level_mode_shows_the_selected_layer_above_level_properties() {
    let project = fixture();
    let session = SessionState {
        active_level: Some(LEVEL),
        active_layer: Some(LAYER),
        ..Default::default()
    };

    let text = render(&project, &session);
    let layer_at = text
        .find("LAYER (LEVEL)")
        .unwrap_or_else(|| panic!("layer group missing:\n{text}"));
    let level_at = text
        .find("LEVEL PROPERTIES")
        .unwrap_or_else(|| panic!("level group missing:\n{text}"));
    assert!(layer_at < level_at, "selected layer must lead the panel");
    assert!(
        !text.contains("CUSTOM FIELDS"),
        "level fields must be hidden"
    );
}

#[test]
fn level_mode_falls_back_to_level_properties_without_a_layer() {
    let project = fixture();
    let session = SessionState {
        active_level: Some(LEVEL),
        ..Default::default()
    };

    let text = render(&project, &session);
    assert!(
        text.contains("LEVEL PROPERTIES"),
        "level group missing:\n{text}"
    );
    assert!(
        !text.contains("LAYER (LEVEL)"),
        "no layer selected, so no layer group:\n{text}"
    );
    assert!(
        !text.contains("CUSTOM FIELDS"),
        "level fields must be hidden"
    );
}

/// A selection made in another level tab must not blank the panel: the entity
/// section would match the ids, render nothing, and leave no fallback.
#[test]
fn stale_entity_selection_falls_through_to_layer_properties() {
    let mut project = fixture();
    let level = &mut project.worlds[0].levels[0];
    for layer in level.layers.iter_mut() {
        if layer.def_id == LAYER {
            layer.data = LayerData::Entities(vec![EntityInstance {
                id: EntityId(7),
                ..Default::default()
            }]);
        }
    }
    let session = SessionState {
        active_level: Some(LEVEL),
        active_layer: Some(LAYER),
        selection: Selection::Entities(vec![EntityId(99)]),
        ..Default::default()
    };

    let text = render(&project, &session);
    assert!(
        text.contains("LAYER (LEVEL)"),
        "layer group must still render:\n{text}"
    );
    assert!(
        text.contains("LEVEL PROPERTIES"),
        "level group must still render:\n{text}"
    );
}

#[test]
fn world_mode_shows_world_and_selected_level() {
    let project = fixture();
    let session = SessionState {
        active_world_mode: Some(WORLD),
        active_level: Some(LEVEL),
        ..Default::default()
    };

    let text = render(&project, &session);
    assert!(
        text.contains("WORLD SETTINGS"),
        "world group missing:\n{text}"
    );
    assert!(
        text.contains("LEVEL PROPERTIES"),
        "level group missing:\n{text}"
    );
    assert!(
        text.contains("CUSTOM FIELDS"),
        "level fields should stay reachable"
    );
}

#[test]
fn inspector_shows_real_world_and_level_iids_with_copy() {
    let project = fixture();
    let world_iid = project.world(WORLD).expect("world").iid.to_string();
    let level_iid = project.level(LEVEL).expect("level").iid.to_string();
    assert!(project.world(WORLD).expect("world").iid.is_valid());
    assert!(project.level(LEVEL).expect("level").iid.is_valid());

    let session = SessionState {
        active_world_mode: Some(WORLD),
        active_level: Some(LEVEL),
        ..Default::default()
    };
    let text = render(&project, &session);
    assert!(
        text.contains(&world_iid),
        "world IID missing from inspector:\n{text}"
    );
    assert!(
        text.contains(&level_iid),
        "level IID missing from inspector:\n{text}"
    );
    assert!(!text.contains("world-1"), "fake world id must be gone");
    assert!(!text.contains("level-1"), "fake level id must be gone");
    assert!(
        text.matches("Copy").count() >= 2,
        "world and level IID rows need Copy buttons:\n{text}"
    );
}

#[test]
fn inspector_shows_real_layer_iid_with_copy() {
    let project = fixture();
    let layer_iid = project
        .level(LEVEL)
        .and_then(|level| level.layer(LAYER))
        .expect("layer instance")
        .iid
        .to_string();
    assert!(project.level(LEVEL).expect("level").iid.is_valid());
    assert!(
        project
            .level(LEVEL)
            .and_then(|level| level.layer(LAYER))
            .is_some_and(|layer| layer.iid.is_valid()),
        "fixture layer must have a valid IID"
    );
    let session = SessionState {
        active_level: Some(LEVEL),
        active_layer: Some(LAYER),
        ..Default::default()
    };
    let text = render(&project, &session);
    assert!(
        text.contains(&layer_iid),
        "layer IID missing from inspector:\n{text}"
    );
    assert!(
        text.matches("Copy").count() >= 2,
        "layer and level IID rows need Copy buttons:\n{text}"
    );
}

#[test]
fn layer_collapse_persists_across_layers_and_auto_rules_is_independent() {
    let mut project = fixture();
    let auto_layer_id = LayerDefId(2);
    let mut auto_layer = LayerDef::new(auto_layer_id, "Props", mv_core::layer::LayerKind::Auto);
    auto_layer.tileset_id = Some(mv_core::id::TilesetDefId(1));
    auto_layer
        .auto_rule_groups
        .push(mv_core::auto_rules::AutoLayerRuleGroup {
            id: mv_core::id::AutoRuleGroupId(1),
            name: "Ceiling".to_string(),
            ..Default::default()
        });
    project.defs.layers.push(auto_layer);
    project.worlds[0]
        .levels
        .push(Level::new(LevelId(2), "Level_2", UVec2::new(128, 128)));
    project.worlds[0].levels[0]
        .layers
        .push(LayerInstance::new(auto_layer_id, LayerData::Auto));
    project.worlds[0].levels[1]
        .layers
        .push(LayerInstance::new(auto_layer_id, LayerData::Auto));
    project.ensure_iids();

    let ctx = Context::default();
    ctx.data_mut(|d| {
        d.insert_persisted(egui::Id::new("inspector_layer_inst_grp"), true);
        d.insert_persisted(egui::Id::new("inspector_level_grp"), true);
    });

    // Switch to another layer and another level: both groups must stay collapsed,
    // while the split AUTO RULES group remains expanded independently.
    let session = SessionState {
        active_level: Some(LevelId(2)),
        active_layer: Some(auto_layer_id),
        ..Default::default()
    };
    let text = render_with_ctx(&ctx, &project, &session);
    assert!(
        text.contains("LAYER (LEVEL)"),
        "layer header missing:\n{text}"
    );
    assert!(
        !text.contains("GRID SIZE"),
        "collapsed layer body must stay hidden across layer/level switches:\n{text}"
    );
    assert!(
        text.contains("AUTO RULES"),
        "AUTO RULES must be its own collapsible group:\n{text}"
    );
    assert!(
        text.contains("RANDOMIZE"),
        "AUTO RULES must stay expanded independently of LAYER (LEVEL):\n{text}"
    );
    assert!(
        !text.contains("BACKGROUND"),
        "collapsed level properties body must stay hidden across level switches:\n{text}"
    );
}
