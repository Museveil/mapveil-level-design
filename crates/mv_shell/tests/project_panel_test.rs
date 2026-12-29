use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use glam::UVec2;
use mv_core::command::DocKind;
use mv_core::commands::MoveLevelCommand;
use mv_core::id::{LevelId, WorldId};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_shell::features::project::ProjectPanel;
use mv_shell::ShellApp;
use mv_ui_api::{EditorCtx, EditorEvent, PanelView};

#[test]
fn test_project_panel_create_add_save_reload() {
    let mut shell = ShellApp::new(Project::new("AdventureGame"));

    // Add a world
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "Overworld");

    // Add a level
    let level_id = LevelId(10);
    let mut level = Level::new(level_id, "Forest_1", UVec2::new(64, 48));
    level.world_depth = 1;
    world.levels.push(level);
    shell.project.worlds.push(world);

    // Open level tab (placeholder DocumentView)
    shell.open_document(DocKind::Level(level_id));
    assert!(shell.open_documents.contains_key(&DocKind::Level(level_id)));
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);

    // Save project to disk
    let save_path =
        std::env::temp_dir().join(format!("lc_test_proj_{}.mvproj", std::process::id()));

    shell
        .save_project_to_path(&save_path)
        .expect("Project save must succeed");

    // Reload project in a new ShellApp
    let mut reloaded_shell = ShellApp::new(Project::new("Blank"));
    reloaded_shell
        .open_project_from_path(&save_path)
        .expect("Project load must succeed");

    // Verify tree structure is identical
    assert_eq!(reloaded_shell.project.name, shell.project.name);
    assert_eq!(
        reloaded_shell.project.worlds.len(),
        shell.project.worlds.len()
    );

    let reloaded_world = reloaded_shell
        .project
        .world(world_id)
        .expect("World must exist");
    assert_eq!(reloaded_world.name, "Overworld");
    assert_eq!(reloaded_world.levels.len(), 1);

    let reloaded_level = reloaded_world
        .levels
        .iter()
        .find(|l| l.id == level_id)
        .expect("Level must exist");
    assert_eq!(reloaded_level.name, "Forest_1");
    assert_eq!(reloaded_level.world_depth, 1);
    assert_eq!(reloaded_level.size_px, UVec2::new(64, 48));
}

#[test]
fn test_project_panel_double_click_focus_no_duplicate() {
    let mut shell = ShellApp::new(Project::new("TestProject"));
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "Dungeon");

    let level_id = LevelId(5);
    let level = Level::new(level_id, "Room_A", UVec2::new(32, 32));
    world.levels.push(level);
    shell.project.worlds.push(world);

    // First open
    shell.open_document(DocKind::Level(level_id));
    assert_eq!(shell.open_documents.len(), 1);
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);

    // Second open (e.g. double click in tree)
    shell.open_document(DocKind::Level(level_id));
    assert_eq!(
        shell.open_documents.len(),
        1,
        "Double click must not duplicate open document"
    );
    assert_eq!(
        shell.dock_state.iter_all_tabs().count(),
        1,
        "DockState must contain only one tab for the document"
    );

    // Open via event queue
    shell
        .events
        .push(EditorEvent::OpenDocument(DocKind::Level(level_id)));
    // Process commands and events
    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        shell.ui(ui);
    });
    output.textures_delta.clear();

    assert_eq!(
        shell.open_documents.len(),
        1,
        "Document count must remain 1 after repeated OpenDocument events"
    );
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);
}

#[test]
fn test_project_panel_drag_level_move_depth_and_undo() {
    let mut shell = ShellApp::new(Project::new("TestProject"));
    let world_id = WorldId(2);
    let mut world = World::new(world_id, "Cave");

    let level_id = LevelId(8);
    let mut level = Level::new(level_id, "Entrance", UVec2::new(32, 32));
    level.world_depth = 0;
    world.levels.push(level);
    shell.project.worlds.push(world);

    // Initial depth is 0
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 0);

    // Issue MoveLevelCommand (simulating drag to depth 3)
    let move_cmd = MoveLevelCommand::new(level_id, level.world_pos, 3);
    shell.pending_commands.push(Box::new(move_cmd));

    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        shell.ui(ui);
    });
    output.textures_delta.clear();

    // Verify depth changed to 3
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 3);
    assert!(shell.is_dirty());

    // Undo move
    shell.undo();
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 0, "Undo must restore original depth 0");

    // Redo move
    shell.redo();
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 3, "Redo must re-apply depth 3");
}

#[test]
fn test_project_panel_renders_without_panic() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "MainWorld");
    let level = Level::new(LevelId(1), "Start", UVec2::new(16, 16));
    world.levels.push(level);
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    assert_eq!(panel.id().as_str(), "project");
    assert_eq!(panel.title(), "Project");
}

fn collect_render_info(
    shapes: &[egui::epaint::ClippedShape],
    texts: &mut Vec<String>,
    textured: &mut usize,
) {
    fn visit(shape: &egui::Shape, texts: &mut Vec<String>, textured: &mut usize) {
        match shape {
            egui::Shape::Text(t) => texts.push(t.galley.text().to_string()),
            egui::Shape::Rect(r) => {
                if r.fill_texture_id() != egui::TextureId::default() {
                    *textured += 1;
                }
            }
            egui::Shape::Vec(nested) => {
                for s in nested {
                    visit(s, texts, textured);
                }
            }
            _ => {}
        }
    }
    for clipped in shapes {
        visit(&clipped.shape, texts, textured);
    }
}

#[test]
fn test_project_panel_renders_world_labels_and_svg_icon() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    world
        .levels
        .push(Level::new(LevelId(2), "Cave", UVec2::new(16, 16)));
    world
        .levels
        .push(Level::new(LevelId(3), "Castle", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    let mut texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&output.shapes, &mut texts, &mut textured);

    assert!(
        texts.iter().any(|t| t == "ASSET EXPLORER"),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "TestProject.mvproj"),
        "texts: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Worlds"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "Entities"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "Enums"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "Tilesets"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "Layers"), "texts: {texts:?}");
    assert!(
        texts.iter().any(|t| t == "Level Fields"),
        "texts: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "+ WORLD"),
        "+ WORLD button must be removed: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "1"), "texts: {texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t.contains("MainWorld") && t.contains("(3 levels)")),
        "texts: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t == "MAPS" || t == "+ MAP" || t == "WORLDS"),
        "old map labels must not render: {texts:?}"
    );
    assert!(
        textured >= 2,
        "header and world row should render the World SVG icon, got {textured} textured rects"
    );
}

#[test]
fn test_project_panel_empty_state_uses_world_copy() {
    let mut panel = ProjectPanel::new();
    let project = Project::new("EmptyProject");

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    let mut texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&output.shapes, &mut texts, &mut textured);
    assert!(
        texts.iter().any(|t| t == "No worlds in project."),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "+ ADD FIRST WORLD"),
        "texts: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("No maps") || t.contains("ADD FIRST MAP")),
        "old map copy must not render: {texts:?}"
    );
    assert!(textured >= 1, "header should render the World SVG icon");
}

fn find_text_rect_in(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<Rect> {
    fn walk(shape: &egui::Shape, needle: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(t) if t.galley.text().contains(needle) => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    shapes.iter().find_map(|s| walk(&s.shape, needle))
}

#[test]
fn test_project_panel_right_click_world_opens_themed_context_menu_repeatedly() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 480.0));

    let mut run_panel = |ctx: &Context,
                         events: Vec<Event>,
                         events_out: &mut Vec<EditorEvent>,
                         commands_out: &mut Vec<Box<dyn mv_core::command::Command>>|
     -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(full),
                events,
                ..Default::default()
            },
            |ui| {
                let mut cx = EditorCtx::new(
                    &project,
                    &undo_stack,
                    &session,
                    events_out,
                    commands_out,
                    &assets,
                );
                panel.ui(ui, &mut cx);
            },
        );
        output.textures_delta.clear();
        output
    };

    let out0 = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let world_text_rect = find_text_rect_in(&out0.shapes, "MainWorld")
        .expect("world row label must render before right-click");
    let pos = world_text_rect.center();

    let click = |button: PointerButton| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    };

    // First right-click opens the menu at the pointer position.
    let _ = run_panel(
        &egui_ctx,
        click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let out_menu = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(find_text_rect_in(&out_menu.shapes, "Open World Tab").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Add Level").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Rename World").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Delete World").is_some());

    // Escape closes it.
    let _ = run_panel(
        &egui_ctx,
        vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        &mut events,
        &mut pending_commands,
    );
    let out_closed = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(
        find_text_rect_in(&out_closed.shapes, "Open World Tab").is_none(),
        "context menu must close on Escape"
    );

    // Right-clicking the same row again must reopen the menu reliably.
    let _ = run_panel(
        &egui_ctx,
        click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let out_menu_again = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(
        find_text_rect_in(&out_menu_again.shapes, "Open World Tab").is_some(),
        "context menu must reopen on repeated right-click"
    );
}

fn project_panel_find_all_text_rects(
    shapes: &[egui::epaint::ClippedShape],
    needle: &str,
) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, needle: &str, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == needle => {
                out.push(t.galley.rect.translate(t.pos.to_vec2()));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, needle, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        walk(&cs.shape, needle, &mut out);
    }
    out
}

fn project_panel_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        walk(&cs.shape, &mut out);
    }
    out
}

#[test]
fn project_world_rename_field_matches_row_control_height_and_center() {
    use egui::{Event, Modifiers};
    use mv_canvas::icons::Icon;

    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 480.0));

    let mut run_panel = |ctx: &Context,
                         events: Vec<Event>,
                         events_out: &mut Vec<EditorEvent>,
                         commands_out: &mut Vec<Box<dyn mv_core::command::Command>>|
     -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(full),
                events,
                ..Default::default()
            },
            |ui| {
                let mut cx = EditorCtx::new(
                    &project,
                    &undo_stack,
                    &session,
                    events_out,
                    commands_out,
                    &assets,
                );
                panel.ui(ui, &mut cx);
            },
        );
        output.textures_delta.clear();
        output
    };

    let out0 = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let label = find_text_rect_in(&out0.shapes, "MainWorld")
        .expect("world label must render before rename");
    let kebab = project_panel_find_all_text_rects(&out0.shapes, Icon::DotsThreeVertical.glyph())
        .into_iter()
        .min_by(|a, b| {
            (a.center().y - label.center().y)
                .abs()
                .partial_cmp(&(b.center().y - label.center().y).abs())
                .unwrap()
        })
        .expect("world row kebab must render");
    assert!(
        (label.center().y - kebab.center().y).abs() <= 1.0,
        "world label must be vertically centered with row actions: label={label:?} kebab={kebab:?}"
    );

    let pos = label.center();
    let right_click = |button: PointerButton| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let _ = run_panel(
        &egui_ctx,
        right_click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let menu = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let rename = find_text_rect_in(&menu.shapes, "Rename World").expect("Rename World menu item");
    let rename_pos = rename.center();
    let click_rename = vec![
        Event::PointerMoved(rename_pos),
        Event::PointerButton {
            pos: rename_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: rename_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ];
    let _ = run_panel(&egui_ctx, click_rename, &mut events, &mut pending_commands);
    let rename_frame = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);

    let input_text = find_text_rect_in(&rename_frame.shapes, "MainWorld")
        .expect("rename TextEdit text must render");
    let field_rect = project_panel_rects(&rename_frame.shapes)
        .into_iter()
        .filter(|r| {
            r.contains(input_text.center())
                && r.width() >= 100.0
                && r.width() <= 140.0
                && r.height() >= 18.0
                && r.height() <= 26.0
        })
        .min_by(|a, b| {
            (a.width() * a.height())
                .partial_cmp(&(b.width() * b.height()))
                .unwrap()
        })
        .expect("rename TextEdit field frame must render");
    let row_kebab =
        project_panel_find_all_text_rects(&rename_frame.shapes, Icon::DotsThreeVertical.glyph())
            .into_iter()
            .min_by(|a, b| {
                (a.center().y - field_rect.center().y)
                    .abs()
                    .partial_cmp(&(b.center().y - field_rect.center().y).abs())
                    .unwrap()
            })
            .expect("world row kebab must render during rename");
    let check = project_panel_find_all_text_rects(&rename_frame.shapes, Icon::Check.glyph())
        .into_iter()
        .min_by(|a, b| {
            (a.center().y - field_rect.center().y)
                .abs()
                .partial_cmp(&(b.center().y - field_rect.center().y).abs())
                .unwrap()
        })
        .expect("rename confirm button must render");

    let expected_h = mv_shell::shared::ui::reorder_row::ROW_LAYOUT_CARD.height
        - 2.0 * mv_shell::shared::ui::reorder_row::ROW_LAYOUT_CARD.padding_y;
    assert!(
        (field_rect.height() - expected_h).abs() <= 1.0,
        "world rename field height must match row control height {expected_h}, got {:?}",
        field_rect
    );
    assert!(
        (field_rect.center().y - row_kebab.center().y).abs() <= 1.0,
        "world rename field must be centered with row actions: field={field_rect:?} kebab={row_kebab:?}"
    );
    assert!(
        (check.center().y - field_rect.center().y).abs() <= 1.0,
        "world rename confirm button must share the field center: check={check:?} field={field_rect:?}"
    );
}

fn asset_explorer_test_project() -> Project {
    use mv_core::defs::{LayerDef, TilesetDef};
    use mv_core::entity::EntityDef;
    use mv_core::fields::{FieldDef, FieldType};
    use mv_core::layer::LayerKind;
    use mv_core::{EntityDefId, EnumDef, EnumDefId, FieldDefId, LayerDefId, TilesetDefId};

    let mut project = Project::new("AssetProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    world
        .levels
        .push(Level::new(LevelId(2), "Cave", UVec2::new(16, 16)));
    project.worlds.push(world);
    project
        .defs
        .entities
        .push(EntityDef::new(EntityDefId(1), "Player"));
    project.defs.enums.push(EnumDef::new(EnumDefId(1), "Biome"));
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(1),
        "Tiles",
        "tiles.png",
        UVec2::new(16, 16),
    ));
    project
        .defs
        .layers
        .push(LayerDef::new(LayerDefId(1), "Ground", LayerKind::Tiles));
    project
        .defs
        .level_fields
        .push(FieldDef::new("Difficulty", FieldType::Int));
    project.defs.level_fields[0].id = FieldDefId(1);
    project
}

fn asset_explorer_run(
    ctx: &Context,
    panel: &mut ProjectPanel,
    project: &Project,
    events: Vec<Event>,
    events_out: &mut Vec<EditorEvent>,
    commands_out: &mut Vec<Box<dyn mv_core::command::Command>>,
) -> egui::FullOutput {
    let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(720.0, 1400.0));
    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(full),
            events,
            ..Default::default()
        },
        |ui| {
            let mut cx = EditorCtx::new(
                project,
                &undo_stack,
                &session,
                events_out,
                commands_out,
                &assets,
            );
            panel.ui(ui, &mut cx);
        },
    );
    output.textures_delta.clear();
    output
}

fn asset_explorer_click_events(pos: Pos2, pressed: bool) -> Vec<Event> {
    if pressed {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]
    } else {
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]
    }
}

fn asset_explorer_click(
    ctx: &Context,
    panel: &mut ProjectPanel,
    project: &Project,
    pos: Pos2,
    events_out: &mut Vec<EditorEvent>,
    commands_out: &mut Vec<Box<dyn mv_core::command::Command>>,
) {
    let _ = asset_explorer_run(
        ctx,
        panel,
        project,
        asset_explorer_click_events(pos, true),
        events_out,
        commands_out,
    );
    let _ = asset_explorer_run(
        ctx,
        panel,
        project,
        asset_explorer_click_events(pos, false),
        events_out,
        commands_out,
    );
}

fn asset_explorer_find_exact_rect(
    shapes: &[egui::epaint::ClippedShape],
    needle: &str,
) -> Option<Rect> {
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

#[test]
fn asset_explorer_hierarchy_and_file_icons_match_spec() {
    use mv_shell::features::project::{
        container_for, existing_dir_nodes, AssetCategory, AssetNode,
    };
    use mv_shell::shared::file_icons;

    fn icon_uri(source: Option<egui::ImageSource<'static>>) -> Option<String> {
        match source {
            Some(egui::ImageSource::Bytes { uri, .. }) => Some(uri.into_owned()),
            _ => None,
        }
    }

    let project = asset_explorer_test_project();

    let root = AssetNode::Root;
    assert!(root.is_dir());
    assert!(root.icon_svg().is_some());
    assert_eq!(root.icon_extension(), Some("mvproj"));
    assert_eq!(root.title(&project), "AssetProject.mvproj");
    let root_children = root.children(&project);
    assert_eq!(
        root_children,
        AssetCategory::ALL
            .iter()
            .copied()
            .map(AssetNode::Category)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        AssetCategory::ALL.map(AssetCategory::label),
        [
            "Worlds",
            "Entities",
            "Enums",
            "Tilesets",
            "Layers",
            "Level Fields"
        ]
    );

    for category in AssetCategory::ALL {
        let node = AssetNode::Category(category);
        assert!(node.is_dir());
        assert!(node.icon_extension().is_none());
        assert!(node.icon_svg().is_none());
        assert_eq!(node.title(&project), category.label());
    }

    let world_node = AssetNode::World(WorldId(1));
    assert!(world_node.is_dir());
    assert_eq!(world_node.icon_extension(), Some("mvw"));
    assert_eq!(
        world_node.children(&project),
        vec![
            AssetNode::Level {
                world_id: WorldId(1),
                level_id: LevelId(1)
            },
            AssetNode::Level {
                world_id: WorldId(1),
                level_id: LevelId(2)
            }
        ]
    );

    let level_node = AssetNode::Level {
        world_id: WorldId(1),
        level_id: LevelId(1),
    };
    assert!(!level_node.is_dir());
    assert_eq!(level_node.icon_extension(), Some("mvlevel"));
    assert_eq!(level_node.title(&project), "Start");
    assert_eq!(level_node.doc_kind(), Some(DocKind::Level(LevelId(1))));

    let entity = AssetNode::EntityDef(mv_core::EntityDefId(1));
    let enum_def = AssetNode::EnumDef(mv_core::EnumDefId(1));
    let tileset = AssetNode::TilesetDef(mv_core::TilesetDefId(1));
    let layer = AssetNode::LayerDef(mv_core::LayerDefId(1));
    let field = AssetNode::LevelField(mv_core::FieldDefId(1));

    assert_eq!(entity.icon_extension(), Some("mve"));
    assert_eq!(enum_def.icon_extension(), Some("mvn"));
    assert_eq!(tileset.icon_extension(), Some("mvt"));
    assert_eq!(layer.icon_extension(), Some("mvl"));
    assert_eq!(field.icon_extension(), Some("mvproj"));
    for (node, ext) in [
        (&entity, "mve"),
        (&enum_def, "mvn"),
        (&tileset, "mvt"),
        (&layer, "mvl"),
        (&field, "mvproj"),
    ] {
        assert_eq!(
            icon_uri(node.icon_svg()),
            icon_uri(file_icons::file_format_svg(ext))
        );
    }
    assert_eq!(entity.title(&project), "Player");
    assert_eq!(enum_def.title(&project), "Biome");
    assert_eq!(tileset.title(&project), "Tiles");
    assert_eq!(layer.title(&project), "Ground");
    assert_eq!(field.title(&project), "Difficulty");
    assert_eq!(field.doc_kind(), None);

    assert_eq!(container_for(&project, None), AssetNode::Root);
    assert_eq!(container_for(&project, Some(&world_node)), world_node);
    assert_eq!(container_for(&project, Some(&level_node)), world_node);
    assert_eq!(
        container_for(&project, Some(&entity)),
        AssetNode::Category(AssetCategory::Entities)
    );
    assert_eq!(
        container_for(&project, Some(&field)),
        AssetNode::Category(AssetCategory::LevelFields)
    );
    assert_eq!(
        container_for(&project, Some(&AssetNode::World(WorldId(99)))),
        AssetNode::Root
    );

    let dirs = existing_dir_nodes(&project);
    assert!(dirs.contains(&AssetNode::Root));
    assert!(dirs.contains(&AssetNode::Category(AssetCategory::Worlds)));
    assert!(dirs.contains(&world_node));
    assert!(!dirs.contains(&level_node));
}

#[test]
fn asset_explorer_renders_all_definition_nodes_with_file_icons() {
    let project = asset_explorer_test_project();
    let mut panel = ProjectPanel::new();
    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut events = Vec::new();
    let mut commands = Vec::new();

    let output = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let mut texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&output.shapes, &mut texts, &mut textured);

    for expected in [
        "AssetProject.mvproj",
        "Worlds",
        "Entities",
        "Enums",
        "Tilesets",
        "Layers",
        "Level Fields",
        "MainWorld",
        "Start",
        "Cave",
        "Player",
        "Biome",
        "Tiles",
        "Ground",
        "Difficulty",
    ] {
        assert!(
            texts.iter().any(|t| t.contains(expected)),
            "missing asset tree label {expected:?}: {texts:?}"
        );
    }
    // root + world + 2 levels + 4 definition formats + level field fallback
    assert!(
        textured >= 9,
        "all file nodes must render SVG icons, got {textured} textured rects"
    );
}

#[test]
fn asset_explorer_compute_world_reorder_valid_and_invalid_cases() {
    use mv_shell::features::project::{compute_world_reorder, AssetCategory, AssetNode};

    let mut project = Project::new("Reorder");
    for (raw, name) in [(1u64, "A"), (2, "B"), (3, "C")] {
        project.worlds.push(World::new(WorldId(raw), name));
    }
    let ids = |names: &[&str]| -> Vec<WorldId> {
        names
            .iter()
            .map(|name| {
                project
                    .worlds
                    .iter()
                    .find(|w| w.name == *name)
                    .expect("test world exists")
                    .id
            })
            .collect()
    };
    let category = AssetNode::Category(AssetCategory::Worlds);
    let world_b = AssetNode::World(WorldId(2));

    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1))],
            &category,
            egui_ltreeview::DirPosition::<AssetNode>::After(world_b.clone()),
        ),
        Some(ids(&["B", "A", "C"]))
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1))],
            &category,
            &egui_ltreeview::DirPosition::<AssetNode>::Last,
        ),
        Some(ids(&["B", "C", "A"]))
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(3))],
            &category,
            &egui_ltreeview::DirPosition::<AssetNode>::First,
        ),
        Some(ids(&["C", "A", "B"]))
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(3))],
            &category,
            egui_ltreeview::DirPosition::<AssetNode>::Before(world_b.clone()),
        ),
        Some(ids(&["A", "C", "B"]))
    );

    // No-op move.
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(2))],
            &category,
            egui_ltreeview::DirPosition::<AssetNode>::Before(AssetNode::World(WorldId(3))),
        ),
        None
    );

    // Invalid sources and targets/positions are rejected.
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1)), AssetNode::World(WorldId(2))],
            &category,
            &egui_ltreeview::DirPosition::<AssetNode>::Last,
        ),
        None
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(99))],
            &category,
            &egui_ltreeview::DirPosition::<AssetNode>::Last,
        ),
        None
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1))],
            AssetNode::Category(AssetCategory::Entities),
            &egui_ltreeview::DirPosition::<AssetNode>::Last,
        ),
        None
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1))],
            &category,
            egui_ltreeview::DirPosition::<AssetNode>::Before(AssetNode::Root),
        ),
        None
    );
    assert_eq!(
        compute_world_reorder(
            &project,
            [AssetNode::World(WorldId(1))],
            &category,
            egui_ltreeview::DirPosition::<AssetNode>::Before(AssetNode::World(WorldId(99))),
        ),
        None
    );
}

#[test]
fn asset_explorer_view_and_content_mode_preferences_persist() {
    use mv_shell::features::project::{load_preferences, ContentMode, ExplorerView};

    let mut project = Project::new("ViewProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    project.worlds.push(world);

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut panel = ProjectPanel::new();
    let mut events = Vec::new();
    let mut commands = Vec::new();

    let out0 = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    assert_eq!(
        load_preferences(&egui_ctx),
        mv_shell::features::project::ExplorerPreferences::default()
    );
    assert_eq!(load_preferences(&egui_ctx).view, ExplorerView::FileTree);
    assert_eq!(load_preferences(&egui_ctx).content_mode, ContentMode::Grid);

    let split_rect = find_text_rect_in(
        &out0.shapes,
        mv_canvas::icons::Icon::SplitHorizontal.glyph(),
    )
    .expect("Split File Tree icon button must render");
    asset_explorer_click(
        &egui_ctx,
        &mut panel,
        &project,
        split_rect.center(),
        &mut events,
        &mut commands,
    );
    let out_split = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    assert_eq!(
        load_preferences(&egui_ctx).view,
        ExplorerView::SplitFileTree
    );

    let mut split_texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&out_split.shapes, &mut split_texts, &mut textured);
    let grid_glyph = mv_canvas::icons::Icon::Grid.glyph();
    let list_glyph = mv_canvas::icons::Icon::Enum.glyph();
    assert!(
        split_texts.iter().any(|t| t == grid_glyph),
        "{split_texts:?}"
    );
    assert!(
        split_texts.iter().any(|t| t == list_glyph),
        "{split_texts:?}"
    );
    assert!(
        split_texts.iter().any(|t| t == "AssetProject.mvproj")
            || split_texts.iter().any(|t| t == "ViewProject.mvproj"),
        "content header must show selected container: {split_texts:?}"
    );

    let list_rect = asset_explorer_find_exact_rect(&out_split.shapes, list_glyph)
        .expect("List mode icon button must render in split view");
    asset_explorer_click(
        &egui_ctx,
        &mut panel,
        &project,
        list_rect.center(),
        &mut events,
        &mut commands,
    );
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    assert_eq!(load_preferences(&egui_ctx).content_mode, ContentMode::List);

    // A fresh panel in the same context must load the persisted preferences.
    let mut fresh_panel = ProjectPanel::new();
    let out_fresh = asset_explorer_run(
        &egui_ctx,
        &mut fresh_panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let mut fresh_texts = Vec::new();
    collect_render_info(&out_fresh.shapes, &mut fresh_texts, &mut textured);
    assert!(
        fresh_texts.iter().any(|t| t == grid_glyph) && fresh_texts.iter().any(|t| t == list_glyph),
        "fresh panel must open in Split File Tree: {fresh_texts:?}"
    );

    // Selecting a tree category shows its children in the content area.
    let entities_rect = asset_explorer_find_exact_rect(&out_fresh.shapes, "Entities")
        .expect("Entities category must render");
    asset_explorer_click(
        &egui_ctx,
        &mut fresh_panel,
        &project,
        entities_rect.center(),
        &mut events,
        &mut commands,
    );
    let out_entities = asset_explorer_run(
        &egui_ctx,
        &mut fresh_panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let mut entity_texts = Vec::new();
    collect_render_info(&out_entities.shapes, &mut entity_texts, &mut textured);
    assert!(
        entity_texts.iter().any(|t| t == "Entities"),
        "{entity_texts:?}"
    );
}

#[test]
fn asset_explorer_collapse_state_is_persisted_and_projects_isolated() {
    use mv_shell::features::project::{
        load_project_state, store_project_state, AssetCategory, AssetNode, ProjectExplorerState,
    };

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);

    let mut project_a = Project::new("ProjectA");
    project_a.worlds.push(World::new(WorldId(1), "WorldA"));
    let mut project_b = Project::new("ProjectB");
    project_b.worlds.push(World::new(WorldId(1), "WorldB"));

    let closed = AssetNode::Category(AssetCategory::Worlds);
    store_project_state(
        &egui_ctx,
        &project_a,
        &ProjectExplorerState {
            closed_nodes: [closed.clone()].into_iter().collect(),
        },
    );
    assert_eq!(
        load_project_state(&egui_ctx, &project_a).closed_nodes,
        [closed.clone()].into_iter().collect()
    );
    assert!(load_project_state(&egui_ctx, &project_b)
        .closed_nodes
        .is_empty());

    let mut events = Vec::new();
    let mut commands = Vec::new();
    let mut panel_a = ProjectPanel::new();
    let out_a = asset_explorer_run(
        &egui_ctx,
        &mut panel_a,
        &project_a,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let mut texts_a = Vec::new();
    let mut textured = 0;
    collect_render_info(&out_a.shapes, &mut texts_a, &mut textured);
    assert!(texts_a.iter().any(|t| t == "Worlds"), "{texts_a:?}");
    assert!(
        !texts_a.iter().any(|t| t.contains("WorldA")),
        "collapsed project A must hide its world: {texts_a:?}"
    );

    let mut panel_b = ProjectPanel::new();
    let out_b = asset_explorer_run(
        &egui_ctx,
        &mut panel_b,
        &project_b,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let mut texts_b = Vec::new();
    collect_render_info(&out_b.shapes, &mut texts_b, &mut textured);
    assert!(
        texts_b.iter().any(|t| t.contains("WorldB")),
        "project B collapse state must be isolated from project A: {texts_b:?}"
    );
}

#[test]
fn asset_explorer_tree_activates_documents_and_level_fields_modal() {
    let project = asset_explorer_test_project();

    let cases: [(&str, Option<DocKind>, bool); 6] = [
        ("Start", Some(DocKind::IsolatedLevel(LevelId(1))), false),
        (
            "Player",
            Some(DocKind::EntityDef(mv_core::EntityDefId(1))),
            false,
        ),
        (
            "Biome",
            Some(DocKind::EnumDef(mv_core::EnumDefId(1))),
            false,
        ),
        (
            "Tiles",
            Some(DocKind::TilesetDef(mv_core::TilesetDefId(1))),
            false,
        ),
        (
            "Ground",
            Some(DocKind::LayerDef(mv_core::LayerDefId(1))),
            false,
        ),
        ("Difficulty", None, true),
    ];

    for (label, expected_doc, expects_modal) in cases {
        let egui_ctx = Context::default();
        mv_canvas::theme::install_fonts(&egui_ctx);
        mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
        let mut panel = ProjectPanel::new();
        let mut events = Vec::new();
        let mut commands = Vec::new();

        let out0 = asset_explorer_run(
            &egui_ctx,
            &mut panel,
            &project,
            Vec::new(),
            &mut events,
            &mut commands,
        );
        let rect = if label == "MainWorld" {
            find_text_rect_in(&out0.shapes, label)
        } else {
            asset_explorer_find_exact_rect(&out0.shapes, label)
        }
        .unwrap_or_else(|| panic!("label {label:?} must render in tree"));
        let pos = rect.center();

        // First click selects the node; second click is a double-click activating it.
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            pos,
            &mut events,
            &mut commands,
        );
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            pos,
            &mut events,
            &mut commands,
        );

        if let Some(doc) = expected_doc {
            assert!(
                events.iter().any(
                    |event| matches!(event, EditorEvent::OpenDocument(opened) if *opened == doc)
                ),
                "activation of {label:?} must emit OpenDocument({doc:?}), got {events:?}"
            );
        }
        if expects_modal {
            assert!(
                events
                    .iter()
                    .any(|event| matches!(event, EditorEvent::OpenLevelCustomFieldsModal)),
                "activation of {label:?} must emit OpenLevelCustomFieldsModal, got {events:?}"
            );
        }
    }
}

#[test]
fn asset_explorer_split_content_double_click_activates_node_in_grid_and_list() {
    use mv_shell::features::project::{
        store_preferences, ContentMode, ExplorerPreferences, ExplorerView,
    };

    let project = asset_explorer_test_project();
    for mode in [ContentMode::Grid, ContentMode::List] {
        let egui_ctx = Context::default();
        mv_canvas::theme::install_fonts(&egui_ctx);
        mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
        store_preferences(
            &egui_ctx,
            ExplorerPreferences {
                view: ExplorerView::SplitFileTree,
                content_mode: mode,
            },
        );
        let mut panel = ProjectPanel::new();
        let mut events = Vec::new();
        let mut commands = Vec::new();
        let out0 = asset_explorer_run(
            &egui_ctx,
            &mut panel,
            &project,
            Vec::new(),
            &mut events,
            &mut commands,
        );

        // Double-click the Entities category in the tree so the right pane
        // opens it and lists individual entity definition files.
        let entities_rect = asset_explorer_find_exact_rect(&out0.shapes, "Entities")
            .expect("Entities category must render in split tree");
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            entities_rect.center(),
            &mut events,
            &mut commands,
        );
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            entities_rect.center(),
            &mut events,
            &mut commands,
        );
        let out1 = asset_explorer_run(
            &egui_ctx,
            &mut panel,
            &project,
            Vec::new(),
            &mut events,
            &mut commands,
        );
        // The tree node and the content card/row both render "Player"; take the
        // content one (farther right) so the content area interaction is tested.
        let content_rect = {
            fn collect(shape: &egui::Shape, needle: &str, out: &mut Vec<Rect>) {
                match shape {
                    egui::Shape::Text(t) if t.galley.text() == needle => {
                        out.push(Rect::from_min_size(t.pos, t.galley.size()));
                    }
                    egui::Shape::Vec(v) => {
                        for s in v {
                            collect(s, needle, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut rects = Vec::new();
            for clipped in &out1.shapes {
                collect(&clipped.shape, "Player", &mut rects);
            }
            rects
                .into_iter()
                .max_by(|a, b| a.left().partial_cmp(&b.left()).unwrap())
                .expect("entity content item must render in split content area")
        };
        let pos = content_rect.center();
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            pos,
            &mut events,
            &mut commands,
        );
        asset_explorer_click(
            &egui_ctx,
            &mut panel,
            &project,
            pos,
            &mut events,
            &mut commands,
        );
        assert!(
            events.iter().any(|event| matches!(
                event,
                EditorEvent::OpenDocument(DocKind::EntityDef(mv_core::EntityDefId(1)))
            )),
            "double-clicking content item in {mode:?} must activate it: {events:?}"
        );
    }
}

#[test]
fn asset_explorer_add_world_via_empty_state_and_context_menu() {
    use mv_core::id::WorldId;

    let empty = Project::new("EmptyProject");
    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut panel = ProjectPanel::new();
    let mut events = Vec::new();
    let mut commands = Vec::new();
    let out0 = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &empty,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let rect = asset_explorer_find_exact_rect(&out0.shapes, "+ ADD FIRST WORLD")
        .expect("+ ADD FIRST WORLD button must render for empty project");
    asset_explorer_click(
        &egui_ctx,
        &mut panel,
        &empty,
        rect.center(),
        &mut events,
        &mut commands,
    );
    assert_eq!(
        commands.len(),
        1,
        "empty state button must dispatch one command"
    );
    let mut updated = empty.clone();
    commands
        .pop()
        .expect("command queued")
        .apply(&mut updated)
        .expect("AddWorldCommand must apply");
    assert_eq!(updated.worlds.len(), 1);
    assert_eq!(updated.worlds[0].id, WorldId(1));
    assert_eq!(updated.worlds[0].name, "World_1");
    assert!(
        !updated.worlds[0].iid.is_empty(),
        "AddWorldCommand must allocate an IID"
    );

    // Populated project: + WORLD button is removed; right-clicking Worlds offers Add World.
    let mut populated = Project::new("PopulatedProject");
    populated
        .worlds
        .push(World::new(WorldId(4), "ExistingWorld"));
    let mut panel = ProjectPanel::new();
    let out_pop = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &populated,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    assert!(
        asset_explorer_find_exact_rect(&out_pop.shapes, "+ WORLD").is_none(),
        "+ WORLD button must not render"
    );
    let worlds_rect = asset_explorer_find_exact_rect(&out_pop.shapes, "Worlds")
        .expect("Worlds category must render");
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &populated,
        vec![
            egui::Event::PointerMoved(worlds_rect.center()),
            egui::Event::PointerButton {
                pos: worlds_rect.center(),
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos: worlds_rect.center(),
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ],
        &mut events,
        &mut commands,
    );
    let out_menu = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &populated,
        Vec::new(),
        &mut events,
        &mut commands,
    );
    let add_rect = asset_explorer_find_exact_rect(&out_menu.shapes, "Add World")
        .expect("Add World context menu item must render");
    asset_explorer_click(
        &egui_ctx,
        &mut panel,
        &populated,
        add_rect.center(),
        &mut events,
        &mut commands,
    );
    assert_eq!(commands.len(), 1, "Add World must dispatch one command");
    let mut updated = populated.clone();
    commands
        .pop()
        .expect("command queued")
        .apply(&mut updated)
        .expect("AddWorldCommand must apply");
    assert_eq!(updated.worlds.len(), 2);
    assert_eq!(updated.worlds[1].id, WorldId(5));
    assert_eq!(updated.worlds[1].name, "World_5");
    assert!(
        !updated.worlds[1].iid.is_empty(),
        "AddWorldCommand must allocate an IID"
    );
}

#[test]
fn asset_explorer_split_divider_drag_resizes_and_persists() {
    use mv_shell::features::project::{
        store_preferences, ContentMode, ExplorerPreferences, ExplorerView,
    };

    let project = asset_explorer_test_project();
    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    store_preferences(
        &egui_ctx,
        ExplorerPreferences {
            view: ExplorerView::SplitFileTree,
            content_mode: ContentMode::Grid,
        },
    );
    let mut panel = ProjectPanel::new();
    let mut events = Vec::new();
    let mut commands = Vec::new();
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );

    let split_id = egui::Id::new("project_asset_explorer_split");
    let persisted_width =
        |ctx: &Context| -> Option<f32> { ctx.data_mut(|data| data.get_persisted::<f32>(split_id)) };
    assert_eq!(persisted_width(&egui_ctx), None);

    // Splitter occupies 220..226 after the default 220 px tree pane.
    let start = Pos2::new(223.0, 320.0);
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        vec![
            Event::PointerMoved(start),
            Event::PointerButton {
                pos: start,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        &mut events,
        &mut commands,
    );
    let mut moved = start;
    for _ in 0..12 {
        moved.x += 8.0;
        let _ = asset_explorer_run(
            &egui_ctx,
            &mut panel,
            &project,
            vec![Event::PointerMoved(moved)],
            &mut events,
            &mut commands,
        );
    }
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        vec![Event::PointerButton {
            pos: moved,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut events,
        &mut commands,
    );

    let width = persisted_width(&egui_ctx).expect("dragging must persist the split width");
    let expected = 220.0 + (moved.x - start.x);
    assert!(
        (width - expected).abs() <= 1.0,
        "splitter must follow pointer movement: expected {expected}, got {width}"
    );
    let _ = asset_explorer_run(
        &egui_ctx,
        &mut panel,
        &project,
        Vec::new(),
        &mut events,
        &mut commands,
    );
}
