use super::*;
use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::id::{IdGenerator, LayerDefId, LevelId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
    use glam::UVec2;
    use mv_core::defs::IntGridValueDef;
use mv_core::grid::Grid;

    fn setup_test_project_with_layers() -> (Project, LayerDefId, LevelId, IdGenerator) {
        let mut gen = IdGenerator::new();
        let layer_def_id = gen.next_layer_def_id();
        let layer_def = LayerDef {
            id: layer_def_id,
            name: "Collisions".to_string(),
            kind: LayerKind::IntGrid,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: vec![IntGridValueDef {
                value: 1,
                name: "Solid".to_string(),
                color: [255, 0, 0, 255],
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut project = Project::new("Layer Test");
        project.defs.layers.push(layer_def);

        let world_id = gen.next_world_id();
        let level_id = gen.next_level_id();
        let mut level = Level::new(level_id, "Level_0".to_string(), UVec2::new(64, 64));

        let instance = LayerInstance::new(layer_def_id, LayerData::IntGrid(Grid::new(4, 4, 0)));
        level.layers.push(instance);

        let mut world = World::new(world_id, "World_0".to_string());
        world.levels.push(level);
        project.worlds.push(world);

        (project, layer_def_id, level_id, gen)
    }

    #[test]
    fn test_add_layer_def_command_apply_and_revert() {
        let (mut project, existing_id, level_id, mut gen) = setup_test_project_with_layers();
        let new_id = gen.next_layer_def_id();
        let new_def = LayerDef {
            id: new_id,
            name: "Tiles Layer".to_string(),
            kind: LayerKind::Tiles,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: Vec::new(),
            ..Default::default()
        };

        let mut cmd = AddLayerDefCommand::new(new_def.clone());
        assert_eq!(cmd.focus(), Some(DocKind::LayerDef(new_id)));

        // Apply
        cmd.apply(&mut project).expect("apply should succeed");
        assert_eq!(project.defs.layers.len(), 2);
        assert_eq!(project.defs.layer(new_id), Some(&new_def));

        // Instance in level must also be created
        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 2);
        assert_eq!(level.layers[1].def_id, new_id);

        // Revert
        cmd.revert(&mut project);
        assert_eq!(project.defs.layers.len(), 1);
        assert!(project.defs.layer(new_id).is_none());
        assert!(project.defs.layer(existing_id).is_some());

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 1);
        assert_eq!(level.layers[0].def_id, existing_id);
    }

    #[test]
    fn test_update_layer_def_command_apply_revert_merge() {
        let (mut project, layer_id, _, _) = setup_test_project_with_layers();
        let mut updated = project.defs.layer(layer_id).unwrap().clone();
        updated.name = "Collisions Renamed".to_string();

        let mut cmd1 = UpdateLayerDefCommand::new(updated.clone());
        cmd1.apply(&mut project).expect("apply should succeed");
        assert_eq!(
            project.defs.layer(layer_id).unwrap().name,
            "Collisions Renamed"
        );

        // Merge with consecutive edit
        let mut updated2 = updated.clone();
        updated2.name = "Collisions Final".to_string();
        let cmd2 = UpdateLayerDefCommand::new(updated2);

        assert!(cmd1.merge(&cmd2));
        assert_eq!(cmd1.updated().name, "Collisions Final");

        cmd1.revert(&mut project);
        assert_eq!(project.defs.layer(layer_id).unwrap().name, "Collisions");
    }

    #[test]
    fn test_remove_layer_def_command_cascade_and_revert() {
        let (mut project, layer_id, level_id, _) = setup_test_project_with_layers();

        // Put some data in grid
        {
            let level = project.level_mut(level_id).unwrap();
            let layer = level.layer_mut(layer_id).unwrap();
            if let LayerData::IntGrid(ref mut g) = layer.data {
                g.set(0, 0, 1).unwrap();
            }
        }

        assert!(RemoveLayerDefCommand::has_data(&project, layer_id));

        // Non-cascade should fail
        let mut blocking_cmd = RemoveLayerDefCommand::with_cascade(layer_id, false);
        assert!(blocking_cmd.apply(&mut project).is_err());

        // Cascading remove
        let mut cascade_cmd = RemoveLayerDefCommand::new(layer_id);
        cascade_cmd
            .apply(&mut project)
            .expect("cascade apply should succeed");

        assert!(project.defs.layer(layer_id).is_none());
        assert!(project.defs.layers.is_empty());
        assert!(project.level(level_id).unwrap().layers.is_empty());

        // Revert
        cascade_cmd.revert(&mut project);
        assert!(project.defs.layer(layer_id).is_some());
        assert_eq!(project.defs.layers.len(), 1);

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 1);
        if let LayerData::IntGrid(ref g) = level.layers[0].data {
            assert_eq!(g.get(0, 0), Some(&1));
        } else {
            panic!("expected IntGrid layer data");
        }
    }

    #[test]
    fn test_reorder_layer_defs_command() {
        let (mut project, l1, level_id, mut gen) = setup_test_project_with_layers();
        let l2 = gen.next_layer_def_id();
        project.defs.layers.push(LayerDef {
            id: l2,
            name: "L2".to_string(),
            kind: LayerKind::Entities,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: Vec::new(),
            ..Default::default()
        });

        let level = project.level_mut(level_id).unwrap();
        level
            .layers
            .push(LayerInstance::new(l2, LayerData::Entities(Vec::new())));

        assert_eq!(project.defs.layers[0].id, l1);
        assert_eq!(project.defs.layers[1].id, l2);

        // Reorder l2 before l1
        let mut cmd = ReorderLayerDefsCommand::new(vec![l2, l1]);
        cmd.apply(&mut project).expect("apply should succeed");

        assert_eq!(project.defs.layers[0].id, l2);
        assert_eq!(project.defs.layers[1].id, l1);

        let level = project.level(level_id).unwrap();
        // Level render order stays independent from Layers workspace order.
        assert_eq!(level.layers[0].def_id, l1);
        assert_eq!(level.layers[1].def_id, l2);

        // Revert
        cmd.revert(&mut project);
        assert_eq!(project.defs.layers[0].id, l1);
        assert_eq!(project.defs.layers[1].id, l2);

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers[0].def_id, l1);
        assert_eq!(level.layers[1].def_id, l2);
    }

    #[test]
    fn test_reorder_level_layers_command_and_group_override() {
        let (mut project, l1, level_id, _) = setup_test_project_with_layers();
        let l2 = LayerDefId(4);
        let mut add_cmd = AddLayerDefCommand::new(LayerDef::new(l2, "Foreground", LayerKind::Tiles));
        add_cmd.apply(&mut project).expect("add layer should succeed");

        let mut cmd = ReorderLevelLayersCommand::new(level_id, vec![l2, l1])
            .with_group(l2, Some("Overlay".to_string()));
        cmd.apply(&mut project).expect("apply should succeed");

        // Defs order and ui_tags remain untouched.
        assert_eq!(project.defs.layers[0].id, l1);
        assert_eq!(project.defs.layers[1].id, l2);
        assert!(project.defs.layers[1].ui_tags.is_empty());

        // Level order and per-level group override updated.
        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers[0].def_id, l2);
        assert_eq!(level.layers[1].def_id, l1);
        assert_eq!(level.layers[0].ui_group.as_deref(), Some("Overlay"));

        // Revert restores both order and group override.
        cmd.revert(&mut project);
        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers[0].def_id, l1);
        assert_eq!(level.layers[1].def_id, l2);
        assert_eq!(level.layers[1].ui_group, None);
    }

    #[test]
    fn test_toggle_layer_visibility_command() {
        let (mut project, layer_id, level_id, _) = setup_test_project_with_layers();
        assert!(
            project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );

        let mut cmd = ToggleLayerVisibilityCommand::new(level_id, layer_id);
        cmd.apply(&mut project).expect("apply should succeed");
        assert!(
            !project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );

        cmd.revert(&mut project);
        assert!(
            project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );
    }

    #[test]
    fn test_add_layer_def_seeds_auto_rule_layer() {
        let (mut project, _, level_id, _) = setup_test_project_with_layers();
        let mut def = LayerDef::new(LayerDefId(99), "Props", LayerKind::Auto);
        def.auto_rule_groups
            .push(mv_core::auto_rules::AutoLayerRuleGroup::new(
                mv_core::id::AutoRuleGroupId(1),
                "Default",
            ));
        def.tileset_id = Some(mv_core::id::TilesetDefId(3));

        let mut cmd = AddLayerDefCommand::new(def);
        cmd.apply(&mut project).expect("apply should succeed");

        let seed = project
            .level(level_id)
            .and_then(|l| l.layer(LayerDefId(99)))
            .map(|inst| inst.auto_seed);
        assert!(matches!(seed, Some(s) if s != 0));
    }
