use super::*;
use crate::fields::FieldValue;
use crate::layer::LayerData;
use crate::project::Project;
    use crate::defs::{EntityDef, LayerDef};
    use crate::layer::{EntityInstance, LayerInstance, LayerKind};
    use crate::level::Level;
    use crate::world::World;
    use glam::UVec2;

    fn sample_project() -> Project {
        let mut p = Project::new("Test");
        let e_def = EntityDef::new(EntityDefId(1), "Player");
        p.defs.entities.push(e_def);
        p.defs
            .layers
            .push(LayerDef::new(LayerDefId(1), "Entities", LayerKind::Entities));

        let mut w1 = World::new(WorldId(1), "Overworld");
        let mut l1 = Level::new(LevelId(1), "Stage 1", UVec2::new(256, 256));
        let mut ent = EntityInstance {
            id: EntityId(10),
            def_id: EntityDefId(1),
            iid: crate::iid::Iid::nil(),
            pos_px: glam::IVec2::ZERO,
            size_px: UVec2::new(16, 16),
            fields: crate::fields::FieldValues::new(),
            flip_x: false,
            flip_y: false,
            rotation: 0.0,
        };
        ent.fields.set("dialogue".to_string(), FieldValue::String("Hello Hero".to_string()));
        l1.layers
            .push(LayerInstance::new(LayerDefId(1), LayerData::Entities(vec![ent])));
        w1.levels.push(l1);
        p.worlds.push(w1);

        let mut w2 = World::new(WorldId(2), "Dungeon");
        let l2 = Level::new(LevelId(2), "Stage 2", UVec2::new(256, 256));
        w2.levels.push(l2);
        p.worlds.push(w2);
        p
    }

    #[test]
    fn prioritizes_active_level_and_world() {
        let p = sample_project();
        let hits = search_project(
            &p,
            "stage",
            &SearchOptions {
                scope: SearchScope::LevelsAndWorlds,
                active_level: Some(LevelId(2)),
                active_world: Some(WorldId(2)),
                prioritize_active_context: true,
                ..Default::default()
            },
        );
        assert_eq!(hits.len(), 2);
        assert!(matches!(hits[0].kind, SearchHitKind::Level { level_id: LevelId(2), .. }));
    }

    #[test]
    fn respects_include_field_values_setting() {
        let p = sample_project();
        let with_fields = search_project(
            &p,
            "hero",
            &SearchOptions {
                include_field_values: true,
                ..Default::default()
            },
        );
        assert_eq!(with_fields.len(), 1);
        assert!(matches!(
            with_fields[0].kind,
            SearchHitKind::EntityInstance {
                entity_id: EntityId(10),
                ..
            }
        ));

        let without_fields = search_project(
            &p,
            "hero",
            &SearchOptions {
                include_field_values: false,
                ..Default::default()
            },
        );
        assert!(without_fields.is_empty());
    }

    #[test]
    fn prefix_filters_restrict_results() {
        let p = sample_project();
        let levels = search_project(&p, "#stage", &SearchOptions::default());
        assert!(levels
            .iter()
            .all(|h| matches!(h.kind, SearchHitKind::World(_) | SearchHitKind::Level { .. })));

        let entities = search_project(&p, "@player", &SearchOptions::default());
        assert!(entities
            .iter()
            .all(|h| matches!(h.kind, SearchHitKind::EntityInstance { .. })));
    }
