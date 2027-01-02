//! Lightweight engine sync service for Godot integration.
//!
//! Supports two explicit modes selectable from the editor header `CONNECT → Godot` submenu:
//! - [`EngineSyncMode::FileWatcher`]: relies on disk saves (`Ctrl+S`), no socket opened.
//! - [`EngineSyncMode::LiveSync`]: runs a non-blocking NDJSON-over-TCP server on
//!   `127.0.0.1:<port>` (or `0.0.0.0:<port>` for LAN/Wi-Fi) pushing in-memory
//!   snapshots/level patches and streaming tileset PNGs on demand (zero new deps).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mv_core::command::DocKind;
use mv_core::id::LayerDefId;
use mv_core::project::Project;

use super::godot_sync_server::{
    build_tileset_asset_map, detect_lan_ipv4, json_opt_str, json_str, spawn_server, LiveSyncShared,
    ServerStartParams,
};

/// Default port for Godot Live Sync (NDJSON over TCP).
pub const DEFAULT_GODOT_SYNC_PORT: u16 = 47621;
/// Minimum interval between debounced `level_patch` broadcasts during drags/strokes.
const COMMAND_DEBOUNCE: Duration = Duration::from_millis(80);

/// Active synchronization mode between Mapveil and an external engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineSyncMode {
    /// Disconnected (no file-watch hint, no TCP listener).
    #[default]
    Off,
    /// Sync via saved project files on disk (Godot File Watcher polls `mtime`).
    FileWatcher,
    /// Real-time NDJSON-over-TCP server pushing in-memory state to Godot.
    LiveSync,
}

impl EngineSyncMode {
    /// Wire identifier emitted inside `hello` and `mode_changed` NDJSON events.
    pub fn as_wire_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::FileWatcher => "file_watcher",
            Self::LiveSync => "live_sync",
        }
    }
}

/// Visual indicator kind for the header `CONNECT` button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStatusKind {
    Off,
    Waiting,
    Connected,
    Error,
}

/// Network and security settings mirrored from `SystemPreferences`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GodotSyncConfig {
    pub bind_lan: bool,
    pub port: u16,
    pub auth_token: String,
    pub share_assets: bool,
}

impl Default for GodotSyncConfig {
    fn default() -> Self {
        Self {
            bind_lan: false,
            port: DEFAULT_GODOT_SYNC_PORT,
            auth_token: String::new(),
            share_assets: true,
        }
    }
}

/// Manages optional Godot File Watcher signaling and the Live Sync TCP server.
pub struct GodotSyncService {
    mode: EngineSyncMode,
    config: GodotSyncConfig,
    bound_port: Option<u16>,
    stop_flag: Arc<AtomicBool>,
    shared: Arc<Mutex<LiveSyncShared>>,
    tx: Option<mpsc::Sender<String>>,
    server_thread: Option<JoinHandle<()>>,
    last_error: Option<String>,
    last_cmd_emit: Option<Instant>,
    pending_level_patch: Option<mv_core::id::LevelId>,
    pending_changed_layers: BTreeSet<LayerDefId>,
    project_path: Option<PathBuf>,
}

impl Default for GodotSyncService {
    fn default() -> Self {
        Self::new(DEFAULT_GODOT_SYNC_PORT)
    }
}

impl GodotSyncService {
    /// Creates a disconnected service configured for `port` (localhost only).
    pub fn new(port: u16) -> Self {
        Self {
            mode: EngineSyncMode::Off,
            config: GodotSyncConfig {
                port,
                ..GodotSyncConfig::default()
            },
            bound_port: None,
            stop_flag: Arc::new(AtomicBool::new(false)),
            shared: Arc::new(Mutex::new(LiveSyncShared::default())),
            tx: None,
            server_thread: None,
            last_error: None,
            last_cmd_emit: None,
            pending_level_patch: None,
            pending_changed_layers: BTreeSet::new(),
            project_path: None,
        }
    }

    pub fn mode(&self) -> EngineSyncMode {
        self.mode
    }

    pub fn config(&self) -> &GodotSyncConfig {
        &self.config
    }

    pub fn port(&self) -> u16 {
        self.bound_port.unwrap_or(self.config.port)
    }

    pub fn bind_lan(&self) -> bool {
        self.config.bind_lan
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn connected_clients(&self) -> usize {
        self.shared
            .lock()
            .map(|s| s.connected_peers.len())
            .unwrap_or(0)
    }

    pub fn connected_peers(&self) -> Vec<String> {
        self.shared
            .lock()
            .map(|s| s.connected_peers.clone())
            .unwrap_or_default()
    }

    /// Returns the preferred LAN/Wi-Fi IPv4 address for sharing with remote Godot clients.
    pub fn lan_address(&self) -> String {
        let host = if self.config.bind_lan {
            detect_lan_ipv4().unwrap_or_else(|| "127.0.0.1".to_string())
        } else {
            "127.0.0.1".to_string()
        };
        format!("{host}:{}", self.port())
    }

    /// Applies updated network/auth config, restarting the server if `LiveSync` is running.
    pub fn apply_config(
        &mut self,
        next: GodotSyncConfig,
        project: Option<&Project>,
        path: Option<&Path>,
    ) {
        let needs_restart = self.mode == EngineSyncMode::LiveSync && self.config != next;
        self.config = next;
        if let Some(p) = path {
            self.project_path = Some(p.to_path_buf());
        }
        if needs_restart {
            self.stop_server();
            self.last_error = None;
            if let Err(err) = self.start_server() {
                tracing::warn!(port = self.config.port, error = %err, "Failed to restart Live Sync");
                self.last_error = Some(err);
                self.mode = EngineSyncMode::Off;
            } else if let Some(proj) = project {
                let cached_path = self.project_path.clone();
                self.push_snapshot(proj, cached_path.as_deref());
            }
        }
    }

    /// Switches sync mode cleanly, starting or stopping the TCP server as needed.
    pub fn set_mode(&mut self, next: EngineSyncMode, project_path: Option<&Path>) {
        self.project_path = project_path.map(|p| p.to_path_buf());
        if self.mode == next && (next != EngineSyncMode::LiveSync || self.server_thread.is_some()) {
            return;
        }
        if self.mode == EngineSyncMode::LiveSync && next != EngineSyncMode::LiveSync {
            self.send_line(format!(
                "{{\"type\":\"mode_changed\",\"mode\":{}}}\n",
                json_str(next.as_wire_str())
            ));
        }
        self.stop_server();
        self.last_error = None;
        self.pending_level_patch = None;
        self.pending_changed_layers.clear();
        self.mode = next;

        if next == EngineSyncMode::LiveSync {
            if let Err(err) = self.start_server() {
                tracing::warn!(port = self.config.port, error = %err, "Failed to start Godot Live Sync server");
                self.last_error = Some(err);
                self.mode = EngineSyncMode::Off;
            }
        }
    }

    /// Caches and broadcasts a full in-memory `sync_snapshot` (project + defs + asset paths).
    pub fn push_snapshot(&mut self, project: &Project, project_path: Option<&Path>) {
        if let Some(p) = project_path {
            self.project_path = Some(p.to_path_buf());
        }
        let asset_paths = build_tileset_asset_map(project, self.project_path.as_deref());
        let proj_json = match mv_io::serialize_live_project_json(project) {
            Ok(j) => j,
            Err(err) => {
                tracing::warn!(error = %err, "Failed to serialize Live Sync snapshot");
                return;
            }
        };
        let line = format!("{{\"type\":\"sync_snapshot\",\"project\":{proj_json}}}\n");
        if let Ok(mut s) = self.shared.lock() {
            s.project_name = project.name.clone();
            s.project_path = self
                .project_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            s.asset_paths = asset_paths;
            s.last_snapshot_line = Some(line.clone());
        }
        if self.mode == EngineSyncMode::LiveSync {
            self.send_line(line);
        }
    }

    /// Broadcasts an in-memory `level_patch` (or `defs_patch`/snapshot) after an editor command.
    pub fn notify_level_changed(&mut self, project: &Project, label: &str, focus: Option<DocKind>) {
        self.notify_level_changed_with_layers(project, label, focus, &[]);
    }

    /// Broadcasts an in-memory `level_patch` (or `defs_patch`/snapshot) carrying the exact
    /// list of layer IDs whose per-layer sync signal fired.
    pub fn notify_level_changed_with_layers(
        &mut self,
        project: &Project,
        label: &str,
        focus: Option<DocKind>,
        changed_layers: &[LayerDefId],
    ) {
        if self.mode != EngineSyncMode::LiveSync {
            return;
        }
        for &lid in changed_layers {
            self.pending_changed_layers.insert(lid);
        }
        let now = Instant::now();
        if let Some(prev) = self.last_cmd_emit {
            if now.duration_since(prev) < COMMAND_DEBOUNCE {
                if let Some(DocKind::Level(lid) | DocKind::IsolatedLevel(lid)) = focus {
                    self.pending_level_patch = Some(lid);
                }
                return;
            }
        }
        self.last_cmd_emit = Some(now);
        self.pending_level_patch = None;
        let layers_json = format_layer_id_array(&self.pending_changed_layers);
        self.pending_changed_layers.clear();

        // Refresh cached snapshot & asset path map for newly attached clients.
        let asset_paths = build_tileset_asset_map(project, self.project_path.as_deref());
        if let Ok(proj_json) = mv_io::serialize_live_project_json(project) {
            if let Ok(mut s) = self.shared.lock() {
                s.project_name = project.name.clone();
                s.asset_paths = asset_paths;
                s.last_snapshot_line = Some(format!(
                    "{{\"type\":\"sync_snapshot\",\"project\":{proj_json}}}\n"
                ));
            }
        }

        if let Some(DocKind::Level(lid) | DocKind::IsolatedLevel(lid)) = focus {
            if let Ok(Some(lvl_json)) = mv_io::serialize_live_level_json(project, lid) {
                let defs_json =
                    mv_io::serialize_live_defs_json(project).unwrap_or_else(|_| "null".to_string());
                self.send_line(format!(
                    "{{\"type\":\"level_patch\",\"level_id\":{},\"label\":{},\"changed_layers\":{layers_json},\"level\":{lvl_json},\"defs\":{defs_json}}}\n",
                    lid.0,
                    json_str(label)
                ));
                return;
            }
        }
        if let Ok(defs_json) = mv_io::serialize_live_defs_json(project) {
            self.send_line(format!(
                "{{\"type\":\"defs_patch\",\"label\":{},\"changed_layers\":{layers_json},\"defs\":{defs_json}}}\n",
                json_str(label)
            ));
        }
    }

    /// Flushes any debounced level patch if enough time has elapsed.
    pub fn flush_pending(&mut self, project: &Project) {
        if self.mode != EngineSyncMode::LiveSync {
            return;
        }
        let Some(lid) = self.pending_level_patch else {
            return;
        };
        if self
            .last_cmd_emit
            .is_some_and(|prev| Instant::now().duration_since(prev) < COMMAND_DEBOUNCE)
        {
            return;
        }
        self.notify_level_changed_with_layers(
            project,
            "Live update",
            Some(DocKind::Level(lid)),
            &[],
        );
    }

    /// Emits a `project_saved` notification (informational while Live Sync is active).
    pub fn notify_saved(&mut self, project_path: &Path) {
        self.project_path = Some(project_path.to_path_buf());
        if self.mode != EngineSyncMode::LiveSync {
            return;
        }
        self.send_line(format!(
            "{{\"type\":\"project_saved\",\"project_path\":{}}}\n",
            json_str(&project_path.to_string_lossy())
        ));
    }

    /// Manually pushes a refresh/snapshot to all connected Live Sync clients.
    pub fn push_now(&mut self, project: Option<&Project>, project_path: Option<&Path>) {
        if let Some(proj) = project {
            self.push_snapshot(proj, project_path);
        } else if self.mode == EngineSyncMode::LiveSync {
            let proj_json = json_opt_str(self.project_path.as_deref().map(|p| p.to_string_lossy()));
            self.send_line(format!(
                "{{\"type\":\"project_saved\",\"manual\":true,\"project_path\":{proj_json}}}\n"
            ));
        }
    }

    /// Returns a compact status label and indicator kind for the header UI.
    pub fn status_summary(&self) -> (String, SyncStatusKind) {
        if self.last_error.is_some() {
            return ("Sync Error".to_string(), SyncStatusKind::Error);
        }
        match self.mode {
            EngineSyncMode::Off => ("Disconnected".to_string(), SyncStatusKind::Off),
            EngineSyncMode::FileWatcher => (
                "Godot · File Watcher (On Save)".to_string(),
                SyncStatusKind::Connected,
            ),
            EngineSyncMode::LiveSync => {
                let n = self.connected_clients();
                let addr = self.lan_address();
                if n > 0 {
                    (
                        format!("Godot · Live Sync ({n}) · {addr}"),
                        SyncStatusKind::Connected,
                    )
                } else {
                    (format!("Godot · Waiting {addr}"), SyncStatusKind::Waiting)
                }
            }
        }
    }

    fn send_line(&self, line: String) {
        if let Some(ref tx) = self.tx {
            let _ = tx.send(line);
        }
    }

    fn start_server(&mut self) -> Result<(), String> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let params = ServerStartParams {
            bind_lan: self.config.bind_lan,
            port: self.config.port,
            auth_token: self.config.auth_token.clone(),
            share_assets: self.config.share_assets,
            stop_flag: Arc::clone(&stop_flag),
            shared: Arc::clone(&self.shared),
        };
        let (local_port, tx, handle) = spawn_server(params)?;
        self.stop_flag = stop_flag;
        self.bound_port = Some(local_port);
        self.tx = Some(tx);
        self.server_thread = Some(handle);
        Ok(())
    }

    fn stop_server(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.tx.take();
        if let Some(handle) = self.server_thread.take() {
            let _ = handle.join();
        }
        self.bound_port = None;
        if let Ok(mut s) = self.shared.lock() {
            s.connected_peers.clear();
        }
    }
}

impl Drop for GodotSyncService {
    fn drop(&mut self) {
        self.stop_server();
    }
}

fn format_layer_id_array(ids: &BTreeSet<LayerDefId>) -> String {
    let mut out = String::from("[");
    for (idx, id) in ids.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&id.0.to_string());
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;

    #[test]
    fn live_sync_streams_snapshot_level_patch_and_auth() {
        let mut proj = Project::new("SyncDemo");
        let wid = mv_core::id::WorldId(1);
        let lid = mv_core::id::LevelId(7);
        let mut world = mv_core::world::World::new(wid, "Main");
        world.levels.push(mv_core::level::Level::new(
            lid,
            "Stage1",
            glam::UVec2::new(320, 180),
        ));
        proj.worlds.push(world);

        let mut svc = GodotSyncService::new(0);
        svc.apply_config(
            GodotSyncConfig {
                bind_lan: false,
                port: 0,
                auth_token: "1234".to_string(),
                share_assets: true,
            },
            Some(&proj),
            None,
        );
        svc.push_snapshot(&proj, None);
        svc.set_mode(EngineSyncMode::LiveSync, None);
        let port = svc.port();
        assert_ne!(port, 0);

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));

        let mut hello = String::new();
        reader.read_line(&mut hello).expect("hello");
        assert!(hello.contains("\"version\":2"));
        assert!(hello.contains("\"auth_required\":true"));

        stream
            .write_all(b"{\"type\":\"auth\",\"token\":\"1234\"}\n")
            .expect("auth");
        let mut auth_ok = String::new();
        reader.read_line(&mut auth_ok).expect("auth_ok");
        assert!(auth_ok.contains("\"auth_ok\""));

        let mut snap = String::new();
        reader.read_line(&mut snap).expect("snapshot");
        assert!(snap.contains("\"type\":\"sync_snapshot\""));
        assert!(snap.contains("SyncDemo"));

        svc.notify_level_changed_with_layers(
            &proj,
            "Move Player",
            Some(DocKind::Level(lid)),
            &[LayerDefId(2)],
        );
        let mut patch = String::new();
        reader.read_line(&mut patch).expect("patch");
        assert!(patch.contains("\"type\":\"level_patch\""));
        assert!(patch.contains("Move Player"));
        assert!(patch.contains("\"changed_layers\":[2]"));

        svc.set_mode(EngineSyncMode::Off, None);
        assert_eq!(svc.connected_clients(), 0);
    }

    #[test]
    fn base64_encodes_rfc4648_vectors() {
        assert_eq!(super::super::godot_sync_server::base64_encode(b""), "");
        assert_eq!(super::super::godot_sync_server::base64_encode(b"f"), "Zg==");
        assert_eq!(
            super::super::godot_sync_server::base64_encode(b"fo"),
            "Zm8="
        );
        assert_eq!(
            super::super::godot_sync_server::base64_encode(b"foo"),
            "Zm9v"
        );
    }
}
