<div align="center">
  <img src="src-tauri/icons/icon.png" width="92" alt="Galleria Expressive app icon">
  <h1>Galleria Expressive</h1>
  <p><b>A gallery, darkroom, print atelier and exhibition space — for the photographs you actually keep.</b></p>
  <p><i>Material 3 Expressive craft meets a scene-referred Rust engine. Offline-first, on desktop and Android.</i></p>

  <p>
    <a href="https://github.com/ARYAN007H/galleria/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ARYAN007H/galleria?style=flat-square&color=5a56d6&label=release"></a>
    <a href="https://github.com/ARYAN007H/galleria/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/ARYAN007H/galleria/total?style=flat-square&color=5a56d6&label=downloads"></a>
    <a href="https://github.com/ARYAN007H/galleria/actions/workflows/release.yml"><img alt="Release workflow" src="https://img.shields.io/github/actions/workflow/status/ARYAN007H/galleria/release.yml?style=flat-square&label=build"></a>
    <a href="https://github.com/ARYAN007H/galleria/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/github/license/ARYAN007H/galleria?style=flat-square&color=5a56d6"></a>
    <img alt="Platforms" src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux%20%7C%20Android-5a56d6?style=flat-square">
  </p>

  <a href="docs/screenshots/photos.png">
    <img src="docs/screenshots/photos.png" width="100%" alt="Galleria's Photos view: a two-column mosaic of full-bleed photographs with floating Material 3 navigation">
  </a>
</div>

---

## Five rooms, one archive

Galleria treats a photo library as something to look at, not just store. One floating pill moves you between five focused studios — and every one of them works without a network connection.

| | Studio | What it does |
| --- | --- | --- |
| 🖼 | **Photos** | Mosaic, Museum Wall, Contact Sheet and List layouts. Albums, favourites, ratings, colour flags, EXIF search and a timeline that reads your archive. |
| 🎛 | **Darkroom** | LightCraft's scene-referred engine on the GPU. Tone, colour, curves, HSL, masks, healing, lens blur, grain and twelve film recipes. Non-destructive by design. |
| 🖼 | **Frame Atelier** | Eight archival mats with paper stocks, inks, border widths, bottom chins and typographic colophons. Finish a file like a print. |
| ▦ | **Boards** | Diptychs, asymmetric hero triptychs, editorial zine spreads and analog contact sheets — composed, cropped and captioned in place. |
| 🏛 | **Exhibition** | Hang the portfolio in an ambient-lit room with museum daylight, a warm gallery spot or midnight obsidian, curatorial placards and Auto Walk. |

---

## Screenshots

| Photos | Darkroom |
| --- | --- |
| ![Photos mosaic with Edit and Frame actions](docs/screenshots/photos.png) | ![Darkroom with live histogram and Light & Colour panel](docs/screenshots/darkroom.png) |

| Frame Atelier | Editorial Boards |
| --- | --- |
| ![Frame Atelier with an archival Leica M Minimal frame](docs/screenshots/frame-atelier.png) | ![Boards composing an Asymmetric Hero Triptych](docs/screenshots/boards.png) |

<div align="center">
  <a href="docs/screenshots/exhibition.png">
    <img src="docs/screenshots/exhibition.png" width="92%" alt="Exhibition mode with a framed photograph, plate placard and lighting presets">
  </a>
  <br>
  <sub><b>Exhibition mode</b> — Daylight · Warm Spot · Obsidian, with curatorial placards and Auto Walk.</sub>
</div>

---

## Download

Everything ships from the same tag on **[GitHub Releases](https://github.com/ARYAN007H/galleria/releases/latest)**.

| Platform | Packages |
| --- | --- |
| **Android** | `Galleria.Expressive_0.27.5_universal.apk` — arm64-v8a + x86_64, Android 8.0+ |
| **macOS** | `.dmg` for Apple Silicon and Intel |
| **Windows** | `.exe` (NSIS) and `.msi` |
| **Linux** | `.AppImage`, `.deb`, `.rpm` |

> Windows installers are signed with a SignPath Foundation certificate once the project's signing application is approved (see [Code signing policy](#code-signing-policy)). macOS and Linux binaries are unsigned, so Gatekeeper warns on first launch and the Linux packages rely on the published checksums. The Android APK is signed with a debug key — sideloadable and updateable in place, but not a production signing key yet.

### Install on Android

1. Download the universal APK from the latest release.
2. Allow installs from your browser or file manager when prompted.
3. Open the APK and install. The app indexes your library through MediaStore and keeps its catalogue in Room — locally.

## Code signing policy

**Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).**

The Windows `.msi` and `.exe` installers are built by GitHub Actions from the tagged
commit. Once the SignPath Foundation application is approved, every release is signed
through SignPath.io with one manual approval per release:

- **Committers and reviewers** — [ARYAN007H](https://github.com/ARYAN007H) (repository owner)
- **Approvers** — [ARYAN007H](https://github.com/ARYAN007H)

**Privacy policy** — this program will not transfer any information to other networked
systems unless specifically requested by the user or the person installing or operating it.
The only automatic request is an unauthenticated update check against the GitHub Releases
API; update downloads, offline model packs and LAN sync all happen only when you ask for
them. No account, no telemetry, no analytics, and your photos never leave the machine.

Full policy, verification steps and the list of signed artifacts: **[docs/code-signing.md](./docs/code-signing.md)**.

---

## The engine

The desktop app is a **Tauri 2** shell around **Svelte 4** and **Rust**; the Android app is **Kotlin + Jetpack Compose** on the same headless engine through JNI.

- **Develop pipeline** — [LightCraft](https://github.com/storytold/lightcraft) `galleria-core`: 32-bit float, scene-referred, linear Rec.2020 → OkLCh, rendered with **wgpu** (Vulkan, Metal, DX12) with a CPU fallback.
- **Storage** — SQLite catalogue, OS-cache thumbnails and XMP sidecars. Edits are LightCraft `DevelopSettings` JSON, never baked pixels.
- **Formats** — JPEG, PNG, WebP and TIFF export; DNG, CR2/CR3, NEF, ARW, RAF, ORF and RW2 demosaiced natively.
- **Design** — Material 3 Expressive tonal palettes, true light and dark surfaces, and a separate neutral-charcoal darkroom.
- **Privacy** — no account, no telemetry, no cloud round-trip. The library never leaves the machine.

```
src/                  Svelte 4 UI, stores and DevelopSettings mirror
src-tauri/            Tauri shell, SQLite, scanning, thumbnails
  src/develop.rs      LightCraft render cache + export
android/              Kotlin + Compose app (JNI → galleria-core)
crates/               galleria-core and galleria-android-jni
website/              the site in website/ (GitHub Pages)
```

---

## Build from source

**Prerequisites:** Node.js 18+, Rust, and Tauri's platform dependencies. Android builds also need JDK 17, SDK 35 and the NDK.

```bash
# Frontend only (Tauri APIs are mocked, runs in a browser)
npm install
npm run dev

# Full desktop app
npm run tauri:dev

# Production bundles
npm run build
npm run tauri:build
```

The LightCraft engine is consumed from the sibling checkout expected at `../lightcraft/` (see `docs/lightcraft-engine-swap.md`). CI checks out the pinned commit automatically.

### Verification

```bash
npm run check                  # svelte-check (authoritative frontend typecheck)
cd src-tauri && cargo check    # Rust shell
cargo test                     # develop pipeline smoke tests
cd android && ./gradlew test   # Kotlin unit tests
```

Every release is built by GitHub Actions from the tag: four desktop jobs plus an Android job that cross-compiles the JNI library with `cargo ndk`, assembles a signed release APK and attaches it to the same release.

---

## Design notes

- **Material 3 Expressive** — dynamic tonal palettes, large shapes, a floating navigation pill, and motion that stays out of the way.
- **Apple Photos calm** — airy surfaces and a library that is pleasant to browse at speed.
- **Editorial typography** — colophons, plate numbers and print proportions in Frame and Exhibition.
- **Darkroom neutrality** — a dedicated charcoal workspace so colour judgement is not coloured by the chrome.

Read [vision.md](./vision.md) for the longer design thesis and [docs/](./docs) for engine and workflow notes.

---

<div align="center">
  <sub>Apache-2.0 · Built offline, on purpose · <a href="https://aryan007h.github.io/galleria/">Website</a> · <a href="https://github.com/ARYAN007H/galleria/releases/latest">Download</a></sub>
</div>
