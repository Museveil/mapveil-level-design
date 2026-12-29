//! Non-blocking NDJSON-over-TCP server loop and pure-Rust helpers for Godot Live Sync.
//!
//! Supports localhost (`127.0.0.1`) and LAN/Wi-Fi (`0.0.0.0`), optional token auth,
//! automatic `sync_snapshot` replay on client attach, and on-demand tileset PNG
//! streaming (`request_asset` -> `asset_data`) using zero external dependencies.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::godot_sync::EngineSyncMode;

/// Shared server-side state updated by [`super::godot_sync::GodotSyncService`].
#[derive(Default)]
pub(super) struct LiveSyncShared {
    pub project_name: String,
    pub project_path: String,
    pub last_snapshot_line: Option<String>,
    pub asset_paths: HashMap<u64, PathBuf>,
    pub connected_peers: Vec<String>,
}

/// Immutable configuration captured when starting the TCP server thread.
pub(super) struct ServerStartParams {
    pub bind_lan: bool,
    pub port: u16,
    pub auth_token: String,
    pub share_assets: bool,
    pub stop_flag: Arc<AtomicBool>,
    pub shared: Arc<Mutex<LiveSyncShared>>,
}

struct ClientConn {
    stream: TcpStream,
    peer_label: String,
    authenticated: bool,
    snapshot_sent: bool,
    rx_buf: String,
}

/// Spawns the Live Sync listener thread and returns `(bound_port, broadcast_tx, join_handle)`.
pub(super) fn spawn_server(
    params: ServerStartParams,
) -> Result<(u16, mpsc::Sender<String>, JoinHandle<()>), String> {
    let bind_ip = if params.bind_lan {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };
    let listener = TcpListener::bind((bind_ip, params.port))
        .map_err(|e| format!("{bind_ip}:{} unavailable: {e}", params.port))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to configure listener: {e}"))?;
    let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(params.port);

    let (tx, rx) = mpsc::channel::<String>();
    let handle = thread::Builder::new()
        .name("mapveil-godot-sync".to_string())
        .spawn(move || run_loop(listener, rx, params))
        .map_err(|e| format!("Failed to spawn sync thread: {e}"))?;

    Ok((local_port, tx, handle))
}

fn run_loop(listener: TcpListener, rx: mpsc::Receiver<String>, params: ServerStartParams) {
    let mut clients: Vec<ClientConn> = Vec::new();
    let requires_auth = !params.auth_token.is_empty();

    while !params.stop_flag.load(Ordering::Relaxed) {
        let mut peers_dirty = false;

        // 1. Accept incoming TCP clients (works over loopback, Ethernet LAN, and Wi-Fi).
        loop {
            match listener.accept() {
                Ok((mut stream, addr)) => {
                    let _ = stream.set_nonblocking(true);
                    let _ = stream.set_nodelay(true);
                    let (proj_name, proj_path) = params
                        .shared
                        .lock()
                        .map(|s| (s.project_name.clone(), s.project_path.clone()))
                        .unwrap_or_default();
                    let hello = format!(
                        "{{\"type\":\"hello\",\"app\":\"mapveil\",\"version\":2,\"mode\":{},\"project_name\":{},\"project_path\":{},\"lan\":{},\"auth_required\":{},\"share_assets\":{}}}\n",
                        json_str(EngineSyncMode::LiveSync.as_wire_str()),
                        json_str(&proj_name),
                        json_str(&proj_path),
                        params.bind_lan,
                        requires_auth,
                        params.share_assets,
                    );
                    let _ = write_all_nonblocking(&mut stream, hello.as_bytes());
                    let mut conn = ClientConn {
                        stream,
                        peer_label: addr.to_string(),
                        authenticated: !requires_auth,
                        snapshot_sent: false,
                        rx_buf: String::new(),
                    };
                    if conn.authenticated {
                        send_cached_snapshot(&mut conn, &params.shared);
                    }
                    clients.push(conn);
                    peers_dirty = true;
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        // 2. Read client messages (`auth`, `request_snapshot`, `request_asset`).
        let mut chunk = [0u8; 4096];
        let mut dead_indices = Vec::new();
        for (idx, client) in clients.iter_mut().enumerate() {
            loop {
                match client.stream.read(&mut chunk) {
                    Ok(0) => {
                        dead_indices.push(idx);
                        break;
                    }
                    Ok(n) => {
                        if client.rx_buf.len() + n > 64 * 1024 {
                            client.rx_buf.clear();
                            break;
                        }
                        client
                            .rx_buf
                            .push_str(&String::from_utf8_lossy(&chunk[..n]));
                    }
                    Err(ref e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {
                        dead_indices.push(idx);
                        break;
                    }
                }
            }
            if dead_indices.last().copied() == Some(idx) {
                continue;
            }
            process_client_lines(client, &params);
        }
        if !dead_indices.is_empty() {
            for idx in dead_indices.into_iter().rev() {
                clients.remove(idx);
            }
            peers_dirty = true;
        }

        // 3. Broadcast queued server messages to authenticated clients only.
        while let Ok(msg) = rx.try_recv() {
            let bytes = msg.as_bytes();
            let before = clients.len();
            let is_snapshot = msg.contains("\"type\":\"sync_snapshot\"");
            clients.retain_mut(|client| {
                if !client.authenticated {
                    return true;
                }
                let ok = write_all_nonblocking(&mut client.stream, bytes);
                if ok && is_snapshot {
                    client.snapshot_sent = true;
                }
                ok
            });
            if clients.len() != before {
                peers_dirty = true;
            }
        }

        if peers_dirty {
            update_peer_list(&params.shared, &clients);
        }

        thread::sleep(Duration::from_millis(20));
    }

    if let Ok(mut s) = params.shared.lock() {
        s.connected_peers.clear();
    }
}

fn process_client_lines(client: &mut ClientConn, params: &ServerStartParams) {
    while let Some(nl) = client.rx_buf.find('\n') {
        let line = client.rx_buf[..nl].trim().to_string();
        client.rx_buf.drain(..=nl);
        if line.is_empty() {
            continue;
        }
        let msg_type = extract_json_string(&line, "type").unwrap_or_default();
        match msg_type.as_str() {
            "auth" => {
                let supplied = extract_json_string(&line, "token").unwrap_or_default();
                if params.auth_token.is_empty() || supplied == params.auth_token {
                    client.authenticated = true;
                    let _ = write_all_nonblocking(
                        &mut client.stream,
                        b"{\"type\":\"auth_ok\"}\n",
                    );
                    if !client.snapshot_sent {
                        send_cached_snapshot(client, &params.shared);
                    }
                } else {
                    let _ = write_all_nonblocking(
                        &mut client.stream,
                        b"{\"type\":\"auth_error\",\"error\":\"Invalid token\"}\n",
                    );
                }
            }
            "request_snapshot" if client.authenticated => {
                send_cached_snapshot(client, &params.shared);
            }
            "request_asset" if client.authenticated && params.share_assets => {
                if let Some(ts_id) = extract_json_u64(&line, "tileset_id") {
                    send_tileset_asset(client, ts_id, &params.shared);
                }
            }
            _ => {}
        }
    }
}

fn send_cached_snapshot(client: &mut ClientConn, shared: &Arc<Mutex<LiveSyncShared>>) {
    let snap = shared.lock().ok().and_then(|s| s.last_snapshot_line.clone());
    if let Some(line) = snap {
        if write_all_nonblocking(&mut client.stream, line.as_bytes()) {
            client.snapshot_sent = true;
        }
    }
}

fn send_tileset_asset(
    client: &mut ClientConn,
    tileset_id: u64,
    shared: &Arc<Mutex<LiveSyncShared>>,
) {
    let path_opt = shared
        .lock()
        .ok()
        .and_then(|s| s.asset_paths.get(&tileset_id).cloned());
    let Some(path) = path_opt else {
        return;
    };
    let Ok(bytes) = mv_io::read_bytes(&path) else {
        let err_line = format!(
            "{{\"type\":\"asset_missing\",\"tileset_id\":{tileset_id},\"path\":{}}}\n",
            json_str(&path.to_string_lossy())
        );
        let _ = write_all_nonblocking(&mut client.stream, err_line.as_bytes());
        return;
    };
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("tileset_{tileset_id}.png"));
    let hash = format!("{:016x}", fnv1a_64(&bytes));
    let b64 = base64_encode(&bytes);
    let msg = format!(
        "{{\"type\":\"asset_data\",\"tileset_id\":{tileset_id},\"filename\":{},\"hash\":{},\"size\":{},\"png_base64\":{}}}\n",
        json_str(&filename),
        json_str(&hash),
        bytes.len(),
        json_str(&b64),
    );
    let _ = write_all_nonblocking(&mut client.stream, msg.as_bytes());
}

fn update_peer_list(shared: &Arc<Mutex<LiveSyncShared>>, clients: &[ClientConn]) {
    if let Ok(mut s) = shared.lock() {
        s.connected_peers = clients.iter().map(|c| c.peer_label.clone()).collect();
    }
}

/// Writes an entire NDJSON frame even on non-blocking sockets (retries `WouldBlock` briefly).
fn write_all_nonblocking(stream: &mut TcpStream, mut data: &[u8]) -> bool {
    let mut retries = 0u32;
    while !data.is_empty() {
        match stream.write(data) {
            Ok(0) => return false,
            Ok(n) => {
                data = &data[n..];
                retries = 0;
            }
            Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                retries += 1;
                if retries > 200 {
                    return false;
                }
                thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return false,
        }
    }
    stream.flush().is_ok()
}

/// Resolves each tileset's PNG path relative to the project directory for on-demand streaming.
pub(super) fn build_tileset_asset_map(
    project: &mv_core::project::Project,
    project_path: Option<&Path>,
) -> HashMap<u64, PathBuf> {
    let mut map = HashMap::new();
    let base_dir = project_path.and_then(|p| p.parent());
    for ts in &project.defs.tilesets {
        let raw = ts.path.trim();
        if raw.is_empty() {
            continue;
        }
        let candidate = PathBuf::from(raw);
        let resolved = if candidate.is_absolute() {
            candidate
        } else if let Some(dir) = base_dir {
            let direct = dir.join(&candidate);
            if direct.exists() {
                direct
            } else {
                dir.join("tilesets").join(&candidate)
            }
        } else {
            candidate
        };
        map.insert(ts.id.0, resolved);
    }
    map
}

/// Detects the machine's preferred LAN/Wi-Fi IPv4 address without sending any packets.
pub(crate) fn detect_lan_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_loopback() {
        None
    } else {
        Some(ip.to_string())
    }
}

/// Computes a fast 64-bit FNV-1a hash for tileset asset cache keys.
pub(super) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Standard Base64 encoder (RFC 4648) using only `std` (zero external dependencies).
pub(super) fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub(super) fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn json_opt_str<S: AsRef<str>>(opt: Option<S>) -> String {
    match opt {
        Some(s) => json_str(s.as_ref()),
        None => "null".to_string(),
    }
}

/// Minimal flat string-field extractor for simple client control messages.
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = json[idx + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Minimal flat unsigned-integer extractor for simple client control messages.
fn extract_json_u64(json: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = json[idx + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
