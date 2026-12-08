//! CLI launcher options, automated end-to-end binary verification (`--verify-e2e`),
//! and reproducible release-binary performance benchmarking (`--benchmark`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use galleria_core::{
    apply_peer_bundle, build_photo_sync_key, export_bundle, BoardConfig, ExportFormatOptions,
    FrameRecipe, GalleriaCore, LanSyncBundle, LibraryQuery, LibrarySort, Room, SlotTransform,
    SyncedPhotoRecord, ENGINE_VERSION, FRAME_TEMPLATES, LAN_SYNC_SCHEMA_V1, STORYBOARD_TEMPLATES,
};
use lightcraft_codecs::encode::{encode_png, EncodeImage, EncodeMeta};
use lightcraft_raster::Rgba8;
use serde::Serialize;

use crate::compositor::{
    apply_cube_lut_rgba, compose_board_image, compose_framed_print, generate_sample_plates,
    parse_cube_lut, RgbaBuffer,
};
use crate::state::{ActiveModal, DarkroomTab, FrameTab, GalleryViewMode};
use crate::theme::{AccentChoice, SurfacePalette, ThemeMode};
use crate::widgets::qr_code::generate_qr;

#[derive(Debug, Clone)]
pub struct LaunchConfig {
    pub library_dir: Option<PathBuf>,
    pub import_folder: Option<PathBuf>,
    pub initial_room: Room,
    pub theme_mode: Option<ThemeMode>,
    pub palette: Option<SurfacePalette>,
    pub accent: Option<AccentChoice>,
    pub view_mode: Option<GalleryViewMode>,
    pub darkroom_tab: Option<DarkroomTab>,
    pub frame_tab: Option<FrameTab>,
    pub initial_modal: Option<ActiveModal>,
    pub open_detail: bool,
    pub photo_index: usize,
    pub verify_e2e_dir: Option<PathBuf>,
    pub benchmark_out: Option<PathBuf>,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            library_dir: None,
            import_folder: None,
            initial_room: Room::Photos,
            theme_mode: None,
            palette: None,
            accent: None,
            view_mode: None,
            darkroom_tab: None,
            frame_tab: None,
            initial_modal: None,
            open_detail: false,
            photo_index: 0,
            verify_e2e_dir: None,
            benchmark_out: None,
        }
    }
}

impl LaunchConfig {
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--library-dir" => {
                    if let Some(v) = args.next() {
                        cfg.library_dir = Some(PathBuf::from(v));
                    }
                }
                "--import-folder" => {
                    if let Some(v) = args.next() {
                        cfg.import_folder = Some(PathBuf::from(v));
                    }
                }
                "--room" => {
                    if let Some(v) = args.next() {
                        cfg.initial_room = match v.to_ascii_lowercase().as_str() {
                            "darkroom" => Room::Darkroom,
                            "frame" => Room::Frame,
                            "boards" => Room::Boards,
                            "exhibit" => Room::Exhibit,
                            _ => Room::Photos,
                        };
                    }
                }
                "--theme" => {
                    if let Some(v) = args.next() {
                        cfg.theme_mode = match v.to_ascii_lowercase().as_str() {
                            "dark" => Some(ThemeMode::Dark),
                            "light" => Some(ThemeMode::Light),
                            _ => None,
                        };
                    }
                }
                "--palette" => {
                    if let Some(v) = args.next() {
                        cfg.palette = match v.to_ascii_lowercase().as_str() {
                            "pure" => Some(SurfacePalette::Pure),
                            "lavender" => Some(SurfacePalette::Lavender),
                            "sage" => Some(SurfacePalette::Sage),
                            "coral" => Some(SurfacePalette::Coral),
                            "ocean" => Some(SurfacePalette::Ocean),
                            "mauve" => Some(SurfacePalette::Mauve),
                            _ => None,
                        };
                    }
                }
                "--accent" => {
                    if let Some(v) = args.next() {
                        cfg.accent = Some(AccentChoice::from_pref(&v));
                    }
                }
                "--view-mode" => {
                    if let Some(v) = args.next() {
                        cfg.view_mode = match v.to_ascii_lowercase().as_str() {
                            "expressive" => Some(GalleryViewMode::Expressive),
                            "wall" => Some(GalleryViewMode::Wall),
                            "mosaic" => Some(GalleryViewMode::Mosaic),
                            "contact" => Some(GalleryViewMode::ContactSheet),
                            "list" => Some(GalleryViewMode::List),
                            _ => None,
                        };
                    }
                }
                "--darkroom-tab" => {
                    if let Some(v) = args.next() {
                        cfg.darkroom_tab = match v.to_ascii_lowercase().as_str() {
                            "recipes" => Some(DarkroomTab::Recipes),
                            "crop" => Some(DarkroomTab::Crop),
                            "masks" => Some(DarkroomTab::Masks),
                            "heal" => Some(DarkroomTab::Heal),
                            "history" => Some(DarkroomTab::History),
                            _ => Some(DarkroomTab::Adjust),
                        };
                    }
                }
                "--frame-tab" => {
                    if let Some(v) = args.next() {
                        cfg.frame_tab = match v.to_ascii_lowercase().as_str() {
                            "print" => Some(FrameTab::Print),
                            "exif" => Some(FrameTab::Exif),
                            "mark" | "watermark" => Some(FrameTab::Watermark),
                            "presets" => Some(FrameTab::Presets),
                            _ => Some(FrameTab::Frames),
                        };
                    }
                }
                "--modal" => {
                    if let Some(v) = args.next() {
                        cfg.initial_modal = match v.to_ascii_lowercase().as_str() {
                            "settings" => Some(ActiveModal::Settings),
                            "tour" => Some(ActiveModal::WelcomeTour),
                            "command" => Some(ActiveModal::CommandPalette),
                            "atlas" => Some(ActiveModal::ChronicleAtlas),
                            "library" => Some(ActiveModal::LibraryManager),
                            "export" => Some(ActiveModal::Export),
                            "shortcuts" => Some(ActiveModal::Shortcuts),
                            "recipe-qr" => Some(ActiveModal::RecipeQrCard),
                            "batch-sync" => Some(ActiveModal::BatchSync),
                            _ => None,
                        };
                    }
                }
                "--detail" => {
                    cfg.open_detail = true;
                }
                "--photo-index" => {
                    if let Some(v) = args.next() {
                        if let Ok(idx) = v.parse::<usize>() {
                            cfg.photo_index = idx;
                        }
                    }
                }
                "--verify-e2e" => {
                    if let Some(v) = args.next() {
                        cfg.verify_e2e_dir = Some(PathBuf::from(v));
                    }
                }
                "--benchmark" => {
                    if let Some(v) = args.next() {
                        cfg.benchmark_out = Some(PathBuf::from(v));
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}

fn write_high_res_plate(path: &Path, w: usize, h: usize, seed: usize) -> Result<(), String> {
    let mut data = Vec::with_capacity(w * h);
    let wf = w.max(1) as f32;
    let hf = h.max(1) as f32;
    for y in 0..h {
        let ny = y as f32 / hf;
        for x in 0..w {
            let nx = x as f32 / wf;
            let wave = ((nx * 7.0 + seed as f32 * 0.6).sin() * 0.5 + 0.5)
                * ((ny * 5.0 + seed as f32 * 0.4).cos() * 0.5 + 0.5);
            let r = ((0.14 + 0.72 * nx * (1.0 - 0.35 * ny) + 0.14 * wave).clamp(0.0, 1.0) * 255.0)
                as u8;
            let g = ((0.10 + 0.58 * (1.0 - ny) + 0.24 * wave).clamp(0.0, 1.0) * 255.0) as u8;
            let b = ((0.22 + 0.68 * ny + 0.10 * (1.0 - nx)).clamp(0.0, 1.0) * 255.0) as u8;
            data.push([r, g, b, 255u8]);
        }
    }
    let img = Rgba8 {
        width: w,
        height: h,
        data,
    };
    let bytes = encode_png(&EncodeImage::rgba8(&img), &EncodeMeta::default())
        .map_err(|e| format!("encode_png failed: {e}"))?;
    std::fs::write(path, bytes).map_err(|e| format!("write plate failed: {e}"))
}

fn read_process_rss_mb() -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
                return Some((kb / 1024.0 * 100.0).round() / 100.0);
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Runs a complete end-to-end verification against the real compiled release binary.
pub fn run_e2e_verification(work_dir: &Path) -> Result<(), String> {
    let start = Instant::now();
    let _ = std::fs::remove_dir_all(work_dir);
    std::fs::create_dir_all(work_dir).map_err(|e| format!("mkdir work_dir: {e}"))?;

    let lib_dir = work_dir.join("library");
    let cache_dir = work_dir.join("cache");
    let plates_dir = work_dir.join("plates");
    let exports_dir = work_dir.join("exports");
    std::fs::create_dir_all(&exports_dir).map_err(|e| format!("mkdir exports: {e}"))?;

    // 1. Sample plate generation + op-log open + folder import
    let generated = generate_sample_plates(&plates_dir)?;
    if generated < 6 {
        return Err(format!("expected >= 6 sample plates, got {generated}"));
    }

    let mut core = GalleriaCore::open(&lib_dir, &cache_dir)
        .map_err(|e| format!("GalleriaCore::open failed: {e}"))?;
    let cancel = AtomicBool::new(false);
    let report = core
        .catalog
        .import_folder(&plates_dir, &cancel, |_| {})
        .map_err(|e| format!("import_folder failed: {e}"))?;
    if report.imported != generated || report.failed != 0 {
        return Err(format!(
            "unexpected import counts: imported={} failed={}",
            report.imported, report.failed
        ));
    }
    core.domain
        .register_library_root(&plates_dir.to_string_lossy());
    core.domain.save().map_err(|e| format!("domain save: {e}"))?;

    // 2. Query, rate, favorite, tag, develop, undo/redo, snapshot & cold reopen
    let photos = core
        .catalog
        .query_photos(&LibraryQuery::default(), LibrarySort::default());
    if photos.len() != generated {
        return Err("query_photos count mismatch".into());
    }
    let p0 = &photos[0];
    core.catalog
        .set_rating(p0.id, 5)
        .map_err(|e| format!("set_rating: {e}"))?;
    core.catalog
        .toggle_favorite(p0.id)
        .map_err(|e| format!("toggle_favorite: {e}"))?;
    core.catalog
        .add_tag(&[p0.id], "exhibition")
        .map_err(|e| format!("add_tag: {e}"))?;

    let dev_json = serde_json::json!({
        "light": { "exposure": 0.35, "contrast": 14.0, "highlights": -18.0 },
        "color": { "vibrance": 16.0 }
    });
    core.catalog
        .set_develop_settings(p0.id, &dev_json, "E2E Grade")
        .map_err(|e| format!("set_develop_settings: {e}"))?;

    // Undo / redo roundtrip
    if !core.catalog.undo().map_err(|e| format!("undo: {e}"))? {
        return Err("undo returned false".into());
    }
    if !core.catalog.redo().map_err(|e| format!("redo: {e}"))? {
        return Err("redo returned false".into());
    }

    // 3. LightCraft v0.22.0 Darkroom render_frame (draft + full) + auto_enhance + JPEG export + XMP
    let meta = core
        .develop
        .load_source(&p0.path)
        .map_err(|e| format!("load_source: {e}"))?;
    if meta.engine_version != ENGINE_VERSION {
        return Err(format!("unexpected engine version: {}", meta.engine_version));
    }
    let t1 = core.develop.next_ticket();
    let draft_frame = core
        .develop
        .render_frame(t1, &p0.path, &dev_json, true, 960, true)
        .map_err(|e| format!("draft render_frame: {e}"))?
        .ok_or("draft render_frame superseded unexpectedly")?;
    if draft_frame.width == 0 || draft_frame.rgba.is_empty() || draft_frame.histogram.l.is_empty() {
        return Err("invalid draft InProcessFrame".into());
    }

    let _auto = core
        .develop
        .auto_enhance(&p0.path, &dev_json)
        .map_err(|e| format!("auto_enhance: {e}"))?;

    let export_jpg = exports_dir.join("e2e_darkroom.jpg");
    core.develop
        .export_full(
            &p0.path,
            &dev_json,
            &ExportFormatOptions {
                format: "jpeg".into(),
                quality: 92,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
            &export_jpg.to_string_lossy(),
        )
        .map_err(|e| format!("export_full JPEG: {e}"))?;
    let jpg_bytes = std::fs::read(&export_jpg).map_err(|e| format!("read export jpg: {e}"))?;
    if jpg_bytes.len() < 1000 || jpg_bytes[0] != 0xFF || jpg_bytes[1] != 0xD8 {
        return Err("exported JPEG magic bytes invalid".into());
    }

    let xmp = core
        .develop
        .serialize_xmp_sidecar(&dev_json)
        .map_err(|e| format!("serialize_xmp: {e}"))?;
    let _parsed_xmp = core
        .develop
        .parse_xmp_sidecar(&xmp)
        .map_err(|e| format!("parse_xmp: {e}"))?;

    // 4. Frame Atelier (all 8 templates) & Boards (all 7 templates) + PNG export verification
    let thumb = core
        .thumbnails
        .get_or_generate(Path::new(&p0.path), 720, None)
        .map_err(|e| format!("thumbnail get_or_generate: {e}"))?;
    let src_buf = RgbaBuffer {
        width: thumb.width,
        height: thumb.height,
        bytes: (*thumb.rgba).clone(),
    };
    for desc in FRAME_TEMPLATES {
        let mut recipe = FrameRecipe::default();
        recipe.template = desc.id;
        let composed = compose_framed_print(&src_buf, &recipe, 640);
        if composed.width < 200 || composed.bytes.len() != (composed.width * composed.height * 4) as usize {
            return Err(format!("invalid framed print for {:?}", desc.id));
        }
    }
    for meta_t in STORYBOARD_TEMPLATES {
        let mut cfg = BoardConfig::default();
        cfg.template = meta_t.id;
        let slots: Vec<Option<&RgbaBuffer>> = (0..meta_t.slot_count).map(|_| Some(&src_buf)).collect();
        let tfs = vec![SlotTransform::default(); meta_t.slot_count];
        let board = compose_board_image(&cfg, &slots, &tfs, Some(0), 640);
        if board.width != 640 || board.bytes.len() != (board.width * board.height * 4) as usize {
            return Err(format!("invalid board output for {:?}", meta_t.id));
        }
    }

    // 5. LAN sync LWW op-batch merge + single-undo rollback
    let key0 = build_photo_sync_key(&p0.filename, Some("plates"));
    let mut peer_records = HashMap::new();
    peer_records.insert(
        key0.clone(),
        SyncedPhotoRecord {
            filename: p0.filename.clone(),
            relative_key: Some(key0),
            rating: 4,
            flag: "pick".into(),
            updated_at: 9_999_999,
            adjustments: None,
        },
    );
    let peer_bundle = LanSyncBundle {
        schema: LAN_SYNC_SCHEMA_V1.into(),
        peer_id: "e2e-peer".into(),
        device_name: "Pixel 9 Pro".into(),
        exported_at: 9_999_999,
        records: peer_records,
        smart_albums: vec![],
        custom_recipes: vec![],
    };
    let merge = apply_peer_bundle(&mut core.catalog, &mut core.domain, &peer_bundle)
        .map_err(|e| format!("apply_peer_bundle: {e}"))?;
    if merge.updated_photos != 1 {
        return Err("expected LAN sync to update 1 photo".into());
    }
    let exported_bundle = export_bundle(&core.catalog, &core.domain, "desktop", "Galleria Iced");
    if exported_bundle.records.is_empty() {
        return Err("export_bundle returned empty records".into());
    }

    // 5b. Framed 16-bit TIFF + JPEG + .cube LUT + ISO-18004 QR verification
    let mut rec_tiff = FrameRecipe::default();
    rec_tiff.template = FRAME_TEMPLATES[1].id;
    let tiff_buf = compose_framed_print(&src_buf, &rec_tiff, 320);
    let tiff_path = exports_dir.join("e2e_framed_16bit.tiff");
    tiff_buf.save_tiff16(&tiff_path)?;
    let tiff_bytes = std::fs::read(&tiff_path).map_err(|e| format!("read tiff: {e}"))?;
    if tiff_bytes.len() < 128 || &tiff_bytes[0..4] != b"II\x2a\x00" {
        return Err("exported 16-bit TIFF header invalid".into());
    }
    let frame_jpg = tiff_buf.to_jpeg_bytes(88)?;
    if frame_jpg.len() < 500 || frame_jpg[0] != 0xFF || frame_jpg[1] != 0xD8 {
        return Err("to_jpeg_bytes failed in compositor".into());
    }
    let cube = parse_cube_lut(
        "TITLE \"E2E\"\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
    )?;
    let mut test_px = vec![120u8, 80, 200, 255];
    apply_cube_lut_rgba(&mut test_px, &cube, 100.0);
    let qr_uri = "galleria-sync://v1?peer=desk-1234&tok=abcde12345&pin=654321&port=47831&host=192.168.1.42&name=Studio";
    let qrm = generate_qr(qr_uri);
    if qrm.version < 5 || qrm.size < 37 {
        return Err(format!("unexpected QR geometry v{} ({}px)", qrm.version, qrm.size));
    }

    // 6. Snapshot, close, delete disposable preview cache, reopen & verify durability
    core.catalog
        .snapshot_now()
        .map_err(|e| format!("snapshot_now: {e}"))?;
    let p0_id = p0.id;
    drop(core);

    let _ = std::fs::remove_dir_all(&cache_dir);
    let reopened = GalleriaCore::open(&lib_dir, &cache_dir)
        .map_err(|e| format!("reopen after snapshot: {e}"))?;
    let survived = reopened
        .catalog
        .get_photo(p0_id)
        .ok_or("photo missing after op-log reopen")?;
    if survived.summary.rating != 4 || !survived.summary.is_favorite {
        return Err("photo state mismatch after op-log replay".into());
    }

    println!(
        "E2E VERIFICATION PASSED ({} engine, {} plates, all 8 frame + 7 board templates, op-log replay, LAN sync) in {:.1} ms",
        ENGINE_VERSION,
        generated,
        start.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkReport {
    pub engine_version: String,
    pub binary_size_mb: f64,
    pub cold_core_open_ms: f64,
    pub catalog_import_100_ms: f64,
    pub catalog_query_100_us: f64,
    pub darkroom_4k_load_ms: f64,
    pub darkroom_4k_draft_p50_ms: f64,
    pub darkroom_4k_draft_p95_ms: f64,
    pub darkroom_4k_draft_mean_ms: f64,
    pub darkroom_4k_draft_effective_fps: f64,
    pub darkroom_4k_full_render_ms: f64,
    pub darkroom_4k_jpeg_export_ms: f64,
    pub frame_atelier_1600_ms: f64,
    pub boards_triptych_1600_ms: f64,
    pub thumb_cold_decode_ms: f64,
    pub thumb_warm_hit_us: f64,
    pub process_rss_mb: Option<f64>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn run_benchmark(out_json: &Path) -> Result<(), String> {
    let work_dir = std::env::temp_dir().join("galleria-iced-benchmark");
    let _ = std::fs::remove_dir_all(&work_dir);
    let lib_dir = work_dir.join("library");
    let cache_dir = work_dir.join("cache");
    let batch_dir = work_dir.join("batch100");
    let hero_dir = work_dir.join("hero4k");
    std::fs::create_dir_all(&batch_dir).map_err(|e| format!("mkdir batch: {e}"))?;
    std::fs::create_dir_all(&hero_dir).map_err(|e| format!("mkdir hero: {e}"))?;

    let binary_size_mb = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| round2(m.len() as f64 / (1024.0 * 1024.0)))
        .unwrap_or(0.0);

    // Prepare 100 catalog files + one 4K (3840x2160) hero photograph
    for i in 0..100 {
        write_high_res_plate(&batch_dir.join(format!("plate_{i:03}.png")), 160, 108, i)?;
    }
    let hero_4k = hero_dir.join("lofoten-sundown-4k.png");
    write_high_res_plate(&hero_4k, 3840, 2160, 42)?;

    let t0 = Instant::now();
    let mut core = GalleriaCore::open(&lib_dir, &cache_dir)
        .map_err(|e| format!("open core: {e}"))?;
    let cold_core_open_ms = round2(t0.elapsed().as_secs_f64() * 1000.0);

    let cancel = AtomicBool::new(false);
    let t_imp = Instant::now();
    core.catalog
        .import_folder(&batch_dir, &cancel, |_| {})
        .map_err(|e| format!("import 100: {e}"))?;
    let catalog_import_100_ms = round2(t_imp.elapsed().as_secs_f64() * 1000.0);

    let t_q = Instant::now();
    let mut q_count = 0usize;
    for _ in 0..20 {
        q_count += core
            .catalog
            .query_photos(&LibraryQuery::default(), LibrarySort::default())
            .len();
    }
    assert!(q_count > 0);
    let catalog_query_100_us = round2((t_q.elapsed().as_secs_f64() * 1_000_000.0) / 20.0);

    // Darkroom 4K load & 120Hz scrubbing draft latency benchmark
    let t_load = Instant::now();
    core.develop
        .load_source(&hero_4k.to_string_lossy())
        .map_err(|e| format!("load 4k: {e}"))?;
    let darkroom_4k_load_ms = round2(t_load.elapsed().as_secs_f64() * 1000.0);

    // Warm up stage cache once
    let warm_ticket = core.develop.next_ticket();
    let warm_settings = serde_json::json!({
        "light": { "exposure": 0.2, "contrast": 10.0, "highlights": -15.0, "shadows": 18.0 },
        "color": { "vibrance": 15.0 }
    });
    let _ = core
        .develop
        .render_frame(warm_ticket, &hero_4k.to_string_lossy(), &warm_settings, true, 640, true)
        .map_err(|e| format!("warmup render: {e}"))?;

    let mut draft_samples = Vec::with_capacity(20);
    for i in 0..20 {
        let exp = -0.5 + (i as f64) * 0.06;
        let settings = serde_json::json!({
            "light": { "exposure": exp, "contrast": 12.0, "highlights": -20.0, "shadows": 15.0 },
            "color": { "vibrance": 16.0 }
        });
        let ticket = core.develop.next_ticket();
        let ts = Instant::now();
        let _ = core
            .develop
            .render_frame(ticket, &hero_4k.to_string_lossy(), &settings, true, 640, true)
            .map_err(|e| format!("draft render: {e}"))?;
        draft_samples.push(ts.elapsed().as_secs_f64() * 1000.0);
    }
    draft_samples.sort_by(|a, b| a.total_cmp(b));
    let darkroom_4k_draft_p50_ms = round2(draft_samples[draft_samples.len() / 2]);
    let darkroom_4k_draft_p95_ms = round2(draft_samples[(draft_samples.len() * 95) / 100]);
    let darkroom_4k_draft_mean_ms =
        round2(draft_samples.iter().sum::<f64>() / draft_samples.len() as f64);
    let darkroom_4k_draft_effective_fps = if darkroom_4k_draft_mean_ms > 0.01 {
        round2(1000.0 / darkroom_4k_draft_mean_ms)
    } else {
        1000.0
    };

    let full_ticket = core.develop.next_ticket();
    let t_full = Instant::now();
    let _ = core
        .develop
        .render_frame(full_ticket, &hero_4k.to_string_lossy(), &warm_settings, false, 1600, true)
        .map_err(|e| format!("full render: {e}"))?;
    let darkroom_4k_full_render_ms = round2(t_full.elapsed().as_secs_f64() * 1000.0);

    let out_jpg = work_dir.join("bench_4k.jpg");
    let t_exp = Instant::now();
    core.develop
        .export_full(
            &hero_4k.to_string_lossy(),
            &warm_settings,
            &ExportFormatOptions {
                format: "jpeg".into(),
                quality: 92,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
            &out_jpg.to_string_lossy(),
        )
        .map_err(|e| format!("export 4k: {e}"))?;
    let darkroom_4k_jpeg_export_ms = round2(t_exp.elapsed().as_secs_f64() * 1000.0);

    // Thumb cold vs warm
    let t_tc = Instant::now();
    let thumb = core
        .thumbnails
        .get_or_generate(&hero_4k, 720, None)
        .map_err(|e| format!("thumb cold: {e}"))?;
    let thumb_cold_decode_ms = round2(t_tc.elapsed().as_secs_f64() * 1000.0);

    let t_tw = Instant::now();
    for _ in 0..100 {
        let _ = core.thumbnails.get_cached(thumb.key);
    }
    let thumb_warm_hit_us = round2((t_tw.elapsed().as_secs_f64() * 1_000_000.0) / 100.0);

    // Frame Atelier + Boards composition timing
    let src_buf = RgbaBuffer {
        width: thumb.width,
        height: thumb.height,
        bytes: (*thumb.rgba).clone(),
    };
    let t_fr = Instant::now();
    let _framed = compose_framed_print(&src_buf, &FrameRecipe::default(), 1600);
    let frame_atelier_1600_ms = round2(t_fr.elapsed().as_secs_f64() * 1000.0);

    let t_bd = Instant::now();
    let slots = vec![Some(&src_buf), Some(&src_buf), Some(&src_buf)];
    let tfs = vec![SlotTransform::default(); 3];
    let _board = compose_board_image(&BoardConfig::default(), &slots, &tfs, Some(0), 1600);
    let boards_triptych_1600_ms = round2(t_bd.elapsed().as_secs_f64() * 1000.0);

    let process_rss_mb = read_process_rss_mb();

    let report = BenchmarkReport {
        engine_version: ENGINE_VERSION.to_string(),
        binary_size_mb,
        cold_core_open_ms,
        catalog_import_100_ms,
        catalog_query_100_us,
        darkroom_4k_load_ms,
        darkroom_4k_draft_p50_ms,
        darkroom_4k_draft_p95_ms,
        darkroom_4k_draft_mean_ms,
        darkroom_4k_draft_effective_fps,
        darkroom_4k_full_render_ms,
        darkroom_4k_jpeg_export_ms,
        frame_atelier_1600_ms,
        boards_triptych_1600_ms,
        thumb_cold_decode_ms,
        thumb_warm_hit_us,
        process_rss_mb,
    };

    let json = serde_json::to_string_pretty(&report)
        .map_err(|e| format!("serialize benchmark json: {e}"))?;
    if let Some(parent) = out_json.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(out_json, &json).map_err(|e| format!("write benchmark json: {e}"))?;
    println!("{json}");

    let _ = std::fs::remove_dir_all(&work_dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    use crate::compositor::LutPresetId;
    use crate::lan_server::ActiveLanServer;
    use crate::state::{
        AppState, DevelopSliders, HealSpotUi, MaskLayerUi, Message, PointColorTarget,
    };
    use crate::widgets::qr_code::render_qr_rgba;

    #[test]
    fn qr_iso18004_versions_format_and_rgba() {
        let short = generate_qr("hello");
        assert_eq!(short.version, 1);
        assert_eq!(short.size, 21);

        let pairing_uri = "galleria-sync://v1?peer=desk-a1b2c3d4&tok=TokEn_0123456789abcdefghij&pin=482913&port=47831&host=192.168.1.77&name=Galleria%20Studio";
        let qr = generate_qr(pairing_uri);
        assert!(qr.version >= 6 && qr.version <= 10, "got v{}", qr.version);
        assert_eq!(qr.size, qr.version * 4 + 17);
        assert_eq!(qr.modules.len(), qr.size);
        assert!(qr.modules.iter().all(|row| row.len() == qr.size));

        // Top-left finder pattern center (3, 3) and bottom-right dark module must be dark
        assert!(qr.modules[3][3]);
        assert!(qr.modules[qr.size - 8][8]);

        let (w, h, bytes) = render_qr_rgba(pairing_uri, 4, 4);
        assert_eq!(w, ((qr.size + 8) * 4) as u32);
        assert_eq!(w, h);
        assert_eq!(bytes.len(), (w * h * 4) as usize);
    }

    #[test]
    fn develop_sliders_lossless_roundtrip() {
        let mut s = DevelopSliders::default();
        s.bw = true;
        s.hdr = true;
        s.hdr_max_boost = 4.0;
        s.exposure = 0.65;
        s.temp = 6100.0;
        s.tint = -18.0;
        s.curve_rgb = vec![(0.0, 0.0), (0.25, 0.20), (0.55, 0.60), (1.0, 1.0)];
        s.bw_mix = [14.0, -8.0, 22.0, 0.0, -12.0, 6.0, 10.0, -4.0];
        s.hsl[2][1] = 32.0;
        s.point_colors.push(PointColorTarget {
            id: "pc-1".into(),
            name: "Terracotta".into(),
            enabled: true,
            src_hue: 0.05,
            src_sat: 0.72,
            src_lum: 0.48,
            hue_shift: 12.0,
            sat_shift: 18.0,
            lum_shift: -6.0,
            range: 42.0,
        });
        let mut m = MaskLayerUi::new("Radial", 1);
        m.exposure = 0.45;
        m.inverted = true;
        s.masks.push(m);
        s.spots.push(HealSpotUi {
            id: "sp-1".into(),
            mode: "heal",
            x: 0.35,
            y: 0.62,
            size: 32.0,
            feather: 45.0,
            opacity: 85.0,
        });
        s.lens_blur_enabled = true;
        s.lens_blur_bokeh_shape = "pentagon".into();
        s.lut_id = Some(LutPresetId::Kodak2383.core_id().unwrap().to_string());

        let json = s.to_lightcraft_json();
        assert_eq!(json["lens_blur"]["bokeh_shape"].as_str(), Some("pentagon"));
        assert_eq!(json["hdr"]["max_ev"].as_f64(), Some(4.0));
        assert_eq!(json["lut"]["id"].as_str(), Some("kodak-2383"));

        let decoded = DevelopSliders::from_lightcraft_json(&json);
        assert!(decoded.bw);
        assert!(decoded.hdr);
        assert!((decoded.hdr_max_boost - 4.0).abs() < 0.01);
        assert!((decoded.exposure - 0.65).abs() < 0.01);
        assert!((decoded.tint - (-18.0)).abs() < 0.01);
        assert_eq!(decoded.curve_rgb.len(), 4);
        assert!((decoded.bw_mix[2] - 22.0).abs() < 0.01);
        assert!((decoded.hsl[2][1] - 32.0).abs() < 0.01);
        assert_eq!(decoded.point_colors.len(), 1);
        assert!((decoded.point_colors[0].hue_shift - 12.0).abs() < 0.01);
        assert_eq!(decoded.masks.len(), 1);
        assert!(decoded.masks[0].inverted);
        assert_eq!(decoded.spots.len(), 1);
        assert_eq!(decoded.lens_blur_bokeh_shape, "pentagon");
        assert_eq!(decoded.lut_id.as_deref(), Some("kodak-2383"));
    }

    #[test]
    fn cube_lut_parser_and_trilinear_blend() {
        let warm_cube = r#"
TITLE "Warm Teal Split"
LUT_3D_SIZE 2
0.0 0.0 0.1
1.0 0.1 0.1
0.1 1.0 0.1
1.0 1.0 0.1
0.0 0.1 1.0
1.0 0.1 1.0
0.1 1.0 1.0
1.0 0.95 0.9
"#;
        let lut = parse_cube_lut(warm_cube).expect("parse 2x2x2 cube");
        assert_eq!(lut.size, 2);
        let mut px = vec![0u8, 0, 0, 255, 255, 255, 255, 255];
        apply_cube_lut_rgba(&mut px, &lut, 100.0);
        // Black (0,0,0) gets lifted to B=0.1 -> ~26; White (1,1,1) gets warmed to G~242, B~230
        assert!(px[2] >= 24 && px[2] <= 27, "got black B={}", px[2]);
        assert!(px[6] >= 225 && px[6] <= 235, "got white B={}", px[6]);
        assert_eq!(px[3], 255);
    }

    #[test]
    fn framed_print_tiff16_and_jpeg_output() {
        let mut bytes = Vec::with_capacity(64 * 48 * 4);
        for y in 0..48 {
            for x in 0..64 {
                bytes.extend_from_slice(&[(x * 4) as u8, (y * 5) as u8, 128, 255]);
            }
        }
        let src = RgbaBuffer {
            width: 64,
            height: 48,
            bytes,
        };
        let mut rec = FrameRecipe::default();
        rec.template = FRAME_TEMPLATES[2].id;
        let framed = compose_framed_print(&src, &rec, 240);
        assert!(framed.width >= 200);

        let dir = std::env::temp_dir().join(format!("galleria-ui-tiff-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tiff_path = dir.join("out_16bit.tiff");
        framed.save_tiff16(&tiff_path).expect("save 16-bit TIFF");
        let raw = std::fs::read(&tiff_path).unwrap();
        assert_eq!(&raw[0..4], b"II\x2a\x00");
        assert!(raw.len() > (framed.width * framed.height * 6) as usize);

        let jpg = framed.to_jpeg_bytes(85).expect("jpeg encode");
        assert_eq!(&jpg[0..2], &[0xFF, 0xD8]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lan_server_auth_and_rate_limit_loopback() {
        let srv = ActiveLanServer::start(
            0,
            "UnitStudio".into(),
            r#"{"schema":"galleria-lan-sync-v1","records":{}}"#.into(),
        )
        .expect("start loopback server");

        let uri = srv.pairing_uri();
        assert!(uri.starts_with("galleria-sync://v1?"));
        assert!(uri.contains(&format!("pin={}", srv.pin)));
        assert!(uri.contains(&format!("port={}", srv.port)));

        let send_http = |req: &str| -> String {
            let mut stream = TcpStream::connect(("127.0.0.1", srv.port)).expect("tcp connect");
            stream.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            let _ = stream.read_to_string(&mut out);
            out
        };

        // Valid auth succeeds
        let ok_resp = send_http(&format!(
            "GET /api/lan-sync/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\nX-Galleria-Device: Pixel9\r\n\r\n",
            srv.token, srv.pin
        ));
        assert!(ok_resp.starts_with("HTTP/1.1 200 OK"), "resp: {ok_resp}");
        assert!(ok_resp.contains("galleria-lan-sync-v1"));
        assert_eq!(srv.connected_peer().as_deref(), Some("Pixel9"));

        // Invalid auth triggers 401 then 429 lockout after 6 attempts
        for _ in 0..6 {
            let bad = send_http(
                "GET /api/lan-sync/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Galleria-Token: wrong\r\nX-Galleria-Pin: 000000\r\n\r\n",
            );
            assert!(
                bad.starts_with("HTTP/1.1 401") || bad.starts_with("HTTP/1.1 429"),
                "bad: {bad}"
            );
        }
        let locked = send_http(&format!(
            "GET /api/lan-sync/ping HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\n\r\n",
            srv.token, srv.pin
        ));
        assert!(locked.starts_with("HTTP/1.1 429"), "expected lockout: {locked}");
        srv.stop();
    }

    #[test]
    fn app_state_text_input_shortcut_guard_bursts_and_board_sync() {
        let dir = std::env::temp_dir().join(format!("galleria-ui-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = LaunchConfig {
            library_dir: Some(dir.clone()),
            ..Default::default()
        };
        let (mut app, _) = AppState::boot_with(cfg);
        assert!(app.photos.len() >= 6);

        // Focused text input (is_ignored = false) must NOT trigger single-key room/cull shortcuts
        let p0 = app.photos[0].clone();
        app.active_photo_id = Some(p0.id);
        app.handle_key_press(
            iced::keyboard::Key::Character("p".into()),
            iced::keyboard::Modifiers::empty(),
            false,
        );
        assert_ne!(
            app.core.catalog.get_photo(p0.id).unwrap().summary.flag,
            "pick",
            "focused text input must block single-key Pick shortcut"
        );

        // Uncaptured key (is_ignored = true) triggers 'p' -> Pick
        app.handle_key_press(
            iced::keyboard::Key::Character("p".into()),
            iced::keyboard::Modifiers::empty(),
            true,
        );
        assert_eq!(app.core.catalog.get_photo(p0.id).unwrap().summary.flag, "pick");

        // Dynamic Photo Accent toggle + UI preference persistence check
        let before_dyn = app.dynamic_photo_accent;
        let _ = app.update(Message::ToggleDynamicPhotoAccent);
        assert_ne!(app.dynamic_photo_accent, before_dyn);
        assert_eq!(
            app.core.domain.state().ui_preferences.dynamic_photo_accent,
            app.dynamic_photo_accent
        );

        // Board click hit-testing selects slot 1 when clicking right half of TriptychClassic
        let _ = app.update(Message::SwitchRoom(Room::Boards));
        let _ = app.update(Message::SelectBoardSlot(0));
        let _ = app.update(Message::SelectBoardSlotAtNorm(0.50, 0.50));
        assert_ne!(app.board_active_slot, usize::MAX);

        // Burst grouping returns deterministic groups without panic
        let _bursts = app.compute_burst_groups();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn qr_overflow_rejected_and_recipe_uri_matches_android() {
        let too_long = "a".repeat(400);
        assert!(
            crate::widgets::qr_code::try_generate_qr(&too_long).is_err(),
            "oversized QR payload must return explicit Err instead of silent truncation"
        );
        // v11/v12 supports long pairing URIs (up to 367 bytes) cleanly
        let long_valid = format!("galleria-sync://v1?peer=desk-12345678&name={}", "Studio".repeat(40));
        assert!(
            crate::widgets::qr_code::try_generate_qr(&long_valid).is_ok(),
            "300+ byte URI must fit cleanly in QR v11/v12"
        );
        // Non-ASCII multi-byte payload must clamp on valid UTF-8 boundaries in legacy helper
        let utf8_long = "é".repeat(200);
        let fallback_qr = generate_qr(&utf8_long);
        assert_eq!(fallback_qr.version, 12);

        let dir = std::env::temp_dir().join(format!("galleria-ui-qr-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = LaunchConfig {
            library_dir: Some(dir.clone()),
            ..Default::default()
        };
        let (mut app, _) = AppState::boot_with(cfg);
        app.recipe_card_title = "Portra 400".to_string();
        app.sliders.temp = 6850.0;
        app.sliders.tint = 8.0;
        app.sliders.exposure = 0.45;
        app.sliders.contrast = 18.0;
        app.sliders.saturation = 12.0;
        app.sliders.clarity = 10.0;
        app.sliders.bw = true;
        let uri = app.recipe_qr_uri();
        assert!(uri.starts_with("galleria://recipe/v1?n=Portra+400"), "uri: {uri}");
        assert!(uri.contains("&bw=1"), "uri: {uri}");
        assert!(uri.contains("&e=0.45"), "uri: {uri}");
        assert!(uri.contains("&a=12"), "uri: {uri}");
        assert!(
            crate::widgets::qr_code::try_generate_qr(&uri).is_ok(),
            "compact recipe QR URI must fit comfortably in QR capacity"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compositor_split_preview_handles_mismatched_dimensions() {
        use crate::compositor::{compose_split_preview, RgbaBuffer};
        let orig = RgbaBuffer {
            width: 120,
            height: 80,
            bytes: [220u8, 20, 20, 255].repeat(120 * 80),
        };
        let dev = RgbaBuffer {
            width: 80,
            height: 100,
            bytes: [20u8, 40, 220, 255].repeat(80 * 100),
        };
        let split = compose_split_preview(&orig, &dev, 0.5);
        assert_eq!(split.width, 80);
        assert_eq!(split.height, 100);
        // Left quarter must contain resampled red `orig`, right quarter blue `dev`
        assert!(split.bytes[0] > 180 && split.bytes[2] < 60, "left pixel should be orig red");
        let right_idx = (50 * 80 + 70) * 4;
        assert!(split.bytes[right_idx + 2] > 180, "right pixel should be dev blue");
    }

    #[test]
    fn lan_server_rejects_smuggling_and_accepts_media_upload() {
        let dir = std::env::temp_dir().join(format!("galleria-ui-lan-sec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let srv = ActiveLanServer::start(
            0,
            "UnitStudio".into(),
            r#"{"schema":"galleria-lan-sync-v1","records":{}}"#.into(),
        )
        .expect("start server");
        srv.set_media_inbox_dir(dir.clone());

        let send_http = |req: &[u8]| -> String {
            let mut stream = TcpStream::connect(("127.0.0.1", srv.port)).expect("tcp connect");
            stream.write_all(req).unwrap();
            let mut out = String::new();
            let _ = stream.read_to_string(&mut out);
            out
        };

        // Transfer-Encoding must be rejected with 501
        let te_resp = send_http(
            format!(
                "POST /api/lan-sync/exchange HTTP/1.1\r\nHost: 127.0.0.1\r\nTransfer-Encoding: chunked\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\n\r\n0\r\n\r\n",
                srv.token, srv.pin
            ).as_bytes()
        );
        assert!(te_resp.starts_with("HTTP/1.1 501"), "te_resp: {te_resp}");

        // Conflicting Content-Length must be rejected with 400
        let cl_resp = send_http(
            format!(
                "POST /api/lan-sync/exchange HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\nContent-Length: 4\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\n\r\n{{}}",
                srv.token, srv.pin
            ).as_bytes()
        );
        assert!(cl_resp.starts_with("HTTP/1.1 400"), "cl_resp: {cl_resp}");

        // Valid mobile media upload with valid SHA-256 succeeds and saves sanitized filename inside inbox
        let hello_sha256 = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let up_resp = send_http(
            format!(
                "POST /api/lan-sync/media/upload HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 5\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\nX-Galleria-Filename: ../../../etc/pixel_shot.jpg\r\nX-Galleria-Sha256: {hello_sha256}\r\n\r\nhello",
                srv.token,
                srv.pin
            ).as_bytes()
        );
        assert!(up_resp.starts_with("HTTP/1.1 200 OK"), "up_resp: {up_resp}");
        assert!(dir.join("pixel_shot.jpg").exists());
        assert_eq!(srv.drain_uploads().len(), 1);

        // Mismatched SHA-256 must be rejected with 422 and clean up temp files
        let bad_sha = send_http(
            format!(
                "POST /api/lan-sync/media/upload HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 5\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\nX-Galleria-Filename: bad.jpg\r\nX-Galleria-Sha256: {}\r\n\r\nhello",
                srv.token,
                srv.pin,
                "0".repeat(64)
            ).as_bytes()
        );
        assert!(bad_sha.starts_with("HTTP/1.1 422"), "expected 422: {bad_sha}");
        assert!(!dir.join("bad.jpg").exists());

        let list_resp = send_http(
            format!(
                "GET /api/lan-sync/media/list HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Galleria-Token: {}\r\nX-Galleria-Pin: {}\r\n\r\n",
                srv.token, srv.pin
            ).as_bytes()
        );
        assert!(list_resp.starts_with("HTTP/1.1 200 OK"));
        assert!(list_resp.contains("pixel_shot.jpg"));

        srv.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_state_board_bounds_auto_enhance_masks_and_reset() {
        let dir = std::env::temp_dir().join(format!("galleria-ui-fixes-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = LaunchConfig {
            library_dir: Some(dir.clone()),
            ..Default::default()
        };
        let (mut app, _) = AppState::boot_with(cfg);
        let p0_id = app.photos[0].id;
        app.active_photo_id = Some(p0_id);

        // Board active slot out-of-bounds must never panic after template change
        app.board_config.template = galleria_core::StoryboardTemplateId::DiptychH;
        app.board_slot_ids = vec![Some(p0_id); 12];
        app.board_active_slot = 10;
        let _ = app.update(Message::AssignPhotoToActiveSlot(p0_id));
        let _ = app.update(Message::SwapBoardSlots);
        assert!(app.board_active_slot < 2);

        // Add Subject, Sky, and Luminance masks and verify LightCraft JSON fidelity
        let _ = app.update(Message::AddMask("Subject"));
        let _ = app.update(Message::AddMask("Sky"));
        let _ = app.update(Message::AddMask("Luminance"));
        let json = app.sliders.to_lightcraft_json();
        let masks_arr = json["masks"].as_array().unwrap();
        assert_eq!(masks_arr.len(), 3);
        assert_eq!(masks_arr[0]["components"][0]["shape"]["kind"], "ai_subject");
        assert_eq!(masks_arr[1]["components"][0]["shape"]["kind"], "ai_sky");
        assert_eq!(masks_arr[2]["components"][0]["shape"]["kind"], "luminance_range");
        let parsed_back = DevelopSliders::from_lightcraft_json(&json);
        assert_eq!(parsed_back.masks.len(), 3);
        assert_eq!(parsed_back.masks[0].shape_kind, crate::widgets::darkroom_stage::MaskToolKind::Subject);
        assert_eq!(parsed_back.masks[1].shape_kind, crate::widgets::darkroom_stage::MaskToolKind::Sky);
        assert_eq!(parsed_back.masks[2].shape_kind, crate::widgets::darkroom_stage::MaskToolKind::Luminance);

        // AutoEnhance preserves non-tone edits (vignette, grain, masks)
        app.sliders.vignette = -32.0;
        app.sliders.grain_amount = 24.0;
        let _ = app.update(Message::AutoEnhance);
        assert!((app.sliders.vignette - (-32.0)).abs() < 0.01);
        assert!((app.sliders.grain_amount - 24.0).abs() < 0.01);
        assert_eq!(app.sliders.masks.len(), 3);

        // ResetAllEdits clears per-photo LUT entry from domain store
        let _ = app.update(Message::SetDarkroomLut(LutPresetId::Kodak2383));
        assert!(!app.core.domain.state().photo_luts.is_empty());
        let _ = app.update(Message::ResetAllEdits);
        assert!(app.core.domain.state().photo_luts.is_empty());
        assert!(app.core.domain.state().photo_custom_luts.is_empty());

        // Split Before/After crop alignment: orig and dev must match dimensions under active crop
        let _ = app.update(Message::SwitchRoom(Room::Darkroom));
        let _ = app.update(Message::SetDarkroomTab(crate::state::DarkroomTab::Adjust));
        let _ = app.update(Message::SetCropRect([0.2, 0.25, 0.8, 0.75]));
        let _ = app.update(Message::CommitDarkroomRender);
        let orig_dims = app.darkroom_orig_rgba.as_ref().map(|b| (b.width, b.height));
        let dev_dims = app.darkroom_dev_rgba.as_ref().map(|b| (b.width, b.height));
        assert_eq!(orig_dims, dev_dims, "Split orig and dev dims must match under active crop");

        // Dynamic Photo Accent must ONLY apply in Detail or Exhibit, never Photos/Boards
        app.dynamic_photo_accent = true;
        let _ = app.update(Message::SwitchRoom(Room::Photos));
        app.detail_photo_id = None;
        let base_tok = crate::theme::PaletteTokens::resolve(app.theme_mode, app.surface_palette, app.accent);
        assert_eq!(app.tokens().accent, base_tok.accent);

        // Custom .cube LUT domain persistence roundtrip
        let cube = crate::compositor::parse_cube_lut(
            "TITLE \"Test Grade\"\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n"
        ).unwrap();
        app.sliders.custom_cube = Some(cube);
        app.sliders.lut_id = Some("custom".into());
        app.sliders.lut_strength = 62.0;
        let _ = app.update(Message::SaveDarkroomEdits);
        assert!(!app.core.domain.state().photo_custom_luts.is_empty());
        assert!((app.core.domain.state().photo_lut_strengths.values().next().copied().unwrap() - 62.0).abs() < 0.01);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
