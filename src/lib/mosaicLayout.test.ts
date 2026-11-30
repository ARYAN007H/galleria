import test from 'node:test';
import assert from 'node:assert/strict';
import {
    calculateMosaicLayout,
    getMosaicTotalHeight,
    isMosaicDateBreak,
    type MosaicRow,
    type PhotoLike,
} from './mosaicLayout';

test('calculateMosaicLayout packs photos into justified rows with non-overlapping coordinates', () => {
    const sample: PhotoLike[] = [
        { id: 1, width: 1600, height: 1200, takenAt: '2025-11-18T10:00:00Z' },
        { id: 2, width: 1200, height: 1600, takenAt: '2025-11-15T10:00:00Z' },
        { id: 3, width: 1800, height: 1200, takenAt: '2025-11-12T10:00:00Z' },
        { id: 4, width: 1400, height: 1400, takenAt: '2025-10-20T10:00:00Z' },
        { id: 5, width: 1600, height: 1000, takenAt: '2025-10-08T10:00:00Z' },
    ];

    const containerW = 1200;
    const gap = 6;
    const items = calculateMosaicLayout(sample, containerW, 280, gap);

    const dateBreaks = items.filter(isMosaicDateBreak);
    const rows = items.filter((item): item is MosaicRow<PhotoLike> => !isMosaicDateBreak(item));

    assert.ok(dateBreaks.length >= 2, 'should emit DateBreaks for distinct months via takenAt');
    assert.equal(
        rows.reduce((sum, r) => sum + r.photos.length, 0),
        sample.length,
        'every input photo should appear exactly once',
    );

    for (const row of rows) {
        assert.ok(row.rowHeight > 0);
        for (let i = 1; i < row.photos.length; i++) {
            const prev = row.photos[i - 1];
            const cur = row.photos[i];
            assert.ok(cur.x >= prev.x + prev.width - 0.5, 'adjacent photos in a row must not overlap');
        }
        const last = row.photos[row.photos.length - 1];
        assert.ok(last.x + last.width <= containerW + 1, 'row must fit within container width');
    }

    assert.ok(getMosaicTotalHeight(items) > 0);
});

test('calculateMosaicLayout promotes wide panoramas (>= 2.8:1) to dedicated Hero rows', () => {
    const sample: PhotoLike[] = [
        { id: 1, width: 1600, height: 1200, modifiedAt: '2025-11-01T10:00:00Z' },
        { id: 2, width: 3200, height: 1000, modifiedAt: '2025-11-01T10:00:00Z' }, // 3.2:1 panorama
        { id: 3, width: 1200, height: 1600, modifiedAt: '2025-11-01T10:00:00Z' },
    ];

    const items = calculateMosaicLayout(sample, 1000, 260, 6);
    const rows = items.filter((item): item is MosaicRow<PhotoLike> => !isMosaicDateBreak(item));
    const heroRows = rows.filter((r) => r.isHero);

    assert.equal(heroRows.length, 1);
    assert.equal(heroRows[0].photos.length, 1);
    assert.equal(heroRows[0].photos[0].photo.id, 2);
});
