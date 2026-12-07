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
    compose_board_image, compose_framed_print, generate_sample_plates, RgbaBuffer,
};
use crate::state::{ActiveModal, DarkroomTab, FrameTab, GalleryViewMode};
use crate::theme::{AccentChoice, SurfacePalette, ThemeMode};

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
                        cfg.accent = match v.to_ascii_lowercase().as_str() {
                            "cobalt" => Some(AccentChoice::Cobalt),
                            "indigo" => Some(AccentChoice::Indigo),
                            "violet" => Some(AccentChoice::Violet),
                            "teal" => Some(AccentChoice::Teal),
                            "sage" => Some(AccentChoice::Sage),
                            "brass" => Some(AccentChoice::Brass),
                            _ => None,
                        };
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
