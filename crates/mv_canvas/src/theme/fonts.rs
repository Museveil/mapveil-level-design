//! Bundled variable font registration and named font family helpers.

use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::{FontData, FontDefinitions, FontFamily, FontTweak, Id};

/// Inter 500.
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Inter 600.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Archivo 620 at 118 % width.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// Geist Mono 500.
pub fn mono() -> FontFamily {
    FontFamily::Name("mono".into())
}

/// Geist Mono 700.
pub fn mono_bold() -> FontFamily {
    FontFamily::Name("mono-bold".into())
}

/// Marcellus SC, the wordmark face.
pub fn brand() -> FontFamily {
    FontFamily::Name("brand".into())
}

const FONTS_INSTALLED: &str = "mv_canvas_fonts_installed";

fn has_custom_fonts(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(Id::new(FONTS_INSTALLED))
            .unwrap_or(false)
    })
}

/// Returns a named family when [`install_fonts`] has run, otherwise `fallback`.
///
/// Headless tests render the shell without installing the bundled fonts; the
/// fallback keeps those tests from panicking on an unbound font family.
pub fn family_for(ctx: &egui::Context, name: &str, fallback: FontFamily) -> FontFamily {
    if has_custom_fonts(ctx) {
        FontFamily::Name(name.into())
    } else {
        fallback
    }
}

/// Inter 500, or egui's proportional font in headless contexts.
pub fn medium_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "medium", FontFamily::Proportional)
}

/// Inter 600, or egui's proportional font in headless contexts.
pub fn semibold_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "semibold", FontFamily::Proportional)
}

/// Archivo 620, or egui's proportional font in headless contexts.
pub fn display_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "display", FontFamily::Proportional)
}

/// Geist Mono 500, or egui's monospace font in headless contexts.
pub fn mono_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "mono", FontFamily::Monospace)
}

/// Marcellus SC, or egui's proportional font in headless contexts.
pub fn brand_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "brand", FontFamily::Proportional)
}

/// Geist Mono 700, or egui's monospace font in headless contexts.
pub fn mono_bold_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "mono-bold", FontFamily::Monospace)
}

type Face<'a> = (&'a str, &'static [u8], &'a [([u8; 4], f32)], FontFamily);

/// Registers the editor's variable fonts and their named families.
pub fn install_fonts(ctx: &egui::Context) {
    const INTER: &[u8] = include_bytes!("../../../../assets/fonts/Inter-Variable.ttf");
    const ARCHIVO: &[u8] = include_bytes!("../../../../assets/fonts/Archivo-Variable.ttf");
    const GEIST_MONO: &[u8] = include_bytes!("../../../../assets/fonts/GeistMono-Variable.ttf");
    const MARCELLUS_SC: &[u8] = include_bytes!("../../../../assets/fonts/MarcellusSC-Regular.ttf");

    let mut fonts = FontDefinitions::default();
    // Keep egui's own fonts behind ours for symbols and emoji ours don't have.
    let fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Phosphor supplies editor icons. `add_to_fonts` registers the "phosphor"
    // family and makes it a proportional fallback; the loop below also appends
    // it to every text family so inline icons resolve in HUD/mono labels.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    let faces: [Face<'_>; 8] = [
        (
            "Inter",
            INTER,
            &[(*b"wght", 400.0), (*b"opsz", 14.0)],
            FontFamily::Proportional,
        ),
        (
            "Inter-Medium",
            INTER,
            &[(*b"wght", 500.0), (*b"opsz", 14.0)],
            medium(),
        ),
        (
            "Inter-SemiBold",
            INTER,
            &[(*b"wght", 600.0), (*b"opsz", 14.0)],
            semibold(),
        ),
        (
            "Archivo-Display",
            ARCHIVO,
            &[(*b"wght", 620.0), (*b"wdth", 118.0)],
            display(),
        ),
        (
            "GeistMono",
            GEIST_MONO,
            &[(*b"wght", 400.0)],
            FontFamily::Monospace,
        ),
        ("GeistMono-Medium", GEIST_MONO, &[(*b"wght", 500.0)], mono()),
        (
            "GeistMono-Bold",
            GEIST_MONO,
            &[(*b"wght", 700.0)],
            mono_bold(),
        ),
        ("MarcellusSC", MARCELLUS_SC, &[], brand()),
    ];

    for (name, bytes, coords, family) in faces {
        // These fonts carry no hinting instructions, so subpixel binning smears
        // stems across two pixels at fractional positions.
        let tweak = FontTweak {
            coords: VariationCoords::new(coords.iter().copied()),
            subpixel_binning: Some(false),
            ..Default::default()
        };
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(bytes).tweak(tweak)),
        );
        let mut stack = vec![name.to_owned(), crate::icons::FONT_FAMILY.to_owned()];
        stack.extend(fallback.iter().cloned());
        fonts.families.insert(family, stack);
    }

    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(Id::new(FONTS_INSTALLED), true));
}
