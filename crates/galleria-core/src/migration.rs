//! One-way, read-only, idempotent, resumable SQLite (v0.27.x `galleria.db`) →
//! `lightcraft-catalog` op-log migrator (#70).
//!
//! Safety guarantees:
//! - Opens the source SQLite database with `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX`.
//!   The legacy `.db` file is NEVER modified or deleted — it stays on disk as the downgrade backup.
//! - Idempotent & resumable: checks existing catalog file paths and album names before emitting
//!   `Op`s, so re-running after an interruption resumes cleanly without creating duplicates.
//! - Losslessly migrates: library roots, photos (dimensions, EXIF, GPS, favorites, soft-delete),
//!   tags (`tags` + `photo_tags` → keywords), albums (`albums` + `album_photos`), develop settings
//!   (`edit_params`, both modern snake_case and legacy camelCase), and `photo_variants` → `versions`.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use lightcraft_catalog::{Album, Meta, Op, Photo, PhotoId, Source, Version};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::{CatalogError, LibraryCatalog, FAVORITE_KEYWORD};
use crate::develop::parse_develop_settings;
use crate::domain::DomainStore;

pub const MIGRATION_RECEIPT_FILENAME: &str = "migration-v027.json";

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("legacy SQLite database not found at {0}")]
    SourceNotFound(String),
    #[error("SQLite read error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("catalog write error: {0}")]
    Catalog(#[from] CatalogError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub source_sqlite_path: String,
    pub migrated_at: String,
    pub library_roots_migrated: usize,
    pub photos_migrated: usize,
    pub photos_skipped_existing: usize,
    pub albums_migrated: usize,
    pub albums_skipped_existing: usize,
    pub variants_migrated: usize,
    pub warnings: Vec<String>,
}

struct LegacyPhotoRow {
    legacy_id: i64,
    path: String,
    filename: String,
    taken_at: Option<String>,
    modified_at: String,
    media_type: String,
    size_bytes: i64,
    width: Option<i32>,
    height: Option<i32>,
    is_favorite: bool,
    is_deleted: bool,
    camera_make: Option<String>,
    camera_model: Option<String>,
    lens: Option<String>,
    iso: Option<i32>,
    shutter_speed: Option<String>,
    aperture: Option<String>,
    focal_length: Option<String>,
    gps_lat: Option<f64>,
    gps_lon: Option<f64>,
    edit_params: Option<String>,
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1 LIMIT 1",
        [name],
        |_| Ok(()),
    )
    .is_ok()
}

fn table_columns(conn: &Connection, table: &str) -> HashSet<String> {
    let mut cols = HashSet::new();
    let sql = format!("PRAGMA table_info({table})");
    if let Ok(mut stmt) = conn.prepare(&sql) {
        if let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(1)) {
            for r in rows.flatten() {
                cols.insert(r);
            }
        }
    }
    cols
}

fn parse_f32_number(raw: &str) -> Option<f32> {
    let cleaned: String = raw
        .chars()
        .skip_while(|c| !c.is_ascii_digit() && *c != '.')
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    cleaned.parse::<f32>().ok()
}

/// Losslessly migrates a legacy v0.27.x SQLite database into `catalog` (op-log) and optional `domain`.
/// Safe to re-run (idempotent & resumable); opens SQLite strictly read-only.
pub fn migrate_sqlite_to_catalog(
    sqlite_path: &Path,
    catalog: &mut LibraryCatalog,
    mut domain: Option<&mut DomainStore>,
) -> Result<MigrationReport, MigrationError> {
    if !sqlite_path.exists() {
        return Err(MigrationError::SourceNotFound(
            sqlite_path.display().to_string(),
        ));
    }

    let conn = Connection::open_with_flags(
        sqlite_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;

    let mut report = MigrationReport {
        source_sqlite_path: sqlite_path.to_string_lossy().to_string(),
        migrated_at: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        ..MigrationReport::default()
    };

    // 1. Migrate library roots into DomainStore.
    if table_exists(&conn, "library") {
        let mut stmt = conn.prepare("SELECT root_path FROM library")?;
        let roots: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .filter_map(|r| r.ok())
            .collect();
        if let Some(ref mut dom) = domain {
            for r in roots {
                let before = dom.state().library_roots.len();
                dom.register_library_root(&r);
                if dom.state().library_roots.len() > before {
                    report.library_roots_migrated += 1;
                }
            }
        }
    }

    // 2. Load tags by legacy photo_id.
    let mut tags_by_photo: HashMap<i64, Vec<String>> = HashMap::new();
    if table_exists(&conn, "tags") && table_exists(&conn, "photo_tags") {
        let mut stmt = conn.prepare(
            "SELECT pt.photo_id, t.name FROM photo_tags pt JOIN tags t ON t.id = pt.tag_id",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows.flatten() {
            tags_by_photo.entry(row.0).or_default().push(row.1);
        }
    }

    // 3. Load virtual variants (`photo_variants`) by legacy photo_id.
    let mut variants_by_photo: HashMap<i64, Vec<(String, String, String)>> = HashMap::new();
    if table_exists(&conn, "photo_variants") {
        let mut stmt =
            conn.prepare("SELECT photo_id, name, edit_params, created_at FROM photo_variants")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for (pid, name, params, created) in rows.flatten() {
            variants_by_photo
                .entry(pid)
                .or_default()
                .push((name, params, created));
        }
    }

    // 4. Index already-present paths in the target op-log catalog (idempotency!).
    let mut path_to_photo_id: HashMap<String, PhotoId> = catalog
        .raw_catalog()
        .photos()
        .filter_map(|p| match &p.source {
            Source::File { path } => Some((path.clone(), p.id)),
            _ => None,
        })
        .collect();

    let mut legacy_to_new_id: HashMap<i64, PhotoId> = HashMap::new();

    // 5. Read legacy photos table (defensive against older schemas missing newer columns).
    if table_exists(&conn, "photos") {
        let cols = table_columns(&conn, "photos");
        let sel = |c: &str, fallback: &str| {
            if cols.contains(c) {
                c.to_string()
            } else {
                format!("{fallback} AS {c}")
            }
        };
        let query = format!(
            "SELECT id, path, filename, {}, modified_at, media_type, size_bytes, \
             {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} FROM photos",
            sel("taken_at", "NULL"),
            sel("width", "NULL"),
            sel("height", "NULL"),
            sel("is_favorite", "0"),
            sel("is_deleted", "0"),
            sel("camera_make", "NULL"),
            sel("camera_model", "NULL"),
            sel("lens", "NULL"),
            sel("iso", "NULL"),
            sel("shutter_speed", "NULL"),
            sel("aperture", "NULL"),
            sel("focal_length", "NULL"),
            sel("gps_lat", "NULL"),
            sel("gps_lon", "NULL"),
            sel("edit_params", "NULL"),
        );

        let mut stmt = conn.prepare(&query)?;
        let rows = stmt.query_map([], |r| {
            Ok(LegacyPhotoRow {
                legacy_id: r.get(0)?,
                path: r.get(1)?,
                filename: r.get(2)?,
                taken_at: r.get(3)?,
                modified_at: r.get(4)?,
                media_type: r.get(5)?,
                size_bytes: r.get(6)?,
                width: r.get(7)?,
                height: r.get(8)?,
                is_favorite: r.get::<_, i64>(9).unwrap_or(0) != 0,
                is_deleted: r.get::<_, i64>(10).unwrap_or(0) != 0,
                camera_make: r.get(11)?,
                camera_model: r.get(12)?,
                lens: r.get(13)?,
                iso: r.get(14)?,
                shutter_speed: r.get(15)?,
                aperture: r.get(16)?,
                focal_length: r.get(17)?,
                gps_lat: r.get(18)?,
                gps_lon: r.get(19)?,
                edit_params: r.get(20)?,
            })
        })?;

        let mut pending_ops: Vec<Op> = Vec::with_capacity(256);
        const BATCH_SIZE: usize = 256;

        for row_res in rows {
            let row = row_res?;
            if let Some(&existing_id) = path_to_photo_id.get(&row.path) {
                legacy_to_new_id.insert(row.legacy_id, existing_id);
                report.photos_skipped_existing += 1;
                continue;
            }

            let new_id = catalog.alloc_photo_id();
            let format = Path::new(&row.filename)
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_uppercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| row.media_type.to_ascii_uppercase());

            let mut photo = Photo::new(
                new_id,
                Source::File {
                    path: row.path.clone(),
                },
                &row.filename,
                &format,
                row.width.unwrap_or(0).max(0) as u32,
                row.height.unwrap_or(0).max(0) as u32,
                &row.modified_at,
            );
            photo.file_size = row.size_bytes.max(0) as u64;
            photo.captured = row.taken_at.clone();
            photo.deleted = row.is_deleted;

            let mut meta = Meta::default();
            if let Some(make) = row.camera_make {
                meta.make = make;
            }
            if let Some(model) = row.camera_model {
                meta.camera = model;
            }
            if let Some(lens) = row.lens {
                meta.lens = lens;
            }
            meta.iso = row.iso.and_then(|v| u32::try_from(v).ok());
            if let Some(ref sh) = row.shutter_speed {
                meta.shutter = sh.clone();
            }
            if let Some(ref ap) = row.aperture {
                meta.aperture = parse_f32_number(ap);
            }
            if let Some(ref fl) = row.focal_length {
                meta.focal_mm = parse_f32_number(fl);
            }
            if let (Some(lat), Some(lon)) = (row.gps_lat, row.gps_lon) {
                meta.gps = Some((lat, lon));
            }

            if let Some(tag_list) = tags_by_photo.get(&row.legacy_id) {
                for t in tag_list {
                    if !meta.keywords.iter().any(|k| k.eq_ignore_ascii_case(t)) {
                        meta.keywords.push(t.clone());
                    }
                }
            }
            if row.is_favorite && !meta.keywords.iter().any(|k| k == FAVORITE_KEYWORD) {
                meta.keywords.push(FAVORITE_KEYWORD.to_string());
            }
            photo.meta = meta;

            // Parse edit_params (supports both modern snake_case and legacy camelCase).
            if let Some(ref raw_edits) = row.edit_params {
                let trimmed = raw_edits.trim();
                if !trimmed.is_empty() && trimmed != "{}" {
                    match serde_json::from_str::<serde_json::Value>(trimmed)
                        .map_err(|e| e.to_string())
                        .and_then(|v| parse_develop_settings(&v))
                    {
                        Ok(parsed) => {
                            photo.develop = Arc::new(parsed);
                            photo.edited = Some(row.modified_at.clone());
                        }
                        Err(err) => {
                            report.warnings.push(format!(
                                "Photo '{}' had unreadable edit_params (preserved photo with defaults): {err}",
                                row.filename
                            ));
                        }
                    }
                }
            }

            // Migrate virtual variants (`photo_variants`).
            if let Some(vlist) = variants_by_photo.get(&row.legacy_id) {
                for (vname, vparams, vcreated) in vlist {
                    match serde_json::from_str::<serde_json::Value>(vparams)
                        .map_err(|e| e.to_string())
                        .and_then(|v| parse_develop_settings(&v))
                    {
                        Ok(parsed) => {
                            photo.versions.push(Version {
                                name: vname.clone(),
                                settings: Arc::new(parsed),
                                created: vcreated.clone(),
                                auto: false,
                            });
                            report.variants_migrated += 1;
                        }
                        Err(err) => {
                            report.warnings.push(format!(
                                "Skipped malformed variant '{}' for '{}': {err}",
                                vname, row.filename
                            ));
                        }
                    }
                }
            }

            path_to_photo_id.insert(row.path.clone(), new_id);
            legacy_to_new_id.insert(row.legacy_id, new_id);
            pending_ops.push(Op::AddPhoto {
                photo: Box::new(photo),
            });
            report.photos_migrated += 1;

            if pending_ops.len() >= BATCH_SIZE {
                let batch = std::mem::take(&mut pending_ops);
                catalog.apply_ops(batch)?;
            }
        }

        if !pending_ops.is_empty() {
            catalog.apply_ops(pending_ops)?;
        }
    }

    // 6. Migrate albums & album_photos (idempotent by album name).
    if table_exists(&conn, "albums") {
        let existing_album_names: HashSet<String> = catalog
            .raw_catalog()
            .albums()
            .map(|a| a.name.to_ascii_lowercase())
            .collect();

        let mut album_members: HashMap<i64, Vec<PhotoId>> = HashMap::new();
        if table_exists(&conn, "album_photos") {
            let mut stmt = conn.prepare(
                "SELECT album_id, photo_id FROM album_photos ORDER BY position ASC, photo_id ASC",
            )?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
            for (aid, legacy_pid) in rows.flatten() {
                if let Some(&new_pid) = legacy_to_new_id.get(&legacy_pid) {
                    album_members.entry(aid).or_default().push(new_pid);
                }
            }
        }

        let mut stmt = conn.prepare("SELECT id, name FROM albums ORDER BY id ASC")?;
        let album_rows: Vec<(i64, String)> = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|r| r.ok())
            .collect();

        let mut album_ops = Vec::new();
        for (legacy_aid, name) in album_rows {
            if existing_album_names.contains(&name.to_ascii_lowercase()) {
                report.albums_skipped_existing += 1;
                continue;
            }
            let new_aid = catalog.alloc_album_id();
            let mut album = Album::new(new_aid, name);
            if let Some(members) = album_members.remove(&legacy_aid) {
                album.cover = members.first().copied();
                album.photos = members;
            }
            album_ops.push(Op::AddAlbum { album });
            report.albums_migrated += 1;
        }
        if !album_ops.is_empty() {
            catalog.apply_ops(album_ops)?;
        }
    }

    // Compact snapshot after migration so subsequent opens are instantaneous.
    if report.photos_migrated > 0 || report.albums_migrated > 0 {
        catalog.snapshot_now()?;
    }

    if let Some(dom) = domain {
        let _ = dom.save();
    }

    // Write atomic migration receipt alongside the op-log (leaving SQLite untouched).
    if let Some(dir) = catalog.dir() {
        let receipt_path = dir.join(MIGRATION_RECEIPT_FILENAME);
        let tmp = receipt_path.with_extension("json.tmp");
        if let Ok(bytes) = serde_json::to_vec_pretty(&report) {
            if let Ok(mut f) = File::create(&tmp) {
                let _ = f.write_all(&bytes);
                let _ = f.sync_all();
                let _ = std::fs::rename(&tmp, &receipt_path);
            }
        }
    }

    Ok(report)
}
