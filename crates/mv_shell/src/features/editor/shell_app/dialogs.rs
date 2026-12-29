//! Asynchronous native file dialogs, project creation flows, and unsaved-close confirmation modal.

use std::sync::Arc;

use mv_core::project::Project;

use super::project_io::fresh_iid_seed;
use super::{FileDialogAction, PendingFileDialog, ShellApp};
use crate::shared::file_dialog::{normalize_project_path, FileDialogOutcome, FileDialogService};

impl ShellApp {
    /// Replaces the backend used for native file dialogs.
    ///
    /// Tests and headless harnesses use this to inject a mock service.
    pub fn set_file_dialog_service(&mut self, service: Arc<dyn FileDialogService>) {
        self.file_dialogs = service;
    }

    /// Starts an asynchronous "Open project" dialog.
    pub fn request_open_project_dialog(&mut self) {
        if self.has_pending_dialog(FileDialogAction::OpenProject) {
            self.status_message = "Open dialog is already active".to_string();
            return;
        }

        tracing::info!("Requested open project dialog");
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::OpenProject,
            handle: self.file_dialogs.open_project(),
        });
        self.status_message = "Select a project file...".to_string();
    }

    /// Starts the New Project flow by validating the name and opening the Save dialog.
    pub fn request_new_project(&mut self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.launcher.error = Some("Project name is required".to_string());
            return;
        }
        if self.has_pending_dialog(FileDialogAction::NewProject) {
            return;
        }
        self.launcher.error = None;
        self.pending_new_project_name = Some(trimmed.to_string());
        let handle = self.file_dialogs.save_project_as();
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::NewProject,
            handle,
        });
    }

    /// Opens the separate native OS JSON Export window.
    pub fn open_export_window(&mut self) {
        self.export_window
            .open_for_project(&self.project.name, self.project_path.as_deref());
    }

    /// Opens an asynchronous native folder picker for the Export window.
    pub fn request_pick_export_folder(&mut self) {
        if self.has_pending_dialog(FileDialogAction::PickExportFolder) {
            return;
        }
        let handle = self.file_dialogs.pick_folder();
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::PickExportFolder,
            handle,
        });
    }

    /// Opens an asynchronous native folder picker for the Create Project view.
    pub fn request_pick_project_folder(&mut self) {
        if self.has_pending_dialog(FileDialogAction::PickProjectFolder) {
            return;
        }
        let handle = self.file_dialogs.pick_folder();
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::PickProjectFolder,
            handle,
        });
    }

    /// Creates a new project from `self.launcher.create_form`, automatically creating
    /// its subfolder when enabled, applying `default_grid_size`, saving `project.mvproj`,
    /// and handing off to the Editor subprocess when running in standalone mode.
    pub fn create_project_from_form(&mut self) -> Result<std::path::PathBuf, mv_io::IoError> {
        let name = self.launcher.create_form.name.trim().to_string();
        if name.is_empty() {
            return Err(mv_io::IoError::Corrupt {
                details: "Project name is required".to_string(),
                path: std::path::PathBuf::new(),
            });
        }
        let Some(project_path) = self.launcher.create_form.resolved_project_path() else {
            return Err(mv_io::IoError::Corrupt {
                details: "Project location is required".to_string(),
                path: std::path::PathBuf::new(),
            });
        };
        if let Some(parent) = project_path.parent() {
            if let Err(source) = std::fs::create_dir_all(parent) {
                return Err(mv_io::IoError::Fs {
                    path: parent.to_path_buf(),
                    source,
                });
            }
        }
        let grid_size = self.launcher.create_form.grid_size;
        let mut project = Project::new_seeded(&name, fresh_iid_seed());
        project.settings.default_grid_size =
            glam::UVec2::new(grid_size.x.max(4), grid_size.y.max(4));
        self.project = project;
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.enum_saved_revision = 0;
        self.enum_draft_revision = 0;
        self.enum_tileset_map.clear();
        self.enum_drafts.clear();
        self.enum_saved_defs.clear();
        self.enum_unsaved = false;
        self.session = Default::default();
        self.undo_stack.clear();
        self.open_documents.clear();
        self.save_project_to_path(&project_path)?;
        if self.launcher.standalone {
            self.launcher.pending_editor_launch = Some(Some(project_path.clone()));
            return Ok(project_path);
        }
        self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
        self.launcher.opened_settings_from_launcher = false;
        self.launcher.close();
        Ok(project_path)
    }

    /// Creates a brand-new empty project with `name`, saves it to `path`,
    /// switches to the Editor workspace, and closes the launcher.
    pub fn create_project_at(
        &mut self,
        name: &str,
        path: &std::path::Path,
    ) -> Result<(), mv_io::IoError> {
        let project = Project::new_seeded(name, fresh_iid_seed());
        self.project = project;
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.enum_saved_revision = 0;
        self.enum_draft_revision = 0;
        self.enum_tileset_map.clear();
        self.enum_drafts.clear();
        self.enum_saved_defs.clear();
        self.enum_unsaved = false;
        self.session = Default::default();
        self.undo_stack.clear();
        self.open_documents.clear();
        self.save_project_to_path(path)?;
        if self.launcher.standalone {
            self.launcher.pending_editor_launch = Some(Some(path.to_path_buf()));
            return Ok(());
        }
        self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
        self.launcher.opened_settings_from_launcher = false;
        self.launcher.close();
        Ok(())
    }

    /// Starts an asynchronous "Save project as" dialog.
    pub fn request_save_project_as_dialog(&mut self) {
        if self.has_pending_dialog(FileDialogAction::SaveProjectAs) {
            self.status_message = "Save As dialog is already active".to_string();
            return;
        }

        tracing::info!("Requested save project dialog");
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::SaveProjectAs,
            handle: self.file_dialogs.save_project_as(),
        });
        self.status_message = "Choose a destination for the project...".to_string();
    }

    /// Polls pending file dialogs and applies any completed results.
    ///
    /// Returns `true` when at least one dialog finished during this call.
    pub fn poll_file_dialogs(&mut self) -> bool {
        if self.pending_file_dialogs.is_empty() {
            return false;
        }

        let pending = std::mem::take(&mut self.pending_file_dialogs);
        let mut completed = Vec::new();
        let mut still_pending = Vec::with_capacity(pending.len());
        for dialog in pending {
            match dialog.handle.try_take() {
                Some(outcome) => completed.push((dialog.action, outcome)),
                None => still_pending.push(dialog),
            }
        }
        self.pending_file_dialogs = still_pending;

        let any_completed = !completed.is_empty();
        for (action, outcome) in completed {
            self.apply_file_dialog_outcome(action, outcome);
        }
        any_completed
    }

    fn has_pending_dialog(&self, action: FileDialogAction) -> bool {
        self.pending_file_dialogs
            .iter()
            .any(|dialog| dialog.action == action)
    }

    fn apply_file_dialog_outcome(&mut self, action: FileDialogAction, outcome: FileDialogOutcome) {
        match outcome {
            FileDialogOutcome::Selected(path) => match action {
                FileDialogAction::OpenProject => {
                    if self.launcher.standalone {
                        self.launcher.pending_editor_launch = Some(Some(path));
                        return;
                    }
                    if let Err(error) = self.open_target_from_path(&path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to open project from dialog"
                        );
                        self.status_message = format!("Failed to open project: {error}");
                    } else {
                        self.launcher.close();
                    }
                }
                FileDialogAction::SaveProjectAs => {
                    let path = normalize_project_path(path);
                    if let Err(error) = self.save_project_to_path(&path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to save project from dialog"
                        );
                        self.status_message = format!("Failed to save project: {error}");
                    }
                }
                FileDialogAction::NewProject => {
                    let name = self
                        .pending_new_project_name
                        .take()
                        .unwrap_or_else(|| "Untitled".to_string());
                    let path = normalize_project_path(path);
                    if let Err(error) = self.create_project_at(&name, &path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to create project from dialog"
                        );
                        self.launcher.error = Some(format!("Failed to create project: {error}"));
                        self.status_message = format!("Failed to create project: {error}");
                    }
                }
                FileDialogAction::PickProjectFolder => {
                    self.launcher.create_form.location = path.display().to_string();
                    self.launcher.create_form.error = None;
                }
                FileDialogAction::PickExportFolder => {
                    self.export_window.output_dir = path.display().to_string();
                    self.export_window.status = None;
                }
            },
            FileDialogOutcome::Cancelled => {
                if matches!(action, FileDialogAction::NewProject) {
                    self.pending_new_project_name = None;
                }
                tracing::info!("File dialog cancelled");
                self.status_message = "File dialog cancelled".to_string();
            }
            FileDialogOutcome::Unavailable => {
                if matches!(action, FileDialogAction::NewProject) {
                    self.pending_new_project_name = None;
                }
                tracing::warn!("File dialog unavailable in this environment");
                self.status_message =
                    "File dialog unavailable in this environment (headless mode)".to_string();
            }
        }
    }

    /// Requests closing the app window, prompting first if there are unsaved changes.
    pub fn request_close(&mut self, ctx: &egui::Context) {
        if self.is_dirty && !self.allow_close_with_unsaved && !self.launcher.visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_unsaved_close_dialog = true;
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Renders the confirmation dialog when closing the app with unsaved changes.
    pub(super) fn render_unsaved_close_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_unsaved_close_dialog {
            return;
        }
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum UnsavedCloseAction {
            Cancel,
            DontSave,
            SaveAndClose,
        }
        let buttons = [
            crate::shared::ui::modal::ModalButton::new(
                UnsavedCloseAction::Cancel,
                "Cancel",
                crate::shared::ui::modal::ModalButtonKind::Normal,
            ),
            crate::shared::ui::modal::ModalButton::new(
                UnsavedCloseAction::DontSave,
                "Don't Save",
                crate::shared::ui::modal::ModalButtonKind::Danger,
            ),
            crate::shared::ui::modal::ModalButton::new(
                UnsavedCloseAction::SaveAndClose,
                "Save & Close",
                crate::shared::ui::modal::ModalButtonKind::Primary,
            ),
        ];
        let result = crate::shared::ui::modal::modal(
            ctx,
            "unsaved_close_confirm_modal",
            crate::shared::ui::modal::ModalSpec {
                title: "Unsaved Changes".to_string(),
                body: |ui| {
                    ui.label(
                        "You have unsaved changes. Do you want to save before closing the application?",
                    );
                },
                buttons: &buttons,
                default_button: Some(UnsavedCloseAction::SaveAndClose),
                width: 440.0,
            },
        );
        match result {
            Some(UnsavedCloseAction::Cancel) => {
                self.show_unsaved_close_dialog = false;
            }
            Some(UnsavedCloseAction::DontSave) => {
                self.show_unsaved_close_dialog = false;
                self.allow_close_with_unsaved = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(UnsavedCloseAction::SaveAndClose) => {
                self.show_unsaved_close_dialog = false;
                if let Some(ref path) = self.project_path.clone() {
                    if let Err(e) = mv_io::save_project(&self.project, path) {
                        tracing::error!("Failed to save project before close: {e}");
                        self.status_message = format!("Failed to save project: {e}");
                    } else {
                        self.clear_dirty();
                        self.launcher.opened_settings_from_launcher = false;
                        self.status_message = format!("Saved project to {}", path.display());
                        self.allow_close_with_unsaved = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else {
                    tracing::warn!("Cannot save project before close: no project path configured");
                    self.status_message =
                        "Save failed: no project path configured (specify path or open project first)"
                            .to_string();
                }
            }
            None => {}
        }
    }
}
