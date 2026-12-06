// ── 3D .cube LUT Parser & Trilinear Interpolator ──
// Supports standard Adobe/Resolve 17³, 33³, 65³ .cube files plus built-in cinema 3D LUTs.

export interface CubeLut {
    id: string;
    title: string;
    size: number;
    domainMin: [number, number, number];
    domainMax: [number, number, number];
    /** Packed RGB floats (length = size * size * size * 3), R varies fastest per .cube spec */
    data: Float32Array;
}

export interface BuiltInLutMeta {
    id: string;
    name: string;
    category: 'Cinema' | 'Print' | 'Monochrome';
    description: string;
}

export const BUILT_IN_LUTS: BuiltInLutMeta[] = [
    {
        id: 'kodak-2383',
        name: 'Kodak 2383 Print',
        category: 'Cinema',
        description: 'Warm highlight rolloff, dense cyan-teal shadows, rich cinema reds',
    },
    {
        id: 'fuji-3513',
        name: 'Fuji 3513 Eterna',
        category: 'Cinema',
        description: 'Subtle emerald shadow cast, creamy skin tones, soft highlight shoulder',
    },
    {
        id: 'nocturne-teal',
        name: 'Nocturne Cobalt',
        category: 'Cinema',
        description: 'Cool cobalt shadows with amber tungsten street highlights',
    },
    {
        id: 'silver-gelatin',
        name: 'Silver Gelatin Fiber',
        category: 'Monochrome',
        description: 'Warm selenium-toned monochrome with deep D-max blacks',
    },
];

function clamp01(v: number): number {
    return v < 0 ? 0 : v > 1 ? 1 : v;
}

/**
 * Parse an Adobe / DaVinci Resolve `.cube` 3D LUT text file.
 * Throws a descriptive error if the file is malformed or exceeds safe bounds.
 */
export function parseCubeLut(text: string, fallbackTitle = 'Custom LUT'): CubeLut {
    const lines = text.split(/\r?\n/);
    let title = fallbackTitle;
    let size = 0;
    let domainMin: [number, number, number] = [0, 0, 0];
    let domainMax: [number, number, number] = [1, 1, 1];
    const triples: number[] = [];

    for (const rawLine of lines) {
        const line = rawLine.trim();
        if (!line || line.startsWith('#')) continue;

        if (line.startsWith('TITLE')) {
            const match = line.match(/^TITLE\s+"?([^"]+)"?/i);
            if (match?.[1]) title = match[1].trim();
            continue;
        }
        if (line.startsWith('LUT_3D_SIZE')) {
            const parts = line.split(/\s+/);
            const parsed = Number.parseInt(parts[1] ?? '', 10);
            if (!Number.isFinite(parsed) || parsed < 2 || parsed > 65) {
                throw new Error('Invalid LUT_3D_SIZE (expected 2..65)');
            }
            size = parsed;
            continue;
        }
        if (line.startsWith('LUT_1D_SIZE')) {
            throw new Error('1D .cube LUTs are not supported; please import a 3D .cube LUT');
        }
        if (line.startsWith('DOMAIN_MIN')) {
            const parts = line.split(/\s+/).slice(1).map(Number);
            if (parts.length === 3 && parts.every(Number.isFinite)) {
                domainMin = [parts[0], parts[1], parts[2]];
            }
            continue;
        }
        if (line.startsWith('DOMAIN_MAX')) {
            const parts = line.split(/\s+/).slice(1).map(Number);
            if (parts.length === 3 && parts.every(Number.isFinite)) {
                domainMax = [parts[0], parts[1], parts[2]];
            }
            continue;
        }

        const parts = line.split(/\s+/);
        if (parts.length >= 3) {
            const r = Number(parts[0]);
            const g = Number(parts[1]);
            const b = Number(parts[2]);
            if (Number.isFinite(r) && Number.isFinite(g) && Number.isFinite(b)) {
                triples.push(r, g, b);
            }
        }
    }

    if (size === 0) {
        throw new Error('Missing LUT_3D_SIZE header in .cube file');
    }
    const expected = size * size * size * 3;
    if (triples.length < expected) {
        throw new Error(`Incomplete 3D LUT table (expected ${size ** 3} RGB entries, found ${Math.floor(triples.length / 3)})`);
    }

    return {
        id: `custom-${title.toLowerCase().replace(/[^a-z0-9]+/g, '-').slice(0, 32)}-${size}`,
        title,
        size,
        domainMin,
        domainMax,
        data: new Float32Array(triples.slice(0, expected)),
    };
}

/**
 * Sample a single RGB triplet [0..1] from a 3D LUT using trilinear interpolation.
 */
export function sampleCubeLutRgb(
    lut: CubeLut,
    rIn: number,
    gIn: number,
    bIn: number
): [number, number, number] {
    const n = lut.size;
    const maxIdx = n - 1;
    const d = lut.data;

    const rn = clamp01((rIn - lut.domainMin[0]) / Math.max(1e-6, lut.domainMax[0] - lut.domainMin[0])) * maxIdx;
    const gn = clamp01((gIn - lut.domainMin[1]) / Math.max(1e-6, lut.domainMax[1] - lut.domainMin[1])) * maxIdx;
    const bn = clamp01((bIn - lut.domainMin[2]) / Math.max(1e-6, lut.domainMax[2] - lut.domainMin[2])) * maxIdx;

    const r0 = Math.floor(rn);
    const g0 = Math.floor(gn);
    const b0 = Math.floor(bn);
    const r1 = r0 < maxIdx ? r0 + 1 : maxIdx;
    const g1 = g0 < maxIdx ? g0 + 1 : maxIdx;
    const b1 = b0 < maxIdx ? b0 + 1 : maxIdx;

    const fr = rn - r0;
    const fg = gn - g0;
    const fb = bn - b0;

    const idx = (ri: number, gi: number, bi: number) => ((bi * n + gi) * n + ri) * 3;

    const i000 = idx(r0, g0, b0);
    const i100 = idx(r1, g0, b0);
    const i010 = idx(r0, g1, b0);
    const i110 = idx(r1, g1, b0);
    const i001 = idx(r0, g0, b1);
    const i101 = idx(r1, g0, b1);
    const i011 = idx(r0, g1, b1);
    const i111 = idx(r1, g1, b1);

    const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

    const out: [number, number, number] = [0, 0, 0];
    for (let c = 0; c < 3; c++) {
        const c00 = lerp(d[i000 + c], d[i100 + c], fr);
        const c10 = lerp(d[i010 + c], d[i110 + c], fr);
        const c01 = lerp(d[i001 + c], d[i101 + c], fr);
        const c11 = lerp(d[i011 + c], d[i111 + c], fr);
        const c0 = lerp(c00, c10, fg);
        const c1 = lerp(c01, c11, fg);
        out[c] = clamp01(lerp(c0, c1, fb));
    }
    return out;
}

/**
 * Apply a 3D LUT in-place onto an RGBA Uint8ClampedArray buffer with blend strength [0..1].
 */
export function applyCubeLutRgba(
    rgba: Uint8ClampedArray,
    lut: CubeLut,
    strength = 1
): void {
    const s = clamp01(strength);
    if (s <= 0) return;

    const inv255 = 1 / 255;
    for (let i = 0; i < rgba.length; i += 4) {
        const r = rgba[i] * inv255;
        const g = rgba[i + 1] * inv255;
        const b = rgba[i + 2] * inv255;
        const [lr, lg, lb] = sampleCubeLutRgb(lut, r, g, b);
        rgba[i] = Math.round((r + (lr - r) * s) * 255);
        rgba[i + 1] = Math.round((g + (lg - g) * s) * 255);
        rgba[i + 2] = Math.round((b + (lb - b) * s) * 255);
    }
}

const builtInCache = new Map<string, CubeLut>();

function buildProceduralLut(
    id: string,
    title: string,
    size: number,
    transform: (r: number, g: number, b: number) => [number, number, number]
): CubeLut {
    const data = new Float32Array(size * size * size * 3);
    const maxIdx = size - 1;
    let offset = 0;
    for (let bi = 0; bi < size; bi++) {
        const b = bi / maxIdx;
        for (let gi = 0; gi < size; gi++) {
            const g = gi / maxIdx;
            for (let ri = 0; ri < size; ri++) {
                const r = ri / maxIdx;
                const [or, og, ob] = transform(r, g, b);
                data[offset++] = clamp01(or);
                data[offset++] = clamp01(og);
                data[offset++] = clamp01(ob);
            }
        }
    }
    return {
        id,
        title,
        size,
        domainMin: [0, 0, 0],
        domainMax: [1, 1, 1],
        data,
    };
}

function sCurve(v: number, amount: number): number {
    const centered = v - 0.5;
    return clamp01(v + centered * (1 - 4 * centered * centered) * amount);
}

/**
 * Retrieve one of the curated built-in 17³ cinema 3D LUTs (lazily cached).
 */
export function getBuiltInCubeLut(id: string): CubeLut | null {
    const cached = builtInCache.get(id);
    if (cached) return cached;

    let lut: CubeLut | null = null;
    if (id === 'kodak-2383') {
        lut = buildProceduralLut(id, 'Kodak 2383 Print', 17, (r, g, b) => {
            const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            const shadowWeight = Math.max(0, 1 - lum * 2.2);
            const hiWeight = Math.max(0, (lum - 0.48) * 1.9);
            const rr = sCurve(r, 0.32) + hiWeight * 0.045 - shadowWeight * 0.025;
            const gg = sCurve(g, 0.28) + hiWeight * 0.018 + shadowWeight * 0.008;
            const bb = sCurve(b, 0.26) - hiWeight * 0.042 + shadowWeight * 0.032;
            return [rr, gg, bb];
        });
    } else if (id === 'fuji-3513') {
        lut = buildProceduralLut(id, 'Fuji 3513 Eterna', 17, (r, g, b) => {
            const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            const shadowWeight = Math.max(0, 1 - lum * 2.0);
            const hiWeight = Math.max(0, (lum - 0.55) * 2.0);
            const rr = sCurve(r, 0.2) + hiWeight * 0.028 - shadowWeight * 0.018;
            const gg = sCurve(g, 0.22) + shadowWeight * 0.024 + hiWeight * 0.014;
            const bb = sCurve(b, 0.18) + shadowWeight * 0.015 - hiWeight * 0.025;
            return [rr * 0.98 + 0.01, gg * 0.99 + 0.008, bb * 0.97 + 0.012];
        });
    } else if (id === 'nocturne-teal') {
        lut = buildProceduralLut(id, 'Nocturne Cobalt', 17, (r, g, b) => {
            const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            const shadowWeight = Math.max(0, 1 - lum * 1.8);
            const hiWeight = Math.max(0, (lum - 0.5) * 2.0);
            const rr = sCurve(r, 0.36) - shadowWeight * 0.04 + hiWeight * 0.06;
            const gg = sCurve(g, 0.3) + shadowWeight * 0.012 + hiWeight * 0.02;
            const bb = sCurve(b, 0.25) + shadowWeight * 0.075 - hiWeight * 0.05;
            return [rr, gg, bb];
        });
    } else if (id === 'silver-gelatin') {
        lut = buildProceduralLut(id, 'Silver Gelatin Fiber', 17, (r, g, b) => {
            const mono = clamp01(0.28 * r + 0.62 * g + 0.10 * b);
            const toned = sCurve(mono, 0.45);
            const midBell = 4 * toned * (1 - toned);
            return [
                toned + midBell * 0.018,
                toned + midBell * 0.008,
                toned - midBell * 0.014,
            ];
        });
    }

    if (lut) builtInCache.set(id, lut);
    return lut;
}

const CUSTOM_LUT_STORAGE_KEY = 'galleria-custom-luts-v1';
const MAX_PERSISTED_CUSTOM_LUTS = 12;
const MAX_PERSISTED_LUT_SIZE = 33;

const customLutRegistry = new Map<string, CubeLut>();
let customLutsHydrated = false;

/**
 * Resample a high-resolution (e.g. 64³ or 65³) 3D LUT down to a compact size (default 33³)
 * via trilinear interpolation so it persists cleanly within browser localStorage quotas.
 */
export function resampleCubeLut(lut: CubeLut, targetSize = MAX_PERSISTED_LUT_SIZE): CubeLut {
    if (lut.size <= targetSize) return lut;
    const n = Math.max(2, Math.min(33, Math.round(targetSize)));
    const data = new Float32Array(n * n * n * 3);
    const inv = 1 / (n - 1);
    const dMin = lut.domainMin;
    const dMax = lut.domainMax;
    const spanR = dMax[0] - dMin[0];
    const spanG = dMax[1] - dMin[1];
    const spanB = dMax[2] - dMin[2];
    let offset = 0;
    for (let bi = 0; bi < n; bi++) {
        const b = dMin[2] + bi * inv * spanB;
        for (let gi = 0; gi < n; gi++) {
            const g = dMin[1] + gi * inv * spanG;
            for (let ri = 0; ri < n; ri++) {
                const r = dMin[0] + ri * inv * spanR;
                const [or, og, ob] = sampleCubeLutRgb(lut, r, g, b);
                data[offset++] = or;
                data[offset++] = og;
                data[offset++] = ob;
            }
        }
    }
    return {
        id: lut.id,
        title: lut.title,
        size: n,
        domainMin: [...lut.domainMin],
        domainMax: [...lut.domainMax],
        data,
    };
}

interface PersistedCubeLut {
    id: string;
    title: string;
    size: number;
    domainMin: [number, number, number];
    domainMax: [number, number, number];
    /** Quantized uint16 (0..65535) base64-encoded table to keep localStorage compact */
    dataB64: string;
}

function encodeFloatLutToB64(data: Float32Array): string {
    const u16 = new Uint16Array(data.length);
    for (let i = 0; i < data.length; i++) {
        u16[i] = Math.round(clamp01(data[i]) * 65535);
    }
    const bytes = new Uint8Array(u16.buffer);
    let bin = '';
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
        bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
    }
    return btoa(bin);
}

function decodeB64ToFloatLut(b64: string, expectedLen: number): Float32Array | null {
    try {
        const bin = atob(b64);
        if (bin.length !== expectedLen * 2) return null;
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        const u16 = new Uint16Array(bytes.buffer);
        const out = new Float32Array(expectedLen);
        const inv = 1 / 65535;
        for (let i = 0; i < expectedLen; i++) out[i] = u16[i] * inv;
        return out;
    } catch {
        return null;
    }
}

function hydrateCustomLuts(): void {
    if (customLutsHydrated) return;
    customLutsHydrated = true;
    if (typeof localStorage === 'undefined') return;
    try {
        const raw = localStorage.getItem(CUSTOM_LUT_STORAGE_KEY);
        if (!raw) return;
        const parsed = JSON.parse(raw) as PersistedCubeLut[];
        if (!Array.isArray(parsed)) return;
        for (const item of parsed) {
            if (!item?.id || !item?.size || item.size < 2 || item.size > 65 || !item.dataB64) continue;
            const expected = item.size * item.size * item.size * 3;
            const data = decodeB64ToFloatLut(item.dataB64, expected);
            if (!data) continue;
            customLutRegistry.set(item.id, {
                id: item.id,
                title: item.title || item.id,
                size: item.size,
                domainMin: item.domainMin ?? [0, 0, 0],
                domainMax: item.domainMax ?? [1, 1, 1],
                data,
            });
        }
    } catch {
        // Ignore corrupted storage
    }
}

function persistCustomLuts(): void {
    if (typeof localStorage === 'undefined') return;
    try {
        const entries = Array.from(customLutRegistry.values()).slice(-MAX_PERSISTED_CUSTOM_LUTS);
        const payload: PersistedCubeLut[] = entries.map((rawLut) => {
            const lut = rawLut.size > MAX_PERSISTED_LUT_SIZE ? resampleCubeLut(rawLut, MAX_PERSISTED_LUT_SIZE) : rawLut;
            return {
                id: lut.id,
                title: lut.title,
                size: lut.size,
                domainMin: lut.domainMin,
                domainMax: lut.domainMax,
                dataB64: encodeFloatLutToB64(lut.data),
            };
        });
        localStorage.setItem(CUSTOM_LUT_STORAGE_KEY, JSON.stringify(payload));
    } catch {
        // Quota exceeded — keep in-memory registry working
    }
}

export function registerCustomCubeLut(lut: CubeLut): void {
    hydrateCustomLuts();
    customLutRegistry.set(lut.id, lut);
    persistCustomLuts();
}

export function getCustomCubeLuts(): CubeLut[] {
    hydrateCustomLuts();
    return Array.from(customLutRegistry.values());
}

export function resolveCubeLutById(id: string | null | undefined): CubeLut | null {
    if (!id) return null;
    hydrateCustomLuts();
    return customLutRegistry.get(id) ?? getBuiltInCubeLut(id);
}
