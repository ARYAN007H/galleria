import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
    computeFrameLayout,
    defaultFrameRecipe,
    formatExifTelemetryLine,
    snapWatermarkPosition,
} from './frameEngine';

describe('Print & Frame Atelier layout & watermark engine', () => {
    it('preserves original aspect ratio inside a Leica frame with bottom chin', () => {
        const box = computeFrameLayout(3000, 2000, defaultFrameRecipe, 1500);
        assert.ok(box.photoW > 0 && box.photoH > 0);
        const ratio = box.photoW / box.photoH;
        assert.ok(Math.abs(ratio - 1.5) < 0.02, `Expected 1.5 ratio, got ${ratio}`);
        assert.ok(box.chinHeight > box.photoY, 'Bottom chin should be taller than top border');
        assert.ok(box.photoX > 0 && box.photoY > 0);
    });

    it('locks output canvas precisely to 4:5 Instagram portrait aspect ratio', () => {
        const recipe = { ...defaultFrameRecipe, aspect: '4:5' as const };
        const box = computeFrameLayout(4000, 3000, recipe, 1500);
        assert.equal(box.canvasW, 1200);
        assert.equal(box.canvasH, 1500);
        assert.ok(box.photoX >= 0 && box.photoX + box.photoW <= box.canvasW);
        assert.ok(box.photoY >= 0 && box.photoY + box.photoH <= box.canvasH);
    });

    it('formats EXIF telemetry cleanly with middle dots and normalized ISO prefix', () => {
        const line = formatExifTelemetryLine({
            camera: 'Leica M11',
            lens: 'Summilux 35mm',
            focalLength: '35mm',
            aperture: 'f/2.0',
            shutter: '1/250s',
            iso: 'ISO 400',
            dateTaken: '2025-10-14',
            location: 'Kyoto',
            title: 'Rain Lanterns',
        });
        assert.equal(line, '35mm  ·  f/2.0  ·  1/250s  ·  ISO 400');
    });

    it('snaps watermark position to center/edge guides when within tolerance', () => {
        const centered = snapWatermarkPosition(0.51, 0.49);
        assert.equal(centered.x, 0.5);
        assert.equal(centered.y, 0.5);
        assert.equal(centered.snappedX, true);
        assert.equal(centered.snappedY, true);

        const free = snapWatermarkPosition(0.32, 0.71);
        assert.equal(free.snappedX, false);
        assert.equal(free.snappedY, false);
    });

    it('scales border width and bottom chin smoothly and initializes crisp corner/keyline defaults', () => {
        assert.equal(defaultFrameRecipe.photoCornerRadius, 0);
        assert.equal(defaultFrameRecipe.innerBorderWidth, 0);

        const thin = computeFrameLayout(3000, 2000, { ...defaultFrameRecipe, borderWidth: 10, bottomChinExtra: 10 }, 1500);
        const thick = computeFrameLayout(3000, 2000, { ...defaultFrameRecipe, borderWidth: 90, bottomChinExtra: 90 }, 1500);
        assert.ok(thick.photoX > thin.photoX, 'Wider borderWidth should increase side inset');
        assert.ok(thick.chinHeight > thin.chinHeight, 'Larger bottomChinExtra should increase bottom chin height');
    });
});
