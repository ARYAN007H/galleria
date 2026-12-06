// ── LightCraft v0.21 DevelopSettings Bridge ──
// Maps Galleria's editor state (camelCase, UI-shaped) to/from LightCraft v0.21's
// `DevelopSettings` JSON wire format, plus clean preset scaling and selective
// category merging for multi-photo Batch Sync.

import type {
    AdjustmentState,
    BokehShape,
    BrushStroke,
    ColorWheelState,
    HealSpot,
    MaskLayer,
    PointColorSwatch,
    ToneCurvePoint,
    UprightMode,
} from './adjustments';
import { cloneAdjustments, defaultAdjustments } from './adjustments';

export interface DevPoint { x: number; y: number }
export interface DevHsl { hue: number; sat: number; lum: number }
export interface DevWheel { hue: number; sat: number; lum: number }

export interface DevPointColor {
    id: string;
    name?: string;
    enabled?: boolean;
    src_hue: number;
    src_sat: number;
    src_lum: number;
    hue_shift: number;
    sat_shift: number;
    lum_shift: number;
    range: number;
}

export interface DevSpot {
    id: string;
    mode: 'heal' | 'clone';
    x: number;
    y: number;
    src_x: number;
    src_y: number;
    radius: number;
    feather: number;
    opacity: number;
}

export interface DevelopSettings {
    version?: number;
    profile?: { id?: string; amount?: number };
    treatment?: 'color' | 'bw';
    hdr?: { enabled?: boolean; max_boost?: number };
    wb?: {
        mode?: AdjustmentState['wbMode'];
        temp?: number;
        tint?: number;
    };
    light?: {
        exposure?: number; contrast?: number; highlights?: number;
        shadows?: number; whites?: number; blacks?: number;
    };
    curve?: {
        highlights?: number; lights?: number; darks?: number; shadows?: number;
        split_shadows?: number; split_mid?: number; split_highlights?: number;
        master?: DevPoint[]; red?: DevPoint[]; green?: DevPoint[]; blue?: DevPoint[];
        refine_saturation?: number;
    };
    color?: { vibrance?: number; saturation?: number };
    mixer?: Partial<Record<'red' | 'orange' | 'yellow' | 'green' | 'aqua' | 'blue' | 'purple' | 'magenta', DevHsl>>;
    bw_mix?: Partial<Record<'red' | 'orange' | 'yellow' | 'green' | 'aqua' | 'blue' | 'purple' | 'magenta', number>>;
    point_color?: DevPointColor[];
    grading?: {
        shadows?: DevWheel; midtones?: DevWheel; highlights?: DevWheel; global?: DevWheel;
        blending?: number; balance?: number;
    };
    effects?: { texture?: number; clarity?: number; dehaze?: number };
    lens_blur?: {
        enabled?: boolean;
        amount?: number;
        bokeh_shape?: BokehShape;
        bokeh_boost?: number;
        focal_range?: number;
        focus_x?: number;
        focus_y?: number;
        ai_focus?: boolean;
    };
    vignette?: {
        amount?: number; midpoint?: number; roundness?: number; feather?: number;
        highlights?: number; style?: 'highlightPriority' | 'colorPriority' | 'paintOverlay';
    };
    grain?: { amount?: number; size?: number; roughness?: number; seed?: number; version?: 3 | 4 };
    detail?: {
        sharpen_amount?: number; sharpen_radius?: number; sharpen_detail?: number; sharpen_masking?: number;
        nr_luminance?: number; nr_detail?: number; nr_contrast?: number;
        nr_color?: number; nr_color_detail?: number; nr_color_smoothness?: number;
        remove_hot_pixels?: boolean;
    };
    optics?: {
        remove_ca?: boolean; lens_profile?: boolean;
        profile_distortion?: number; profile_vignetting?: number;
        defringe_purple_amount?: number; defringe_green_amount?: number;
        distortion?: number; vignetting?: number; vignetting_midpoint?: number;
        ca_red?: number; ca_blue?: number;
    };
    geometry?: {
        upright?: UprightMode;
        vertical?: number;
        horizontal?: number;
        rotate?: number;
        aspect?: number;
        scale?: number;
        offset_x?: number;
        offset_y?: number;
    };
    calibration?: {
        shadows_tint?: number;
        red_hue?: number; red_sat?: number;
        green_hue?: number; green_sat?: number;
        blue_hue?: number; blue_sat?: number;
    };
    crop?: {
        geometry?: { rect?: { x0?: number; y0?: number; x1?: number; y1?: number }; angle?: number };
        aspect?: [number, number] | null;
        flip_h?: boolean;
        flip_v?: boolean;
    };
    orientation?: string;
    masks?: DevMask[];
    spots?: DevSpot[];
    lut?: {
        id: string;
        strength?: number;
        size?: number;
        domain_min?: [number, number, number];
        domain_max?: [number, number, number];
        data?: number[];
    };
    [key: string]: unknown;
}

export type DevMaskShape =
    | { kind: 'linear'; start: DevPoint; end: DevPoint }
    | { kind: 'radial'; center: DevPoint; rx: number; ry: number; angle: number; feather: number; invert: boolean }
    | { kind: 'brush'; strokes: BrushStroke[] }
    | { kind: 'luminance_range'; min: number; max: number; feather: number }
    | { kind: 'color_range'; hue: number; tolerance: number; feather: number }
    | { kind: 'ai_subject' }
    | { kind: 'ai_sky' }
    | { kind: 'ai_background' };

export interface DevMask {
    id: number;
    name?: string;
    visible?: boolean;
    invert?: boolean;
    components: Array<{
        op?: 'add' | 'subtract' | 'intersect';
        invert?: boolean;
        shape: DevMaskShape;
    }>;
    adjust?: Record<string, number>;
}

const MIXER_BANDS = ['red', 'orange', 'yellow', 'green', 'aqua', 'blue', 'purple', 'magenta'] as const;

const HUE_TO_DEV = 100 / 180;
const HUE_FROM_DEV = 180 / 100;

function maskIdHash(id: string): number {
    let h = 2166136261;
    for (let i = 0; i < id.length; i++) {
        h ^= id.charCodeAt(i);
        h = Math.imul(h, 16777619);
    }
    return h >>> 0;
}

function toPoints(curve: ToneCurvePoint[]): DevPoint[] {
    return curve.map((p) => ({ x: p.x / 255, y: p.y / 255 }));
}

function fromPoints(curve: DevPoint[] | undefined): ToneCurvePoint[] {
    if (!curve || curve.length < 2) return [{ x: 0, y: 0 }, { x: 255, y: 255 }];
    return curve.map((p) => ({ x: Math.round(p.x * 255), y: Math.round(p.y * 255) }));
}

function wheelToDev(w: ColorWheelState): DevWheel {
    return { hue: w.hue, sat: w.saturation, lum: w.luminance };
}

function wheelFromDev(w: DevWheel | undefined): ColorWheelState {
    return { hue: w?.hue ?? 0, saturation: w?.sat ?? 0, luminance: w?.lum ?? 0 };
}

function localAdjustmentsToDev(a: Partial<AdjustmentState>): Record<string, number> {
    const out: Record<string, number> = {};
    const direct: Array<[string, string]> = [
        ['exposure', 'exposure'], ['contrast', 'contrast'], ['highlights', 'highlights'],
        ['shadows', 'shadows'], ['whites', 'whites'], ['blacks', 'blacks'],
        ['texture', 'texture'], ['clarity', 'clarity'], ['dehaze', 'dehaze'],
        ['saturation', 'saturation'], ['tint', 'tint'], ['temperature', 'temp'],
        ['hue', 'hue'],
    ];
    for (const [ui, dev] of direct) {
        const v = (a as Record<string, unknown>)[ui];
        if (typeof v === 'number' && v !== 0) {
            out[dev] = ui === 'temperature' ? v - 6500 : v;
        }
    }
    if (typeof a.sharpenAmount === 'number' && a.sharpenAmount !== 0) {
        out.sharpness = Math.min(100, a.sharpenAmount * (100 / 150));
    }
    if (typeof a.nrLuminance === 'number' && a.nrLuminance !== 0) {
        out.noise = a.nrLuminance;
    }
    return out;
}

function localAdjustmentsFromDev(dev: Record<string, number> | undefined): Partial<AdjustmentState> {
    const out: Partial<AdjustmentState> = {};
    if (!dev) return out;
    const pairs: Array<[string, string]> = [
        ['exposure', 'exposure'], ['contrast', 'contrast'], ['highlights', 'highlights'],
        ['shadows', 'shadows'], ['whites', 'whites'], ['blacks', 'blacks'],
        ['texture', 'texture'], ['clarity', 'clarity'], ['dehaze', 'dehaze'],
        ['saturation', 'saturation'], ['tint', 'tint'], ['hue', 'hue'],
    ];
    for (const [d, ui] of pairs) {
        if (typeof dev[d] === 'number') (out as Record<string, number>)[ui] = dev[d];
    }
    if (typeof dev.temp === 'number') out.temperature = dev.temp + 6500;
    if (typeof dev.sharpness === 'number') out.sharpenAmount = dev.sharpness * 1.5;
    if (typeof dev.noise === 'number') out.nrLuminance = dev.noise;
    return out;
}

function maskToShape(m: MaskLayer): DevMaskShape {
    switch (m.type) {
        case 'linear_gradient':
            return { kind: 'linear', start: { x: m.x1, y: m.y1 }, end: { x: m.x2, y: m.y2 } };
        case 'brush':
            return { kind: 'brush', strokes: m.strokes ?? [] };
        case 'luminance_range':
            return { kind: 'luminance_range', min: m.rangeMin ?? 20, max: m.rangeMax ?? 80, feather: m.feather ?? 15 };
        case 'color_range':
            return { kind: 'color_range', hue: m.rangeHue ?? 210, tolerance: m.rangeTolerance ?? 35, feather: m.feather ?? 15 };
        case 'ai_subject':
            return { kind: 'ai_subject' };
        case 'ai_sky':
            return { kind: 'ai_sky' };
        case 'ai_background':
            return { kind: 'ai_background' };
        case 'radial_gradient':
        default: {
            const featherPct = m.radius > 0 ? Math.max(0, Math.min(100, (m.feather / m.radius) * 100)) : 50;
            return {
                kind: 'radial',
                center: { x: m.x1, y: m.y1 },
                rx: m.radius,
                ry: m.radius,
                angle: 0,
                feather: featherPct,
                invert: false,
            };
        }
    }
}

function masksToDev(masks: MaskLayer[]): DevMask[] {
    return masks.map((m) => ({
        id: maskIdHash(m.id),
        name: m.name,
        visible: m.active,
        invert: m.inverted,
        components: [{ op: 'add' as const, invert: false, shape: maskToShape(m) }],
        adjust: localAdjustmentsToDev(m.adjustments),
    }));
}

function masksFromDev(dev: DevMask[] | undefined): MaskLayer[] {
    if (!dev) return [];
    return dev.map((m, i) => {
        const s = m.components?.[0]?.shape;
        const base: MaskLayer = {
            id: String(m.id ?? i),
            name: m.name ?? `Mask ${i + 1}`,
            type: 'radial_gradient',
            active: m.visible !== false,
            inverted: m.invert === true,
            x1: 0.5,
            y1: 0.5,
            x2: 0.5,
            y2: 0.5,
            radius: 0.25,
            feather: 0.1,
            adjustments: localAdjustmentsFromDev(m.adjust),
        };
        if (!s) return base;
        switch (s.kind) {
            case 'linear':
                return { ...base, type: 'linear_gradient', x1: s.start.x, y1: s.start.y, x2: s.end.x, y2: s.end.y };
            case 'radial':
                return {
                    ...base,
                    type: 'radial_gradient',
                    x1: s.center.x,
                    y1: s.center.y,
                    x2: s.center.x,
                    y2: s.center.y,
                    radius: s.rx,
                    feather: (s.feather / 100) * s.rx,
                };
            case 'brush':
                return { ...base, type: 'brush', strokes: s.strokes ?? [] };
            case 'luminance_range':
                return { ...base, type: 'luminance_range', rangeMin: s.min, rangeMax: s.max, feather: s.feather };
            case 'color_range':
                return { ...base, type: 'color_range', rangeHue: s.hue, rangeTolerance: s.tolerance, feather: s.feather };
            case 'ai_subject':
                return { ...base, type: 'ai_subject' };
            case 'ai_sky':
                return { ...base, type: 'ai_sky' };
            case 'ai_background':
                return { ...base, type: 'ai_background' };
        }
    });
}

/** Full UI state → LightCraft v0.21 DevelopSettings (version 2). */
export function toDevelopSettings(adj: AdjustmentState): DevelopSettings {
    const mixer: NonNullable<DevelopSettings['mixer']> = {};
    const bwMix: NonNullable<DevelopSettings['bw_mix']> = {};
    MIXER_BANDS.forEach((band, i) => {
        const h = adj.hsl[i] ?? { hue: 0, saturation: 0, luminance: 0 };
        mixer[band] = { hue: h.hue * HUE_TO_DEV, sat: h.saturation, lum: h.luminance };
        bwMix[band] = adj.bwMix?.[i] ?? 0;
    });

    return {
        version: 2,
        profile: adj.activePresetId ? { id: adj.activePresetId, amount: adj.presetAmount } : undefined,
        treatment: adj.treatment,
        hdr: {
            enabled: adj.hdrEnabled === true,
            max_boost: adj.hdrMaxBoost ?? 2.0,
        },
        wb: {
            mode: adj.wbMode ?? 'asShot',
            temp: adj.temperature,
            tint: adj.tint,
        },
        light: {
            exposure: adj.exposure, contrast: adj.contrast, highlights: adj.highlights,
            shadows: adj.shadows, whites: adj.whites, blacks: adj.blacks,
        },
        curve: {
            highlights: adj.tcParametricHighlights, lights: adj.tcParametricLights,
            darks: adj.tcParametricDarks, shadows: adj.tcParametricShadows,
            split_shadows: 25, split_mid: 50, split_highlights: 75,
            master: toPoints(adj.toneCurveRgb), red: toPoints(adj.toneCurveR),
            green: toPoints(adj.toneCurveG), blue: toPoints(adj.toneCurveB),
            refine_saturation: adj.refineSaturation ?? 100,
        },
        color: { vibrance: adj.vibrance, saturation: adj.saturation },
        mixer,
        bw_mix: bwMix,
        point_color: (adj.pointColors ?? []).map((p) => ({
            id: p.id,
            name: p.name,
            enabled: p.enabled,
            src_hue: p.srcHue,
            src_sat: p.srcSat,
            src_lum: p.srcLum,
            hue_shift: p.hueShift,
            sat_shift: p.satShift,
            lum_shift: p.lumShift,
            range: p.range,
        })),
        grading: {
            shadows: wheelToDev(adj.cgShadows), midtones: wheelToDev(adj.cgMidtones),
            highlights: wheelToDev(adj.cgHighlights), global: wheelToDev(adj.cgGlobal),
            blending: adj.cgBlending, balance: adj.cgBalance,
        },
        effects: { texture: adj.texture, clarity: adj.clarity, dehaze: adj.dehaze },
        lens_blur: {
            enabled: adj.lensBlurEnabled === true,
            amount: adj.lensBlurAmount ?? 35,
            bokeh_shape: adj.lensBlurBokehShape ?? 'circle',
            bokeh_boost: adj.lensBlurBokehBoost ?? 25,
            focal_range: adj.lensBlurFocalRange ?? 30,
            focus_x: adj.lensBlurFocusX ?? 0.5,
            focus_y: adj.lensBlurFocusY ?? 0.45,
            ai_focus: adj.lensBlurAiFocus ?? true,
        },
        vignette: {
            amount: adj.vignetteAmount, midpoint: adj.vignetteMidpoint,
            roundness: adj.vignetteRoundness, feather: adj.vignetteFeather,
            highlights: adj.vignetteHighlights, style: adj.vignetteStyle ?? 'highlightPriority',
        },
        grain: {
            amount: adj.grainAmount,
            size: adj.grainSize,
            roughness: adj.grainRoughness,
            seed: adj.grainSeed ?? 1337,
            version: adj.grainVersion ?? 4,
        },
        detail: {
            sharpen_amount: adj.sharpenAmount, sharpen_radius: adj.sharpenRadius,
            sharpen_detail: adj.sharpenDetail, sharpen_masking: adj.sharpenMasking,
            nr_luminance: adj.nrLuminance, nr_detail: adj.nrLumDetail, nr_contrast: adj.nrLumContrast,
            nr_color: adj.nrColor, nr_color_detail: adj.nrColorDetail, nr_color_smoothness: adj.nrColorSmooth,
            remove_hot_pixels: adj.removeHotPixels === true,
        },
        optics: {
            remove_ca: adj.removeCA === true,
            lens_profile: adj.lensProfileEnabled === true,
            profile_distortion: adj.profileDistortion ?? 100,
            profile_vignetting: adj.profileVignetting ?? 100,
            defringe_purple_amount: adj.defringePurple ?? 0,
            defringe_green_amount: adj.defringeGreen ?? 0,
            distortion: adj.lensDistortion, vignetting: adj.lensVignetting, vignetting_midpoint: 50,
            ca_red: adj.lensCaRed, ca_blue: adj.lensCaBlue,
        },
        geometry: {
            upright: adj.uprightMode ?? 'off',
            vertical: adj.geomVertical ?? 0,
            horizontal: adj.geomHorizontal ?? 0,
            rotate: adj.geomRotate ?? 0,
            aspect: adj.geomAspect ?? 0,
            scale: adj.geomScale ?? 100,
            offset_x: adj.geomOffsetX ?? 0,
            offset_y: adj.geomOffsetY ?? 0,
        },
        calibration: {
            shadows_tint: adj.calShadowTint,
            red_hue: adj.calRedHue,
            red_sat: adj.calRedSat,
            green_hue: adj.calGreenHue,
            green_sat: adj.calGreenSat,
            blue_hue: adj.calBlueHue,
            blue_sat: adj.calBlueSat,
        },
        crop: {
            geometry: {
                rect: {
                    x0: adj.cropX,
                    y0: adj.cropY,
                    x1: adj.cropX + adj.cropWidth,
                    y1: adj.cropY + adj.cropHeight,
                },
                angle: adj.cropRotation,
            },
            aspect: null,
            flip_h: adj.flipH === true,
            flip_v: adj.flipV === true,
        },
        orientation: 'Normal',
        masks: masksToDev(adj.masks || []),
        spots: (adj.spots || []).map((s) => ({
            id: s.id,
            mode: s.mode,
            x: s.x,
            y: s.y,
            src_x: s.srcX,
            src_y: s.srcY,
            radius: s.radius,
            feather: s.feather,
            opacity: s.opacity,
        })),
        lut: adj.lutId
            ? {
                  id: adj.lutId,
                  strength: adj.lutStrength ?? 100,
              }
            : undefined,
    };
}

/** A saved/partial DevelopSettings JSON (v1 or v2) → UI state, layered over defaults. */
export function applyDevelopSettings(dev: DevelopSettings): AdjustmentState {
    const out = cloneAdjustments(defaultAdjustments);
    if (dev.profile?.id) {
        out.activePresetId = dev.profile.id;
        out.presetAmount = dev.profile.amount ?? 100;
    }
    const wb = dev.wb ?? {};
    out.wbMode = (wb.mode as AdjustmentState['wbMode']) ?? 'asShot';
    out.temperature = wb.temp ?? 6500;
    out.tint = wb.tint ?? 0;

    out.hdrEnabled = dev.hdr?.enabled === true;
    out.hdrMaxBoost = dev.hdr?.max_boost ?? 2.0;

    const l = dev.light ?? {};
    out.exposure = l.exposure ?? 0;
    out.contrast = l.contrast ?? 0;
    out.highlights = l.highlights ?? 0;
    out.shadows = l.shadows ?? 0;
    out.whites = l.whites ?? 0;
    out.blacks = l.blacks ?? 0;

    const c = dev.color ?? {};
    out.vibrance = c.vibrance ?? 0;
    out.saturation = c.saturation ?? 0;

    const e = dev.effects ?? {};
    out.texture = e.texture ?? 0;
    out.clarity = e.clarity ?? 0;
    out.dehaze = e.dehaze ?? 0;

    const lb = dev.lens_blur ?? {};
    out.lensBlurEnabled = lb.enabled === true;
    out.lensBlurAmount = lb.amount ?? 35;
    out.lensBlurBokehShape = lb.bokeh_shape ?? 'circle';
    out.lensBlurBokehBoost = lb.bokeh_boost ?? 25;
    out.lensBlurFocalRange = lb.focal_range ?? 30;
    out.lensBlurFocusX = lb.focus_x ?? 0.5;
    out.lensBlurFocusY = lb.focus_y ?? 0.45;
    out.lensBlurAiFocus = lb.ai_focus ?? true;

    const g = dev.grading ?? {};
    out.cgShadows = wheelFromDev(g.shadows);
    out.cgMidtones = wheelFromDev(g.midtones);
    out.cgHighlights = wheelFromDev(g.highlights);
    out.cgGlobal = wheelFromDev(g.global);
    out.cgBlending = g.blending ?? 50;
    out.cgBalance = g.balance ?? 0;

    const cu = dev.curve ?? {};
    out.tcParametricHighlights = cu.highlights ?? 0;
    out.tcParametricLights = cu.lights ?? 0;
    out.tcParametricDarks = cu.darks ?? 0;
    out.tcParametricShadows = cu.shadows ?? 0;
    out.toneCurveRgb = fromPoints(cu.master);
    out.toneCurveR = fromPoints(cu.red);
    out.toneCurveG = fromPoints(cu.green);
    out.toneCurveB = fromPoints(cu.blue);
    out.refineSaturation = cu.refine_saturation ?? 100;
    out.toneCurveChannel = 'rgb';

    if (dev.mixer) {
        out.hsl = MIXER_BANDS.map((band) => {
            const b = dev.mixer?.[band];
            return { hue: (b?.hue ?? 0) * HUE_FROM_DEV, saturation: b?.sat ?? 0, luminance: b?.lum ?? 0 };
        });
    }
    out.treatment = dev.treatment === 'bw' ? 'bw' : 'color';
    if (dev.bw_mix) {
        out.bwMix = MIXER_BANDS.map((band) => dev.bw_mix?.[band] ?? 0);
    }

    if (Array.isArray(dev.point_color)) {
        out.pointColors = dev.point_color.map((p, idx): PointColorSwatch => ({
            id: p.id || `pc-${idx}`,
            name: p.name ?? `Color ${idx + 1}`,
            enabled: p.enabled !== false,
            srcHue: p.src_hue,
            srcSat: p.src_sat,
            srcLum: p.src_lum,
            hueShift: p.hue_shift,
            satShift: p.sat_shift,
            lumShift: p.lum_shift,
            range: p.range ?? 40,
        }));
    }

    const v = dev.vignette ?? {};
    out.vignetteAmount = v.amount ?? 0;
    out.vignetteMidpoint = v.midpoint ?? 50;
    out.vignetteRoundness = v.roundness ?? 0;
    out.vignetteFeather = v.feather ?? 50;
    out.vignetteHighlights = v.highlights ?? 0;
    out.vignetteStyle = v.style ?? 'highlightPriority';

    const gr = dev.grain ?? {};
    out.grainAmount = gr.amount ?? 0;
    out.grainSize = gr.size ?? 25;
    out.grainRoughness = gr.roughness ?? 50;
    out.grainSeed = gr.seed ?? 1337;
    out.grainVersion = gr.version === 3 ? 3 : 4;

    const d = dev.detail ?? {};
    out.sharpenAmount = d.sharpen_amount ?? 0;
    out.sharpenRadius = d.sharpen_radius ?? 1.0;
    out.sharpenDetail = d.sharpen_detail ?? 25;
    out.sharpenMasking = d.sharpen_masking ?? 0;
    out.nrLuminance = d.nr_luminance ?? 0;
    out.nrLumDetail = d.nr_detail ?? 50;
    out.nrLumContrast = d.nr_contrast ?? 50;
    out.nrColor = d.nr_color ?? 0;
    out.nrColorDetail = d.nr_color_detail ?? 50;
    out.nrColorSmooth = d.nr_color_smoothness ?? 50;
    out.removeHotPixels = d.remove_hot_pixels === true;

    const o = dev.optics ?? {};
    out.lensDistortion = o.distortion ?? 0;
    out.lensVignetting = o.vignetting ?? 0;
    out.lensCaRed = o.ca_red ?? 0;
    out.lensCaBlue = o.ca_blue ?? 0;
    out.removeCA = o.remove_ca === true;
    out.lensProfileEnabled = o.lens_profile === true;
    out.profileDistortion = o.profile_distortion ?? 100;
    out.profileVignetting = o.profile_vignetting ?? 100;
    out.defringePurple = o.defringe_purple_amount ?? 0;
    out.defringeGreen = o.defringe_green_amount ?? 0;

    const geom = dev.geometry;
    if (geom) {
        out.uprightMode = geom.upright ?? 'off';
        out.geomVertical = geom.vertical ?? 0;
        out.geomHorizontal = geom.horizontal ?? 0;
        out.geomRotate = geom.rotate ?? 0;
        out.geomAspect = geom.aspect ?? 0;
        out.geomScale = geom.scale ?? 100;
        out.geomOffsetX = geom.offset_x ?? 0;
        out.geomOffsetY = geom.offset_y ?? 0;
    }

    const cal = dev.calibration;
    if (cal) {
        out.calShadowTint = cal.shadows_tint ?? 0;
        out.calRedHue = cal.red_hue ?? 0;
        out.calRedSat = cal.red_sat ?? 0;
        out.calGreenHue = cal.green_hue ?? 0;
        out.calGreenSat = cal.green_sat ?? 0;
        out.calBlueHue = cal.blue_hue ?? 0;
        out.calBlueSat = cal.blue_sat ?? 0;
    }

    const crop = dev.crop?.geometry;
    if (crop?.rect) {
        out.cropX = crop.rect.x0 ?? 0;
        out.cropY = crop.rect.y0 ?? 0;
        out.cropWidth = Math.max(0.05, (crop.rect.x1 ?? 1) - (crop.rect.x0 ?? 0));
        out.cropHeight = Math.max(0.05, (crop.rect.y1 ?? 1) - (crop.rect.y0 ?? 0));
    }
    out.cropRotation = crop?.angle ?? 0;
    out.flipH = dev.crop?.flip_h === true;
    out.flipV = dev.crop?.flip_v === true;

    out.masks = masksFromDev(dev.masks);
    out.spots = (dev.spots ?? []).map((s, idx): HealSpot => ({
        id: s.id || `spot-${idx}`,
        mode: s.mode === 'clone' ? 'clone' : 'heal',
        x: s.x,
        y: s.y,
        srcX: s.src_x,
        srcY: s.src_y,
        radius: s.radius,
        feather: s.feather,
        opacity: s.opacity,
    }));

    out.lutId = dev.lut?.id ?? null;
    out.lutStrength = typeof dev.lut?.strength === 'number' ? dev.lut.strength : 100;

    return out;
}

export function isDevelopSettings(parsed: unknown): parsed is DevelopSettings {
    return typeof parsed === 'object' && parsed !== null && typeof (parsed as Record<string, unknown>).light === 'object';
}

export function autoPatchToState(patch: {
    light?: Record<string, number>;
    color?: Record<string, number>;
    wb?: { mode?: string; temp?: number; tint?: number };
}): Partial<AdjustmentState> {
    const l = patch.light ?? {};
    const c = patch.color ?? {};
    const wb = patch.wb ?? {};
    return {
        exposure: l.exposure ?? 0,
        contrast: l.contrast ?? 0,
        highlights: l.highlights ?? 0,
        shadows: l.shadows ?? 0,
        whites: l.whites ?? 0,
        blacks: l.blacks ?? 0,
        vibrance: c.vibrance ?? 0,
        saturation: c.saturation ?? 0,
        wbMode: 'custom',
        temperature: wb.temp ?? 6500,
        tint: wb.tint ?? 0,
    };
}

/**
 * Applies a preset cleanly without leaking fields from any previously active preset,
 * preserving the photo's crop, geometry, masks, and heal spots, and scaling intensity
 * by `amountPct` (0-200%).
 */
export function applyPresetCleanly(
    current: AdjustmentState,
    presetId: string,
    presetPatch: Partial<AdjustmentState>,
    amountPct = 100,
): AdjustmentState {
    const factor = Math.max(0, Math.min(2, amountPct / 100));
    const base = cloneAdjustments(defaultAdjustments);

    // Preserve spatial & local edits
    base.cropX = current.cropX;
    base.cropY = current.cropY;
    base.cropWidth = current.cropWidth;
    base.cropHeight = current.cropHeight;
    base.cropRotation = current.cropRotation;
    base.flipH = current.flipH;
    base.flipV = current.flipV;
    base.uprightMode = current.uprightMode;
    base.geomVertical = current.geomVertical;
    base.geomHorizontal = current.geomHorizontal;
    base.geomRotate = current.geomRotate;
    base.geomAspect = current.geomAspect;
    base.geomScale = current.geomScale;
    base.geomOffsetX = current.geomOffsetX;
    base.geomOffsetY = current.geomOffsetY;
    base.masks = JSON.parse(JSON.stringify(current.masks));
    base.spots = JSON.parse(JSON.stringify(current.spots));

    base.activePresetId = presetId;
    base.presetAmount = amountPct;

    if (presetPatch.treatment) base.treatment = presetPatch.treatment;
    if (presetPatch.wbMode) base.wbMode = presetPatch.wbMode;
    if (typeof presetPatch.temperature === 'number') {
        base.temperature = Math.round(6500 + (presetPatch.temperature - 6500) * factor);
    }

    const numericKeys: Array<keyof AdjustmentState> = [
        'tint', 'exposure', 'contrast', 'highlights', 'shadows', 'whites', 'blacks',
        'texture', 'clarity', 'dehaze', 'vibrance', 'saturation',
        'tcParametricHighlights', 'tcParametricLights', 'tcParametricDarks', 'tcParametricShadows',
        'vignetteAmount', 'grainAmount', 'sharpenAmount', 'nrLuminance',
    ];
    for (const k of numericKeys) {
        const v = presetPatch[k];
        if (typeof v === 'number') {
            (base as unknown as Record<string, number>)[k] = Number((v * factor).toFixed(3));
        }
    }

    if (typeof presetPatch.grainSize === 'number') base.grainSize = presetPatch.grainSize;
    if (typeof presetPatch.grainRoughness === 'number') base.grainRoughness = presetPatch.grainRoughness;
    if (presetPatch.grainVersion) base.grainVersion = presetPatch.grainVersion;

    const wheelKeys: Array<'cgShadows' | 'cgMidtones' | 'cgHighlights' | 'cgGlobal'> = [
        'cgShadows', 'cgMidtones', 'cgHighlights', 'cgGlobal',
    ];
    for (const wk of wheelKeys) {
        const w = presetPatch[wk];
        if (w) {
            base[wk] = {
                hue: w.hue,
                saturation: Math.min(100, Math.round(w.saturation * factor)),
                luminance: Math.max(-100, Math.min(100, Math.round(w.luminance * factor))),
            };
        }
    }

    if (presetPatch.bwMix) {
        base.bwMix = presetPatch.bwMix.map((v) => Math.max(-100, Math.min(100, Math.round(v * factor))));
    }
    if (presetPatch.hsl) {
        base.hsl = presetPatch.hsl.map((h) => ({
            hue: Math.round(h.hue * factor),
            saturation: Math.max(-100, Math.min(100, Math.round(h.saturation * factor))),
            luminance: Math.max(-100, Math.min(100, Math.round(h.luminance * factor))),
        }));
    }

    return base;
}

export type SyncCategory =
    | 'basic'
    | 'curve'
    | 'color'
    | 'grading'
    | 'detail'
    | 'effects'
    | 'lensBlur'
    | 'optics'
    | 'transform'
    | 'crop'
    | 'masks';

/**
 * Selectively merges chosen develop categories from `source` into `target`
 * for Copy/Paste & Batch Sync across multiple photographs.
 */
export function mergeDevelopCategories(
    target: AdjustmentState,
    source: AdjustmentState,
    categories: SyncCategory[],
): AdjustmentState {
    const out = cloneAdjustments(target);
    const set = new Set(categories);

    if (set.has('basic')) {
        out.wbMode = source.wbMode;
        out.temperature = source.temperature;
        out.tint = source.tint;
        out.exposure = source.exposure;
        out.contrast = source.contrast;
        out.highlights = source.highlights;
        out.shadows = source.shadows;
        out.whites = source.whites;
        out.blacks = source.blacks;
        out.texture = source.texture;
        out.clarity = source.clarity;
        out.dehaze = source.dehaze;
        out.vibrance = source.vibrance;
        out.saturation = source.saturation;
        out.treatment = source.treatment;
        out.hdrEnabled = source.hdrEnabled;
        out.hdrMaxBoost = source.hdrMaxBoost;
    }
    if (set.has('curve')) {
        out.toneCurveRgb = JSON.parse(JSON.stringify(source.toneCurveRgb));
        out.toneCurveR = JSON.parse(JSON.stringify(source.toneCurveR));
        out.toneCurveG = JSON.parse(JSON.stringify(source.toneCurveG));
        out.toneCurveB = JSON.parse(JSON.stringify(source.toneCurveB));
        out.tcParametricHighlights = source.tcParametricHighlights;
        out.tcParametricLights = source.tcParametricLights;
        out.tcParametricDarks = source.tcParametricDarks;
        out.tcParametricShadows = source.tcParametricShadows;
        out.refineSaturation = source.refineSaturation;
    }
    if (set.has('color')) {
        out.hsl = JSON.parse(JSON.stringify(source.hsl));
        out.bwMix = [...source.bwMix];
        out.pointColors = JSON.parse(JSON.stringify(source.pointColors));
        out.calShadowTint = source.calShadowTint;
        out.calRedHue = source.calRedHue;
        out.calRedSat = source.calRedSat;
        out.calGreenHue = source.calGreenHue;
        out.calGreenSat = source.calGreenSat;
        out.calBlueHue = source.calBlueHue;
        out.calBlueSat = source.calBlueSat;
    }
    if (set.has('grading')) {
        out.cgShadows = { ...source.cgShadows };
        out.cgMidtones = { ...source.cgMidtones };
        out.cgHighlights = { ...source.cgHighlights };
        out.cgGlobal = { ...source.cgGlobal };
        out.cgBlending = source.cgBlending;
        out.cgBalance = source.cgBalance;
        out.lutId = source.lutId ?? null;
        out.lutStrength = source.lutStrength ?? 100;
    }
    if (set.has('detail')) {
        out.sharpenAmount = source.sharpenAmount;
        out.sharpenRadius = source.sharpenRadius;
        out.sharpenDetail = source.sharpenDetail;
        out.sharpenMasking = source.sharpenMasking;
        out.nrLuminance = source.nrLuminance;
        out.nrLumDetail = source.nrLumDetail;
        out.nrLumContrast = source.nrLumContrast;
        out.nrColor = source.nrColor;
        out.nrColorDetail = source.nrColorDetail;
        out.nrColorSmooth = source.nrColorSmooth;
        out.removeHotPixels = source.removeHotPixels;
    }
    if (set.has('effects')) {
        out.vignetteAmount = source.vignetteAmount;
        out.vignetteMidpoint = source.vignetteMidpoint;
        out.vignetteRoundness = source.vignetteRoundness;
        out.vignetteFeather = source.vignetteFeather;
        out.vignetteHighlights = source.vignetteHighlights;
        out.vignetteStyle = source.vignetteStyle;
        out.grainAmount = source.grainAmount;
        out.grainSize = source.grainSize;
        out.grainRoughness = source.grainRoughness;
        out.grainSeed = source.grainSeed;
        out.grainVersion = source.grainVersion;
    }
    if (set.has('lensBlur')) {
        out.lensBlurEnabled = source.lensBlurEnabled;
        out.lensBlurAmount = source.lensBlurAmount;
        out.lensBlurBokehShape = source.lensBlurBokehShape;
        out.lensBlurBokehBoost = source.lensBlurBokehBoost;
        out.lensBlurFocalRange = source.lensBlurFocalRange;
        out.lensBlurFocusX = source.lensBlurFocusX;
        out.lensBlurFocusY = source.lensBlurFocusY;
        out.lensBlurAiFocus = source.lensBlurAiFocus;
    }
    if (set.has('optics')) {
        out.lensDistortion = source.lensDistortion;
        out.lensVignetting = source.lensVignetting;
        out.lensCaRed = source.lensCaRed;
        out.lensCaBlue = source.lensCaBlue;
        out.removeCA = source.removeCA;
        out.lensProfileEnabled = source.lensProfileEnabled;
        out.profileDistortion = source.profileDistortion;
        out.profileVignetting = source.profileVignetting;
        out.defringePurple = source.defringePurple;
        out.defringeGreen = source.defringeGreen;
    }
    if (set.has('transform')) {
        out.uprightMode = source.uprightMode;
        out.geomVertical = source.geomVertical;
        out.geomHorizontal = source.geomHorizontal;
        out.geomRotate = source.geomRotate;
        out.geomAspect = source.geomAspect;
        out.geomScale = source.geomScale;
        out.geomOffsetX = source.geomOffsetX;
        out.geomOffsetY = source.geomOffsetY;
    }
    if (set.has('crop')) {
        out.cropX = source.cropX;
        out.cropY = source.cropY;
        out.cropWidth = source.cropWidth;
        out.cropHeight = source.cropHeight;
        out.cropRotation = source.cropRotation;
        out.flipH = source.flipH;
        out.flipV = source.flipV;
    }
    if (set.has('masks')) {
        out.masks = JSON.parse(JSON.stringify(source.masks));
        out.spots = JSON.parse(JSON.stringify(source.spots));
    }

    return out;
}
