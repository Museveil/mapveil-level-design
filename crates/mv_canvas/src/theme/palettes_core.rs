//! Core Studio/Pro/Soft palettes and color derivation helpers for [`Tokens`].

use egui::Color32;

use super::Tokens;

pub(super) const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(super) const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(r, g, b, a)
}

pub(super) const fn color_dist(a: Color32, b: Color32) -> i32 {
    a.r().abs_diff(b.r()) as i32 + a.g().abs_diff(b.g()) as i32 + a.b().abs_diff(b.b()) as i32
}

const fn mix_const(a: Color32, b: Color32, num: u16, den: u16) -> Color32 {
    let inv = den - num;
    let r = (a.r() as u16 * inv + b.r() as u16 * num) / den;
    let g = (a.g() as u16 * inv + b.g() as u16 * num) / den;
    let bl = (a.b() as u16 * inv + b.b() as u16 * num) / den;
    Color32::from_rgb(r as u8, g as u8, bl as u8)
}

/// Builds a full token set from a palette's core colours.
///
/// Grid, axis and selection overlays are derived from those colours so new
/// open-source palettes only have to declare their surfaces and semantics.
#[allow(clippy::too_many_arguments)]
pub(super) const fn palette(
    dark: bool,
    bg: Color32,
    panel: Color32,
    sunken: Color32,
    canvas: Color32,
    ink: Color32,
    ink_strong: Color32,
    muted: Color32,
    faint: Color32,
    line: Color32,
    line_strong: Color32,
    accent: Color32,
    accent_ink: Color32,
    invert_bg: Color32,
    invert_fg: Color32,
    good: Color32,
    warn: Color32,
    bad: Color32,
) -> Tokens {
    let (grid_minor_a, grid_major_a) = if dark { (14, 30) } else { (16, 34) };
    let axis_a = if dark { 90 } else { 80 };
    let selection_a = if dark { 46 } else { 36 };

    // Guarantee hairlines and control outlines stay visibly distinct from panel/sunken surfaces.
    let line = if color_dist(line, panel) < 28
        || color_dist(line, sunken) < 24
        || color_dist(line, bg) < 24
    {
        mix_const(sunken, ink, 16, 100)
    } else {
        line
    };
    let line_strong = if color_dist(line_strong, sunken) < 42 || color_dist(line_strong, panel) < 42
    {
        mix_const(sunken, ink, 28, 100)
    } else {
        line_strong
    };

    Tokens {
        dark,
        bg,
        panel,
        sunken,
        canvas,
        ink,
        ink_strong,
        muted,
        faint,
        line,
        line_strong,
        accent,
        accent_ink,
        invert_bg,
        invert_fg,
        good,
        warn,
        bad,
        grid_minor: rgba(ink.r(), ink.g(), ink.b(), grid_minor_a),
        grid_major: rgba(ink.r(), ink.g(), ink.b(), grid_major_a),
        axis_x: rgba(bad.r(), bad.g(), bad.b(), axis_a),
        axis_y: rgba(good.r(), good.g(), good.b(), axis_a),
        selection_fill: rgba(accent.r(), accent.g(), accent.b(), selection_a),
        selection_stroke: accent_ink,
    }
}

impl Tokens {
    /// PhotoCraft Studio (Dark) palette — default dark appearance.
    pub const DARK: Self = Self {
        dark: true,
        bg: rgb(17, 17, 18),
        panel: rgb(26, 26, 28),
        sunken: rgb(35, 35, 38),
        canvas: rgb(14, 14, 15),
        ink: rgb(236, 236, 240),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(150, 150, 158),
        faint: rgb(96, 96, 104),
        line: rgb(40, 40, 44),
        line_strong: rgb(52, 52, 57),
        accent: rgb(139, 124, 246),
        accent_ink: rgb(214, 208, 255),
        invert_bg: rgb(246, 246, 248),
        invert_fg: rgb(12, 12, 14),
        good: rgb(61, 214, 184),
        warn: rgb(240, 190, 90),
        bad: rgb(240, 96, 96),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(240, 96, 96, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(139, 124, 246, 46),
        selection_stroke: rgb(214, 208, 255),
    };

    /// PhotoCraft Studio (Light) palette — default light appearance.
    pub const LIGHT: Self = Self {
        dark: false,
        bg: rgb(240, 240, 243),
        panel: rgb(252, 252, 253),
        sunken: rgb(242, 242, 245),
        canvas: rgb(226, 226, 230),
        ink: rgb(24, 24, 28),
        ink_strong: rgb(9, 9, 12),
        muted: rgb(96, 96, 106),
        faint: rgb(150, 150, 160),
        line: rgb(222, 222, 228),
        line_strong: rgb(214, 214, 220),
        accent: rgb(108, 92, 231),
        accent_ink: rgb(80, 64, 200),
        invert_bg: rgb(20, 20, 24),
        invert_fg: rgb(250, 250, 252),
        good: rgb(10, 117, 99),
        warn: rgb(190, 130, 20),
        bad: rgb(210, 60, 60),
        grid_minor: rgba(24, 24, 28, 16),
        grid_major: rgba(24, 24, 28, 34),
        axis_x: rgba(210, 60, 60, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(108, 92, 231, 36),
        selection_stroke: rgb(80, 64, 200),
    };

    /// PhotoCraft Pro (Dark) palette — Photoshop-style flat charcoal.
    pub const PRO_DARK: Self = Self {
        dark: true,
        bg: rgb(30, 30, 30),
        panel: rgb(50, 50, 50),
        sunken: rgb(36, 36, 36),
        canvas: rgb(40, 40, 40),
        ink: rgb(222, 222, 222),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(178, 178, 178),
        faint: rgb(128, 128, 128),
        line: rgb(30, 30, 30),
        line_strong: rgb(74, 74, 74),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(255, 255, 255),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(232, 176, 70),
        bad: rgb(236, 91, 98),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(236, 91, 98, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(55, 142, 240, 46),
        selection_stroke: rgb(55, 142, 240),
    };

    /// PhotoCraft Pro (Medium Gray) palette — PhotoCraft suite default.
    pub const PRO_MEDIUM: Self = Self {
        dark: true,
        bg: rgb(66, 66, 66),
        panel: rgb(83, 83, 83),
        sunken: rgb(69, 69, 69),
        canvas: rgb(40, 40, 40),
        ink: rgb(238, 238, 238),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(212, 212, 212),
        faint: rgb(160, 160, 160),
        line: rgb(62, 62, 62),
        line_strong: rgb(104, 104, 104),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(255, 255, 255),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(232, 176, 70),
        bad: rgb(236, 91, 98),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(236, 91, 98, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(55, 142, 240, 46),
        selection_stroke: rgb(55, 142, 240),
    };

    /// PhotoCraft Pro (Light) palette.
    pub const PRO_LIGHT: Self = Self {
        dark: false,
        bg: rgb(226, 226, 226),
        panel: rgb(240, 240, 240),
        sunken: rgb(255, 255, 255),
        canvas: rgb(214, 214, 214),
        ink: rgb(20, 20, 20),
        ink_strong: rgb(0, 0, 0),
        muted: rgb(64, 64, 64),
        faint: rgb(120, 120, 120),
        line: rgb(214, 214, 214),
        line_strong: rgb(186, 186, 186),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(16, 98, 196),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(10, 117, 99),
        warn: rgb(190, 130, 20),
        bad: rgb(210, 60, 60),
        grid_minor: rgba(20, 20, 20, 16),
        grid_major: rgba(20, 20, 20, 34),
        axis_x: rgba(210, 60, 60, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(55, 142, 240, 40),
        selection_stroke: rgb(16, 98, 196),
    };

    /// PhotoCraft Soft Dark palette (muted violet-grey low-contrast dark).
    pub const SOFT_DARK: Self = Self {
        dark: true,
        bg: rgb(47, 47, 56),
        panel: rgb(54, 54, 64),
        sunken: rgb(64, 64, 75),
        canvas: rgb(40, 40, 48),
        ink: rgb(238, 238, 246),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(212, 212, 224),
        faint: rgb(190, 190, 206),
        line: rgb(70, 70, 82),
        line_strong: rgb(84, 84, 98),
        accent: rgb(138, 154, 232),
        accent_ink: rgb(190, 200, 252),
        invert_bg: rgb(86, 104, 196),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(240, 200, 130),
        bad: rgb(250, 160, 172),
        grid_minor: rgba(238, 238, 246, 14),
        grid_major: rgba(238, 238, 246, 30),
        axis_x: rgba(250, 160, 172, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(138, 154, 232, 48),
        selection_stroke: rgb(190, 200, 252),
    };

    /// PhotoCraft Soft Light palette.
    pub const SOFT_LIGHT: Self = Self {
        dark: false,
        bg: rgb(226, 224, 231),
        panel: rgb(240, 238, 243),
        sunken: rgb(250, 249, 252),
        canvas: rgb(218, 216, 224),
        ink: rgb(44, 42, 56),
        ink_strong: rgb(24, 22, 34),
        muted: rgb(62, 60, 76),
        faint: rgb(80, 78, 96),
        line: rgb(208, 205, 215),
        line_strong: rgb(190, 187, 201),
        accent: rgb(110, 128, 216),
        accent_ink: rgb(46, 58, 146),
        invert_bg: rgb(80, 98, 190),
        invert_fg: rgb(255, 255, 255),
        good: rgb(10, 117, 99),
        warn: rgb(140, 72, 0),
        bad: rgb(166, 44, 62),
        grid_minor: rgba(44, 42, 56, 16),
        grid_major: rgba(44, 42, 56, 34),
        axis_x: rgba(166, 44, 62, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(110, 128, 216, 44),
        selection_stroke: rgb(46, 58, 146),
    };

    /// PhotoCraft Solarized Dark palette.
    pub const SOLARIZED_DARK: Self = Self {
        dark: true,
        bg: rgb(0, 37, 47),
        panel: rgb(7, 54, 66),
        sunken: rgb(0, 37, 47),
        canvas: rgb(0, 43, 54),
        ink: rgb(131, 148, 150),
        ink_strong: rgb(253, 246, 227),
        muted: rgb(101, 123, 131),
        faint: rgb(88, 110, 117),
        line: rgb(14, 67, 80),
        line_strong: rgb(21, 80, 95),
        accent: rgb(38, 139, 210),
        accent_ink: rgb(253, 246, 227),
        invert_bg: rgb(38, 139, 210),
        invert_fg: rgb(253, 246, 227),
        good: rgb(42, 161, 152),
        warn: rgb(181, 137, 0),
        bad: rgb(220, 50, 47),
        grid_minor: rgba(131, 148, 150, 16),
        grid_major: rgba(131, 148, 150, 34),
        axis_x: rgba(220, 50, 47, 90),
        axis_y: rgba(42, 161, 152, 90),
        selection_fill: rgba(38, 139, 210, 46),
        selection_stroke: rgb(253, 246, 227),
    };
}
