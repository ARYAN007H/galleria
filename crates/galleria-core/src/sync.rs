//! Zero-cloud LAN sync protocol and LWW op-batch translator (#69 + #70).
//!
//! Guarantees:
//! - Pure Rust protocol with zero HTTP/Tauri/UI dependencies (the HTTP server binary stays in the
//!   desktop/mobile shell).
//! - "Your library never leaves your LAN": strict RFC 1918 private IPv4 validation + constant-time
//!   token comparison.
//! - **Never splices foreign op-logs**: incoming peer bundles are compared via Last-Writer-Wins
//!   timestamps and translated into local `lightcraft_catalog::Op`s applied inside ONE atomic
//!   journal transaction, preserving a linear, deterministic op-log.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use lightcraft_catalog::{Flag, Op, PhotoId, Source};
use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogError, LibraryCatalog};
use crate::develop::parse_develop_settings;
use crate::domain::{DomainStore, PortableRecipeFile, SmartAlbum};

pub const LAN_SYNC_SCHEMA_V1: &str = "galleria-lan-sync-v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedPhotoRecord {
    pub filename: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_key: Option<String>,
    pub rating: u8,
    /// "pick" | "reject" | "none"
    pub flag: String,
    pub updated_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjustments: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedRecipeRecord {
    pub name: String,
    pub updated_at: i64,
    pub adjustments: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LanSyncBundle {
    pub schema: String,
    pub peer_id: String,
    pub device_name: String,
    pub exported_at: i64,
    #[serde(default)]
    pub records: HashMap<String, SyncedPhotoRecord>,
    #[serde(default)]
    pub smart_albums: Vec<SmartAlbum>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_recipes: Vec<SyncedRecipeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncMergeReport {
    pub ops_applied: usize,
    pub updated_photos: usize,
    pub skipped_older: usize,
    pub unmatched_photos: usize,
    pub merged_smart_albums: usize,
    pub merged_recipes: usize,
    pub warnings: Vec<String>,
}

/// Strictly validates an RFC 1918 private LAN IPv4 address (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`).
pub fn is_private_lan_ipv4(raw: &str) -> bool {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    let mut nums = [0u8; 4];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || p.len() > 3 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let Ok(n) = p.parse::<u8>() else {
            return false;
        };
        nums[i] = n;
    }
    nums[0] == 10 || (nums[0] == 172 && (16..=31).contains(&nums[1])) || (nums[0] == 192 && nums[1] == 168)
}

/// Constant-time byte slice equality check for pairing PIN/token verification.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.is_empty() || b.is_empty() || a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Builds a collision-safe sync key using `<folder_rel>/<filename>` (matching `lanSync.ts` 1:1).
pub fn build_photo_sync_key(filename: &str, folder_rel: Option<&str>) -> String {
    let clean_file = filename.trim();
    let clean_folder = folder_rel
        .unwrap_or("")
        .replace('\\', "/")
        .trim_matches('/')
        .trim()
        .to_string();
    if clean_folder.is_empty() {
        clean_file.to_string()
    } else {
        format!("{clean_folder}/{clean_file}")
    }
}

/// Derives the relative sync key for a catalog photo against registered library roots.
pub fn photo_sync_key_for_path(path: &str, filename: &str, roots: &[String]) -> String {
    let p = Path::new(path);
    for root in roots {
        if let Ok(rel) = p.strip_prefix(Path::new(root)) {
            let folder = rel
                .parent()
                .and_then(|d| d.to_str())
                .unwrap_or("");
            return build_photo_sync_key(filename, Some(folder));
        }
    }
    let parent_name = p.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str());
    build_photo_sync_key(filename, parent_name)
}

/// Exports the local library + domain state as a `LanSyncBundle` for LAN exchange.
pub fn export_bundle(
    catalog: &LibraryCatalog,
    domain: &DomainStore,
    peer_id: impl Into<String>,
    device_name: impl Into<String>,
) -> LanSyncBundle {
    let roots = &domain.state().library_roots;
    let timestamps = &domain.state().sync_timestamps;
    let mut records = HashMap::new();

    for photo in catalog.raw_catalog().photos() {
        if photo.deleted {
            continue;
        }
        let path = match &photo.source {
            Source::File { path } => path.as_str(),
            Source::Demo { .. } => continue,
        };
        let key = photo_sync_key_for_path(path, &photo.file_name, roots);
        let tracked_ts = timestamps.get(&key).copied().unwrap_or(0);
        let has_edits = photo.edited.is_some();

        if photo.rating > 0 || photo.flag != Flag::None || has_edits || tracked_ts > 0 {
            let flag = match photo.flag {
                Flag::None => "none",
                Flag::Pick => "pick",
                Flag::Reject => "reject",
            }
            .to_string();
            let adjustments = if has_edits {
                serde_json::to_value(&*photo.develop).ok()
            } else {
                None
            };
            records.insert(
                key.clone(),
                SyncedPhotoRecord {
                    filename: photo.file_name.clone(),
                    relative_key: Some(key),
                    rating: photo.rating,
                    flag,
                    updated_at: tracked_ts.max(1),
                    adjustments,
                },
            );
        }
    }

    let custom_recipes = domain
        .state()
        .develop_recipes
        .iter()
        .filter_map(|r| {
            r.develop.clone().map(|adj| SyncedRecipeRecord {
                name: r.name.clone(),
                updated_at: r.updated_at,
                adjustments: adj,
            })
        })
        .collect();

    LanSyncBundle {
        schema: LAN_SYNC_SCHEMA_V1.to_string(),
        peer_id: peer_id.into(),
        device_name: device_name.into(),
        exported_at: Utc::now().timestamp_millis(),
        records,
        smart_albums: domain.state().smart_albums.clone(),
        custom_recipes,
    }
}

/// Applies an incoming peer `LanSyncBundle` via Last-Writer-Wins translation into a SINGLE
/// linear batch of local `lightcraft_catalog::Op`s. Never splices foreign logs.
pub fn apply_peer_bundle(
    catalog: &mut LibraryCatalog,
    domain: &mut DomainStore,
    bundle: &LanSyncBundle,
) -> Result<SyncMergeReport, CatalogError> {
    let mut report = SyncMergeReport::default();
    if bundle.schema != LAN_SYNC_SCHEMA_V1 {
        return Err(CatalogError::Engine(format!(
            "unsupported LAN sync schema: {}",
            bundle.schema
        )));
    }

    // Build lookup index: collision-safe relative key -> PhotoId, plus bare filename fallback.
    let roots = domain.state().library_roots.clone();
    let mut by_rel_key: HashMap<String, PhotoId> = HashMap::new();
    let mut by_filename: HashMap<String, Vec<PhotoId>> = HashMap::new();

    for photo in catalog.raw_catalog().photos() {
        if let Source::File { ref path } = photo.source {
            let rel = photo_sync_key_for_path(path, &photo.file_name, &roots);
            by_rel_key.insert(rel, photo.id);
            by_filename
                .entry(photo.file_name.clone())
                .or_default()
                .push(photo.id);
        }
    }

    let mut ops: Vec<Op> = Vec::new();
    let mut updated_timestamps: Vec<(String, i64)> = Vec::new();
    let edited_iso = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    for (raw_key, rec) in &bundle.records {
        let lookup_key = rec.relative_key.as_deref().unwrap_or(raw_key.as_str());
        let target_id = by_rel_key.get(lookup_key).copied().or_else(|| {
            // Bare filename fallback only when unambiguous (exactly one local photo matches).
            by_filename
                .get(&rec.filename)
                .filter(|ids| ids.len() == 1)
                .map(|ids| ids[0])
        });

        let Some(pid) = target_id else {
            report.unmatched_photos += 1;
            continue;
        };

        let local_ts = domain
            .state()
            .sync_timestamps
            .get(lookup_key)
            .copied()
            .unwrap_or(0);
        if rec.updated_at <= local_ts {
            report.skipped_older += 1;
            continue;
        }

        let Some(existing) = catalog.raw_catalog().photo(pid) else {
            continue;
        };

        let mut photo_changed = false;
        let clamped_rating = rec.rating.min(5);
        if existing.rating != clamped_rating {
            ops.push(Op::SetRating {
                id: pid,
                rating: clamped_rating,
            });
            photo_changed = true;
        }

        let parsed_flag = Flag::parse(&rec.flag).unwrap_or(Flag::None);
        if existing.flag != parsed_flag {
            ops.push(Op::SetFlag {
                id: pid,
                flag: parsed_flag,
            });
            photo_changed = true;
        }

        if let Some(ref adj_json) = rec.adjustments {
            match parse_develop_settings(adj_json) {
                Ok(parsed) => {
                    if *existing.develop != parsed {
                        ops.push(Op::SetDevelop {
                            id: pid,
                            settings: Arc::new(parsed),
                            label: format!("LAN sync ({})", bundle.device_name),
                            edited: Some(edited_iso.clone()),
                        });
                        photo_changed = true;
                    }
                }
                Err(err) => {
                    report.warnings.push(format!(
                        "Ignored invalid develop settings for '{}': {err}",
                        rec.filename
                    ));
                }
            }
        }

        if photo_changed {
            report.updated_photos += 1;
        }
        updated_timestamps.push((lookup_key.to_string(), rec.updated_at));
    }

    report.ops_applied = ops.len();
    if !ops.is_empty() {
        // Apply the entire peer merge inside ONE linear journal transaction.
        catalog.apply_ops(ops)?;
    }

    // Commit timestamps, smart albums, and recipes into the versioned domain store.
    for (k, ts) in updated_timestamps {
        domain.state_mut().sync_timestamps.insert(k, ts);
    }

    for album in &bundle.smart_albums {
        if !domain
            .state()
            .smart_albums
            .iter()
            .any(|existing| existing.id == album.id)
        {
            domain.state_mut().smart_albums.push(album.clone());
            report.merged_smart_albums += 1;
        }
    }

    for recipe in &bundle.custom_recipes {
        if let Some(existing) = domain
            .state_mut()
            .develop_recipes
            .iter_mut()
            .find(|r| r.name.eq_ignore_ascii_case(&recipe.name))
        {
            if recipe.updated_at > existing.updated_at {
                existing.develop = Some(recipe.adjustments.clone());
                existing.updated_at = recipe.updated_at;
                report.merged_recipes += 1;
            }
        } else {
            domain
                .state_mut()
                .develop_recipes
                .push(PortableRecipeFile::new(
                    recipe.name.clone(),
                    Some(recipe.adjustments.clone()),
                    None,
                    recipe.updated_at,
                ));
            report.merged_recipes += 1;
        }
    }

    let _ = domain.save();
    Ok(report)
}
