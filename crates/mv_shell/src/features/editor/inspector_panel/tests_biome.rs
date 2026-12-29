//! Inspector biome selection and tile-badge tests.

use egui::{vec2, Context, Event, PointerButton, Pos2, RawInput, Rect, Shape};
use glam::UVec2;
use mv_core::command::{Command, UndoStack};
use mv_core::defs::{EnumDef, EnumValueDef};
use mv_core::id::EnumDefId;
use mv_core::project::Project;
use mv_feature_world::{UpdateLevelPropertiesCommand, UpdateWorldPropertiesCommand};
use mv_ui_api::assets::NoopAssetService;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::session::SessionState;
use mv_ui_api::view::PanelView;

use super::level::paint_biome_value_badge;
use super::tests::{fixture, render, LEVEL, WORLD};
use super::InspectorPanel;

type FrameTexts = Vec<(String, Rect)>;
type PendingCommands = Vec<Box<dyn Command>>;

#[test]
fn world_biome_enum_and_level_biome_are_selected_in_inspector() {
    let mut project = fixture();
    let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
    biomes.values.push(EnumValueDef {
        id: "Tundra".to_string(),
        name: "Tundra".to_string(),
        color: [120, 180, 240, 255],
        tile: None,
    });
    project.defs.enums.push(biomes);

    let session = SessionState {
        active_world_mode: Some(WORLD),
        active_level: Some(LEVEL),
        ..Default::default()
    };
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(420.0, 2400.0));

    fn frame(
        ctx: &Context,
        screen: Rect,
        project: &Project,
        session: &SessionState,
        events: Vec<Event>,
    ) -> (FrameTexts, PendingCommands) {
        let undo = UndoStack::new();
        let assets = NoopAssetService;
        let mut editor_events = Vec::new();
        let mut pending: PendingCommands = Vec::new();
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ui| {
                let mut cx = EditorCtx::new(
                    project,
                    &undo,
                    session,
                    &mut editor_events,
                    &mut pending,
                    &assets,
                );
                let mut panel = InspectorPanel::new();
                panel.ui(ui, &mut cx);
            },
        );
        output.textures_delta.clear();
        fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Text(t) => out.push((
                    t.galley.text().to_string(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                Shape::Vec(items) => {
                    for item in items {
                        walk(item, out);
                    }
                }
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts);
        }
        (texts, pending)
    }

    fn click(
        ctx: &Context,
        screen: Rect,
        project: &Project,
        session: &SessionState,
        needle: &str,
        prior_frames: usize,
    ) -> PendingCommands {
        let mut pending = Vec::new();
        let mut texts = Vec::new();
        for _ in 0..prior_frames {
            (texts, pending) = frame(ctx, screen, project, session, Vec::new());
        }
        if prior_frames == 0 {
            (texts, pending) = frame(ctx, screen, project, session, Vec::new());
        }
        let pos = texts
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| {
                panic!(
                    "missing '{}' in inspector texts: {:?}",
                    needle,
                    texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
                )
            });
        for pressed in [true, false] {
            let events = vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ];
            (_, pending) = frame(ctx, screen, project, session, events);
        }
        pending
    }

    let ctx = Context::default();
    let (texts, _) = frame(&ctx, screen, &project, &session, Vec::new());
    assert!(
        texts.iter().any(|(t, _)| t == "No biome enum"),
        "World Settings must show a Biome enum combo: {texts:?}"
    );

    let _pending = click(&ctx, screen, &project, &session, "No biome enum", 0);
    let (opened, _) = frame(&ctx, screen, &project, &session, Vec::new());
    assert!(
        opened.iter().any(|(t, _)| t == "WorldBiomes"),
        "World Settings Biome combo must list project Enums: {opened:?}"
    );

    let mut pending = click(&ctx, screen, &project, &session, "WorldBiomes", 1);
    let mut cmd = pending
        .pop()
        .expect("world biome selection must queue a command");
    assert_eq!(
        cmd.as_any()
            .downcast_ref::<UpdateWorldPropertiesCommand>()
            .expect("world settings command")
            .biome_enum_id,
        Some(EnumDefId(77))
    );
    cmd.apply(&mut project).expect("apply world biome enum");

    let ctx = Context::default();
    let (texts, _) = frame(&ctx, screen, &project, &session, Vec::new());
    assert!(
        texts.iter().any(|(t, _)| t == "WorldBiomes"),
        "World Settings must display the selected enum: {texts:?}"
    );
    assert!(
        texts.iter().any(|(t, _)| t == "No biome"),
        "Level Properties must show the biome value combo: {texts:?}"
    );

    let _pending = click(&ctx, screen, &project, &session, "No biome", 0);
    let (opened, _) = frame(&ctx, screen, &project, &session, Vec::new());
    assert!(
        opened.iter().any(|(t, _)| t == "Tundra"),
        "Level Properties Biome combo must list enum values: {opened:?}"
    );

    let mut pending = click(&ctx, screen, &project, &session, "Tundra", 1);
    let mut cmd = pending
        .pop()
        .expect("level biome selection must queue a command");
    assert_eq!(
        cmd.as_any()
            .downcast_ref::<UpdateLevelPropertiesCommand>()
            .expect("level properties command")
            .next
            .biome
            .as_deref(),
        Some("Tundra")
    );
    cmd.apply(&mut project).expect("apply level biome");
    assert_eq!(
        project.level(LEVEL).and_then(|l| l.biome.as_deref()),
        Some("Tundra")
    );
}

#[test]
fn level_properties_shows_biome_combo_only_when_world_biome_enum_is_set() {
    let mut project = fixture();
    let session = SessionState {
        active_level: Some(LEVEL),
        ..Default::default()
    };
    let before = render(&project, &session);
    assert!(
        !before.contains("Biome"),
        "no biome combo without a world biome enum:\n{before}"
    );

    let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
    biomes.values.push(EnumValueDef {
        id: "Tundra".to_string(),
        name: "Tundra".to_string(),
        color: [120, 180, 240, 255],
        tile: None,
    });
    project.defs.enums.push(biomes);
    project.worlds[0].biome_enum_id = Some(EnumDefId(77));
    project.worlds[0].levels[0].biome = Some("Tundra".to_string());

    let after = render(&project, &session);
    assert!(
        after.contains("Biome"),
        "level properties must show a biome combo:\n{after}"
    );
    assert!(
        after.contains("Tundra"),
        "level properties must show the selected biome value:\n{after}"
    );
}

struct MockTextureService;

impl mv_ui_api::assets::AssetService for MockTextureService {
    fn load_texture(
        &self,
        ctx: &Context,
        relative_path: &str,
    ) -> Result<egui::TextureHandle, mv_ui_api::assets::AssetError> {
        let image = egui::ColorImage::new([16, 16], vec![egui::Color32::WHITE; 16 * 16]);
        Ok(ctx.load_texture(relative_path, image, egui::TextureOptions::NEAREST))
    }

    fn invalidate(&self, _relative_path: &str) {}
}

#[test]
fn biome_value_badge_uses_bound_tile_texture() {
    let mut project = Project::new("BiomeIcon");
    project.defs.tilesets.push(mv_core::defs::TilesetDef {
        id: mv_core::id::TilesetDefId(9),
        name: "BiomeTiles".to_string(),
        path: "tiles/biome.png".to_string(),
        tile_size: UVec2::new(16, 16),
        ..Default::default()
    });
    let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
    biomes.tileset_id = Some(mv_core::id::TilesetDefId(9));
    biomes.values.push(EnumValueDef {
        id: "Tundra".to_string(),
        name: "Tundra".to_string(),
        color: [10, 20, 30, 255],
        tile: Some(mv_core::layer::TileRef {
            tileset_id: mv_core::id::TilesetDefId(9),
            tile_id: 3,
            flip_x: false,
            flip_y: false,
            rotation: 0,
        }),
    });

    let undo = UndoStack::new();
    let session = SessionState::default();
    let assets = MockTextureService;
    let ctx = Context::default();
    let mut editor_events = Vec::new();
    let mut pending: PendingCommands = Vec::new();
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0))),
            ..Default::default()
        },
        |ui| {
            let cx = EditorCtx::new(
                &project,
                &undo,
                &session,
                &mut editor_events,
                &mut pending,
                &assets,
            );
            paint_biome_value_badge(ui, &cx, &biomes, &biomes.values[0], 18.0);
        },
    );
    output.textures_delta.clear();

    fn has_textured_mesh(shape: &Shape) -> bool {
        match shape {
            Shape::Mesh(mesh) => mesh.texture_id != egui::TextureId::default(),
            Shape::Vec(items) => items.iter().any(has_textured_mesh),
            _ => false,
        }
    }

    assert!(
        output
            .shapes
            .iter()
            .any(|clipped| has_textured_mesh(&clipped.shape)),
        "bound biome tile must render the tileset texture"
    );
}
