use crate::db::Database;
use crate::scan;
use crate::thumb;
use crate::watcher::LibraryWatcher;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

static WATCHER_PAUSED: AtomicBool = AtomicBool::new(false);
static WATCHER_HANDLE: Mutex<Option<LibraryWatcher>> = Mutex::new(None);

pub struct AppState {
    db: Mutex<Option<Database>>,
    library_root: Mutex<Option<String>>,
    library_roots: Mutex<Vec<(i64, String)>>,
}

impl AppState {
    /// Snapshot of the registered library root paths, used by sibling modules
    /// (e.g. `develop`) for canonical path-containment checks. Returns an empty
    /// vector when no database is loaded.
    pub(crate) fn library_root_paths(&self) -> Vec<String> {
        self.db
            .lock()
            .ok()
            .and_then(|guard| {
                guard
                    .as_ref()
                    .and_then(|db| db.get_library_root_paths().ok())
            })
            .unwrap_or_default()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBatchPayload {
    pub added: Vec<crate::db::PhotoRecord>,
    pub removed_ids: Vec<i64>,
    pub updated: Vec<crate::db::PhotoRecord>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexProgress {
    pub phase: String,
    pub current: u64,
    pub total: Option<u64>,
}

fn db_path(app: &AppHandle) -> std::path::PathBuf {
    app.path()
        .app_data_dir()
        .expect("app data dir")
        .join("photo_sorter.db")
}

/// Dynamically grant WebView asset-protocol read access strictly to a user-registered
/// library directory (or Galleria's own thumbnail cache directory), avoiding over-broad
/// static scopes like `/home/**` or `$HOME/**`.
fn allow_asset_directory(app: &AppHandle, path: &std::path::Path) {
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(path, true);
    if let Ok(canonical) = std::fs::canonicalize(path) {
        if canonical != path {
            let _ = scope.allow_directory(&canonical, true);
        }
    }
}

#[tauri::command]
pub async fn select_and_index(app: AppHandle, path: String) -> Result<serde_json::Value, String> {
    let path = std::path::PathBuf::from(&path);
    if !path.exists() || !path.is_dir() {
        return Err("Invalid or missing directory".to_string());
    }
    // Normalize the path to strip Windows UNC prefix (\\?\)
    let root_str = {
        let s = path.to_string_lossy().to_string();
        if s.starts_with(r"\\?\") { s[4..].to_string() } else { s }
    };

    let db_path = db_path(&app);
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let db = Database::new(&db_path).map_err(|e| e.to_string())?;
    let library_id = db.get_or_create_library(&root_str).map_err(|e| e.to_string())?;
    WATCHER_PAUSED.store(true, Ordering::SeqCst);

    app.emit("index-progress", IndexProgress {
        phase: "scanning".to_string(),
        current: 0,
        total: None,
    })
    .ok();

    let (tx, mut rx) = mpsc::unbounded_channel::<(u64, u64)>();
    let path_clone = path.clone();
    let app_handle = app.clone();
    let recv_handle = tauri::async_runtime::spawn(async move {
        while let Some((current, total)) = rx.recv().await {
            app_handle
                .emit("index-progress", IndexProgress {
                    phase: "indexing".to_string(),
                    current,
                    total: Some(total),
                })
                .ok();
        }
    });

    let scanned = tauri::async_runtime::spawn_blocking(move || {
        let root = path_clone.canonicalize().unwrap_or_else(|_| path_clone.clone());
        let paths = scan::collect_media_paths(&path_clone);
        let total = paths.len() as u64;
        let _ = tx.send((0, total));
        let mut all: Vec<scan::ScannedFile> = Vec::new();
        const CHUNK: usize = 50;
        for chunk in paths.chunks(CHUNK) {
            let batch = scan::process_paths_batch(chunk, &root);
            all.extend(batch);
            let _ = tx.send((all.len() as u64, total));
        }
        all
    })
    .await
    .map_err(|e| e.to_string())?;

    let _ = recv_handle.await;

    let total = scanned.len();
    // Use batch insert with transaction — ~50x faster
    db.batch_insert_photos(library_id, &scanned).map_err(|e| e.to_string())?;

    app.emit("index-progress", IndexProgress {
        phase: "done".to_string(),
        current: total as u64,
        total: Some(total as u64),
    })
    .ok();

    if let Some(state) = app.try_state::<AppState>() {
        *state.db.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(db);
        *state.library_root.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(root_str.clone());
        // Add to library_roots if not already present
        let mut roots = state.library_roots.lock().map_err(|_| "Application state lock poisoned".to_string())?;
        if !roots.iter().any(|(id, _)| *id == library_id) {
            roots.push((library_id, root_str.clone()));
        }
        eprintln!("✓ App state set: library_root = {}, library_id = {}, total photos = {}", root_str, library_id, total);
    }

    allow_asset_directory(&app, &path);
    WATCHER_PAUSED.store(false, Ordering::SeqCst);
    let _ = ensure_library_watcher(&app);

    Ok(serde_json::json!({
        "libraryPath": root_str,
        "totalPhotos": total,
        "libraryId": library_id
    }))
}



#[tauri::command]
pub async fn get_categories(
    _app: AppHandle,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let root_guard = state.library_root.lock().unwrap();
    let root = root_guard.as_ref().ok_or("No library path")?;

    let library_id = db.get_or_create_library(root).map_err(|e| e.to_string())?;

    let years = db.get_years(library_id).map_err(|e| e.to_string())?;
    let folders = db.get_folders_flat(library_id).map_err(|e| e.to_string())?;
    let types = db.get_media_type_counts(library_id).map_err(|e| e.to_string())?;

    Ok(serde_json::json!({
        "years": years,
        "folders": folders,
        "mediaTypes": types
    }))
}

#[tauri::command]
pub async fn get_months(
    state: State<'_, AppState>,
    year: i32,
) -> Result<Vec<crate::db::CategoryMonth>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let root_guard = state.library_root.lock().unwrap();
    let root = root_guard.as_ref().ok_or("No library path")?;
    let library_id = db.get_or_create_library(root).map_err(|e| e.to_string())?;
    db.get_months(library_id, year).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct GetPhotosParams {
    limit: Option<i64>,
    offset: Option<i64>,
    year: Option<i32>,
    month: Option<i32>,
    folder: Option<String>,
    #[serde(rename = "mediaType")]
    media_type: Option<String>,
}

#[tauri::command]
pub async fn get_photos(
    state: State<'_, AppState>,
    params: Option<GetPhotosParams>,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let root_guard = state.library_root.lock().unwrap();
    let root = root_guard.as_ref().ok_or("No library path")?;

    let library_id = db.get_or_create_library(root).map_err(|e| e.to_string())?;

    let limit = params.as_ref().and_then(|p| p.limit).unwrap_or(100);
    let offset = params.as_ref().and_then(|p| p.offset).unwrap_or(0);
    let year = params.as_ref().and_then(|p| p.year);
    let month = params.as_ref().and_then(|p| p.month);
    let folder = params.as_ref().and_then(|p| p.folder.as_deref());
    let media_type = params.as_ref().and_then(|p| p.media_type.as_deref());

    db.get_photos(library_id, limit, offset, year, month, folder, media_type)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_photos(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    // Security: limit query length to prevent abuse
    if query.len() > 500 {
        return Err("Search query too long (max 500 characters)".to_string());
    }
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let root_guard = state.library_root.lock().unwrap();
    let root = root_guard.as_ref().ok_or("No library path")?;

    let library_id = db.get_or_create_library(root).map_err(|e| e.to_string())?;
    let limit = limit.unwrap_or(100).min(500); // cap at 500

    db.search_photos(library_id, &query, limit)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_thumbnail_path(source_path: String) -> Result<String, String> {
    let path = thumb::get_or_create_thumbnail(&source_path).await?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn get_thumbnail_paths_batch(source_paths: Vec<String>) -> Result<Vec<(String, String)>, String> {
    Ok(thumb::get_or_create_thumbnails_batch(source_paths).await)
}

#[tauri::command]
pub async fn get_index_progress() -> Result<Option<IndexProgress>, String> {
    Ok(None)
}

#[tauri::command]
pub async fn get_current_library_path(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let root = state.library_root.lock().map_err(|_| "Application state lock poisoned".to_string())?;
    Ok(root.clone())
}

pub fn setup_state(app: &tauri::AppHandle) {
    app.manage(AppState {
        db: Mutex::new(None),
        library_root: Mutex::new(None),
        library_roots: Mutex::new(Vec::new()),
    });
    if let Ok(thumb_dir) = thumb::thumbnail_cache_dir() {
        allow_asset_directory(app, &thumb_dir);
    }
}

/// Restore session from persisted DB — no filesystem scanning, instant startup
#[tauri::command]
pub async fn restore_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<crate::db::LibraryInfo>, String> {
    let db_path = db_path(&app);
    if !db_path.exists() {
        return Ok(Vec::new());
    }

    let db = Database::new(&db_path).map_err(|e| e.to_string())?;
    let libraries = db.get_all_libraries().map_err(|e| e.to_string())?;

    if libraries.is_empty() {
        return Ok(Vec::new());
    }

    // Grant asset-protocol access only to persisted user library directories
    for lib in &libraries {
        allow_asset_directory(&app, std::path::Path::new(&lib.root_path));
    }

    // Populate library_roots from DB
    let roots: Vec<(i64, String)> = libraries.iter().map(|l| (l.id, l.root_path.clone())).collect();
    if let Some(first) = roots.first() {
        *state.library_root.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(first.1.clone());
    }
    *state.library_roots.lock().map_err(|_| "Application state lock poisoned".to_string())? = roots;
    *state.db.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(db);

    let _ = ensure_library_watcher(&app);

    Ok(libraries)
}

fn ensure_library_watcher(app: &AppHandle) -> Result<(), String> {
    let paths: Vec<String> = {
        let state = app.try_state::<AppState>().ok_or("No app state")?;
        let roots = state.library_roots.lock().unwrap();
        roots.iter().map(|(_, p)| p.clone()).collect()
    };
    if paths.is_empty() {
        return Ok(());
    }
    let mut guard = WATCHER_HANDLE.lock().unwrap();
    if guard.is_some() {
        return Ok(());
    }
    *guard = Some(crate::watcher::start_library_watcher(app.clone(), paths)?);
    Ok(())
}

/// Process coalesced FS batch and emit single IPC event to frontend.
pub async fn flush_library_batch(
    app: &AppHandle,
    added_paths: Vec<String>,
    removed_paths: Vec<String>,
    renamed: Vec<(String, String)>,
) -> Result<(), String> {
    if WATCHER_PAUSED.load(Ordering::SeqCst) {
        return Ok(());
    }
    if added_paths.is_empty() && removed_paths.is_empty() && renamed.is_empty() {
        return Ok(());
    }

    let state = app.try_state::<AppState>().ok_or("No app state")?;

    let mut paths_to_add = added_paths;
    let mut paths_to_remove = removed_paths;
    for (from, to) in renamed {
        paths_to_remove.push(from);
        if std::path::Path::new(&to).exists() {
            paths_to_add.push(to);
        }
    }

    let (removed_ids, paths_for_thumbs) = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("No database")?;
        let removed_ids = if paths_to_remove.is_empty() {
            Vec::new()
        } else {
            db.delete_photos_by_paths(&paths_to_remove).map_err(|e| e.to_string())?
        };
        let mut paths_for_thumbs: Vec<String> = Vec::new();
        for path in paths_to_add {
            if !std::path::Path::new(&path).exists() {
                continue;
            }
            let Some((library_id, root)) = db.find_library_id_for_path(&path).map_err(|e| e.to_string())?
            else {
                continue;
            };
            let root_path = std::path::PathBuf::from(&root);
            let canonical = root_path.canonicalize().unwrap_or(root_path);
            let pb = std::path::PathBuf::from(&path);
            let batch = scan::process_paths_batch(&[pb], &canonical);
            if batch.is_empty() {
                continue;
            }
            db.batch_insert_photos(library_id, &batch)
                .map_err(|e| e.to_string())?;
            paths_for_thumbs.push(path);
        }
        (removed_ids, paths_for_thumbs)
    };

    for path in &paths_for_thumbs {
        let _ = thumb::get_or_create_thumbnail_info(path, Some(file_mtime_unix(path))).await;
    }

    let added_records = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("No database")?;
        let mut records = Vec::new();
        for path in paths_for_thumbs {
            if let Ok(Some((library_id, _))) = db.find_library_id_for_path(&path) {
                if let Ok(rows) = db.get_photos(library_id, 100, 0, None, None, None, None) {
                    if let Some(r) = rows.into_iter().find(|r| r.path == path) {
                        records.push(r);
                    }
                }
            }
        }
        records
    };

    let payload = LibraryBatchPayload {
        added: added_records,
        removed_ids,
        updated: Vec::new(),
    };

    app.emit("library-batch-changed", payload)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn file_mtime_unix(path: &str) -> u64 {
    thumb::file_mtime(std::path::Path::new(path))
}

/// Auto-scan default user directories for photos
#[tauri::command]
pub async fn scan_default_directories(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    // Cross-platform home directory detection
    let home = {
        #[cfg(target_os = "windows")]
        {
            std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOMEDRIVE").map(|d| {
                    let p = std::env::var("HOMEPATH").unwrap_or_default();
                    format!("{}{}", d, p)
                }))
                .map_err(|_| "Could not determine home directory".to_string())?
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::env::var("HOME")
                .map_err(|_| "Could not determine HOME directory".to_string())?
        }
    };
    let sep = std::path::MAIN_SEPARATOR;
    let dirs_to_scan: Vec<(&str, String)> = vec![
        ("Pictures", format!("{}{sep}Pictures", home)),
        ("Downloads", format!("{}{sep}Downloads", home)),
        ("Documents", format!("{}{sep}Documents", home)),
    ];

    let db_path = db_path(&app);
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let db = Database::new(&db_path).map_err(|e| e.to_string())?;

    let mut results = Vec::new();
    let mut all_library_roots: Vec<(i64, String)> = Vec::new();

    for (name, dir_path) in &dirs_to_scan {
        let path = std::path::PathBuf::from(dir_path);
        if !path.exists() || !path.is_dir() {
            eprintln!("⏭ Skipping {}: directory not found", dir_path);
            continue;
        }

        let root_str = path.to_string_lossy().to_string();
        let library_id = db.get_or_create_library(&root_str).map_err(|e| e.to_string())?;

        app.emit("index-progress", IndexProgress {
            phase: format!("scanning-{}", name.to_lowercase()),
            current: 0,
            total: None,
        }).ok();

        // Check if already indexed (has photos) — skip if so for speed
        let existing_count = db.count_photos_for_library(library_id).unwrap_or(0);
        if existing_count > 0 {
            eprintln!("✓ {} already indexed ({} photos), skipping", name, existing_count);
            all_library_roots.push((library_id, root_str.clone()));
            results.push(serde_json::json!({
                "name": name,
                "path": root_str,
                "libraryId": library_id,
                "photoCount": existing_count,
                "skipped": true
            }));
            continue;
        }

        let (tx, mut rx) = mpsc::unbounded_channel::<(u64, u64)>();
        let app_handle = app.clone();
        let scan_name = name.to_string();
        let recv_handle = tauri::async_runtime::spawn(async move {
            while let Some((current, total)) = rx.recv().await {
                app_handle
                    .emit("index-progress", IndexProgress {
                        phase: format!("indexing-{}", scan_name.to_lowercase()),
                        current,
                        total: Some(total),
                    })
                    .ok();
            }
        });

        let path_clone = path.clone();
        let scanned = tauri::async_runtime::spawn_blocking(move || {
            let root = path_clone.canonicalize().unwrap_or_else(|_| path_clone.clone());
            let paths = scan::collect_media_paths(&path_clone);
            let total = paths.len() as u64;
            let _ = tx.send((0, total));
            let mut all: Vec<scan::ScannedFile> = Vec::new();
            const CHUNK: usize = 50;
            for chunk in paths.chunks(CHUNK) {
                let batch = scan::process_paths_batch(chunk, &root);
                all.extend(batch);
                let _ = tx.send((all.len() as u64, total));
            }
            all
        })
        .await
        .map_err(|e| e.to_string())?;

        let _ = recv_handle.await;

        let photo_count = scanned.len();
        // Use batch insert with transaction — ~50x faster
        db.batch_insert_photos(library_id, &scanned).map_err(|e| e.to_string())?;

        eprintln!("✓ Indexed {} ({} photos)", name, photo_count);
        all_library_roots.push((library_id, root_str.clone()));
        results.push(serde_json::json!({
            "name": name,
            "path": root_str,
            "libraryId": library_id,
            "photoCount": photo_count,
            "skipped": false
        }));
    }

    app.emit("index-progress", IndexProgress {
        phase: "done".to_string(),
        current: 0,
        total: Some(0),
    }).ok();

    // Grant runtime asset-protocol access to scanned default directories
    for (_, ref dir_path) in &all_library_roots {
        allow_asset_directory(&app, std::path::Path::new(dir_path));
    }

    // Store in state
    *state.db.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(db);
    *state.library_roots.lock().map_err(|_| "Application state lock poisoned".to_string())? = all_library_roots.clone();
    // Also set first library as primary for backward compatibility
    if let Some((_, ref path)) = all_library_roots.first() {
        *state.library_root.lock().map_err(|_| "Application state lock poisoned".to_string())? = Some(path.clone());
    }

    Ok(serde_json::json!({ "sources": results }))
}

/// Get photos from all indexed libraries
#[tauri::command]
pub async fn get_all_photos(
    state: State<'_, AppState>,
    params: Option<GetPhotosParams>,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();

    if library_ids.is_empty() {
        return Ok(Vec::new());
    }

    let limit = params.as_ref().and_then(|p| p.limit).unwrap_or(200).min(500);
    let offset = params.as_ref().and_then(|p| p.offset).unwrap_or(0);

    db.get_photos_all_libraries(&library_ids, limit, offset)
        .map_err(|e| e.to_string())
}

/// Get total photo count across all libraries (for pagination without loading all data)
#[tauri::command]
pub async fn get_photo_count(
    state: State<'_, AppState>,
) -> Result<i64, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    db.count_all_photos(&library_ids).map_err(|e| e.to_string())
}

/// Get list of all indexed libraries/sources
#[tauri::command]
pub async fn get_libraries(
    state: State<'_, AppState>,
) -> Result<Vec<crate::db::LibraryInfo>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_all_libraries().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_library_path(app: AppHandle, path: String) -> Result<serde_json::Value, String> {
    select_and_index(app, path).await
}

#[tauri::command]
pub async fn remove_library_path(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let removed_id = {
        let db_guard = state
            .db
            .lock()
            .map_err(|_| "Application state lock poisoned".to_string())?;
        let db = db_guard.as_ref().ok_or("No library loaded")?;

        let libraries = db.get_all_libraries().map_err(|e| e.to_string())?;
        if let Some(lib) = libraries.iter().find(|l| l.root_path == path) {
            db.remove_library(lib.id).map_err(|e| e.to_string())?;
            Some(lib.id)
        } else {
            None
        }
    };

    // Synchronize in-memory roots so queries and path guards reflect the removal immediately
    let mut roots = state
        .library_roots
        .lock()
        .map_err(|_| "Application state lock poisoned".to_string())?;
    roots.retain(|(id, p)| Some(*id) != removed_id && p != &path);
    let next_primary = roots.first().map(|(_, p)| p.clone());
    drop(roots);

    *state
        .library_root
        .lock()
        .map_err(|_| "Application state lock poisoned".to_string())? = next_primary;

    Ok(())
}

#[tauri::command]
pub async fn get_library_paths(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let libraries = db.get_all_libraries().map_err(|e| e.to_string())?;
    Ok(libraries.into_iter().map(|l| l.root_path).collect())
}

/// Toggle favorite status on a photo
#[tauri::command]
pub async fn toggle_favorite(
    state: State<'_, AppState>,
    photo_id: i64,
) -> Result<bool, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.toggle_favorite(photo_id).map_err(|e| e.to_string())
}

/// Soft-delete photos (move to trash)
#[tauri::command]
pub async fn soft_delete_photos(
    state: State<'_, AppState>,
    photo_ids: Vec<i64>,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.soft_delete(&photo_ids).map_err(|e| e.to_string())
}

/// Restore photos from trash
#[tauri::command]
pub async fn restore_photos(
    state: State<'_, AppState>,
    photo_ids: Vec<i64>,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.restore_from_trash(&photo_ids).map_err(|e| e.to_string())
}

/// Get detailed photo info by ID
#[tauri::command]
pub async fn get_photo_detail(
    state: State<'_, AppState>,
    photo_id: i64,
) -> Result<Option<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_photo_by_id(photo_id).map_err(|e| e.to_string())
}

// ── File operations & Path Containment Security ──

const ALLOWED_MEDIA_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "avif", "gif", "heic", "heif", "bmp", "tif", "tiff",
    "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2",
    "mp4", "mov", "webm", "m4v", "mkv", "avi",
];

const ALLOWED_EXPORT_IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "avif", "tif", "tiff",
];

/// Component-safe canonical containment check (prevents `/Pictures` matching `/Pictures_Evil`).
pub(crate) fn is_path_within_roots(candidate: &std::path::Path, roots: &[String]) -> bool {
    let Ok(canonical_candidate) = std::fs::canonicalize(candidate) else {
        return false;
    };
    roots.iter().any(|root| {
        std::fs::canonicalize(root)
            .map(|canonical_root| canonical_candidate.starts_with(&canonical_root))
            .unwrap_or(false)
    })
}

pub(crate) fn has_allowed_extension(path: &std::path::Path, allowed: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| allowed.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Permanently delete photos from DB and optionally from disk
#[tauri::command]
pub async fn hard_delete_photos(
    state: State<'_, AppState>,
    photo_ids: Vec<i64>,
    delete_from_disk: bool,
) -> Result<u64, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;

    // Security: validate paths belong to indexed libraries using canonical Path::starts_with
    // and refuse to delete symlinks (prevents symlink escape attacks).
    let library_roots = db.get_library_root_paths().unwrap_or_default();
    let paths = db.hard_delete_photos(&photo_ids).map_err(|e| e.to_string())?;
    if delete_from_disk {
        for p in &paths {
            let path = std::path::Path::new(p);
            let is_symlink = std::fs::symlink_metadata(path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(true);
            if is_symlink {
                eprintln!("⚠ Blocked deletion of symlink: {}", p);
                continue;
            }
            if is_path_within_roots(path, &library_roots) {
                let _ = std::fs::remove_file(path);
            } else {
                eprintln!("⚠ Blocked deletion of file outside library roots: {}", p);
            }
        }
    }
    Ok(paths.len() as u64)
}

/// Rename a photo file on disk and in DB
#[tauri::command]
pub async fn rename_photo(
    state: State<'_, AppState>,
    photo_id: i64,
    new_filename: String,
) -> Result<String, String> {
    // Security: validate filename has no path separators, traversal, null bytes, or control chars
    if new_filename.contains('/')
        || new_filename.contains('\\')
        || new_filename.contains("..")
        || new_filename.contains('\0')
        || new_filename.chars().any(|c| c.is_control())
    {
        return Err("Invalid filename: must not contain path separators, control chars, or '..'".to_string());
    }
    let trimmed = new_filename.trim();
    if trimmed.is_empty() || trimmed.len() > 255 || trimmed.starts_with('.') {
        return Err("Invalid filename: must be 1-255 characters and not hidden".to_string());
    }
    if !has_allowed_extension(std::path::Path::new(trimmed), ALLOWED_MEDIA_EXTENSIONS) {
        return Err("Invalid filename: unsupported or unsafe media extension".to_string());
    }

    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let library_roots = db.get_library_root_paths().unwrap_or_default();

    // Get old path first and enforce strict containment inside registered library roots
    let old_photo = db.get_photo_by_id(photo_id).map_err(|e| e.to_string())?;
    let old_photo = old_photo.ok_or("Photo not found")?;
    let old_path = std::path::PathBuf::from(&old_photo.path);
    if !is_path_within_roots(&old_path, &library_roots) {
        return Err("Blocked rename of file outside registered library roots".to_string());
    }
    let parent = old_path.parent().ok_or("Invalid photo parent directory")?;
    let new_path = parent.join(trimmed);
    if new_path.exists() {
        return Err("A file with that name already exists".to_string());
    }

    // Rename on disk FIRST so DB never desyncs if filesystem rename fails
    if old_path.exists() {
        std::fs::rename(&old_path, &new_path).map_err(|e| e.to_string())?;
    }
    let new_path_str = db.rename_photo(photo_id, trimmed).map_err(|e| e.to_string())?;
    Ok(new_path_str)
}

// ── Tags ──

#[tauri::command]
pub async fn create_tag(
    state: State<'_, AppState>,
    name: String,
    color: String,
) -> Result<crate::db::TagRecord, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.create_tag(&name, &color).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_tag(
    state: State<'_, AppState>,
    tag_id: i64,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.delete_tag(tag_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_tags(
    state: State<'_, AppState>,
) -> Result<Vec<crate::db::TagRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_tags().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn tag_photos(
    state: State<'_, AppState>,
    photo_ids: Vec<i64>,
    tag_id: i64,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.tag_photos(&photo_ids, tag_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn untag_photos(
    state: State<'_, AppState>,
    photo_ids: Vec<i64>,
    tag_id: i64,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.untag_photos(&photo_ids, tag_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_photo_tags(
    state: State<'_, AppState>,
    photo_id: i64,
) -> Result<Vec<crate::db::TagRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_tags_for_photo(photo_id).map_err(|e| e.to_string())
}

// ── Albums ──

#[tauri::command]
pub async fn create_album(
    state: State<'_, AppState>,
    name: String,
) -> Result<crate::db::AlbumRecord, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.create_album(&name).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_album(
    state: State<'_, AppState>,
    album_id: i64,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.delete_album(album_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn rename_album(
    state: State<'_, AppState>,
    album_id: i64,
    new_name: String,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.rename_album(album_id, &new_name).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_albums(
    state: State<'_, AppState>,
) -> Result<Vec<crate::db::AlbumRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_albums().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_to_album(
    state: State<'_, AppState>,
    album_id: i64,
    photo_ids: Vec<i64>,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.add_photos_to_album(album_id, &photo_ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_from_album(
    state: State<'_, AppState>,
    album_id: i64,
    photo_ids: Vec<i64>,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.remove_photos_from_album(album_id, &photo_ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_album_photos(
    state: State<'_, AppState>,
    album_id: i64,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_album_photos(album_id).map_err(|e| e.to_string())
}

// ── Photo Editor ──

/// Save an edited photo (base64 JPEG/PNG/WebP data) to disk
#[tauri::command]
pub async fn save_edited_photo(
    state: State<'_, AppState>,
    image_data: String,
    target_path: String,
) -> Result<String, String> {
    // Security: reject traversal, null bytes, non-image extensions, and symlinks
    if target_path.contains("..") || target_path.contains('\0') {
        return Err("Invalid path: path traversal not allowed".to_string());
    }
    let target = std::path::PathBuf::from(&target_path);
    if !has_allowed_extension(&target, ALLOWED_EXPORT_IMAGE_EXTENSIONS) {
        return Err("Invalid export extension: only image formats are allowed".to_string());
    }
    if let Ok(meta) = std::fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            return Err("Refusing to overwrite a symbolic link".to_string());
        }
    }

    // Fail-closed: require an initialized library and component-safe canonical parent containment
    {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("No library loaded")?;
        let roots = db.get_library_root_paths().unwrap_or_default();
        let parent = target.parent().ok_or("Invalid target directory")?;
        if !is_path_within_roots(parent, &roots) {
            return Err("Cannot save file outside of library directories".to_string());
        }
    }

    // Security: limit payload size to 50MB
    if image_data.len() > 50 * 1024 * 1024 {
        return Err("Image data too large (max 50MB)".to_string());
    }

    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&image_data)
        .map_err(|e| format!("Base64 decode error: {}", e))?;
    std::fs::write(&target, &bytes)
        .map_err(|e| format!("Failed to write file: {}", e))?;
    Ok(target_path)
}

// ── Streaming Directory Scan ──

/// Streaming scan_directory command: returns immediately, emits events progressively
#[tauri::command]
pub async fn scan_directory(
    app: AppHandle,
    state: State<'_, AppState>,
    dir_path: String,
) -> Result<(), String> {
    let path = std::path::PathBuf::from(&dir_path);
    if !path.exists() || !path.is_dir() {
        return Err("Invalid or missing directory".to_string());
    }
    allow_asset_directory(&app, &path);
    let dir_str = path.to_string_lossy().to_string();

    // Ensure DB is open
    let db_path = db_path(&app);
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // Get or create DB + library
    let db = {
        let db_guard = state.db.lock().unwrap();
        if db_guard.is_some() {
            drop(db_guard);
            // DB already open
            None
        } else {
            drop(db_guard);
            Some(Database::new(&db_path).map_err(|e| e.to_string())?)
        }
    };

    if let Some(new_db) = db {
        *state.db.lock().unwrap() = Some(new_db);
    }

    let app_clone = app.clone();
    let state_db = state.db.lock().unwrap();
    let db_ref = state_db.as_ref().ok_or("No database")?;
    let _library_id = db_ref.get_or_create_library(&dir_str).map_err(|e| e.to_string())?;

    // Phase 1: Check hot cache (directory scanned < 60s ago)
    if let Ok(Some(last_scanned)) = db_ref.get_directory_scan_time(&dir_str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        if now - last_scanned < 60 {
            // Hot cache hit — load from DB and emit immediately
            if let Ok(cached) = db_ref.get_cached_photos_for_dir(&dir_str) {
                let total = cached.len();
                drop(state_db); // Release lock before emitting

                let _ = app_clone.emit("scan-started", serde_json::json!({
                    "total": total,
                    "dirPath": dir_str,
                    "cached": true
                }));

                for info in &cached {
                    let _ = app_clone.emit("thumb-ready", info);
                }

                let _ = app_clone.emit("scan-complete", serde_json::json!({
                    "total": total,
                    "errors": 0
                }));

                eprintln!("  ⚡ Hot cache hit for {} ({} photos)", dir_str, total);
                return Ok(());
            }
        }
    }
    drop(state_db); // Release lock before async scanning

    // Phase 2: Full scan with progressive streaming
    let dir_str_clone = dir_str.clone();
    let db_path_clone = db_path.clone();

    tauri::async_runtime::spawn(async move {
        // Collect file paths first (fast)
        let paths = scan::collect_media_paths(&std::path::PathBuf::from(&dir_str_clone));
        let total = paths.len();

        let _ = app_clone.emit("scan-started", serde_json::json!({
            "total": total,
            "dirPath": dir_str_clone,
            "cached": false
        }));

        let root = std::path::PathBuf::from(&dir_str_clone)
            .canonicalize()
            .unwrap_or_else(|_| std::path::PathBuf::from(&dir_str_clone));

        // Open a separate DB connection for the background task
        let bg_db = match Database::new(&db_path_clone) {
            Ok(db) => db,
            Err(e) => {
                eprintln!("  ⚠ Failed to open DB for scan: {}", e);
                let _ = app_clone.emit("scan-complete", serde_json::json!({
                    "total": 0,
                    "errors": 1
                }));
                return;
            }
        };

        let library_id = match bg_db.get_or_create_library(&dir_str_clone) {
            Ok(id) => id,
            Err(e) => {
                eprintln!("  ⚠ Failed to get library: {}", e);
                return;
            }
        };

        let mut errors = 0usize;

        for path in &paths {
            let path_str = path.to_string_lossy().to_string();
            let current_mtime = thumb::file_mtime(path);

            // Check if file is unchanged in DB
            if let Ok(Some(stored_mtime)) = bg_db.get_photo_mtime(&path_str) {
                if stored_mtime as u64 == current_mtime {
                    // File unchanged — emit cached info
                    let thumb_path = thumb::thumbnail_path_for(&path_str)
                        .unwrap_or_default();
                    if thumb_path.exists() {
                        let filename = path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        let file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
                        let info = thumb::ThumbnailInfo {
                            original_path: path_str,
                            thumb_path: thumb_path.to_string_lossy().to_string(),
                            width: 0,
                            height: 0,
                            filename,
                            file_size,
                            date_modified: current_mtime,
                            error: false,
                        };
                        let _ = app_clone.emit("thumb-ready", &info);
                        continue;
                    }
                }
            }

            // Need to generate/regenerate thumbnail
            let scanned = scan::build_scanned_file_light(path, &root);

            let info = thumb::get_or_create_thumbnail_info(
                &path_str,
                Some(current_mtime),
            ).await;

            if info.error {
                errors += 1;
            } else {
                // Update DB with new thumbnail info
                if let Some(ref sf) = scanned {
                    let _ = bg_db.upsert_photo_with_thumb(
                        library_id,
                        sf,
                        &info.thumb_path,
                        info.width,
                        info.height,
                        current_mtime,
                    );
                }
            }

            let _ = app_clone.emit("thumb-ready", &info);
        }

        // Update directory cache
        let _ = bg_db.upsert_directory(&dir_str_clone, total as i64);

        let _ = app_clone.emit("scan-complete", serde_json::json!({
            "total": total,
            "errors": errors
        }));

        eprintln!("  ✓ Scan complete: {} photos, {} errors", total, errors);
    });

    Ok(())
}

// ── System Info (for Performance Mode) ──

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub cpu_threads: usize,
    pub cpu_name: String,
}

#[tauri::command]
pub async fn get_system_info() -> Result<SystemInfo, String> {
    use sysinfo::System;
    let mut sys = System::new_all();
    sys.refresh_all();

    Ok(SystemInfo {
        total_ram_mb: sys.total_memory() / 1024 / 1024,
        available_ram_mb: sys.available_memory() / 1024 / 1024,
        cpu_threads: num_cpus::get(),
        cpu_name: sys.cpus().first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown".to_string()),
    })
}

// ── Edit Persistence ──

#[tauri::command]
pub async fn save_edit_params(
    state: tauri::State<'_, AppState>,
    photo_path: String,
    params_json: String,
) -> Result<(), String> {
    // Bound the blob: a compromised renderer could otherwise bloat the DB
    // with arbitrarily large payloads. Legit develop settings stay < ~32 KB.
    if params_json.len() > 512_000 {
        return Err("Edit params too large".into());
    }
    let db = state.db.lock().unwrap();
    if let Some(ref db) = *db {
        db.save_edit_params(&photo_path, &params_json)
            .map_err(|e| format!("Failed to save edit params: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn load_edit_params(
    state: tauri::State<'_, AppState>,
    photo_path: String,
) -> Result<Option<String>, String> {
    let db = state.db.lock().unwrap();
    if let Some(ref db) = *db {
        db.load_edit_params(&photo_path)
            .map_err(|e| format!("Failed to load edit params: {}", e))
    } else {
        Ok(None)
    }
}

// ── Trash, Atlas, Search facets, Variants, Curation ──

#[tauri::command]
pub async fn get_trash_photos(
    state: State<'_, AppState>,
    params: Option<GetPhotosParams>,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    let limit = params.as_ref().and_then(|p| p.limit).unwrap_or(100).min(500);
    let offset = params.as_ref().and_then(|p| p.offset).unwrap_or(0);
    db.get_trash_photos_all_libraries(&library_ids, limit, offset)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_timeline_density(
    state: State<'_, AppState>,
    year: Option<i32>,
) -> Result<Vec<crate::db::CategoryMonth>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    db.get_timeline_density(&library_ids, year)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_photo_locations(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<crate::db::PhotoLocation>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    db.get_photo_locations(&library_ids, limit.unwrap_or(2000).min(2000))
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchFacetsParams {
    pub query: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub media_type: Option<String>,
    pub limit: Option<i64>,
}

#[tauri::command]
pub async fn search_with_facets(
    state: State<'_, AppState>,
    params: SearchFacetsParams,
) -> Result<Vec<crate::db::PhotoRecord>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    db.search_with_facets(
        &library_ids,
        params.query.as_deref(),
        params.camera_make.as_deref(),
        params.camera_model.as_deref(),
        params.media_type.as_deref(),
        params.limit.unwrap_or(200).min(500),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_photo_variant(
    state: State<'_, AppState>,
    photo_id: i64,
    name: String,
    edit_params: String,
) -> Result<crate::db::PhotoVariant, String> {
    if edit_params.len() > 512_000 {
        return Err("Edit params too large".into());
    }
    if serde_json::from_str::<serde_json::Value>(&edit_params).is_err() {
        return Err("Invalid edit params JSON".into());
    }
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() || trimmed_name.len() > 120 {
        return Err("Variant name must be 1-120 characters".into());
    }
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.create_variant(photo_id, trimmed_name, &edit_params)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_photo_variants(
    state: State<'_, AppState>,
    photo_id: i64,
) -> Result<Vec<crate::db::PhotoVariant>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.get_variants(photo_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_photo_variant(
    state: State<'_, AppState>,
    variant_id: i64,
) -> Result<(), String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    db.delete_variant(variant_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_duplicate_groups(
    state: State<'_, AppState>,
    threshold: Option<u32>,
) -> Result<Vec<Vec<i64>>, String> {
    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let roots = state.library_roots.lock().unwrap();
    let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
    db.find_duplicate_groups(&library_ids, threshold.unwrap_or(8))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_phash_indexing(state: State<'_, AppState>) -> Result<u64, String> {
    let photos = {
        let db_guard = state.db.lock().unwrap();
        let db = db_guard.as_ref().ok_or("No library loaded")?;
        let roots = state.library_roots.lock().unwrap();
        let library_ids: Vec<i64> = roots.iter().map(|(id, _)| *id).collect();
        db.get_photos_all_libraries(&library_ids, 5000, 0)
            .map_err(|e| e.to_string())?
    };

    let paths: Vec<(i64, String)> = photos
        .into_iter()
        .filter(|p| p.media_type == "photo")
        .map(|p| (p.id, p.path))
        .collect();

    let hashes = tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .filter_map(|(id, path)| {
                crate::curation::compute_phash_from_path(&path).map(|h| (id, h))
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;

    let db_guard = state.db.lock().unwrap();
    let db = db_guard.as_ref().ok_or("No library loaded")?;
    let mut n = 0u64;
    for (id, hash) in hashes {
        db.set_photo_phash(id, &hash).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowChromeInfo {
    pub os: String,
    pub is_tiling_wm: bool,
    pub desktop_env: String,
    pub prefer_window_controls: bool,
}

#[tauri::command]
pub fn get_window_chrome_info() -> WindowChromeInfo {
    let os = std::env::consts::OS.to_string();
    let desktop_env = std::env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| std::env::var("DESKTOP_SESSION"))
        .unwrap_or_default();

    let is_tiling_wm = if os == "linux" {
        let lower = desktop_env.to_lowercase();
        let has_tiling_env = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok()
            || std::env::var("SWAYSOCK").is_ok()
            || std::env::var("I3SOCK").is_ok()
            || std::env::var("NIRI_SOCKET").is_ok();
        let tiling_names = [
            "hyprland",
            "sway",
            "i3",
            "bspwm",
            "river",
            "niri",
            "dwm",
            "qtile",
            "awesome",
            "xmonad",
            "herbstluftwm",
            "leftwm",
        ];
        has_tiling_env || tiling_names.iter().any(|name| lower.contains(name))
    } else {
        false
    };

    let prefer_window_controls = match os.as_str() {
        "windows" | "macos" => true,
        "linux" => !is_tiling_wm,
        _ => false,
    };

    WindowChromeInfo {
        os,
        is_tiling_wm,
        desktop_env,
        prefer_window_controls,
    }
}

