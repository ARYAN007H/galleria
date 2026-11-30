import test from 'node:test';
import assert from 'node:assert/strict';
import {
    applyClippingOverlay,
    computeLoupeZoom,
    clampLoupePan,
    combineMaskWeights,
    buildRubylithOverlay,
} from './darkroomTools';
import { evalMaskWeight } from './browserEngine';
import { derivePhotoM3Tokens } from '../ambientColor';
import { computeSlotCropRect, computeStoryboardSlots, defaultStoryboardConfig } from '../storyboards/storyboardLayout';
import type { MaskLayer } from './adjustments';

test('applyClippingOverlay marks crushed shadows blue and blown highlights red', () => {
    // 3 pixels: shadow-clipped (0,0,0), midtone (128,128,128), highlight-clipped (255,255,255)
    const rgba = new Uint8ClampedArray([
        0, 0, 0, 255,
        128, 128, 128, 255,
        255, 255, 255, 255,
    ]);
    const stats = applyClippingOverlay(rgba, { showShadows: true, showHighlights: true });
    assert.equal(stats.clippedShadows, 1);
    assert.equal(stats.clippedHighlights, 1);
    assert.equal(stats.hasShadowClip, true);
    assert.equal(stats.hasHighlightClip, true);
    // Pixel 0 -> cobalt blue
    assert.deepEqual(Array.from(rgba.slice(0, 3)), [37, 99, 235]);
    // Pixel 1 -> untouched midtone
    assert.deepEqual(Array.from(rgba.slice(4, 7)), [128, 128, 128]);
    // Pixel 2 -> crimson red
    assert.deepEqual(Array.from(rgba.slice(8, 11)), [239, 68, 68]);
});

test('computeLoupeZoom anchors zoom around cursor and clamps pan cleanly', () => {
    const base = { zoom: 1, panX: 0, panY: 0 };
    const zoomed = computeLoupeZoom(base, 2, 0.8, 0.2);
    assert.equal(zoomed.zoom, 2);
    assert.ok(zoomed.panX < 0, 'zooming toward right half shifts panX left');
    assert.ok(zoomed.panY > 0, 'zooming toward top half shifts panY down');

    const clamped = clampLoupePan(2, 5, -5);
    assert.equal(clamped.panX, 0.25);
    assert.equal(clamped.panY, -0.25);

    const reset = computeLoupeZoom(zoomed, 1);
    assert.deepEqual(reset, { zoom: 1, panX: 0, panY: 0 });
});

test('combineMaskWeights handles add, subtract, and intersect sub-mask operations', () => {
    assert.equal(
        combineMaskWeights([
            { weight: 0.8, blendOp: 'add' },
            { weight: 0.3, blendOp: 'subtract' },
        ]),
        0.5,
    );
    assert.equal(
        combineMaskWeights([
            { weight: 0.8, blendOp: 'add' },
            { weight: 0.5, blendOp: 'intersect' },
        ]),
        0.4,
    );
    assert.equal(
        combineMaskWeights([
            { weight: 0.4, blendOp: 'add' },
            { weight: 0.9, blendOp: 'add' },
        ]),
        0.9,
    );
});

test('buildRubylithOverlay paints red alpha inside radial mask center and leaves outer edge transparent', () => {
    const radial: MaskLayer = {
        id: 'm1',
        name: 'Radial 1',
        type: 'radial_gradient',
        active: true,
        inverted: false,
        x1: 0.5,
        y1: 0.5,
        x2: 0.5,
        y2: 0.5,
        radius: 0.25,
        feather: 0.05,
        adjustments: {},
    };
    const buf = buildRubylithOverlay(20, 20, radial, evalMaskWeight);
    const centerIdx = (10 * 20 + 10) * 4;
    const cornerIdx = 0;
    assert.equal(buf[centerIdx], 239);
    assert.ok(buf[centerIdx + 3] > 80, 'center should have visible rubylith alpha');
    assert.equal(buf[cornerIdx + 3], 0, 'far corner should be transparent');
});

test('derivePhotoM3Tokens synthesizes accessible light & dark tokens', () => {
    const light = derivePhotoM3Tokens(32, 130, 210, 'light');
    const dark = derivePhotoM3Tokens(32, 130, 210, 'dark');
    assert.match(light.accent, /^#[0-9a-f]{6}$/i);
    assert.equal(light.accentOn, '#FFFFFF');
    assert.equal(dark.accentOn, '#0B1220');
    assert.ok(light.hue >= 190 && light.hue <= 220);
});

test('storyboard 3-Slide 4:5 Carousel layout & per-slot pan/zoom crop math', () => {
    const layout = computeStoryboardSlots({ ...defaultStoryboardConfig, template: 'carousel-4x5' }, 1800);
    assert.equal(layout.slots.length, 3);
    assert.equal(layout.canvasW, 1800);
    assert.equal(layout.canvasH, 750); // 12:5 ratio

    const centered = computeSlotCropRect(2000, 1000, 500, 500, { panX: 0, panY: 0, zoom: 1 });
    assert.equal(centered.sx, 500);
    assert.equal(centered.sw, 1000);

    const zoomedRight = computeSlotCropRect(2000, 1000, 500, 500, { panX: 1, panY: 0, zoom: 2 });
    assert.equal(zoomedRight.sw, 500);
    assert.equal(zoomedRight.sx, 0);
});
