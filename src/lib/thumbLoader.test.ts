import test from 'node:test';
import assert from 'node:assert/strict';
import { LRUCache } from './lruCache';
import { isDirectBrowserUrl, safeConvertFileSource, createThumbQueue } from './thumbLoader';

test('safeConvertFileSource never double-wraps blob, data, http, asset, or web URLs', () => {
    const fakeTauriConvert = (p: string) => `http://asset.localhost/${encodeURIComponent(p)}`;

    assert.equal(isDirectBrowserUrl('blob:http://tauri.localhost/1234-5678'), true);
    assert.equal(isDirectBrowserUrl('data:image/jpeg;base64,abc'), true);
    assert.equal(isDirectBrowserUrl('https://example.com/a.jpg'), true);
    assert.equal(isDirectBrowserUrl('asset://localhost/foo.jpg'), true);
    assert.equal(isDirectBrowserUrl('/gallery/p-deer.webp'), true);
    assert.equal(isDirectBrowserUrl('/home/aryan/Pictures/CameraRoll/img.jpg'), false);
    assert.equal(isDirectBrowserUrl('C:\\Users\\aryan\\Pictures\\img.jpg'), false);

    assert.equal(
        safeConvertFileSource('blob:http://tauri.localhost/abc', fakeTauriConvert),
        'blob:http://tauri.localhost/abc',
    );
    assert.equal(
        safeConvertFileSource('/home/aryan/Pictures/photo.jpg', fakeTauriConvert),
        'http://asset.localhost/%2Fhome%2Faryan%2FPictures%2Fphoto.jpg',
    );
});

test('createThumbQueue enforces maxConcurrency, caches results, and skips cancelled jobs', async () => {
    const cache = new LRUCache<string, string>(50);
    let active = 0;
    let peakActive = 0;
    let fetchCalls = 0;

    const queue = createThumbQueue({
        maxConcurrency: 2,
        cache,
        fetcher: async (path) => {
            fetchCalls++;
            active++;
            peakActive = Math.max(peakActive, active);
            await new Promise((r) => setTimeout(r, 15));
            active--;
            return `asset://thumb/${path}`;
        },
    });

    const h1 = queue.request('/disk/1.jpg');
    const h2 = queue.request('/disk/2.jpg');
    const h3 = queue.request('/disk/3.jpg');
    const h4 = queue.request('/disk/4.jpg');

    assert.equal(queue.getStats().queuedCount, 2);

    // Cancel #3 while still queued — must immediately resolve '' and prune from stack!
    h3.cancel();
    assert.equal(queue.getStats().queuedCount, 1, 'Cancelled queued job must be pruned immediately from stack');
    const r3 = await h3.promise;
    assert.equal(r3, '', 'Cancelled handle promise must resolve immediately to empty string');

    const [r1, r2, r4] = await Promise.all([h1.promise, h2.promise, h4.promise]);
    assert.equal(r1, 'asset://thumb//disk/1.jpg');
    assert.equal(r2, 'asset://thumb//disk/2.jpg');
    assert.equal(r4, 'asset://thumb//disk/4.jpg');
    assert.equal(peakActive, 2, 'Peak concurrency must never exceed maxConcurrency');
    assert.equal(fetchCalls, 3, 'Cancelled queued job must never invoke fetcher');

    // Cached hit must not invoke fetcher again
    const r1Cached = await queue.request('/disk/1.jpg').promise;
    assert.equal(r1Cached, 'asset://thumb//disk/1.jpg');
    assert.equal(fetchCalls, 3);
});

test('createThumbQueue does not cache transient empty failures so subsequent requests retry', async () => {
    const cache = new LRUCache<string, string>(50);
    let attempts = 0;

    const queue = createThumbQueue({
        maxConcurrency: 2,
        cache,
        fetcher: async (path) => {
            attempts++;
            if (attempts === 1) return ''; // simulate transient failure
            return `asset://thumb/${path}`;
        },
    });

    const first = await queue.request('/disk/retry.jpg').promise;
    assert.equal(first, '');
    assert.equal(cache.get('/disk/retry.jpg'), undefined, 'Failed fetch must not pollute LRU cache');

    const second = await queue.request('/disk/retry.jpg').promise;
    assert.equal(second, 'asset://thumb//disk/retry.jpg');
    assert.equal(attempts, 2);
});
