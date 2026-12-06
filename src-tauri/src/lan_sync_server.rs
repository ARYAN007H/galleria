//! Zero-Cloud Local Wi-Fi LAN Sync HTTP Server (Desktop <-> Android).
//! Binds strictly for the active pairing session, enforces constant-time ephemeral token + PIN
//! verification, private-LAN peer IP checks, 2 MiB payload bounds, 5-attempt lockout, and
//! 30-minute auto-expiry. No cloud relay, no wildcard CORS.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BUNDLE_BYTES: usize = 2 * 1024 * 1024;
const MAX_FAILED_AUTH_ATTEMPTS: u32 = 5;
const SESSION_TTL_SECS: u64 = 30 * 60;
const IO_TIMEOUT_SECS: u64 = 8;

struct LanSessionInner {
    peer_id: String,
    device_name: String,
    pin: String,
    token: String,
    local_bundle_json: String,
    failed_attempts: u32,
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
        failed_attempts: 0,
        expires_at: Instant::now() + Duration::from_secs(SESSION_TTL_SECS),
        connected_peer: None,
    }));
    let stop_flag = Arc::new(AtomicBool::new(false));

    let loop_stop = stop_flag.clone();
    let loop_session = session.clone();
    let loop_app = app.clone();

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
                    let conn_session = loop_session.clone();
                    let conn_app = loop_app.clone();
                    tauri::async_runtime::spawn(async move {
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
                _ => {}
            }
        }
    }

    if content_length > MAX_BUNDLE_BYTES {
        write_http_json(&mut stream, 413, "Payload Too Large", r#"{"error":"payload exceeds 2 MiB"}"#).await;
        return Ok(());
    }

    // 2. Authenticate session (expiry + lockout + constant-time token & PIN check)
    {
        let mut sess = session.lock().await;
        if Instant::now() > sess.expires_at {
            write_http_json(&mut stream, 410, "Gone", r#"{"error":"pairing session expired; refresh QR on desktop"}"#).await;
            return Ok(());
        }
        if sess.failed_attempts >= MAX_FAILED_AUTH_ATTEMPTS {
            write_http_json(&mut stream, 429, "Too Many Requests", r#"{"error":"too many failed PIN attempts; refresh QR on desktop"}"#).await;
            return Ok(());
        }
        let ok_token = constant_time_eq(hdr_token.as_bytes(), sess.token.as_bytes());
        let ok_pin = constant_time_eq(hdr_pin.as_bytes(), sess.pin.as_bytes());
        if !ok_token || !ok_pin {
            sess.failed_attempts += 1;
            write_http_json(&mut stream, 401, "Unauthorized", r#"{"error":"invalid pairing token or PIN"}"#).await;
            return Ok(());
        }
        sess.failed_attempts = 0;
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

            let parsed: serde_json::Value = match serde_json::from_str(&incoming_str) {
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
