//! Branding assets: the window/taskbar icon and the header wordmark texture.
//!
//! The source art is a square illustration exported to a rounded PNG at
//! `assets/branding/app_icon.png`; both the OS icon and the in-app wordmark
//! read from that single file.

/// Public Discord community invite URL.
pub const DISCORD_URL: &str = "https://discord.gg/edQ3bvAV6";
/// Public GitHub repository URL.
pub const GITHUB_URL: &str = "https://github.com/Museveil/mapveil-level-design";

/// Renders flat GitHub and Discord icon links with **zero** hover or press visual
/// effects (no background fill, no border, constant color), while remaining clickable.
///
/// Returns the combined bounding rect so custom title bars can exclude the icons
/// from their window-drag hit region.
pub fn render_header_social_icons(ui: &mut egui::Ui, icon_size: f32) -> egui::Rect {
    let t = mv_canvas::theme::Tokens::get(ui.ctx());
    let hit_size = (icon_size + 6.0).max(20.0);
    let mut combined = egui::Rect::NOTHING;

    for (icon, tooltip, url) in [
        (mv_canvas::icons::Icon::GitHub, "GitHub", GITHUB_URL),
        (mv_canvas::icons::Icon::Discord, "Discord", DISCORD_URL),
    ] {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(hit_size, hit_size), egui::Sense::click());
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tooltip);
        if ui.is_rect_visible(rect) {
            mv_canvas::icons::paint_icon(ui.painter(), rect.center(), icon, icon_size, t.muted);
        }
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        combined = if combined == egui::Rect::NOTHING {
            rect
        } else {
            combined.union(rect)
        };
    }

    combined
}

const APP_ICON_PNG: &[u8] = include_bytes!("../../../../assets/branding/app_icon.png");
const ICON_TEXTURE_NAME: &str = "mv_brand_app_icon";
const ICON_TEXTURE_ID: &str = "mv_brand_app_icon_handle";

const LAUNCHER_BANNER_PNG: &[u8] =
    include_bytes!("../../../../assets/branding/launcher_banner.png");
const LAUNCHER_BANNER_TEXTURE_NAME: &str = "lc_brand_launcher_banner";
const LAUNCHER_BANNER_TEXTURE_ID: &str = "lc_brand_launcher_banner_handle";

const LAUNCHER_SIDEBAR_BANNER_PNG: &[u8] =
    include_bytes!("../../../../assets/branding/splash-illustration.png");
const LAUNCHER_SIDEBAR_BANNER_TEXTURE_NAME: &str = "mv_brand_launcher_sidebar_banner";
const LAUNCHER_SIDEBAR_BANNER_TEXTURE_ID: &str = "mv_brand_launcher_sidebar_banner_handle";

/// Decodes the bundled icon into RGBA data for the OS window/taskbar icon.
///
/// Falls back to a fully transparent pixel if the embedded asset cannot be
/// decoded, so a corrupt asset never prevents the app from starting.
pub fn app_icon() -> egui::IconData {
    match image::load_from_memory(APP_ICON_PNG) {
        Ok(img) => {
            let img = img.to_rgba8();
            let (width, height) = img.dimensions();
            egui::IconData {
                rgba: img.into_raw(),
                width,
                height,
            }
        }
        Err(_) => egui::IconData {
            rgba: vec![0, 0, 0, 0],
            width: 1,
            height: 1,
        },
    }
}

/// Loads the bundled icon once per context and returns its texture handle.
pub fn icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(ICON_TEXTURE_ID);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &img.into_raw(),
    );
    let handle = ctx.load_texture(ICON_TEXTURE_NAME, color_image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Loads the bundled launcher banner once per context and returns its texture.
///
/// The banner is painted full-bleed by the launcher; a decode failure returns
/// `None` so the launcher can fall back to a flat panel fill.
pub fn launcher_banner_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(LAUNCHER_BANNER_TEXTURE_ID);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let img = image::load_from_memory(LAUNCHER_BANNER_PNG)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &img.into_raw(),
    );
    let handle = ctx.load_texture(
        LAUNCHER_BANNER_TEXTURE_NAME,
        color_image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Loads the bundled vertical sidebar banner once per context for Create Project view.
pub fn launcher_sidebar_banner_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(LAUNCHER_SIDEBAR_BANNER_TEXTURE_ID);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let img = image::load_from_memory(LAUNCHER_SIDEBAR_BANNER_PNG)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &img.into_raw(),
    );
    let handle = ctx.load_texture(
        LAUNCHER_SIDEBAR_BANNER_TEXTURE_NAME,
        color_image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_icon_decodes_to_rgba() {
        let icon = app_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert!(
            icon.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
            "icon must not be fully transparent"
        );
    }

    #[test]
    fn bundled_launcher_banner_decodes_to_a_wide_image() {
        let img = image::load_from_memory(LAUNCHER_BANNER_PNG).expect("banner must decode");
        assert!(
            img.width() > img.height(),
            "the launcher banner must be a wide image"
        );
    }

    #[test]
    fn bundled_sidebar_banner_decodes_to_a_portrait_image() {
        let img = image::load_from_memory(LAUNCHER_SIDEBAR_BANNER_PNG)
            .expect("sidebar banner must decode");
        assert!(
            img.height() > img.width(),
            "the sidebar banner must be a portrait image"
        );
    }
}
