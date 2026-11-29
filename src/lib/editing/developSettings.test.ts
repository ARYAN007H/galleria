import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { cloneAdjustments, defaultAdjustments, filterPresets } from './adjustments';
import {
    applyDevelopSettings,
    applyPresetCleanly,
    mergeDevelopCategories,
    toDevelopSettings,
} from './developSettings';

describe('LightCraft v0.21 DevelopSettings round-trip & preset scaling', () => {
    it('round-trips full v0.21 settings (HDR, Lens Blur, Point Color, Upright, Grain V4, AI/Brush Masks, Heal Spots)', () => {
        const state = cloneAdjustments(defaultAdjustments);
        state.treatment = 'bw';
        state.hdrEnabled = true;
        state.hdrMaxBoost = 3.2;
        state.exposure = 0.85;
        state.contrast = 24;
        state.lensBlurEnabled = true;
        state.lensBlurAmount = 62;
        state.lensBlurBokehShape = 'catseye';
        state.lensBlurFocusX = 0.42;
        state.lensBlurFocusY = 0.38;
        state.grainAmount = 30;
        state.grainSeed = 4242;
        state.grainVersion = 4;
        state.removeHotPixels = true;
        state.uprightMode = 'vertical';
        state.geomVertical = -18;
        state.flipH = true;
        state.pointColors = [
            {
                id: 'pc-1',
                name: 'Lantern Red',
                enabled: true,
                srcHue: 12,
                srcSat: 78,
                srcLum: 52,
                hueShift: -10,
                satShift: 22,
                lumShift: -6,
                range: 35,
            },
        ];
        state.spots = [
            {
                id: 'sp-1',
                mode: 'heal',
                x: 0.3,
                y: 0.4,
                srcX: 0.35,
                srcY: 0.42,
                radius: 0.03,
                feather: 50,
                opacity: 90,
            },
        ];
        state.masks = [
            {
                id: 'm-sky',
                name: 'Sky',
                type: 'ai_sky',
                active: true,
                inverted: false,
                x1: 0.5, y1: 0.2, x2: 0.5, y2: 0.6,
                radius: 0.3, feather: 0.1,
                adjustments: { exposure: -0.6, dehaze: 20 },
            },
            {
                id: 'm-brush',
                name: 'Subject Brush',
                type: 'brush',
                active: true,
                inverted: false,
                x1: 0.5, y1: 0.5, x2: 0.5, y2: 0.5,
                radius: 0.08, feather: 0.04,
                strokes: [{ points: [{ x: 0.5, y: 0.5 }], size: 0.08, feather: 50, flow: 80, density: 100, erase: false }],
                adjustments: { clarity: 18 },
            },
        ];

        const wire = toDevelopSettings(state);
        assert.equal(wire.version, 2);
        assert.equal(wire.hdr?.enabled, true);
        assert.equal(wire.lens_blur?.bokeh_shape, 'catseye');
        assert.equal(wire.point_color?.length, 1);
        assert.equal(wire.spots?.length, 1);
        assert.equal(wire.masks?.length, 2);

        const restored = applyDevelopSettings(wire);
        assert.equal(restored.treatment, 'bw');
        assert.equal(restored.hdrEnabled, true);
        assert.equal(restored.hdrMaxBoost, 3.2);
        assert.equal(restored.lensBlurEnabled, true);
        assert.equal(restored.lensBlurBokehShape, 'catseye');
        assert.equal(restored.grainSeed, 4242);
        assert.equal(restored.grainVersion, 4);
        assert.equal(restored.removeHotPixels, true);
        assert.equal(restored.uprightMode, 'vertical');
        assert.equal(restored.geomVertical, -18);
        assert.equal(restored.flipH, true);
        assert.equal(restored.pointColors[0].srcHue, 12);
        assert.equal(restored.spots[0].mode, 'heal');
        assert.equal(restored.masks[0].type, 'ai_sky');
        assert.equal(restored.masks[1].type, 'brush');
        assert.equal(restored.masks[1].strokes?.length, 1);
    });

    it('migrates legacy v1 DevelopSettings cleanly without missing defaults', () => {
        const legacy = {
            version: 1,
            light: { exposure: 0.4, contrast: 15 },
            color: { vibrance: 20 },
        };
        const restored = applyDevelopSettings(legacy);
        assert.equal(restored.exposure, 0.4);
        assert.equal(restored.contrast, 15);
        assert.equal(restored.vibrance, 20);
        assert.equal(restored.hdrEnabled, false);
        assert.equal(restored.grainVersion, 4);
        assert.equal(restored.uprightMode, 'off');
    });

    it('applies presets cleanly without leaking prior preset fields and scales by amount', () => {
        const bwPreset = filterPresets.find((p) => p.id === 'ilford-hp5')!;
        const colorPreset = filterPresets.find((p) => p.id === 'portra-400')!;

        let s = cloneAdjustments(defaultAdjustments);
        s.cropX = 0.1;
        s.cropWidth = 0.8;

        // First apply B&W preset
        s = applyPresetCleanly(s, bwPreset.id, bwPreset.adjustments, 100);
        assert.equal(s.treatment, 'bw');
        assert.equal(s.cropX, 0.1);

        // Switching to a color preset MUST NOT retain treatment='bw' from previous preset!
        s = applyPresetCleanly(s, colorPreset.id, colorPreset.adjustments, 50);
        assert.equal(s.treatment, 'color');
        assert.equal(s.cropX, 0.1);
        assert.equal(s.cropWidth, 0.8);
        assert.equal(s.presetAmount, 50);
        assert.equal(s.grainAmount, Math.round((colorPreset.adjustments.grainAmount ?? 0) * 0.5));
    });

    it('merges selected Batch Sync categories without overwriting unselected ones', () => {
        const source = cloneAdjustments(defaultAdjustments);
        source.exposure = 1.25;
        source.grainAmount = 40;
        source.cropX = 0.2;

        const target = cloneAdjustments(defaultAdjustments);
        target.exposure = -0.5;
        target.grainAmount = 5;
        target.cropX = 0.05;

        const synced = mergeDevelopCategories(target, source, ['basic', 'effects']);
        assert.equal(synced.exposure, 1.25);
        assert.equal(synced.grainAmount, 40);
        assert.equal(synced.cropX, 0.05); // crop was NOT selected
    });
});
