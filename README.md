<div align="center">
  <h1>Galleria Expressive</h1>
  <p><b>A personal art museum, print atelier, and LightCraft v0.21 darkroom built with Tauri 2 + Svelte.</b></p>
  <p><i>Apple Photos calm meets Material 3 Expressive craft — fast, offline-first, and built to give your photos a second life.</i></p>
</div>

<p align="center">
  <img alt="Galleria Expressive — Luminous Mosaic Gallery with Floating Material 3 Expressive Navigation Pill" src="docs/screenshots/gallery.png" width="90%">
</p>

---

## Why Galleria Expressive?

Most gallery apps stop at a grid of thumbnails. **Galleria Expressive** brings together four focused studios behind a single floating Material 3 Expressive pill—keeping the chrome out of the way so only your photographs matter:

- **Photos** — Airy Apple Photos polish with Material 3 Expressive tonal palettes (`Pure`, `Lavender`, `Sage`, `Coral`) in both Light and Dark modes, four layout rhythms (`Mosaic`, `Museum Wall`, `Contact Sheet`, `List`), side-by-side Survey comparison, culling flags/ratings, Chronicle Atlas timeline, and a single floating filter popover.
- **Darkroom (LightCraft v0.21)** — Color-neutral studio workspace powered by the decoupled headless Rust `galleria-core` crate with GPU wgpu rendering, HDR headroom mode, Lens Blur bokeh with 5 aperture shapes, Point Color swatch grading, 3-Way + Global Color Grading wheels, interactive RGB Tone Curves, 8-band HSL / B&W mixer, Process V4 film grain, Upright geometry, Brush / Radial / Linear / Range / AI masks, Heal & Clone spot removal, 12 curated Film Recipes + custom presets, batch Copy/Paste/Sync, and XMP sidecar export.
- **Frame Atelier** — Give finished edits archival presence with 8 customizable EXIF camera frames (`Leica M Minimal`, `Fujifilm Recipe`, `Hasselblad 6×6`, `Polaroid SX-70`, `Archival Museum Mat`, `35mm Film Strip`, `Gallery Floating Shadow`, `Borderless`), paper cotton grain, drag-and-snap typography/signature/PNG logo watermarks, reusable frame presets, and HiDPI PNG/JPG print exports.
- **Editorial Boards & Exhibition Mode** — Compose diptychs, asymmetric hero triptychs, editorial zine spreads, and 12-frame analog contact sheets, or hang your portfolio in an interactive ambient-lit **Exhibition** room (`Museum Daylight`, `Warm Gallery Spot`, `Midnight Obsidian`) with curatorial placards and Auto Walk.

---

## Screenshots

| Luminous Light Gallery | Lavender Dark Tonal Surface |
| --- | --- |
| ![Light Mosaic Gallery](docs/screenshots/gallery.png) | ![Dark Lavender Mosaic Gallery](docs/screenshots/gallery-dark.png) |

| Darkroom · LightCraft v0.21 | 3-Way & Global Color Grading |
| --- | --- |
| ![Darkroom Basic Editor](docs/screenshots/editor.png) | ![Color Grading Wheels](docs/screenshots/color-grading.png) |

| Print & Frame Atelier | Editorial Storyboards |
| --- | --- |
| ![Print and Frame Atelier](docs/screenshots/frame-atelier.png) | ![Editorial Storyboards](docs/screenshots/storyboards.png) |

<p align="center">
  <img alt="Exhibition Mode with Warm Gallery Spot lighting and curatorial wall placard" src="docs/screenshots/exhibition.png" width="88%">
</p>

---

## Architecture & Tech Stack

- **Frontend:** Svelte 4 + TypeScript + Tailwind CSS + Vite
- **Desktop Runtime:** Tauri 2 + Rust
- **Headless Develop Engine (`galleria-core`):** Decoupled Rust library crate isolating LightCraft v0.21 develop pipelines, zero-base64 GLRF binary previews, SQLite cataloging, XMP sidecars, and Lightroom Classic (`.lrcat`) import from the Tauri UI shell.
- **Design System:** Apple Photos clarity × Material 3 Expressive floating pill navigation, dynamic tonal surface palettes, and dedicated neutral charcoal Darkroom surfaces.

---

## Getting Started

### Prerequisites
- Node.js 18+
- Rust & Cargo (for desktop Tauri builds)
- Tauri CLI (`cargo install tauri-cli`)

### Run Locally (Web Preview)
```bash
npm install
npm run dev
```

### Run Desktop App (Tauri 2 + Rust)
```bash
npm install
npm run tauri:dev
```

### Build for Production
```bash
npm run build        # Web bundle
npm run tauri:build  # Native desktop binary
```

### Run Unit Tests
```bash
npx tsx --test src/lib/editing/developSettings.test.ts src/lib/framing/frameEngine.test.ts src/lib/storyboards/storyboardLayout.test.ts
```

---

## Vision & Roadmap

Read [vision.md](./vision.md) for the design philosophy and long-term direction of Galleria Expressive.
