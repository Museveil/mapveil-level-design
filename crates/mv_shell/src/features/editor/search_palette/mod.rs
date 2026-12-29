//! Global quick-search palette (Ctrl+K / Ctrl+F) covering levels,
//! worlds, entity instances, definitions, workspaces, and Settings categories.

mod collect;
mod render;

use egui::{CornerRadius, Id, Key, Order, Sense};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::search::SearchHitKind;

use crate::features::editor::app_mode::AppMode;
use crate::features::editor::shell_app::ShellApp;
use crate::features::settings::SettingsCategory;
use collect::{activate_item, collect_palette_items};
use render::render_palette_modal;

/// Active scope filter chip in the quick-search palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteScope {
    #[default]
    All,
    Level,
    World,
    Defs,
    Workspace,
}

impl PaletteScope {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Level,
        Self::World,
        Self::Defs,
        Self::Workspace,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Level => "Level",
            Self::World => "World",
            Self::Defs => "Defs",
            Self::Workspace => "Workspace",
        }
    }

    pub(super) const fn icon(self) -> Icon {
        match self {
            Self::All => Icon::Search,
            Self::Level => Icon::Level,
            Self::World => Icon::World,
            Self::Defs => Icon::Layer,
            Self::Workspace => Icon::Window,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Level,
            Self::Level => Self::World,
            Self::World => Self::Defs,
            Self::Defs => Self::Workspace,
            Self::Workspace => Self::All,
        }
    }
}

/// Persistent transient state for the global search palette modal.
#[derive(Debug, Clone, Default)]
pub struct SearchPaletteState {
    pub open: bool,
    pub query: String,
    pub scope: PaletteScope,
    pub selected_index: usize,
    pub focus_input: bool,
    /// Only scroll the results list to the selected row after keyboard navigation
    /// or query/scope changes, so mouse wheel / scrollbar scrolling stays put.
    pub scroll_to_selected: bool,
}

impl SearchPaletteState {
    /// Opens the palette pre-set to `scope` and focuses the search input.
    pub fn open_with_scope(&mut self, scope: PaletteScope) {
        self.open = true;
        self.scope = scope;
        self.selected_index = 0;
        self.focus_input = true;
        self.scroll_to_selected = true;
    }

    /// Closes the palette and clears focus flags.
    pub fn close(&mut self) {
        self.open = false;
        self.focus_input = false;
        self.scroll_to_selected = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum DisplayCategory {
    Worlds,
    Levels,
    Entities,
    Definitions,
    Workspaces,
    Settings,
}

impl DisplayCategory {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Worlds => "Worlds",
            Self::Levels => "Levels",
            Self::Entities => "Entities in Levels",
            Self::Definitions => "Definitions",
            Self::Workspaces => "Workspaces",
            Self::Settings => "Settings",
        }
    }

    pub(super) const fn icon(self) -> Icon {
        match self {
            Self::Worlds => Icon::World,
            Self::Levels => Icon::Level,
            Self::Entities => Icon::Entity,
            Self::Definitions => Icon::Layer,
            Self::Workspaces => Icon::Window,
            Self::Settings => Icon::Settings,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum PaletteTarget {
    Project(SearchHitKind),
    Workspace(AppMode),
    Settings(SettingsCategory),
}

#[derive(Debug, Clone)]
pub(super) struct PaletteItem {
    pub(super) category: DisplayCategory,
    pub(super) icon: Icon,
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) badge: &'static str,
    pub(super) score: i32,
    pub(super) target: PaletteTarget,
}

/// Renders the centered floating quick-search palette when open.
pub fn render_search_palette(app: &mut ShellApp, ctx: &egui::Context) {
    if !app.search_palette.open {
        return;
    }

    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let group_by_category = app.preferences.search.group_by_category;

    // Subtle dimmed backdrop; clicking outside closes the palette.
    let backdrop_resp = egui::Area::new(Id::new("search_palette_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                egui::Color32::from_black_alpha(110),
            );
            resp
        })
        .inner;
    if backdrop_resp.clicked() {
        app.search_palette.close();
        return;
    }

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.search_palette.close();
        return;
    }
    if ctx.input(|i| i.key_pressed(Key::Tab)) {
        app.search_palette.scope = app.search_palette.scope.next();
        app.search_palette.selected_index = 0;
        app.search_palette.focus_input = true;
        app.search_palette.scroll_to_selected = true;
    }

    let items = collect_palette_items(app);
    // Build display order so keyboard Up/Down always follows the visible order.
    let display_indices: Vec<usize> = if group_by_category {
        let mut order = Vec::with_capacity(items.len());
        let cats = [
            DisplayCategory::Levels,
            DisplayCategory::Worlds,
            DisplayCategory::Entities,
            DisplayCategory::Definitions,
            DisplayCategory::Workspaces,
            DisplayCategory::Settings,
        ];
        for cat in cats {
            for (i, item) in items.iter().enumerate() {
                if item.category == cat {
                    order.push(i);
                }
            }
        }
        order
    } else {
        (0..items.len()).collect()
    };

    if display_indices.is_empty() {
        app.search_palette.selected_index = 0;
    } else if app.search_palette.selected_index >= display_indices.len() {
        app.search_palette.selected_index = display_indices.len() - 1;
    }

    if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !display_indices.is_empty() {
        app.search_palette.selected_index =
            (app.search_palette.selected_index + 1) % display_indices.len();
        app.search_palette.scroll_to_selected = true;
    }
    if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !display_indices.is_empty() {
        app.search_palette.selected_index = if app.search_palette.selected_index == 0 {
            display_indices.len() - 1
        } else {
            app.search_palette.selected_index - 1
        };
        app.search_palette.scroll_to_selected = true;
    }

    let mut enter_target: Option<PaletteTarget> = None;
    if ctx.input(|i| i.key_pressed(Key::Enter)) {
        if let Some(&item_idx) = display_indices.get(app.search_palette.selected_index) {
            if let Some(item) = items.get(item_idx) {
                enter_target = Some(item.target.clone());
            }
        }
    }
    let chosen_target = render_palette_modal(
        app,
        ctx,
        &t,
        screen,
        group_by_category,
        &items,
        &display_indices,
    )
    .or(enter_target);

    if let Some(target) = chosen_target {
        activate_item(app, target);
    }
}
