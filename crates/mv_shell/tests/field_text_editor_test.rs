//! Integration tests for the shared multi-line field text-editor modal.

use egui::{vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use glam::{IVec2, UVec2};
use mv_canvas::theme::{self, ThemeChoice};
use mv_core::defs::EntityDef;
use mv_core::fields::{FieldDef, FieldType, FieldValue, FieldValues};
use mv_core::id::{EntityDefId, EntityId, LayerDefId, LevelId, WorldId};
use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_shell::features::editor::field_text_editor::{
    render_field_text_editor, FieldTextEditorTarget,
};
use mv_shell::ShellApp;
use mv_ui_api::events::EditorEvent;

const LEVEL_ID: LevelId = LevelId(1);
const ENTITY_DEF_ID: EntityDefId = EntityDefId(1);

fn make_project() -> Project {
    let mut project = Project::new("Field Text Editor Test");

    let mut bio = FieldDef::new("bio", FieldType::Multilines);
    bio.default_value = Some(FieldValue::Multilines("default bio".into()));
    let mut notes = FieldDef::new("notes", FieldType::Array(Box::new(FieldType::Multilines)));
    notes.default_value = Some(FieldValue::Array(vec![
        FieldValue::Multilines("first".into()),
        FieldValue::Multilines("second".into()),
    ]));

    let mut def = EntityDef::new(ENTITY_DEF_ID, "Hero");
    def.fields = vec![bio, notes];
    project.defs.entities.push(def);

    let mut lore = FieldDef::new("lore", FieldType::Multilines);
    lore.default_value = Some(FieldValue::Multilines("default lore".into()));
    let mut level_tags = FieldDef::new(
        "lore_tags",
        FieldType::Array(Box::new(FieldType::Multilines)),
    );
    level_tags.default_value = Some(FieldValue::Array(vec![
        FieldValue::Multilines("def-lt-1".into()),
        FieldValue::Multilines("def-lt-2".into()),
    ]));
    project.defs.level_fields = vec![lore, level_tags];

    let mut level = Level::new(LEVEL_ID, "Level_0", UVec2::new(128, 128));
    level
        .fields
        .set("lore", FieldValue::Multilines("level lore".into()));
    level.fields.set(
        "lore_tags",
        FieldValue::Array(vec![
            FieldValue::Multilines("lt-one".into()),
            FieldValue::Multilines("lt-two".into()),
        ]),
    );

    let entity_one = EntityInstance {
        iid: Default::default(),
        id: EntityId::new(1),
        def_id: ENTITY_DEF_ID,
        pos_px: IVec2::new(16, 16),
        size_px: UVec2::splat(16),
        fields: {
            let mut values = FieldValues::new();
            values.set("bio", FieldValue::Multilines("hero one".into()));
            values.set(
                "notes",
                FieldValue::Array(vec![
                    FieldValue::Multilines("one-a".into()),
                    FieldValue::Multilines("one-b".into()),
                ]),
            );
            values
        },
        flip_x: false,
        flip_y: false,
        rotation: 0.0,
    };
    let entity_two = EntityInstance {
        iid: Default::default(),
        id: EntityId::new(2),
        def_id: ENTITY_DEF_ID,
        pos_px: IVec2::new(48, 16),
        size_px: UVec2::splat(16),
        fields: {
            let mut values = FieldValues::new();
            values.set("bio", FieldValue::Multilines("hero two".into()));
            values.set(
                "notes",
                FieldValue::Array(vec![
                    FieldValue::Multilines("two-a".into()),
                    FieldValue::Multilines("two-b".into()),
                ]),
            );
            values
        },
        flip_x: false,
        flip_y: false,
        rotation: 0.0,
    };
    level.layers.push(LayerInstance::new(
        LayerDefId::new(1),
        LayerData::Entities(vec![entity_one, entity_two]),
    ));

    let mut world = World::new(WorldId::new(1), "World");
    world.levels.push(level);
    project.worlds.push(world);
    project
}

fn setup_ctx() -> Context {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    ctx
}

fn full_rect() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))
}

fn dialog_frame(app: &mut ShellApp, ctx: &Context, events: Vec<Event>) -> egui::FullOutput {
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(full_rect()),
            events,
            ..Default::default()
        },
        |ui| {
            render_field_text_editor(app, ui.ctx());
        },
    );
    out.textures_delta.clear();
    out
}

fn find_text_rect(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<Rect> {
    fn walk(shape: &egui::Shape, needle: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == needle => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    shapes.iter().find_map(|s| walk(&s.shape, needle))
}

fn click_dialog_label(app: &mut ShellApp, ctx: &Context, label: &str) {
    // First frame of a freshly-created Area is a sizing pass (invisible), so
    // render a warm-up frame before looking for the button.
    let _ = dialog_frame(app, ctx, Vec::new());
    let out = dialog_frame(app, ctx, Vec::new());
    let rect = find_text_rect(&out.shapes, label)
        .unwrap_or_else(|| panic!("dialog label {label:?} must render"));
    let pos = rect.center();
    for pressed in [true, false] {
        dialog_frame(
            app,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

fn dispatch(app: &mut ShellApp, event: EditorEvent) {
    app.events.push(event);
    app.process_commands_and_events();
}

#[test]
fn entity_field_event_opens_dialog_and_save_updates_all_selected_entities() {
    let mut app = ShellApp::new(make_project());
    let ctx = setup_ctx();

    dispatch(
        &mut app,
        EditorEvent::OpenEntityFieldTextEditor {
            level_id: LEVEL_ID,
            entity_ids: vec![EntityId::new(1), EntityId::new(2)],
            field_name: "bio".into(),
            array_index: None,
        },
    );

    assert!(app.field_text_editor.is_open());
    assert!(app.field_text_editor.dialog.title.contains("bio"));
    assert_eq!(app.field_text_editor.dialog.text_buffer, "hero one");
    assert!(matches!(
        app.field_text_editor.target,
        Some(FieldTextEditorTarget::EntityField { .. })
    ));

    app.field_text_editor.dialog.text_buffer = "new\nbio\tline\\".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();

    assert!(!app.field_text_editor.is_open());
    for id in [EntityId::new(1), EntityId::new(2)] {
        let entity = app
            .project
            .level(LEVEL_ID)
            .and_then(|level| level.entity(id))
            .expect("entity exists");
        assert_eq!(
            entity.fields.get("bio"),
            Some(&FieldValue::Multilines("new\nbio\tline\\".into()))
        );
    }
}

#[test]
fn array_multiline_dialog_edits_only_the_targeted_element_and_delete_clears_it() {
    let mut app = ShellApp::new(make_project());
    let ctx = setup_ctx();

    dispatch(
        &mut app,
        EditorEvent::OpenEntityFieldTextEditor {
            level_id: LEVEL_ID,
            entity_ids: vec![EntityId::new(1)],
            field_name: "notes".into(),
            array_index: Some(1),
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "one-b");

    app.field_text_editor.dialog.text_buffer = "updated".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();

    assert_eq!(
        app.project
            .level(LEVEL_ID)
            .and_then(|level| level.entity(EntityId::new(1)))
            .and_then(|entity| entity.fields.get("notes")),
        Some(&FieldValue::Array(vec![
            FieldValue::Multilines("one-a".into()),
            FieldValue::Multilines("updated".into()),
        ]))
    );

    dispatch(
        &mut app,
        EditorEvent::OpenEntityFieldTextEditor {
            level_id: LEVEL_ID,
            entity_ids: vec![EntityId::new(1)],
            field_name: "notes".into(),
            array_index: Some(0),
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "one-a");

    click_dialog_label(&mut app, &ctx, "Delete");
    app.process_commands_and_events();

    assert!(!app.field_text_editor.is_open());
    assert_eq!(
        app.project
            .level(LEVEL_ID)
            .and_then(|level| level.entity(EntityId::new(1)))
            .and_then(|entity| entity.fields.get("notes")),
        Some(&FieldValue::Array(vec![
            FieldValue::Multilines(String::new()),
            FieldValue::Multilines("updated".into()),
        ]))
    );
}

#[test]
fn escape_cancels_without_mutating_the_project() {
    let mut app = ShellApp::new(make_project());
    let ctx = setup_ctx();
    let before = app.project.clone();

    dispatch(
        &mut app,
        EditorEvent::OpenEntityFieldTextEditor {
            level_id: LEVEL_ID,
            entity_ids: vec![EntityId::new(1)],
            field_name: "bio".into(),
            array_index: None,
        },
    );
    assert!(app.field_text_editor.is_open());
    app.field_text_editor.dialog.text_buffer = "discard me".into();

    dialog_frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    app.process_commands_and_events();

    assert!(!app.field_text_editor.is_open());
    assert_eq!(app.project, before);
}

#[test]
fn level_field_and_default_events_apply_to_values_and_arrays() {
    let mut app = ShellApp::new(make_project());
    let ctx = setup_ctx();

    // Level field scalar value.
    dispatch(
        &mut app,
        EditorEvent::OpenLevelFieldTextEditor {
            level_id: LEVEL_ID,
            field_name: "lore".into(),
            array_index: None,
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "level lore");
    app.field_text_editor.dialog.text_buffer = "edited level lore".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();
    assert_eq!(
        app.project
            .level(LEVEL_ID)
            .and_then(|level| level.fields.get("lore")),
        Some(&FieldValue::Multilines("edited level lore".into()))
    );

    // Level field array element.
    dispatch(
        &mut app,
        EditorEvent::OpenLevelFieldTextEditor {
            level_id: LEVEL_ID,
            field_name: "lore_tags".into(),
            array_index: Some(1),
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "lt-two");
    app.field_text_editor.dialog.text_buffer = "lt-updated".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();
    assert_eq!(
        app.project
            .level(LEVEL_ID)
            .and_then(|level| level.fields.get("lore_tags")),
        Some(&FieldValue::Array(vec![
            FieldValue::Multilines("lt-one".into()),
            FieldValue::Multilines("lt-updated".into()),
        ]))
    );

    // Entity-definition field default, array element.
    dispatch(
        &mut app,
        EditorEvent::OpenEntityDefFieldDefaultTextEditor {
            entity_def_id: ENTITY_DEF_ID,
            field_name: "notes".into(),
            array_index: Some(0),
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "first");
    app.field_text_editor.dialog.text_buffer = "first-updated".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();
    let notes_default = &app
        .project
        .defs
        .entity(ENTITY_DEF_ID)
        .and_then(|def| def.field_def("notes"))
        .and_then(|field| field.default_value.clone());
    assert_eq!(
        notes_default,
        &Some(FieldValue::Array(vec![
            FieldValue::Multilines("first-updated".into()),
            FieldValue::Multilines("second".into()),
        ]))
    );

    // Level-field default, scalar.
    dispatch(
        &mut app,
        EditorEvent::OpenLevelFieldDefDefaultTextEditor {
            field_name: "lore".into(),
            array_index: None,
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "default lore");
    app.field_text_editor.dialog.text_buffer = "default lore updated".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();
    let lore_default = &app
        .project
        .defs
        .level_fields
        .iter()
        .find(|field| field.name == "lore")
        .and_then(|field| field.default_value.clone());
    assert_eq!(
        lore_default,
        &Some(FieldValue::Multilines("default lore updated".into()))
    );

    // Level-field default, array element.
    dispatch(
        &mut app,
        EditorEvent::OpenLevelFieldDefDefaultTextEditor {
            field_name: "lore_tags".into(),
            array_index: Some(1),
        },
    );
    assert_eq!(app.field_text_editor.dialog.text_buffer, "def-lt-2");
    app.field_text_editor.dialog.text_buffer = "def-lt-2 updated".into();
    click_dialog_label(&mut app, &ctx, "Save");
    app.process_commands_and_events();
    let tags_default = &app
        .project
        .defs
        .level_fields
        .iter()
        .find(|field| field.name == "lore_tags")
        .and_then(|field| field.default_value.clone());
    assert_eq!(
        tags_default,
        &Some(FieldValue::Array(vec![
            FieldValue::Multilines("def-lt-1".into()),
            FieldValue::Multilines("def-lt-2 updated".into()),
        ]))
    );
}
