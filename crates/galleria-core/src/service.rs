//! Unified UI-agnostic application façade (`GalleriaCore`) shared by native desktop (`iced`)
//! and mobile (`galleria-android-jni`) frontends (#69 + #70).

use std::path::Path;
use std::sync::Arc;

use thiserror::Error;

use crate::catalog::{CatalogError, LibraryCatalog};
use crate::develop::DevelopSession;
use crate::domain::{DomainError, DomainStore};
use crate::preview::{
    ThumbnailService, DEFAULT_DISK_BUDGET_BYTES, DEFAULT_MEM_BUDGET_BYTES,
};

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Domain(#[from] DomainError),
}

/// Top-level headless Galleria application core.
///
/// Combines:
/// - `catalog`: canonical op-log library (`lightcraft-catalog`, single-writer lock, undo/redo)
/// - `domain`: versioned Galleria creative state (Frame recipes, Boards, Exhibitions, Smart Albums)
/// - `develop`: LightCraft v0.22.0 GPU/CPU develop session (`InProcessFrame` + `GLRF` + exports)
/// - `thumbnails`: disposable content-hashed LRU + disk thumbnail cache (`lightcraft-preview`)
pub struct GalleriaCore {
    pub catalog: LibraryCatalog,
    pub domain: DomainStore,
    pub develop: Arc<DevelopSession>,
    pub thumbnails: Arc<ThumbnailService>,
}

impl GalleriaCore {
    /// Opens a persistent Galleria library directory and an isolated disposable cache directory.
    pub fn open(library_dir: &Path, cache_dir: &Path) -> Result<Self, CoreError> {
        let catalog = LibraryCatalog::open_dir(library_dir)?;
        let domain = DomainStore::open(library_dir)?;
        let thumbnails = Arc::new(ThumbnailService::with_disk(
            &cache_dir.join("previews"),
            DEFAULT_MEM_BUDGET_BYTES,
            DEFAULT_DISK_BUDGET_BYTES,
        ));
        Ok(Self {
            catalog,
            domain,
            develop: Arc::new(DevelopSession::default()),
            thumbnails,
        })
    }

    /// Creates an ephemeral in-memory `GalleriaCore` instance (ideal for tests and previews).
    pub fn in_memory() -> Result<Self, CoreError> {
        Ok(Self {
            catalog: LibraryCatalog::open_in_memory()?,
            domain: DomainStore::in_memory(),
            develop: Arc::new(DevelopSession::default()),
            thumbnails: Arc::new(ThumbnailService::memory_only(DEFAULT_MEM_BUDGET_BYTES)),
        })
    }
}
