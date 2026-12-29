//! Localization catalog and keys for the Settings workspace.

use mv_ui_api::i18n::{register_catalog, CatalogFile, CatalogKind, DEFAULT_LANGUAGE};

/// Domain name used for catalog registration.
pub const DOMAIN: &str = "settings";

/// Translation keys used by the Settings workspace UI.
pub mod keys {
    /// Header label in the left category sidebar.
    pub const HEADER: &str = "settings.header";
    /// Search box placeholder text.
    pub const SEARCH_HINT: &str = "settings.search_hint";
    /// Sidebar group label for app-level preferences.
    pub const GROUP_APPLICATION: &str = "settings.group.application";
    /// Sidebar group label for current project settings.
    pub const GROUP_PROJECT: &str = "settings.group.project";
    /// Footer message when preferences persist to disk.
    pub const FOOTER_SAVED: &str = "settings.footer.saved";
    /// Footer message when running without a disk preferences path.
    pub const FOOTER_MEMORY_ONLY: &str = "settings.footer.memory_only";
    /// Footer message for project-scoped settings categories.
    pub const FOOTER_PROJECT: &str = "settings.footer.project";
    /// Button label to reset the active category to defaults.
    pub const RESET_SECTION: &str = "settings.reset_section";
    /// Button label to reset all preferences to defaults.
    pub const RESET_ALL: &str = "settings.reset_all";
    pub const CAT_GENERAL: &str = "settings.cat.general";
    pub const CAT_APPEARANCE: &str = "settings.cat.appearance";
    pub const CAT_CANVAS: &str = "settings.cat.canvas";
    pub const CAT_ASSET_EXPLORER: &str = "settings.cat.asset_explorer";
    pub const CAT_SEARCH: &str = "settings.cat.search";
    pub const CAT_KEYBINDINGS: &str = "settings.cat.keybindings";
    pub const CAT_SYSTEM: &str = "settings.cat.system";
    pub const CAT_PROJECT_GENERAL: &str = "settings.cat.project_general";
    pub const CAT_PROJECT_DEFAULTS: &str = "settings.cat.project_defaults";
    pub const CAT_PROJECT_CONTENT: &str = "settings.cat.project_content";
    pub const CAT_PROJECT_ADVANCED: &str = "settings.cat.project_advanced";
    pub const DESC_GENERAL: &str = "settings.desc.general";
    pub const GEN_SECTION_STARTUP: &str = "settings.general.section_startup";
    pub const GEN_STARTUP_MODE: &str = "settings.general.startup_mode";
    pub const GEN_SHOW_LAUNCHER: &str = "settings.general.show_launcher";
    pub const GEN_SHOW_DISCLAIMER: &str = "settings.general.show_disclaimer";
    pub const GEN_ENABLE_EDITOR: &str = "settings.general.enable_editor";
    pub const GEN_LANGUAGE: &str = "settings.general.language";
    pub const GEN_AUTO_OPEN_LAST: &str = "settings.general.auto_open_last";
    pub const GEN_CONFIRM_DISCARD: &str = "settings.general.confirm_discard";
    pub const GEN_ZOOM_THRESHOLD: &str = "settings.general.zoom_out_threshold";
    pub const GEN_LAST_PROJECT: &str = "settings.general.last_project";
    pub const GEN_CLEAR_RECENT_PATH: &str = "settings.general.clear_recent_path";
    pub const GEN_CLEAR_RECENT_PROJECTS: &str = "settings.general.clear_recent_projects";

    /// Every key defined above, for completeness tests.
    pub const ALL: &[&str] = &[
        HEADER,
        SEARCH_HINT,
        GROUP_APPLICATION,
        GROUP_PROJECT,
        FOOTER_SAVED,
        FOOTER_MEMORY_ONLY,
        FOOTER_PROJECT,
        RESET_SECTION,
        RESET_ALL,
        CAT_GENERAL,
        CAT_APPEARANCE,
        CAT_CANVAS,
        CAT_ASSET_EXPLORER,
        CAT_SEARCH,
        CAT_KEYBINDINGS,
        CAT_SYSTEM,
        CAT_PROJECT_GENERAL,
        CAT_PROJECT_DEFAULTS,
        CAT_PROJECT_CONTENT,
        CAT_PROJECT_ADVANCED,
        DESC_GENERAL,
        GEN_SECTION_STARTUP,
        GEN_STARTUP_MODE,
        GEN_SHOW_LAUNCHER,
        GEN_SHOW_DISCLAIMER,
        GEN_ENABLE_EDITOR,
        GEN_LANGUAGE,
        GEN_AUTO_OPEN_LAST,
        GEN_CONFIRM_DISCARD,
        GEN_ZOOM_THRESHOLD,
        GEN_LAST_PROJECT,
        GEN_CLEAR_RECENT_PATH,
        GEN_CLEAR_RECENT_PROJECTS,
    ];
}

const SETTINGS_CATALOG: &[CatalogFile] = &[
    CatalogFile {
        language: DEFAULT_LANGUAGE,
        kind: CatalogKind::Editor,
        text: include_str!("../../../../../assets/localization/en-US/editor/settings.ron"),
    },
    CatalogFile {
        language: "id-ID",
        kind: CatalogKind::Editor,
        text: include_str!("../../../../../assets/localization/id-ID/editor/settings.ron"),
    },
];

/// Registers the settings localization catalog with [`mv_ui_api::i18n`].
pub fn register() {
    register_catalog(DOMAIN, SETTINGS_CATALOG);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_ui_api::i18n::{contains_key, tr_for, DEFAULT_LANGUAGE};

    #[test]
    fn every_key_used_in_settings_exists_in_english() {
        register();
        for key in keys::ALL {
            assert!(
                contains_key(DEFAULT_LANGUAGE, key),
                "missing en-US translation for `{key}`"
            );
        }
    }

    #[test]
    fn settings_keys_resolve_to_english_text() {
        register();
        assert_eq!(tr_for(DEFAULT_LANGUAGE, keys::HEADER), "SETTINGS");
        assert_eq!(
            tr_for(DEFAULT_LANGUAGE, keys::GROUP_PROJECT),
            "CURRENT PROJECT"
        );
    }
}
