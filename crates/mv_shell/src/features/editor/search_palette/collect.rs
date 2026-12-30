//! Hit collection, icon mapping, and activation routing for the search palette.

use mv_canvas::icons::Icon;
use mv_core::command::DocKind;
use mv_core::search::{
    score_match, search_project, SearchCategory, SearchHitKind, SearchOptions, SearchScope,
};
use mv_ui_api::events::EditorEvent;

use super::{DisplayCategory, PaletteItem, PaletteScope, PaletteTarget};
use crate::features::editor::app_mode::AppMode;
use crate::features::editor::shell_app::ShellApp;
use crate::features::settings::SettingsCategory;

fn icon_for_hit(kind: SearchHitKind) -> (Icon, &'static str) {
    match kind {
        SearchHitKind::World(_) => (Icon::World, "WORLD"),
        SearchHitKind::Level { .. } => (Icon::Level, "LEVEL"),
        SearchHitKind::EntityInstance { .. } => (Icon::Entity, "ENTITY"),
        SearchHitKind::EntityDef(_) => (Icon::Entity, "DEF"),
        SearchHitKind::LayerDef(_) => (Icon::Layer, "LAYER"),
        SearchHitKind::EnumDef(_) => (Icon::Enum, "ENUM"),
        SearchHitKind::TilesetDef(_) => (Icon::Tileset, "TILESET"),
        SearchHitKind::LevelField(_) => (Icon::Sliders, "FIELD"),
    }
}

fn display_category_for_hit(kind: SearchHitKind) -> DisplayCategory {
    match kind.category() {
        SearchCategory::World => DisplayCategory::Worlds,
        SearchCategory::Level => DisplayCategory::Levels,
        SearchCategory::EntityInstance => DisplayCategory::Entities,
        SearchCategory::Definition => DisplayCategory::Definitions,
    }
}

fn collect_workspace_items(
    query: &str,
    enable_editor: bool,
    show_project_settings: bool,
) -> Vec<PaletteItem> {
    let trimmed = query.trim();
    if trimmed.starts_with('#') || trimmed.starts_with('@') || trimmed.starts_with(':') {
        return Vec::new();
    }
    let clean = trimmed.strip_prefix('>').unwrap_or(trimmed).trim();
    let q = clean.to_lowercase();
    let mut out = Vec::new();

    let workspaces: [(AppMode, &str, &str, Icon); 6] = [
        (
            AppMode::Editor,
            "Editor Workspace",
            "Level & world canvas editor",
            Icon::Pencil,
        ),
        (
            AppMode::Layers,
            "Layers Workspace",
            "Layer definitions & auto-rules",
            Icon::Layer,
        ),
        (
            AppMode::Entities,
            "Entities Workspace",
            "Entity definitions & fields",
            Icon::Entity,
        ),
        (
            AppMode::Tilesets,
            "Tilesets Workspace",
            "Tileset atlases & marking",
            Icon::Tileset,
        ),
        (
            AppMode::Enums,
            "Enums Workspace",
            "Enum definitions & values",
            Icon::Enum,
        ),
        (
            AppMode::Settings,
            "Settings Workspace",
            "Application & project settings",
            Icon::Settings,
        ),
    ];

    for (mode, title, subtitle, icon) in workspaces {
        if mode == AppMode::Editor && !enable_editor {
            continue;
        }
        if let Some(score) = score_match(&q, title, subtitle) {
            out.push(PaletteItem {
                category: DisplayCategory::Workspaces,
                icon,
                title: title.to_string(),
                subtitle: subtitle.to_string(),
                badge: "WORKSPACE",
                score: score + 5,
                target: PaletteTarget::Workspace(mode),
            });
        }
    }

    for cat in SettingsCategory::ALL {
        if cat.is_project() && !show_project_settings {
            continue;
        }
        let extra = format!("settings {}", cat.keywords());
        if let Some(score) = score_match(&q, cat.label(), &extra) {
            let group = if cat.is_project() {
                "Project Settings"
            } else {
                "Application Settings"
            };
            out.push(PaletteItem {
                category: DisplayCategory::Settings,
                icon: cat.icon(),
                title: cat.label().to_string(),
                subtitle: group.to_string(),
                badge: "SETTINGS",
                score,
                target: PaletteTarget::Settings(cat),
            });
        }
    }

    out
}

pub(super) fn collect_palette_items(app: &ShellApp) -> Vec<PaletteItem> {
    let raw_query = app.search_palette.query.trim();
    let workspace_prefix = raw_query.starts_with('>');
    let scope = if workspace_prefix {
        PaletteScope::Workspace
    } else {
        app.search_palette.scope
    };
    let prefs = &app.preferences.search;

    let active_level = app
        .session
        .active_level
        .or(match app.session.active_document {
            Some(DocKind::Level(id) | DocKind::IsolatedLevel(id)) => Some(id),
            _ => None,
        });
    let active_world = active_level
        .and_then(|lid| app.project.level_and_world(lid))
        .map(|(w, _)| w.id);

    let mut items = Vec::new();

    if scope != PaletteScope::Workspace && app.project_path.is_some() {
        let project_scope = match scope {
            PaletteScope::All => SearchScope::All,
            PaletteScope::Level => SearchScope::LevelsOnly,
            PaletteScope::World => SearchScope::WorldsOnly,
            PaletteScope::Defs => SearchScope::Definitions,
            PaletteScope::Workspace => unreachable!(),
        };
        let opts = SearchOptions {
            scope: project_scope,
            active_level,
            active_world,
            include_field_values: prefs.include_field_values,
            prioritize_active_context: prefs.prioritize_active_context,
            max_results: prefs.max_results.clamp(10, 200),
        };
        for hit in search_project(&app.project, raw_query, &opts) {
            let (icon, badge) = icon_for_hit(hit.kind);
            items.push(PaletteItem {
                category: display_category_for_hit(hit.kind),
                icon,
                title: hit.title,
                subtitle: hit.subtitle,
                badge,
                score: hit.score,
                target: PaletteTarget::Project(hit.kind),
            });
        }
    }

    if matches!(scope, PaletteScope::All | PaletteScope::Workspace) {
        let show_project_settings = app.project_path.is_some();
        items.extend(collect_workspace_items(
            raw_query,
            app.preferences.general.enable_editor_workspace,
            show_project_settings,
        ));
    }

    items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
    items.truncate(prefs.max_results.clamp(10, 200));
    items
}

pub(super) fn activate_item(app: &mut ShellApp, target: PaletteTarget) {
    match target {
        PaletteTarget::Project(kind) => match kind {
            SearchHitKind::World(wid) => {
                app.active_mode = AppMode::Editor;
                app.events
                    .push(EditorEvent::OpenDocument(DocKind::World(wid)));
            }
            SearchHitKind::Level { level_id, .. } => {
                app.active_mode = AppMode::Editor;
                app.events
                    .push(EditorEvent::OpenDocument(DocKind::IsolatedLevel(level_id)));
            }
            SearchHitKind::EntityInstance {
                level_id,
                entity_id,
                ..
            } => {
                app.active_mode = AppMode::Editor;
                app.events.push(EditorEvent::FocusEntity {
                    level_id,
                    entity_id,
                });
            }
            SearchHitKind::EntityDef(id) => {
                app.active_mode = AppMode::Entities;
                app.entity_view_state.selected_entity_id = Some(id);
            }
            SearchHitKind::LayerDef(id) => {
                app.active_mode = AppMode::Layers;
                app.layer_view_state.selected_layer_id = Some(id);
            }
            SearchHitKind::EnumDef(id) => {
                app.active_mode = AppMode::Enums;
                app.selected_enum_def = Some(id);
            }
            SearchHitKind::TilesetDef(id) => {
                app.active_mode = AppMode::Tilesets;
                app.tileset_view_state.select_tileset(id);
            }
            SearchHitKind::LevelField(_) => {
                app.active_mode = AppMode::Editor;
                app.events.push(EditorEvent::OpenLevelCustomFieldsModal);
            }
        },
        PaletteTarget::Workspace(mode) => {
            app.active_mode = mode;
        }
        PaletteTarget::Settings(cat) => {
            app.active_mode = AppMode::Settings;
            app.settings_view_state.selected_category = cat;
        }
    }
    app.search_palette.close();
}
