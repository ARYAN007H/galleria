//! Zero-Cloud Local Wi-Fi LAN Sync HTTP Server (Desktop <-> Android).
//! Binds strictly for the active pairing session, enforces constant-time ephemeral token + PIN
//! verification, private-LAN peer IP checks, 2 MiB payload bounds, 5-attempt lockout, and
//! 30-minute auto-expiry. No cloud relay, no wildcard CORS.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket as TokioUdpSocket};
use tokio::sync::{Mutex, Semaphore};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BUNDLE_BYTES: usize = 2 * 1024 * 1024;
const MAX_MEDIA_UPLOAD_BYTES: usize = 50 * 1024 * 1024; // 50 MiB cap for RAW/photo transfers
const MAX_FAILED_AUTH_ATTEMPTS: u32 = 5;
const AUTH_LOCKOUT_WINDOW_SECS: u64 = 10 * 60;
const AUTH_TRACKER_CAP: usize = 256;
const MAX_CONCURRENT_CONNECTIONS: usize = 32;
const SESSION_TTL_SECS: u64 = 30 * 60;
const IO_TIMEOUT_SECS: u64 = 12;
const DISCOVERY_UDP_PORT: u16 = 47832;
const DISCOVERY_PROBE_MAGIC: &[u8] = b"GALLERIA_DISCOVER_V1";

static UPLOAD_NONCE: AtomicU64 = AtomicU64::new(1);

struct LanSessionInner {
    peer_id: String,
    device_name: String,
    pin: String,
    token: String,
    local_bundle_json: String,
    failed_attempts_by_ip: HashMap<IpAddr, (u32, Instant)>,
    expires_at: Instant,
    connected_peer: Option<String>,
}

struct ActiveLanServer {
    host: Option<String>,
    port: u16,
    stop_flag: Arc<AtomicBool>,
    session: Arc<Mutex<LanSessionInner>>,
}

#[derive(Default)]
pub struct LanSyncServerState {
    active: Mutex<Option<ActiveLanServer>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanSyncServerInfo {
    pub running: bool,
    pub host: Option<String>,
    pub port: u16,
    pub peer_id: String,
    pub device_name: String,
    pub connected_peer: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LanPeerConnectedEvent {
    peer_name: String,
    peer_ip: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LanBundleReceivedEvent {
    peer_ip: String,
    bundle_json: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LanMediaReceivedEvent {
    peer_ip: String,
    filename: String,
    saved_path: String,
    sync_dir: String,
    size_bytes: u64,
    sha256: String,
}

fn resolve_unique_media_path(dir: &Path, safe_name: &str) -> (PathBuf, String) {
    let direct = dir.join(safe_name);
    if !direct.exists() {
        return (direct, safe_name.to_string());
    }
    let path_obj = Path::new(safe_name);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("photo");
    let ext = path_obj.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    for idx in 1..=9999 {
        let candidate_name = format!("{stem}_{idx}.{ext}");
        let candidate_path = dir.join(&candidate_name);
        if !candidate_path.exists() {
            return (candidate_path, candidate_name);
        }
    }
    let fallback_name = format!("{stem}_{}.{ext}", UPLOAD_NONCE.fetch_add(1, Ordering::Relaxed));
    (dir.join(&fallback_name), fallback_name)
}

fn lan_sync_media_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("Could not resolve media sync directory: {e}"))?;
    let dir = base.join("Galleria Sync");
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not create Galleria Sync directory: {e}"))?;
    Ok(dir)
}

fn sanitize_media_filename(raw: &str) -> Option<String> {
    let base = raw
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    if base.is_empty() || base == "." || base == ".." {
        return None;
    }
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    let lower = clean.to_ascii_lowercase();
    let allowed_ext = [
        ".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".avif", ".dng", ".raw", ".cr2",
        ".cr3", ".nef", ".arw", ".raf", ".orf", ".rw2",
    ];
    if !allowed_ext.iter().any(|ext| lower.ends_with(ext)) {
        return None;
    }
    Some(clean)
}

pub fn is_private_lan_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    // RFC 1918 private ranges ONLY (blocks public IPs, loopback, and 169.254.169.254 metadata)
    o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168)
}

fn is_allowed_peer_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_lan_ipv4(v4) || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                is_private_lan_ipv4(v4) || v4.is_loopback()
            } else {
                v6.is_loopback()
            }
        }
    }
}

/// Detect the active outbound local LAN IPv4 address without sending any packets on the wire.
pub fn detect_local_lan_ipv4() -> Option<String> {
    for probe in ["192.0.2.1:80", "10.255.255.1:80", "192.168.1.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(probe).is_ok() {
                if let Ok(SocketAddr::V4(addr)) = sock.local_addr() {
                    let ip = *addr.ip();
                    if is_private_lan_ipv4(ip) {
                        return Some(ip.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() || a.is_empty() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[tauri::command]
pub async fn start_lan_sync_server(
    app: AppHandle,
    state: State<'_, LanSyncServerState>,
    peer_id: String,
    device_name: String,
    pin: String,
    token: String,
    port: Option<u16>,
    local_bundle_json: String,
) -> Result<LanSyncServerInfo, String> {
    if token.trim().len() < 12 || pin.trim().len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("Invalid pairing token or 6-digit PIN.".to_string());
    }
    if local_bundle_json.len() > MAX_BUNDLE_BYTES {
        return Err("Local sync bundle exceeds 2 MiB limit.".to_string());
    }

    // Stop any previous server instance cleanly
    {
        let mut guard = state.active.lock().await;
        if let Some(prev) = guard.take() {
            prev.stop_flag.store(true, Ordering::SeqCst);
            // Wake up the accept loop by poking loopback
            let _ = tokio::time::timeout(
                Duration::from_millis(120),
                TcpStream::connect(("127.0.0.1", prev.port)),
            )
            .await;
        }
    }

    let preferred_port = port.filter(|p| *p >= 1024).unwrap_or(47831);
    let listener = match TcpListener::bind(("0.0.0.0", preferred_port)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("0.0.0.0", 0))
            .await
            .map_err(|e| format!("Could not bind local LAN sync port: {e}"))?,
    };
    let bound_port = listener
        .local_addr()
        .map_err(|e| format!("Failed to read bound port: {e}"))?
        .port();
    let detected_host = detect_local_lan_ipv4();

    let session = Arc::new(Mutex::new(LanSessionInner {
        peer_id: peer_id.clone(),
        device_name: device_name.clone(),
        pin,
        token,
        local_bundle_json,
        failed_attempts_by_ip: HashMap::new(),
        expires_at: Instant::now() + Duration::from_secs(SESSION_TTL_SECS),
        connected_peer: None,
    }));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let conn_semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_CONNECTIONS));

    let loop_stop = stop_flag.clone();
    let loop_session = session.clone();
    let loop_app = app.clone();
    let loop_sem = conn_semaphore.clone();

    tauri::async_runtime::spawn(async move {
        loop {
            if loop_stop.load(Ordering::SeqCst) {
                break;
            }
            match listener.accept().await {
                Ok((stream, peer_addr)) => {
                    if loop_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if !is_allowed_peer_ip(peer_addr.ip()) {
                        drop(stream);
                        continue;
                    }
                    let Ok(permit) = loop_sem.clone().try_acquire_owned() else {
                        drop(stream);
                        continue;
                    };
                    let conn_session = loop_session.clone();
                    let conn_app = loop_app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _permit = permit;
                        let _ = handle_lan_connection(stream, peer_addr, conn_session, conn_app).await;
                    });
                }
                Err(_) => {
                    if loop_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(80)).await;
                }
            }
        }
    });

    // Spawn UDP LAN Auto-Discovery responder (RFC1918 peers only; zero secrets exposed)
    let udp_stop = stop_flag.clone();
    let udp_peer_id = peer_id.clone();
    let udp_device_name = device_name.clone();
    let udp_host = detected_host.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(sock) = TokioUdpSocket::bind(("0.0.0.0", DISCOVERY_UDP_PORT)).await {
            let mut pkt = [0u8; 256];
            while !udp_stop.load(Ordering::SeqCst) {
                match tokio::time::timeout(Duration::from_millis(400), sock.recv_from(&mut pkt)).await {
                    Ok(Ok((n, src))) => {
                        if !is_allowed_peer_ip(src.ip()) {
                            continue;
                        }
                        if n >= DISCOVERY_PROBE_MAGIC.len()
                            && &pkt[..DISCOVERY_PROBE_MAGIC.len()] == DISCOVERY_PROBE_MAGIC
                        {
                            let reply = serde_json::json!({
                                "protocol": "galleria-lan-sync-v1",
                                "peerId": udp_peer_id,
                                "deviceName": udp_device_name,
                                "host": udp_host,
                                "port": bound_port,
                            })
                            .to_string();
                            let _ = sock.send_to(reply.as_bytes(), src).await;
                        }
                    }
                    _ => {}
                }
            }
        }
    });

    {
        let mut guard = state.active.lock().await;
        *guard = Some(ActiveLanServer {
            host: detected_host.clone(),
            port: bound_port,
            stop_flag,
            session,
        });
    }

    Ok(LanSyncServerInfo {
        running: true,
        host: detected_host,
        port: bound_port,
        peer_id,
        device_name,
        connected_peer: None,
    })
}

#[tauri::command]
pub async fn update_lan_sync_bundle(
    state: State<'_, LanSyncServerState>,
    local_bundle_json: String,
) -> Result<(), String> {
    if local_bundle_json.len() > MAX_BUNDLE_BYTES {
        return Err("Bundle exceeds 2 MiB limit.".to_string());
    }
    let guard = state.active.lock().await;
    if let Some(server) = guard.as_ref() {
        let mut sess = server.session.lock().await;
        sess.local_bundle_json = local_bundle_json;
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_lan_sync_server(state: State<'_, LanSyncServerState>) -> Result<(), String> {
    let mut guard = state.active.lock().await;
    if let Some(prev) = guard.take() {
        prev.stop_flag.store(true, Ordering::SeqCst);
        let _ = tokio::time::timeout(
            Duration::from_millis(120),
            TcpStream::connect(("127.0.0.1", prev.port)),
        )
        .await;
    }
    Ok(())
}

async fn handle_lan_connection(
    mut stream: TcpStream,
    peer_addr: SocketAddr,
    session: Arc<Mutex<LanSessionInner>>,
    app: AppHandle,
) -> Result<(), ()> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end: usize;

    // 1. Read HTTP request headers with strict size & timeout cap
    loop {
        let n = match tokio::time::timeout(Duration::from_secs(IO_TIMEOUT_SECS), stream.read(&mut chunk)).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => return Ok(()),
        };
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_subsequence(&buf, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > MAX_HEADER_BYTES {
            write_http_json(&mut stream, 431, "Request Header Fields Too Large", r#"{"error":"headers too large"}"#).await;
            return Ok(());
        }
    }

    let header_str = match std::str::from_utf8(&buf[..header_end]) {
        Ok(s) => s,
        Err(_) => {
            write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"invalid headers"}"#).await;
            return Ok(());
        }
    };

    let mut lines = header_str.split("\r\n");
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut content_length: usize = 0;
    let mut hdr_token = String::new();
    let mut hdr_pin = String::new();
    let mut hdr_device = String::new();
    let mut hdr_filename = String::new();
    let mut hdr_sha256 = String::new();

    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match key.as_str() {
                "content-length" => {
                    content_length = val.parse::<usize>().unwrap_or(0);
                }
                "x-galleria-token" => hdr_token = val.to_string(),
                "x-galleria-pin" => hdr_pin = val.to_string(),
                "x-galleria-device" => hdr_device = val.chars().take(48).collect(),
                "x-galleria-filename" => hdr_filename = val.to_string(),
                "x-galleria-sha256" => hdr_sha256 = val.to_ascii_lowercase(),
                _ => {}
            }
        }
    }

    let max_allowed_len = if path == "/api/lan-sync/media/upload" {
        MAX_MEDIA_UPLOAD_BYTES
    } else {
        MAX_BUNDLE_BYTES
    };
    if content_length > max_allowed_len {
        write_http_json(&mut stream, 413, "Payload Too Large", r#"{"error":"payload exceeds size limit"}"#).await;
        return Ok(());
    }

    // 2. Authenticate session (expiry + per-IP lockout + constant-time token & PIN check)
    {
        let mut sess = session.lock().await;
        let now = Instant::now();
        if now > sess.expires_at {
            write_http_json(&mut stream, 410, "Gone", r#"{"error":"pairing session expired; refresh QR on desktop"}"#).await;
            return Ok(());
        }
        // Prune stale per-IP failure trackers and bound map size against memory exhaustion
        sess.failed_attempts_by_ip
            .retain(|_, (_, last_ts)| now.duration_since(*last_ts).as_secs() < AUTH_LOCKOUT_WINDOW_SECS);
        let peer_ip = peer_addr.ip();
        let peer_failures = sess.failed_attempts_by_ip.get(&peer_ip).map(|(c, _)| *c).unwrap_or(0);
        if peer_failures >= MAX_FAILED_AUTH_ATTEMPTS {
            write_http_json(&mut stream, 429, "Too Many Requests", r#"{"error":"too many failed PIN attempts from this device; refresh QR on desktop"}"#).await;
            return Ok(());
        }
        let ok_token = constant_time_eq(hdr_token.as_bytes(), sess.token.as_bytes());
        let ok_pin = constant_time_eq(hdr_pin.as_bytes(), sess.pin.as_bytes());
        if !ok_token || !ok_pin {
            if sess.failed_attempts_by_ip.len() >= AUTH_TRACKER_CAP && !sess.failed_attempts_by_ip.contains_key(&peer_ip) {
                sess.failed_attempts_by_ip.clear();
            }
            let entry = sess.failed_attempts_by_ip.entry(peer_ip).or_insert((0, now));
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
            write_http_json(&mut stream, 401, "Unauthorized", r#"{"error":"invalid pairing token or PIN"}"#).await;
            return Ok(());
        }
        sess.failed_attempts_by_ip.remove(&peer_ip);
        if !hdr_device.is_empty() {
            sess.connected_peer = Some(hdr_device.clone());
        }
    }

    // 3. Route request
    match (method, path) {
        ("GET", "/api/lan-sync/ping") => {
            let (peer_id, device_name, record_count) = {
                let sess = session.lock().await;
                let count = serde_json::from_str::<serde_json::Value>(&sess.local_bundle_json)
                    .ok()
                    .and_then(|v| v.get("records").and_then(|r| r.as_object()).map(|m| m.len()))
                    .unwrap_or(0);
                (sess.peer_id.clone(), sess.device_name.clone(), count)
            };
            let _ = app.emit(
                "lan-sync-peer-connected",
                LanPeerConnectedEvent {
                    peer_name: if hdr_device.is_empty() { "Galleria Android".to_string() } else { hdr_device },
                    peer_ip: peer_addr.ip().to_string(),
                },
            );
            let resp = serde_json::json!({
                "ok": true,
                "protocol": "galleria-lan-sync-v1",
                "peerId": peer_id,
                "deviceName": device_name,
                "recordCount": record_count,
            })
            .to_string();
            write_http_json(&mut stream, 200, "OK", &resp).await;
        }
        ("POST", "/api/lan-sync/exchange") => {
            let mut body = buf[header_end..].to_vec();
            while body.len() < content_length {
                let remain = content_length - body.len();
                let to_read = remain.min(chunk.len());
                let n = match tokio::time::timeout(
                    Duration::from_secs(IO_TIMEOUT_SECS),
                    stream.read(&mut chunk[..to_read]),
                )
                .await
                {
                    Ok(Ok(n)) if n > 0 => n,
                    _ => {
                        write_http_json(&mut stream, 408, "Request Timeout", r#"{"error":"incomplete request body"}"#).await;
                        return Ok(());
                    }
                };
                body.extend_from_slice(&chunk[..n]);
            }
            body.truncate(content_length);

            let incoming_str = match String::from_utf8(body) {
                Ok(s) => s,
                Err(_) => {
                    write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"body must be UTF-8 JSON"}"#).await;
                    return Ok(());
                }
            };

            let parsed: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&incoming_str) {
                Ok(v) if v.get("schema").and_then(|s| s.as_str()) == Some("galleria-lan-sync-v1") => v,
                _ => {
                    write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"invalid galleria-lan-sync-v1 bundle"}"#).await;
                    return Ok(());
                }
            };

            let peer_name = parsed
                .get("deviceName")
                .and_then(|v| v.as_str())
                .unwrap_or("Galleria Android")
                .chars()
                .take(48)
                .collect::<String>();

            let outgoing_json = {
                let mut sess = session.lock().await;
                sess.connected_peer = Some(peer_name.clone());
                sess.local_bundle_json.clone()
            };

            let _ = app.emit(
                "lan-sync-peer-connected",
                LanPeerConnectedEvent {
                    peer_name,
                    peer_ip: peer_addr.ip().to_string(),
                },
            );
            let _ = app.emit(
                "lan-sync-bundle-received",
                LanBundleReceivedEvent {
                    peer_ip: peer_addr.ip().to_string(),
                    bundle_json: incoming_str,
                },
            );

            write_http_json(&mut stream, 200, "OK", &outgoing_json).await;
        }
        ("GET", "/api/lan-sync/media/list") => {
            let mut items = Vec::new();
            if let Ok(dir) = lan_sync_media_dir(&app) {
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten().take(500) {
                        if let Ok(meta) = entry.metadata() {
                            if meta.is_file() {
                                let name = entry.file_name().to_string_lossy().to_string();
                                let mtime = meta
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                items.push(serde_json::json!({
                                    "filename": name,
                                    "sizeBytes": meta.len(),
                                    "modifiedAt": mtime,
                                }));
                            }
                        }
                    }
                }
            }
            let resp = serde_json::json!({ "ok": true, "items": items }).to_string();
            write_http_json(&mut stream, 200, "OK", &resp).await;
        }
        ("POST", "/api/lan-sync/media/upload") => {
            let Some(safe_name) = sanitize_media_filename(&hdr_filename) else {
                write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"invalid or unsupported media filename"}"#).await;
                return Ok(());
            };
            if content_length == 0 {
                write_http_json(&mut stream, 400, "Bad Request", r#"{"error":"empty media upload"}"#).await;
                return Ok(());
            }
            let dir = match lan_sync_media_dir(&app) {
                Ok(d) => d,
                Err(e) => {
                    let msg = serde_json::json!({ "error": e }).to_string();
                    write_http_json(&mut stream, 500, "Internal Server Error", &msg).await;
                    return Ok(());
                }
            };
            let upload_nonce = UPLOAD_NONCE.fetch_add(1, Ordering::Relaxed);
            let part_path = dir.join(format!(".{safe_name}.{upload_nonce}.part"));

            // Stream directly to disk while hashing SHA-256 to avoid RAM spikes on 50MB RAWs
            let mut out_file = match tokio::fs::File::create(&part_path).await {
                Ok(f) => f,
                Err(e) => {
                    let msg = serde_json::json!({ "error": format!("disk write failed: {e}") }).to_string();
                    write_http_json(&mut stream, 500, "Internal Server Error", &msg).await;
                    return Ok(());
                }
            };
            let mut hasher = Sha256::new();
            let initial = &buf[header_end..];
            let initial_take = initial.len().min(content_length);
            if initial_take > 0 {
                hasher.update(&initial[..initial_take]);
                if out_file.write_all(&initial[..initial_take]).await.is_err() {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    write_http_json(&mut stream, 500, "Internal Server Error", r#"{"error":"disk write interrupted"}"#).await;
                    return Ok(());
                }
            }
            let mut written = initial_take;
            while written < content_length {
                let remain = content_length - written;
                let to_read = remain.min(chunk.len());
                let n = match tokio::time::timeout(
                    Duration::from_secs(IO_TIMEOUT_SECS),
                    stream.read(&mut chunk[..to_read]),
                )
                .await
                {
                    Ok(Ok(n)) if n > 0 => n,
                    _ => {
                        let _ = tokio::fs::remove_file(&part_path).await;
                        write_http_json(&mut stream, 408, "Request Timeout", r#"{"error":"incomplete media upload"}"#).await;
                        return Ok(());
                    }
                };
                hasher.update(&chunk[..n]);
                if out_file.write_all(&chunk[..n]).await.is_err() {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    write_http_json(&mut stream, 500, "Internal Server Error", r#"{"error":"disk write interrupted"}"#).await;
                    return Ok(());
                }
                written += n;
            }
            let _ = out_file.flush().await;
            drop(out_file);

            let actual_sha = hex::encode(hasher.finalize());
            if !hdr_sha256.is_empty() && !constant_time_eq(actual_sha.as_bytes(), hdr_sha256.as_bytes()) {
                let _ = tokio::fs::remove_file(&part_path).await;
                write_http_json(&mut stream, 422, "Unprocessable Entity", r#"{"error":"SHA-256 integrity mismatch"}"#).await;
                return Ok(());
            }

            let (target_path, final_name) = resolve_unique_media_path(&dir, &safe_name);
            if let Err(e) = tokio::fs::rename(&part_path, &target_path).await {
                let _ = tokio::fs::remove_file(&part_path).await;
                let msg = serde_json::json!({ "error": format!("failed finalizing media file: {e}") }).to_string();
                write_http_json(&mut stream, 500, "Internal Server Error", &msg).await;
                return Ok(());
            }

            let saved_str = target_path.to_string_lossy().to_string();
            let sync_dir_str = dir.to_string_lossy().to_string();
            let _ = app.emit(
                "lan-sync-media-received",
                LanMediaReceivedEvent {
                    peer_ip: peer_addr.ip().to_string(),
                    filename: final_name.clone(),
                    saved_path: saved_str,
                    sync_dir: sync_dir_str,
                    size_bytes: written as u64,
                    sha256: actual_sha.clone(),
                },
            );
            let resp = serde_json::json!({
                "ok": true,
                "filename": final_name,
                "sizeBytes": written,
                "sha256": actual_sha,
            })
            .to_string();
            write_http_json(&mut stream, 200, "OK", &resp).await;
        }
        _ => {
            write_http_json(&mut stream, 404, "Not Found", r#"{"error":"unknown lan-sync route"}"#).await;
        }
    }

    Ok(())
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

async fn write_http_json(stream: &mut TcpStream, status: u16, reason: &str, body: &str) {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = tokio::time::timeout(Duration::from_secs(IO_TIMEOUT_SECS), async {
        let _ = stream.write_all(header.as_bytes()).await;
        let _ = stream.write_all(body.as_bytes()).await;
        let _ = stream.flush().await;
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_rfc1918_lan_ipv4_only() {
        assert!(is_private_lan_ipv4(Ipv4Addr::new(192, 168, 1, 42)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(172, 16, 4, 9)));
        assert!(is_private_lan_ipv4(Ipv4Addr::new(172, 31, 255, 1)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(172, 32, 0, 1)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(169, 254, 169, 254)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_private_lan_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
    }

    #[test]
    fn constant_time_comparison_works() {
        assert!(constant_time_eq(b"123456", b"123456"));
        assert!(!constant_time_eq(b"123456", b"123457"));
        assert!(!constant_time_eq(b"123456", b"12345"));
        assert!(!constant_time_eq(b"", b""));
    }
}
