//! Preferences, theme, editor dock layout, and per-project open tab persistence.

use mv_canvas::theme::{self, ThemeSelection};
use mv_core::command::DocKind;

use super::ShellApp;
use crate::features::editor::dock_layout::ShellDockLayout;

impl ShellApp {
    /// Applies a new appearance selection immediately.
    pub fn set_theme(&mut self, ctx: &egui::Context, selection: impl Into<ThemeSelection>) {
        let selection = selection.into();
        self.theme_selection = selection;
        self.preferences.appearance.theme_family =
            crate::features::settings::theme::theme_family_pref(selection.family);
        self.preferences.appearance.theme =
            crate::features::settings::theme::theme_pref_from_mode(selection.mode);
        theme::apply(ctx, selection);
        self.save_preferences();
    }

    /// Loads user preferences from the OS config directory and applies them.
    pub fn init_preferences(&mut self, ctx: &egui::Context) {
        let path = mv_io::default_preferences_path();
        if let Some(ref p) = path {
            self.preferences = mv_io::load_preferences_or_default(p);
        }
        self.preferences_path = path;
        if let Some(loaded_layout) = Self::load_editor_layout(self.preferences_path.as_deref()) {
            self.dock_layout = loaded_layout;
        } else if let Some(mem_layout) = ShellDockLayout::load_from_memory(ctx) {
            self.dock_layout = mem_layout;
        }
        self.apply_preferences(ctx);
        self.active_mode = match self.preferences.general.default_workspace {
            mv_io::WorkspaceStartupMode::Editor => {
                if self.preferences.general.enable_editor_workspace {
                    crate::features::editor::app_mode::AppMode::Editor
                } else {
                    crate::features::editor::app_mode::AppMode::Enums
                }
            }
            mv_io::WorkspaceStartupMode::Enums => crate::features::editor::app_mode::AppMode::Enums,
            mv_io::WorkspaceStartupMode::Layers => {
                crate::features::editor::app_mode::AppMode::Layers
            }
            mv_io::WorkspaceStartupMode::Entities => {
                crate::features::editor::app_mode::AppMode::Entities
            }
            mv_io::WorkspaceStartupMode::Tilesets => {
                crate::features::editor::app_mode::AppMode::Tilesets
            }
            mv_io::WorkspaceStartupMode::Settings => {
                crate::features::editor::app_mode::AppMode::Settings
            }
        };
    }

    /// Applies current [`Self::preferences`] values to the active egui context and editor services.
    pub fn apply_preferences(&mut self, ctx: &egui::Context) {
        let selection = crate::features::settings::theme::theme_selection_from_prefs(
            self.preferences.appearance.theme_family,
            self.preferences.appearance.theme,
        );
        self.theme_selection = selection;
        theme::apply(ctx, selection);

        let scale = self.preferences.appearance.ui_scale.clamp(0.75, 2.0);
        if (ctx.zoom_factor() - scale).abs() > f32::EPSILON {
            ctx.set_zoom_factor(scale);
        }

        mv_ui_api::i18n::set_language(&self.preferences.general.language);
        self.godot_sync.apply_config(
            crate::features::editor::godot_sync::GodotSyncConfig {
                bind_lan: self.preferences.system.live_sync_allow_lan,
                port: self.preferences.system.live_sync_port.max(1),
                auth_token: self.preferences.system.live_sync_auth_token.clone(),
                share_assets: self.preferences.system.live_sync_share_assets,
            },
            Some(&self.project),
            self.project_path.as_deref(),
        );
    }

    /// Applies saved toolbar canvas toggles (`preferences.canvas`) to a newly opened document view.
    pub fn apply_canvas_prefs_to_doc<D: mv_ui_api::view::DocumentView>(
        prefs: &mv_io::CanvasPreferences,
        project: &mv_core::project::Project,
        doc: &mut D,
    ) {
        use mv_ui_api::view::CanvasViewCommand;
        let Some(info) = doc.canvas_view() else {
            return;
        };
        if info.grid_visible != prefs.show_grid_by_default {
            doc.handle_canvas_command(CanvasViewCommand::ToggleGrid, project);
        }
        if info.grid_snap != prefs.snap_to_grid_by_default {
            doc.handle_canvas_command(CanvasViewCommand::ToggleSnap, project);
        }
        if info.intgrid_overlay != prefs.show_intgrid_overlay {
            doc.handle_canvas_command(CanvasViewCommand::ToggleIntGridOverlay, project);
        }
        if info.collisions_visible != prefs.show_collisions {
            doc.handle_canvas_command(CanvasViewCommand::ToggleCollisions, project);
        }
        if info.auto_rules_visible != prefs.show_auto_rules {
            doc.handle_canvas_command(CanvasViewCommand::ToggleAutoRules, project);
        }
    }

    /// Persists [`Self::preferences`] to [`Self::preferences_path`] when configured.
    pub fn save_preferences(&mut self) {
        if let Some(ref path) = self.preferences_path {
            if let Err(err) = mv_io::save_preferences(&self.preferences, path) {
                tracing::error!(path = %path.display(), error = %err, "Failed to save preferences");
                self.status_message = format!("Failed to save preferences: {err}");
            }
        }
    }

    /// Saves `dock_layout` to disk alongside `preferences.json` and records open tabs.
    pub fn save_editor_layout(&mut self) {
        if let Some(path) = self
            .preferences_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|dir| dir.join("editor_layout.json"))
        {
            if let Err(err) = mv_io::save_editor_layout_file(&self.dock_layout, &path) {
                tracing::warn!("Failed to save editor layout: {err}");
            }
        }
        self.save_project_session_tabs();
    }

    /// Snapshots open editor tabs and the active tab for the current project into preferences.
    pub fn save_project_session_tabs(&mut self) {
        let Some(key) = self.project_path.as_ref().map(|p| p.display().to_string()) else {
            return;
        };
        let active_doc = self.resolve_active_document();
        let mut tabs = Vec::new();
        let mut active_index = None;
        for (_, doc_kind) in self.dock_state.iter_all_tabs() {
            let (kind_str, id) = match doc_kind {
                DocKind::Level(lid) => ("level", lid.0),
                DocKind::IsolatedLevel(lid) => ("isolated_level", lid.0),
                DocKind::World(wid) => ("world", wid.0),
                _ => continue,
            };
            let (in_world_mode, active_level_id) = self
                .open_documents
                .get(doc_kind)
                .and_then(|v| {
                    v.as_any().and_then(|a| {
                        a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
                    })
                })
                .map(|u| (u.in_world_mode, Some(u.active_level_id.0)))
                .unwrap_or((matches!(doc_kind, DocKind::World(_)), None));
            if active_doc == Some(*doc_kind) {
                active_index = Some(tabs.len());
            }
            tabs.push(mv_io::SavedProjectTab {
                kind: kind_str.to_string(),
                id,
                in_world_mode,
                active_level_id,
            });
        }
        if tabs.is_empty() {
            self.preferences.project_sessions.remove(&key);
        } else {
            self.preferences
                .project_sessions
                .insert(key, mv_io::ProjectSessionTabs { tabs, active_index });
        }
        self.save_preferences();
    }

    /// Restores previously open editor tabs and active tab for the current project.
    /// Returns `true` if at least one tab was restored.
    pub fn restore_project_session_tabs(&mut self) -> bool {
        let Some(key) = self.project_path.as_ref().map(|p| p.display().to_string()) else {
            return false;
        };
        let Some(saved) = self.preferences.project_sessions.get(&key).cloned() else {
            return false;
        };
        let mut restored_kinds: Vec<DocKind> = Vec::new();
        for entry in &saved.tabs {
            let doc_kind = match entry.kind.as_str() {
                "level" => {
                    let lid = mv_core::id::LevelId::new(entry.id);
                    if self.project.level(lid).is_some() {
                        Some(DocKind::Level(lid))
                    } else {
                        None
                    }
                }
                "isolated_level" => {
                    let lid = mv_core::id::LevelId::new(entry.id);
                    if self.project.level(lid).is_some() {
                        Some(DocKind::IsolatedLevel(lid))
                    } else {
                        None
                    }
                }
                "world" => {
                    let wid = mv_core::id::WorldId::new(entry.id);
                    if self.project.world(wid).is_some() {
                        Some(DocKind::World(wid))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let Some(kind) = doc_kind else {
                continue;
            };
            self.open_document(kind);
            if let Some(doc) = self.open_documents.get_mut(&kind) {
                if let Some(unified) = doc
                    .as_any_mut()
                    .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                {
                    if entry.in_world_mode {
                        if let Some(lvl_id) = entry
                            .active_level_id
                            .map(mv_core::id::LevelId::new)
                            .filter(|lid| self.project.level(*lid).is_some())
                        {
                            unified.active_level_id = lvl_id;
                        }
                        if !unified.in_world_mode {
                            unified.enter_world(&self.project);
                        }
                    } else if let Some(lvl_id) = entry
                        .active_level_id
                        .map(mv_core::id::LevelId::new)
                        .filter(|lid| self.project.level(*lid).is_some())
                    {
                        if unified.in_world_mode || unified.active_level_id != lvl_id {
                            let mut cx = mv_ui_api::context::EditorCtx::new(
                                &self.project,
                                &self.undo_stack,
                                &self.session,
                                &mut self.events,
                                &mut self.pending_commands,
                                &*self.assets,
                            );
                            unified.enter_level(lvl_id, &mut cx);
                        }
                    }
                }
            }
            restored_kinds.push(kind);
        }
        if restored_kinds.is_empty() {
            return false;
        }
        let target = saved
            .active_index
            .and_then(|i| restored_kinds.get(i).copied())
            .or_else(|| restored_kinds.last().copied());
        if let Some(kind) = target {
            self.focus_document(kind);
            self.session.active_document = Some(kind);
            self.session.active_level =
                if let DocKind::Level(lid) | DocKind::IsolatedLevel(lid) = kind {
                    Some(lid)
                } else {
                    None
                };
        }
        true
    }

    fn load_editor_layout(prefs_path: Option<&std::path::Path>) -> Option<ShellDockLayout> {
        let path = prefs_path?.parent()?.join("editor_layout.json");
        mv_io::load_editor_layout_file(&path)
    }

    /// Records `path` as the most recent project in preferences.
    ///
    /// The display name is derived from the path so two projects sharing the
    /// default `project.mvproj` file name stay distinguishable.
    pub(super) fn record_recent_project(&mut self, path: &std::path::Path) {
        let name = if !self.project.name.trim().is_empty() && self.project.name != "Untitled" {
            self.project.name.trim().to_string()
        } else {
            mv_io::recent_project_name(path)
        };
        let opened_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        let iid = if self.project.iid.is_empty() {
            None
        } else {
            Some(self.project.iid.as_str())
        };
        mv_io::record_recent_project_with_iid(
            &mut self.preferences.general.recent_projects,
            path,
            &name,
            iid,
            opened_at,
        );
    }
}
