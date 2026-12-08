use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use galleria_core::{
    apply_peer_bundle, build_photo_sync_key, compute_board_slots, constant_time_eq, export_bundle,
    is_private_lan_ipv4, migrate_sqlite_to_catalog, normalize_legacy_edit_params,
    parse_develop_settings, BoardConfig, BoardProject, CatalogError, DevelopSession, DomainError,
    DomainStore, ExhibitionMood, ExhibitionScene, ExportFormatOptions, FrameRecipe,
    FrameTemplateId, GalleriaCore, LanSyncBundle, LibraryCatalog, LibraryQuery, LibrarySort,
    PortableRecipeFile, SlotTransform, SmartAlbum, SmartAlbumRule, StoryboardTemplateId,
    SyncedPhotoRecord, SyncedRecipeRecord, ThumbnailService, DOMAIN_SCHEMA_VERSION, ENGINE_VERSION,
    LAN_SYNC_SCHEMA_V1,
};
use lightcraft_codecs::encode::{encode_png, EncodeImage, EncodeMeta};
use lightcraft_raster::Rgba8;
use tempfile::tempdir;

/// Helper: writes a valid synthetic gradient PNG of dimensions `w x h` to `path`.
fn write_test_png(path: &Path, w: usize, h: usize) {
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let r = ((x * 255) / w.max(1)) as u8;
            let g = ((y * 255) / h.max(1)) as u8;
            let b = (((x + y) * 127) / (w + h).max(1)) as u8;
            data.push([r, g, b, 255u8]);
        }
    }
    let img = Rgba8 {
        width: w,
        height: h,
        data,
    };
    let bytes = encode_png(&EncodeImage::rgba8(&img), &EncodeMeta::default())
        .expect("synthetic PNG encode should succeed");
    std::fs::write(path, bytes).expect("write synthetic PNG");
}

#[test]
fn engine_v022_develop_render_export_and_xmp_roundtrip() {
    assert_eq!(ENGINE_VERSION, "lightcraft-0.22.0");
    let dir = tempdir().unwrap();
    let img_path = dir.path().join("sample.png");
    write_test_png(&img_path, 96, 64);

    let session = DevelopSession::default();
    let meta = session
        .load_source(img_path.to_str().unwrap())
        .expect("load_source");
    assert_eq!(meta.engine_version, "lightcraft-0.22.0");
    assert_eq!(meta.width, 96);
    assert_eq!(meta.height, 64);

    let settings = serde_json::json!({
        "light": { "exposure": 0.45, "contrast": 12.0, "highlights": -15.0 },
        "color": { "vibrance": 18.0 }
    });

    // Zero-IPC in-process frame render (for native iced UI)
    let ticket = session.next_ticket();
    let frame = session
        .render_frame(ticket, img_path.to_str().unwrap(), &settings, true, 96, true)
        .expect("render_frame")
        .expect("latest ticket produces frame");
    assert_eq!(frame.width, 96);
    assert_eq!(frame.height, 64);
    assert_eq!(frame.rgba.len(), 96 * 64 * 4);
    assert!(!frame.histogram.l.is_empty());

    // Legacy GLRF binary transport (for Android JNI / Tauri compatibility)
    let ticket2 = session.next_ticket();
    let bin = session
        .render_preview_binary(ticket2, img_path.to_str().unwrap(), &settings, false, 96, true)
        .expect("render_preview_binary");
    assert_eq!(&bin.bytes[0..4], b"GLRF");
    assert_eq!(bin.width, 96);
    assert_eq!(bin.height, 64);

    // Auto enhance
    let auto_patch = session
        .auto_enhance(img_path.to_str().unwrap(), &settings)
        .expect("auto_enhance");
    assert!(auto_patch.get("light").is_some());
    assert!(auto_patch.get("wb").is_some());

    // Full-resolution exports (JPEG + 16-bit TIFF)
    let out_jpg = dir.path().join("sample_export.jpg");
    session
        .export_full(
            img_path.to_str().unwrap(),
            &settings,
            &ExportFormatOptions {
                format: "jpeg".into(),
                quality: 92,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
            out_jpg.to_str().unwrap(),
        )
        .expect("export jpeg");
    assert!(std::fs::metadata(&out_jpg).unwrap().len() > 200);

    let out_tif = dir.path().join("sample_export_16.tiff");
    session
        .export_full(
            img_path.to_str().unwrap(),
            &settings,
            &ExportFormatOptions {
                format: "tiff".into(),
                quality: 100,
                max_long_edge: 0,
                bit_depth: Some(16),
                hdr_output: None,
                color_space: Some("display-p3".into()),
            },
            out_tif.to_str().unwrap(),
        )
        .expect("export 16-bit tiff");
    assert!(std::fs::metadata(&out_tif).unwrap().len() > 96 * 64 * 6);

    // XMP sidecar serialize + parse roundtrip
    let xmp = session
        .serialize_xmp_sidecar(&settings)
        .expect("serialize_xmp_sidecar");
    assert!(xmp.contains("x:xmpmeta"));
    let parsed_back = session
        .parse_xmp_sidecar(&xmp)
        .expect("parse_xmp_sidecar");
    let exp = parsed_back
        .pointer("/light/exposure")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    assert!((exp - 0.45).abs() < 0.05, "expected exposure ~0.45, got {exp}");
}

#[test]
fn oplog_catalog_lock_import_cancel_undo_redo_and_replay() {
    let root = tempdir().unwrap();
    let lib_dir = root.path().join("library");
    let photos_dir = root.path().join("photos");
    std::fs::create_dir_all(&photos_dir).unwrap();

    for i in 0..5 {
        write_test_png(&photos_dir.join(format!("img_{i:02}.png")), 32, 24);
    }

    let mut cat = LibraryCatalog::open_dir(&lib_dir).expect("open_dir");

    // Single-writer lock enforcement (`catalog.lock`)
    let second = LibraryCatalog::open_dir(&lib_dir);
    assert!(
        matches!(second, Err(CatalogError::Locked(_))),
        "second writer must fail with Locked"
    );

    // Folder import with progress callbacks
    let cancel = AtomicBool::new(false);
    let mut progress_events = 0usize;
    let report = cat
        .import_folder(&photos_dir, &cancel, |_p| {
            progress_events += 1;
        })
        .expect("import_folder");
    assert_eq!(report.imported, 5);
    assert_eq!(report.failed, 0);
    assert!(!report.cancelled);
    assert!(progress_events >= 1);

    // Cancellation stops import cleanly on a new folder
    let cancel_dir = root.path().join("photos_cancel");
    std::fs::create_dir_all(&cancel_dir).unwrap();
    write_test_png(&cancel_dir.join("c1.png"), 16, 16);
    let pre_cancelled = AtomicBool::new(true);
    let cancel_report = cat
        .import_folder(&cancel_dir, &pre_cancelled, |_| {})
        .expect("cancelled import");
    assert!(cancel_report.cancelled);
    assert_eq!(cancel_report.imported, 0);

    // Mutations + undo/redo via inverse ops
    let all = cat.query_photos(&LibraryQuery::default(), LibrarySort::default());
    assert_eq!(all.len(), 5);
    let p0 = all[0].id;

    cat.set_rating(p0, 5).unwrap();
    assert_eq!(cat.get_photo(p0).unwrap().summary.rating, 5);
    assert!(cat.undo().unwrap());
    assert_eq!(cat.get_photo(p0).unwrap().summary.rating, 0);
    assert!(cat.redo().unwrap());
    assert_eq!(cat.get_photo(p0).unwrap().summary.rating, 5);

    assert!(cat.toggle_favorite(p0).unwrap());
    cat.add_tag(&[p0], "landscape").unwrap();
    let album_id = cat.create_album("Favorites 2026").unwrap();
    cat.add_photos_to_album(album_id, &[p0]).unwrap();
    cat.set_develop_settings(
        p0,
        &serde_json::json!({ "light": { "exposure": 1.25 } }),
        "Exposure +1.25",
    )
    .unwrap();
    cat.add_variant(p0, "B&W Print", &serde_json::json!({ "color": { "saturation": -100.0 } }))
        .unwrap();

    // Compact snapshot and reopen from disk to verify deterministic replay
    cat.snapshot_now().unwrap();
    drop(cat);

    let reopened = LibraryCatalog::open_dir(&lib_dir).expect("reopen");
    let detail = reopened.get_photo(p0).expect("photo survives replay");
    assert_eq!(detail.summary.rating, 5);
    assert!(detail.summary.is_favorite);
    assert!(detail.summary.tags.contains(&"landscape".to_string()));
    assert_eq!(detail.versions.len(), 1);
    assert_eq!(detail.versions[0].name, "B&W Print");
    assert_eq!(reopened.albums().len(), 1);
    assert_eq!(reopened.albums()[0].photo_count, 1);
    let exp = detail
        .develop
        .pointer("/light/exposure")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    assert!((exp - 1.25).abs() < 0.01);
}

#[test]
fn sqlite_v027_migration_is_lossless_readonly_and_idempotent() {
    let dir = tempdir().unwrap();
    let sqlite_path = dir.path().join("galleria.db");
    let lib_dir = dir.path().join("oplog_lib");

    // Build a realistic v0.27.x SQLite fixture database.
    {
        let conn = rusqlite::Connection::open(&sqlite_path).unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE library (id INTEGER PRIMARY KEY, root_path TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL);
            CREATE TABLE photos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                library_id INTEGER NOT NULL,
                path TEXT NOT NULL,
                filename TEXT NOT NULL,
                folder_rel TEXT NOT NULL,
                taken_at TEXT,
                modified_at TEXT NOT NULL,
                media_type TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                width INTEGER,
                height INTEGER,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                is_deleted INTEGER NOT NULL DEFAULT 0,
                deleted_at TEXT,
                camera_make TEXT,
                camera_model TEXT,
                lens TEXT,
                iso INTEGER,
                shutter_speed TEXT,
                aperture TEXT,
                focal_length TEXT,
                gps_lat REAL,
                gps_lon REAL,
                edit_params TEXT
            );
            CREATE TABLE tags (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, color TEXT NOT NULL);
            CREATE TABLE photo_tags (photo_id INTEGER NOT NULL, tag_id INTEGER NOT NULL, PRIMARY KEY (photo_id, tag_id));
            CREATE TABLE albums (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, created_at TEXT NOT NULL);
            CREATE TABLE album_photos (album_id INTEGER NOT NULL, photo_id INTEGER NOT NULL, position INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (album_id, photo_id));
            CREATE TABLE photo_variants (id INTEGER PRIMARY KEY AUTOINCREMENT, photo_id INTEGER NOT NULL, name TEXT NOT NULL, edit_params TEXT NOT NULL, created_at TEXT NOT NULL);

            INSERT INTO library (id, root_path, created_at) VALUES (1, '/photos/travel', '2026-01-01T00:00:00Z');
            INSERT INTO photos (id, library_id, path, filename, folder_rel, taken_at, modified_at, media_type, size_bytes, width, height, is_favorite, is_deleted, camera_make, camera_model, lens, iso, shutter_speed, aperture, focal_length, gps_lat, gps_lon, edit_params)
            VALUES
              (10, 1, '/photos/travel/tokyo.jpg', 'tokyo.jpg', 'travel', '2026-03-14T18:22:00', '2026-03-15T10:00:00Z', 'image', 4200000, 6000, 4000, 1, 0, 'FUJIFILM', 'X-T5', 'XF 23mm f/1.4', 400, '1/250', 'f/2.0', '23mm', 35.6762, 139.6503, '{"light":{"exposure":0.75,"contrast":14}}'),
              (11, 1, '/photos/travel/kyoto.dng', 'kyoto.dng', 'travel', '2026-03-15T09:10:00', '2026-03-15T11:00:00Z', 'raw', 28000000, 6240, 4160, 0, 0, 'LEICA', 'M11', 'Summilux 35mm', 100, '1/500', 'f/1.4', '35mm', 35.0116, 135.7681, '{"exposure":-0.5,"highlights":-30,"saturation":12,"grain":20}'),
              (12, 1, '/photos/travel/blurry.jpg', 'blurry.jpg', 'travel', NULL, '2026-03-15T12:00:00Z', 'image', 1000000, 4000, 3000, 0, 1, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);

            INSERT INTO tags (id, name, color) VALUES (1, 'street', '#0071e3'), (2, 'japan', '#ff9900');
            INSERT INTO photo_tags (photo_id, tag_id) VALUES (10, 1), (10, 2), (11, 2);
            INSERT INTO albums (id, name, created_at) VALUES (1, 'Japan Spring', '2026-03-16T00:00:00Z');
            INSERT INTO album_photos (album_id, photo_id, position) VALUES (1, 10, 0), (1, 11, 1);
            INSERT INTO photo_variants (photo_id, name, edit_params, created_at) VALUES (10, 'Silver Gelatin', '{"color":{"saturation":-100}}', '2026-03-16T01:00:00Z');
            "#,
        )
        .unwrap();
    }

    let original_bytes = std::fs::read(&sqlite_path).unwrap();

    let mut cat = LibraryCatalog::open_dir(&lib_dir).unwrap();
    let mut dom = DomainStore::open(&lib_dir).unwrap();

    // First migration run
    let report = migrate_sqlite_to_catalog(&sqlite_path, &mut cat, Some(&mut dom))
        .expect("migrate_sqlite_to_catalog");
    assert_eq!(report.library_roots_migrated, 1);
    assert_eq!(report.photos_migrated, 3);
    assert_eq!(report.albums_migrated, 1);
    assert_eq!(report.variants_migrated, 1);
    assert!(report.warnings.is_empty(), "warnings: {:?}", report.warnings);

    // Verify lossless data preservation (modern snake_case + legacy camelCase + tags + fav + GPS + deleted)
    let tokyo_id = cat.find_photo_id_by_path("/photos/travel/tokyo.jpg").unwrap();
    let tokyo = cat.get_photo(tokyo_id).unwrap();
    assert!(tokyo.summary.is_favorite);
    assert!(!tokyo.summary.is_deleted);
    assert_eq!(tokyo.summary.iso, Some(400));
    assert_eq!(tokyo.summary.aperture, Some(2.0));
    assert_eq!(tokyo.summary.focal_mm, Some(23.0));
    assert_eq!(tokyo.summary.gps, Some((35.6762, 139.6503)));
    assert!(tokyo.summary.tags.contains(&"street".to_string()));
    assert!(tokyo.summary.tags.contains(&"japan".to_string()));
    assert_eq!(tokyo.versions.len(), 1);
    let tokyo_exp = tokyo.develop.pointer("/light/exposure").unwrap().as_f64().unwrap();
    assert!((tokyo_exp - 0.75).abs() < 0.01);

    let kyoto_id = cat.find_photo_id_by_path("/photos/travel/kyoto.dng").unwrap();
    let kyoto = cat.get_photo(kyoto_id).unwrap();
    let kyoto_exp = kyoto.develop.pointer("/light/exposure").unwrap().as_f64().unwrap();
    assert!((kyoto_exp - (-0.5)).abs() < 0.01);
    let kyoto_hi = kyoto.develop.pointer("/light/highlights").unwrap().as_f64().unwrap();
    assert!((kyoto_hi - (-30.0)).abs() < 0.01);

    let blurry_id = cat.find_photo_id_by_path("/photos/travel/blurry.jpg").unwrap();
    assert!(cat.get_photo(blurry_id).unwrap().summary.is_deleted);

    assert_eq!(cat.albums().len(), 1);
    assert_eq!(cat.albums()[0].name, "Japan Spring");
    assert_eq!(cat.albums()[0].photo_count, 2);

    // Second migration run MUST be 100% idempotent
    let report2 = migrate_sqlite_to_catalog(&sqlite_path, &mut cat, Some(&mut dom))
        .expect("idempotent second run");
    assert_eq!(report2.photos_migrated, 0);
    assert_eq!(report2.photos_skipped_existing, 3);
    assert_eq!(report2.albums_migrated, 0);
    assert_eq!(report2.albums_skipped_existing, 1);

    // Original SQLite file MUST remain completely untouched byte-for-byte
    let after_bytes = std::fs::read(&sqlite_path).unwrap();
    assert_eq!(original_bytes, after_bytes);
    assert!(lib_dir.join("migration-v027.json").exists());
}

#[test]
fn preview_cache_is_disposable_and_rebuilds_cleanly() {
    let dir = tempdir().unwrap();
    let img_path = dir.path().join("thumb_src.png");
    let cache_dir = dir.path().join("previews");
    write_test_png(&img_path, 160, 120);

    let svc = ThumbnailService::with_disk(&cache_dir, 16 * 1024 * 1024, 32 * 1024 * 1024);
    let t1 = svc.get_or_generate(&img_path, 64, None).expect("generate thumb");
    assert_eq!(t1.width, 64);
    assert_eq!(t1.height, 48);
    assert!(svc.get_cached(t1.key).is_some());

    // Delete the entire on-disk cache directory — rebuilding must succeed cleanly!
    svc.retire();
    std::fs::remove_dir_all(&cache_dir).unwrap();

    let svc2 = ThumbnailService::with_disk(&cache_dir, 16 * 1024 * 1024, 32 * 1024 * 1024);
    assert!(svc2.get_cached(t1.key).is_none());
    let t2 = svc2.get_or_generate(&img_path, 64, None).expect("rebuild thumb");
    assert_eq!(t2.width, 64);
    assert_eq!(t2.height, 48);
}

#[test]
fn lan_sync_lww_translates_peer_bundle_into_linear_op_batch() {
    let dir = tempdir().unwrap();
    let photos_dir = dir.path().join("Wallpapers");
    std::fs::create_dir_all(&photos_dir).unwrap();
    let p1_path = photos_dir.join("lofoten.png");
    let p2_path = photos_dir.join("liquid.png");
    write_test_png(&p1_path, 32, 32);
    write_test_png(&p2_path, 32, 32);

    let mut core = GalleriaCore::in_memory().unwrap();
    core.domain
        .register_library_root(dir.path().to_str().unwrap());
    let cancel = AtomicBool::new(false);
    core.catalog
        .import_folder(&photos_dir, &cancel, |_| {})
        .unwrap();

    let p1_id = core
        .catalog
        .find_photo_id_by_path(p1_path.to_str().unwrap())
        .unwrap();
    let p2_id = core
        .catalog
        .find_photo_id_by_path(p2_path.to_str().unwrap())
        .unwrap();

    // Mark p2 with a newer local timestamp so older peer edits MUST be ignored by LWW.
    let key1 = build_photo_sync_key("lofoten.png", Some("Wallpapers"));
    let key2 = build_photo_sync_key("liquid.png", Some("Wallpapers"));
    core.catalog.set_rating(p2_id, 5).unwrap();
    core.domain.state_mut().sync_timestamps.insert(key2.clone(), 2000);

    let mut peer_records = HashMap::new();
    peer_records.insert(
        key1.clone(),
        SyncedPhotoRecord {
            filename: "lofoten.png".into(),
            relative_key: Some(key1.clone()),
            rating: 4,
            flag: "pick".into(),
            updated_at: 5000,
            adjustments: Some(serde_json::json!({ "light": { "exposure": 0.6 } })),
        },
    );
    peer_records.insert(
        key2.clone(),
        SyncedPhotoRecord {
            filename: "liquid.png".into(),
            relative_key: Some(key2.clone()),
            rating: 1,
            flag: "reject".into(),
            updated_at: 1000, // older than local 2000 -> must skip!
            adjustments: None,
        },
    );

    let bundle = LanSyncBundle {
        schema: LAN_SYNC_SCHEMA_V1.into(),
        peer_id: "pixel-9-pro".into(),
        device_name: "Pixel 9 Pro".into(),
        exported_at: 5000,
        records: peer_records,
        smart_albums: vec![SmartAlbum {
            id: "picks-4plus".into(),
            name: "Top Picks".into(),
            rule: SmartAlbumRule {
                min_rating: Some(4),
                ..SmartAlbumRule::default()
            },
        }],
        custom_recipes: vec![SyncedRecipeRecord {
            name: "Portra Warm".into(),
            updated_at: 5000,
            adjustments: serde_json::json!({ "color": { "vibrance": 15.0 } }),
        }],
    };

    let merge = apply_peer_bundle(&mut core.catalog, &mut core.domain, &bundle)
        .expect("apply_peer_bundle");
    assert_eq!(merge.updated_photos, 1);
    assert_eq!(merge.skipped_older, 1);
    assert_eq!(merge.ops_applied, 3); // SetRating + SetFlag + SetDevelop
    assert_eq!(merge.merged_smart_albums, 1);
    assert_eq!(merge.merged_recipes, 1);

    let p1 = core.catalog.get_photo(p1_id).unwrap();
    assert_eq!(p1.summary.rating, 4);
    assert_eq!(p1.summary.flag, "pick");
    assert_eq!(core.catalog.get_photo(p2_id).unwrap().summary.rating, 5);

    // Because sync applied ONE op batch into the linear journal, a single undo reverts the merge!
    assert!(core.catalog.undo().unwrap());
    assert_eq!(core.catalog.get_photo(p1_id).unwrap().summary.rating, 0);
    assert_eq!(core.catalog.get_photo(p1_id).unwrap().summary.flag, "none");

    // Re-apply via redo and verify export_bundle roundtrip
    assert!(core.catalog.redo().unwrap());
    let exported = export_bundle(&core.catalog, &core.domain, "desktop-1", "Arch Desktop");
    assert_eq!(exported.schema, LAN_SYNC_SCHEMA_V1);
    assert!(exported.records.contains_key(&key1));

    // Security helpers
    assert!(is_private_lan_ipv4("192.168.1.42"));
    assert!(is_private_lan_ipv4("10.0.0.5"));
    assert!(is_private_lan_ipv4("172.16.254.1"));
    assert!(!is_private_lan_ipv4("8.8.8.8"));
    assert!(!is_private_lan_ipv4("172.32.0.1"));
    assert!(constant_time_eq(b"secret-pin-1234", b"secret-pin-1234"));
    assert!(!constant_time_eq(b"secret-pin-1234", b"secret-pin-1235"));
    assert!(!constant_time_eq(b"", b""));
}

#[test]
fn domain_models_board_layouts_and_atomic_persistence() {
    // Verify all 7 storyboard layouts produce exact slot counts inside canvas bounds
    for (tpl, expected) in [
        (StoryboardTemplateId::DiptychH, 2),
        (StoryboardTemplateId::DiptychV, 2),
        (StoryboardTemplateId::TriptychClassic, 3),
        (StoryboardTemplateId::TriptychHero, 3),
        (StoryboardTemplateId::ZineSpread, 3),
        (StoryboardTemplateId::Carousel4x5, 3),
        (StoryboardTemplateId::ContactSheet4x3, 12),
    ] {
        let cfg = BoardConfig {
            template: tpl,
            ..BoardConfig::default()
        };
        let slots = compute_board_slots(&cfg, 1600.0, 1000.0);
        assert_eq!(slots.len(), expected);
        for s in slots {
            assert!(s.width > 0.0 && s.height > 0.0);
            assert!(s.x >= 0.0 && s.y >= 0.0);
            assert!(s.x + s.width <= 1600.5 && s.y + s.height <= 1000.5);
        }
    }

    // Legacy camelCase edit_params normalizer sanity check
    let normalized = normalize_legacy_edit_params(&serde_json::json!({
        "exposure": 0.5,
        "colorTemp": 5800,
        "tint": 4,
        "clarity": 15
    }));
    let parsed = parse_develop_settings(&normalized).unwrap();
    assert!((parsed.light.exposure - 0.5).abs() < 1e-4);

    // Portable `.galleria-recipe.json` roundtrip & future-version refusal
    let recipe = PortableRecipeFile::new(
        "Leica Monochrome",
        Some(serde_json::json!({ "color": { "saturation": -100 } })),
        Some(FrameRecipe {
            template: FrameTemplateId::LeicaMinimal,
            ..FrameRecipe::default()
        }),
        1700000000000,
    );
    let json = serde_json::to_string_pretty(&recipe).unwrap();
    let parsed_recipe = PortableRecipeFile::from_json_str(&json).unwrap();
    assert_eq!(parsed_recipe.name, "Leica Monochrome");

    let future_json = serde_json::json!({
        "schema": "galleria-recipe",
        "version": 999,
        "name": "Future",
        "updatedAt": 1
    })
    .to_string();
    assert!(matches!(
        PortableRecipeFile::from_json_str(&future_json),
        Err(DomainError::NewerSchema { found: 999, .. })
    ));

    // Atomic DomainStore persistence + newer schema refusal
    let dir = tempdir().unwrap();
    let mut store = DomainStore::open(dir.path()).unwrap();
    store.upsert_board(BoardProject {
        id: "autumn-monograph".into(),
        config: BoardConfig::default(),
        slot_photo_ids: vec![Some(1), Some(2), Some(3)],
        slot_transforms: vec![SlotTransform::default(); 3],
        updated_at: 42,
    });
    store.upsert_exhibition(ExhibitionScene {
        id: "main".into(),
        title: "Autumn Wall".into(),
        mood: ExhibitionMood::WarmSpot,
        photo_ids: vec![1, 2],
        ..ExhibitionScene::default()
    });
    store.save().unwrap();

    let reloaded = DomainStore::open(dir.path()).unwrap();
    assert_eq!(reloaded.state().schema_version, DOMAIN_SCHEMA_VERSION);
    assert_eq!(reloaded.state().boards.len(), 1);
    assert_eq!(reloaded.state().exhibitions.len(), 2);

    // Writing a future schema version must be refused untouched
    std::fs::write(
        dir.path().join("galleria-domain.json"),
        r#"{"schemaVersion": 99}"#,
    )
    .unwrap();
    assert!(matches!(
        DomainStore::open(dir.path()),
        Err(DomainError::NewerSchema { found: 99, .. })
    ));
}

#[test]
fn develop_export_bytes_parity_color_spaces_and_symlink_safety() {
    let dir = tempdir().unwrap();
    let img_path = dir.path().join("grade_src.png");
    write_test_png(&img_path, 96, 64);

    let session = DevelopSession::default();
    let src_bytes = std::fs::read(&img_path).unwrap();
    let settings = serde_json::json!({
        "light": { "exposure": 0.4, "contrast": 15.0 },
        "color": { "saturation": 20.0 }
    });

    // Display P3 normalization: `display_p3` (UI snake_case) and `display-p3` (kebab-case) match
    let srgb_png = session
        .export_bytes(
            &src_bytes,
            &settings,
            &ExportFormatOptions {
                format: "png".into(),
                quality: 100,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
        )
        .expect("export_bytes srgb");
    let p3_kebab = session
        .export_bytes(
            &src_bytes,
            &settings,
            &ExportFormatOptions {
                format: "png".into(),
                quality: 100,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("display-p3".into()),
            },
        )
        .expect("export_bytes display-p3");
    let p3_snake = session
        .export_bytes(
            &src_bytes,
            &settings,
            &ExportFormatOptions {
                format: "png".into(),
                quality: 100,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("display_p3".into()),
            },
        )
        .expect("export_bytes display_p3");
    assert_ne!(srgb_png, p3_kebab, "Display P3 export must differ from sRGB");
    assert_eq!(p3_kebab, p3_snake, "display_p3 and display-p3 must normalize identically");

    // 16-bit TIFF export via export_bytes produces valid little-endian TIFF header
    let tif16 = session
        .export_bytes(
            &src_bytes,
            &settings,
            &ExportFormatOptions {
                format: "tiff".into(),
                quality: 100,
                max_long_edge: 0,
                bit_depth: Some(16),
                hdr_output: None,
                color_space: Some("adobe_rgb".into()),
            },
        )
        .expect("export_bytes 16-bit tiff");
    assert!(tif16.starts_with(b"II\x2a\x00"));
    assert!(tif16.len() > 96 * 64 * 6);

    // Atomic export_full writes clean target without leaving leftover .tmp files
    let out_jpg = dir.path().join("atomic_out.jpg");
    session
        .export_full(
            img_path.to_str().unwrap(),
            &settings,
            &ExportFormatOptions {
                format: "jpeg".into(),
                quality: 90,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
            out_jpg.to_str().unwrap(),
        )
        .expect("atomic export_full");
    assert!(out_jpg.exists());
    for entry in std::fs::read_dir(dir.path()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(!name.contains(".tmp"), "leftover temp export file: {name}");
    }

    // Symlink target escape must be refused
    #[cfg(unix)]
    {
        let real_target = dir.path().join("real_target.jpg");
        std::fs::write(&real_target, b"original").unwrap();
        let sym_out = dir.path().join("symlink_out.jpg");
        std::os::unix::fs::symlink(&real_target, &sym_out).unwrap();
        let err = session.export_full(
            img_path.to_str().unwrap(),
            &settings,
            &ExportFormatOptions {
                format: "jpeg".into(),
                quality: 90,
                max_long_edge: 0,
                bit_depth: None,
                hdr_output: None,
                color_space: Some("srgb".into()),
            },
            sym_out.to_str().unwrap(),
        );
        assert!(err.is_err(), "export_full must refuse symlink overwrite");
        assert_eq!(std::fs::read(&real_target).unwrap(), b"original");
    }
}
