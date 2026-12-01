import test from 'node:test';
import assert from 'node:assert/strict';
import {
    detectMediaType,
    deriveFolderLabel,
    validateAlbumName,
    getResponsiveExpressiveRowHeight,
    shouldAutoOpenOnboarding,
} from './libraryImport';

test('detectMediaType identifies images, videos, and rejects unsupported or scriptable files', () => {
    assert.equal(detectMediaType('DSC0123.JPG', 'image/jpeg'), 'photo');
    assert.equal(detectMediaType('film_scan.avif', ''), 'photo');
    assert.equal(detectMediaType('clip.MOV', 'video/quicktime'), 'video');
    assert.equal(detectMediaType('notes.txt', 'text/plain'), null);
    assert.equal(detectMediaType('.DS_Store', ''), null);
    assert.equal(detectMediaType('vector.svg', 'image/svg+xml'), null);
    assert.equal(detectMediaType('fake.jpg', 'image/svg+xml'), null);
    assert.equal(detectMediaType('payload.html', 'text/html'), null);
});

test('deriveFolderLabel extracts root directory from webkitRelativePath', () => {
    assert.equal(
        deriveFolderLabel([{ webkitRelativePath: 'Kyoto Trip 2026/Day 1/IMG_01.jpg' }]),
        'Kyoto Trip 2026',
    );
    assert.equal(
        deriveFolderLabel([{ webkitRelativePath: '' }], 'Camera Roll'),
        'Camera Roll',
    );
});

test('validateAlbumName rejects empty, overlong, and duplicate names', () => {
    assert.deepEqual(validateAlbumName('   ', []), {
        valid: false,
        error: 'Enter a collection name.',
    });
    assert.deepEqual(validateAlbumName('Kyoto   Prints', ['Street']), {
        valid: true,
        name: 'Kyoto Prints',
    });
    assert.equal(validateAlbumName('street', ['Street']).valid, false);
    assert.equal(validateAlbumName('x'.repeat(65), []).valid, false);
});

test('getResponsiveExpressiveRowHeight scales down cleanly for phones and tablets', () => {
    assert.equal(getResponsiveExpressiveRowHeight(360), 176);
    assert.equal(getResponsiveExpressiveRowHeight(640), 220);
    assert.equal(getResponsiveExpressiveRowHeight(960), 256);
    assert.equal(getResponsiveExpressiveRowHeight(1400), 290);
});

test('shouldAutoOpenOnboarding respects autostart query flag and localStorage state', () => {
    assert.equal(shouldAutoOpenOnboarding('', null), true);
    assert.equal(shouldAutoOpenOnboarding('', '1'), false);
    assert.equal(shouldAutoOpenOnboarding('?autostart=1', null), false);
    assert.equal(shouldAutoOpenOnboarding('?onboarding=1', '1'), true);
});
