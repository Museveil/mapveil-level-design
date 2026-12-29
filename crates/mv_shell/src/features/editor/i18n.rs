//! Localization catalog and keys for editor chrome (menus, connect menu, status bar).

use mv_ui_api::i18n::{register_catalog, CatalogFile, CatalogKind, DEFAULT_LANGUAGE};

/// Domain name used for catalog registration.
pub const DOMAIN: &str = "editor";

/// Translation keys used by the main editor chrome.
pub mod keys {
    pub const MENU_FILE: &str = "editor.menu.file";
    pub const MENU_VIEW: &str = "editor.menu.view";
    pub const MENU_CONNECT: &str = "editor.menu.connect";
    pub const MENU_NEW: &str = "editor.menu.new";
    pub const MENU_LAUNCHER: &str = "editor.menu.launcher";
    pub const MENU_OPEN: &str = "editor.menu.open";
    pub const MENU_REFRESH: &str = "editor.menu.refresh";
    pub const MENU_SAVE: &str = "editor.menu.save";
    pub const MENU_SAVE_AS: &str = "editor.menu.save_as";
    pub const MENU_EXPORT: &str = "editor.menu.export";
    pub const MENU_RESET_LAYOUT: &str = "editor.menu.reset_layout";
    pub const CONNECT_GODOT: &str = "editor.connect.godot";
    pub const CONNECT_FILE_WATCHER: &str = "editor.connect.file_watcher";
    pub const CONNECT_LIVE_SYNC: &str = "editor.connect.live_sync";
    pub const CONNECT_PUSH_NOW: &str = "editor.connect.push_now";
    pub const CONNECT_DISCONNECT: &str = "editor.connect.disconnect";
    pub const CONNECT_AUTO_SYNC_HINT: &str = "editor.connect.auto_sync_hint";
    pub const STATUS_SAVED: &str = "editor.status.saved";
    pub const STATUS_UNSAVED: &str = "editor.status.unsaved";
    pub const STATUS_HINT_ENTITIES: &str = "editor.status.hint.entities";
    pub const STATUS_HINT_DRAW: &str = "editor.status.hint.draw";
    pub const STATUS_HINT_ANIM_SINGLE: &str = "editor.status.hint.anim_single";
    pub const STATUS_HINT_ANIM_STAMP: &str = "editor.status.hint.anim_stamp";
    pub const SEARCH_DEFINITIONS: &str = "editor.search.definitions";
    pub const SEARCH_ENUMS: &str = "editor.search.enums";
    pub const SEARCH_PALETTE: &str = "editor.search.palette";
    pub const DISCLAIMER_TITLE: &str = "editor.disclaimer.title";
    pub const DISCLAIMER_INTRO: &str = "editor.disclaimer.intro";
    pub const DISCLAIMER_ITEM_AI_DEV: &str = "editor.disclaimer.item_ai_dev";
    pub const DISCLAIMER_ITEM_BUGS: &str = "editor.disclaimer.item_bugs";
    pub const DISCLAIMER_ITEM_AI_ASSETS: &str = "editor.disclaimer.item_ai_assets";
    pub const DISCLAIMER_ITEM_DOCS: &str = "editor.disclaimer.item_docs";
    pub const DISCLAIMER_DONT_SHOW: &str = "editor.disclaimer.dont_show";
    pub const DISCLAIMER_ACCEPT: &str = "editor.disclaimer.accept";

    pub const ALL: &[&str] = &[
        MENU_FILE,
        MENU_VIEW,
        MENU_CONNECT,
        MENU_NEW,
        MENU_LAUNCHER,
        MENU_OPEN,
        MENU_REFRESH,
        MENU_SAVE,
        MENU_SAVE_AS,
        MENU_EXPORT,
        MENU_RESET_LAYOUT,
        CONNECT_GODOT,
        CONNECT_FILE_WATCHER,
        CONNECT_LIVE_SYNC,
        CONNECT_PUSH_NOW,
        CONNECT_DISCONNECT,
        CONNECT_AUTO_SYNC_HINT,
        STATUS_SAVED,
        STATUS_UNSAVED,
        STATUS_HINT_ENTITIES,
        STATUS_HINT_DRAW,
        STATUS_HINT_ANIM_SINGLE,
        STATUS_HINT_ANIM_STAMP,
        SEARCH_DEFINITIONS,
        SEARCH_ENUMS,
        SEARCH_PALETTE,
        DISCLAIMER_TITLE,
        DISCLAIMER_INTRO,
        DISCLAIMER_ITEM_AI_DEV,
        DISCLAIMER_ITEM_BUGS,
        DISCLAIMER_ITEM_AI_ASSETS,
        DISCLAIMER_ITEM_DOCS,
        DISCLAIMER_DONT_SHOW,
        DISCLAIMER_ACCEPT,
    ];
}

const EDITOR_CATALOG: &[CatalogFile] = &[
    CatalogFile {
        language: DEFAULT_LANGUAGE,
        kind: CatalogKind::Editor,
        text: include_str!("../../../../../assets/localization/en-US/editor/editor.ron"),
    },
    CatalogFile {
        language: "id-ID",
        kind: CatalogKind::Editor,
        text: include_str!("../../../../../assets/localization/id-ID/editor/editor.ron"),
    },
];

/// Registers the editor chrome localization catalog (`en-US` and `id-ID`).
pub fn register() {
    register_catalog(DOMAIN, EDITOR_CATALOG);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_ui_api::i18n::{contains_key, tr_for, DEFAULT_LANGUAGE};

    #[test]
    fn every_editor_key_exists_in_en_and_id() {
        register();
        for key in keys::ALL {
            assert!(
                contains_key(DEFAULT_LANGUAGE, key),
                "missing key in en-US: {key}"
            );
            assert!(contains_key("id-ID", key), "missing key in id-ID: {key}");
            let en = tr_for(DEFAULT_LANGUAGE, key);
            let id = tr_for("id-ID", key);
            assert!(!en.is_empty() && en != *key, "empty en-US for {key}");
            assert!(!id.is_empty() && id != *key, "empty id-ID for {key}");
        }
    }
}
