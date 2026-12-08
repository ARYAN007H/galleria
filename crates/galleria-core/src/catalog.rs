//! Op-log catalogue engine built directly on `lightcraft-catalog` (#70).
//!
//! Architectural guarantees:
//! - `catalog.snap` + `catalog.log` are the ONLY authoritative store for photos, albums,
//!   keywords/tags, ratings, flags, develop settings, versions, and history.
//! - Single-writer safety enforced by `catalog.lock` (`lightcraft_catalog::LibraryLock`).
//! - Every state mutation flows through `lightcraft_catalog::Op`s; `Catalog::apply` yields
//!   exact inverse ops that power catalog-level undo/redo.
//! - Explicit snapshot policy bounds replay cost (`SNAPSHOT_LOG_RECORD_THRESHOLD` /
//!   `SNAPSHOT_LOG_BYTES_THRESHOLD`) with background snapshot support.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::Utc;
use lightcraft_catalog::{
    Album, AlbumId, Catalog, ColorLabel, DateGroup, Filter, Flag, FsStore, Journal, LibraryLock,
    LoadReport, MediaKind, MemStore, Meta, Op, Photo, PhotoId, RatingOp, Sort, SortKey, Source,
    Version,
};
use lightcraft_develop::DevelopSettings;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use walkdir::WalkDir;

use crate::develop::parse_develop_settings;
use crate::domain::{ChronicleBucket, GearAnalytics, GeoCluster};

/// Reserved keyword representing Galleria's favorite heart without colliding with `Flag::Pick`.
pub const FAVORITE_KEYWORD: &str = "galleria:favorite";

/// Trigger a snapshot once the op-log accumulates this many records since the last snapshot.
pub const SNAPSHOT_LOG_RECORD_THRESHOLD: u64 = 500;

/// Trigger a snapshot once the op-log grows past 2 MiB since the last snapshot.
pub const SNAPSHOT_LOG_BYTES_THRESHOLD: u64 = 2 * 1024 * 1024;

/// Maximum depth of the in-memory catalog undo/redo stacks.
pub const MAX_UNDO_DEPTH: usize = 100;

/// Supported image & RAW extensions for folder import.
pub const SUPPORTED_IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "tif", "tiff", "avif", "heic", "heif", "jxl", "bmp", "gif",
    "dng", "cr2", "cr3", "nef", "nrw", "arw", "raf", "orf", "rw2", "pef", "srw", "x3f", "3fr",
    "iiq", "rwl",
];

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("library is locked by another Galleria process: {0}")]
    Locked(String),
    #[error("library format is newer than this version of Galleria (refused untouched): {0}")]
    NewerFormat(String),
    #[error("photo {0} not found")]
    PhotoNotFound(u64),
    #[error("album {0} not found")]
    AlbumNotFound(u64),
    #[error("invalid develop settings: {0}")]
    InvalidDevelopSettings(String),
    #[error("catalog engine error: {0}")]
    Engine(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Galleria-owned summary view model for grid/filmstrip/board displays.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhotoSummary {
    pub id: u64,
    pub path: String,
    pub filename: String,
    pub folder_rel: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub captured: Option<String>,
    pub imported: String,
    pub rating: u8,
    pub flag: String,
    pub label: Option<String>,
    pub is_favorite: bool,
    pub is_deleted: bool,
    pub has_edits: bool,
    pub tags: Vec<String>,
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub iso: Option<u32>,
    pub aperture: Option<f32>,
    pub shutter: Option<String>,
    pub focal_mm: Option<f32>,
    pub gps: Option<(f64, f64)>,
}

/// Detailed photo record including serialized `DevelopSettings` JSON and virtual variants.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoDetail {
    pub summary: PhotoSummary,
    pub title: String,
    pub caption: String,
    pub location: String,
    pub develop: serde_json::Value,
    pub versions: Vec<PhotoVariantSummary>,
    pub album_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PhotoVariantSummary {
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub id: u64,
    pub name: String,
    pub photo_count: usize,
    pub cover_photo_id: Option<u64>,
    pub is_smart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TagSummary {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryQuery {
    pub text: Option<String>,
    pub min_rating: Option<u8>,
    pub flag: Option<String>,
    pub favorites_only: bool,
    pub edited_only: bool,
    pub album_id: Option<u64>,
    pub tag: Option<String>,
    pub include_deleted: bool,
    pub deleted_only: bool,
    pub date_prefix: Option<String>,
    pub camera: Option<String>,
    pub lens: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LibrarySortField {
    #[default]
    CaptureDate,
    ImportDate,
    EditDate,
    FileName,
    Rating,
    FileSize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySort {
    pub field: LibrarySortField,
    pub ascending: bool,
}

impl Default for LibrarySort {
    fn default() -> Self {
        Self {
            field: LibrarySortField::CaptureDate,
            ascending: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub scanned: usize,
    pub imported: usize,
    pub skipped: usize,
    pub current_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub scanned: usize,
    pub imported: usize,
    pub skipped_existing: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total_photos: usize,
    pub active_photos: usize,
    pub deleted_photos: usize,
    pub favorite_photos: usize,
    pub album_count: usize,
    pub journal_seq: u64,
    pub snapshot_seq: u64,
    pub log_records: u64,
    pub log_bytes: u64,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Op-log backed Galleria catalogue holding the single-writer lock, journal, and undo/redo history.
pub struct LibraryCatalog {
    dir: Option<PathBuf>,
    _lock: Option<LibraryLock>,
    journal: Journal,
    catalog: Catalog,
    load_report: LoadReport,
    undo_stack: Vec<Vec<Op>>,
    redo_stack: Vec<Vec<Op>>,
}

impl LibraryCatalog {
    /// Open or create a persistent op-log library directory (`catalog.lock`, `catalog.snap`, `catalog.log`).
    pub fn open_dir(dir: &Path) -> Result<Self, CatalogError> {
        std::fs::create_dir_all(dir)?;
        let lock = LibraryLock::acquire(dir, "galleria")
            .map_err(|e| CatalogError::Locked(e.to_string()))?;
        let store = FsStore::open(dir)?;
        let (journal, catalog, load_report) = Journal::open(Box::new(store)).map_err(|e| {
            let msg = e.to_string();
            if msg.to_ascii_lowercase().contains("newer") {
                CatalogError::NewerFormat(msg)
            } else {
                CatalogError::Engine(msg)
            }
        })?;
        Ok(Self {
            dir: Some(dir.to_path_buf()),
            _lock: Some(lock),
            journal,
            catalog,
            load_report,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    /// Open an ephemeral in-memory op-log library (for tests or transient sessions).
    pub fn open_in_memory() -> Result<Self, CatalogError> {
        let store = MemStore::new();
        let (journal, catalog, load_report) =
            Journal::open(Box::new(store)).map_err(|e| CatalogError::Engine(e.to_string()))?;
        Ok(Self {
            dir: None,
            _lock: None,
            journal,
            catalog,
            load_report,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn load_report(&self) -> &LoadReport {
        &self.load_report
    }

    pub fn raw_catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Allocates the next monotonically increasing `PhotoId`.
    pub fn alloc_photo_id(&mut self) -> PhotoId {
        self.catalog.alloc_photo_id()
    }

    /// Allocates the next monotonically increasing `AlbumId`.
    pub fn alloc_album_id(&mut self) -> AlbumId {
        self.catalog.alloc_album_id()
    }

    /// Applies a batch of `Op`s as one atomic journal transaction, recording the exact inverse
    /// batch on the undo stack. If any op fails, previously applied ops in the batch are rolled
    /// back in-memory before returning an error (nothing is appended to the journal).
    pub fn apply_ops(&mut self, ops: Vec<Op>) -> Result<(), CatalogError> {
        if ops.is_empty() {
            return Ok(());
        }
        let mut inverses = Vec::with_capacity(ops.len());
        for op in ops.iter().cloned() {
            match self.catalog.apply(op) {
                Ok(inv) => inverses.push(inv),
                Err(err) => {
                    // Roll back partial batch in reverse order.
                    for inv in inverses.into_iter().rev() {
                        let _ = self.catalog.apply(inv);
                    }
                    return Err(CatalogError::Engine(err.to_string()));
                }
            }
        }

        // Persist as one atomic journal append (fsynced before return).
        let journal_ops = if ops.len() == 1 {
            ops
        } else {
            vec![Op::Batch { ops }]
        };
        if let Err(err) = self.journal.append(&journal_ops) {
            for inv in inverses.into_iter().rev() {
                let _ = self.catalog.apply(inv);
            }
            return Err(CatalogError::Engine(err.to_string()));
        }

        inverses.reverse();
        self.undo_stack.push(inverses);
        if self.undo_stack.len() > MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();

        self.maybe_snapshot()?;
        Ok(())
    }

    /// Undoes the most recent catalog mutation batch via its inverse `Op`s, appending the
    /// undo ops to the linear journal so replay remains deterministic.
    pub fn undo(&mut self) -> Result<bool, CatalogError> {
        let Some(inv_batch) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let mut redo_inverses = Vec::with_capacity(inv_batch.len());
        for op in inv_batch.iter().cloned() {
            let redo_op = self
                .catalog
                .apply(op)
                .map_err(|e| CatalogError::Engine(e.to_string()))?;
            redo_inverses.push(redo_op);
        }
        let journal_ops = if inv_batch.len() == 1 {
            inv_batch
        } else {
            vec![Op::Batch { ops: inv_batch }]
        };
        self.journal
            .append(&journal_ops)
            .map_err(|e| CatalogError::Engine(e.to_string()))?;
        redo_inverses.reverse();
        self.redo_stack.push(redo_inverses);
        Ok(true)
    }

    /// Redoes the most recently undone catalog mutation batch.
    pub fn redo(&mut self) -> Result<bool, CatalogError> {
        let Some(redo_batch) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let mut undo_inverses = Vec::with_capacity(redo_batch.len());
        for op in redo_batch.iter().cloned() {
            let undo_op = self
                .catalog
                .apply(op)
                .map_err(|e| CatalogError::Engine(e.to_string()))?;
            undo_inverses.push(undo_op);
        }
        let journal_ops = if redo_batch.len() == 1 {
            redo_batch
        } else {
            vec![Op::Batch { ops: redo_batch }]
        };
        self.journal
            .append(&journal_ops)
            .map_err(|e| CatalogError::Engine(e.to_string()))?;
        undo_inverses.reverse();
        self.undo_stack.push(undo_inverses);
        Ok(true)
    }

    /// Explicit snapshot policy: compacts `catalog.log` into `catalog.snap` once thresholds pass.
    pub fn maybe_snapshot(&mut self) -> Result<bool, CatalogError> {
        if self.journal.log_records() >= SNAPSHOT_LOG_RECORD_THRESHOLD
            || self.journal.log_bytes() >= SNAPSHOT_LOG_BYTES_THRESHOLD
            || self.journal.wants_snapshot()
        {
            self.snapshot_now()?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn snapshot_now(&mut self) -> Result<(), CatalogError> {
        self.journal
            .snapshot(&self.catalog)
            .map_err(|e| CatalogError::Engine(e.to_string()))
    }

    pub fn snapshot_in_background(&mut self) -> Result<(), CatalogError> {
        self.journal
            .snapshot_in_background(&self.catalog)
            .map_err(|e| CatalogError::Engine(e.to_string()))
    }

    pub fn poll_snapshot(&mut self) -> Result<bool, CatalogError> {
        self.journal
            .poll()
            .map_err(|e| CatalogError::Engine(e.to_string()))
    }

    pub fn wait_snapshot(&mut self) -> Result<(), CatalogError> {
        self.journal
            .wait()
            .map_err(|e| CatalogError::Engine(e.to_string()))
    }

    pub fn stats(&self) -> LibraryStats {
        let total = self.catalog.len();
        let mut deleted = 0usize;
        let mut favorites = 0usize;
        for p in self.catalog.photos() {
            if p.deleted {
                deleted += 1;
            }
            if is_favorite_photo(p) {
                favorites += 1;
            }
        }
        LibraryStats {
            total_photos: total,
            active_photos: total.saturating_sub(deleted),
            deleted_photos: deleted,
            favorite_photos: favorites,
            album_count: self.catalog.albums().count(),
            journal_seq: self.journal.seq(),
            snapshot_seq: self.journal.snapshot_seq(),
            log_records: self.journal.log_records(),
            log_bytes: self.journal.log_bytes(),
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
        }
    }

    // ── Querying & Inspection ─────────────────────────────────────────────────

    pub fn query_photos(&self, q: &LibraryQuery, sort: LibrarySort) -> Vec<PhotoSummary> {
        let mut filter = Filter::default();
        if let Some(ref txt) = q.text {
            filter.text = txt.trim().to_string();
        }
        if let Some(min_r) = q.min_rating {
            filter.rating = min_r.min(5);
            filter.rating_op = RatingOp::AtLeast;
        }
        if let Some(ref flag_str) = q.flag {
            filter.flag = Flag::parse(flag_str);
        }
        if q.edited_only {
            filter.edited = Some(true);
        }
        if let Some(aid) = q.album_id {
            filter.album = Some(AlbumId(aid));
        }
        if let Some(ref tag) = q.tag {
            filter.keyword = Some(tag.clone());
        } else if q.favorites_only {
            filter.keyword = Some(FAVORITE_KEYWORD.to_string());
        }
        filter.deleted = q.deleted_only;
        filter.date = q.date_prefix.clone();
        filter.camera = q.camera.clone();
        filter.lens = q.lens.clone();

        let lc_sort = Sort {
            key: match sort.field {
                LibrarySortField::CaptureDate => SortKey::CaptureDate,
                LibrarySortField::ImportDate => SortKey::ImportDate,
                LibrarySortField::EditDate => SortKey::EditDate,
                LibrarySortField::FileName => SortKey::FileName,
                LibrarySortField::Rating => SortKey::Rating,
                LibrarySortField::FileSize => SortKey::FileSize,
            },
            ascending: sort.ascending,
            ..Sort::default()
        };

        let mut ids = self.catalog.query(&filter, &lc_sort);
        if q.include_deleted && !q.deleted_only {
            let mut deleted_filter = filter.clone();
            deleted_filter.deleted = true;
            let del_ids = self.catalog.query(&deleted_filter, &lc_sort);
            let mut seen: HashSet<PhotoId> = ids.iter().copied().collect();
            for id in del_ids {
                if seen.insert(id) {
                    ids.push(id);
                }
            }
        }

        ids.into_iter()
            .filter_map(|id| self.catalog.photo(id))
            .filter(|p| {
                if q.favorites_only && !is_favorite_photo(p) {
                    return false;
                }
                true
            })
            .map(|p| photo_to_summary(p))
            .collect()
    }

    pub fn get_photo(&self, id: u64) -> Option<PhotoDetail> {
        let pid = PhotoId(id);
        let p = self.catalog.photo(pid)?;
        let summary = photo_to_summary(p);
        let develop = serde_json::to_value(&*p.develop).unwrap_or_else(|_| serde_json::json!({}));
        let versions = p
            .versions
            .iter()
            .map(|v| PhotoVariantSummary {
                name: v.name.clone(),
                created_at: v.created.clone(),
            })
            .collect();
        let album_ids = self
            .catalog
            .albums_of(pid)
            .into_iter()
            .map(|a| a.0)
            .collect();
        Some(PhotoDetail {
            summary,
            title: p.meta.title.clone(),
            caption: p.meta.caption.clone(),
            location: p.meta.location.clone(),
            develop,
            versions,
            album_ids,
        })
    }

    pub fn find_photo_id_by_path(&self, path: &str) -> Option<u64> {
        self.catalog.photos().find_map(|p| match &p.source {
            Source::File { path: sp } if sp == path => Some(p.id.0),
            _ => None,
        })
    }

    pub fn albums(&self) -> Vec<AlbumSummary> {
        let mut out: Vec<AlbumSummary> = self
            .catalog
            .albums()
            .filter(|a| !a.folder)
            .map(|a| AlbumSummary {
                id: a.id.0,
                name: a.name.clone(),
                photo_count: self.catalog.album_count(a.id),
                cover_photo_id: a.cover.map(|c| c.0).or_else(|| a.photos.first().map(|p| p.0)),
                is_smart: a.is_smart(),
            })
            .collect();
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    pub fn tags(&self) -> Vec<TagSummary> {
        self.catalog
            .keywords()
            .into_iter()
            .filter(|(k, _)| k != FAVORITE_KEYWORD)
            .map(|(name, count)| TagSummary { name, count })
            .collect()
    }

    pub fn date_groups(&self) -> Vec<DateGroup> {
        self.catalog.date_groups()
    }

    pub fn chronicle_buckets(&self) -> Vec<ChronicleBucket> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for p in self.catalog.photos() {
            if p.deleted {
                continue;
            }
            let src = p.captured.as_deref().unwrap_or(&p.imported);
            if let Some(ym) = extract_year_month(src) {
                *counts.entry(ym).or_insert(0) += 1;
            }
        }
        counts
            .into_iter()
            .map(|(month_key, count)| ChronicleBucket { month_key, count })
            .collect()
    }

    pub fn gear_analytics(&self) -> GearAnalytics {
        let mut total = 0usize;
        let mut edited = 0usize;
        let mut cameras: HashMap<String, usize> = HashMap::new();
        let mut lenses: HashMap<String, usize> = HashMap::new();
        for p in self.catalog.photos() {
            if p.deleted {
                continue;
            }
            total += 1;
            if p.edited.is_some() {
                edited += 1;
            }
            if let Some(cam) = p.meta.camera_name() {
                *cameras.entry(cam).or_insert(0) += 1;
            }
            let lens = p.meta.lens.trim();
            if !lens.is_empty() {
                *lenses.entry(lens.to_string()).or_insert(0) += 1;
            }
        }
        let mut cam_vec: Vec<(String, usize)> = cameras.into_iter().collect();
        cam_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut lens_vec: Vec<(String, usize)> = lenses.into_iter().collect();
        lens_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        GearAnalytics {
            total_photos: total,
            edited_photos: edited,
            cameras: cam_vec,
            lenses: lens_vec,
        }
    }

    pub fn geo_clusters(&self) -> Vec<GeoCluster> {
        // Bucket coordinates to ~0.15 deg grid cells (~15 km) for clean Atlas clustering.
        let mut buckets: HashMap<(i32, i32), (f64, f64, Vec<u64>, String)> = HashMap::new();
        for p in self.catalog.photos() {
            if p.deleted {
                continue;
            }
            let Some((lat, lon)) = p.meta.gps else {
                continue;
            };
            let key = ((lat / 0.15).round() as i32, (lon / 0.15).round() as i32);
            let entry = buckets.entry(key).or_insert_with(|| {
                let lbl = if !p.meta.city.is_empty() {
                    p.meta.city.clone()
                } else if !p.meta.location.is_empty() {
                    p.meta.location.clone()
                } else {
                    format!("{lat:.2}, {lon:.2}")
                };
                (0.0, 0.0, Vec::new(), lbl)
            });
            entry.0 += lat;
            entry.1 += lon;
            entry.2.push(p.id.0);
        }
        buckets
            .into_values()
            .map(|(sum_lat, sum_lon, photo_ids, label)| {
                let n = photo_ids.len().max(1) as f64;
                GeoCluster {
                    lat: sum_lat / n,
                    lon: sum_lon / n,
                    photo_ids,
                    label,
                }
            })
            .collect()
    }

    // ── Mutations (all Op-logged & undoable) ──────────────────────────────────

    pub fn add_photo(&mut self, photo: Photo) -> Result<u64, CatalogError> {
        let id = photo.id.0;
        self.apply_ops(vec![Op::AddPhoto {
            photo: Box::new(photo),
        }])?;
        Ok(id)
    }

    pub fn set_rating(&mut self, photo_id: u64, rating: u8) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        if self.catalog.photo(pid).is_none() {
            return Err(CatalogError::PhotoNotFound(photo_id));
        }
        self.apply_ops(vec![Op::SetRating {
            id: pid,
            rating: rating.min(5),
        }])
    }

    pub fn set_flag(&mut self, photo_id: u64, flag: Flag) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        if self.catalog.photo(pid).is_none() {
            return Err(CatalogError::PhotoNotFound(photo_id));
        }
        self.apply_ops(vec![Op::SetFlag { id: pid, flag }])
    }

    pub fn set_color_label(
        &mut self,
        photo_id: u64,
        label: Option<ColorLabel>,
    ) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        if self.catalog.photo(pid).is_none() {
            return Err(CatalogError::PhotoNotFound(photo_id));
        }
        self.apply_ops(vec![Op::SetLabel { id: pid, label }])
    }

    pub fn toggle_favorite(&mut self, photo_id: u64) -> Result<bool, CatalogError> {
        let pid = PhotoId(photo_id);
        let photo = self
            .catalog
            .photo(pid)
            .ok_or(CatalogError::PhotoNotFound(photo_id))?;
        let mut meta = photo.meta.clone();
        let now_fav = if let Some(idx) = meta
            .keywords
            .iter()
            .position(|k| k == FAVORITE_KEYWORD)
        {
            meta.keywords.remove(idx);
            false
        } else {
            meta.keywords.push(FAVORITE_KEYWORD.to_string());
            true
        };
        self.apply_ops(vec![Op::SetMeta {
            id: pid,
            meta: Box::new(meta),
        }])?;
        Ok(now_fav)
    }

    pub fn add_tag(&mut self, photo_ids: &[u64], tag: &str) -> Result<(), CatalogError> {
        let clean = tag.trim();
        if clean.is_empty() || clean == FAVORITE_KEYWORD {
            return Ok(());
        }
        let mut ops = Vec::new();
        for &id in photo_ids {
            let pid = PhotoId(id);
            if let Some(p) = self.catalog.photo(pid) {
                if !p.meta.keywords.iter().any(|k| k.eq_ignore_ascii_case(clean)) {
                    let mut meta = p.meta.clone();
                    meta.keywords.push(clean.to_string());
                    ops.push(Op::SetMeta {
                        id: pid,
                        meta: Box::new(meta),
                    });
                }
            }
        }
        self.apply_ops(ops)
    }

    pub fn remove_tag(&mut self, photo_ids: &[u64], tag: &str) -> Result<(), CatalogError> {
        let clean = tag.trim();
        let mut ops = Vec::new();
        for &id in photo_ids {
            let pid = PhotoId(id);
            if let Some(p) = self.catalog.photo(pid) {
                if p.meta.keywords.iter().any(|k| k.eq_ignore_ascii_case(clean)) {
                    let mut meta = p.meta.clone();
                    meta.keywords.retain(|k| !k.eq_ignore_ascii_case(clean));
                    ops.push(Op::SetMeta {
                        id: pid,
                        meta: Box::new(meta),
                    });
                }
            }
        }
        self.apply_ops(ops)
    }

    pub fn soft_delete(&mut self, photo_ids: &[u64]) -> Result<(), CatalogError> {
        let ops: Vec<Op> = photo_ids
            .iter()
            .filter_map(|&id| {
                let pid = PhotoId(id);
                self.catalog.photo(pid).map(|_| Op::SetDeleted {
                    id: pid,
                    deleted: true,
                })
            })
            .collect();
        self.apply_ops(ops)
    }

    pub fn restore_photos(&mut self, photo_ids: &[u64]) -> Result<(), CatalogError> {
        let ops: Vec<Op> = photo_ids
            .iter()
            .filter_map(|&id| {
                let pid = PhotoId(id);
                self.catalog.photo(pid).map(|_| Op::SetDeleted {
                    id: pid,
                    deleted: false,
                })
            })
            .collect();
        self.apply_ops(ops)
    }

    pub fn set_develop_settings(
        &mut self,
        photo_id: u64,
        settings_json: &serde_json::Value,
        label: impl Into<String>,
    ) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        if self.catalog.photo(pid).is_none() {
            return Err(CatalogError::PhotoNotFound(photo_id));
        }
        let parsed = parse_develop_settings(settings_json)
            .map_err(CatalogError::InvalidDevelopSettings)?;
        let now = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        self.apply_ops(vec![Op::SetDevelop {
            id: pid,
            settings: Arc::new(parsed),
            label: label.into(),
            edited: Some(now),
        }])
    }

    pub fn add_variant(
        &mut self,
        photo_id: u64,
        name: impl Into<String>,
        settings_json: &serde_json::Value,
    ) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        let photo = self
            .catalog
            .photo(pid)
            .ok_or(CatalogError::PhotoNotFound(photo_id))?;
        let parsed = parse_develop_settings(settings_json)
            .map_err(CatalogError::InvalidDevelopSettings)?;
        let mut versions = photo.versions.clone();
        versions.push(Version {
            name: name.into(),
            settings: Arc::new(parsed),
            created: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            auto: false,
        });
        self.apply_ops(vec![Op::SetVersions { id: pid, versions }])
    }

    pub fn apply_variant(
        &mut self,
        photo_id: u64,
        variant_idx: usize,
    ) -> Result<(), CatalogError> {
        let pid = PhotoId(photo_id);
        let photo = self
            .catalog
            .photo(pid)
            .ok_or(CatalogError::PhotoNotFound(photo_id))?;
        let ver = photo
            .versions
            .get(variant_idx)
            .ok_or_else(|| CatalogError::InvalidDevelopSettings("Variant index out of bounds".into()))?;
        let settings = Arc::clone(&ver.settings);
        let label = format!("Apply Variant: {}", ver.name);
        let now = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        self.apply_ops(vec![Op::SetDevelop {
            id: pid,
            settings,
            label,
            edited: Some(now),
        }])
    }

    // ── Albums ────────────────────────────────────────────────────────────────

    pub fn create_album(&mut self, name: impl Into<String>) -> Result<u64, CatalogError> {
        let id = self.catalog.alloc_album_id();
        let album = Album::new(id, name);
        self.apply_ops(vec![Op::AddAlbum { album }])?;
        Ok(id.0)
    }

    pub fn rename_album(&mut self, album_id: u64, name: impl Into<String>) -> Result<(), CatalogError> {
        let aid = AlbumId(album_id);
        if self.catalog.album(aid).is_none() {
            return Err(CatalogError::AlbumNotFound(album_id));
        }
        self.apply_ops(vec![Op::RenameAlbum {
            id: aid,
            name: name.into(),
        }])
    }

    pub fn delete_album(&mut self, album_id: u64) -> Result<(), CatalogError> {
        let aid = AlbumId(album_id);
        if self.catalog.album(aid).is_none() {
            return Err(CatalogError::AlbumNotFound(album_id));
        }
        self.apply_ops(vec![Op::RemoveAlbum { id: aid }])
    }

    pub fn add_photos_to_album(
        &mut self,
        album_id: u64,
        photo_ids: &[u64],
    ) -> Result<(), CatalogError> {
        let aid = AlbumId(album_id);
        let album = self
            .catalog
            .album(aid)
            .ok_or(CatalogError::AlbumNotFound(album_id))?;
        let mut photos = album.photos.clone();
        let existing: HashSet<PhotoId> = photos.iter().copied().collect();
        for &pid in photo_ids {
            let p = PhotoId(pid);
            if self.catalog.photo(p).is_some() && !existing.contains(&p) {
                photos.push(p);
            }
        }
        self.apply_ops(vec![Op::SetAlbumPhotos { id: aid, photos }])
    }

    pub fn remove_photos_from_album(
        &mut self,
        album_id: u64,
        photo_ids: &[u64],
    ) -> Result<(), CatalogError> {
        let aid = AlbumId(album_id);
        let album = self
            .catalog
            .album(aid)
            .ok_or(CatalogError::AlbumNotFound(album_id))?;
        let remove: HashSet<PhotoId> = photo_ids.iter().copied().map(PhotoId).collect();
        let photos: Vec<PhotoId> = album
            .photos
            .iter()
            .copied()
            .filter(|p| !remove.contains(p))
            .collect();
        self.apply_ops(vec![Op::SetAlbumPhotos { id: aid, photos }])
    }

    // ── Folder Import (Progress + Cancellation, 10k+ ready) ───────────────────

    /// Recursively imports supported photographs under `root` in chunked op-log transactions.
    /// Reports live progress via `on_progress` and stops cleanly if `cancel` becomes `true`.
    pub fn import_folder<F>(
        &mut self,
        root: &Path,
        cancel: &AtomicBool,
        mut on_progress: F,
    ) -> Result<ImportReport, CatalogError>
    where
        F: FnMut(&ImportProgress),
    {
        let mut report = ImportReport::default();
        if !root.exists() {
            return Err(CatalogError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("import folder not found: {}", root.display()),
            )));
        }

        let existing_paths: HashSet<String> = self
            .catalog
            .photos()
            .filter_map(|p| match &p.source {
                Source::File { path } => Some(path.clone()),
                _ => None,
            })
            .collect();

        let now_iso = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let mut pending_ops: Vec<Op> = Vec::with_capacity(128);
        const BATCH_SIZE: usize = 128;

        for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
            if cancel.load(Ordering::Relaxed) {
                report.cancelled = true;
                break;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(ext) = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
            else {
                continue;
            };
            if !SUPPORTED_IMAGE_EXTENSIONS.contains(&ext.as_str()) {
                continue;
            }

            report.scanned += 1;
            let path_str = path.to_string_lossy().to_string();
            if existing_paths.contains(&path_str) {
                report.skipped_existing += 1;
                if report.scanned % 50 == 0 {
                    on_progress(&ImportProgress {
                        scanned: report.scanned,
                        imported: report.imported,
                        skipped: report.skipped_existing,
                        current_file: path_str,
                    });
                }
                continue;
            }

            match probe_photo_from_path(
                self.catalog.alloc_photo_id(),
                path,
                &ext,
                &now_iso,
            ) {
                Ok(photo) => {
                    pending_ops.push(Op::AddPhoto {
                        photo: Box::new(photo),
                    });
                    report.imported += 1;
                    if pending_ops.len() >= BATCH_SIZE {
                        let batch = std::mem::take(&mut pending_ops);
                        self.apply_ops(batch)?;
                        on_progress(&ImportProgress {
                            scanned: report.scanned,
                            imported: report.imported,
                            skipped: report.skipped_existing,
                            current_file: path_str,
                        });
                    }
                }
                Err(msg) => {
                    report.failed += 1;
                    if report.warnings.len() < 50 {
                        report.warnings.push(format!("{}: {msg}", path.display()));
                    }
                }
            }
        }

        if !pending_ops.is_empty() {
            self.apply_ops(pending_ops)?;
        }
        on_progress(&ImportProgress {
            scanned: report.scanned,
            imported: report.imported,
            skipped: report.skipped_existing,
            current_file: String::new(),
        });
        Ok(report)
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

pub fn is_favorite_photo(photo: &Photo) -> bool {
    photo.meta.keywords.iter().any(|k| k == FAVORITE_KEYWORD)
}

pub fn photo_to_summary(p: &Photo) -> PhotoSummary {
    let path = match &p.source {
        Source::File { path } => path.clone(),
        Source::Demo { scene } => format!("demo://{scene}"),
    };
    let folder_rel = Path::new(&path)
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let flag = match p.flag {
        Flag::None => "none",
        Flag::Pick => "pick",
        Flag::Reject => "reject",
    }
    .to_string();
    let label = p.label.map(|l| format!("{l:?}").to_ascii_lowercase());
    let tags = p
        .meta
        .keywords
        .iter()
        .filter(|k| k.as_str() != FAVORITE_KEYWORD)
        .cloned()
        .collect();
    let shutter = if p.meta.shutter.trim().is_empty() {
        None
    } else {
        Some(p.meta.shutter.clone())
    };
    let lens = if p.meta.lens.trim().is_empty() {
        None
    } else {
        Some(p.meta.lens.clone())
    };
    PhotoSummary {
        id: p.id.0,
        path,
        filename: p.file_name.clone(),
        folder_rel,
        format: p.format.clone(),
        width: p.width,
        height: p.height,
        file_size: p.file_size,
        captured: p.captured.clone(),
        imported: p.imported.clone(),
        rating: p.rating,
        flag,
        label,
        is_favorite: is_favorite_photo(p),
        is_deleted: p.deleted,
        has_edits: p.edited.is_some() || *p.develop != DevelopSettings::default(),
        tags,
        camera: p.meta.camera_name(),
        lens,
        iso: p.meta.iso,
        aperture: p.meta.aperture,
        shutter,
        focal_mm: p.meta.focal_mm,
        gps: p.meta.gps,
    }
}

fn probe_photo_from_path(
    id: PhotoId,
    path: &Path,
    ext: &str,
    imported_iso: &str,
) -> Result<Photo, String> {
    let file_meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let file_size = file_meta.len();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("photo")
        .to_string();

    // Read up to 256 KiB header bytes for fast EXIF/dimension probing without loading entire RAWs.
    let head_bytes = read_prefix_bytes(path, 256 * 1024).unwrap_or_default();
    let mut width = 0u32;
    let mut height = 0u32;
    let mut is_raw = false;

    if let Ok(hdr) = lightcraft_codecs::read_header(&head_bytes) {
        width = hdr.width;
        height = hdr.height;
    } else if lightcraft_raw::probe(&head_bytes).is_some() {
        is_raw = true;
        // Probe TIFF/EXIF dimensions from a bounded 2 MiB prefix first before full-file fallback.
        let raw_prefix = read_prefix_bytes(path, 2 * 1024 * 1024).unwrap_or_default();
        if let Ok(info) = lightcraft_raw::probe_info(&raw_prefix) {
            let (w, h) = info.developed_size();
            width = w as u32;
            height = h as u32;
        } else if let Ok(full) = std::fs::read(path) {
            if let Ok(info) = lightcraft_raw::probe_info(&full) {
                let (w, h) = info.developed_size();
                width = w as u32;
                height = h as u32;
            }
        }
    }

    if width == 0 || height == 0 {
        if let Some((w, h)) = probe_fast_raster_dimensions(&head_bytes) {
            width = w;
            height = h;
        }
    }

    let mut photo = Photo::new(
        id,
        Source::File {
            path: path.to_string_lossy().to_string(),
        },
        &file_name,
        &ext.to_ascii_uppercase(),
        width,
        height,
        imported_iso,
    );
    photo.file_size = file_size;
    photo.kind = if is_raw {
        MediaKind::Raw
    } else {
        MediaKind::Image
    };

    // Populate EXIF metadata when present.
    let parsed_meta = lightcraft_meta::extract(&head_bytes);
    let mut meta = Meta::default();
    if let Some(ref make) = parsed_meta.make {
        meta.make = make.clone();
    }
    if let Some(ref model) = parsed_meta.model {
        meta.camera = model.clone();
    }
    if let Some(ref lens) = parsed_meta.lens_model {
        meta.lens = lens.clone();
    }
    meta.iso = parsed_meta.iso;
    meta.aperture = parsed_meta.f_number.map(|v| v as f32);
    meta.focal_mm = parsed_meta.focal_length.map(|v| v as f32);
    if let Some(t) = parsed_meta.exposure_time {
        meta.exposure_time = Some(t);
        if let Some(fmt) = lightcraft_meta::format_exposure_time(t) {
            meta.shutter = fmt;
        }
    }
    if let Some(ref g) = parsed_meta.gps {
        meta.gps = Some((g.latitude, g.longitude));
    }
    if let Some(ref title) = parsed_meta.title {
        meta.title = title.clone();
    }
    if let Some(ref caption) = parsed_meta.caption {
        meta.caption = caption.clone();
    }
    if let Some(ref dt) = parsed_meta.capture_time {
        photo.captured = Some(dt.to_iso());
    }
    photo.meta = meta;
    Ok(photo)
}

fn read_prefix_bytes(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; limit];
    let n = f.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// Fast zero-decode header dimension reader for PNG, JPEG, WebP, and GIF.
fn probe_fast_raster_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    // PNG signature + IHDR chunk
    if data.len() >= 24
        && &data[0..8] == b"\x89PNG\r\n\x1a\n"
        && &data[12..16] == b"IHDR"
    {
        let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    // JPEG SOF0..SOF3 / SOF5..SOF7 / SOF9..SOF11 / SOF13..SOF15
    if data.len() >= 4 && data[0] == 0xFF && data[1] == 0xD8 {
        let mut i = 2usize;
        while i + 9 < data.len() {
            if data[i] != 0xFF {
                i += 1;
                continue;
            }
            while i < data.len() && data[i] == 0xFF {
                i += 1;
            }
            if i >= data.len() {
                break;
            }
            let marker = data[i];
            i += 1;
            if marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                continue;
            }
            if i + 2 > data.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > data.len() {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && seg_len >= 7 {
                let h = u16::from_be_bytes([data[i + 3], data[i + 4]]) as u32;
                let w = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
            }
            i += seg_len;
        }
    }
    // GIF
    if data.len() >= 10 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        let w = u16::from_le_bytes([data[6], data[7]]) as u32;
        let h = u16::from_le_bytes([data[8], data[9]]) as u32;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }
    None
}

fn extract_year_month(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 7
        && bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && matches!(bytes[4], b'-' | b':' | b'/')
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
    {
        let y = std::str::from_utf8(&bytes[0..4]).ok()?;
        let m = std::str::from_utf8(&bytes[5..7]).ok()?;
        return Some(format!("{y}-{m}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::extract_year_month;

    #[test]
    fn extract_year_month_handles_multibyte_utf8_without_panicking() {
        assert_eq!(extract_year_month("2026-08-19T12:00:00Z").as_deref(), Some("2026-08"));
        assert_eq!(extract_year_month("2026:12:08 10:20:30").as_deref(), Some("2026-12"));
        assert_eq!(extract_year_month("  🔥abc2026 "), None);
        assert_eq!(extract_year_month("été2026"), None);
        assert_eq!(extract_year_month("abcd-ef"), None);
        assert_eq!(extract_year_month(""), None);
    }
}
