// ── Editing Adjustment State (LightCraft v0.21 Parity) ──
// Type definitions, defaults, and curated film recipes for all develop parameters.

import { toDevelopSettings } from './developSettings';

export interface ToneCurvePoint {
    x: number; // 0-255
    y: number; // 0-255
}

export interface HSLChannelState {
    hue: number;        // -180 to 180
    saturation: number; // -100 to 100
    luminance: number;  // -100 to 100
}

export interface ColorWheelState {
    hue: number;        // 0-360
    saturation: number; // 0-100
    luminance: number;  // -100 to 100
}

export interface PointColorSwatch {
    id: string;
    name: string;
    enabled: boolean;
    /** Target hue in degrees (0-360) */
    srcHue: number;
    /** Target saturation (0-100) */
    srcSat: number;
    /** Target luminance (0-100) */
    srcLum: number;
    /** Hue shift (-100 to 100) */
    hueShift: number;
    /** Saturation shift (-100 to 100) */
    satShift: number;
    /** Luminance shift (-100 to 100) */
    lumShift: number;
    /** Tolerance range (10-100) */
    range: number;
}

export interface HealSpot {
    id: string;
    mode: 'heal' | 'clone';
    /** Normalized target coordinates [0..1] */
    x: number;
    y: number;
    /** Normalized source patch coordinates [0..1] */
    srcX: number;
    srcY: number;
    /** Normalized radius [0.005..0.15] */
    radius: number;
    /** Feather [0..100] */
    feather: number;
    /** Opacity [0..100] */
    opacity: number;
}

export interface BrushStroke {
    points: Array<{ x: number; y: number }>;
    size: number;
    feather: number;
    flow: number;
    density: number;
    erase: boolean;
}

export type MaskType =
    | 'linear_gradient'
    | 'radial_gradient'
    | 'brush'
    | 'luminance_range'
    | 'color_range'
    | 'ai_subject'
    | 'ai_sky'
    | 'ai_background';

export interface MaskLayer {
    id: string;
    name: string;
    type: MaskType;
    active: boolean;
    inverted: boolean;
    /** Sub-mask compositing operation against the active mask stack */
    blendOp?: 'add' | 'subtract' | 'intersect';

    // Linear / Radial geometry [0..1]
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    radius: number;
    feather: number;

    // Brush strokes (when type === 'brush')
    strokes?: BrushStroke[];

    // Range mask parameters (luminance_range / color_range)
    rangeMin?: number;    // 0-100
    rangeMax?: number;    // 0-100
    rangeHue?: number;    // 0-360
    rangeTolerance?: number; // 0-100

    // Isolated local adjustment overrides
    adjustments: Partial<AdjustmentState>;
}

export type BokehShape = 'circle' | 'bubble' | 'pentagon' | 'ring' | 'catseye';
export type UprightMode = 'off' | 'auto' | 'level' | 'vertical' | 'full';

export interface AdjustmentState {
    // ── Basic & White Balance ──
    wbMode: 'asShot' | 'auto' | 'daylight' | 'cloudy' | 'shade' | 'tungsten' | 'fluorescent' | 'flash' | 'custom';
    temperature: number; // 2000-50000K
    tint: number;        // -150 to 150
    exposure: number;    // -5 to +5 EVs
    contrast: number;    // -100 to 100
    highlights: number;  // -100 to 100
    shadows: number;     // -100 to 100
    whites: number;      // -100 to 100
    blacks: number;      // -100 to 100
    texture: number;
    clarity: number;
    dehaze: number;
    vibrance: number;
    saturation: number;

    // Treatment & HDR (LightCraft v0.21)
    treatment: 'color' | 'bw';
    bwMix: number[]; // 8 bands, -100 to 100
    hdrEnabled: boolean;
    hdrMaxBoost: number; // 1.0 to 4.0 stops

    // Active Preset Amount Scaling
    activePresetId: string | null;
    presetAmount: number; // 0-200 (%)

    // Tone Curve
    toneCurveChannel: 'rgb' | 'r' | 'g' | 'b';
    toneCurveRgb: ToneCurvePoint[];
    toneCurveR: ToneCurvePoint[];
    toneCurveG: ToneCurvePoint[];
    toneCurveB: ToneCurvePoint[];

    // Parametric Tone Curve
    tcParametricHighlights: number;
    tcParametricLights: number;
    tcParametricDarks: number;
    tcParametricShadows: number;
    refineSaturation: number;

    // HSL (8 color ranges)
    hsl: HSLChannelState[];

    // Point Color (LightCraft v0.21)
    pointColors: PointColorSwatch[];

    // Color Grading
    cgShadows: ColorWheelState;
    cgMidtones: ColorWheelState;
    cgHighlights: ColorWheelState;
    cgGlobal: ColorWheelState;
    cgBlending: number;
    cgBalance: number;

    // Detail & Hot Pixels (LightCraft v0.21)
    sharpenAmount: number;
    sharpenRadius: number;
    sharpenDetail: number;
    sharpenMasking: number;
    nrLuminance: number;
    nrLumDetail: number;
    nrLumContrast: number;
    nrColor: number;
    nrColorDetail: number;
    nrColorSmooth: number;
    removeHotPixels: boolean;

    // Lens Corrections
    lensDistortion: number;
    lensVignetting: number;
    lensCaRed: number;
    lensCaBlue: number;
    removeCA: boolean;
    lensProfileEnabled: boolean;
    profileDistortion: number;
    profileVignetting: number;
    defringePurple: number;
    defringeGreen: number;

    // Lens Blur Bokeh (LightCraft v0.21)
    lensBlurEnabled: boolean;
    lensBlurAmount: number;     // 0-100
    lensBlurBokehShape: BokehShape;
    lensBlurBokehBoost: number; // 0-100
    lensBlurFocalRange: number; // 0-100 (depth band width)
    lensBlurFocusX: number;     // 0-1 focal point X
    lensBlurFocusY: number;     // 0-1 focal point Y
    lensBlurAiFocus: boolean;
    lensBlurVisualizeDepth: boolean;

    // Effects & Process V4 Film Grain (LightCraft v0.21)
    vignetteAmount: number;
    vignetteMidpoint: number;
    vignetteRoundness: number;
    vignetteFeather: number;
    vignetteHighlights: number;
    vignetteStyle: 'highlightPriority' | 'colorPriority' | 'paintOverlay';
    grainAmount: number;
    grainSize: number;
    grainRoughness: number;
    grainSeed: number;
    grainVersion: 3 | 4;

    // Calibration
    calShadowTint: number;
    calRedHue: number;
    calRedSat: number;
    calGreenHue: number;
    calGreenSat: number;
    calBlueHue: number;
    calBlueSat: number;

    // Crop & Upright Geometry (LightCraft v0.21)
    cropX: number;
    cropY: number;
    cropWidth: number;
    cropHeight: number;
    cropRotation: number;
    flipH: boolean;
    flipV: boolean;
    uprightMode: UprightMode;
    geomVertical: number;   // -100 to 100
    geomHorizontal: number; // -100 to 100
    geomRotate: number;     // -10 to 10 deg
    geomAspect: number;     // -100 to 100
    geomScale: number;      // 50 to 150
    geomOffsetX: number;    // -100 to 100
    geomOffsetY: number;    // -100 to 100

    // Local Adjustments & Retouching
    masks: MaskLayer[];
    spots: HealSpot[];

    // 3D .cube LUT & Print Lab Soft Proofing
    lutId?: string | null;
    lutStrength?: number; // 0-100
    softProofProfile?: 'off' | 'matte-rag' | 'glossy-baryta' | 'newsprint' | 'cmyk-coated';
    showGamutWarning?: boolean;
}

export const HSL_COLORS = ['Red', 'Orange', 'Yellow', 'Green', 'Aqua', 'Blue', 'Purple', 'Magenta'] as const;

export const HSL_COLOR_HEX: Record<string, string> = {
    Red: '#ef4444',
    Orange: '#f97316',
    Yellow: '#eab308',
    Green: '#22c55e',
    Aqua: '#06b6d4',
    Blue: '#3b82f6',
    Purple: '#8b5cf6',
    Magenta: '#d946ef',
};

function makeDefaultHSL(): HSLChannelState[] {
    return Array.from({ length: 8 }, () => ({ hue: 0, saturation: 0, luminance: 0 }));
}

function makeDefaultWheel(): ColorWheelState {
    return { hue: 0, saturation: 0, luminance: 0 };
}

export const defaultAdjustments: AdjustmentState = {
    wbMode: 'asShot',
    temperature: 6500,
    tint: 0,
    exposure: 0,
    contrast: 0,
    highlights: 0,
    shadows: 0,
    whites: 0,
    blacks: 0,
    texture: 0,
    clarity: 0,
    dehaze: 0,
    vibrance: 0,
    saturation: 0,

    treatment: 'color',
    bwMix: Array.from({ length: 8 }, () => 0),
    hdrEnabled: false,
    hdrMaxBoost: 2.0,

    activePresetId: null,
    presetAmount: 100,

    toneCurveChannel: 'rgb',
    toneCurveRgb: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
    toneCurveR: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
    toneCurveG: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
    toneCurveB: [{ x: 0, y: 0 }, { x: 255, y: 255 }],

    tcParametricHighlights: 0,
    tcParametricLights: 0,
    tcParametricDarks: 0,
    tcParametricShadows: 0,
    refineSaturation: 100,

    hsl: makeDefaultHSL(),
    pointColors: [],

    cgShadows: makeDefaultWheel(),
    cgMidtones: makeDefaultWheel(),
    cgHighlights: makeDefaultWheel(),
    cgGlobal: makeDefaultWheel(),
    cgBlending: 50,
    cgBalance: 0,

    sharpenAmount: 0,
    sharpenRadius: 1.0,
    sharpenDetail: 25,
    sharpenMasking: 0,
    nrLuminance: 0,
    nrLumDetail: 50,
    nrLumContrast: 50,
    nrColor: 0,
    nrColorDetail: 50,
    nrColorSmooth: 50,
    removeHotPixels: false,

    lensDistortion: 0,
    lensVignetting: 0,
    lensCaRed: 0,
    lensCaBlue: 0,
    removeCA: false,
    lensProfileEnabled: false,
    profileDistortion: 100,
    profileVignetting: 100,
    defringePurple: 0,
    defringeGreen: 0,

    lensBlurEnabled: false,
    lensBlurAmount: 35,
    lensBlurBokehShape: 'circle',
    lensBlurBokehBoost: 25,
    lensBlurFocalRange: 30,
    lensBlurFocusX: 0.5,
    lensBlurFocusY: 0.45,
    lensBlurAiFocus: true,
    lensBlurVisualizeDepth: false,

    vignetteAmount: 0,
    vignetteMidpoint: 50,
    vignetteRoundness: 0,
    vignetteFeather: 50,
    vignetteHighlights: 0,
    vignetteStyle: 'highlightPriority',
    grainAmount: 0,
    grainSize: 25,
    grainRoughness: 50,
    grainSeed: 1337,
    grainVersion: 4,

    calShadowTint: 0,
    calRedHue: 0,
    calRedSat: 0,
    calGreenHue: 0,
    calGreenSat: 0,
    calBlueHue: 0,
    calBlueSat: 0,

    cropX: 0,
    cropY: 0,
    cropWidth: 1.0,
    cropHeight: 1.0,
    cropRotation: 0,
    flipH: false,
    flipV: false,
    uprightMode: 'off',
    geomVertical: 0,
    geomHorizontal: 0,
    geomRotate: 0,
    geomAspect: 0,
    geomScale: 100,
    geomOffsetX: 0,
    geomOffsetY: 0,

    masks: [],
    spots: [],
    lutId: null,
    lutStrength: 100,
    softProofProfile: 'off',
    showGamutWarning: false,
};

export function cloneAdjustments(adj: AdjustmentState): AdjustmentState {
    return JSON.parse(JSON.stringify(adj));
}

/**
 * Convert AdjustmentState to LightCraft v0.21 DevelopSettings JSON.
 */
export function toRustPayload(adj: AdjustmentState): Record<string, unknown> {
    return toDevelopSettings(adj) as unknown as Record<string, unknown>;
}

// ── Curated Film Recipes & LUT Presets ──

export interface FilterPreset {
    id: string;
    name: string;
    category: 'film' | 'monochrome' | 'editorial' | 'custom';
    stockCode?: string;
    swatch: [string, string, string];
    adjustments: Partial<AdjustmentState>;
}

export const filterPresets: FilterPreset[] = [
    {
        id: 'portra-400',
        name: 'Kodak Portra 400',
        category: 'film',
        stockCode: 'K400',
        swatch: ['#d9a87e', '#8e6c56', '#3d332c'],
        adjustments: {
            temperature: 6950,
            tint: 6,
            exposure: 0.15,
            contrast: 8,
            highlights: -18,
            shadows: 22,
            blacks: 8,
            vibrance: 14,
            saturation: -4,
            cgShadows: { hue: 198, saturation: 10, luminance: 2 },
            cgHighlights: { hue: 36, saturation: 14, luminance: 0 },
            grainAmount: 18,
            grainSize: 22,
            grainRoughness: 48,
            grainVersion: 4,
        },
    },
    {
        id: 'classic-chrome',
        name: 'Classic Chrome',
        category: 'film',
        stockCode: 'CCHR',
        swatch: ['#698791', '#b59d82', '#262b30'],
        adjustments: {
            temperature: 6250,
            tint: -4,
            contrast: 22,
            highlights: -20,
            shadows: -10,
            blacks: -8,
            clarity: 10,
            vibrance: -10,
            saturation: -16,
            cgShadows: { hue: 205, saturation: 16, luminance: -4 },
            cgMidtones: { hue: 38, saturation: 8, luminance: 0 },
            grainAmount: 14,
            grainSize: 20,
            grainVersion: 4,
        },
    },
    {
        id: 'cinestill-800t',
        name: 'CineStill 800T',
        category: 'film',
        stockCode: '800T',
        swatch: ['#3c99a8', '#e06944', '#161b26'],
        adjustments: {
            temperature: 5150,
            tint: -6,
            contrast: 24,
            highlights: -12,
            shadows: 14,
            dehaze: 8,
            vibrance: 20,
            cgShadows: { hue: 192, saturation: 26, luminance: -6 },
            cgHighlights: { hue: 16, saturation: 22, luminance: 4 },
            grainAmount: 24,
            grainSize: 28,
            grainRoughness: 56,
            vignetteAmount: -18,
            grainVersion: 4,
        },
    },
    {
        id: 'kodachrome-64',
        name: 'Kodachrome 64',
        category: 'film',
        stockCode: 'KR64',
        swatch: ['#b84333', '#d4a146', '#212936'],
        adjustments: {
            temperature: 6750,
            contrast: 28,
            highlights: -10,
            shadows: -14,
            whites: 10,
            blacks: -12,
            clarity: 14,
            vibrance: 18,
            saturation: 8,
            cgHighlights: { hue: 40, saturation: 16, luminance: 0 },
            grainAmount: 12,
            grainSize: 16,
            grainVersion: 4,
        },
    },
    {
        id: 'ektachrome-e100',
        name: 'Ektachrome E100',
        category: 'film',
        stockCode: 'E100',
        swatch: ['#3b74b8', '#d97a54', '#1b2838'],
        adjustments: {
            temperature: 5900,
            tint: 4,
            contrast: 18,
            highlights: -8,
            shadows: 8,
            vibrance: 26,
            saturation: 10,
            clarity: 12,
            cgShadows: { hue: 222, saturation: 14, luminance: -2 },
            grainAmount: 10,
            grainSize: 15,
            grainVersion: 4,
        },
    },
    {
        id: 'polaroid-sx70',
        name: 'Polaroid SX-70',
        category: 'film',
        stockCode: 'SX70',
        swatch: ['#c7b589', '#75917a', '#35312c'],
        adjustments: {
            temperature: 7200,
            tint: -10,
            contrast: -12,
            highlights: -16,
            shadows: 24,
            blacks: 26,
            saturation: -18,
            dehaze: -10,
            cgShadows: { hue: 145, saturation: 16, luminance: 8 },
            cgHighlights: { hue: 48, saturation: 18, luminance: 0 },
            vignetteAmount: -22,
            grainAmount: 22,
            grainSize: 32,
            grainVersion: 4,
        },
    },
    {
        id: 'ilford-hp5',
        name: 'Ilford HP5 Plus',
        category: 'monochrome',
        stockCode: 'HP5+',
        swatch: ['#d6d6d6', '#7a7a7a', '#1e1e1e'],
        adjustments: {
            treatment: 'bw',
            contrast: 22,
            highlights: -14,
            shadows: 12,
            blacks: -8,
            clarity: 14,
            bwMix: [12, 16, 10, -8, -14, -22, -10, 0],
            grainAmount: 28,
            grainSize: 28,
            grainRoughness: 60,
            grainVersion: 4,
        },
    },
    {
        id: 'leica-monochrom',
        name: 'Leica Monochrom',
        category: 'monochrome',
        stockCode: 'M11M',
        swatch: ['#f0f0f0', '#585858', '#0d0d0d'],
        adjustments: {
            treatment: 'bw',
            contrast: 38,
            highlights: -8,
            shadows: -14,
            whites: 16,
            blacks: -22,
            clarity: 26,
            texture: 18,
            bwMix: [18, 12, 6, -12, -20, -30, -14, 8],
            vignetteAmount: -14,
            grainAmount: 10,
            grainSize: 16,
            grainVersion: 4,
        },
    },
    {
        id: 'archival-silver',
        name: 'Archival Silver',
        category: 'monochrome',
        stockCode: 'AG-1',
        swatch: ['#dfd9ce', '#80796e', '#24211d'],
        adjustments: {
            treatment: 'bw',
            contrast: 16,
            highlights: -18,
            shadows: 18,
            blacks: 6,
            cgShadows: { hue: 36, saturation: 10, luminance: 0 },
            cgHighlights: { hue: 42, saturation: 8, luminance: 2 },
            grainAmount: 16,
            grainSize: 22,
            grainVersion: 4,
        },
    },
    {
        id: 'nordic-matte',
        name: 'Nordic Matte',
        category: 'editorial',
        stockCode: 'NRD',
        swatch: ['#b7c2c7', '#6c7a82', '#262d33'],
        adjustments: {
            temperature: 5850,
            tint: -4,
            contrast: -8,
            highlights: -24,
            shadows: 20,
            blacks: 18,
            saturation: -22,
            vibrance: 8,
            clarity: 8,
            cgShadows: { hue: 210, saturation: 12, luminance: 4 },
        },
    },
    {
        id: 'golden-atelier',
        name: 'Golden Atelier',
        category: 'editorial',
        stockCode: 'GLD',
        swatch: ['#e0b06d', '#9e7045', '#2c2017'],
        adjustments: {
            temperature: 7600,
            tint: 8,
            exposure: 0.15,
            contrast: 14,
            highlights: -16,
            shadows: 16,
            vibrance: 18,
            cgHighlights: { hue: 38, saturation: 18, luminance: 4 },
            vignetteAmount: -12,
        },
    },
    {
        id: 'tokyo-rain',
        name: 'Tokyo Rain',
        category: 'editorial',
        stockCode: 'TYO',
        swatch: ['#489fb5', '#d9534f', '#121721'],
        adjustments: {
            temperature: 5400,
            tint: 6,
            exposure: -0.1,
            contrast: 30,
            highlights: -20,
            shadows: 18,
            clarity: 18,
            dehaze: 14,
            vibrance: 24,
            cgShadows: { hue: 202, saturation: 24, luminance: -6 },
            cgHighlights: { hue: 350, saturation: 14, luminance: 2 },
            vignetteAmount: -20,
        },
    },
];
