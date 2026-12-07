# `galleria-core` Architecture

`galleria-core` is the UI-agnostic Rust application core shared by Galleria's native desktop UI (`crates/galleria-ui`, `iced 0.14`) and Android app (`crates/galleria-android-jni`, Kotlin/Compose).

## Core Rule

- **`lightcraft-*`** — light, pixels, colour science, codecs, GPU pipeline, and crash-safe catalogue primitives.
- **`galleria-core`** — Galleria's domain nouns & verbs, op-log persistence policy, zero-cloud LAN sync protocol, SQLite migration, and the typed public API consumed by frontends.
- **`crates/galleria-ui` / `android`** — presentation, input, windowing, and platform shell concerns only.

### Enforced Invariants
1. `#![forbid(unsafe_code)]` at the crate root.
2. **Zero UI dependencies**: `galleria-core/Cargo.toml` must never depend on `iced`, `egui`, `tauri`, `winit`, or any widget/windowing crate.
3. **One authoritative store**: `<library_dir>/catalog.snap` + `<library_dir>/catalog.log` (via `lightcraft-catalog`) is the sole source of truth for photos, albums, keywords/tags, ratings, flags, edits, and history.
4. **Single-writer discipline**: enforced by `catalog.lock` (`lightcraft_catalog::LibraryLock`). Two devices never share a library directory directly; they exchange bundles over LAN sync.
5. **Disposable caches**: thumbnails and preview frames (`lightcraft-preview`) are strictly derived caches. Deleting the cache directory is always safe and rebuilds cleanly from originals + catalogue state.

## Module Map

| Module | Responsibility |
| --- | --- |
| `lib.rs` | `#![forbid(unsafe_code)]`, crate exports, `ENGINE_VERSION` (`"lightcraft-0.22.0"`). |
| `develop.rs` | `DevelopSession` over LightCraft `v0.22.0` GPU/CPU pipeline: proxy decoding (`RawDecode`), `InProcessFrame` zero-IPC rendering for native UI, `GLRF` binary frames for Android/Tauri, full-res 8/16-bit exports (JPEG/PNG/WebP/TIFF/AVIF), XMP sidecars. |
| `domain.rs` | Galleria's product domain: `Room` (Photos, Darkroom, Frame, Boards, Exhibit), `FrameRecipe` + `.galleria-recipe.json` (`PortableRecipeFile`), `BoardProject` + deterministic slot layout solver, `ExhibitionScene`, `Chronicle` timeline/gear/geo analytics, `SmartAlbum`, and atomic `DomainStore` (`galleria-domain.json`, versioned). |
| `framing.rs` | Backwards-compatible re-exports of framing types from `domain.rs`. |
| `catalog.rs` | `LibraryCatalog` over `lightcraft-catalog`: single-writer `LibraryLock`, `Journal` (`FsStore` / `MemStore`), `Op`-based mutations with bounded inverse-op undo/redo stacks, explicit snapshot policy (`500` records or `2 MiB`), recursive folder import with progress callback + `AtomicBool` cancellation, search/filter/sort, albums, tags, favorites (`galleria:favorite` keyword), and virtual variants. |
| `preview.rs` | `ThumbnailService` over `lightcraft-preview::PreviewCache` (SipHash-128 content keys, memory LRU + sharded `.lcthumb` disk cache, safe to delete and rebuild). |
| `migration.rs` | Feature-gated (`sqlite-migrate`, default on desktop, disabled on Android) one-way, read-only, idempotent, resumable migrator from legacy v0.27.x SQLite (`galleria.db`) into the op-log catalogue. Leaves the original SQLite database untouched as backup. |
| `sync.rs` | Zero-cloud LAN sync protocol: RFC 1918 private-IP validation, pairing URI, constant-time token compare, collision-safe relative photo keys, and LWW `plan_bundle_ops` translating peer `LanSyncBundle` records into a single linear batch of local `Op`s (never splices foreign logs). |
| `service.rs` | Unified `GalleriaCore` façade combining `LibraryCatalog`, `DomainStore`, `DevelopSession`, and `ThumbnailService` into one UI-agnostic handle for `iced` and JNI consumers. |

## Persistence Layout on Disk

```text
<library_dir>/
  catalog.lock          # single-writer process lock (lightcraft-catalog)
  catalog.snap          # periodic full catalogue snapshot
  catalog.log           # fsynced JSONL op-log since last snapshot
  galleria-domain.json  # versioned Galleria recipes, boards, exhibitions, roots, sync timestamps
  migration-v027.json   # idempotent migration receipt (if migrated from SQLite)

<cache_dir>/previews/   # disposable derived thumbnail cache (lightcraft-preview, safe to delete)
```
