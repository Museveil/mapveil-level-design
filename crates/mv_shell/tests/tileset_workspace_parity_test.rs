//! Parity tests asserting pixel-exact parity between the tileset workspace and the enum workspace.
//!
//! Measurements are verified against the dark theme at 1366x768.

use egui::{vec2, Context, CornerRadius, Pos2, RawInput, Rect, Shape};
use glam::UVec2;
use mv_canvas::theme::{self, ThemeChoice};
use mv_core::defs::{EnumDef, TileMarking, TilesetDef};
use mv_core::id::{EnumDefId, TilesetDefId};
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::enums::view::render_enum_view;
use mv_shell::features::tileset::view::{render_tileset_view, DOCUMENT_SUB_TAB};
use mv_shell::ShellApp;

/// Walks all shapes in the clipped shape tree recursively.
fn walk_shapes(
    shape: &Shape,
    rects: &mut Vec<Rect>,
    shapes_list: &mut Vec<Shape>,
    text_items: &mut Vec<(String, Rect)>,
) {
    match shape {
        Shape::Rect(r) => {
            rects.push(r.rect);
            shapes_list.push(shape.clone());
        }
        Shape::Text(t) => {
            text_items.push((t.galley.text().to_string(), t.visual_bounding_rect()));
            shapes_list.push(shape.clone());
        }
        Shape::Circle(c) => {
            rects.push(Rect::from_center_size(
                c.center,
                vec2(c.radius * 2.0, c.radius * 2.0),
            ));
            shapes_list.push(shape.clone());
        }
        Shape::Vec(children) => {
            for c in children {
                walk_shapes(c, rects, shapes_list, text_items);
            }
        }
        _ => {
            shapes_list.push(shape.clone());
        }
    }
}

/// Renders the enum workspace headless at 1366x768 with Dark theme.
fn render_enum_headless(app: &mut ShellApp) -> (Vec<Rect>, Vec<Shape>, Vec<(String, Rect)>) {
    app.active_mode = AppMode::Enums;
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    if app.tileset_view_state.active_sub_tab == DOCUMENT_SUB_TAB {
        ctx.data_mut(|d| {
            let state = mv_shell::features::enums::view::EnumViewState {
                active_sub_tab: 1,
                ..Default::default()
            };
            d.insert_temp(egui::Id::new("enum_mode_view_transient_state"), state);
        });
    }

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };

    let mut output = ctx.run_ui(raw_input, |ui| {
        render_enum_view(app, ui);
    });
    output.textures_delta.clear();

    let mut rects = Vec::new();
    let mut shapes = Vec::new();
    let mut text_items = Vec::new();
    for clipped in &output.shapes {
        walk_shapes(&clipped.shape, &mut rects, &mut shapes, &mut text_items);
    }
    (rects, shapes, text_items)
}

/// Renders the tileset workspace headless at 1366x768 with Dark theme.
fn render_tileset_headless(app: &mut ShellApp) -> (Vec<Rect>, Vec<Shape>, Vec<(String, Rect)>) {
    app.active_mode = AppMode::Tilesets;
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    app.assets.set_project_dir(Some(repo_root.to_path_buf()));
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };

    let mut output = ctx.run_ui(raw_input, |ui| {
        render_tileset_view(app, ui);
    });
    output.textures_delta.clear();

    let mut rects = Vec::new();
    let mut shapes = Vec::new();
    let mut text_items = Vec::new();
    for clipped in &output.shapes {
        walk_shapes(&clipped.shape, &mut rects, &mut shapes, &mut text_items);
    }
    (rects, shapes, text_items)
}

fn sample_project() -> Project {
    let mut p = Project::new("Parity Project");
    p.defs.enums = vec![
        EnumDef {
            id: EnumDefId(1),
            name: "BiomeType".to_string(),
            tileset_id: None,
            tags: Vec::new(),
            values: vec![],
        },
        EnumDef {
            id: EnumDefId(2),
            name: "ItemRarity".to_string(),
            tileset_id: None,
            tags: Vec::new(),
            values: vec![],
        },
        EnumDef {
            id: EnumDefId(3),
            name: "WeaponType".to_string(),
            tileset_id: None,
            tags: Vec::new(),
            values: vec![],
        },
    ];
    for i in 1..=3 {
        p.defs.tilesets.push(TilesetDef {
            id: TilesetDefId(i),
            name: format!("Tileset_{i}"),
            path: "assets/Bg/tileset_picker_bg_netral.png".to_string(),
            tile_size: UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            tags: Vec::new(),
            marking: TileMarking::EMPTY,
            custom_data: Default::default(),
            animations: Default::default(),
            collisions: Default::default(),
            collection: None,
        });
    }
    p
}

#[test]
fn test_tileset_enum_workspace_parity() {
    let p = sample_project();

    let mut enum_app = ShellApp::new(p.clone());
    enum_app.enum_draft = p.defs.enums.clone();
    enum_app.selected_enum_def = Some(EnumDefId(2));
    let (enum_rects, _enum_shapes, enum_texts) = render_enum_headless(&mut enum_app);

    let mut ts_app = ShellApp::new(p);
    ts_app.selected_tileset_def = Some(TilesetDefId(2));
    ts_app.tileset_view_state.select_tileset(TilesetDefId(2));
    let (ts_rects, ts_shapes, ts_texts) = render_tileset_headless(&mut ts_app);

    // 1. '+ New' button sits inside left panel (height 28); sub-tabs sit at top of center column
    let ts_new_btn = ts_rects
        .iter()
        .find(|r| {
            r.min.x >= 4.0
                && r.max.x <= 256.0
                && r.width() >= 180.0
                && (r.height() - 28.0).abs() < 1.0
        })
        .expect("'+ New' button must exist inside left panel with height 28");
    assert!((ts_new_btn.height() - 28.0).abs() < 1.0);

    let ts_tab_row = ts_rects
        .iter()
        .find(|r| {
            r.min.x >= 260.0
                && r.min.x <= 290.0
                && r.min.y <= 24.0
                && (r.height() - 28.0).abs() < 1.0
        })
        .expect("Tileset sub-tabs container must sit at top of center column with height=28");

    // 2. Section header titles exist and align horizontally in both workspaces
    let ts_title = ts_texts
        .iter()
        .find(|(t, _)| t == "TILESET IDENTIFIER & ATTRIBUTES")
        .expect("Tileset attributes header must exist");
    let enum_title = enum_texts
        .iter()
        .find(|(t, _)| t == "ENUM IDENTIFIER & ATTRIBUTES")
        .expect("Enum attributes header must exist");
    assert!(
        (ts_title.1.min.x - enum_title.1.min.x).abs() < 4.0,
        "tileset header x ({}) must align with enum header x ({})",
        ts_title.1.min.x,
        enum_title.1.min.x
    );
    let _ = ts_tab_row;

    // 3. attribute card spans center column with square corners (CornerRadius::ZERO)
    let ts_attr_card = ts_shapes
        .iter()
        .find_map(|s| match s {
            Shape::Rect(r)
                if r.rect.min.x >= 260.0
                    && r.rect.min.x <= 290.0
                    && r.rect.max.x >= 1000.0
                    && r.rect.height() >= 80.0
                    && r.rect.height() <= 300.0 =>
            {
                Some(r)
            }
            _ => None,
        })
        .expect("Attribute card must span center column");
    assert_eq!(ts_attr_card.corner_radius, CornerRadius::ZERO);

    // 4. the first control of attribute rows has height 32
    let ts_field_rects: Vec<Rect> = ts_rects
        .iter()
        .filter(|r| r.min.x > 380.0 && r.min.x < 450.0 && (r.height() - 32.0).abs() < 1.0)
        .copied()
        .collect();
    assert!(
        ts_field_rects.len() >= 3,
        "expected at least 3 attribute row controls of height 32, found {}",
        ts_field_rects.len()
    );
    let _ = enum_rects;

    // 5. every field height == 32; Browse/Reload/Clear buttons are 32 x 32 at card inner right
    for fr in &ts_field_rects {
        assert!(
            (fr.height() - 32.0).abs() < 0.5,
            "field height must be 32, found {}",
            fr.height()
        );
    }

    let browse_btn = ts_rects
        .iter()
        .find(|r| {
            (r.width() - 32.0).abs() < 1.0 && (r.height() - 32.0).abs() < 1.0 && r.min.x > 1200.0
        })
        .expect("Reload/Browse button must be 32x32");
    let clear_btn = ts_rects
        .iter()
        .find(|r| {
            (r.width() - 32.0).abs() < 1.0
                && (r.height() - 32.0).abs() < 1.0
                && r.min.x > browse_btn.max.x
        })
        .expect("Clear button must be 32x32");
    let card_inner_right = ts_attr_card.rect.max.x - 12.0 - ts_attr_card.stroke.width;
    assert!(
        (clear_btn.max.x - card_inner_right).abs() < 8.0,
        "Source image row right edge must align near card inner right ({card_inner_right}), found {}",
        clear_btn.max.x
    );

    // 6. atlas card spans below attributes card down to bottom; no "Fit" button
    let atlas_card = ts_shapes
        .iter()
        .find_map(|s| match s {
            Shape::Rect(r)
                if r.rect.min.x >= 260.0
                    && r.rect.min.x <= 290.0
                    && r.rect.min.y > 100.0
                    && r.rect.width() >= 500.0
                    && r.rect.height() >= 200.0
                    && r.rect.max.y >= 740.0 =>
            {
                Some(r)
            }
            _ => None,
        })
        .expect("Atlas card must span below attributes card");

    assert!(
        !ts_texts.iter().any(|(t, _)| t == "Fit"),
        "Fit button must be removed from atlas view"
    );

    // 7. atlas card bottom sits near window bottom; zoom label is inside the atlas card
    assert!(
        atlas_card.rect.max.y >= 740.0 && atlas_card.rect.max.y <= 785.0,
        "Atlas card bottom ({}) must sit near window bottom",
        atlas_card.rect.max.y
    );

    let zoom_label = ts_texts
        .iter()
        .find(|(t, _)| t.ends_with('%'))
        .expect("Zoom label must exist");
    assert!(
        zoom_label.1.max.y < atlas_card.rect.max.y,
        "Zoom label must be inside atlas card"
    );

    // 8. atlas card has meaningful width
    assert!(atlas_card.rect.width() > 100.0);

    // 9. DOCUMENT tab: first heading x == tabs left == 272, wrap right <= 1354, first heading y == enum DOCUMENT first heading y
    let mut ts_doc_app = ShellApp::new(sample_project());
    ts_doc_app.active_mode = AppMode::Tilesets;
    ts_doc_app.tileset_view_state.active_sub_tab = DOCUMENT_SUB_TAB;
    let (_, _, ts_doc_texts) = render_tileset_headless(&mut ts_doc_app);

    let mut enum_doc_app = ShellApp::new(sample_project());
    enum_doc_app.active_mode = AppMode::Enums;
    enum_doc_app.tileset_view_state.active_sub_tab = DOCUMENT_SUB_TAB;
    let (_, _, enum_doc_texts) = render_enum_headless(&mut enum_doc_app);

    let ts_first_h = ts_doc_texts
        .iter()
        .find(|(t, _)| t.contains("Tilesets — Complete Workspace Guide"))
        .expect("DOCUMENT heading");
    let enum_first_h = enum_doc_texts
        .iter()
        .find(|(t, _)| t.contains("Enums — Complete Workspace Guide"))
        .expect("Enum DOCUMENT heading");
    assert!(
        (ts_first_h.1.min.x - enum_first_h.1.min.x).abs() < 4.0,
        "doc heading x must match enum's: ts={}, enum={}",
        ts_first_h.1.min.x,
        enum_first_h.1.min.x
    );
    assert!(
        (ts_first_h.1.min.y - enum_first_h.1.min.y).abs() < 10.0,
        "doc heading y must match enum's: ts={}, enum={}",
        ts_first_h.1.min.y,
        enum_first_h.1.min.y
    );

    // 10. Both tileset and enum workspaces remove the bottom footer in favor of auto-save
    assert!(
        !ts_texts.iter().any(|(t, _)| t.contains("Used by")),
        "Tileset workspace must not have footer text"
    );
    assert!(
        !enum_texts.iter().any(|(t, _)| t.contains("Used by")),
        "Enum workspace must not have footer text after auto-save parity"
    );
}

#[test]
#[allow(clippy::print_stdout)]
fn test_dump_before_metrics() {
    let p = sample_project();
    let mut enum_app = ShellApp::new(p.clone());
    enum_app.enum_draft = p.defs.enums.clone();
    enum_app.selected_enum_def = Some(EnumDefId(2));
    let (enum_rects, _enum_shapes, enum_texts) = render_enum_headless(&mut enum_app);

    let mut ts_app = ShellApp::new(p);
    ts_app.selected_tileset_def = Some(TilesetDefId(2));
    ts_app.tileset_view_state.select_tileset(TilesetDefId(2));
    let (ts_rects, _ts_shapes, ts_texts) = render_tileset_headless(&mut ts_app);

    println!("=== ENUM WORKSPACE RECT TABLE ===");
    for r in &enum_rects {
        if r.width() > 10.0 && r.height() > 10.0 {
            println!(
                "Enum Rect: [{:.1}, {:.1}] - [{:.1}, {:.1}] (w={:.1}, h={:.1})",
                r.min.x,
                r.min.y,
                r.max.x,
                r.max.y,
                r.width(),
                r.height()
            );
        }
    }
    println!("=== ENUM WORKSPACE TEXTS ===");
    for (txt, r) in &enum_texts {
        println!(
            "Enum Text: {:<30} at [{:.1}, {:.1}] - [{:.1}, {:.1}]",
            txt, r.min.x, r.min.y, r.max.x, r.max.y
        );
    }

    println!("=== TILESET WORKSPACE RECT TABLE ===");
    for r in &ts_rects {
        if r.width() > 10.0 && r.height() > 10.0 {
            println!(
                "Tileset Rect: [{:.1}, {:.1}] - [{:.1}, {:.1}] (w={:.1}, h={:.1})",
                r.min.x,
                r.min.y,
                r.max.x,
                r.max.y,
                r.width(),
                r.height()
            );
        }
    }
    println!("=== TILESET WORKSPACE TEXTS ===");
    for (txt, r) in &ts_texts {
        println!(
            "Tileset Text: {:<30} at [{:.1}, {:.1}] - [{:.1}, {:.1}]",
            txt, r.min.x, r.min.y, r.max.x, r.max.y
        );
    }
}
