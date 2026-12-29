//! Built-in non-deletable Mini Camera card pinned at the top of the Parallax panel.

use egui::{
    vec2, Align, Button, ComboBox, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::id::{EntityId, LevelId};
use mv_core::layer::LayerData;
use mv_core::parallax::ParallaxCamera;
use mv_feature_layers::UpdateParallaxCameraCommand;
use mv_ui_api::context::EditorCtx;

/// Renders the pinned non-deletable Mini Camera card with Reset and Follow Entity selector.
pub(super) fn render_mini_camera_card(
    ui: &mut Ui,
    t: &Tokens,
    cx: &mut EditorCtx,
    level_id: LevelId,
) {
    let Some(level) = cx.project().level(level_id) else {
        return;
    };
    let cam: ParallaxCamera = level.parallax_camera;
    let delta = cam.resolved_delta(level);

    // Collect every entity instance present in this level for the Follow Entity dropdown.
    let mut entities: Vec<(EntityId, String)> = Vec::new();
    for inst in &level.layers {
        if let LayerData::Entities(list) = &inst.data {
            for ent in list {
                let def_name = cx
                    .project()
                    .defs
                    .entity(ent.def_id)
                    .map(|d| d.name.as_str())
                    .unwrap_or("Entity");
                entities.push((ent.id, format!("{def_name} #{}", ent.id.0)));
            }
        }
    }

    let current_follow_label = match cam.follow_entity {
        Some(eid) => entities
            .iter()
            .find(|(id, _)| *id == eid)
            .map(|(_, name)| name.as_str())
            .unwrap_or("Missing entity"),
        None => "Free (manual)",
    };

    let mut pending_cam: Option<ParallaxCamera> = None;

    Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.accent))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(Icon::MapPin.rich(ui.ctx(), 13.0, t.accent_ink));
                ui.label(
                    RichText::new("MINI CAMERA")
                        .size(10.5)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(Icon::Reset.rich(ui.ctx(), 12.0, t.ink))
                                .frame(false)
                                .min_size(vec2(20.0, 20.0)),
                        )
                        .on_hover_text("Reset Mini Camera to level center")
                        .clicked()
                    {
                        pending_cam = Some(ParallaxCamera {
                            pos: glam::Vec2::ZERO,
                            view_size: cx.project().settings.default_camera_size,
                            follow_entity: None,
                        });
                    }
                });
            });
            ui.label(
                RichText::new(format!(
                    "View: {}×{}  ·  Pos: ({:.0}, {:.0})",
                    cam.view_size.x, cam.view_size.y, delta.x, delta.y
                ))
                .size(9.5)
                .color(t.muted),
            );
            ui.add_space(4.0);
            let combo_w = ui.available_width().max(60.0);
            ComboBox::from_id_salt(("parallax_cam_follow", level_id))
                .selected_text(current_follow_label)
                .width(combo_w)
                .show_ui(ui, |ui| {
                    if ui
                        .combo_item(cam.follow_entity.is_none(), "Free (manual)")
                        .clicked()
                    {
                        pending_cam = Some(ParallaxCamera {
                            follow_entity: None,
                            ..cam
                        });
                    }
                    for (eid, label) in &entities {
                        if ui
                            .combo_item(cam.follow_entity == Some(*eid), label)
                            .clicked()
                        {
                            pending_cam = Some(ParallaxCamera {
                                follow_entity: Some(*eid),
                                ..cam
                            });
                        }
                    }
                });
        });

    if let Some(next_cam) = pending_cam {
        cx.exec(UpdateParallaxCameraCommand::new(level_id, next_cam));
    }
}
