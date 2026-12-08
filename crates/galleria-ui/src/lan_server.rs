//! Local Zero-Cloud LAN Sync HTTP/1.1 + UDP Discovery Server.
//!
//! Wire-compatible with `android/app/src/main/java/com/galleria/android/data/sync/LanSyncClient.kt`
//! and `src-tauri/src/lan_sync_server.rs`:
//! - Pairing QR payload:
//!   `galleria-sync://v1?peer=<peerId>&tok=<token>&pin=<6digits>&port=<port>[&host=<rfc1918>]&name=<name>`
//! - UDP discovery responder on port `47832` (`GALLERIA_DISCOVER_V1`)
//! - Authenticated endpoints (`X-Galleria-Token` + `X-Galleria-Pin`, constant-time compare):
//!   - `GET /api/lan-sync/ping`
//!   - `POST /api/lan-sync/exchange`

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use galleria_core::sync::{constant_time_eq, is_private_lan_ipv4};
use serde::{Deserialize, Serialize};

pub const DISCOVERY_UDP_PORT: u16 = 47832;
pub const DEFAULT_TCP_PORT: u16 = 47831;
pub const DISCOVERY_PROBE_MAGIC: &[u8] = b"GALLERIA_DISCOVER_V1";
pub const MAX_BUNDLE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MEDIA_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_HEADER_BYTES: usize = 16 * 1024;
pub const IO_TIMEOUT_SECS: u64 = 15;
pub const SESSION_TTL_SECS: u64 = 600;
pub const MAX_AUTH_FAILURES_PER_IP: u32 = 6;
pub const AUTH_LOCKOUT_SECS: u64 = 300;
pub const MAX_TRACKED_AUTH_IPS: usize = 256;
pub const MAX_ACTIVE_CONNS: usize = 32;
pub const MAX_QUEUED_BUNDLES: usize = 32;

#[derive(Debug, Clone)]
pub struct IncomingSyncEvent {
    pub peer_ip: String,
    pub peer_name: String,
    pub bundle_json: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PingResponse<'a> {
    ok: bool,
    protocol: &'static str,
    peer_id: &'a str,
    device_name: &'a str,
    record_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IncomingProbe {
    schema: Option<String>,
    device_name: Option<String>,
}

struct SessionShared {
    peer_id: String,
    device_name: String,
    pin: String,
    token: String,
    local_bundle_json: String,
    media_inbox_dir: Option<PathBuf>,
    connected_peer: Option<String>,
    incoming_bundles: VecDeque<IncomingSyncEvent>,
    incoming_uploads: VecDeque<PathBuf>,
    failed_attempts_by_ip: HashMap<IpAddr, (u32, Instant)>,
    expires_at: Instant,
}

struct ConnGuard(Arc<AtomicUsize>);
impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct ActiveLanServer {
    pub peer_id: String,
    pub device_name: String,
    pub host: Option<String>,
    pub port: u16,
    pub pin: String,
    pub token: String,
    stop_flag: Arc<AtomicBool>,
    shared: Arc<Mutex<SessionShared>>,
}

impl ActiveLanServer {
    /// Starts the LAN sync TCP + UDP discovery server on `preferred_port` (falling back to ephemeral).
    pub fn start(
        preferred_port: u16,
        device_name: String,
        local_bundle_json: String,
    ) -> Result<Self, String> {
        let port = if preferred_port >= 1024 {
            preferred_port
        } else {
            DEFAULT_TCP_PORT
        };
        let listener = TcpListener::bind(("0.0.0.0", port))
            .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
            .map_err(|e| format!("Failed binding LAN sync listener: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("Failed configuring non-blocking listener: {e}"))?;
        let bound_port = listener
            .local_addr()
            .map_err(|e| format!("Failed reading bound LAN sync port: {e}"))?
            .port();

        let peer_id = generate_peer_id();
        let token = generate_token();
        let pin = generate_pin();
        let host = detect_local_rfc1918_ipv4();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(SessionShared {
            peer_id: peer_id.clone(),
            device_name: device_name.clone(),
            pin: pin.clone(),
            token: token.clone(),
            local_bundle_json,
            media_inbox_dir: None,
            connected_peer: None,
            incoming_bundles: VecDeque::new(),
            incoming_uploads: VecDeque::new(),
            failed_attempts_by_ip: HashMap::new(),
            expires_at: Instant::now() + Duration::from_secs(SESSION_TTL_SECS),
        }));

        // TCP HTTP/1.1 worker thread (bounded active connection count)
        let tcp_stop = Arc::clone(&stop_flag);
        let tcp_shared = Arc::clone(&shared);
        let active_conns = Arc::new(AtomicUsize::new(0));
        std::thread::Builder::new()
            .name("galleria-lan-tcp".into())
            .spawn(move || {
                while !tcp_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, addr)) => {
                            if !is_allowed_peer_ip(addr.ip()) {
                                continue;
                            }
                            if active_conns.load(Ordering::Relaxed) >= MAX_ACTIVE_CONNS {
                                write_json_resp(
                                    &mut stream,
                                    503,
                                    "Service Unavailable",
                                    r#"{"error":"too many concurrent LAN sync connections"}"#,
                                );
                                continue;
                            }
                            active_conns.fetch_add(1, Ordering::Relaxed);
                            let guard = ConnGuard(Arc::clone(&active_conns));
                            let conn_shared = Arc::clone(&tcp_shared);
                            let peer_ip = addr.ip();
                            if std::thread::Builder::new()
                                .name("galleria-lan-conn".into())
                                .spawn(move || {
                                    let _guard = guard;
                                    let _ = handle_client(stream, peer_ip, &conn_shared);
                                })
                                .is_err()
                            {
                                // guard drops and decrements counter
                            }
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(60));
                        }
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(120));
                        }
                    }
                }
            })
            .map_err(|e| format!("Failed spawning LAN TCP thread: {e}"))?;

        // UDP LAN discovery responder (RFC1918 only; exposes zero secrets)
        if let Ok(sock) = UdpSocket::bind(("0.0.0.0", DISCOVERY_UDP_PORT)) {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
            let udp_stop = Arc::clone(&stop_flag);
            let udp_peer = peer_id.clone();
            let udp_name = device_name.clone();
            let udp_host = host.clone();
            let _ = std::thread::Builder::new()
                .name("galleria-lan-udp".into())
                .spawn(move || {
                    let mut pkt = [0u8; 256];
                    while !udp_stop.load(Ordering::Relaxed) {
                        if let Ok((n, src)) = sock.recv_from(&mut pkt) {
                            if !is_allowed_peer_ip(src.ip()) {
                                continue;
                            }
                            if n >= DISCOVERY_PROBE_MAGIC.len()
                                && &pkt[..DISCOVERY_PROBE_MAGIC.len()] == DISCOVERY_PROBE_MAGIC
                            {
                                let reply = serde_json::json!({
                                    "protocol": "galleria-lan-sync-v1",
                                    "peerId": udp_peer,
                                    "deviceName": udp_name,
                                    "host": udp_host.as_deref().unwrap_or(""),
                                    "port": bound_port,
                                })
                                .to_string();
                                let _ = sock.send_to(reply.as_bytes(), src);
                            }
                        }
                    }
                });
        }

        Ok(Self {
            peer_id,
            device_name,
            host,
            port: bound_port,
            pin,
            token,
            stop_flag,
            shared,
        })
    }

    pub fn update_local_bundle(&self, bundle_json: String) {
        if bundle_json.len() <= MAX_BUNDLE_BYTES {
            if let Ok(mut guard) = self.shared.lock() {
                guard.local_bundle_json = bundle_json;
            }
        }
    }

    pub fn connected_peer(&self) -> Option<String> {
        self.shared
            .lock()
            .ok()
            .and_then(|g| g.connected_peer.clone())
    }

    pub fn set_media_inbox_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.shared.lock() {
            guard.media_inbox_dir = Some(dir);
        }
    }

    pub fn drain_uploads(&self) -> Vec<PathBuf> {
        if let Ok(mut guard) = self.shared.lock() {
            guard.incoming_uploads.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn drain_incoming(&self) -> Vec<IncomingSyncEvent> {
        if let Ok(mut guard) = self.shared.lock() {
            guard.incoming_bundles.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    /// Encodes the Android-compatible pairing QR URI (`LanSyncClient.kt`).
    /// Omits `host=` unless a valid RFC-1918 LAN IPv4 is present so Android cleanly falls back
    /// to UDP auto-discovery when offline or behind NAT without failing `isPrivateLanIpv4()`.
    pub fn pairing_uri(&self) -> String {
        let mut uri = format!(
            "galleria-sync://v1?peer={}&tok={}&pin={}&port={}",
            pct_encode(&self.peer_id),
            pct_encode(&self.token),
            pct_encode(&self.pin),
            self.port,
        );
        if let Some(ref ip) = self.host {
            uri.push_str("&host=");
            uri.push_str(&pct_encode(ip));
        }
        uri.push_str("&name=");
        uri.push_str(&pct_encode(&self.device_name));
        uri
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

impl Drop for ActiveLanServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn is_allowed_peer_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_lan_ipv4(&v4.to_string()) || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                is_private_lan_ipv4(&v4.to_string()) || v4.is_loopback()
            } else {
                v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00
            }
        }
    }
}

fn detect_local_rfc1918_ipv4() -> Option<String> {
    for target in ["192.168.1.1:80", "10.0.0.1:80", "8.8.8.8:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    if let IpAddr::V4(v4) = addr.ip() {
                        let s = v4.to_string();
                        if is_private_lan_ipv4(&s) {
                            return Some(s);
                        }
                    }
                }
            }
        }
    }
    None
}

fn handle_client(
    mut stream: TcpStream,
    peer_ip: IpAddr,
    shared: &Arc<Mutex<SessionShared>>,
) -> Result<(), ()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(IO_TIMEOUT_SECS)));

    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_deadline = Instant::now() + Duration::from_secs(IO_TIMEOUT_SECS);
    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if Instant::now() > header_deadline {
            write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"header deadline exceeded"}"#);
            return Ok(());
        }
        if buf.len() >= MAX_HEADER_BYTES {
            write_json_resp(&mut stream, 431, "Request Header Fields Too Large", r#"{"error":"headers too large"}"#);
            return Ok(());
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Ok(()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => {
                write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"header timeout"}"#);
                return Ok(());
            }
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");
    let path = raw_target.split('?').next().unwrap_or("");

    let mut hdr_token = String::new();
    let mut hdr_pin = String::new();
    let mut hdr_device = String::new();
    let mut hdr_filename = String::new();
    let mut parsed_content_length: Option<usize> = None;
    let mut has_transfer_encoding = false;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let k_low = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match k_low.as_str() {
                "x-galleria-token" => hdr_token = val.to_string(),
                "x-galleria-pin" => hdr_pin = val.to_string(),
                "x-galleria-device" => hdr_device = val.chars().take(48).collect(),
                "x-galleria-filename" => hdr_filename = val.to_string(),
                "transfer-encoding" => has_transfer_encoding = true,
                "content-length" => {
                    let Ok(n) = val.parse::<usize>() else {
                        write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"invalid Content-Length"}"#);
                        return Ok(());
                    };
                    if let Some(prev) = parsed_content_length {
                        if prev != n {
                            write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"conflicting Content-Length"}"#);
                            return Ok(());
                        }
                    }
                    parsed_content_length = Some(n);
                }
                _ => {}
            }
        }
    }

    if has_transfer_encoding {
        write_json_resp(&mut stream, 501, "Not Implemented", r#"{"error":"Transfer-Encoding unsupported"}"#);
        return Ok(());
    }
    let content_length = parsed_content_length.unwrap_or(0);
    let max_body = if path == "/api/lan-sync/media/upload" {
        header_deadline = Instant::now() + Duration::from_secs(45);
        MAX_MEDIA_UPLOAD_BYTES
    } else {
        MAX_BUNDLE_BYTES
    };
    if content_length > max_body {
        write_json_resp(&mut stream, 413, "Payload Too Large", r#"{"error":"payload exceeds safety limit"}"#);
        return Ok(());
    }

    // Auth check with TTL, non-empty credentials & brute-force lockout
    {
        let Ok(mut sess) = shared.lock() else {
            return Ok(());
        };
        let now = Instant::now();
        if now > sess.expires_at {
            write_json_resp(&mut stream, 410, "Gone", r#"{"error":"pairing session expired"}"#);
            return Ok(());
        }
        sess.failed_attempts_by_ip
            .retain(|_, (_, last)| now.duration_since(*last) < Duration::from_secs(AUTH_LOCKOUT_SECS));
        if sess.failed_attempts_by_ip.len() >= MAX_TRACKED_AUTH_IPS
            && !sess.failed_attempts_by_ip.contains_key(&peer_ip)
        {
            write_json_resp(&mut stream, 429, "Too Many Requests", r#"{"error":"too many failed peers"}"#);
            return Ok(());
        }
        if let Some((fails, _)) = sess.failed_attempts_by_ip.get(&peer_ip) {
            if *fails >= MAX_AUTH_FAILURES_PER_IP {
                write_json_resp(&mut stream, 429, "Too Many Requests", r#"{"error":"peer temporarily locked out"}"#);
                return Ok(());
            }
        }
        let ok_tok = !hdr_token.is_empty()
            && !sess.token.is_empty()
            && constant_time_eq(hdr_token.as_bytes(), sess.token.as_bytes());
        let ok_pin = !hdr_pin.is_empty()
            && !sess.pin.is_empty()
            && constant_time_eq(hdr_pin.as_bytes(), sess.pin.as_bytes());
        if !(ok_tok && ok_pin) {
            let entry = sess
                .failed_attempts_by_ip
                .entry(peer_ip)
                .or_insert((0, now));
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
            write_json_resp(&mut stream, 401, "Unauthorized", r#"{"error":"invalid token or PIN"}"#);
            return Ok(());
        }
        sess.failed_attempts_by_ip.remove(&peer_ip);
        if !hdr_device.is_empty() {
            sess.connected_peer = Some(hdr_device.clone());
        }
    }

    match (method, path) {
        ("GET", "/api/lan-sync/ping") => {
            let Ok(sess) = shared.lock() else {
                return Ok(());
            };
            let record_count = serde_json::from_str::<serde_json::Value>(&sess.local_bundle_json)
                .ok()
                .and_then(|v| v.get("records").and_then(|r| r.as_object()).map(|m| m.len()))
                .unwrap_or(0);
            let resp = serde_json::to_string(&PingResponse {
                ok: true,
                protocol: "galleria-lan-sync-v1",
                peer_id: &sess.peer_id,
                device_name: &sess.device_name,
                record_count,
            })
            .unwrap_or_else(|_| r#"{"ok":true,"protocol":"galleria-lan-sync-v1"}"#.to_string());
            write_json_resp(&mut stream, 200, "OK", &resp);
        }
        ("POST", "/api/lan-sync/exchange") => {
            let mut body = buf[header_end..].to_vec();
            while body.len() < content_length {
                if Instant::now() > header_deadline {
                    write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"body deadline exceeded"}"#);
                    return Ok(());
                }
                let remain = content_length - body.len();
                let to_read = remain.min(chunk.len());
                match stream.read(&mut chunk[..to_read]) {
                    Ok(0) | Err(_) => {
                        write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"incomplete request body"}"#);
                        return Ok(());
                    }
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                }
            }
            body.truncate(content_length);
            let incoming_str = match String::from_utf8(body) {
                Ok(s) => s,
                Err(_) => {
                    write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"UTF-8 JSON required"}"#);
                    return Ok(());
                }
            };
            let probe = match serde_json::from_str::<IncomingProbe>(&incoming_str) {
                Ok(p) if p.schema.as_deref() == Some("galleria-lan-sync-v1") => p,
                _ => {
                    write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"invalid galleria-lan-sync-v1 bundle"}"#);
                    return Ok(());
                }
            };
            let peer_name = probe
                .device_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if hdr_device.is_empty() {
                        "Galleria Android".to_string()
                    } else {
                        hdr_device
                    }
                });
            let outgoing_json = {
                let Ok(mut sess) = shared.lock() else {
                    return Ok(());
                };
                if sess.incoming_bundles.len() >= MAX_QUEUED_BUNDLES {
                    write_json_resp(&mut stream, 429, "Too Many Requests", r#"{"error":"sync queue full"}"#);
                    return Ok(());
                }
                sess.connected_peer = Some(peer_name.clone());
                sess.incoming_bundles.push_back(IncomingSyncEvent {
                    peer_ip: peer_ip.to_string(),
                    peer_name,
                    bundle_json: incoming_str,
                });
                sess.local_bundle_json.clone()
            };
            write_json_resp(&mut stream, 200, "OK", &outgoing_json);
        }
        ("GET", "/api/lan-sync/media/list") => {
            let files: Vec<String> = {
                let Ok(sess) = shared.lock() else {
                    return Ok(());
                };
                sess.media_inbox_dir
                    .as_ref()
                    .and_then(|dir| std::fs::read_dir(dir).ok())
                    .map(|rd| {
                        rd.flatten()
                            .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let body = serde_json::json!({ "ok": true, "files": files }).to_string();
            write_json_resp(&mut stream, 200, "OK", &body);
        }
        ("POST", "/api/lan-sync/media/upload") => {
            let inbox = {
                let Ok(sess) = shared.lock() else {
                    return Ok(());
                };
                if sess.incoming_uploads.len() >= MAX_QUEUED_BUNDLES {
                    write_json_resp(&mut stream, 429, "Too Many Requests", r#"{"error":"upload queue full"}"#);
                    return Ok(());
                }
                sess.media_inbox_dir.clone()
            };
            let Some(dir) = inbox else {
                write_json_resp(&mut stream, 503, "Service Unavailable", r#"{"error":"media inbox unconfigured"}"#);
                return Ok(());
            };
            if content_length == 0 {
                write_json_resp(&mut stream, 400, "Bad Request", r#"{"error":"empty upload"}"#);
                return Ok(());
            }
            let _ = std::fs::create_dir_all(&dir);
            let safe_name = sanitize_upload_filename(&hdr_filename);
            let mut dest = dir.join(&safe_name);
            if dest.exists() {
                let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("mobile");
                let ext = dest.extension().and_then(|s| s.to_str()).unwrap_or("jpg");
                dest = dir.join(format!("{stem}_{}.{ext}", entropy_u64(9) & 0xffff));
            }
            let mut body = buf[header_end..].to_vec();
            while body.len() < content_length {
                if Instant::now() > header_deadline {
                    write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"upload deadline exceeded"}"#);
                    return Ok(());
                }
                let remain = content_length - body.len();
                let to_read = remain.min(chunk.len());
                match stream.read(&mut chunk[..to_read]) {
                    Ok(0) | Err(_) => {
                        write_json_resp(&mut stream, 408, "Request Timeout", r#"{"error":"incomplete upload body"}"#);
                        return Ok(());
                    }
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                }
            }
            body.truncate(content_length);
            let tmp_name = format!(
                ".upload_{}_{}.tmp",
                std::process::id(),
                entropy_u64(11) & 0xffff_ffff
            );
            let tmp_dest = dir.join(tmp_name);
            if std::fs::write(&tmp_dest, &body)
                .and_then(|_| std::fs::rename(&tmp_dest, &dest))
                .is_err()
            {
                let _ = std::fs::remove_file(&tmp_dest);
                write_json_resp(&mut stream, 500, "Internal Server Error", r#"{"error":"failed saving mobile media"}"#);
                return Ok(());
            }
            if let Ok(mut sess) = shared.lock() {
                if sess.incoming_uploads.len() < MAX_QUEUED_BUNDLES {
                    sess.incoming_uploads.push_back(dest.clone());
                }
            }
            let resp = serde_json::json!({
                "ok": true,
                "filename": dest.file_name().and_then(|n| n.to_str()).unwrap_or("photo.jpg"),
            })
            .to_string();
            write_json_resp(&mut stream, 200, "OK", &resp);
        }
        _ => {
            write_json_resp(&mut stream, 404, "Not Found", r#"{"error":"unknown lan-sync route"}"#);
        }
    }

    Ok(())
}

fn sanitize_upload_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("photo.jpg").trim();
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .take(96)
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') {
        "mobile_upload.jpg".to_string()
    } else {
        cleaned
    }
}

fn write_json_resp(stream: &mut TcpStream, status: u16, reason: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn pct_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn entropy_u64(salt: u64) -> u64 {
    let mut buf = [0u8; 8];
    if getrandom::getrandom(&mut buf).is_ok() {
        return u64::from_le_bytes(buf) ^ salt;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5eed_cafe_u64);
    let mut x = nanos ^ ((std::process::id() as u64) << 32) ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
    x ^ (x >> 33)
}

fn generate_peer_id() -> String {
    format!("desk-{:08x}", (entropy_u64(1) & 0xffff_ffff) as u32)
}

fn generate_pin() -> String {
    let code = (entropy_u64(2) % 900_000) + 100_000;
    format!("{code:06}")
}

fn generate_token() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-";
    let mut out = String::with_capacity(28);
    let mut r = entropy_u64(3);
    for i in 0..28 {
        if i % 8 == 0 {
            r = entropy_u64(100 + i as u64);
        }
        out.push(ALPHABET[(r as usize) & 63] as char);
        r >>= 6;
    }
    out
}

#[allow(dead_code)]
fn _keep_ipv4_type(_ip: Ipv4Addr) {}
