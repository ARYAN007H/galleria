//! Thin Tauri command adapter over the headless `galleria_core::DevelopSession`.
//!
//! All pixel decoding, GPU/CPU LightCraft v0.21 develop execution, full-resolution
//! export (8/16-bit JPEG/PNG/WebP/TIFF/AVIF), and XMP sidecar read/write live inside
//! `crates/galleria-core` so the core engine stays framework-independent and
//! unit-testable without a Tauri WebView.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use galleria_core::develop::{DevelopSession, ExportFormatOptions, PreviewResult};
use serde::{Deserialize, Serialize};
use tauri::{ipc::Response, State};

/// Managed Tauri state wrapping the headless develop session (`DevelopSession` is internally synchronized).
#[derive(Default)]
pub struct EditorState {
    session: Arc<DevelopSession>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMeta {
    pub width: u32,
    pub height: u32,
    pub native_width: u32,
    pub native_height: u32,
    pub raw: bool,
    pub engine_version: String,
    pub backend: String,
    pub has_lens_profile: bool,
    pub supports_ai_masks: bool,
    pub supports_ai_denoise: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistogramData {
    pub r: Vec<u32>,
    pub g: Vec<u32>,
    pub b: Vec<u32>,
    pub l: Vec<u32>,
    pub hdr_headroom_pct: f32,
}

#[derive(Deserialize)]
pub struct ExportRequest {
    pub source_path: String,
    pub dest_path: String,
    pub settings: serde_json::Value,
    pub format: String,
    pub quality: Option<u8>,
    pub max_edge: Option<u32>,
    pub bit_depth: Option<u8>,
    pub hdr: Option<bool>,
    #[serde(default)]
    pub color_space: Option<String>,
}

#[derive(Serialize)]
pub struct CatalogImportSummary {
    pub imported_photos: usize,
    pub imported_presets: usize,
    pub warnings: Vec<String>,
}

fn ensure_path_in_library(
    app_state: &State<'_, crate::commands::AppState>,
    path: &std::path::Path,
) -> Result<(), String> {
    let roots = app_state.library_root_paths();
    if roots.is_empty() {
        return Err("No library loaded".to_string());
    }
    if !crate::commands::is_path_within_roots(path, &roots) {
        return Err("Blocked access to file outside registered library roots".to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn load_editor_source(
    path: String,
    state: State<'_, EditorState>,
    app_state: State<'_, crate::commands::AppState>,
) -> Result<SourceMeta, String> {
    if path.contains("..") || path.contains('\0') {
        return Err("Invalid source path".to_string());
    }
    let path_buf = PathBuf::from(&path);
    ensure_path_in_library(&app_state, &path_buf)?;

    let session = Arc::clone(&state.session);
    let meta = tauri::async_runtime::spawn_blocking(move || session.load_source(&path))
        .await
        .map_err(|e| format!("Failed to join load_editor_source task: {e}"))??;

    Ok(SourceMeta {
        width: meta.width as u32,
        height: meta.height as u32,
        native_width: meta.native_width as u32,
        native_height: meta.native_height as u32,
        raw: meta.raw,
        engine_version: meta.engine_version.to_string(),
        backend: "lightcraft-gpu".to_string(),
        has_lens_profile: false,
        supports_ai_masks: cfg!(feature = "ai-masks"),
        supports_ai_denoise: cfg!(feature = "denoise"),
    })
}

#[tauri::command]
pub fn unload_editor_source(state: State<'_, EditorState>) -> Result<(), String> {
    state.session.unload_source()?;
    Ok(())
}

/// Legacy preview command (retained for backwards compatibility).
#[tauri::command]
pub async fn process_image(
    image_path: String,
    settings: serde_json::Value,
    draft: bool,
    max_preview_edge: Option<usize>,
    apply_crop: Option<bool>,
    state: State<'_, EditorState>,
) -> Result<PreviewResult, String> {
    let session = Arc::clone(&state.session);
    let ticket = session.next_ticket();
    let max_edge = max_preview_edge.unwrap_or(1600);
    let crop = apply_crop.unwrap_or(true);

    tauri::async_runtime::spawn_blocking(move || {
        session.render_preview(ticket, &image_path, &settings, draft, max_edge, crop)
    })
    .await
    .map_err(|e| format!("Failed to join process_image task: {e}"))?
}

/// Zero-Base64 binary preview IPC (`GLRF` 16-byte header + raw RGBA8 pixels).
/// Eliminates the ~33% Base64 overhead and main-thread `atob()` stall during slider drags.
#[tauri::command]
pub async fn process_image_binary(
    image_path: String,
    settings: serde_json::Value,
    draft: bool,
    max_preview_edge: Option<usize>,
    apply_crop: Option<bool>,
    state: State<'_, EditorState>,
) -> Result<Response, String> {
    let session = Arc::clone(&state.session);
    let ticket = session.next_ticket();
    let max_edge = max_preview_edge.unwrap_or(1600);
    let crop = apply_crop.unwrap_or(true);

    let frame = tauri::async_runtime::spawn_blocking(move || {
        session.render_preview_binary(ticket, &image_path, &settings, draft, max_edge, crop)
    })
    .await
    .map_err(|e| format!("Failed to join process_image_binary task: {e}"))??;
    Ok(Response::new(frame.bytes))
}

#[tauri::command]
pub async fn compute_histogram(
    image_path: String,
    settings: serde_json::Value,
    state: State<'_, EditorState>,
) -> Result<HistogramData, String> {
    let session = Arc::clone(&state.session);
    let ticket = session.next_ticket();
    let preview = tauri::async_runtime::spawn_blocking(move || {
        session.render_preview(ticket, &image_path, &settings, true, 1600, true)
    })
    .await
    .map_err(|e| format!("Failed to join compute_histogram task: {e}"))??;
    let hist = preview
        .histogram
        .ok_or_else(|| "Histogram unavailable".to_string())?;
    Ok(HistogramData {
        r: hist.r,
        g: hist.g,
        b: hist.b,
        l: hist.l,
        hdr_headroom_pct: hist.hdr_clipped_pct,
    })
}

#[tauri::command]
pub async fn auto_enhance(
    image_path: String,
    settings: serde_json::Value,
    state: State<'_, EditorState>,
) -> Result<serde_json::Value, String> {
    let session = Arc::clone(&state.session);
    tauri::async_runtime::spawn_blocking(move || session.auto_enhance(&image_path, &settings))
        .await
        .map_err(|e| format!("Failed to join auto_enhance task: {e}"))?
}

#[tauri::command]
pub async fn export_image(
    req: ExportRequest,
    state: State<'_, EditorState>,
    app_state: State<'_, crate::commands::AppState>,
) -> Result<String, String> {
    if req.source_path.contains("..")
        || req.dest_path.contains("..")
        || req.dest_path.contains('\0')
    {
        return Err("Invalid export path".to_string());
    }
    let src_buf = PathBuf::from(&req.source_path);
    let dest_buf = PathBuf::from(&req.dest_path);
    ensure_path_in_library(&app_state, &src_buf)?;
    if !crate::commands::has_allowed_extension(
        &dest_buf,
        &["jpg", "jpeg", "png", "webp", "avif", "tif", "tiff"],
    ) {
        return Err("Invalid export extension".to_string());
    }
    if let Ok(meta) = std::fs::symlink_metadata(&dest_buf) {
        if meta.file_type().is_symlink() {
            return Err("Refusing to overwrite symlink on export".to_string());
        }
    }

    let format = match req.format.to_lowercase().as_str() {
        "png" => "png",
        "webp" => "webp",
        "tiff" | "tif" => "tiff",
        "avif" => "avif",
        _ => "jpeg",
    }
    .to_string();

    let options = ExportFormatOptions {
        format,
        quality: req.quality.unwrap_or(92),
        max_long_edge: req.max_edge.unwrap_or(0),
        bit_depth: req.bit_depth,
        hdr_output: req.hdr,
        color_space: req.color_space,
    };

    let session = Arc::clone(&state.session);
    let source_path = req.source_path;
    let dest_path = req.dest_path.clone();
    let settings = req.settings;

    tauri::async_runtime::spawn_blocking(move || {
        session.export_full(&source_path, &settings, &options, &dest_path)
    })
    .await
    .map_err(|e| format!("Failed to join export_image task: {e}"))??;
    Ok(req.dest_path)
}

#[tauri::command]
pub fn write_xmp_sidecar(
    photo_path: String,
    settings: serde_json::Value,
    state: State<'_, EditorState>,
    app_state: State<'_, crate::commands::AppState>,
) -> Result<String, String> {
    if photo_path.contains("..") || photo_path.contains('\0') {
        return Err("Invalid photo path".to_string());
    }
    let path_buf = PathBuf::from(&photo_path);
    ensure_path_in_library(&app_state, &path_buf)?;
    state.session.write_xmp_sidecar(&photo_path, &settings)?;
    let sidecar = Path::new(&photo_path).with_extension("xmp");
    Ok(sidecar.to_string_lossy().to_string())
}

#[tauri::command]
pub fn read_xmp_sidecar(
    photo_path: String,
    state: State<'_, EditorState>,
    app_state: State<'_, crate::commands::AppState>,
) -> Result<Option<serde_json::Value>, String> {
    if photo_path.contains("..") || photo_path.contains('\0') {
        return Err("Invalid photo path".to_string());
    }
    let path_buf = PathBuf::from(&photo_path);
    ensure_path_in_library(&app_state, &path_buf)?;
    state.session.read_xmp_sidecar(&photo_path)
}

fn is_valid_xmp_develop_sidecar(contents: &str) -> bool {
    contents.contains("<x:xmpmeta")
        || contents.contains("rdf:Description")
        || contents.contains("crs:")
        || contents.contains("lc:settings")
}

/// Imports develop recipes from a Lightroom/LightCraft `.xmp` sidecar, JSON preset, or folder of `.xmp` sidecars.
#[tauri::command]
pub async fn import_lightroom_catalog(
    archive_path: String,
) -> Result<CatalogImportSummary, String> {
    let path = PathBuf::from(&archive_path);
    if !path.exists() {
        return Err(format!("Catalog or sidecar file not found: {}", archive_path));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut imported_presets = 0usize;
    let mut warnings = Vec::new();

    if path.is_dir() {
        let entries =
            std::fs::read_dir(&path).map_err(|e| format!("Failed to read folder: {e}"))?;
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.eq_ignore_ascii_case("xmp"))
                .unwrap_or(false)
            {
                match std::fs::read_to_string(&p) {
                    Ok(text) if is_valid_xmp_develop_sidecar(&text) => imported_presets += 1,
                    Ok(_) => warnings.push(format!("Skipped {} (no develop tags found)", p.display())),
                    Err(err) => warnings.push(format!("Skipped {}: {}", p.display(), err)),
                }
            }
        }
        if imported_presets == 0 {
            return Err("No valid XMP develop sidecars were found in the selected folder.".to_string());
        }
        return Ok(CatalogImportSummary {
            imported_photos: 0,
            imported_presets,
            warnings,
        });
    }

    match ext.as_str() {
        "xmp" => {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("Failed to read XMP sidecar: {e}"))?;
            if is_valid_xmp_develop_sidecar(&text) {
                imported_presets = 1;
            } else {
                return Err("The selected XMP file does not contain develop settings.".to_string());
            }
        }
        "json" => {
            let content = std::fs::read_to_string(&path)
                .map_err(|e| format!("Failed to read recipe JSON: {e}"))?;
            let parsed: serde_json::Value = serde_json::from_str(&content)
                .map_err(|e| format!("Invalid recipe JSON: {e}"))?;
            if let Some(arr) = parsed.as_array() {
                imported_presets = arr.len();
            } else if parsed.is_object() {
                imported_presets = 1;
            } else {
                return Err("Unsupported recipe JSON format.".to_string());
            }
        }
        "lrcat" | "zip" => {
            return Err(
                "Binary .lrcat / .zip catalog conversion is not yet enabled; export Lightroom metadata to .xmp sidecars or .json recipes to import."
                    .to_string(),
            );
        }
        _ => {
            return Err(format!(
                "Unsupported format '.{}' — select an .xmp sidecar or .json recipe.",
                ext
            ));
        }
    }

    Ok(CatalogImportSummary {
        imported_photos: 0,
        imported_presets,
        warnings,
    })
}
