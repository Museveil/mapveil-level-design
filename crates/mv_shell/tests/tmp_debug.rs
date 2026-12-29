use egui::{vec2, Context, Pos2, RawInput, Rect};
use glam::Vec2;
use mv_canvas::theme::{self, ThemeChoice};
use mv_core::defs::{EntityDef, EntityRenderMode};
use mv_core::fields::{FieldDef, FieldType, FieldValue};
use mv_core::id::EntityDefId;
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::entities::view::render_entity_view;
use mv_shell::ShellApp;

#[test]
#[allow(clippy::print_stdout)]
fn dbg_entity() {
    let mut project = Project::new("Entity Rect Test");
    for (id, name, color) in [
        (1, "Player", [96, 165, 250, 255]),
        (2, "Slime", [148, 200, 120, 255]),
        (3, "Chest", [240, 160, 60, 255]),
    ] {
        let mut def = EntityDef::new(EntityDefId::new(id), name);
        def.color = color;
        def.render_mode = EntityRenderMode::Rectangle;
        def.pivot = Vec2::new(0.5, 1.0);
        if id == 1 {
            def.fields = vec![
                FieldDef {
                    name: "health".into(),
                    field_type: FieldType::Int,
                    default_value: Some(FieldValue::Int(100)),
                    ..Default::default()
                },
                FieldDef {
                    name: "speed".into(),
                    field_type: FieldType::Float,
                    default_value: Some(FieldValue::Float(4.5)),
                    ..Default::default()
                },
            ];
        }
        project.defs.entities.push(def);
    }
    let mut app = ShellApp::new(project);
    app.active_mode = AppMode::Entities;
    app.entity_view_state.select_entity(EntityDefId::new(1));
    app.entity_view_state.selected_field_idx = Some(0);
    app.entity_view_state.collapse_settings = true;
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0));
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_entity_view(&mut app, ui),
    );
    out.textures_delta.clear();
    for cs in &out.shapes {
        match &cs.shape {
            egui::Shape::Text(t) => {
                let s = t.galley.text();
                println!("TXT {:?} pos={:?}", s, t.pos);
            }
            egui::Shape::Rect(r) => {
                let rr = r.rect;
                if rr.min.x > 480.0 && rr.max.x < 1114.0 && rr.width() > 220.0 && rr.min.y < 728.0 {
                    println!("RECT {:?} w={} h={}", rr, rr.width(), rr.height());
                }
            }
            _ => {}
        }
    }
}
