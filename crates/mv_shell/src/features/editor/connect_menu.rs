//! Header `CONNECT` dropdown menu with `Godot` submenu (`File Watcher` / `Live Sync` + LAN/Wi-Fi).

use egui::{pos2, FontId, RichText, Ui};
use mv_canvas::theme::{self, Tokens};

use crate::features::editor::godot_sync::{EngineSyncMode, GodotSyncConfig, SyncStatusKind};
use crate::features::editor::i18n::keys as ek;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;

/// Renders the compact `CONNECT` menu button with a live connection status dot.
pub fn render_connect_menu(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    if app.launcher.visible {
        return;
    }
    crate::features::editor::i18n::register();

    ui.add_space(6.0);
    let (summary, status_kind) = app.godot_sync.status_summary();
    let dot_color = match status_kind {
        SyncStatusKind::Off => t.faint,
        SyncStatusKind::Waiting => t.warn,
        SyncStatusKind::Connected => t.good,
        SyncStatusKind::Error => t.bad,
    };
    let connect_label = RichText::new(tr(ek::MENU_CONNECT))
        .font(FontId::new(
            theme::HUD_SIZE,
            theme::mono_bold_for(ui.ctx()),
        ))
        .color(t.ink_strong);

    let resp = ui.menu_button(connect_label, |ui| {
        ui.menu_button(tr(ek::CONNECT_GODOT), |ui| {
            let mode = app.godot_sync.mode();
            let proj_path = app.project_path.clone();
            let mut fw = mode == EngineSyncMode::FileWatcher;
            if ui.checkbox(&mut fw, tr(ek::CONNECT_FILE_WATCHER)).changed() {
                app.godot_sync.set_mode(
                    if fw {
                        EngineSyncMode::FileWatcher
                    } else {
                        EngineSyncMode::Off
                    },
                    proj_path.as_deref(),
                );
            }
            let mut live = mode == EngineSyncMode::LiveSync;
            if ui.checkbox(&mut live, tr(ek::CONNECT_LIVE_SYNC)).changed() {
                if live {
                    app.godot_sync.apply_config(
                        GodotSyncConfig {
                            bind_lan: app.preferences.system.live_sync_allow_lan,
                            port: app.preferences.system.live_sync_port.max(1),
                            auth_token: app.preferences.system.live_sync_auth_token.clone(),
                            share_assets: app.preferences.system.live_sync_share_assets,
                        },
                        Some(&app.project),
                        proj_path.as_deref(),
                    );
                    app.godot_sync
                        .set_mode(EngineSyncMode::LiveSync, proj_path.as_deref());
                    app.godot_sync
                        .push_snapshot(&app.project, proj_path.as_deref());
                } else {
                    app.godot_sync
                        .set_mode(EngineSyncMode::Off, proj_path.as_deref());
                }
            }

            ui.separator();
            let mut allow_lan = app.preferences.system.live_sync_allow_lan;
            if ui
                .checkbox(&mut allow_lan, "Allow LAN / Wi-Fi (0.0.0.0)")
                .changed()
            {
                app.preferences.system.live_sync_allow_lan = allow_lan;
                app.save_preferences();
                app.godot_sync.apply_config(
                    GodotSyncConfig {
                        bind_lan: allow_lan,
                        port: app.preferences.system.live_sync_port.max(1),
                        auth_token: app.preferences.system.live_sync_auth_token.clone(),
                        share_assets: app.preferences.system.live_sync_share_assets,
                    },
                    Some(&app.project),
                    proj_path.as_deref(),
                );
            }

            let mut share_assets = app.preferences.system.live_sync_share_assets;
            if ui
                .checkbox(&mut share_assets, "Share tileset PNGs")
                .changed()
            {
                app.preferences.system.live_sync_share_assets = share_assets;
                app.save_preferences();
                app.godot_sync.apply_config(
                    GodotSyncConfig {
                        bind_lan: app.preferences.system.live_sync_allow_lan,
                        port: app.preferences.system.live_sync_port.max(1),
                        auth_token: app.preferences.system.live_sync_auth_token.clone(),
                        share_assets,
                    },
                    Some(&app.project),
                    proj_path.as_deref(),
                );
            }

            if app.godot_sync.mode() == EngineSyncMode::LiveSync {
                ui.separator();
                let addr = app.godot_sync.lan_address();
                let peers = app.godot_sync.connected_peers();
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{addr} · {} client(s)", peers.len()))
                                .size(11.0)
                                .color(t.muted),
                        )
                        .truncate(),
                    );
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(addr.clone());
                        app.status_message = format!("Copied Live Sync address {addr}");
                    }
                });
                if !peers.is_empty() {
                    for peer in peers.iter().take(4) {
                        ui.label(RichText::new(format!("• {peer}")).size(10.5).color(t.faint));
                    }
                }
                if ui
                    .add(egui::Button::new(tr(ek::CONNECT_PUSH_NOW)).truncate())
                    .clicked()
                {
                    app.godot_sync
                        .push_now(Some(&app.project), proj_path.as_deref());
                    ui.close();
                }
            } else if mode == EngineSyncMode::FileWatcher {
                ui.separator();
                ui.add(
                    egui::Label::new(
                        RichText::new(tr(ek::CONNECT_AUTO_SYNC_HINT))
                            .size(11.0)
                            .color(t.muted),
                    )
                    .truncate(),
                );
            }
            if app.godot_sync.mode() != EngineSyncMode::Off {
                ui.separator();
                if ui
                    .add(egui::Button::new(tr(ek::CONNECT_DISCONNECT)).truncate())
                    .clicked()
                {
                    app.godot_sync
                        .set_mode(EngineSyncMode::Off, proj_path.as_deref());
                    ui.close();
                }
            }
            if let Some(err) = app.godot_sync.last_error() {
                ui.separator();
                ui.add(egui::Label::new(RichText::new(err).size(11.0).color(t.bad)).truncate());
            }
        });
    });

    let dot_pos = pos2(resp.response.rect.left() - 6.0, resp.response.rect.center().y);
    ui.painter().circle_filled(dot_pos, 3.0, dot_color);
    resp.response.on_hover_text(summary);
}
