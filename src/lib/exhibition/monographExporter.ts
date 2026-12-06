// ── Static Exhibition Monograph Exporter ──
// Generates a self-contained single-file HTML art exhibition (`galleria-monograph.html`)
// with embedded photography, keyboard navigation, and Daylight / Warm Spot / Obsidian gallery moods.

export type ExhibitionMood = 'daylight' | 'warm' | 'obsidian';

export interface MonographPlate {
    title: string;
    caption: string;
    exifLine: string;
    imageDataUrl: string;
}

export interface MonographOptions {
    title: string;
    subtitle: string;
    curatorNote?: string;
    mood: ExhibitionMood;
    plates: MonographPlate[];
}

function escapeHtml(text: string): string {
    return text
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

export function sanitizeImageSrc(src: string): string {
    const trimmed = src.trim();
    const lower = trimmed.toLowerCase();
    // Explicitly block SVG data URIs (script-capable) and protocol-relative URLs
    if (lower.startsWith('data:image/svg') || trimmed.startsWith('//')) {
        return '';
    }
    if (
        lower.startsWith('data:image/jpeg;') ||
        lower.startsWith('data:image/png;') ||
        lower.startsWith('data:image/webp;') ||
        lower.startsWith('data:image/avif;') ||
        lower.startsWith('data:image/gif;') ||
        lower.startsWith('https://') ||
        lower.startsWith('http://') ||
        trimmed.startsWith('./') ||
        (trimmed.startsWith('/') && !trimmed.startsWith('//'))
    ) {
        return escapeHtml(trimmed);
    }
    return '';
}

/**
 * Produce a complete, offline-ready single-file HTML exhibition monograph.
 */
export function generateStaticMonographHtml(opts: MonographOptions): string {
    const title = escapeHtml(opts.title.trim() || 'Galleria Exhibition');
    const subtitle = escapeHtml(opts.subtitle.trim() || 'Curated Photographic Monograph');
    const note = opts.curatorNote ? escapeHtml(opts.curatorNote.trim()) : '';

    const moodPalette: Record<ExhibitionMood, { bg: string; fg: string; muted: string; frame: string }> = {
        daylight: { bg: '#f4f2ee', fg: '#1c1a17', muted: '#6b655e', frame: '#ffffff' },
        warm: { bg: '#191512', fg: '#f3ece2', muted: '#a99d8d', frame: '#26211c' },
        obsidian: { bg: '#0c0c0f', fg: '#f5f5f7', muted: '#8e8e98', frame: '#16161b' },
    };

    const p = moodPalette[opts.mood] ?? moodPalette.obsidian;

    const platesHtml = opts.plates
        .map((plate, index) => {
            const safeSrc = sanitizeImageSrc(plate.imageDataUrl);
            const pTitle = escapeHtml(plate.title || `Plate ${index + 1}`);
            const pCaption = escapeHtml(plate.caption || '');
            const pExif = escapeHtml(plate.exifLine || '');
            return `      <section class="plate" data-plate="${index}" ${index === 0 ? 'data-active="true"' : ''}>
        <figure class="mat">
          <img src="${safeSrc}" alt="${pTitle}" loading="lazy" />
        </figure>
        <figcaption class="plaque">
          <div class="plaque-num">PLATE ${String(index + 1).padStart(2, '0')} / ${String(opts.plates.length).padStart(2, '0')}</div>
          <h2>${pTitle}</h2>
          ${pCaption ? `<p class="caption">${pCaption}</p>` : ''}
          ${pExif ? `<div class="exif">${pExif}</div>` : ''}
        </figcaption>
      </section>`;
        })
        .join('\n');

    return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>${title} — Galleria Monograph</title>
  <style>
    :root { --bg: ${p.bg}; --fg: ${p.fg}; --muted: ${p.muted}; --frame: ${p.frame}; }
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body { background: var(--bg); color: var(--fg); font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; min-height: 100vh; display: flex; flex-direction: column; }
    header { padding: 28px 40px 16px; display: flex; justify-content: space-between; align-items: baseline; gap: 16px; border-bottom: 1px solid color-mix(in srgb, var(--fg) 10%, transparent); }
    header h1 { font-family: Georgia, "Times New Roman", serif; font-weight: 500; font-size: 24px; letter-spacing: -0.02em; }
    header .sub { font-size: 13px; color: var(--muted); }
    main { flex: 1; display: grid; place-items: center; padding: 36px 24px 80px; }
    .plate { display: none; flex-direction: column; align-items: center; gap: 24px; max-width: 1040px; width: 100%; animation: fade 320ms ease; }
    .plate[data-active="true"] { display: flex; }
    @keyframes fade { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
    .mat { background: var(--frame); padding: 22px; box-shadow: 0 28px 70px rgba(0,0,0,0.34); max-height: 70vh; display: flex; align-items: center; justify-content: center; }
    .mat img { max-width: 100%; max-height: 64vh; display: block; object-fit: contain; }
    .plaque { text-align: center; max-width: 560px; }
    .plaque-num { font-family: ui-monospace, SFMono-Regular, monospace; font-size: 11px; letter-spacing: 0.14em; color: var(--muted); margin-bottom: 6px; }
    .plaque h2 { font-family: Georgia, serif; font-weight: 500; font-size: 20px; margin-bottom: 6px; }
    .plaque .caption { font-size: 14px; color: var(--muted); line-height: 1.5; margin-bottom: 8px; }
    .plaque .exif { font-family: ui-monospace, SFMono-Regular, monospace; font-size: 11px; color: var(--muted); opacity: 0.85; }
    nav.controls { position: fixed; bottom: 20px; left: 50%; transform: translateX(-50%); display: flex; gap: 10px; background: color-mix(in srgb, var(--bg) 88%, var(--fg) 12%); backdrop-filter: blur(12px); padding: 8px 14px; border-radius: 999px; border: 1px solid color-mix(in srgb, var(--fg) 12%, transparent); }
    nav.controls button { background: transparent; border: none; color: var(--fg); font-size: 13px; padding: 6px 14px; border-radius: 999px; cursor: pointer; }
    nav.controls button:hover { background: color-mix(in srgb, var(--fg) 12%, transparent); }
    .note { max-width: 680px; margin: 16px auto 0; padding: 0 24px; font-size: 13px; color: var(--muted); text-align: center; line-height: 1.5; }
  </style>
</head>
<body>
  <header>
    <div>
      <h1>${title}</h1>
      <div class="sub">${subtitle}</div>
    </div>
    <div class="sub">${opts.plates.length} Plates · Arrow keys to walk gallery</div>
  </header>
  ${note ? `<p class="note">${note}</p>` : ''}
  <main>
${platesHtml}
  </main>
  <nav class="controls" aria-label="Exhibition navigation">
    <button type="button" id="prevBtn">← Previous</button>
    <button type="button" id="nextBtn">Next →</button>
  </nav>
  <script>
    (function () {
      var plates = Array.prototype.slice.call(document.querySelectorAll('.plate'));
      var idx = 0;
      function show(next) {
        if (!plates.length) return;
        idx = (next + plates.length) % plates.length;
        plates.forEach(function (el, i) { el.setAttribute('data-active', i === idx ? 'true' : 'false'); });
      }
      document.getElementById('prevBtn').addEventListener('click', function () { show(idx - 1); });
      document.getElementById('nextBtn').addEventListener('click', function () { show(idx + 1); });
      window.addEventListener('keydown', function (e) {
        if (e.key === 'ArrowRight' || e.key === ' ') {
          if (e.key === ' ') e.preventDefault();
          show(idx + 1);
        }
        if (e.key === 'ArrowLeft') show(idx - 1);
      });
    })();
  </script>
</body>
</html>`;
}
