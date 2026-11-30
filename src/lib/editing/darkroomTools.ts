// ── Darkroom Pro Tools (Pure Logic + Canvas Utilities) ──
// Clipping zebra overlays, Rubylith mask overlay rendering, cursor-centered
// loupe zoom/pan geometry, and Before/After split card + wipe-reveal showcase export.

import type { MaskLayer } from './adjustments';

export interface ClippingOverlayOptions {
    showShadows: boolean;
    showHighlights: boolean;
    shadowThreshold?: number;
    highlightThreshold?: number;
}

export interface ClippingStats {
    clippedShadows: number;
    clippedHighlights: number;
    hasShadowClip: boolean;
    hasHighlightClip: boolean;
}

/**
 * Inspects an RGBA buffer for pure shadow/highlight clipping and optionally paints
 * darkroom zebra overlays (cobalt blue for crushed shadows, crimson red for blown highlights).
 */
export function applyClippingOverlay(
    rgba: Uint8ClampedArray,
    opts: ClippingOverlayOptions,
): ClippingStats {
    const shThresh = opts.shadowThreshold ?? 2;
    const hiThresh = opts.highlightThreshold ?? 253;
    let clippedShadows = 0;
    let clippedHighlights = 0;

    for (let i = 0; i < rgba.length; i += 4) {
        const r = rgba[i];
        const g = rgba[i + 1];
        const b = rgba[i + 2];

        const isShadowClip = r <= shThresh && g <= shThresh && b <= shThresh;
        const isHighlightClip = r >= hiThresh && g >= hiThresh && b >= hiThresh;

        if (isShadowClip) {
            clippedShadows++;
            if (opts.showShadows) {
                rgba[i] = 37;
                rgba[i + 1] = 99;
                rgba[i + 2] = 235;
            }
        } else if (isHighlightClip) {
            clippedHighlights++;
            if (opts.showHighlights) {
                rgba[i] = 239;
                rgba[i + 1] = 68;
                rgba[i + 2] = 68;
            }
        }
    }

    const total = Math.max(1, rgba.length / 4);
    return {
        clippedShadows,
        clippedHighlights,
        hasShadowClip: clippedShadows / total > 0.0005,
        hasHighlightClip: clippedHighlights / total > 0.0005,
    };
}

export interface LoupeState {
    zoom: number;
    panX: number; // normalized offset in canvas widths
    panY: number; // normalized offset in canvas heights
}

/**
 * Computes clamped cursor-centered zoom and pan transform for Darkroom & Detail Loupe.
 * cursorNormX / cursorNormY are in [0..1] relative to the image bounds (0.5 = center).
 */
export function computeLoupeZoom(
    current: LoupeState,
    targetZoom: number,
    cursorNormX = 0.5,
    cursorNormY = 0.5,
): LoupeState {
    const zoom = Math.max(1, Math.min(4, Number(targetZoom.toFixed(2))));
    if (zoom <= 1.01) {
        return { zoom: 1, panX: 0, panY: 0 };
    }
    const maxPan = (zoom - 1) / (2 * zoom);
    // Keep cursor focal point anchored while zooming in
    const deltaScale = 1 - current.zoom / zoom;
    const nextPanX = current.panX + (0.5 - cursorNormX) * deltaScale;
    const nextPanY = current.panY + (0.5 - cursorNormY) * deltaScale;

    return {
        zoom,
        panX: Math.max(-maxPan, Math.min(maxPan, nextPanX)),
        panY: Math.max(-maxPan, Math.min(maxPan, nextPanY)),
    };
}

export function clampLoupePan(zoom: number, panX: number, panY: number): { panX: number; panY: number } {
    if (zoom <= 1.01) return { panX: 0, panY: 0 };
    const maxPan = (zoom - 1) / (2 * zoom);
    return {
        panX: Math.max(-maxPan, Math.min(maxPan, panX)),
        panY: Math.max(-maxPan, Math.min(maxPan, panY)),
    };
}

/**
 * Combines an ordered stack of active mask weights using Add / Subtract / Intersect semantics.
 */
export function combineMaskWeights(
    entries: Array<{ weight: number; blendOp?: MaskLayer['blendOp'] }>,
): number {
    let acc = 0;
    for (let i = 0; i < entries.length; i++) {
        const w = Math.max(0, Math.min(1, entries[i].weight));
        const op = i === 0 ? 'add' : entries[i].blendOp ?? 'add';
        if (op === 'subtract') {
            acc = Math.max(0, acc - w);
        } else if (op === 'intersect') {
            acc = acc * w;
        } else {
            acc = Math.min(1, Math.max(acc, w));
        }
    }
    return acc;
}

/**
 * Generates an RGBA Rubylith overlay buffer (red tint proportional to mask coverage)
 * for visualizing mask feathering and brush strokes on the Darkroom canvas.
 */
export function buildRubylithOverlay(
    width: number,
    height: number,
    mask: MaskLayer,
    evalWeight: (mask: MaskLayer, u: number, v: number, lum: number, hue: number) => number,
    sourceRgba?: Uint8ClampedArray,
): Uint8ClampedArray {
    const out = new Uint8ClampedArray(width * height * 4);
    for (let y = 0; y < height; y++) {
        const v = y / Math.max(1, height);
        for (let x = 0; x < width; x++) {
            const u = x / Math.max(1, width);
            const idx = (y * width + x) * 4;

            let lum = 0.5;
            let hue = 210;
            if (sourceRgba && idx + 2 < sourceRgba.length) {
                const r = sourceRgba[idx] / 255;
                const g = sourceRgba[idx + 1] / 255;
                const b = sourceRgba[idx + 2] / 255;
                const max = Math.max(r, g, b);
                const min = Math.min(r, g, b);
                lum = (max + min) * 0.5;
                if (max !== min) {
                    const d = max - min;
                    if (max === r) hue = (((g - b) / d + (g < b ? 6 : 0)) * 60) % 360;
                    else if (max === g) hue = (((b - r) / d + 2) * 60) % 360;
                    else hue = (((r - g) / d + 4) * 60) % 360;
                }
            }

            const w = evalWeight(mask, u, v, lum, hue);
            if (w > 0.015) {
                out[idx] = 239;
                out[idx + 1] = 68;
                out[idx + 2] = 68;
                out[idx + 3] = Math.round(Math.min(1, w) * 128);
            }
        }
    }
    return out;
}

export interface ShowcaseExportMeta {
    title: string;
    subtitle: string;
    recipeName?: string;
    splitPct?: number;
}

/**
 * Renders a crisp archival Before / After split showcase card onto an offscreen canvas.
 */
export function composeBeforeAfterCard(
    beforeCanvas: HTMLCanvasElement,
    afterCanvas: HTMLCanvasElement,
    meta: ShowcaseExportMeta,
): HTMLCanvasElement {
    const imgW = afterCanvas.width || 1200;
    const imgH = afterCanvas.height || 800;
    const pad = Math.round(Math.max(imgW, imgH) * 0.045);
    const chin = Math.round(Math.max(imgW, imgH) * 0.075);

    const out = document.createElement('canvas');
    out.width = imgW + pad * 2;
    out.height = imgH + pad * 2 + chin;
    const ctx = out.getContext('2d');
    if (!ctx) return out;

    // Archival studio backdrop
    ctx.fillStyle = '#0F1116';
    ctx.fillRect(0, 0, out.width, out.height);

    const split = Math.max(0.15, Math.min(0.85, (meta.splitPct ?? 50) / 100));
    const splitX = Math.round(pad + imgW * split);

    // Draw After full frame
    ctx.drawImage(afterCanvas, pad, pad, imgW, imgH);

    // Clip and draw Before left half
    ctx.save();
    ctx.beginPath();
    ctx.rect(pad, pad, splitX - pad, imgH);
    ctx.clip();
    ctx.drawImage(beforeCanvas, pad, pad, imgW, imgH);
    ctx.restore();

    // Crisp split divider line
    ctx.save();
    ctx.fillStyle = '#FFFFFF';
    ctx.shadowColor = 'rgba(0,0,0,0.6)';
    ctx.shadowBlur = 10;
    ctx.fillRect(splitX - 1.5, pad, 3, imgH);
    ctx.restore();

    // Corner Before / After tags
    const badgeH = Math.max(26, Math.round(imgW * 0.026));
    const fontPx = Math.max(12, Math.round(imgW * 0.013));
    ctx.font = `600 ${fontPx}px "Plus Jakarta Sans", Inter, sans-serif`;
    ctx.textBaseline = 'middle';

    const drawPill = (label: string, x: number, y: number, alignRight = false) => {
        const textW = ctx.measureText(label).width;
        const pw = textW + badgeH * 0.9;
        const px = alignRight ? x - pw : x;
        ctx.fillStyle = 'rgba(12, 14, 20, 0.72)';
        ctx.beginPath();
        ctx.roundRect(px, y, pw, badgeH, badgeH / 2);
        ctx.fill();
        ctx.fillStyle = '#F5F7FA';
        ctx.textAlign = 'center';
        ctx.fillText(label, px + pw / 2, y + badgeH / 2 + 0.5);
    };

    const inset = Math.round(pad * 0.45);
    drawPill('BEFORE', pad + inset, pad + inset, false);
    drawPill('AFTER', pad + imgW - inset, pad + inset, true);

    // Bottom typographic colophon
    const footerY = pad + imgH + chin * 0.55;
    ctx.fillStyle = '#F3F4F6';
    ctx.textAlign = 'left';
    ctx.font = `500 ${Math.max(16, Math.round(imgW * 0.018))}px "Fraunces", Georgia, serif`;
    ctx.fillText(meta.title || 'Galleria Study', pad, footerY - Math.round(fontPx * 0.45));

    ctx.fillStyle = 'rgba(243, 244, 246, 0.58)';
    ctx.font = `400 ${Math.max(11, Math.round(imgW * 0.011))}px "JetBrains Mono", monospace`;
    ctx.fillText(meta.subtitle || 'Developed in Galleria Darkroom', pad, footerY + Math.round(fontPx * 0.9));

    ctx.textAlign = 'right';
    ctx.fillStyle = '#7EB2FF';
    ctx.font = `600 ${Math.max(11, Math.round(imgW * 0.011))}px "JetBrains Mono", monospace`;
    ctx.fillText(
        (meta.recipeName ? `${meta.recipeName} · ` : '') + 'GALLERIA LIGHTCRAFT v0.21',
        pad + imgW,
        footerY + Math.round(fontPx * 0.2),
    );

    return out;
}

/**
 * Records a smooth 2.8-second animated Before/After wipe reveal video (WebM)
 * directly from two HTMLCanvases using MediaRecorder (falls back cleanly if unsupported).
 */
export async function recordBeforeAfterWipe(
    beforeCanvas: HTMLCanvasElement,
    afterCanvas: HTMLCanvasElement,
    meta: ShowcaseExportMeta,
): Promise<Blob | null> {
    if (typeof MediaRecorder === 'undefined') return null;

    const animCanvas = composeBeforeAfterCard(beforeCanvas, afterCanvas, { ...meta, splitPct: 15 });
    const stream = animCanvas.captureStream?.(30);
    if (!stream) return null;

    const mimeType = MediaRecorder.isTypeSupported('video/webm;codecs=vp9')
        ? 'video/webm;codecs=vp9'
        : MediaRecorder.isTypeSupported('video/webm')
          ? 'video/webm'
          : '';
    if (!mimeType) return null;

    const recorder = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: 6_000_000 });
    const chunks: BlobPart[] = [];
    recorder.ondataavailable = (ev) => {
        if (ev.data.size > 0) chunks.push(ev.data);
    };

    const done = new Promise<Blob>((resolve) => {
        recorder.onstop = () => resolve(new Blob(chunks, { type: mimeType }));
    });

    recorder.start();
    const ctx = animCanvas.getContext('2d');
    const totalFrames = 72; // ~2.4s at 30fps

    for (let f = 0; f <= totalFrames; f++) {
        const t = f / totalFrames;
        // Smooth ease-in-out sweep from 88% -> 12% -> 50%
        const pct = t < 0.72
            ? 88 - 76 * (0.5 - 0.5 * Math.cos((t / 0.72) * Math.PI))
            : 12 + 38 * (0.5 - 0.5 * Math.cos(((t - 0.72) / 0.28) * Math.PI));
        const frame = composeBeforeAfterCard(beforeCanvas, afterCanvas, { ...meta, splitPct: pct });
        ctx?.drawImage(frame, 0, 0);
        await new Promise((r) => setTimeout(r, 30));
    }

    recorder.stop();
    stream.getTracks().forEach((tr) => tr.stop());
    return done;
}
