import test from 'node:test';
import assert from 'node:assert/strict';
import {
    classifyFocalBucket,
    extractCameraFacets,
    matchesExifFilter,
    defaultExifFilter,
    parseFocalLengthMm,
} from './exifFilter';

const PHOTOS = [
    { id: 1, width: 1600, height: 1067, camera: 'Leica M11', focalLength: '28mm', isFavorite: true, hasEdits: true },
    { id: 2, width: 1067, height: 1600, camera: 'Fujifilm X-T5', focalLength: '50mm', isFavorite: false, hasEdits: false },
    { id: 3, width: 1800, height: 1200, camera: 'Sony A7R V', focalLength: '135mm', isFavorite: true, hasEdits: false },
];

test('parseFocalLengthMm & classifyFocalBucket categorize wide, standard, and telephoto lenses', () => {
    assert.equal(parseFocalLengthMm('35mm'), 35);
    assert.equal(classifyFocalBucket('24mm'), 'wide');
    assert.equal(classifyFocalBucket('50mm'), 'standard');
    assert.equal(classifyFocalBucket('85mm'), 'telephoto');
    assert.equal(classifyFocalBucket(undefined), null);
});

test('extractCameraFacets returns sorted unique camera bodies', () => {
    assert.deepEqual(extractCameraFacets(PHOTOS), ['Fujifilm X-T5', 'Leica M11', 'Sony A7R V']);
});

test('matchesExifFilter accurately combines camera, focal bucket, orientation, and status', () => {
    assert.equal(
        PHOTOS.filter((p) => matchesExifFilter(p, { ...defaultExifFilter, camera: 'Leica M11' })).length,
        1,
    );
    assert.equal(
        PHOTOS.filter((p) => matchesExifFilter(p, { ...defaultExifFilter, orientation: 'portrait' }))[0]?.id,
        2,
    );
    assert.equal(
        PHOTOS.filter((p) => matchesExifFilter(p, { ...defaultExifFilter, focalBucket: 'telephoto' }))[0]?.id,
        3,
    );
    assert.equal(
        PHOTOS.filter((p) => matchesExifFilter(p, { ...defaultExifFilter, status: 'edited' }))[0]?.id,
        1,
    );
    assert.equal(
        PHOTOS.filter((p) => matchesExifFilter(p, { ...defaultExifFilter, status: 'favorites' })).length,
        2,
    );
});
