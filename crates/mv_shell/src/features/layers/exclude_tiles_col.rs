//! Bottom-left `EXCLUDE TILES` panel for the `AUTO TILE` workspace.
//!
//! Displays a flat, reorderable list of [`ExcludeTileDef`] entries for the
//! active layer. Each entry blocks matching tiles emitted by **earlier** rules.

use egui::{
    pos2, vec2, Button, Color32, CornerRadius, CursorIcon, Frame, Key, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_core::auto_rules::ExcludeTileDef;
use mv_core::defs::LayerDef;
use mv_core::layer::TileRef;
use mv_feature_layers::{
    AddExcludeTileCommand, AddRequireTileCommand, RemoveExcludeTileCommand,
    RemoveRequireTileCommand, ReorderExcludeTilesCommand, ReorderRequireTilesCommand,
    UpdateExcludeTileCommand, UpdateRequireTileCommand,
};
use mv_ui_api::AssetService;

use super::auto_tile_context_menu::{
    request_pointer_menu, secondary_click_pos, AutoTileContextTarget,
};
use super::rule_pattern_widget::draw_tile_ref_in_rect;
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::MenuItem;
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::reorder::Slot as DragSlot;
use crate::shared::ui::tile_picker::{TilePicker, TilePickerEvent, TilesetData};
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Whether the shared tile-filter panel is managing `Exclude Tiles` or `Require Tiles`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TileFilterMode {
    Exclude,
    Require,
}

impl TileFilterMode {
    fn from_target(target: AutoTileContextTarget) -> Self {
        match target {
            AutoTileContextTarget::RequirePanel | AutoTileContextTarget::RequireItem(_) => {
                Self::Require
            }
            _ => Self::Exclude,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Exclude => "Exclude",
            Self::Require => "Require",
        }
    }

    fn lower(self) -> &'static str {
        match self {
            Self::Exclude => "exclude",
            Self::Require => "require",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Exclude => Icon::Prohibit,
            Self::Require => Icon::CheckCircle,
        }
    }

    fn list<'a>(self, def: &'a LayerDef) -> &'a [ExcludeTileDef] {
        match self {
            Self::Exclude => &def.exclude_tiles,
            Self::Require => &def.require_tiles,
        }
    }

    fn usage_count(self, def: &LayerDef, uid: u32) -> usize {
        def.auto_rule_groups
            .iter()
            .flat_map(|g| &g.rules)
            .filter(|r| match self {
                Self::Exclude => r.exclude_pattern.contains(&uid),
                Self::Require => r.require_pattern.contains(&uid),
            })
            .count()
    }

    fn selected_uid(self, state: &mut LayerViewState) -> &mut Option<u32> {
        match self {
            Self::Exclude => &mut state.selected_exclude_uid,
            Self::Require => &mut state.selected_require_uid,
        }
    }

    fn active_uid(self, state: &mut LayerViewState) -> &mut Option<u32> {
        match self {
            Self::Exclude => &mut state.active_exclude_uid,
            Self::Require => &mut state.active_require_uid,
        }
    }

    fn renaming_uid(self, state: &mut LayerViewState) -> &mut Option<u32> {
        match self {
            Self::Exclude => &mut state.renaming_exclude_uid,
            Self::Require => &mut state.renaming_require_uid,
        }
    }

    fn rename_buf(self, state: &mut LayerViewState) -> &mut String {
        match self {
            Self::Exclude => &mut state.exclude_rename_buf,
            Self::Require => &mut state.require_rename_buf,
        }
    }

    fn copied(self, state: &mut LayerViewState) -> &mut Option<ExcludeTileDef> {
        match self {
            Self::Exclude => &mut state.copied_exclude_tile,
            Self::Require => &mut state.copied_require_tile,
        }
    }

    fn drag_state(
        self,
        state: &mut LayerViewState,
    ) -> &mut crate::shared::ui::drag_list::DragListState {
        match self {
            Self::Exclude => &mut state.exclude_drag,
            Self::Require => &mut state.require_drag,
        }
    }

    fn picker_slot(
        self,
        state: &mut LayerViewState,
    ) -> &mut Option<(mv_core::id::LayerDefId, u32, TilePicker)> {
        match self {
            Self::Exclude => &mut state.exclude_tile_picker,
            Self::Require => &mut state.require_tile_picker,
        }
    }

    fn exec_add(self, app: &mut ShellApp, layer_id: mv_core::id::LayerDefId, item: ExcludeTileDef) {
        match self {
            Self::Exclude => {
                app.execute_command(Box::new(AddExcludeTileCommand::new(layer_id, item)))
            }
            Self::Require => {
                app.execute_command(Box::new(AddRequireTileCommand::new(layer_id, item)))
            }
        }
    }

    fn exec_update(
        self,
        app: &mut ShellApp,
        layer_id: mv_core::id::LayerDefId,
        item: ExcludeTileDef,
    ) {
        match self {
            Self::Exclude => {
                app.execute_command(Box::new(UpdateExcludeTileCommand::new(layer_id, item)))
            }
            Self::Require => {
                app.execute_command(Box::new(UpdateRequireTileCommand::new(layer_id, item)))
            }
        }
    }

    fn exec_remove(self, app: &mut ShellApp, layer_id: mv_core::id::LayerDefId, uid: u32) {
        match self {
            Self::Exclude => {
                app.execute_command(Box::new(RemoveExcludeTileCommand::new(layer_id, uid)))
            }
            Self::Require => {
                app.execute_command(Box::new(RemoveRequireTileCommand::new(layer_id, uid)))
            }
        }
    }

    fn exec_reorder(
        self,
        app: &mut ShellApp,
        layer_id: mv_core::id::LayerDefId,
        from: usize,
        to: usize,
    ) {
        match self {
            Self::Exclude => app.execute_command(Box::new(ReorderExcludeTilesCommand::new(
                layer_id, from, to,
            ))),
            Self::Require => app.execute_command(Box::new(ReorderRequireTilesCommand::new(
                layer_id, from, to,
            ))),
        }
    }
}

/// Resolves the marker color for an [`ExcludeTileDef`].
pub(super) fn exclude_marker_color(item: &ExcludeTileDef, t: &Tokens) -> Color32 {
    match item.color {
        Some([r, g, b, _]) => Color32::from_rgb(r, g, b),
        None => t.accent,
    }
}

/// Resolves the marker color for a [`mv_core::auto_rules::RequireTileDef`].
pub(super) fn require_marker_color(
    item: &mv_core::auto_rules::RequireTileDef,
    t: &Tokens,
) -> Color32 {
    match item.color {
        Some([r, g, b, _]) => Color32::from_rgb(r, g, b),
        None => t.good,
    }
}

fn marker_color_for(mode: TileFilterMode, item: &ExcludeTileDef, t: &Tokens) -> Color32 {
    match mode {
        TileFilterMode::Exclude => exclude_marker_color(item, t),
        TileFilterMode::Require => require_marker_color(item, t),
    }
}

/// Pointer context-menu actions for the `EXCLUDE TILES` / `REQUIRE TILES` panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExcludeMenuAction {
    Add,
    Copy,
    Cut,
    Paste,
    Rename,
    Duplicate,
    Clear,
    Delete,
}

fn next_filter_uid(mode: TileFilterMode, def: &LayerDef) -> u32 {
    mode.list(def)
        .iter()
        .map(|e| e.uid)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn add_new_item(
    mode: TileFilterMode,
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let uid = next_filter_uid(mode, def);
    let item = ExcludeTileDef::new(uid, format!("{} {uid}", mode.label()));
    *mode.selected_uid(state) = Some(uid);
    *mode.renaming_uid(state) = None;
    mode.rename_buf(state).clear();
    mode.exec_add(app, def.id, item);
}

fn duplicate_item(
    mode: TileFilterMode,
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    source: ExcludeTileDef,
) {
    let uid = next_filter_uid(mode, def);
    let mut copy = source;
    copy.uid = uid;
    copy.name = format!("{} Copy", copy.name);
    *mode.selected_uid(state) = Some(uid);
    *mode.renaming_uid(state) = None;
    mode.rename_buf(state).clear();
    mode.exec_add(app, def.id, copy);
}

fn remove_item(
    mode: TileFilterMode,
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    uid: u32,
) {
    if *mode.selected_uid(state) == Some(uid) {
        *mode.selected_uid(state) = None;
    }
    if *mode.active_uid(state) == Some(uid) {
        *mode.active_uid(state) = None;
    }
    if *mode.renaming_uid(state) == Some(uid) {
        *mode.renaming_uid(state) = None;
        mode.rename_buf(state).clear();
    }
    mode.exec_remove(app, def.id, uid);
}

pub(super) fn context_menu_items(
    state: &LayerViewState,
    _def: &LayerDef,
    target: AutoTileContextTarget,
    item: Option<&ExcludeTileDef>,
) -> Vec<MenuItem<ExcludeMenuAction>> {
    let mode = TileFilterMode::from_target(target);
    let has_clip = match mode {
        TileFilterMode::Exclude => state.copied_exclude_tile.is_some(),
        TileFilterMode::Require => state.copied_require_tile.is_some(),
    };
    match target {
        AutoTileContextTarget::ExcludePanel | AutoTileContextTarget::RequirePanel => vec![
            MenuItem::action(
                ExcludeMenuAction::Add,
                format!("Add {} Tile", mode.label()),
                Icon::Add,
            ),
            MenuItem::separator(),
            MenuItem::action_enabled(
                has_clip,
                ExcludeMenuAction::Paste,
                format!("Paste {} Tile", mode.label()),
                Icon::Paste,
            ),
        ],
        AutoTileContextTarget::ExcludeItem(_) | AutoTileContextTarget::RequireItem(_) => {
            let has_tiles = item.is_some_and(|it| !it.tiles.is_empty());
            vec![
                MenuItem::action(ExcludeMenuAction::Copy, "Copy", Icon::Copy),
                MenuItem::action(ExcludeMenuAction::Cut, "Cut", Icon::Clear),
                MenuItem::action_enabled(has_clip, ExcludeMenuAction::Paste, "Paste", Icon::Paste),
                MenuItem::action(ExcludeMenuAction::Duplicate, "Duplicate", Icon::Duplicate),
                MenuItem::action(ExcludeMenuAction::Rename, "Rename", Icon::Pencil),
                MenuItem::separator(),
                MenuItem::action_enabled(
                    has_tiles,
                    ExcludeMenuAction::Clear,
                    "Clear Tiles",
                    Icon::Refresh,
                ),
                MenuItem::separator(),
                MenuItem::action(ExcludeMenuAction::Delete, "Delete", Icon::Delete),
            ]
        }
        _ => Vec::new(),
    }
}

pub(super) fn execute_context_menu_action(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    target: AutoTileContextTarget,
    item: Option<ExcludeTileDef>,
    action: ExcludeMenuAction,
) {
    let mode = TileFilterMode::from_target(target);
    match action {
        ExcludeMenuAction::Add => add_new_item(mode, app, state, def),
        ExcludeMenuAction::Copy => {
            if let Some(item) = item {
                *mode.copied(state) = Some(item);
            }
        }
        ExcludeMenuAction::Cut => {
            if let Some(item) = item {
                *mode.copied(state) = Some(item.clone());
                remove_item(mode, app, state, def, item.uid);
            }
        }
        ExcludeMenuAction::Paste => {
            if let Some(clip) = mode.copied(state).clone() {
                duplicate_item(mode, app, state, def, clip);
            }
        }
        ExcludeMenuAction::Rename => {
            if let Some(item) = item {
                *mode.selected_uid(state) = Some(item.uid);
                *mode.renaming_uid(state) = Some(item.uid);
                *mode.rename_buf(state) = item.name;
            }
        }
        ExcludeMenuAction::Duplicate => {
            if let Some(item) = item {
                duplicate_item(mode, app, state, def, item);
            }
        }
        ExcludeMenuAction::Clear => {
            if let Some(mut item) = item {
                if !item.tiles.is_empty() {
                    item.tiles.clear();
                    mode.exec_update(app, def.id, item);
                }
            }
        }
        ExcludeMenuAction::Delete => {
            if let Some(item) = item {
                remove_item(mode, app, state, def, item.uid);
            }
        }
    }
}

/// Renders the bottom-left `EXCLUDE TILES` panel inside the `AUTO TILE` workspace.
pub(super) fn render_exclude_tiles_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    interactive: bool,
) {
    render_tile_filter_panel(app, ui, t, state, def, interactive, TileFilterMode::Exclude);
}

/// Renders the bottom-left `REQUIRE TILES` panel inside the `AUTO TILE` workspace.
pub(super) fn render_require_tiles_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    interactive: bool,
) {
    render_tile_filter_panel(app, ui, t, state, def, interactive, TileFilterMode::Require);
}

fn render_tile_filter_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    interactive: bool,
    mode: TileFilterMode,
) {
    let panel_rect = ui.max_rect();
    let panel_w = ui.available_width().max(1.0);
    let pad = WORKSPACE_PADDING as i8;
    ui.set_min_width(panel_w);
    ui.set_max_width(panel_w);
    let label = mode.label();
    let lower = mode.lower();
    let icon = mode.icon();
    let items_slice = mode.list(def);

    // Header: count (left) and "+ Add" button (flush right)
    Frame::new()
        .fill(t.panel)
        .inner_margin(Margin::same(pad))
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(1.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} items", items_slice.len()))
                        .size(10.5)
                        .color(t.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            interactive,
                            Button::new(RichText::new("+ Add").size(10.5).color(t.ink_strong))
                                .min_size(vec2(52.0, 22.0))
                                .fill(t.sunken)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::same(3)),
                        )
                        .on_hover_text(format!("Add a new {label} Tile set"))
                        .clicked()
                    {
                        add_new_item(mode, app, state, def);
                    }
                });
            });
        });

    ui.painter().hline(
        ui.max_rect().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, t.line),
    );

    if !interactive {
        Frame::new().inner_margin(Margin::same(pad)).show(ui, |ui| {
            ui.label(
                RichText::new(format!(
                    "{label} Tiles require an Auto-Layer or IntGrid with auto rules."
                ))
                .size(10.5)
                .color(t.muted),
            );
        });
        return;
    }

    let mut scroll_style = egui::style::ScrollStyle::thin();
    scroll_style.floating_allocated_width = 0.0;
    ui.spacing_mut().scroll = scroll_style;

    let mut update_req: Option<ExcludeTileDef> = None;
    let mut open_picker_uid: Option<u32> = None;
    let mut reorder_req: Option<(usize, usize)> = None;
    let mut item_rects: Vec<(Rect, u32)> = Vec::new();
    let mut native_menu_rects: Vec<Rect> = Vec::new();

    ScrollArea::vertical()
        .id_salt((format!("auto_{lower}_tiles_scroll"), def.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let outer_w = ui.available_width().max(1.0);
            let avail_w = (outer_w - f32::from(pad) * 2.0).max(1.0);
            Frame::new().inner_margin(Margin::same(pad)).show(ui, |ui| {
                ui.set_min_width(avail_w);
                ui.set_max_width(avail_w);
                ui.spacing_mut().item_spacing.y = 5.0;

                if items_slice.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "No {lower} tiles. Right-click here to paste, or click + Add."
                        ))
                        .size(11.0)
                        .color(t.muted),
                    );
                    return;
                }

                let drag_theme = DragTheme::from_accent(t.accent);
                let display_slots = mode.drag_state(state).layout(items_slice.len());
                let mut slot_rects = Vec::with_capacity(items_slice.len());

                for slot in display_slots {
                    match slot {
                        DragSlot::Placeholder => {
                            let ph_h = mode.drag_state(state).row_size().map_or(52.0, |s| s.y);
                            let (ph_rect, _) =
                                ui.allocate_exact_size(vec2(avail_w, ph_h), Sense::hover());
                            paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                            slot_rects.push(ph_rect);
                        }
                        DragSlot::Item(idx) => {
                            let Some(item) = items_slice.get(idx) else {
                                continue;
                            };
                            let is_selected = *mode.selected_uid(state) == Some(item.uid);
                            let marker_col = marker_color_for(mode, item, t);
                            let usage = mode.usage_count(def, item.uid);

                            let card_pad = 8i8;
                            let card_inner_w = (avail_w - f32::from(card_pad) * 2.0).max(1.0);
                            let border = if is_selected {
                                Stroke::new(1.5, t.accent)
                            } else {
                                Stroke::new(1.5, t.line)
                            };
                            let fill = if is_selected {
                                theme::tint(t.accent, 0.14)
                            } else {
                                t.sunken
                            };

                            let mut draft = item.clone();
                            let mut item_dirty = false;
                            let mut drag_resp_opt = None;

                            let is_renaming = *mode.renaming_uid(state) == Some(item.uid);
                            let mut edit_resp_opt: Option<egui::Response> = None;
                            let frame_resp = Frame::new()
                                .fill(fill)
                                .stroke(border)
                                .corner_radius(CornerRadius::same(4))
                                .outer_margin(Margin::ZERO)
                                .inner_margin(Margin::same(card_pad))
                                .show(ui, |ui| {
                                    ui.set_min_width(card_inner_w);
                                    ui.set_max_width(card_inner_w);
                                    ui.spacing_mut().item_spacing.y = 4.0;

                                    let row_h = 22.0;
                                    let r1_gap = 4.0;
                                    let action_reserve: f32 = 34.0;
                                    ui.allocate_ui_with_layout(
                                        vec2(card_inner_w, row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = r1_gap;

                                            let (drag_rect, drag_resp) = ui.allocate_exact_size(
                                                vec2(12.0, row_h),
                                                Sense::drag(),
                                            );
                                            let drag_color =
                                                if drag_resp.hovered() || drag_resp.dragged() {
                                                    t.ink_strong
                                                } else {
                                                    t.muted
                                                };
                                            paint_icon(
                                                ui.painter(),
                                                drag_rect.center(),
                                                Icon::Drag,
                                                12.0,
                                                drag_color,
                                            );
                                            let drag_resp = drag_resp
                                                .on_hover_cursor(CursorIcon::Grab)
                                                .on_hover_text("Drag to reorder");
                                            drag_resp_opt = Some(drag_resp);

                                            let mut c32 = marker_col;
                                            let (sw_rect, sw_resp) = ui.allocate_exact_size(
                                                vec2(22.0, row_h),
                                                Sense::click(),
                                            );
                                            ui.painter().rect_filled(
                                                sw_rect,
                                                CornerRadius::same(3),
                                                t.bg,
                                            );
                                            ui.painter().rect_stroke(
                                                sw_rect,
                                                CornerRadius::same(3),
                                                Stroke::new(1.0, c32),
                                                StrokeKind::Inside,
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                sw_rect.center(),
                                                icon,
                                                12.0,
                                                c32,
                                            );
                                            native_menu_rects.push(sw_rect);
                                            sw_resp.context_menu(|ui| {
                                                if ui.color_edit_button_srgba(&mut c32).changed() {
                                                    draft.color =
                                                        Some([c32.r(), c32.g(), c32.b(), 255]);
                                                    item_dirty = true;
                                                }
                                            });
                                            sw_resp.on_hover_text(format!(
                                                "{label} marker (right-click to change color)"
                                            ));

                                            let name_w = (ui.available_width() - action_reserve)
                                                .max(32.0);
                                            let edit_resp = ui
                                                .allocate_ui_with_layout(
                                                    vec2(name_w, row_h),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if is_renaming {
                                                            let resp = ui.add_sized(
                                                                [name_w, row_h],
                                                                egui::TextEdit::singleline(
                                                                    mode.rename_buf(state),
                                                                )
                                                                .desired_width(name_w)
                                                                .margin(Margin::symmetric(4, 2))
                                                                .clip_text(true)
                                                                .hint_text(format!("{label} name")),
                                                            );
                                                            if !resp.has_focus() {
                                                                resp.request_focus();
                                                            }
                                                            Some(resp)
                                                        } else {
                                                            let fallback = format!("{label} name");
                                                            let display_name =
                                                                if draft.name.trim().is_empty() {
                                                                    fallback.as_str()
                                                                } else {
                                                                    draft.name.as_str()
                                                                };
                                                            let lbl_resp = ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(display_name)
                                                                        .size(11.5)
                                                                        .color(t.ink_strong),
                                                                )
                                                                .truncate()
                                                                .sense(Sense::click()),
                                                            );
                                                            if lbl_resp.double_clicked() {
                                                                *mode.selected_uid(state) =
                                                                    Some(item.uid);
                                                                *mode.renaming_uid(state) =
                                                                    Some(item.uid);
                                                                *mode.rename_buf(state) =
                                                                    draft.name.clone();
                                                            } else if lbl_resp.clicked() {
                                                                *mode.selected_uid(state) =
                                                                    Some(item.uid);
                                                            }
                                                            None
                                                        }
                                                    },
                                                )
                                                .inner;
                                            edit_resp_opt = edit_resp;

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    let action_resp = ui.add(
                                                        Button::new(
                                                            Icon::DotsThreeVertical.rich(
                                                                ui.ctx(),
                                                                13.0,
                                                                t.ink_strong,
                                                            ),
                                                        )
                                                        .frame(false)
                                                        .small()
                                                        .min_size(vec2(row_h, row_h)),
                                                    );
                                                    let action_tip = if usage > 0 {
                                                        format!(
                                                            "More actions (used by {usage} rule(s))"
                                                        )
                                                    } else {
                                                        "More actions (Rename, Duplicate, Delete...)"
                                                            .to_string()
                                                    };
                                                    let action_resp =
                                                        action_resp.on_hover_text(action_tip);
                                                    if action_resp.clicked() {
                                                        *mode.selected_uid(state) = Some(item.uid);
                                                        let target = match mode {
                                                            TileFilterMode::Exclude => {
                                                                AutoTileContextTarget::ExcludeItem(
                                                                    item.uid,
                                                                )
                                                            }
                                                            TileFilterMode::Require => {
                                                                AutoTileContextTarget::RequireItem(
                                                                    item.uid,
                                                                )
                                                            }
                                                        };
                                                        request_pointer_menu(
                                                            ui.ctx(),
                                                            def.id,
                                                            target,
                                                            pos2(
                                                                (action_resp.rect.right() - 180.0)
                                                                    .max(4.0),
                                                                action_resp.rect.bottom() + 2.0,
                                                            ),
                                                        );
                                                    }
                                                },
                                            );
                                        },
                                    );

                                    if let Some(edit_resp) = edit_resp_opt {
                                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                                        let escape = ui.input(|i| i.key_pressed(Key::Escape));
                                        let clicked_outside = ui.input(|i| {
                                            i.pointer.any_pressed()
                                                && i.pointer.interact_pos().is_some_and(|pos| {
                                                    !edit_resp.rect.contains(pos)
                                                })
                                        });
                                        if escape {
                                            *mode.renaming_uid(state) = None;
                                            mode.rename_buf(state).clear();
                                        } else if enter || edit_resp.lost_focus() || clicked_outside
                                        {
                                            let trimmed = mode.rename_buf(state).trim().to_string();
                                            if !trimmed.is_empty() && trimmed != draft.name {
                                                draft.name = trimmed;
                                                item_dirty = true;
                                            }
                                            *mode.renaming_uid(state) = None;
                                            mode.rename_buf(state).clear();
                                        }
                                        native_menu_rects.push(edit_resp.rect);
                                    }

                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                        let max_shown = 5usize;
                                        let mut rm_tile_idx: Option<usize> = None;
                                        for (ti, tref) in
                                            draft.tiles.iter().take(max_shown).enumerate()
                                        {
                                            let (tr, tre_resp) = ui.allocate_exact_size(
                                                vec2(20.0, 20.0),
                                                Sense::click(),
                                            );
                                            native_menu_rects.push(tr);
                                            ui.painter().rect_filled(
                                                tr,
                                                CornerRadius::same(2),
                                                t.bg,
                                            );
                                            draw_tile_ref_in_rect(
                                                app,
                                                ui.ctx(),
                                                ui.painter(),
                                                tr,
                                                Some(*tref),
                                                t.sunken,
                                            );
                                            ui.painter().rect_stroke(
                                                tr,
                                                CornerRadius::same(2),
                                                t.hairline(),
                                                StrokeKind::Inside,
                                            );
                                            if tre_resp
                                                .on_hover_text(format!(
                                                    "Tile #{} (right-click to remove)",
                                                    tref.tile_id
                                                ))
                                                .secondary_clicked()
                                            {
                                                rm_tile_idx = Some(ti);
                                            }
                                        }
                                        if draft.tiles.len() > max_shown {
                                            ui.label(
                                                RichText::new(format!(
                                                    "+{}",
                                                    draft.tiles.len() - max_shown
                                                ))
                                                .size(10.0)
                                                .color(t.muted),
                                            );
                                        }
                                        if ui
                                            .add(
                                                Button::new(
                                                    RichText::new("+ Tile").size(10.0).color(t.ink),
                                                )
                                                .min_size(vec2(40.0, 20.0))
                                                .fill(t.panel)
                                                .stroke(t.hairline())
                                                .corner_radius(CornerRadius::same(2)),
                                            )
                                            .on_hover_text(format!(
                                                "Add tile(s) to this {lower} set"
                                            ))
                                            .clicked()
                                        {
                                            open_picker_uid = Some(item.uid);
                                        }
                                        if let Some(ti) = rm_tile_idx {
                                            draft.tiles.remove(ti);
                                            item_dirty = true;
                                        }
                                    });
                                });

                            let card_rect = frame_resp.response.rect;
                            if ui.input(|i| i.pointer.primary_clicked())
                                && ui.rect_contains_pointer(card_rect)
                            {
                                *mode.selected_uid(state) = Some(item.uid);
                            }
                            if let Some(dr) = drag_resp_opt {
                                if dr.drag_started_by(egui::PointerButton::Primary) {
                                    mode.drag_state(state).begin(ui.ctx(), idx, card_rect);
                                }
                            }

                            if item_dirty {
                                update_req = Some(draft);
                            }
                            slot_rects.push(card_rect);
                            item_rects.push((card_rect, item.uid));
                        }
                    }
                }

                mode.drag_state(state).update(ui, &slot_rects, &drag_theme);
                if let DragOutcome::Dropped { from, to } = mode.drag_state(state).finish(ui) {
                    reorder_req = Some((from, to));
                }
            });
        });

    if let Some(pos) = secondary_click_pos(ui) {
        if panel_rect.contains(pos) {
            let over_native_menu = native_menu_rects.iter().any(|rect| rect.contains(pos));
            if !over_native_menu {
                let target = item_rects
                    .iter()
                    .rev()
                    .find(|(rect, _)| rect.contains(pos))
                    .map(|(_, uid)| match mode {
                        TileFilterMode::Exclude => AutoTileContextTarget::ExcludeItem(*uid),
                        TileFilterMode::Require => AutoTileContextTarget::RequireItem(*uid),
                    })
                    .unwrap_or(match mode {
                        TileFilterMode::Exclude => AutoTileContextTarget::ExcludePanel,
                        TileFilterMode::Require => AutoTileContextTarget::RequirePanel,
                    });
                request_pointer_menu(ui.ctx(), def.id, target, pos);
            }
        }
    }

    if let Some((from, to)) = reorder_req {
        mode.exec_reorder(app, def.id, from, to);
    }
    if let Some(uid) = open_picker_uid {
        let bound_ts = def.effective_tileset_ids();
        let ts_id = state
            .active_auto_tileset_id
            .or_else(|| bound_ts.first().copied())
            .or_else(|| app.project.defs.atlas_tilesets().next().map(|t| t.id));
        if let Some(ts_id) = ts_id {
            let mut picker = TilePicker::new();
            picker.set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
            picker.available_tilesets = bound_ts
                .iter()
                .filter_map(|id| {
                    app.project
                        .defs
                        .tileset(*id)
                        .map(|ts| (ts.id, ts.name.clone()))
                })
                .collect();
            picker.project_tilesets = app
                .project
                .defs
                .tilesets
                .iter()
                .map(|ts| (ts.id, ts.name.clone()))
                .collect();
            picker.close_on_backdrop_click = false;
            picker.close_on_pick = false;
            picker.open(Some(format!("{lower}:{uid}")), Some(ts_id), None);
            *mode.picker_slot(state) = Some((def.id, uid, picker));
            ui.ctx().request_repaint();
        }
    }
    if let Some(upd) = update_req {
        mode.exec_update(app, def.id, upd);
    }

    if open_picker_uid.is_none() {
        if let Some((pick_layer_id, pick_uid, mut picker)) = mode.picker_slot(state).take() {
            if pick_layer_id == def.id && picker.is_open {
                let ts_opt = picker
                    .tileset_id
                    .and_then(|ts_id| app.project.defs.tileset(ts_id).cloned().map(|d| (ts_id, d)));
                if let Some((ts_id, ts_def)) = ts_opt {
                    let ts_data = TilesetData::from(&ts_def);
                    let cols = app
                        .assets
                        .load_texture(ui.ctx(), &ts_def.path)
                        .ok()
                        .map(|tex| {
                            let tw = ts_def.tile_size.x.max(1);
                            let eff_w = (tex.size()[0] as u32)
                                .saturating_sub(ts_def.padding.saturating_mul(2));
                            ((eff_w + ts_def.spacing) / (tw + ts_def.spacing)).max(1)
                        })
                        .unwrap_or(1);
                    let cur = picker.selected_tile_rect;
                    picker.allow_right_click_unselect = true;
                    picker.close_on_backdrop_click = false;
                    picker.close_on_pick = false;
                    picker.selected_tile_ids = mode
                        .list(def)
                        .iter()
                        .find(|e| e.uid == pick_uid)
                        .map(|e| {
                            e.tiles
                                .iter()
                                .filter(|tr| tr.tileset_id == ts_id)
                                .map(|tr| tr.tile_id)
                                .collect()
                        })
                        .unwrap_or_default();
                    match picker.show(ui.ctx(), &ts_data, cur) {
                        TilePickerEvent::Selected(rect) => {
                            if let Some(existing) =
                                mode.list(def).iter().find(|e| e.uid == pick_uid)
                            {
                                let mut upd = existing.clone();
                                for dy in 0..rect.h.max(1) {
                                    for dx in 0..rect.w.max(1) {
                                        let tid = (rect.row + dy) * cols + (rect.col + dx);
                                        let tref = TileRef::new(ts_id, tid);
                                        if !upd.tiles.iter().any(|t| {
                                            t.tileset_id == tref.tileset_id
                                                && t.tile_id == tref.tile_id
                                        }) {
                                            upd.tiles.push(tref);
                                        }
                                    }
                                }
                                mode.exec_update(app, def.id, upd);
                            }
                            *mode.picker_slot(state) = Some((pick_layer_id, pick_uid, picker));
                        }
                        TilePickerEvent::SecondaryClicked(rect) => {
                            if let Some(existing) =
                                mode.list(def).iter().find(|e| e.uid == pick_uid)
                            {
                                let tid = rect.row * cols + rect.col;
                                let mut upd = existing.clone();
                                let before = upd.tiles.len();
                                upd.tiles
                                    .retain(|tr| !(tr.tileset_id == ts_id && tr.tile_id == tid));
                                if upd.tiles.len() != before {
                                    picker.selected_tile_ids.remove(&tid);
                                    mode.exec_update(app, def.id, upd);
                                }
                            }
                            *mode.picker_slot(state) = Some((pick_layer_id, pick_uid, picker));
                        }
                        TilePickerEvent::Closed => {
                            picker.close();
                        }
                        TilePickerEvent::None => {
                            *mode.picker_slot(state) = Some((pick_layer_id, pick_uid, picker));
                        }
                    }
                }
            }
        }
    }
}
