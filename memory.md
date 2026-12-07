# Galleria Expressive — Architecture & Session Memory

> Living engineering notebook for the `testing-rustgui-and-lightcraft-core` migration (#67, #69, #70, #71).
> Keep this updated after every major discovery, schema decision, crate change, and verification run so no context is lost across sessions.

---

## 1. Environment & Repository Facts

- **GitHub repo**: `ARYAN007H/galleria`
- **Active working branch**: `testing-rustgui-and-lightcraft-core` (branched from `main` @ `198dbd717cba4345e6c8563271ca66c66cb1489d`)
- **Tracked Issues**:
  - **#67**: Engine pin audit — move from LightCraft `0.14.0` (`662df66`) to **`v0.22.0` stable** (`84fad67b66816941bd8b35adf86f60ec5155413c`)
  - **#69**: `galleria-core` becomes the home of Galleria's vision (domain nouns/verbs, LAN sync protocol, persistence policy, UI-agnostic public API for both `iced` and Android JNI; `#![forbid(unsafe_code)]`; zero UI crate deps)
  - **#70**: Adopt `lightcraft-catalog` (op-log `catalog.snap` + `catalog.log`, `catalog.lock`), `lightcraft-engine`, and `lightcraft-preview` as Galleria's backend, with lossless one-way SQLite → op-log migration
  - **#71**: Replace Tauri/Svelte desktop shell with native Rust + `iced 0.14` + `iced_anim 0.3.1` + `animate 0.8.0` with **exact 1:1 visual parity** to the current desktop GUI
- **Sandbox Toolchain & CI Rule**:
  - AI Studio container has **4 GB RAM / 0 swap**. Compiling all ~520 Rust crates (`wgpu 30` + `lightcraft-*` + `rusqlite`) locally OOMs and restarts the container.
  - **Rule**: Never compile Rust workspace locally in this container. Push commits to `testing-rustgui-and-lightcraft-core` and use GitHub Actions (`.github/workflows/core-rust-ci.yml` + `.github/workflows/android.yml`) on `ubuntu-24.04` runners for all `cargo check`, `cargo test`, `cargo clippy`, and `cargo-ndk` verification.
  - LightCraft pinned commit: tag **`v0.22.0`** (`84fad67b66816941bd8b35adf86f60ec5155413c`).

---

## 2. Critical Technical Discoveries

### LightCraft v0.22.0 Facts (verified from `/app/lightcraft`)
- Workspace version: `0.22.0`, Rust `edition = "2024"`, MSRV `1.95` (our toolchain is `1.100.1`).
- **`wgpu` version**: `wgpu = "30"` (`30.0.2`).
- **`lightcraft-gpu` device handover**: Exposes `lightcraft_gpu::adopt_window_device(device, queue, info)` and `render_display(...)` — built for `wgpu 30`.
- **Breaking API diff from `0.14.0` → `0.22.0`** (verified via `cargo check` on `crates/galleria-core`):
  - Only 3 errors in existing `develop.rs`: `lightcraft_engine::files::load_vec(bytes, max_edge, RawDecode::default())` now takes a 3rd `RawDecode<'_>` parameter (from `lightcraft_engine::media::RawDecode`).
  - Everything else (`DevelopSettings`, `RenderRequest`, `StageCache`, `lightcraft_engine::media::develop`, `lightcraft_pipeline::auto::*`, `lightcraft_codecs::encode::*`, `lightcraft_meta::write_xmp_lc`, `lightcraft_engine::sidecar::*`) compiled cleanly!
- **`lightcraft-catalog` v0.22.0**:
  - Op-log journal: `Journal::open(Box::new(FsStore::open(dir)?))` → `(Journal, Catalog, LoadReport)`.
  - Single-writer lock: `LibraryLock::acquire(dir, "galleria")` (writes/holds `catalog.lock`).
  - Mutations: `Catalog::apply(op) -> Result<Op>` returns the exact inverse `Op` (used for undo/redo!).
  - Persistence: `Journal::append(&ops)` fsyncs before returning; supports `snapshot(&catalog)` and `snapshot_in_background(&catalog)` + `poll()`/`wait()`.
  - Versioning: refuses newer catalog versions cleanly (`CatalogError::Newer`) without touching files.
  - Queries: `Catalog::query(&Filter, &Sort)`, `date_groups()`, `keywords()`, `album_photos()`, `album_count()`.
  - `Photo` has `versions: Vec<Version>`, `history: Vec<HistoryStep>`, `develop: Arc<DevelopSettings>`, `meta: Meta` (full EXIF + GPS + keywords + title/caption), `rating: u8`, `flag: Flag`, `label: Option<ColorLabel>`, `deleted: bool`, `content_hash: Option<String>`.
- **`lightcraft-preview` v0.22.0**:
  - `PreviewCache::with_disk(mem_bytes, dir, disk_bytes)` / `PreviewCache::memory(mem_bytes)`.
  - Uses `Hash128` (SipHash-1-3) + memory `Lru` + sharded `.lcthumb` `DiskCache` with `CACHEDIR.TAG` and background deferred JPEG writer.
  - `JobPool<S, R>` for prioritized background rendering.

### `iced 0.14.0` vs LightCraft `wgpu` Compatibility (CRITICAL)
- `iced 0.14.0` (`iced_wgpu 0.14.0`) depends on **`wgpu ^27.0`**.
- `lightcraft-gpu 0.22.0` depends on **`wgpu 30`**.
- `iced_anim 0.3.1` targets `iced_core ^0.14` / `iced_widget ^0.14.2` (springs, presets like `Motion::BOUNCY`).
- `animate 0.8.0` provides framework-agnostic springs/tweens for scroll inertia and shader motion.
- **Implication**: Cargo compiles `wgpu 27` (for `iced`) and `wgpu 30` (for `lightcraft-gpu`) side by side cleanly without conflict. However, we **cannot** pass `iced`'s `wgpu 27` `Device` directly into `lightcraft_gpu::adopt_window_device(wgpu_30::Device)` until `iced` upgrades to `wgpu 30`.
- **Architecture seam**: `galleria-core::develop::DevelopSession::render_frame(...)` returns an in-process `InProcessFrame { width, height, rgba: Arc<Vec<u8>>, histogram, hdr }` (zero IPC, zero Base64, zero temp-file JPEG). `iced` uploads the RGBA buffer directly to `iced::widget::image::Handle::from_rgba` or custom WGSL `widget::shader` (`queue.write_texture`), keeping draft latency well under a single 120Hz frame while allowing a drop-in swap to direct `wgpu::Texture` sharing once `iced` moves to `wgpu 30`.

### Android JNI Invariants (MUST KEEP INTACT)
- Crate: `crates/galleria-android-jni` (`libgalleria_android.so`, `cdylib`).
- Uses `galleria-core = { path = "../galleria-core", default-features = false }` so Android does **not** pull in desktop-only `rusqlite` migration C code.
- Exported JNI symbols in `Java_com_galleria_android_engine_NativeLightCraftBridge_*` (NEVER break or rename):
  1. `nativeEngineVersion` → update to `"lightcraft-0.22.0-android"`
  2. `nativeNextTicket`
  3. `nativeLoadBytes`
  4. `nativeUnload`
  5. `nativeRenderPreview` (GLRF binary packet: magic `"GLRF"`, w u32 LE, h u32 LE, histJsonLen u32 LE, hist JSON, raw RGBA8)
  6. `nativeAutoEnhance`
  7. `nativeExportBytes`
  8. `nativeSerializeXmp`
  9. `nativeParseXmp`
- All `extern "system"` functions remain wrapped in `std::panic::catch_unwind` with strict byte-size bounds.

---

## 3. Canonical Persistence & Schema Policy (#69 + #70)

1. **Catalogue State (Canonical, Authoritative)**:
   - Stored in `<library_dir>/catalog.snap` + `<library_dir>/catalog.log` via `lightcraft-catalog`.
   - Protected by single-writer `<library_dir>/catalog.lock` (`LibraryLock`).
   - All mutations apply through `Op`s (`Catalog::apply` → inverse `Op` → `Journal::append`).
   - Explicit snapshot policy: trigger snapshot when `log_records >= 500` or `log_bytes >= 2 * 1024 * 1024` (background snapshot supported via `Journal::snapshot_in_background`).
   - Favorites mapping: stored via a reserved keyword `"galleria:favorite"` in `Photo.meta.keywords` (so it survives op-log replay, XMP roundtrips, and never collides with LightCraft Pick/Reject culling flags, while still queryable via `Filter::keyword`).
2. **Galleria Creative Domain State (Canonical, Versioned)**:
   - Stored in `<library_dir>/galleria-domain.json` (schema `version: 1`, atomic write via `.tmp` + `sync_all` + `rename`).
   - Owns: saved `FrameRecipe` presets, `BoardProject` storyboards, `ExhibitionScene` configs, custom `SmartAlbum` definitions, registered library root paths, and per-photo LAN sync mutation timestamps (`sync_timestamps: HashMap<String, i64>`).
   - Portable shareable recipes use `.galleria-recipe.json` (`PortableRecipeFile`, schema `version: 1`).
3. **Disposable Derived Caches**:
   - Thumbnails & preview frames live in `<cache_dir>/previews/` via `lightcraft-preview::PreviewCache` (`DiskCache` + `CACHEDIR.TAG`). Deleting this folder is always safe and rebuilds cleanly.
4. **One-Way SQLite Migration (`galleria.db` → Op-Log)**:
   - Implemented in `galleria-core::migration` behind Cargo feature `sqlite-migrate` (default-on for desktop, off for Android).
   - Opens legacy SQLite strictly **read-only** (`SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX`) — NEVER modifies or deletes the original `.db` file (stays on disk as downgrade backup).
   - Resumable & idempotent: tracks migrated source file paths and writes a marker `<library_dir>/migration-v027.json`; re-running skips already-imported paths/albums without duplicating records.
   - Migrates: `library` roots, `photos` (path, filename, folder_rel, taken_at, modified_at, media_type, size, dimensions, EXIF/GPS, `is_favorite`, `is_deleted`, `edit_params` supporting both snake_case and legacy camelCase), `tags` + `photo_tags` → keywords, `albums` + `album_photos` → `Album`s, `photo_variants` → `Photo::versions`.
5. **Zero-Cloud LAN Sync (#69 + #70)**:
   - Pure protocol in `galleria-core::sync` (no HTTP/Tauri deps).
   - Incoming `LanSyncBundle` is compared against local `Catalog` + `sync_timestamps` using Last-Writer-Wins (LWW) and translated into a `Vec<Op>` (`Op::SetRating`, `Op::SetFlag`, `Op::SetDevelop`, `Op::SetMeta`) applied inside a **single `Journal` transaction**. Never splices foreign logs.

---

## 4. Exact 1:1 Desktop UI Parity Reference (from User Screenshots)

Saved reference screenshots in `/public/assets/aistudio/`:
- **`2_28278c5e.png` — Room 1: Photos**
  - Warm ivory/alabaster M3 Expressive light canvas (`#FAF5F0`-ish warm blush/cream surface, white elevated photo cards with rounded corners).
  - Top bar: bold `Photos` + muted count (`2009`) on left; right cluster: rounded `Search` pill, lilac/indigo tonal `Library` button with folder icon, circular `⌘K`, filter sliders, dark/light moon toggle, gear settings button.
  - Main area: 2-column archival framed cards — large rounded photo inside generous white card border, serif filename (`liquid2.jpg`), subtle metadata (`01 · Wallpapers · 3840 × 2160`), and right-aligned `Edit` (tonal) + `Frame` (indigo tint) pills.
  - Floating centered bottom pill dock: `Photos | Frame | Boards | Exhibit` (active pill highlighted in soft indigo/lavender).
- **`5_a33f4785.png` — Room 2: Darkroom**
  - Deep obsidian dark studio theme (`#0C0D10` canvas, `#16181D` floating docks).
  - Top bar: circular `←` back button + bold filename & subtitle (`lofoten-sundown.jpg` / `Wallpapers · 3840 × 2160`); center floating pill (`Original | Split | Fit | Undo | Redo`); right actions (`Frame`, `Save`, bright sky-blue `Export`).
  - Center: live GPU-developed photo preview with rounded corners over matte dark canvas.
  - Bottom: horizontal scrollable filmstrip of library thumbnails.
  - Right inspector panel: live RGB + Luminance histogram (`RGB · LUMINANCE`, `SDR sRGB` header), 6 icon+label tool tabs (`Adjust`, `Recipes`, `Crop`, `Masks`, `Heal`, `History`), collapsible `Light & Color` card (`Color | B&W` segmented toggle, `HDR`, `Auto` sparkle button, `WHITE BALANCE` dropdown + `Temp`/`Tint` sliders with numeric boxes, `TONE` + `Reset` + `Exposure`/`Contrast`/`Highlights`/`Shadows`/`Whites`/`Blacks` sliders), sticky bottom bar (`Copy`, `Paste`, blue `Sync`, `Reset`).
- **`4_447e5fbf.png` — Room 3: Frame Atelier**
  - Warm light M3 Expressive surface matching Photos/Boards.
  - Left vertical scrollable photo strip with indigo ring around selected photo.
  - Top bar: serif `Frame` + filename · aspect (`marina-bay-sands.png · ORIGINAL`); right buttons: `Darkroom`, `Batch Frame`, `JPG`, solid indigo `PNG`.
  - Center: live archival print preview with drop shadow (e.g. Leica M Minimal border, red dot accent, `Digital Camera / Prime Lens`, `35mm · f/2.0 · 1/250s · ISO 400`, `Wallpapers · 2026-04-24`).
  - Right sidebar: 4 segmented tabs (`Frames`, `EXIF`, `Watermark`, `Presets`); `ARCHIVAL FRAMES` 2×4 template cards (Leica M Minimal, Fujifilm Recipe, Hasselblad 6×6, Polaroid SX-70, Archival Museum, 35mm Film Strip, Gallery Floating, Borderless Print); `PRINT ASPECT RATIO` (`AUTO`, `4:5`, `1:1`, `3:2`, `16:9`); `PAPER STOCK & INK` chips (`Warm Ivory`, `Museum Cotton`, `Linen Sand`, `Obsidian Slate`, `Darkroom Black`); sliders (`Border Width`, `Bottom Chin`, `Print Drop Shadow`, `Inner Border`, `Corner Radius`, `Paper Grain`).
- **`1_799a9e65.png` — Room 4: Boards (Storyboard Studio)**
  - Left vertical photo tray with indigo checkmark badges on active slots.
  - Top bar: serif `Boards` + template/slot subtitle (`Asymmetric Hero Triptych · Slot 3/3`); right buttons: `Shuffle`, solid indigo `PNG`.
  - Center: elevated archival mat canvas (`Autumn Monograph` / `Series IV · Archival Pigment Prints`) with numbered multi-slot frames (`01`, `02`, `03`), hint pill below (`Drag inside any slot to reframe · Drag photos from tray to drop`).
  - Right sidebar: `LAYOUT TEMPLATES` list (Horizontal Diptych `2F`, Vertical Diptych `2F`, Gallery Triptych `3F`, Asymmetric Hero Triptych `3F`, Editorial Zine Spread `3F`, 3-Slide 4:5 Carousel `3F`, Analog Contact Sheet `12F`), `Slot N Framing` card (`Swap`, reset, `Crop Zoom` slider), `EDITORIAL COLOPHON` (`Series Title`, `Subtitle / Edition`).
- **`3_351f4785.png` — Room 5: Exhibit**
  - Full-bleed gallery wall with ambient vignette lighting.
  - Top-left mood pills: `Daylight`, `Warm Spot`, `Obsidian`.
  - Top-right pills: `Auto Walk`, `Edit`, `Frame`.
  - Center: framed artwork on left/center with deep soft shadow + museum wall placard on right (`PLATE 01 / 2009`, serif title `liquid2.jpg`, thin rule, `Wallpapers · 2026-04-24`).
  - Left/right circular navigation arrows (`‹`, `›`), bottom pagination dots with active amber dash + `+1994` overflow counter, floating bottom pill dock.

---

## 5. Multi-Phase Execution Plan

### Phase 1: Core Upgrade, Op-Log Backend & Domain Architecture (#67 + #69 + #70) — **COMPLETE & VERIFIED GREEN**
1. Added root Cargo workspace (`Cargo.toml` with `[profile.dev.package."*"] opt-level = 2` and `[profile.release]` thin LTO/strip) uniting `crates/galleria-core` and `crates/galleria-android-jni` (keeping `src-tauri` compatible until retirement).
2. Upgraded `crates/galleria-core` to LightCraft **`v0.22.0`** (`84fad67b`), fixed engine version strings (`"lightcraft-0.22.0"`), added `InProcessFrame` zero-IPC render output.
3. Built `galleria-core` modules (`#![forbid(unsafe_code)]`, zero UI dependencies enforced by CI `cargo tree` check):
   - `domain`: `Room`, full `FrameRecipe` + `.galleria-recipe.json`, `BoardProject` + layout solver, `ExhibitionScene`, `Chronicle` analytics/clusters, `SmartAlbum`, atomic `DomainStore`.
   - `catalog`: op-log `LibraryCatalog` wrapping `lightcraft-catalog` (`Journal`, `FsStore`, `LibraryLock`, undo/redo via inverse `Op`s, explicit snapshot policy, folder import with progress & cancellation, search/filter/sort, albums, tags, favorites, variants).
   - `preview`: disposable `ThumbnailService` wrapping `lightcraft-preview::PreviewCache` (`DiskCache` + memory LRU).
   - `migration`: read-only, resumable, idempotent SQLite v0.27.x → op-log migrator (behind `sqlite-migrate` feature).
   - `sync`: zero-cloud LAN sync protocol, pairing validation, and LWW → `Vec<Op>` batch translator.
   - `service`: unified `GalleriaCore` façade callable from both `iced` and Android JNI.
4. Kept `crates/galleria-android-jni` 100% intact (all 9 JNI symbols preserved, `default-features = false` without SQLite C lib, arm64-v8a `.so` + Kotlin unit tests + Debug APK all green).
5. Updated CI workflows (`core-rust-ci.yml`, `android.yml`, `build.yml`, `release.yml`) LightCraft pin to `84fad67b66816941bd8b35adf86f60ec5155413c` (`v0.22.0`).
6. Passed all 6 integration tests (`core_integration.rs`) with 0 warnings in 0.04s on GitHub Actions.

### Phase 2: Native Rust + `iced 0.14` Desktop UI (`crates/galleria-ui`) (#71) — **BUILT & COMPILING GREEN ON CI**
Implemented in `crates/galleria-ui` (~8,202 LOC, `iced 0.14`, `iced_anim 0.3.1`, `animate 0.8.0`, `rfd 0.15`) and wired into the root Cargo workspace + `.github/workflows/core-rust-ci.yml`:
- `src/main.rs` (222 LOC): iced 0.14 application entrypoint, keyboard shortcuts, window subscriptions, animation tick loop.
- `src/state.rs` (2,110 LOC): full Elm/TEA state & message reducer wired directly to `galleria-core` (`GalleriaCore`, op-log catalog, undo/redo, async folder import, develop rendering, framing, boards, exhibit auto-walk, SQLite migration trigger, modals, `⌘K` palette).
- `src/theme.rs` (675 LOC): M3 Expressive design system (warm ivory light & obsidian dark tonal palettes, elevation shadows, pill/card/slider styles).
- `src/compositor.rs` (646 LOC): archival Frame Atelier print compositor & Boards multi-slot PNG/JPG export compositor.
- `src/icons.rs` (63 LOC): vector icon set.
- `src/views/photos.rs` (877 LOC): Room 1 (2-col archival grid, search, library bar, filter bar, Edit/Frame pills, Chronicle Atlas hook).
- `src/views/darkroom.rs` (1,251 LOC): Room 2 (obsidian studio, top bar Original/Split/Fit/Undo/Redo + Frame/Save/Export, live preview, filmstrip, 6 tool tabs, Light & Color sliders, Copy/Paste/Sync/Reset bar).
- `src/views/frame.rs` (605 LOC): Room 3 (left photo strip, archival framed preview, 4-tab inspector Frames/EXIF/Watermark/Presets, 8 frame templates, aspect ratios, paper stock chips, sliders).
- `src/views/boards.rs` (546 LOC): Room 4 (left tray with checkmarks, mat colophon canvas, 7 storyboard layout templates, Slot Framing Swap/Reset/Zoom, Editorial Colophon inputs).
- `src/views/exhibit.rs` (355 LOC): Room 5 (Daylight/Warm Spot/Obsidian moods, Auto Walk, framed print + museum wall placard, arrows, pagination dots).
- `src/views/modals.rs` (575 LOC): `⌘K` command palette, Settings, Chronicle Atlas, Export dialog, Library/Migration flows.
- `src/widgets/bottom_pill.rs` (83 LOC) & `src/widgets/histogram.rs` (182 LOC): centered floating bottom room pill dock & live RGB+Luminance histogram canvas widget.

### Phase 3: Cross-Platform Binaries, E2E, Visual Parity & Android #68 — **COMPLETE & VERIFIED GREEN**
1. Built and verified downloadable stripped release binaries for **Linux x86_64**, **Windows x86_64**, **macOS arm64**, and **Android Debug APK** via GitHub Actions (`.github/workflows/iced-desktop-build.yml` & `.github/workflows/android.yml`).
2. Executed full headless E2E verification (`--verify-e2e`: LightCraft `v0.22.0` develop/export, all 8 Frame templates, all 7 Boards templates, op-log replay & undo/redo, LAN sync LWW) on **all 3 desktop OSes** + locally on the downloaded Linux binary (`1760.9 ms`, exit `0`).
3. Captured live `1360×860` screenshots of all 5 rooms (`Photos`, `Darkroom`, `Frame`, `Boards`, `Exhibit`) from the running `iced 0.14` binary, audited against all 5 Svelte reference screenshots, fixed all 6 visual/layout discrepancies (`ContentFit::Cover` overflow via SDF rounded pre-cropping, Exhibit mat aspect fit, Frame single Leica red dot + scrollbar clearance, Boards tray checkmarks + micro `01`/`02`/`03` numerals + above-the-fold colophon, zero-decode raster dimensions in `catalog.rs`, gear cog Settings SVG), and re-verified all 5 polished screenshots at exact 1:1 parity.
4. Fixed **Android Issue #68** (`DarkroomDraftRecovery.kt` + 5 JUnit regression tests) so `"Unsaved edits found"` never loops during slider edits, and wired live `nativeEngineVersion()` (`LightCraft v0.22.0 Native Rust Engine`) cleanly into Android Settings/Develop while preserving all 9 JNI symbols.
5. **Next optional step (after user testing)**: Retire legacy `src/`, `src-tauri/`, `tauriMock.ts`, `browserEngine.ts` once user signs off on the downloadable binaries.

---

## 6. Verification Log

- **2026-12-07**:
  - Verified LightCraft `v0.22.0` (`84fad67b66816941bd8b35adf86f60ec5155413c`) exact API details via CI:
    - `lightcraft_engine::files::load_vec(bytes, max_edge, RawDecode::default())` (3 args).
    - `DevelopSettings::from_untrusted_json(&val)` parses and clamps untrusted/migrated/peer JSON safely via `keep_in_range`.
    - `lightcraft_catalog::Version` includes `auto: bool` field.
    - `lightcraft_preview::Hasher128` exposes `str(...)` and `u64(...)` (no `u32(...)`).
  - Confirmed `iced 0.14.0` (`wgpu ^27`), `iced_anim 0.3.1`, `animate 0.8.0` on crates.io; LightCraft `v0.22.0` uses `wgpu 30.0.2`.
  - **Final All-Green Verification** on branch `testing-rustgui-and-lightcraft-core` @ commit `473b7289ac7942872514b36343afb5052bca7936`:
    - `Galleria Core Rust CI` (Run `47885117717`): **PASS** (`core-and-jni` — zero UI crate deps in `galleria-core`, `--no-default-features`, full workspace tests).
    - `Native Iced Desktop Release, E2E & Visual Audit` (Run `47885117727`): **PASS** (`linux-iced`, `windows-iced`, `macos-iced` — all 3 passed `--verify-e2e`).
      - Downloadable artifacts: `galleria-iced-linux-x86_64` (**20.80 MB**), `galleria-iced-macos-aarch64` (**16.39 MB**), `galleria-iced-windows-x86_64` (**20.06 MB**), `galleria-iced-visual-report` (**1.59 MB**, containing `benchmark.json` + all 5 `1360×860` PNGs).
    - `Android Build & Test` (Run `47885117611`): **PASS** (`android` — `libgalleria_android.so` arm64-v8a + Kotlin unit tests including 5 `DarkroomDraftRecoveryTest` cases + Debug APK).
      - Downloadable artifact: `galleria-android-debug-apk` (**44.55 MB**).
    - **Verified Release Benchmarks (`benchmark.json` from Run `47885117727`)**:
      - `coldCoreOpenMs`: `0.65 ms` | `catalogImport100Ms`: `2.17 ms` | `catalogQuery100Us`: `81.9 µs`
      - `darkroom4kLoadMs`: `210.03 ms` | `darkroom4kDraftP50Ms`: `13.98 ms` (`71.12 FPS` interactive 4K scrubbing!) | `darkroom4kFullRenderMs`: `125.66 ms` | `darkroom4kJpegExportMs`: `814.28 ms`
      - `frameAtelier1600Ms`: `12.02 ms` | `boardsTriptych1600Ms`: `3.28 ms` | `thumbWarmHitUs`: `43.01 µs` | `processRssMb`: `240.99 MB`
    - **Local Linux Release Binary E2E**: Downloaded `galleria-iced-linux-x86_64`, executed `./galleria-expressive --verify-e2e` → `EXIT 0` in `1760.9 ms`.
    - **5-Room Visual Parity Audit**: Visually inspected all 5 freshly rendered PNGs (`photos.png`, `darkroom.png`, `frame.png`, `boards.png`, `exhibit.png`) side-by-side against Svelte references (`1_799a9e65.png` .. `5_a33f4785.png`) — confirmed exact 1:1 visual & aesthetic match across all 5 rooms.



