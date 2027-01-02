use egui::{vec2, Context, Pos2, RawInput, Rect};
use mv_core::defs::{EnumDef, EnumValueDef};
use mv_core::fields::{FieldType, FieldValue};
use mv_core::id::EnumDefId;
use mv_feature_entities::field_editors::{field_value_editor, FieldEditorContext};

fn max_visible_right(shape: &egui::Shape, clip_rect: Rect) -> f32 {
    let clamp = |r: Rect| {
        let vis = r.intersect(clip_rect);
        if vis.is_positive() {
            vis.max.x
        } else {
            0.0
        }
    };
    match shape {
        egui::Shape::Text(t) => clamp(t.visual_bounding_rect()),
        egui::Shape::Rect(r) => clamp(r.rect),
        egui::Shape::Circle(c) => clamp(Rect::from_center_size(
            c.center,
            vec2(c.radius * 2.0, c.radius * 2.0),
        )),
        egui::Shape::LineSegment { points, .. } => clamp(Rect::from_two_pos(points[0], points[1])),
        egui::Shape::Vec(v) => v
            .iter()
            .map(|c| max_visible_right(c, clip_rect))
            .fold(0.0, f32::max),
        _ => 0.0,
    }
}

fn find_button_y(shapes: &[egui::epaint::ClippedShape], label: &str) -> Option<f32> {
    fn walk(shape: &egui::Shape, label: &str) -> Option<f32> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().min.y)
            }
            egui::Shape::Vec(v) => v.iter().find_map(|c| walk(c, label)),
            _ => None,
        }
    }
    shapes.iter().find_map(|s| walk(&s.shape, label))
}

#[test]
fn array_enum_and_all_field_arrays_do_not_overflow_narrow_width() {
    let enum_id = EnumDefId(1);
    let mut enum_def = EnumDef::new(enum_id, "ItemKind");
    enum_def.values = vec![
        EnumValueDef {
            id: "HEALTH_LARGE".to_string(),
            name: "HEALTH_LARGE".to_string(),
            color: [220, 60, 60, 255],
            tile: None,
        },
        EnumValueDef {
            id: "HEALTH_SMALL".to_string(),
            name: "HEALTH_SMALL".to_string(),
            color: [60, 200, 90, 255],
            tile: None,
        },
    ];
    let enum_defs = [enum_def];

    let mut cases: Vec<(&str, FieldType, FieldValue)> = vec![
        (
            "Array<Enum>",
            FieldType::Array(Box::new(FieldType::Enum(enum_id))),
            FieldValue::Array(vec![
                FieldValue::Enum("HEALTH_LARGE".to_string()),
                FieldValue::Enum("HEALTH_SMALL".to_string()),
            ]),
        ),
        (
            "Array<String>",
            FieldType::Array(Box::new(FieldType::String)),
            FieldValue::Array(vec![
                FieldValue::String("very_long_string_value_for_wrap_test".to_string()),
                FieldValue::String("second".to_string()),
            ]),
        ),
        (
            "Array<FilePath>",
            FieldType::Array(Box::new(FieldType::FilePath)),
            FieldValue::Array(vec![FieldValue::FilePath(
                "assets/textures/some_very_long_path.png".to_string(),
            )]),
        ),
        (
            "Array<EntityRef>",
            FieldType::Array(Box::new(FieldType::EntityRef)),
            FieldValue::Array(vec![FieldValue::EntityRef(None)]),
        ),
        (
            "Array<Tile>",
            FieldType::Array(Box::new(FieldType::Tile)),
            FieldValue::Array(vec![FieldValue::Tile(None)]),
        ),
        (
            "Array<Color>",
            FieldType::Array(Box::new(FieldType::Color)),
            FieldValue::Array(vec![FieldValue::Color([255, 128, 64, 255])]),
        ),
        (
            "Array<Point>",
            FieldType::Array(Box::new(FieldType::Point)),
            FieldValue::Array(vec![
                FieldValue::Point(glam::IVec2::new(12, 34)),
                FieldValue::Point(glam::IVec2::new(56, 78)),
            ]),
        ),
        (
            "Array<Int>",
            FieldType::Array(Box::new(FieldType::Int)),
            FieldValue::Array(vec![FieldValue::Int(42), FieldValue::Int(99)]),
        ),
    ];

    let panel_w = 220.0;
    let ctx = Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    for (label, ftype, val) in &mut cases {
        let mut editor_ctx = FieldEditorContext::new(&enum_defs, &[]);
        editor_ctx.width = panel_w;
        editor_ctx.can_browse_file = true;
        editor_ctx.can_pick_canvas = true;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 600.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.set_width(panel_w);
            ui.set_max_width(panel_w);
            ui.push_id(*label, |ui| {
                field_value_editor(ui, val, ftype, &editor_ctx);
            });
        });
        out.textures_delta.clear();

        let right = out
            .shapes
            .iter()
            .map(|s| max_visible_right(&s.shape, s.clip_rect))
            .fold(0.0, f32::max);
        assert!(
            right <= panel_w + 2.0,
            "{label} overflowed narrow container ({panel_w}px): max_x={right}"
        );
        if *label == "Array<Enum>" {
            let idx_y = find_button_y(&out.shapes, "[0]").expect("[0] label y");
            let remove_y = find_button_y(&out.shapes, "-").expect("- button y");
            assert!(
                remove_y > idx_y + 18.0,
                "Array<Enum> action buttons must stack below the editor row when narrow: idx_y={idx_y}, remove_y={remove_y}"
            );
        }
    }
}
