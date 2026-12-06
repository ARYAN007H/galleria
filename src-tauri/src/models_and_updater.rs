//! On-device ONNX model manager (4 quantized models) & GitHub Releases auto-updater
//! for Galleria Expressive Desktop (Linux AppImage/DEB/RPM, Windows NSIS/MSI, macOS DMG).
//!
//! Security invariants:
//! - Outbound downloads strictly allowlist HTTPS hosts (Hugging Face / GitHub Releases).
//! - All files are confined inside `$APP_DATA_DIR/models/` or `$APP_CACHE_DIR/updates/`
//!   with sanitized filenames and atomic `.part` -> final renames.
//! - Update downloads verify exact byte length against GitHub Release asset metadata before
//!   renaming and never pass untrusted paths to a shell.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

const GITHUB_RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/ARYAN007H/galleria/releases/latest";
const MAX_MODEL_BYTES: u64 = 250 * 1024 * 1024;
const MAX_UPDATE_BYTES: u64 = 400 * 1024 * 1024;

#[derive(Default)]
pub struct TransferCancelState {
    cancels: Mutex<HashMap<String, Arc<AtomicBool>>>,
    update_in_flight: AtomicBool,
}

impl TransferCancelState {
    fn register(&self, key: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.cancels.lock() {
            map.insert(key.to_string(), flag.clone());
        }
        flag
    }

    fn cancel(&self, key: &str) {
        if let Ok(map) = self.cancels.lock() {
            if let Some(flag) = map.get(key) {
                flag.store(true, Ordering::SeqCst);
            }
        }
    }

    fn clear(&self, key: &str) {
        if let Ok(mut map) = self.cancels.lock() {
            map.remove(key);
        }
    }
}

struct ModelCatalogEntry {
    id: &'static str,
    name: &'static str,
    file_name: &'static str,
    download_url: &'static str,
    expected_bytes: u64,
    expected_sha256: &'static str,
    runtime: &'static str,
    description: &'static str,
    fallback_label: &'static str,
}

const MODEL_CATALOG: &[ModelCatalogEntry] = &[
    ModelCatalogEntry {
        id: "semantic-clip",
        name: "MobileCLIP-S0 Vision (INT8)",
        file_name: "mobileclip-s0-vision-int8.onnx",
        download_url: "https://huggingface.co/Xenova/mobileclip_s0/resolve/main/onnx/vision_model_quantized.onnx",
        expected_bytes: 11_846_843,
        expected_sha256: "fcbd153d1aa1314fb72ea39b20c37e0572e7e7b05359b51f3efee5d682658472",
        runtime: "ONNX INT8 Weights · Offline Cache",
        description: "Offline semantic image embeddings for natural-language gallery search.",
        fallback_label: "Active: Offline Visual Concept Taxonomy",
    },
    ModelCatalogEntry {
        id: "subject-seg",
        name: "MODNet Subject Matting (INT8)",
        file_name: "modnet-subject-int8.onnx",
        download_url: "https://huggingface.co/Xenova/modnet/resolve/main/onnx/model_quantized.onnx",
        expected_bytes: 6_632_188,
        expected_sha256: "92e49898c3e05a6d7a944fc67a8cb87c4aad754ffb6ebd949528c7d1105fee3a",
        runtime: "ONNX INT8 Weights · Offline Cache",
        description: "Fast portrait, subject, and background alpha matte extraction in Darkroom.",
        fallback_label: "Active: Spectral Saliency Mask Engine",
    },
    ModelCatalogEntry {
        id: "depth-bokeh",
        name: "Depth Anything V2 Small (INT8)",
        file_name: "depth-anything-v2-small-int8.onnx",
        download_url: "https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/main/onnx/model_quantized.onnx",
        expected_bytes: 27_258_801,
        expected_sha256: "fcf51f1b230362b28690bb9d1809bf0431f29cad20534e3f589bd7285547f20d",
        runtime: "ONNX INT8 Weights · Offline Cache",
        description: "Monocular depth estimation for optical Lens Blur bokeh and focus racking.",
        fallback_label: "Active: Fast Gradient Depth Estimator",
    },
    ModelCatalogEntry {
        id: "neural-denoise",
        name: "Swin2SR Neural Restore & Denoise (INT8)",
        file_name: "swin2sr-denoise-int8.onnx",
        download_url: "https://huggingface.co/Xenova/swin2SR-classical-sr-x2-64/resolve/main/onnx/model_quantized.onnx",
        expected_bytes: 21_471_413,
        expected_sha256: "83cff83efba9df253c5d11cda5b944d0ce4d4ef595d2669dc268421519fe34ec",
        runtime: "ONNX INT8 Weights · Offline Cache",
        description: "Local transformer-based high-ISO denoise and fine detail restoration.",
        fallback_label: "Active: LightCraft Guided Filter Denoise",
    },
];

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatusDto {
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    pub installed_bytes: u64,
    pub runtime: String,
    pub description: String,
    pub fallback_label: String,
    pub installed: bool,
    pub local_path: Option<String>,
    pub download_url: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModelProgressEvent {
    pub id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: String,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub asset_url: Option<String>,
    pub checksum_url: Option<String>,
    pub platform_label: String,
    pub install_strategy: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadResult {
    pub file_path: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub checksum_verified: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsageDto {
    pub thumb_cache_bytes: u64,
    pub model_bytes: u64,
    pub update_cache_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Deserialize)]
struct GithubReleaseAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GithubReleaseResponse {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    published_at: Option<String>,
    draft: Option<bool>,
    prerelease: Option<bool>,
    assets: Vec<GithubReleaseAsset>,
}

fn build_http_client() -> Result<reqwest::Client, String> {
    let ua = format!("Galleria-Expressive/{}", env!("CARGO_PKG_VERSION"));
    reqwest::Client::builder()
        .user_agent(ua)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 6 {
                return attempt.error("Too many redirects");
            }
            if is_allowed_download_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.error("Blocked redirect to untrusted host")
            }
        }))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

fn is_allowed_download_url(raw: &str) -> bool {
    if is_allowed_update_url(raw) {
        return true;
    }
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    h == "huggingface.co"
        || h.ends_with(".huggingface.co")
        || h == "hf.co"
        || h.ends_with(".hf.co")
        || h == "cdn-lfs.hf.co"
        || h == "cdn-lfs-us-1.hf.co"
        || h == "cdn-lfs-eu-1.hf.co"
}

fn is_allowed_update_url(raw: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();
    if h == "github.com" {
        return path.starts_with("/aryan007h/galleria/");
    }
    if h == "api.github.com" {
        return path.starts_with("/repos/aryan007h/galleria/");
    }
    h == "objects.githubusercontent.com"
        || h == "release-assets.githubusercontent.com"
        || h == "github-releases.githubusercontent.com"
}

fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .replace(['\\', '/'], "_")
        .replace("..", "_")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(110)
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve app data directory: {e}"))?;
    let dir = base.join("models");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create models dir: {e}"))?;
    Ok(dir)
}

fn updates_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Could not resolve app cache directory: {e}"))?;
    let dir = base.join("updates");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create updates dir: {e}"))?;
    Ok(dir)
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let (core, is_pre) = match trimmed.split_once('-') {
        Some((c, _)) => (c, true),
        None => (trimmed, false),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch, is_pre))
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let (Some(l), Some(c)) = (parse_semver(latest), parse_semver(current)) else {
        return false;
    };
    let l_core = (l.0, l.1, l.2);
    let c_core = (c.0, c.1, c.2);
    if l_core != c_core {
        return l_core > c_core;
    }
    // Stable release (is_pre == false) is newer than pre-release of same version
    !l.3 && c.3
}

fn detect_desktop_packaging() -> (&'static str, &'static str) {
    #[cfg(target_os = "windows")]
    {
        return ("Windows x64", "windows-installer");
    }
    #[cfg(target_os = "macos")]
    {
        #[cfg(target_arch = "aarch64")]
        return ("macOS Apple Silicon", "macos-dmg");
        #[cfg(not(target_arch = "aarch64"))]
        return ("macOS Intel", "macos-dmg");
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("APPIMAGE").is_some() {
            return ("Linux AppImage", "linux-appimage");
        }
        if Path::new("/etc/debian_version").exists() {
            return ("Linux (.deb)", "linux-deb");
        }
        if Path::new("/etc/redhat-release").exists() || Path::new("/etc/fedora-release").exists() {
            return ("Linux (.rpm)", "linux-rpm");
        }
        return ("Linux AppImage", "linux-appimage");
    }
    #[allow(unreachable_code)]
    ("Desktop", "open-release")
}

fn pick_best_asset<'a>(
    assets: &'a [GithubReleaseAsset],
    strategy: &str,
) -> Option<&'a GithubReleaseAsset> {
    let find_suffix = |suffix: &str| {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(suffix))
    };

    match strategy {
        "windows-installer" => find_suffix("-setup.exe")
            .or_else(|| find_suffix(".exe"))
            .or_else(|| find_suffix(".msi")),
        "macos-dmg" => {
            #[cfg(target_arch = "aarch64")]
            {
                find_suffix("aarch64.dmg").or_else(|| find_suffix(".dmg"))
            }
            #[cfg(not(target_arch = "aarch64"))]
            {
                find_suffix("x64.dmg")
                    .or_else(|| find_suffix("x86_64.dmg"))
                    .or_else(|| find_suffix(".dmg"))
            }
        }
        "linux-deb" => find_suffix("_amd64.deb")
            .or_else(|| find_suffix(".deb"))
            .or_else(|| find_suffix(".appimage")),
        "linux-rpm" => find_suffix(".rpm").or_else(|| find_suffix(".appimage")),
        _ => find_suffix(".appimage")
            .or_else(|| find_suffix("_amd64.deb"))
            .or_else(|| find_suffix(".rpm")),
    }
}

#[tauri::command]
pub async fn get_model_catalog_status(app: AppHandle) -> Result<Vec<ModelStatusDto>, String> {
    let dir = models_dir(&app)?;
    let mut out = Vec::with_capacity(MODEL_CATALOG.len());
    for entry in MODEL_CATALOG {
        let target = dir.join(entry.file_name);
        let meta = std::fs::metadata(&target).ok();
        let installed_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let installed = installed_bytes >= 64 * 1024;
        out.push(ModelStatusDto {
            id: entry.id.to_string(),
            name: entry.name.to_string(),
            size_bytes: entry.expected_bytes,
            installed_bytes,
            runtime: entry.runtime.to_string(),
            description: entry.description.to_string(),
            fallback_label: entry.fallback_label.to_string(),
            installed,
            local_path: if installed {
                Some(target.to_string_lossy().to_string())
            } else {
                None
            },
            download_url: entry.download_url.to_string(),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn download_neural_model(
    app: AppHandle,
    state: tauri::State<'_, TransferCancelState>,
    model_id: String,
) -> Result<ModelStatusDto, String> {
    let entry = MODEL_CATALOG
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;

    if !is_allowed_download_url(entry.download_url) {
        return Err("Model download URL rejected by host allowlist".to_string());
    }

    let dir = models_dir(&app)?;
    let final_path = dir.join(entry.file_name);
    let part_path = dir.join(format!("{}.part", entry.file_name));

    let cancel_flag = state.register(entry.id);
    let client = build_http_client()?;

    let result: Result<u64, String> = async {
        let resp = client
            .get(entry.download_url)
            .send()
            .await
            .map_err(|e| format!("Network error downloading {}: {e}", entry.name))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Server returned HTTP {} while downloading {}",
                resp.status().as_u16(),
                entry.name
            ));
        }

        let total_bytes = resp.content_length().unwrap_or(entry.expected_bytes);
        if total_bytes > MAX_MODEL_BYTES {
            return Err("Remote model exceeds safety size cap".to_string());
        }

        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Could not create temp model file: {e}"))?;

        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();
        let mut checked_header = false;
        let mut hasher = Sha256::new();

        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::SeqCst) {
                return Err("Download cancelled".to_string());
            }
            let chunk = chunk_res.map_err(|e| format!("Stream interrupted: {e}"))?;
            if !checked_header && !chunk.is_empty() {
                checked_header = true;
                // Guard against error HTML pages masquerading as .onnx
                if chunk.starts_with(b"<!DOCTYPE") || chunk.starts_with(b"<html") {
                    return Err("Unexpected HTML response instead of ONNX weights".to_string());
                }
            }
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_MODEL_BYTES {
                return Err("Model exceeded maximum allowed size".to_string());
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Disk write failed: {e}"))?;

            if last_emit.elapsed() >= Duration::from_millis(90) || downloaded >= total_bytes {
                last_emit = Instant::now();
                let pct = if total_bytes > 0 {
                    ((downloaded.saturating_mul(100)) / total_bytes).min(99) as u8
                } else {
                    0
                };
                let _ = app.emit(
                    "model-download-progress",
                    ModelProgressEvent {
                        id: entry.id.to_string(),
                        downloaded_bytes: downloaded,
                        total_bytes,
                        percent: pct,
                    },
                );
            }
        }

        file.flush()
            .await
            .map_err(|e| format!("Failed flushing model to disk: {e}"))?;
        drop(file);

        if downloaded < 64 * 1024 {
            return Err("Downloaded model file is incomplete".to_string());
        }

        let actual_sha256: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual_sha256 != entry.expected_sha256 {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!(
                "Model integrity check failed for {} (SHA-256 mismatch)",
                entry.name
            ));
        }

        tokio::fs::rename(&part_path, &final_path)
            .await
            .map_err(|e| format!("Could not finalize model file: {e}"))?;

        let _ = app.emit(
            "model-download-progress",
            ModelProgressEvent {
                id: entry.id.to_string(),
                downloaded_bytes: downloaded,
                total_bytes: downloaded,
                percent: 100,
            },
        );
        Ok(downloaded)
    }
    .await;

    state.clear(entry.id);

    match result {
        Ok(bytes) => Ok(ModelStatusDto {
            id: entry.id.to_string(),
            name: entry.name.to_string(),
            size_bytes: entry.expected_bytes,
            installed_bytes: bytes,
            runtime: entry.runtime.to_string(),
            description: entry.description.to_string(),
            fallback_label: entry.fallback_label.to_string(),
            installed: true,
            local_path: Some(final_path.to_string_lossy().to_string()),
            download_url: entry.download_url.to_string(),
        }),
        Err(err) => {
            let _ = std::fs::remove_file(&part_path);
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn cancel_model_download(
    state: tauri::State<'_, TransferCancelState>,
    model_id: String,
) -> Result<(), String> {
    state.cancel(&model_id);
    Ok(())
}

#[tauri::command]
pub async fn delete_neural_model(app: AppHandle, model_id: String) -> Result<(), String> {
    let entry = MODEL_CATALOG
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    let dir = models_dir(&app)?;
    let final_path = dir.join(entry.file_name);
    let part_path = dir.join(format!("{}.part", entry.file_name));
    if final_path.exists() {
        std::fs::remove_file(&final_path)
            .map_err(|e| format!("Failed to delete model file: {e}"))?;
    }
    let _ = std::fs::remove_file(&part_path);
    Ok(())
}

#[tauri::command]
pub async fn check_for_app_update() -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let client = build_http_client()?;

    let resp = client
        .get(GITHUB_RELEASES_LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub Releases (check internet connection): {e}"))?;

    if resp.status().as_u16() == 403 || resp.status().as_u16() == 429 {
        return Err("GitHub API rate limit reached — please try again in a few minutes.".to_string());
    }
    if resp.status().as_u16() == 404 {
        return Err("No published GitHub releases found yet.".to_string());
    }
    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases returned HTTP {}",
            resp.status().as_u16()
        ));
    }

    let release: GithubReleaseResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

    if release.draft.unwrap_or(false) || release.prerelease.unwrap_or(false) {
        return Ok(UpdateCheckResult {
            available: false,
            current_version: current_version.clone(),
            latest_version: current_version,
            release_name: String::new(),
            release_notes: String::new(),
            release_url: release.html_url,
            published_at: release.published_at.unwrap_or_default(),
            asset_name: None,
            asset_size: 0,
            asset_url: None,
            checksum_url: None,
            platform_label: detect_desktop_packaging().0.to_string(),
            install_strategy: detect_desktop_packaging().1.to_string(),
        });
    }

    let latest_version = release.tag_name.trim_start_matches(['v', 'V']).to_string();
    let available = is_newer_version(&latest_version, &current_version);
    let (platform_label, install_strategy) = detect_desktop_packaging();
    let chosen = pick_best_asset(&release.assets, install_strategy);
    let checksum_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"));

    Ok(UpdateCheckResult {
        available,
        current_version,
        latest_version,
        release_name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        release_notes: release.body.unwrap_or_default().chars().take(4000).collect(),
        release_url: release.html_url,
        published_at: release.published_at.unwrap_or_default(),
        asset_name: chosen.map(|a| a.name.clone()),
        asset_size: chosen.map(|a| a.size).unwrap_or(0),
        asset_url: chosen.map(|a| a.browser_download_url.clone()),
        checksum_url: checksum_asset.map(|a| a.browser_download_url.clone()),
        platform_label: platform_label.to_string(),
        install_strategy: install_strategy.to_string(),
    })
}

fn parse_expected_sha256(manifest: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let digest = parts.next().unwrap_or("");
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        let base = name.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
        if digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit()) && base == target {
            return Some(digest.to_ascii_lowercase());
        }
    }
    None
}

async fn fetch_expected_sha256(
    client: &reqwest::Client,
    checksum_url: Option<&str>,
    asset_name: &str,
) -> Result<String, String> {
    let url = checksum_url.ok_or_else(|| {
        "Release is missing SHA256SUMS.txt — refusing to install an unverified update.".to_string()
    })?;
    if !is_allowed_update_url(url) {
        return Err("Refused checksum manifest from untrusted host".to_string());
    }
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed downloading SHA256SUMS.txt: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Could not verify release checksum (SHA256SUMS.txt returned HTTP {})",
            resp.status().as_u16()
        ));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading SHA256SUMS.txt: {e}"))?;
    parse_expected_sha256(&text, asset_name).ok_or_else(|| {
        format!("SHA256SUMS.txt does not contain an entry for {asset_name} — update aborted.")
    })
}

#[tauri::command]
pub async fn download_app_update(
    app: AppHandle,
    state: tauri::State<'_, TransferCancelState>,
    asset_url: String,
    asset_name: String,
    expected_size: u64,
    checksum_url: Option<String>,
) -> Result<UpdateDownloadResult, String> {
    if !is_allowed_update_url(&asset_url) {
        return Err("Refused update download from untrusted host".to_string());
    }
    if expected_size > MAX_UPDATE_BYTES {
        return Err("Update binary exceeds maximum safety size limit".to_string());
    }
    if state
        .update_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An update download is already in progress".to_string());
    }

    let dir = updates_dir(&app)?;
    let safe_name = sanitize_filename(&asset_name, "galleria-update.bin");
    let final_path = dir.join(&safe_name);
    let part_path = dir.join(format!("{safe_name}.part"));

    let res: Result<UpdateDownloadResult, String> = async {
        let client = build_http_client()?;
        let expected_sha = fetch_expected_sha256(&client, checksum_url.as_deref(), &asset_name).await?;

        // Reuse already-downloaded intact installer only if exact size AND official SHA-256 match
        if expected_size > 0 {
            if let Ok(meta) = std::fs::metadata(&final_path) {
                if meta.len() == expected_size {
                    let bytes = std::fs::read(&final_path)
                        .map_err(|e| format!("Failed reading cached update: {e}"))?;
                    let hash = hex::encode(Sha256::digest(&bytes));
                    if hash == expected_sha {
                        let _ = app.emit(
                            "app-update-progress",
                            UpdateProgressEvent {
                                downloaded_bytes: expected_size,
                                total_bytes: expected_size,
                                percent: 100,
                            },
                        );
                        return Ok(UpdateDownloadResult {
                            file_path: final_path.to_string_lossy().to_string(),
                            sha256: hash,
                            size_bytes: expected_size,
                            checksum_verified: true,
                        });
                    } else {
                        let _ = std::fs::remove_file(&final_path);
                    }
                }
            }
        }

        let resp = client
            .get(&asset_url)
            .send()
            .await
            .map_err(|e| format!("Failed downloading update: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Update server returned HTTP {}",
                resp.status().as_u16()
            ));
        }

        let total_bytes = resp.content_length().unwrap_or(expected_size);
        if total_bytes > MAX_UPDATE_BYTES {
            return Err("Update download exceeded safety size limit".to_string());
        }

        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Failed creating update file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| format!("Update stream interrupted: {e}"))?;
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > MAX_UPDATE_BYTES {
                return Err("Update binary exceeded safety size limit".to_string());
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Disk write failed while saving update: {e}"))?;

            if last_emit.elapsed() >= Duration::from_millis(80) || downloaded >= total_bytes {
                last_emit = Instant::now();
                let pct = if total_bytes > 0 {
                    ((downloaded.saturating_mul(100)) / total_bytes).min(99) as u8
                } else {
                    0
                };
                let _ = app.emit(
                    "app-update-progress",
                    UpdateProgressEvent {
                        downloaded_bytes: downloaded,
                        total_bytes,
                        percent: pct,
                    },
                );
            }
        }

        file.flush()
            .await
            .map_err(|e| format!("Failed flushing update file: {e}"))?;
        drop(file);

        if expected_size > 0 && downloaded != expected_size {
            return Err(format!(
                "Downloaded update size mismatch ({downloaded} != {expected_size} bytes)"
            ));
        }

        let hash = hex::encode(hasher.finalize());
        if hash != expected_sha {
            return Err(format!(
                "SHA-256 verification failed for {asset_name} — the downloaded installer does not match the official release checksum."
            ));
        }
        let checksum_verified = true;

        tokio::fs::rename(&part_path, &final_path)
            .await
            .map_err(|e| format!("Could not finalize downloaded update: {e}"))?;

        let _ = app.emit(
            "app-update-progress",
            UpdateProgressEvent {
                downloaded_bytes: downloaded,
                total_bytes: downloaded,
                percent: 100,
            },
        );

        Ok(UpdateDownloadResult {
            file_path: final_path.to_string_lossy().to_string(),
            sha256: hash,
            size_bytes: downloaded,
            checksum_verified,
        })
    }
    .await;

    state.update_in_flight.store(false, Ordering::SeqCst);
    if res.is_err() {
        let _ = std::fs::remove_file(&part_path);
    }
    res
}

fn dir_size_bytes(path: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                total = total.saturating_add(dir_size_bytes(&entry.path()));
            }
        }
    }
    total
}

#[tauri::command]
pub async fn get_storage_usage(app: AppHandle) -> Result<StorageUsageDto, String> {
    let thumb_dir = app
        .path()
        .app_cache_dir()
        .map(|d| d.join("thumbnails"))
        .unwrap_or_default();
    let model_dir = models_dir(&app).unwrap_or_default();
    let update_dir = updates_dir(&app).unwrap_or_default();

    let thumb_cache_bytes = dir_size_bytes(&thumb_dir);
    let model_bytes = dir_size_bytes(&model_dir);
    let update_cache_bytes = dir_size_bytes(&update_dir);
    Ok(StorageUsageDto {
        thumb_cache_bytes,
        model_bytes,
        update_cache_bytes,
        total_bytes: thumb_cache_bytes
            .saturating_add(model_bytes)
            .saturating_add(update_cache_bytes),
    })
}

#[tauri::command]
pub async fn prune_app_caches(app: AppHandle) -> Result<StorageUsageDto, String> {
    if let Ok(cache_dir) = app.path().app_cache_dir() {
        let thumb_dir = cache_dir.join("thumbnails");
        if thumb_dir.exists() {
            let _ = std::fs::remove_dir_all(&thumb_dir);
            let _ = std::fs::create_dir_all(&thumb_dir);
        }
    }
    if let Ok(update_dir) = updates_dir(&app) {
        if update_dir.exists() {
            let _ = std::fs::remove_dir_all(&update_dir);
            let _ = std::fs::create_dir_all(&update_dir);
        }
    }
    get_storage_usage(app).await
}

#[tauri::command]
pub async fn install_app_update(app: AppHandle, downloaded_path: String) -> Result<String, String> {
    let dir = updates_dir(&app)?
        .canonicalize()
        .map_err(|e| format!("Failed resolving updates dir: {e}"))?;
    let target = PathBuf::from(&downloaded_path)
        .canonicalize()
        .map_err(|e| format!("Downloaded update file not found: {e}"))?;

    if !target.starts_with(&dir) {
        return Err("Refused to execute update outside confined updates directory".to_string());
    }

    let lower_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        if lower_name.ends_with(".appimage") {
            let mut perms = std::fs::metadata(&target)
                .map_err(|e| format!("Failed reading AppImage metadata: {e}"))?
                .permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&target, perms)
                .map_err(|e| format!("Failed marking AppImage executable: {e}"))?;

            // If running from a writable AppImage, back up the existing binary, install the new one,
            // launch with sanitized AppImage environment variables, and roll back if spawn fails.
            if let Ok(current_appimage) = std::env::var("APPIMAGE") {
                let current_path = PathBuf::from(&current_appimage);
                let backup_path = PathBuf::from(format!("{current_appimage}.bak"));
                let staged_path = PathBuf::from(format!("{current_appimage}.new"));
                if current_path.exists() && std::fs::copy(&target, &staged_path).is_ok() {
                    let _ = std::fs::set_permissions(
                        &staged_path,
                        std::fs::Permissions::from_mode(0o755),
                    );
                    let _ = std::fs::remove_file(&backup_path);
                    if std::fs::rename(&current_path, &backup_path).is_ok() {
                        if std::fs::rename(&staged_path, &current_path).is_ok() {
                            match std::process::Command::new(&current_path)
                                .env_remove("APPIMAGE")
                                .env_remove("APPDIR")
                                .env_remove("ARGV0")
                                .env_remove("OWD")
                                .env_remove("LD_LIBRARY_PATH")
                                .spawn()
                            {
                                Ok(_) => {
                                    app.exit(0);
                                    return Ok("Replaced AppImage and restarting".to_string());
                                }
                                Err(spawn_err) => {
                                    // Roll back to the previous working AppImage
                                    let _ = std::fs::remove_file(&current_path);
                                    let _ = std::fs::rename(&backup_path, &current_path);
                                    return Err(format!(
                                        "Failed launching updated AppImage (rolled back previous version): {spawn_err}"
                                    ));
                                }
                            }
                        } else {
                            // Restore original AppImage on rename failure
                            let _ = std::fs::rename(&backup_path, &current_path);
                            let _ = std::fs::remove_file(&staged_path);
                        }
                    } else {
                        let _ = std::fs::remove_file(&staged_path);
                    }
                }
            }

            // Fallback: launch the new AppImage directly from updates cache with clean env
            std::process::Command::new(&target)
                .env_remove("APPIMAGE")
                .env_remove("APPDIR")
                .env_remove("ARGV0")
                .env_remove("OWD")
                .env_remove("LD_LIBRARY_PATH")
                .spawn()
                .map_err(|e| format!("Failed launching updated AppImage: {e}"))?;
            app.exit(0);
            return Ok("Launched updated AppImage".to_string());
        }

        // .deb / .rpm -> hand off cleanly to system package installer via xdg-open
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Could not open package installer: {e}"))?;
        return Ok("Opened package in system installer".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        if lower_name.ends_with(".exe") {
            std::process::Command::new(&target)
                .spawn()
                .map_err(|e| format!("Failed starting Windows installer: {e}"))?;
            app.exit(0);
            return Ok("Started Windows installer".to_string());
        }
        if lower_name.ends_with(".msi") {
            std::process::Command::new("msiexec")
                .args(["/i"])
                .arg(&target)
                .spawn()
                .map_err(|e| format!("Failed starting MSI installer: {e}"))?;
            app.exit(0);
            return Ok("Started MSI installer".to_string());
        }
        return Err("Unsupported Windows update artifact".to_string());
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Failed opening DMG installer: {e}"))?;
        return Ok("Opened macOS disk image".to_string());
    }

    #[allow(unreachable_code)]
    Err("Automatic installation is not supported on this platform".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("v0.28.0", "0.27.8"));
        assert!(is_newer_version("1.0.0", "0.99.9"));
        assert!(!is_newer_version("0.27.8", "0.27.8"));
        assert!(!is_newer_version("0.27.7", "0.27.8"));
        assert!(is_newer_version("0.28.0", "0.28.0-rc1"));
        assert!(!is_newer_version("0.28.0-rc1", "0.28.0"));
    }

    #[test]
    fn download_url_allowlist_blocks_untrusted_hosts() {
        assert!(is_allowed_download_url("https://huggingface.co/Xenova/modnet/resolve/main/onnx/model_quantized.onnx"));
        assert!(is_allowed_update_url("https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/app.AppImage"));
        assert!(!is_allowed_update_url("https://github.com/other-user/evil-repo/releases/download/v1.0/app.AppImage"));
        assert!(!is_allowed_download_url("http://huggingface.co/insecure"));
        assert!(!is_allowed_download_url("https://127.0.0.1/evil.onnx"));
        assert!(!is_allowed_update_url("https://evil.example/update.exe"));
    }
}
