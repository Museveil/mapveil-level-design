//! Universal tile custom data modal dialog component.
//!
//! Renders a modal dialog allowing users to view, associate, edit and delete
//! arbitrary string data (such as JSON, XML, numbers or text) for a specific tile.

use egui::{Context, Ui};
use mv_canvas::theme::Tokens;
use mv_core::id::TilesetDefId;

/// State for managing the custom data dialog.
#[derive(Debug, Clone, Default)]
pub struct CustomDataDialogState {
    pub is_open: bool,
    pub tileset_id: Option<TilesetDefId>,
    pub tile_id: u32,
    pub shape_id: Option<u32>,
    pub title_override: Option<String>,
    pub text_buffer: String,
    pub original_text: String,
    pub should_focus: bool,
}

impl CustomDataDialogState {
    /// Opens the dialog for a specific tile and populates it with the existing data.
    pub fn open(&mut self, tileset_id: TilesetDefId, tile_id: u32, current_data: Option<&str>) {
        self.is_open = true;
        self.tileset_id = Some(tileset_id);
        self.tile_id = tile_id;
        self.shape_id = None;
        self.title_override = None;
        let text = current_data.unwrap_or("").to_string();
        self.text_buffer = text.clone();
        self.original_text = text;
        self.should_focus = true;
    }

    /// Opens the dialog for a specific collision shape on a tile.
    pub fn open_for_shape(
        &mut self,
        tileset_id: TilesetDefId,
        tile_id: u32,
        shape_id: u32,
        current_data: Option<&str>,
    ) {
        self.is_open = true;
        self.tileset_id = Some(tileset_id);
        self.tile_id = tile_id;
        self.shape_id = Some(shape_id);
        self.title_override = Some(format!("TILE #{tile_id} SHAPE #{shape_id} CUSTOM DATA"));
        let text = current_data.unwrap_or("").to_string();
        self.text_buffer = text.clone();
        self.original_text = text;
        self.should_focus = true;
    }

    /// Closes the dialog.
    pub fn close(&mut self) {
        self.is_open = false;
        self.should_focus = false;
        self.shape_id = None;
        self.title_override = None;
    }
}

/// Action resulting from interacting with the custom data modal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomDataOutcome {
    /// Save custom data and close dialog.
    Save(String),
    /// Delete/clear custom data and close dialog.
    Delete,
    /// Cancel and close dialog without saving.
    Cancel,
}

/// Renders the custom data modal dialog if open.
pub fn render_custom_data_dialog<F>(
    ctx: &Context,
    t: &Tokens,
    state: &mut CustomDataDialogState,
    preview: Option<F>,
) -> Option<CustomDataOutcome>
where
    F: FnOnce(&mut Ui),
{
    if !state.is_open {
        return None;
    }

    let title = state
        .title_override
        .clone()
        .unwrap_or_else(|| format!("TILE {} CUSTOM DATA", state.tile_id));
    let mut shared = super::text_editor_dialog::TextEditorDialogState {
        is_open: true,
        title,
        info: super::text_editor_dialog::CUSTOM_DATA_INFO.to_string(),
        delete_tooltip: "Delete custom data for this tile".to_string(),
        text_buffer: state.text_buffer.clone(),
        original_text: state.original_text.clone(),
        should_focus: state.should_focus,
    };
    let result = super::text_editor_dialog::render_text_editor_dialog(
        ctx,
        t,
        "custom_data_text_editor",
        &mut shared,
        preview,
    );
    state.text_buffer = shared.text_buffer;
    state.should_focus = shared.should_focus;
    state.is_open = shared.is_open;

    let outcome = match result? {
        super::text_editor_dialog::TextEditorOutcome::Save(text) => CustomDataOutcome::Save(text),
        super::text_editor_dialog::TextEditorOutcome::Delete => CustomDataOutcome::Delete,
        super::text_editor_dialog::TextEditorOutcome::Cancel => CustomDataOutcome::Cancel,
    };
    state.close();
    Some(outcome)
}
