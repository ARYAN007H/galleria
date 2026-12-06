// ── Browser-Side Real-Time Darkroom Engine (LightCraft v0.21 Web Mirror) ──
// Executes full LightCraft v0.21 develop pipelines directly on ImageData in the
// browser preview environment (and whenever running outside Tauri desktop).
// Zero mock watermarks; outputs true cropped dimensions so crops never stretch.

import type { AdjustmentState, MaskLayer, ToneCurvePoint } from './adjustments';
import { applyDevelopSettings, type DevelopSettings } from './developSettings';
import {
    applyShapeBokeh,
    computeSkyMap,
    computeSubjectSaliencyMap,
    sampleMaskGrid,
    type SpatialMaskGrid,
} from './bokehAndMasks';
import { applyCubeLutRgba, resolveCubeLutById } from './cubeLut';
import { applySoftProofRgba } from '../framing/softProof';

export interface ContentMaskMaps {
    subject?: SpatialMaskGrid;
    sky?: SpatialMaskGrid;
}

export interface RenderedFrame {
    rgba: Uint8ClampedArray;
    width: number;
    height: number;
}

export interface BrowserHistogram {
    r: number[];
    g: number[];
    b: number[];
    lum: number[];
    hdr_headroom_pct: number;
}

function clampByte(v: number): number {
    return v < 0 ? 0 : v > 255 ? 255 : v | 0;
}

function clamp01(v: number): number {
    return v < 0 ? 0 : v > 1 ? 1 : v;
}

/** Build a 256-entry LUT from monotone-clamped tone curve control points. */
function buildCurveLUT(points: ToneCurvePoint[]): Uint8Array {
    const lut = new Uint8Array(256);
    if (!points || points.length < 2) {
        for (let i = 0; i < 256; i++) lut[i] = i;
        return lut;
    }
    const sorted = [...points].sort((a, b) => a.x - b.x);
    for (let x = 0; x < 256; x++) {
        if (x <= sorted[0].x) {
            lut[x] = clampByte(sorted[0].y);
            continue;
        }
        const last = sorted[sorted.length - 1];
        if (x >= last.x) {
            lut[x] = clampByte(last.y);
            continue;
        }
        let seg = 0;
        while (seg < sorted.length - 2 && sorted[seg + 1].x < x) seg++;
        const p0 = sorted[seg];
        const p1 = sorted[seg + 1];
        const t = p1.x === p0.x ? 0 : (x - p0.x) / (p1.x - p0.x);
        // Smoothstep-weighted cubic interpolation for organic photographic roll-off
        const st = t * t * (3 - 2 * t);
        const y = p0.y + (p1.y - p0.y) * (0.65 * t + 0.35 * st);
        lut[x] = clampByte(y);
    }
    return lut;
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
    const max = r > g ? (r > b ? r : b) : (g > b ? g : b);
    const min = r < g ? (r < b ? r : b) : (g < b ? g : b);
    const l = (max + min) * 0.5;
    if (max === min) return [0, 0, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h = 0;
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    return [h * 60, s, l];
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
    const hn = ((h % 360) + 360) % 360;
    if (s <= 0.0001) return [l, l, l];
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(((hn / 60) % 2) - 1));
    const m = l - c * 0.5;
    let r = 0, g = 0, b = 0;
    if (hn < 60) { r = c; g = x; }
    else if (hn < 120) { r = x; g = c; }
    else if (hn < 180) { g = c; b = x; }
    else if (hn < 240) { g = x; b = c; }
    else if (hn < 300) { r = x; b = c; }
    else { r = c; b = x; }
    return [r + m, g + m, b + m];
}

function hueDistanceDeg(a: number, b: number): number {
    const d = Math.abs(((a - b + 540) % 360) - 180);
    return d;
}

const BAND_CENTERS = [0, 30, 60, 120, 180, 235, 280, 325];

export function evalMaskWeight(
    mask: MaskLayer,
    u: number,
    v: number,
    lum: number,
    hue: number,
    contentMaps?: ContentMaskMaps,
): number {
    let w = 0;
    switch (mask.type) {
        case 'linear_gradient': {
            const dx = mask.x2 - mask.x1;
            const dy = mask.y2 - mask.y1;
            const len2 = dx * dx + dy * dy;
            if (len2 < 1e-6) {
                w = 1;
            } else {
                const t = ((u - mask.x1) * dx + (v - mask.y1) * dy) / len2;
                w = 1 - clamp01(t);
            }
            break;
        }
        case 'radial_gradient': {
            const dx = u - mask.x1;
            const dy = v - mask.y1;
            const dist = Math.hypot(dx, dy);
            const r = Math.max(0.01, mask.radius);
            const f = Math.max(0.01, mask.feather);
            w = 1 - clamp01((dist - (r - f)) / (2 * f));
            break;
        }
        case 'brush': {
            const strokes = mask.strokes ?? [];
            for (const st of strokes) {
                const sr = Math.max(0.01, st.size);
                for (const pt of st.points) {
                    const d = Math.hypot(u - pt.x, v - pt.y);
                    if (d < sr) {
                        const falloff = 1 - d / sr;
                        const amt = falloff * (st.flow / 100);
                        w = st.erase ? Math.max(0, w - amt) : Math.min(1, w + amt);
                    }
                }
            }
            break;
        }
        case 'luminance_range': {
            const lPct = lum * 100;
            const lo = mask.rangeMin ?? 20;
            const hi = mask.rangeMax ?? 80;
            const f = Math.max(2, mask.feather ?? 15);
            if (lPct >= lo && lPct <= hi) w = 1;
            else if (lPct < lo) w = clamp01(1 - (lo - lPct) / f);
            else w = clamp01(1 - (lPct - hi) / f);
            break;
        }
        case 'color_range': {
            const tol = Math.max(5, mask.rangeTolerance ?? 35);
            const d = hueDistanceDeg(hue, mask.rangeHue ?? 210);
            w = clamp01(1 - d / tol);
            break;
        }
        case 'ai_sky': {
            if (contentMaps?.sky) {
                w = sampleMaskGrid(contentMaps.sky, u, v);
            } else {
                const posBias = clamp01(1 - (v - 0.1) / 0.55);
                const skyHue = hueDistanceDeg(hue, 210) < 65 ? 1 : 0.45;
                const bright = clamp01((lum - 0.25) * 1.8);
                w = clamp01(posBias * (0.55 * bright + 0.45 * skyHue));
            }
            break;
        }
        case 'ai_subject': {
            if (contentMaps?.subject) {
                w = sampleMaskGrid(contentMaps.subject, u, v);
            } else {
                const d = Math.hypot((u - 0.5) / 0.34, (v - 0.48) / 0.40);
                w = clamp01(1 - (d - 0.55) / 0.6);
            }
            break;
        }
        case 'ai_background': {
            if (contentMaps?.subject) {
                w = 1 - sampleMaskGrid(contentMaps.subject, u, v);
            } else {
                const d = Math.hypot((u - 0.5) / 0.34, (v - 0.48) / 0.40);
                w = 1 - clamp01(1 - (d - 0.55) / 0.6);
            }
            break;
        }
    }
    return mask.inverted ? 1 - w : w;
}

/** Deterministic fast hash for Process V4 film grain. */
function hashNoise(x: number, y: number, seed: number): number {
    let n = Math.imul(x, 374761393) ^ Math.imul(y, 668265263) ^ Math.imul(seed, 1442695041);
    n = Math.imul(n ^ (n >>> 13), 1274126177);
    n ^= n >>> 16;
    return ((n >>> 0) / 4294967295) * 2 - 1;
}

/**
 * Render a full LightCraft v0.21 develop pipeline onto a source image/canvas.
 * Properly outputs true cropped dimensions (never stretches cropped aspect ratios).
 */
export function renderBrowserDevelop(
    source: HTMLImageElement | HTMLCanvasElement,
    settingsOrState: DevelopSettings | AdjustmentState,
    draft = false,
    maxEdgeOverride?: number,
): RenderedFrame {
    const adj: AdjustmentState =
        'exposure' in settingsOrState && 'temperature' in settingsOrState
            ? (settingsOrState as AdjustmentState)
            : applyDevelopSettings(settingsOrState as DevelopSettings);

    const srcW = source instanceof HTMLImageElement ? source.naturalWidth : source.width;
    const srcH = source instanceof HTMLImageElement ? source.naturalHeight : source.height;
    if (srcW === 0 || srcH === 0) {
        return { rgba: new Uint8ClampedArray(4), width: 1, height: 1 };
    }

    // 1. Compute cropped output dimensions (true aspect ratio, capped cleanly for preview speed)
    const cropX = clamp01(adj.cropX ?? 0);
    const cropY = clamp01(adj.cropY ?? 0);
    const cropW = Math.max(0.05, Math.min(1 - cropX, adj.cropWidth ?? 1));
    const cropH = Math.max(0.05, Math.min(1 - cropY, adj.cropHeight ?? 1));

    const totalRotDeg = (adj.cropRotation ?? 0) + (adj.geomRotate ?? 0);
    const normalizedQuarter = ((Math.round(totalRotDeg) % 360) + 360) % 360;
    const isQuarterTurn = normalizedQuarter === 90 || normalizedQuarter === 270;

    const maxEdge = maxEdgeOverride ?? (draft ? 900 : 1600);
    const rawDrawW = Math.max(1, Math.round(srcW * cropW));
    const rawDrawH = Math.max(1, Math.round(srcH * cropH));
    const scale = Math.min(1, maxEdge / Math.max(rawDrawW, rawDrawH));
    const drawW = Math.max(1, Math.round(rawDrawW * scale));
    const drawH = Math.max(1, Math.round(rawDrawH * scale));
    const outW = isQuarterTurn ? drawH : drawW;
    const outH = isQuarterTurn ? drawW : drawH;

    // 2. Geometric stage (crop + straighten + upright + flip)
    const workCanvas = document.createElement('canvas');
    workCanvas.width = outW;
    workCanvas.height = outH;
    const ctx = workCanvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return { rgba: new Uint8ClampedArray(outW * outH * 4), width: outW, height: outH };

    ctx.save();
    ctx.translate(outW / 2, outH / 2);
    const geomScale = (adj.geomScale ?? 100) / 100;
    const aspectStretch = 1 + (adj.geomAspect ?? 0) * 0.0025;
    const uprightTilt = (adj.geomVertical ?? 0) * 0.0018;
    const uprightHoriz = (adj.geomHorizontal ?? 0) * 0.0018;
    // Automatically inscribe image slightly when perspective skew is applied so corners never clip black
    const keystoneZoom = 1 + (Math.abs(uprightTilt) + Math.abs(uprightHoriz)) * 0.9;

    ctx.scale(
        (adj.flipH ? -1 : 1) * geomScale * aspectStretch * keystoneZoom,
        (adj.flipV ? -1 : 1) * geomScale * keystoneZoom,
    );
    if (uprightTilt !== 0 || uprightHoriz !== 0) {
        ctx.transform(1, uprightHoriz, uprightTilt, 1, 0, 0);
    }
    if (totalRotDeg !== 0) {
        ctx.rotate((totalRotDeg * Math.PI) / 180);
    }
    const offX = ((adj.geomOffsetX ?? 0) / 100) * drawW * 0.25;
    const offY = ((adj.geomOffsetY ?? 0) / 100) * drawH * 0.25;
    ctx.translate(-drawW / 2 + offX, -drawH / 2 + offY);

    ctx.drawImage(
        source,
        cropX * srcW,
        cropY * srcH,
        cropW * srcW,
        cropH * srcH,
        0,
        0,
        drawW,
        drawH,
    );
    ctx.restore();

    // 3. Heal / Clone spots (before tonal grading so patched regions inherit grading naturally)
    if (adj.spots && adj.spots.length > 0) {
        for (const sp of adj.spots) {
            const tx = sp.x * outW;
            const ty = sp.y * outH;
            const sx = sp.srcX * outW;
            const sy = sp.srcY * outH;
            const r = Math.max(4, sp.radius * Math.min(outW, outH));
            ctx.save();
            ctx.globalAlpha = clamp01((sp.opacity ?? 100) / 100);
            ctx.beginPath();
            ctx.arc(tx, ty, r, 0, Math.PI * 2);
            ctx.clip();
            ctx.drawImage(
                workCanvas,
                sx - r, sy - r, r * 2, r * 2,
                tx - r, ty - r, r * 2, r * 2,
            );
            ctx.restore();
        }
    }

    const imgData = ctx.getImageData(0, 0, outW, outH);
    const data = imgData.data;
    // Immediately release backing canvas texture to keep GPU/RAM footprint minimal
    workCanvas.width = 0;
    workCanvas.height = 0;

    // 4. Content-aware saliency Subject & Sky maps (computed once when needed)
    const activeMasks = adj.masks.filter((m) => m.active);
    const needsSubjectMap =
        (adj.lensBlurEnabled && !!adj.lensBlurAiFocus) ||
        activeMasks.some((m) => m.type === 'ai_subject' || m.type === 'ai_background');
    const needsSkyMap = activeMasks.some((m) => m.type === 'ai_sky');
    const contentMaps: ContentMaskMaps = {
        subject: needsSubjectMap ? computeSubjectSaliencyMap(data, outW, outH) : undefined,
        sky: needsSkyMap ? computeSkyMap(data, outW, outH) : undefined,
    };

    // 5. Optical 5-shape Aperture Lens Blur (circle / bubble / pentagon / ring / catseye)
    if (adj.lensBlurEnabled && (adj.lensBlurAmount > 0 || adj.lensBlurVisualizeDepth)) {
        applyShapeBokeh(data, outW, outH, {
            amount: adj.lensBlurAmount,
            bokehBoost: adj.lensBlurBokehBoost ?? 0,
            bokehShape: adj.lensBlurBokehShape ?? 'circle',
            focusX: adj.lensBlurFocusX ?? 0.5,
            focusY: adj.lensBlurFocusY ?? 0.45,
            focalRange: adj.lensBlurFocalRange ?? 30,
            autoSubjectFocus: !!adj.lensBlurAiFocus,
            visualizeDepth: !!adj.lensBlurVisualizeDepth,
            subjectMap: contentMaps.subject,
        });
    }

    // Precompute LUTs & coefficients
    const lutMaster = buildCurveLUT(adj.toneCurveRgb);
    const lutR = buildCurveLUT(adj.toneCurveR);
    const lutG = buildCurveLUT(adj.toneCurveG);
    const lutB = buildCurveLUT(adj.toneCurveB);

    const expMult = Math.pow(2, adj.exposure);
    const contrastFactor = 1 + adj.contrast / 100;
    const tempDelta = (adj.temperature - 6500) / 12000;
    const tintDelta = adj.tint / 250;
    const wbR = 1 + tempDelta * 0.45 + tintDelta * 0.12;
    const wbG = 1 - tintDelta * 0.22;
    const wbB = 1 - tempDelta * 0.45 + tintDelta * 0.12;

    const hl = adj.highlights / 100;
    const sh = adj.shadows / 100;
    const wh = adj.whites / 100;
    const bl = adj.blacks / 100;
    const pHi = adj.tcParametricHighlights / 200;
    const pLi = adj.tcParametricLights / 200;
    const pDa = adj.tcParametricDarks / 200;
    const pSh = adj.tcParametricShadows / 200;

    const satMult = 1 + adj.saturation / 100;
    const vib = adj.vibrance / 100;
    const clarityAmt = (adj.clarity + adj.texture * 0.5) / 180;
    const dehazeAmt = adj.dehaze / 120;
    const isBW = adj.treatment === 'bw';

    const hdrBoost = adj.hdrEnabled ? 1 + (adj.hdrMaxBoost - 1) * 0.14 : 1;

    // Color grading RGB tint vectors
    const wheelVec = (w: { hue: number; saturation: number; luminance: number }) => {
        if (w.saturation <= 0 && w.luminance === 0) return null;
        const [rr, gg, bb] = hslToRgb(w.hue, 1, 0.5);
        const s = (w.saturation / 100) * 0.35;
        const l = (w.luminance / 100) * 0.18;
        return [(rr - 0.5) * s + l, (gg - 0.5) * s + l, (bb - 0.5) * s + l] as const;
    };
    const cgSh = wheelVec(adj.cgShadows);
    const cgMid = wheelVec(adj.cgMidtones);
    const cgHi = wheelVec(adj.cgHighlights);
    const cgGl = wheelVec(adj.cgGlobal);
    const hasGrading = !!(cgSh || cgMid || cgHi || cgGl);

    const hasHsl = adj.hsl.some((h) => h.hue !== 0 || h.saturation !== 0 || h.luminance !== 0);
    const hasPointColor = adj.pointColors.some((p) => p.enabled && (p.hueShift !== 0 || p.satShift !== 0 || p.lumShift !== 0));
    const hasVignette = adj.vignetteAmount !== 0;
    const hasGrain = adj.grainAmount > 0;
    const grainStep = Math.max(1, Math.round(adj.grainSize / 20));
    const grainStrength = (adj.grainAmount / 100) * (adj.grainVersion === 4 ? 0.16 : 0.12);

    for (let y = 0; y < outH; y++) {
        const v = y / outH;
        for (let x = 0; x < outW; x++) {
            const u = x / outW;
            const idx = (y * outW + x) * 4;

            let r = data[idx] / 255;
            let g = data[idx + 1] / 255;
            let b = data[idx + 2] / 255;

            // White balance + exposure
            r *= wbR * expMult;
            g *= wbG * expMult;
            b *= wbB * expMult;

            // Dehaze (black-point lift/compression + micro-contrast)
            if (dehazeAmt !== 0) {
                r = (r - 0.08 * dehazeAmt) / (1 - 0.08 * dehazeAmt);
                g = (g - 0.08 * dehazeAmt) / (1 - 0.08 * dehazeAmt);
                b = (b - 0.08 * dehazeAmt) / (1 - 0.08 * dehazeAmt);
            }

            // Tonal zones (highlights, shadows, whites, blacks + parametric curve)
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            const hiMask = lum * lum;
            const shMask = (1 - lum) * (1 - lum);
            const midMask = 4 * lum * (1 - lum);

            const toneShift =
                hl * hiMask * 0.35 +
                sh * shMask * 0.38 +
                wh * Math.pow(clamp01(lum), 3) * 0.26 +
                bl * Math.pow(clamp01(1 - lum), 3) * 0.24 +
                pHi * hiMask * 0.25 +
                pSh * shMask * 0.25 +
                pLi * midMask * clamp01(lum) * 0.25 +
                pDa * midMask * clamp01(1 - lum) * 0.25;

            r += toneShift;
            g += toneShift;
            b += toneShift;

            // Contrast + Clarity midtone punch + HDR specular headroom
            if (contrastFactor !== 1) {
                r = (r - 0.5) * contrastFactor + 0.5;
                g = (g - 0.5) * contrastFactor + 0.5;
                b = (b - 0.5) * contrastFactor + 0.5;
            }
            if (clarityAmt !== 0) {
                const cBoost = 1 + clarityAmt * midMask;
                r = (r - 0.5) * cBoost + 0.5;
                g = (g - 0.5) * cBoost + 0.5;
                b = (b - 0.5) * cBoost + 0.5;
            }
            if (hdrBoost > 1 && lum > 0.6) {
                const boost = 1 + (hdrBoost - 1) * (lum - 0.6) * 0.9;
                r *= boost;
                g *= boost;
                b *= boost;
            }

            // Clamp before curve LUTs
            r = lutR[lutMaster[clampByte(r * 255)]] / 255;
            g = lutG[lutMaster[clampByte(g * 255)]] / 255;
            b = lutB[lutMaster[clampByte(b * 255)]] / 255;

            // Active local masks (supports Add / Subtract / Intersect sub-mask compositing)
            if (activeMasks.length > 0) {
                const [mh, , ml] = rgbToHsl(r, g, b);
                let prevCoverage = 0;
                for (let mi = 0; mi < activeMasks.length; mi++) {
                    const m = activeMasks[mi];
                    const rawW = evalMaskWeight(m, u, v, ml, mh, contentMaps);
                    let w = rawW;
                    if (mi > 0 && m.blendOp === 'subtract') {
                        w = Math.max(0, prevCoverage - rawW);
                    } else if (mi > 0 && m.blendOp === 'intersect') {
                        w = prevCoverage * rawW;
                    }
                    prevCoverage = mi === 0 ? rawW : m.blendOp === 'subtract' ? Math.max(0, prevCoverage - rawW) : m.blendOp === 'intersect' ? prevCoverage * rawW : Math.min(1, Math.max(prevCoverage, rawW));

                    if (w > 0.004) {
                        const ma = m.adjustments;
                        if (typeof ma.exposure === 'number' && ma.exposure !== 0) {
                            const mult = Math.pow(2, ma.exposure * w);
                            r *= mult; g *= mult; b *= mult;
                        }
                        if (typeof ma.contrast === 'number' && ma.contrast !== 0) {
                            const cf = 1 + (ma.contrast / 100) * w;
                            r = (r - 0.5) * cf + 0.5;
                            g = (g - 0.5) * cf + 0.5;
                            b = (b - 0.5) * cf + 0.5;
                        }
                        if (typeof ma.temperature === 'number' && ma.temperature !== 6500) {
                            const td = ((ma.temperature - 6500) / 12000) * w;
                            r *= 1 + td * 0.4;
                            b *= 1 - td * 0.4;
                        }
                        if (typeof ma.saturation === 'number' && ma.saturation !== 0) {
                            const lLoc = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                            const sm = 1 + (ma.saturation / 100) * w;
                            r = lLoc + (r - lLoc) * sm;
                            g = lLoc + (g - lLoc) * sm;
                            b = lLoc + (b - lLoc) * sm;
                        }
                    }
                }
            }

            // Color Mixer / Point Color / B&W Mix
            if (isBW) {
                const [h, s] = rgbToHsl(clamp01(r), clamp01(g), clamp01(b));
                let mixOffset = 0;
                if (s > 0.04) {
                    for (let bi = 0; bi < 8; bi++) {
                        const val = adj.bwMix[bi] ?? 0;
                        if (val === 0) continue;
                        const dist = hueDistanceDeg(h, BAND_CENTERS[bi]);
                        if (dist < 45) {
                            mixOffset += (val / 100) * (1 - dist / 45) * s * 0.35;
                        }
                    }
                }
                const bwLum = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * b + mixOffset);
                r = bwLum; g = bwLum; b = bwLum;
            } else {
                if (hasHsl || hasPointColor) {
                    let [h, s, l] = rgbToHsl(clamp01(r), clamp01(g), clamp01(b));
                    if (hasHsl && s > 0.02) {
                        for (let bi = 0; bi < 8; bi++) {
                            const ch = adj.hsl[bi];
                            if (ch.hue === 0 && ch.saturation === 0 && ch.luminance === 0) continue;
                            const dist = hueDistanceDeg(h, BAND_CENTERS[bi]);
                            if (dist < 42) {
                                const wt = 1 - dist / 42;
                                h += ch.hue * 0.35 * wt;
                                s = clamp01(s * (1 + (ch.saturation / 100) * wt));
                                l = clamp01(l + (ch.luminance / 100) * 0.25 * wt);
                            }
                        }
                    }
                    if (hasPointColor && s > 0.02) {
                        for (const pc of adj.pointColors) {
                            if (!pc.enabled) continue;
                            const tol = Math.max(8, pc.range * 0.7);
                            const hd = hueDistanceDeg(h, pc.srcHue);
                            if (hd < tol) {
                                const wt = Math.pow(1 - hd / tol, 1.4);
                                h += pc.hueShift * 0.6 * wt;
                                s = clamp01(s * (1 + (pc.satShift / 100) * wt));
                                l = clamp01(l + (pc.lumShift / 100) * 0.3 * wt);
                            }
                        }
                    }
                    [r, g, b] = hslToRgb(h, s, l);
                }

                // Vibrance & Saturation
                if (vib !== 0 || satMult !== 1) {
                    const maxC = Math.max(r, g, b);
                    const minC = Math.min(r, g, b);
                    const curSat = maxC - minC;
                    const avg = (r + g + b) / 3;
                    const totalSat = satMult * (1 + vib * (1 - curSat));
                    r = avg + (r - avg) * totalSat;
                    g = avg + (g - avg) * totalSat;
                    b = avg + (b - avg) * totalSat;
                }
            }

            // Color Grading Wheels
            if (hasGrading) {
                lum = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * b);
                if (cgSh) {
                    const w = (1 - lum) * (1 - lum);
                    r += cgSh[0] * w; g += cgSh[1] * w; b += cgSh[2] * w;
                }
                if (cgMid) {
                    const w = 4 * lum * (1 - lum);
                    r += cgMid[0] * w; g += cgMid[1] * w; b += cgMid[2] * w;
                }
                if (cgHi) {
                    const w = lum * lum;
                    r += cgHi[0] * w; g += cgHi[1] * w; b += cgHi[2] * w;
                }
                if (cgGl) {
                    r += cgGl[0]; g += cgGl[1]; b += cgGl[2];
                }
            }

            // Post-Crop Vignette
            if (hasVignette) {
                const dx = (u - 0.5) * 2;
                const dy = (v - 0.5) * 2;
                const dist = Math.hypot(dx, dy) / 1.414;
                const mid = (adj.vignetteMidpoint ?? 50) / 100;
                const feather = Math.max(0.08, (adj.vignetteFeather ?? 50) / 100);
                const vigW = clamp01((dist - mid * 0.85) / feather);
                const vigAmt = (adj.vignetteAmount / 100) * vigW * vigW;
                if (vigAmt < 0) {
                    const mult = Math.max(0.08, 1 + vigAmt * 0.9);
                    r *= mult; g *= mult; b *= mult;
                } else {
                    r += vigAmt * 0.55; g += vigAmt * 0.55; b += vigAmt * 0.55;
                }
            }

            // Process V4 Resolution-Independent Film Grain
            if (hasGrain) {
                const gx = Math.floor(x / grainStep);
                const gy = Math.floor(y / grainStep);
                const n = hashNoise(gx, gy, adj.grainSeed ?? 1337);
                const lumMask = 1 - Math.abs(clamp01(0.2126 * r + 0.7152 * g + 0.0722 * b) - 0.5) * 1.1;
                const delta = n * grainStrength * lumMask;
                r += delta; g += delta; b += delta;
            }

            data[idx] = clampByte(r * 255);
            data[idx + 1] = clampByte(g * 255);
            data[idx + 2] = clampByte(b * 255);
            data[idx + 3] = 255;
        }
    }

    // 6. Optional 3D .cube LUT (trilinear interpolation)
    if (adj.lutId) {
        const cubeLut = resolveCubeLutById(adj.lutId);
        if (cubeLut) {
            applyCubeLutRgba(data, cubeLut, (adj.lutStrength ?? 100) / 100);
        }
    }

    // 7. Optional Print Lab Soft Proofing & Out-of-Gamut Overlay
    if (adj.softProofProfile && adj.softProofProfile !== 'off') {
        applySoftProofRgba(data, adj.softProofProfile, Boolean(adj.showGamutWarning));
    }

    return { rgba: data, width: outW, height: outH };
}

/** Compute 256-bin RGB + Luminance histogram and HDR headroom metric from RGBA pixels. */
export function computeBrowserHistogram(rgba: Uint8ClampedArray): BrowserHistogram {
    const r = new Array<number>(256).fill(0);
    const g = new Array<number>(256).fill(0);
    const b = new Array<number>(256).fill(0);
    const lum = new Array<number>(256).fill(0);
    let brightPixels = 0;
    const total = Math.max(1, rgba.length / 4);

    for (let i = 0; i < rgba.length; i += 4) {
        const rv = rgba[i];
        const gv = rgba[i + 1];
        const bv = rgba[i + 2];
        const lv = Math.min(255, Math.round(0.2126 * rv + 0.7152 * gv + 0.0722 * bv));
        r[rv]++;
        g[gv]++;
        b[bv]++;
        lum[lv]++;
        if (lv >= 245) brightPixels++;
    }

    return {
        r,
        g,
        b,
        lum,
        hdr_headroom_pct: Number(((brightPixels / total) * 100).toFixed(2)),
    };
}
