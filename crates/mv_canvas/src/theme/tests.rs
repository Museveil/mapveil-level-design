//! Unit tests for theme choices, families, outlines, and font installation.

use super::palettes_core::color_dist;
use super::*;
use egui::{CornerRadius, FontFamily, FontId};

#[test]
fn palettes_are_distinct() {
    assert_ne!(Tokens::DARK.bg, Tokens::LIGHT.bg);
    assert_ne!(Tokens::DARK.ink, Tokens::LIGHT.ink);
    assert_ne!(Tokens::DARK.canvas, Tokens::LIGHT.canvas);
    assert_ne!(Tokens::DARK.bg, Tokens::PRO_DARK.bg);
    assert_ne!(Tokens::PRO_DARK.panel, Tokens::PRO_MEDIUM.panel);
    assert_ne!(Tokens::SOFT_DARK.bg, Tokens::SOLARIZED_DARK.bg);
}

#[test]
fn theme_modes_have_labels_and_icons() {
    assert_eq!(
        ThemeMode::ALL,
        [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light]
    );
    assert_eq!(ThemeMode::System.icon(), crate::icons::Icon::Monitor);
    assert_eq!(ThemeMode::Dark.icon(), crate::icons::Icon::Moon);
    assert_eq!(ThemeMode::Light.icon(), crate::icons::Icon::Sun);
    assert_eq!(ThemeMode::System.label(), "Follow System");
    assert_eq!(ThemeMode::Dark.label(), "Dark");
    assert_eq!(ThemeMode::Light.label(), "Light");
}

#[test]
fn every_theme_family_has_distinct_dark_and_light_palettes() {
    for family in ThemeFamily::ALL {
        let dark = family.dark_tokens();
        let light = family.light_tokens();
        assert!(dark.dark, "{} dark palette must be dark", family.label());
        assert!(
            !light.dark,
            "{} light palette must be light",
            family.label()
        );
        assert_ne!(
            dark.bg,
            light.bg,
            "{} needs distinct dark/light backgrounds",
            family.label()
        );
        assert_ne!(
            dark.ink,
            light.ink,
            "{} needs distinct dark/light foregrounds",
            family.label()
        );
    }

    // Families must be visually distinguishable from one another.
    for (i, a) in ThemeFamily::ALL.iter().enumerate() {
        for b in ThemeFamily::ALL.iter().skip(i + 1) {
            assert_ne!(
                a.dark_tokens().bg,
                b.dark_tokens().bg,
                "{} and {} share a dark background",
                a.label(),
                b.label()
            );
            assert_ne!(
                a.light_tokens().bg,
                b.light_tokens().bg,
                "{} and {} share a light background",
                a.label(),
                b.label()
            );
        }
    }
}

#[test]
fn theme_selection_resolves_family_and_mode() {
    let dark = ThemeSelection {
        family: ThemeFamily::Catppuccin,
        mode: ThemeMode::Dark,
    };
    let light = ThemeSelection {
        family: ThemeFamily::Catppuccin,
        mode: ThemeMode::Light,
    };
    let system_dark = ThemeSelection {
        family: ThemeFamily::Nord,
        mode: ThemeMode::System,
    };
    assert_eq!(dark.tokens(false), Tokens::CATPPUCCIN_MOCHA);
    assert_eq!(light.tokens(true), Tokens::CATPPUCCIN_LATTE);
    assert_eq!(system_dark.tokens(true), Tokens::NORD_DARK);
    assert_eq!(system_dark.tokens(false), Tokens::NORD_LIGHT);
    assert_eq!(
        ThemeSelection::default(),
        ThemeSelection {
            family: ThemeFamily::Studio,
            mode: ThemeMode::System
        }
    );
}

#[test]
fn legacy_choices_map_to_families() {
    assert_eq!(
        ThemeSelection::from(ThemeChoice::Dark),
        ThemeSelection {
            family: ThemeFamily::Studio,
            mode: ThemeMode::Dark
        }
    );
    assert_eq!(
        ThemeSelection::from(ThemeChoice::Light),
        ThemeSelection {
            family: ThemeFamily::Studio,
            mode: ThemeMode::Light
        }
    );
    assert_eq!(
        ThemeSelection::from(ThemeChoice::SolarizedDark),
        ThemeSelection {
            family: ThemeFamily::Solarized,
            mode: ThemeMode::Dark
        }
    );
}

#[test]
fn apply_sets_square_hairline_visuals() {
    let ctx = egui::Context::default();
    apply(&ctx, ThemeChoice::Dark);

    let visuals = ctx.style_of(egui::Theme::Dark).visuals.clone();
    assert_eq!(visuals.widgets.inactive.corner_radius, CornerRadius::ZERO);
    assert_eq!(visuals.widgets.hovered.expansion, 0.0);
    assert_eq!(visuals.panel_fill, Tokens::DARK.bg);
    assert_eq!(visuals.selection.bg_fill, Tokens::DARK.accent);
}

#[test]
fn install_fonts_does_not_panic() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut output = ctx.run_ui(Default::default(), |ui| {
        ui.label(
            egui::RichText::new("LEVEL CRAFT")
                .font(FontId::new(18.0, display()))
                .size(18.0),
        );
        ui.label(
            egui::RichText::new("HUD 100%")
                .font(FontId::new(10.0, mono()))
                .size(10.0),
        );
        ui.label(
            egui::RichText::new("Mapveil LEVEL DESIGN")
                .font(FontId::new(17.0, brand()))
                .size(17.0),
        );
        ui.label(crate::icons::Icon::Layer.rich(&ctx, 14.0, Color32::WHITE));
    });
    assert_eq!(
        crate::icons::family(&ctx),
        FontFamily::Name(crate::icons::FONT_FAMILY.into())
    );
    output.textures_delta.clear();
}

#[test]
fn all_palettes_have_visible_outlines() {
    for family in ThemeFamily::ALL {
        for dark in [true, false] {
            let t = if dark {
                family.dark_tokens()
            } else {
                family.light_tokens()
            };
            assert!(
                color_dist(t.line, t.panel) > 0 && color_dist(t.line, t.sunken) > 0,
                "{family:?} (dark={dark}) line {:?} must differ from panel {:?} and sunken {:?}",
                t.line,
                t.panel,
                t.sunken
            );
            assert!(
                color_dist(t.line_strong, t.panel) > 0
                    && color_dist(t.line_strong, t.sunken) > 0,
                "{family:?} (dark={dark}) line_strong {:?} must differ from panel {:?} and sunken {:?}",
                t.line_strong,
                t.panel,
                t.sunken
            );
        }
    }
}
