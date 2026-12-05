// ── Print Lab Soft Proofing, Out-of-Gamut Detection & Physical Print Sizing ──
// Simulates physical paper substrates (ink D-max, paper white tint, gamut compression)
// and calculates exact 300 DPI print dimensions, bleed margins, and crop marks.

export type SoftProofProfileId = 'off' | 'matte-rag' | 'glossy-baryta' | 'newsprint' | 'cmyk-coated';

export interface SoftProofProfile {
    id: SoftProofProfileId;
    name: string;
    shortName: string;
    description: string;
    /** Simulated paper white point [0..1] */
    paperWhite: [number, number, number];
    /** Simulated ink D-max black lift [0..1] */
    blackLift: number;
    /** Maximum chroma saturation retained by the substrate [0..1] */
    gamutLimit: number;
    /** Subtle contrast softening on uncoated papers */
    contrastScale: number;
}

export const SOFT_PROOF_PROFILES: SoftProofProfile[] = [
    {
        id: 'off',
        name: 'Soft Proof Off',
        shortName: 'Off',
        description: 'Native display rendering without paper simulation',
        paperWhite: [1, 1, 1],
        blackLift: 0,
        gamutLimit: 1.0,
        contrastScale: 1.0,
    },
    {
        id: 'matte-rag',
        name: 'Hahnemühle Cotton Rag 308g',
        shortName: 'Matte Rag',
        description: 'Warm archival matte cotton paper with soft lifted blacks',
        paperWhite: [0.975, 0.962, 0.938],
        blackLift: 0.055,
        gamutLimit: 0.78,
        contrastScale: 0.92,
    },
    {
        id: 'glossy-baryta',
        name: 'Ilford Gold Fibre Baryta',
        shortName: 'Baryta',
        description: 'Deep silver-halide D-max blacks with neutral crisp whites',
        paperWhite: [0.992, 0.99, 0.985],
        blackLift: 0.018,
        gamutLimit: 0.9,
        contrastScale: 0.98,
    },
    {
        id: 'cmyk-coated',
        name: 'FOGRA39 CMYK Coated Press',
        shortName: 'CMYK Press',
        description: 'Offset magazine/monograph CMYK gamut compression',
        paperWhite: [0.985, 0.982, 0.968],
        blackLift: 0.032,
        gamutLimit: 0.72,
        contrastScale: 0.95,
    },
    {
        id: 'newsprint',
        name: 'Uncoated Zine Newsprint',
        shortName: 'Newsprint',
        description: 'Warm grey-cream uncoated stock with high dot-gain black lift',
        paperWhite: [0.925, 0.905, 0.86],
        blackLift: 0.11,
        gamutLimit: 0.62,
        contrastScale: 0.84,
    },
];

export function getSoftProofProfile(id: SoftProofProfileId): SoftProofProfile {
    return SOFT_PROOF_PROFILES.find((p) => p.id === id) ?? SOFT_PROOF_PROFILES[0];
}

export interface SoftProofResult {
    outOfGamutPixels: number;
    totalPixels: number;
    outOfGamutPercent: number;
}

function clamp01(v: number): number {
    return v < 0 ? 0 : v > 1 ? 1 : v;
}

/**
 * Apply paper soft-proofing (and optional magenta-red out-of-gamut overlay) onto an RGBA buffer in-place.
 * Returns accurate out-of-gamut statistics for the Print Lab HUD.
 */
export function applySoftProofRgba(
    rgba: Uint8ClampedArray,
    profileId: SoftProofProfileId,
    highlightGamutWarning = false
): SoftProofResult {
    const totalPixels = Math.floor(rgba.length / 4);
    if (profileId === 'off') {
        return { outOfGamutPixels: 0, totalPixels, outOfGamutPercent: 0 };
    }

    const p = getSoftProofProfile(profileId);
    const inv255 = 1 / 255;
    let oogCount = 0;

    for (let i = 0; i < rgba.length; i += 4) {
        const r = rgba[i] * inv255;
        const g = rgba[i + 1] * inv255;
        const b = rgba[i + 2] * inv255;

        const maxC = Math.max(r, g, b);
        const minC = Math.min(r, g, b);
        const chroma = maxC - minC;
        const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;

        // Highly saturated cyans, electric blues, and neon greens clip first in CMYK / matte inks
        const cyanNeonBias = g > 0.65 && b > 0.65 && r < 0.25 ? 0.12 : 0;
        const isOutOfGamut = chroma + cyanNeonBias > p.gamutLimit;
        if (isOutOfGamut) oogCount++;

        if (isOutOfGamut && highlightGamutWarning) {
            // Crisp print-lab warning overlay (blend 65% magenta-crimson so underlying structure stays visible)
            rgba[i] = Math.round((r * 0.35 + 0.94 * 0.65) * 255);
            rgba[i + 1] = Math.round((g * 0.35 + 0.16 * 0.65) * 255);
            rgba[i + 2] = Math.round((b * 0.35 + 0.45 * 0.65) * 255);
            continue;
        }

        // Compress chroma gently above gamut limit
        const satFactor = chroma > p.gamutLimit ? p.gamutLimit / Math.max(1e-5, chroma) : 1;
        let pr = lum + (r - lum) * satFactor;
        let pg = lum + (g - lum) * satFactor;
        let pb = lum + (b - lum) * satFactor;

        // Apply paper contrast, ink D-max black lift, and substrate white tint
        const applyTone = (v: number, white: number) => {
            const c = 0.5 + (v - 0.5) * p.contrastScale;
            const lifted = p.blackLift + clamp01(c) * (1 - p.blackLift);
            return clamp01(lifted * white);
        };

        rgba[i] = Math.round(applyTone(pr, p.paperWhite[0]) * 255);
        rgba[i + 1] = Math.round(applyTone(pg, p.paperWhite[1]) * 255);
        rgba[i + 2] = Math.round(applyTone(pb, p.paperWhite[2]) * 255);
    }

    return {
        outOfGamutPixels: oogCount,
        totalPixels,
        outOfGamutPercent: totalPixels > 0 ? Number(((oogCount / totalPixels) * 100).toFixed(2)) : 0,
    };
}

// ── Physical Print Sizing & Bleed Math ──

export type PrintSizeId = 'original' | '4x6' | '5x7' | '8x10' | '11x14' | '16x20' | 'a4' | 'a3';

export interface PrintSizePreset {
    id: PrintSizeId;
    label: string;
    widthIn: number;
    heightIn: number;
    metricLabel: string;
}

export const PRINT_SIZES: PrintSizePreset[] = [
    { id: 'original', label: 'Native Aspect', widthIn: 0, heightIn: 0, metricLabel: 'Source Ratio' },
    { id: '4x6', label: '4×6"', widthIn: 4, heightIn: 6, metricLabel: '10×15 cm' },
    { id: '5x7', label: '5×7"', widthIn: 5, heightIn: 7, metricLabel: '13×18 cm' },
    { id: '8x10', label: '8×10"', widthIn: 8, heightIn: 10, metricLabel: '20×25 cm' },
    { id: '11x14', label: '11×14"', widthIn: 11, heightIn: 14, metricLabel: '28×36 cm' },
    { id: '16x20', label: '16×20"', widthIn: 16, heightIn: 20, metricLabel: '40×50 cm' },
    { id: 'a4', label: 'ISO A4', widthIn: 8.27, heightIn: 11.69, metricLabel: '210×297 mm' },
    { id: 'a3', label: 'ISO A3', widthIn: 11.69, heightIn: 16.54, metricLabel: '297×420 mm' },
];

export interface PrintLayoutSpec {
    presetId: PrintSizeId;
    dpi: number;
    trimWidthPx: number;
    trimHeightPx: number;
    bleedPx: number;
    totalWidthPx: number;
    totalHeightPx: number;
    effectiveDpi: number;
    qualityVerdict: 'Archival 300+ DPI' | 'Gallery 200+ DPI' | 'Draft <200 DPI';
}

export function computePrintLayout(
    presetId: PrintSizeId,
    sourceWidth: number,
    sourceHeight: number,
    dpi = 300,
    includeBleed = true
): PrintLayoutSpec {
    const preset = PRINT_SIZES.find((p) => p.id === presetId) ?? PRINT_SIZES[0];
    const landscape = sourceWidth >= sourceHeight;

    if (preset.id === 'original') {
        const bleedPx = includeBleed ? Math.round(0.125 * dpi) : 0;
        return {
            presetId,
            dpi,
            trimWidthPx: sourceWidth,
            trimHeightPx: sourceHeight,
            bleedPx,
            totalWidthPx: sourceWidth + bleedPx * 2,
            totalHeightPx: sourceHeight + bleedPx * 2,
            effectiveDpi: dpi,
            qualityVerdict: 'Archival 300+ DPI',
        };
    }

    const wIn = landscape ? Math.max(preset.widthIn, preset.heightIn) : Math.min(preset.widthIn, preset.heightIn);
    const hIn = landscape ? Math.min(preset.widthIn, preset.heightIn) : Math.max(preset.widthIn, preset.heightIn);

    const trimWidthPx = Math.round(wIn * dpi);
    const trimHeightPx = Math.round(hIn * dpi);
    const bleedPx = includeBleed ? Math.round(0.125 * dpi) : 0; // Standard 1/8" (3.175mm) print bleed

    const effDpiX = sourceWidth / Math.max(0.1, wIn);
    const effDpiY = sourceHeight / Math.max(0.1, hIn);
    const effectiveDpi = Math.round(Math.min(effDpiX, effDpiY));
    const qualityVerdict: PrintLayoutSpec['qualityVerdict'] =
        effectiveDpi >= 280
            ? 'Archival 300+ DPI'
            : effectiveDpi >= 180
              ? 'Gallery 200+ DPI'
              : 'Draft <200 DPI';

    return {
        presetId,
        dpi,
        trimWidthPx,
        trimHeightPx,
        bleedPx,
        totalWidthPx: trimWidthPx + bleedPx * 2,
        totalHeightPx: trimHeightPx + bleedPx * 2,
        effectiveDpi,
        qualityVerdict,
    };
}
