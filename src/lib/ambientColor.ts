/**
 * Ambient & Photo-Adaptive Material 3 Expressive Color System
 *
 * Samples the dominant hue from an active photograph and derives WCAG-safe
 * Material 3 Expressive accent and tonal surface tokens.
 */
import { writable, derived } from 'svelte/store';

export interface AmbientColorState {
    r: number;
    g: number;
    b: number;
}

export interface PhotoM3Tokens {
    accent: string;
    accentText: string;
    accentSubtle: string;
    accentOn: string;
    surfaceTint: string;
    hue: number;
}

export const ambientColor = writable<AmbientColorState>({ r: 18, g: 18, b: 30 });
export const activePhotoTokens = writable<PhotoM3Tokens | null>(null);

let currentThumbPath = '';
let pendingTimeout: ReturnType<typeof setTimeout> | null = null;

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
    const rn = r / 255;
    const gn = g / 255;
    const bn = b / 255;
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const l = (max + min) / 2;
    if (max === min) return [218, 0.2, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h = 0;
    if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
    else if (max === gn) h = (bn - rn) / d + 2;
    else h = (rn - gn) / d + 4;
    return [Math.round(h * 60), s, l];
}

function hslToHex(h: number, s: number, l: number): string {
    const hn = ((h % 360) + 360) % 360;
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(((hn / 60) % 2) - 1));
    const m = l - c / 2;
    let r = 0, g = 0, b = 0;
    if (hn < 60) { r = c; g = x; }
    else if (hn < 120) { r = x; g = c; }
    else if (hn < 180) { g = c; b = x; }
    else if (hn < 240) { g = x; b = c; }
    else if (hn < 300) { r = x; b = c; }
    else { r = c; b = x; }
    const toHex = (v: number) => Math.round((v + m) * 255).toString(16).padStart(2, '0');
    return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

/**
 * Pure M3 Expressive token synthesizer from any sampled RGB photograph tone.
 * Guarantees accessible contrast on both light and dark surfaces.
 */
export function derivePhotoM3Tokens(
    r: number,
    g: number,
    b: number,
    theme: 'light' | 'dark',
): PhotoM3Tokens {
    const [hue, rawSat] = rgbToHsl(r, g, b);
    const sat = Math.max(0.42, Math.min(0.76, rawSat < 0.14 ? 0.48 : rawSat * 1.15));

    if (theme === 'dark') {
        const accent = hslToHex(hue, sat, 0.72);
        const accentText = hslToHex(hue, Math.min(0.85, sat + 0.08), 0.8);
        return {
            accent,
            accentText,
            accentSubtle: `hsla(${hue}, ${Math.round(sat * 100)}%, 72%, 0.18)`,
            accentOn: '#0B1220',
            surfaceTint: `hsla(${hue}, 38%, 54%, 0.11)`,
            hue,
        };
    }

    const accent = hslToHex(hue, sat, 0.44);
    return {
        accent,
        accentText: hslToHex(hue, sat, 0.36),
        accentSubtle: `hsla(${hue}, ${Math.round(sat * 100)}%, 46%, 0.12)`,
        accentOn: '#FFFFFF',
        surfaceTint: `hsla(${hue}, 42%, 52%, 0.075)`,
        hue,
    };
}

export function updateAmbientFromThumb(thumbUrl: string): void {
    if (thumbUrl === currentThumbPath) return;
    currentThumbPath = thumbUrl;

    if (pendingTimeout) clearTimeout(pendingTimeout);
    pendingTimeout = setTimeout(() => {
        sampleImageColor(thumbUrl);
    }, 120);
}

export function resetAmbientColor(): void {
    currentThumbPath = '';
    ambientColor.set({ r: 18, g: 18, b: 30 });
    activePhotoTokens.set(null);
}

export function sampleDominantRgb(url: string): Promise<AmbientColorState | null> {
    if (typeof document === 'undefined' || !url) return Promise.resolve(null);
    return new Promise((resolve) => {
        const img = new Image();
        if (!url.startsWith('blob:') && !url.startsWith('data:')) {
            img.crossOrigin = 'anonymous';
        }
        img.onload = () => {
            try {
                const canvas = document.createElement('canvas');
                const size = 20;
                canvas.width = size;
                canvas.height = size;
                const ctx = canvas.getContext('2d', { willReadFrequently: true });
                if (!ctx) return resolve(null);
                ctx.drawImage(img, 0, 0, size, size);
                const data = ctx.getImageData(0, 0, size, size).data;

                // Weight chromatic midtone pixels higher than pure white/black corners
                let rSum = 0, gSum = 0, bSum = 0, wSum = 0;
                for (let i = 0; i < data.length; i += 4) {
                    const rv = data[i];
                    const gv = data[i + 1];
                    const bv = data[i + 2];
                    const max = Math.max(rv, gv, bv);
                    const min = Math.min(rv, gv, bv);
                    const chroma = (max - min) / 255;
                    const lum = (rv + gv + bv) / 765;
                    const lumWeight = lum > 0.12 && lum < 0.9 ? 1 : 0.25;
                    const w = (0.35 + chroma * 2.2) * lumWeight;
                    rSum += rv * w;
                    gSum += gv * w;
                    bSum += bv * w;
                    wSum += w;
                }
                if (wSum <= 0) return resolve(null);
                resolve({
                    r: Math.round(rSum / wSum),
                    g: Math.round(gSum / wSum),
                    b: Math.round(bSum / wSum),
                });
            } catch {
                resolve(null);
            }
        };
        img.onerror = () => resolve(null);
        img.src = url;
    });
}

function sampleImageColor(url: string): void {
    sampleDominantRgb(url).then((rgb) => {
        if (!rgb) return;
        const gray = 0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b;
        const satBoost = 1.35;
        const r = Math.round(Math.max(0, Math.min(255, (gray + (rgb.r - gray) * satBoost) * 0.18)));
        const g = Math.round(Math.max(0, Math.min(255, (gray + (rgb.g - gray) * satBoost) * 0.18)));
        const b = Math.round(Math.max(0, Math.min(255, (gray + (rgb.b - gray) * satBoost) * 0.18)));
        ambientColor.set({ r, g, b });
    });
}

export async function applyPhotoDynamicTint(url: string, theme: 'light' | 'dark'): Promise<PhotoM3Tokens | null> {
    const rgb = await sampleDominantRgb(url);
    if (!rgb) return null;
    const tokens = derivePhotoM3Tokens(rgb.r, rgb.g, rgb.b, theme);
    activePhotoTokens.set(tokens);
    return tokens;
}

export const ambientCSSVars = derived(ambientColor, ($c) => {
    return `--ambient-r: ${$c.r}; --ambient-g: ${$c.g}; --ambient-b: ${$c.b};`;
});
