import test from 'node:test';
import assert from 'node:assert/strict';
import {
    computeMasonryLayout,
    getVisibleMasonryTiles,
    getVisibleMosaicItems,
    getVisibleMosaicRange,
    quantizeScrollPosition,
    getVisibleGridRange,
    getCenteredWindow,
    getSafePhotoAspectRatio,
    formatPhotoExif,
} from './virtualGrid';
import { calculateMosaicLayout } from './mosaicLayout';

test('getSafePhotoAspectRatio clamps extreme ratios and avoids collapse when dimensions missing', () => {
    assert.equal(getSafePhotoAspectRatio({ id: 1, width: null, height: null }), 4 / 3);
    assert.equal(getSafePhotoAspectRatio({ id: 2, width: 0, height: 0 }), 4 / 3);
    assert.equal(getSafePhotoAspectRatio({ id: 3, width: 10000, height: 100 }), 2.4);
    assert.equal(getSafePhotoAspectRatio({ id: 4, width: 100, height: 10000 }), 0.45);
    assert.equal(getSafePhotoAspectRatio({ id: 5, width: 1600, height: 1200 }), 4 / 3);
});

test('computeMasonryLayout lays out 3000 photos rapidly and getVisibleMasonryTiles bounds DOM count', () => {
    const photos = Array.from({ length: 3000 }, (_, i) => ({
        id: i + 1,
        width: i % 3 === 0 ? 1200 : i % 3 === 1 ? 1600 : null,
        height: i % 3 === 0 ? 1600 : i % 3 === 1 ? 900 : null,
    }));

    const t0 = performance.now();
    const layout = computeMasonryLayout(photos, 1280, 14);
    const elapsedMs = performance.now() - t0;

    assert.equal(layout.columns, 4);
    assert.equal(layout.tiles.length, 3000);
    assert.ok(layout.totalHeight > 50000);
    assert.ok(elapsedMs < 150, `Expected masonry layout < 150ms, got ${elapsedMs}ms`);
    assert.ok(layout.tiles.every((t) => t.height >= 96 && t.width >= 120));

    const visibleAtTop = getVisibleMasonryTiles(layout, 0, 900, 500);
    assert.ok(visibleAtTop.length > 0 && visibleAtTop.length < 80, `Expected bounded tiles, got ${visibleAtTop.length}`);

    const visibleMid = getVisibleMasonryTiles(layout, 25000, 900, 500);
    assert.ok(visibleMid.length > 0 && visibleMid.length < 80);

    // Verify Y-bucketed lookup returns exact same unique tiles as linear scan
    const linearMid = getVisibleMasonryTiles(layout.tiles, 25000, 900, 500);
    const bucketIds = visibleMid.map((t) => t.photo.id).sort((a, b) => a - b);
    const linearIds = linearMid.map((t) => t.photo.id).sort((a, b) => a - b);
    assert.deepEqual(bucketIds, linearIds, 'Y-bucketed query must match linear scan exactly with zero duplicates');
});

test('Y-bucketed getVisibleMasonryTiles stays sub-millisecond on 15,000 photos with zero duplicates', () => {
    const photos = Array.from({ length: 15000 }, (_, i) => ({
        id: i + 1,
        width: i % 2 === 0 ? 1200 : 1800,
        height: i % 2 === 0 ? 1800 : 1200,
    }));
    const layout = computeMasonryLayout(photos, 1440, 14);
    assert.ok(layout.buckets.length > 100);

    const t0 = performance.now();
    const visible = getVisibleMasonryTiles(layout, 180000, 900, 750);
    const queryMs = performance.now() - t0;

    const uniqueIds = new Set(visible.map((t) => t.photo.id));
    assert.equal(uniqueIds.size, visible.length, 'Bucket lookup must never return duplicate tiles');
    assert.ok(visible.length > 0 && visible.length < 90);
    assert.ok(queryMs < 10, `Expected O(visible) query < 10ms, got ${queryMs}ms`);
});

test('getVisibleMosaicItems binary-searches Expressive rows accurately', () => {
    const photos = Array.from({ length: 1200 }, (_, i) => ({
        id: i + 1,
        width: 1600,
        height: 1066,
        takenAt: `2025-${String((i % 12) + 1).padStart(2, '0')}-15T12:00:00Z`,
    }));

    const items = calculateMosaicLayout(photos, 1200, 260, 8);
    assert.ok(items.length > 100);

    const visibleTop = getVisibleMosaicItems(items, 0, 900, 500);
    assert.ok(visibleTop.length > 0 && visibleTop.length < 20);

    const visibleDeep = getVisibleMosaicItems(items, 12000, 900, 500);
    assert.ok(visibleDeep.length > 0 && visibleDeep.length < 20);
    assert.ok(visibleDeep.every((it) => it.yOffset <= 12000 + 900 + 500));

    // Verify range stability & scroll quantization prevent per-pixel slice churn
    assert.equal(quantizeScrollPosition(-20, 140), 0);
    assert.equal(quantizeScrollPosition(0, 140), 0);
    assert.equal(quantizeScrollPosition(139, 140), 0);
    assert.equal(quantizeScrollPosition(140, 140), 140);
    assert.equal(quantizeScrollPosition(279, 140), 140);

    const r1 = getVisibleMosaicRange(items, 12000, 900, 420);
    const r2 = getVisibleMosaicRange(items, 12015, 900, 420);
    assert.equal(r1.start, r2.start);
    assert.equal(r1.end, r2.end);
    assert.deepEqual(items.slice(r1.start, r1.end), getVisibleMosaicItems(items, 12000, 900, 420));
});

test('getVisibleGridRange slices uniform grids and tables accurately', () => {
    const r = getVisibleGridRange(3000, 4, 240, 20, 5200, 900, 2);
    assert.ok(r.startIndex > 0);
    assert.ok(r.endIndex <= 3000);
    assert.ok(r.endIndex - r.startIndex < 60);
    assert.ok(r.topPadding > 0);
    assert.ok(r.bottomPadding > 0);
});

test('getCenteredWindow caps filmstrip and indicator dots cleanly', () => {
    const wStart = getCenteredWindow(3000, 2, 15);
    assert.equal(wStart.start, 0);
    assert.equal(wStart.end, 15);
    assert.equal(wStart.hasLeading, false);
    assert.equal(wStart.hasTrailing, true);

    const wMid = getCenteredWindow(3000, 1500, 15);
    assert.equal(wMid.end - wMid.start, 15);
    assert.equal(wMid.hasLeading, true);
    assert.equal(wMid.hasTrailing, true);

    const wEnd = getCenteredWindow(3000, 2998, 15);
    assert.equal(wEnd.end, 3000);
    assert.equal(wEnd.start, 2985);
    assert.equal(wEnd.hasTrailing, false);
});

test('formatPhotoExif prefers real desktop EXIF when curated record is absent', () => {
    const res = formatPhotoExif({
        filename: 'DSC00123.JPG',
        width: 6000,
        height: 4000,
        cameraMake: 'SONY',
        cameraModel: 'SONY ILCE-7M4',
        lens: 'FE 35mm F1.4 GM',
        focalLength: '35mm',
        aperture: 'f/1.4',
        shutterSpeed: '1/500s',
        iso: 200,
        source: 'CameraRoll',
    });

    assert.equal(res.camera, 'SONY ILCE-7M4');
    assert.equal(res.lens, 'FE 35mm F1.4 GM');
    assert.equal(res.exposure, '35mm · f/1.4 · 1/500s');
    assert.equal(res.isoText, 'ISO 200');
    assert.equal(res.dimensions, '6000 × 4000');
    assert.equal(res.subtitle, 'CameraRoll · SONY ILCE-7M4');
});
