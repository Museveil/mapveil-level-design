//! Shared dock panel lookup, icon/title mapping, and body rendering helpers.

use egui::Ui;
use mv_canvas::icons::Icon;
use mv_canvas::theme;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use crate::features::editor::shell_app::ShellApp;

/// Maps a [`PanelId`] to a semantic Fleiya icon for iconic rail & menus.
pub fn panel_icon_for_id(id: &PanelId) -> Icon {
    match id.as_str() {
        "project" => Icon::Tree,
        "layers" => Icon::Layer,
        "inspector" => Icon::Sliders,
        "tileset" | "tile_palette" => Icon::Tileset,
        "console" => Icon::Code,
        "entities" => Icon::Entity,
        "enums" => Icon::Enum,
        _ => Icon::Window,
    }
}

fn resolve_panel_id(app: &ShellApp, id: &PanelId) -> PanelId {
    if app.registry.find_panel(id).is_some() {
        id.clone()
    } else if id.as_str() == "tileset" {
        PanelId::new("tile_palette")
    } else if id.as_str() == "tile_palette" {
        PanelId::new("tileset")
    } else {
        id.clone()
    }
}

pub(crate) fn panel_title_and_drag(app: &ShellApp, panel_id: &PanelId) -> (String, bool) {
    let resolved = resolve_panel_id(app, panel_id);
    let panel_ref = app.registry.find_panel(&resolved);
    let title = if resolved.as_str() == "tileset" {
        // The combined palette is the dock for whichever layer is selected, so
        // its tab follows the layer kind instead of a fixed "Tileset" label.
        tileset_panel_title(active_layer_kind(app)).to_owned()
    } else {
        panel_ref
            .map(|p| p.title().to_owned())
            .unwrap_or_else(|| panel_id.as_str().to_owned())
    };
    let can_drag = panel_ref.is_none_or(|p| {
        p.can_dragable()
            && matches!(
                p.workspace_scope(),
                PanelWorkspaceScope::LevelEditor | PanelWorkspaceScope::Global
            )
    });
    (title, can_drag)
}

/// Tab title for the combined palette, derived from the active layer kind.
pub(super) fn tileset_panel_title(kind: Option<mv_core::layer::LayerKind>) -> &'static str {
    use mv_core::layer::LayerKind;
    match kind {
        Some(LayerKind::IntGrid) => "IntGrid",
        Some(LayerKind::Entities) => "Entities",
        Some(LayerKind::Auto) => "Auto Layer",
        Some(LayerKind::Parallax) => "Parallax",
        Some(LayerKind::Tiles) | None => "Tileset",
    }
}

/// Layer kind selected in the Layers panel, if any.
fn active_layer_kind(app: &ShellApp) -> Option<mv_core::layer::LayerKind> {
    let layer_id = app.session.active_layer?;
    app.project.defs.layer(layer_id).map(|def| def.kind)
}

pub(crate) fn render_panel_body(app: &mut ShellApp, ui: &mut Ui, id: &PanelId) {
    let target_id = resolve_panel_id(app, id);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(theme::PANEL_PAD, 8))
        .show(ui, |ui| {
            // Pin the body to the dock's current width. Without this a
            // horizontally laid-out toolbar or a long label can report a
            // larger minimum width, which makes the resizable side panel
            // grow by itself every frame it is shown.
            ui.set_width(ui.available_width());
            if let Some(panel) = app.registry.find_panel_mut(&target_id) {
                let mut cx = EditorCtx::new(
                    &app.project,
                    &app.undo_stack,
                    &app.session,
                    &mut app.events,
                    &mut app.pending_commands,
                    &*app.assets,
                );
                // Scope each docked panel body by its resolved PanelId so
                // multiple stacked panels (e.g. Inspector + Entities) never
                // collide on internal widget/ScrollArea IDs.
                ui.push_id(("dock_panel_body", &target_id), |ui| {
                    panel.ui(ui, &mut cx);
                });
            }
        });
}
