//! System settings tab.

use egui::{DragValue, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{button, meta_row, ButtonKind};

use super::state::SettingsViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

pub fn render_system_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    let mut changed = false;
    let mut collapsed = false;

    SectionContainer::new("AUTO-SAVE & HISTORY").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.auto_save_enabled,
                "Enable automatic project saving when dirty",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);

            ui.add_enabled_ui(app.preferences.system.auto_save_enabled, |ui| {
                ui.horizontal(|ui| {
                    card_label(ui, "Interval", t);
                    if ui
                        .add(
                            DragValue::new(&mut app.preferences.system.auto_save_interval_secs)
                                .range(30..=1800)
                                .suffix(" sec"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Undo Limit", t);
                if ui
                    .add(
                        DragValue::new(&mut app.preferences.system.max_undo_history)
                            .range(20..=1000)
                            .suffix(" steps"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        },
    );

    ui.add_space(12.0);
    let mut console_collapsed = false;
    SectionContainer::new("CONSOLE & LOGGING").show(
        ui,
        t,
        &mut console_collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.console_default_debug,
                "Include DEBUG logs in console by default",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.console_collapse_duplicates,
                "Collapse consecutive duplicate log lines",
            )
            .changed()
            {
                changed = true;
            }
        },
    );

    ui.add_space(12.0);
    let mut sync_collapsed = false;
    SectionContainer::new("LIVE SYNC & NETWORK").show(
        ui,
        t,
        &mut sync_collapsed,
        |_| {},
        |ui| {
            let mut sync_changed = false;
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.live_sync_allow_lan,
                "Allow LAN / Wi-Fi connections (bind 0.0.0.0)",
            )
            .changed()
            {
                sync_changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                card_label(ui, "TCP Port", t);
                let mut port_val = u32::from(app.preferences.system.live_sync_port);
                if ui
                    .add(DragValue::new(&mut port_val).range(1024..=65535))
                    .changed()
                {
                    app.preferences.system.live_sync_port = port_val as u16;
                    sync_changed = true;
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                card_label(ui, "Access PIN", t);
                if ui
                    .add(
                        egui::TextEdit::singleline(
                            &mut app.preferences.system.live_sync_auth_token,
                        )
                        .hint_text("Optional token for LAN/Wi-Fi")
                        .desired_width(180.0),
                    )
                    .changed()
                {
                    sync_changed = true;
                }
            });
            ui.add_space(6.0);
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.live_sync_share_assets,
                "Share tileset PNG assets over Live Sync (on-demand cache)",
            )
            .changed()
            {
                sync_changed = true;
            }
            ui.add_space(6.0);
            let addr = if app.preferences.system.live_sync_allow_lan {
                let ip = crate::features::editor::godot_sync_server::detect_lan_ipv4()
                    .unwrap_or_else(|| "127.0.0.1".to_string());
                format!("{ip}:{}", app.preferences.system.live_sync_port)
            } else {
                format!("127.0.0.1:{}", app.preferences.system.live_sync_port)
            };
            ui.horizontal(|ui| {
                card_label(ui, "Address", t);
                ui.label(egui::RichText::new(&addr).monospace().color(t.accent_ink));
                if button(ui, "COPY", ButtonKind::Secondary, true).clicked() {
                    ui.ctx().copy_text(addr.clone());
                    state.notice = Some(format!("Copied Live Sync address: {addr}"));
                }
            });
            if sync_changed {
                changed = true;
                app.godot_sync.apply_config(
                    crate::features::editor::godot_sync::GodotSyncConfig {
                        bind_lan: app.preferences.system.live_sync_allow_lan,
                        port: app.preferences.system.live_sync_port.max(1),
                        auth_token: app.preferences.system.live_sync_auth_token.clone(),
                        share_assets: app.preferences.system.live_sync_share_assets,
                    },
                    Some(&app.project),
                    app.project_path.as_deref(),
                );
            }
        },
    );

    ui.add_space(12.0);
    let mut updates_collapsed = false;
    SectionContainer::new("UPDATES").show(
        ui,
        t,
        &mut updates_collapsed,
        |_| {},
        |ui| {
            meta_row(
                ui,
                "CURRENT VERSION",
                &format!("v{}", crate::shared::updater::APP_VERSION),
            );
            ui.add_space(6.0);
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.check_updates_on_startup,
                "Check GitHub Releases for updates on startup",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let busy = app.updater.is_busy();
                if button(
                    ui,
                    if busy {
                        "CHECKING…"
                    } else {
                        "CHECK FOR UPDATES"
                    },
                    ButtonKind::Secondary,
                    !busy,
                )
                .clicked()
                {
                    app.updater.start_check(false);
                }
                if app.updater.release_info().is_some()
                    && button(ui, "VIEW PATCH NOTES", ButtonKind::Primary, true).clicked()
                {
                    app.updater.dialog_open = true;
                }
            });
            if !app.updater.status_line.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(&app.updater.status_line)
                        .size(11.0)
                        .color(t.muted),
                );
            }
        },
    );

    ui.add_space(12.0);
    let mut storage_collapsed = false;
    SectionContainer::new("CONFIGURATION STORAGE").show(
        ui,
        t,
        &mut storage_collapsed,
        |_| {},
        |ui| {
            let path_text = app
                .preferences_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "In-memory session (headless / tests)".to_string());
            meta_row(ui, "CONFIG FILE", &path_text);
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if button(ui, "RESET DOCK LAYOUT", ButtonKind::Secondary, true).clicked() {
                    app.reset_layout();
                    state.notice = Some("Dock layout restored to defaults.".to_string());
                }
                ui.add_space(8.0);
                if button(ui, "RESET ALL PREFERENCES", ButtonKind::Danger, true).clicked() {
                    app.preferences = mv_io::AppPreferences::default();
                    app.apply_preferences(ui.ctx());
                    app.save_preferences();
                    state.notice =
                        Some("All application preferences reset to defaults.".to_string());
                }
            });
        },
    );

    if changed {
        app.save_preferences();
    }
}
