//! Mapveil visual design system.
//!
//! The visual language is adapted from ArtCraft Launcher: hard edges, 1 px
//! hairlines, Archivo display type, Inter body text, and Geist Mono HUD labels.
//! Widgets should read [`Tokens::get`] instead of hard-coding a colour.

mod fonts;
mod palettes_core;
mod palettes_extra;
mod style;
#[cfg(test)]
mod tests;

use egui::{Color32, Id, Stroke};

pub use self::fonts::{
    brand, brand_for, display, display_for, family_for, install_fonts, medium, medium_for, mono,
    mono_bold, mono_bold_for, mono_for, semibold, semibold_for,
};
pub use self::style::{apply, apply_form_style, form_text_edit, FORM_CONTROL_H};

/// Appearance preference selected by the user (PhotoCraft Studio/Pro/Soft palettes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the operating system (PhotoCraft Studio Dark / Light).
    #[default]
    System,
    /// PhotoCraft Studio Dark (near-black surfaces with soft violet accent).
    Dark,
    /// PhotoCraft Studio Light.
    Light,
    /// PhotoCraft Pro Dark (Photoshop-style flat charcoal).
    ProDark,
    /// PhotoCraft Pro Medium Gray (Photoshop default medium gray).
    ProMedium,
    /// PhotoCraft Pro Light.
    ProLight,
    /// PhotoCraft Soft Dark (muted violet-grey low-contrast dark).
    SoftDark,
    /// PhotoCraft Soft Light (pale violet-grey low-contrast light).
    SoftLight,
    /// PhotoCraft Solarized Dark.
    SolarizedDark,
}

impl ThemeChoice {
    /// All choices, including the legacy palettes kept for preference files.
    pub const ALL: [Self; 9] = [
        Self::System,
        Self::Dark,
        Self::Light,
        Self::ProDark,
        Self::ProMedium,
        Self::ProLight,
        Self::SoftDark,
        Self::SoftLight,
        Self::SolarizedDark,
    ];

    /// Short label for menus.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (Studio)",
            Self::Dark => "Studio (Dark)",
            Self::Light => "Studio (Light)",
            Self::ProDark => "Pro (Dark)",
            Self::ProMedium => "Pro (Medium Gray)",
            Self::ProLight => "Pro (Light)",
            Self::SoftDark => "Soft Dark",
            Self::SoftLight => "Soft Light",
            Self::SolarizedDark => "Solarized Dark",
        }
    }

    /// Resolves the [`Tokens`] palette for this choice given whether OS is dark.
    pub const fn tokens(self, system_is_dark: bool) -> Tokens {
        match self {
            Self::System => {
                if system_is_dark {
                    Tokens::DARK
                } else {
                    Tokens::LIGHT
                }
            }
            Self::Dark => Tokens::DARK,
            Self::Light => Tokens::LIGHT,
            Self::ProDark => Tokens::PRO_DARK,
            Self::ProMedium => Tokens::PRO_MEDIUM,
            Self::ProLight => Tokens::PRO_LIGHT,
            Self::SoftDark => Tokens::SOFT_DARK,
            Self::SoftLight => Tokens::SOFT_LIGHT,
            Self::SolarizedDark => Tokens::SOLARIZED_DARK,
        }
    }
}

impl From<ThemeChoice> for ThemeSelection {
    fn from(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::System => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::System,
            },
            ThemeChoice::Dark | ThemeChoice::ProDark | ThemeChoice::ProMedium => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Dark,
            },
            ThemeChoice::Light | ThemeChoice::ProLight | ThemeChoice::SoftLight => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Light,
            },
            ThemeChoice::SoftDark => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Dark,
            },
            ThemeChoice::SolarizedDark => Self {
                family: ThemeFamily::Solarized,
                mode: ThemeMode::Dark,
            },
        }
    }
}

/// Dark/light/system mode applied to the selected [`ThemeFamily`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// Follow the operating system's dark/light preference.
    #[default]
    System,
    /// Use the family's dark palette.
    Dark,
    /// Use the family's light palette.
    Light,
}

impl ThemeMode {
    /// All modes, in picker order.
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    /// Label for the mode picker and tooltips.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Follow System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    /// Icon for the 1:1 mode buttons.
    pub const fn icon(self) -> crate::icons::Icon {
        match self {
            Self::System => crate::icons::Icon::Monitor,
            Self::Dark => crate::icons::Icon::Moon,
            Self::Light => crate::icons::Icon::Sun,
        }
    }
}

/// Bundled theme families. Each family ships a dark and a light palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeFamily {
    /// Mapveil's own Studio palette.
    #[default]
    Studio,
    /// Catppuccin (MIT).
    Catppuccin,
    /// Nord (MIT).
    Nord,
    /// Gruvbox (MIT).
    Gruvbox,
    /// Dracula (MIT).
    Dracula,
    /// Tokyo Night (MIT).
    TokyoNight,
    /// One Dark / One Light (MIT).
    OneDark,
    /// Solarized (MIT).
    Solarized,
    /// Rosé Pine (MIT).
    RosePine,
    /// Kanagawa (MIT).
    Kanagawa,
    /// Everforest (MIT).
    Everforest,
}

impl ThemeFamily {
    /// All families, in combo-box order.
    pub const ALL: [Self; 11] = [
        Self::Studio,
        Self::Catppuccin,
        Self::Nord,
        Self::Gruvbox,
        Self::Dracula,
        Self::TokyoNight,
        Self::OneDark,
        Self::Solarized,
        Self::RosePine,
        Self::Kanagawa,
        Self::Everforest,
    ];

    /// Display name in the theme picker.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Studio => "Studio",
            Self::Catppuccin => "Catppuccin",
            Self::Nord => "Nord",
            Self::Gruvbox => "Gruvbox",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::OneDark => "One Dark",
            Self::Solarized => "Solarized",
            Self::RosePine => "Rosé Pine",
            Self::Kanagawa => "Kanagawa",
            Self::Everforest => "Everforest",
        }
    }

    /// The family's dark palette.
    pub const fn dark_tokens(self) -> Tokens {
        match self {
            Self::Studio => Tokens::DARK,
            Self::Catppuccin => Tokens::CATPPUCCIN_MOCHA,
            Self::Nord => Tokens::NORD_DARK,
            Self::Gruvbox => Tokens::GRUVBOX_DARK,
            Self::Dracula => Tokens::DRACULA_DARK,
            Self::TokyoNight => Tokens::TOKYO_NIGHT_DARK,
            Self::OneDark => Tokens::ONE_DARK,
            Self::Solarized => Tokens::SOLARIZED_DARK,
            Self::RosePine => Tokens::ROSE_PINE_MAIN,
            Self::Kanagawa => Tokens::KANAGAWA_WAVE,
            Self::Everforest => Tokens::EVERFOREST_DARK,
        }
    }

    /// The family's light palette.
    pub const fn light_tokens(self) -> Tokens {
        match self {
            Self::Studio => Tokens::LIGHT,
            Self::Catppuccin => Tokens::CATPPUCCIN_LATTE,
            Self::Nord => Tokens::NORD_LIGHT,
            Self::Gruvbox => Tokens::GRUVBOX_LIGHT,
            Self::Dracula => Tokens::DRACULA_ALUCARD,
            Self::TokyoNight => Tokens::TOKYO_NIGHT_DAY,
            Self::OneDark => Tokens::ONE_LIGHT,
            Self::Solarized => Tokens::SOLARIZED_LIGHT,
            Self::RosePine => Tokens::ROSE_PINE_DAWN,
            Self::Kanagawa => Tokens::KANAGAWA_LOTUS,
            Self::Everforest => Tokens::EVERFOREST_LIGHT,
        }
    }
}

/// A theme family plus the mode that selects its dark or light palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemeSelection {
    /// Theme family to render.
    pub family: ThemeFamily,
    /// Which variant of the family to use.
    pub mode: ThemeMode,
}

impl ThemeSelection {
    /// Editor default: Studio in dark mode.
    pub const DEFAULT: Self = Self {
        family: ThemeFamily::Studio,
        mode: ThemeMode::Dark,
    };

    /// Resolves the palette for this selection given whether the OS is dark.
    pub const fn tokens(self, system_is_dark: bool) -> Tokens {
        let use_dark = match self.mode {
            ThemeMode::System => system_is_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        if use_dark {
            self.family.dark_tokens()
        } else {
            self.family.light_tokens()
        }
    }
}

/// Colour tokens for one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    /// Whether this is the dark appearance.
    pub dark: bool,
    /// Page and top-level surface.
    pub bg: Color32,
    /// Panels, tab strips and headers.
    pub panel: Color32,
    /// Wells, pressed states and row hovers.
    pub sunken: Color32,
    /// Canvas background.
    pub canvas: Color32,
    /// Body text.
    pub ink: Color32,
    /// Headings and active labels.
    pub ink_strong: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Tertiary text.
    pub faint: Color32,
    /// Hairlines.
    pub line: Color32,
    /// Outlined buttons and stronger rules.
    pub line_strong: Color32,
    /// Accent surfaces.
    pub accent: Color32,
    /// Accent text and icons.
    pub accent_ink: Color32,
    /// Primary button fill and inverted hover.
    pub invert_bg: Color32,
    /// Primary button text.
    pub invert_fg: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// Minor canvas grid lines.
    pub grid_minor: Color32,
    /// Major canvas grid lines.
    pub grid_major: Color32,
    /// Horizontal world axis.
    pub axis_x: Color32,
    /// Vertical world axis.
    pub axis_y: Color32,
    /// Selection fill.
    pub selection_fill: Color32,
    /// Selection outline.
    pub selection_stroke: Color32,
}

const ACTIVE_THEME_SELECTION: &str = "mv_active_theme_selection";

impl Tokens {
    /// Tokens for the active theme selection.
    pub fn get(ctx: &egui::Context) -> Self {
        let system_is_dark = ctx.theme() == egui::Theme::Dark;
        let selection = ctx
            .data(|d| d.get_temp::<ThemeSelection>(Id::new(ACTIVE_THEME_SELECTION)))
            .unwrap_or_default();
        selection.tokens(system_is_dark)
    }

    /// A 1 px hairline stroke.
    pub fn hairline(&self) -> Stroke {
        Stroke::new(1.0, self.line)
    }

    /// A stronger 1 px stroke for focused or outlined controls.
    pub fn outline(&self) -> Stroke {
        Stroke::new(1.0, self.line_strong)
    }
}

/// Linearly interpolates between `a` and `b` by `t` in `0.0..=1.0`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

/// Returns `c` with its alpha replaced by `alpha` (0.0–1.0).
pub fn tint(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Shadow used under menus, dialogs and toasts.
pub fn shadow(t: &Tokens) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if t.dark { 140 } else { 36 }),
    }
}

/// Scrim behind a drawer or modal; `amount` runs from 0 (none) to 1.
pub fn scrim(t: &Tokens, amount: f32) -> Color32 {
    let alpha = if t.dark { 170.0 } else { 105.0 } * amount.clamp(0.0, 1.0);
    Color32::from_black_alpha(alpha.round() as u8)
}

/// Height of buttons, inputs and filter cells.
pub const CONTROL_H: f32 = 28.0;
/// Height of the top chrome strip.
pub const TOP_BAR_H: f32 = 40.0;
/// Height of the bottom status strip.
pub const STATUS_H: f32 = 24.0;
/// Height of dock and document tabs.
pub const TAB_H: f32 = 28.0;
/// Height of a tree row.
pub const ROW_H: f32 = 24.0;
/// Inner padding for a side panel.
pub const PANEL_PAD: i8 = 10;
/// Inner padding for a page or dialog.
pub const PAGE_PAD: i8 = 16;
/// The site's HUD label: 10 px Geist Mono 500, upper case, widely spaced.
pub const HUD_SIZE: f32 = 10.0;
pub const HUD_SPACING: f32 = HUD_SIZE * 0.15;
/// Button labels: 10 px Geist Mono 700, upper case.
pub const BUTTON_SPACING: f32 = HUD_SIZE * 0.12;
