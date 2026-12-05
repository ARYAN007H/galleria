// ── Shareable QR Film Recipe Cards & Portable `.galleria-recipe.json` ──
// Compactly encodes Galleria develop looks into scannable QR URIs and archival PNG recipe cards.

import type { AdjustmentState } from './adjustments';
import { generateQrMatrix } from './qrCode';

export interface GalleriaRecipePayload {
    version: 1;
    name: string;
    author?: string;
    createdAt: string;
    lutId?: string | null;
    lutStrength?: number;
    adjustments: Partial<AdjustmentState>;
}

const COMPACT_KEYS: Array<[keyof AdjustmentState, string]> = [
    ['temperature', 't'],
    ['tint', 'nt'],
    ['exposure', 'e'],
    ['contrast', 'c'],
    ['highlights', 'h'],
    ['shadows', 's'],
    ['whites', 'w'],
    ['blacks', 'b'],
    ['texture', 'x'],
    ['clarity', 'l'],
    ['dehaze', 'd'],
    ['vibrance', 'v'],
    ['saturation', 'a'],
    ['vignetteAmount', 'g'],
    ['grainAmount', 'r'],
];

/**
 * Encode a recipe into a compact `galleria://recipe/v1?...` URI small enough for crisp Version 5-8 QR codes.
 */
export function encodeRecipeQrUri(name: string, adj: Partial<AdjustmentState>, lutId?: string | null): string {
    const params = new URLSearchParams();
    params.set('n', name.slice(0, 32));
    if (adj.treatment === 'bw') params.set('bw', '1');
    if (lutId) params.set('lut', lutId.slice(0, 24));

    for (const [key, shortKey] of COMPACT_KEYS) {
        const val = adj[key];
        if (typeof val === 'number' && Number.isFinite(val)) {
            const def = key === 'temperature' ? 6500 : 0;
            if (Math.abs(val - def) > 0.005) {
                params.set(shortKey, key === 'exposure' ? val.toFixed(2) : String(Math.round(val)));
            }
        }
    }
    return `galleria://recipe/v1?${params.toString()}`;
}

/**
 * Decode a `galleria://recipe/v1?...` URI back into recipe name + partial adjustments.
 */
export function decodeRecipeQrUri(uri: string): { name: string; adjustments: Partial<AdjustmentState>; lutId: string | null } | null {
    const trimmed = uri.trim();
    if (!trimmed.startsWith('galleria://recipe/v1?')) return null;
    const query = trimmed.slice('galleria://recipe/v1?'.length);
    const params = new URLSearchParams(query);
    const name = params.get('n') || 'Imported Recipe';
    const adjustments: Partial<AdjustmentState> = {};

    if (params.get('bw') === '1') {
        adjustments.treatment = 'bw';
    }

    for (const [key, shortKey] of COMPACT_KEYS) {
        const raw = params.get(shortKey);
        if (raw !== null) {
            const num = Number.parseFloat(raw);
            if (Number.isFinite(num)) {
                (adjustments as Record<string, unknown>)[key] = num;
            }
        }
    }

    return {
        name,
        adjustments,
        lutId: params.get('lut'),
    };
}

export function serializeRecipeJson(payload: GalleriaRecipePayload): string {
    return JSON.stringify(payload, null, 2);
}

export function parseRecipeJson(raw: string): GalleriaRecipePayload | null {
    try {
        const parsed = JSON.parse(raw) as Partial<GalleriaRecipePayload>;
        if (!parsed || typeof parsed !== 'object' || typeof parsed.name !== 'string' || !parsed.adjustments) {
            return null;
        }
        return {
            version: 1,
            name: parsed.name.slice(0, 64),
            author: typeof parsed.author === 'string' ? parsed.author.slice(0, 48) : undefined,
            createdAt: typeof parsed.createdAt === 'string' ? parsed.createdAt : new Date().toISOString(),
            lutId: parsed.lutId ?? null,
            lutStrength: typeof parsed.lutStrength === 'number' ? parsed.lutStrength : 100,
            adjustments: parsed.adjustments,
        };
    } catch {
        return null;
    }
}

/**
 * Render an archival PNG Recipe Card (photo swatch + recipe stats + scannable QR code) onto an HTMLCanvasElement.
 */
export function renderRecipeCardToCanvas(
    canvas: HTMLCanvasElement,
    opts: {
        name: string;
        subtitle: string;
        adj: Partial<AdjustmentState>;
        lutId?: string | null;
        previewImage?: HTMLImageElement | HTMLCanvasElement | null;
    }
): void {
    const W = 900;
    const H = 520;
    canvas.width = W;
    canvas.height = H;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    // Warm archival cotton card background
    ctx.fillStyle = '#f6f3ee';
    ctx.fillRect(0, 0, W, H);

    // Subtle hairline border
    ctx.strokeStyle = 'rgba(28, 25, 23, 0.14)';
    ctx.lineWidth = 2;
    ctx.strokeRect(20, 20, W - 40, H - 40);

    // Left hero photo frame
    const imgX = 48;
    const imgY = 48;
    const imgW = 460;
    const imgH = 424;
    ctx.fillStyle = '#18181b';
    ctx.fillRect(imgX, imgY, imgW, imgH);

    if (opts.previewImage) {
        const sw = 'naturalWidth' in opts.previewImage ? opts.previewImage.naturalWidth : opts.previewImage.width;
        const sh = 'naturalHeight' in opts.previewImage ? opts.previewImage.naturalHeight : opts.previewImage.height;
        if (sw > 0 && sh > 0) {
            const scale = Math.max(imgW / sw, imgH / sh);
            const dw = sw * scale;
            const dh = sh * scale;
            ctx.save();
            ctx.beginPath();
            ctx.rect(imgX, imgY, imgW, imgH);
            ctx.clip();
            ctx.drawImage(opts.previewImage, imgX + (imgW - dw) / 2, imgY + (imgH - dh) / 2, dw, dh);
            ctx.restore();
        }
    }

    // Right metadata column
    const rx = 544;
    ctx.fillStyle = '#6b655e';
    ctx.font = '600 12px "JetBrains Mono", monospace';
    ctx.fillText('GALLERIA DARKROOM RECIPE', rx, 74);

    ctx.fillStyle = '#181614';
    ctx.font = '600 30px "Fraunces", Georgia, serif';
    ctx.fillText(opts.name.slice(0, 22), rx, 114);

    ctx.fillStyle = '#57534e';
    ctx.font = '400 13px "Plus Jakarta Sans", sans-serif';
    ctx.fillText(opts.subtitle.slice(0, 42), rx, 140);

    // Tabular specs
    const rows: Array<[string, string]> = [
        ['EXPOSURE', `${(opts.adj.exposure ?? 0) >= 0 ? '+' : ''}${(opts.adj.exposure ?? 0).toFixed(2)} EV`],
        ['CONTRAST', `${Math.round(opts.adj.contrast ?? 0)}`],
        ['TEMP / TINT', `${Math.round(opts.adj.temperature ?? 6500)}K / ${Math.round(opts.adj.tint ?? 0)}`],
        ['CLARITY / GRAIN', `${Math.round(opts.adj.clarity ?? 0)} / ${Math.round(opts.adj.grainAmount ?? 0)}`],
    ];
    if (opts.lutId) {
        rows.push(['3D LUT', opts.lutId.toUpperCase()]);
    }

    let ry = 180;
    ctx.font = '500 12px "JetBrains Mono", monospace';
    for (const [k, v] of rows) {
        ctx.fillStyle = '#78716c';
        ctx.fillText(k, rx, ry);
        ctx.fillStyle = '#181614';
        ctx.fillText(v, rx + 148, ry);
        ry += 22;
    }

    // Scannable QR Code bottom-right (ISO 4-module quiet zone for instant phone lock)
    const qrUri = encodeRecipeQrUri(opts.name, opts.adj, opts.lutId);
    const qr = generateQrMatrix(qrUri);
    const qrBoxSize = 160;
    const qrX = rx;
    const qrY = H - 48 - qrBoxSize;
    const qz = 4;
    const cell = qrBoxSize / (qr.size + qz * 2);

    ctx.fillStyle = '#ffffff';
    ctx.fillRect(qrX, qrY, qrBoxSize, qrBoxSize);
    ctx.fillStyle = '#111114';
    for (let r = 0; r < qr.size; r++) {
        for (let c = 0; c < qr.size; c++) {
            if (qr.modules[r][c]) {
                ctx.fillRect(qrX + (c + qz) * cell, qrY + (r + qz) * cell, Math.ceil(cell), Math.ceil(cell));
            }
        }
    }

    ctx.fillStyle = '#57534e';
    ctx.font = '500 11px "Plus Jakarta Sans", sans-serif';
    ctx.fillText('Scan with Galleria', qrX + qrBoxSize + 18, qrY + 58);
    ctx.fillText('Desktop or Android', qrX + qrBoxSize + 18, qrY + 76);
    ctx.fillStyle = '#8c857d';
    ctx.font = '400 10px "JetBrains Mono", monospace';
    ctx.fillText('NON-DESTRUCTIVE', qrX + qrBoxSize + 18, qrY + 104);
    ctx.fillText('RECIPE V1', qrX + qrBoxSize + 18, qrY + 120);
}
