/**
 * Concurrency-Limited Priority Thumbnail Loader & Safe URL Normalizer
 *
 * Prevents Tauri WebKitGTK from saturating CPU/disk/IPC by decoding full 12-50MB
 * originals directly in the gallery grid. Instead, requests cached 480px thumbnails
 * with LIFO (most-recently-scrolled-into-view first) scheduling, deduplication,
 * cancellation on unmount, and instant pass-through for browser/blob URLs.
 */

import { LRUCache } from './lruCache';
import { thumbnailLRU } from './thumbnailCache';
import { DecodedUrlTracker } from './motion/motionEngine';

const DIRECT_URL_RE = /^(blob:|data:|https?:\/\/|asset:|tauri:|\/gallery\/|\/assets\/|\.\/)/i;

/** Returns true if a path is already a web/browser/asset URL and must NOT be wrapped by convertFileSrc. */
export function isDirectBrowserUrl(path: string): boolean {
    if (!path) return true;
    return DIRECT_URL_RE.test(path.trim());
}

/**
 * Safely convert a filesystem path to an asset URL while leaving
 * `blob:`, `data:`, `http(s):`, `asset:`, `tauri:`, and web-relative URLs untouched.
 */
export function safeConvertFileSource(
    path: string,
    converter: (raw: string) => string,
): string {
    if (!path) return '';
    if (isDirectBrowserUrl(path)) return path;
    return converter(path);
}

export interface ThumbQueueOptions {
    maxConcurrency?: number;
    cache: LRUCache<string, string>;
    fetcher: (photoPath: string) => Promise<string>;
    onCancel?: (photoPath: string) => void;
}

interface PendingJob {
    photoPath: string;
    waiters: Array<{
        resolve: (url: string) => void;
        cancelled: boolean;
    }>;
}

export interface ThumbHandle {
    promise: Promise<string>;
    cancel: () => void;
}

export function createThumbQueue(opts: ThumbQueueOptions) {
    const maxConcurrency = Math.max(1, opts.maxConcurrency ?? 5);
    const cache = opts.cache;
    const fetcher = opts.fetcher;

    let activeCount = 0;
    const stack: PendingJob[] = []; // LIFO: newest scrolled items win
    const queuedByPath = new Map<string, PendingJob>();
    const inFlightByPath = new Map<string, Promise<string>>();

    function pump() {
        while (activeCount < maxConcurrency && stack.length > 0) {
            const job = stack.pop()!;
            queuedByPath.delete(job.photoPath);

            // Skip completely cancelled jobs without even hitting IPC!
            const liveWaiters = job.waiters.filter((w) => !w.cancelled);
            if (liveWaiters.length === 0) continue;

            activeCount++;
            const runPromise = Promise.resolve()
                .then(() => fetcher(job.photoPath))
                .then((url) => {
                    if (url) cache.set(job.photoPath, url);
                    return url;
                })
                .catch(() => '')
                .finally(() => {
                    activeCount--;
                    inFlightByPath.delete(job.photoPath);
                    pump();
                });

            inFlightByPath.set(job.photoPath, runPromise);
            runPromise.then((url) => {
                for (const w of job.waiters) {
                    if (!w.cancelled) {
                        w.cancelled = true;
                        w.resolve(url);
                    }
                }
            });
        }
    }

    function request(photoPath: string): ThumbHandle {
        if (!photoPath) {
            return { promise: Promise.resolve(''), cancel: () => {} };
        }

        // Direct URLs (blob:, data:, http:, /gallery/...) resolve synchronously
        if (isDirectBrowserUrl(photoPath)) {
            return { promise: Promise.resolve(photoPath), cancel: () => {} };
        }

        const cached = cache.get(photoPath);
        if (cached) {
            return { promise: Promise.resolve(cached), cancel: () => {} };
        }

        const inFlight = inFlightByPath.get(photoPath);
        if (inFlight) {
            let settled = false;
            let resolveWaiter!: (url: string) => void;
            const promise = new Promise<string>((resolve) => {
                resolveWaiter = resolve;
            });
            inFlight.then((url) => {
                if (!settled) {
                    settled = true;
                    resolveWaiter(url);
                }
            });
            return {
                promise,
                cancel: () => {
                    if (!settled) {
                        settled = true;
                        resolveWaiter('');
                    }
                },
            };
        }

        let waiter!: { resolve: (url: string) => void; cancelled: boolean };
        const promise = new Promise<string>((resolve) => {
            waiter = { resolve, cancelled: false };
        });

        let job = queuedByPath.get(photoPath);
        if (job) {
            job.waiters.push(waiter);
            // Bump priority to top of stack
            const idx = stack.indexOf(job);
            if (idx >= 0 && idx !== stack.length - 1) {
                stack.splice(idx, 1);
                stack.push(job);
            }
        } else {
            job = { photoPath, waiters: [waiter] };
            queuedByPath.set(photoPath, job);
            stack.push(job);
            pump();
        }

        const trackedJob = job;
        return {
            promise,
            cancel: () => {
                if (waiter.cancelled) return;
                waiter.cancelled = true;
                waiter.resolve('');

                // Immediately prune dead entries from the LIFO stack if all waiters cancelled
                if (
                    queuedByPath.get(photoPath) === trackedJob &&
                    trackedJob.waiters.every((w) => w.cancelled)
                ) {
                    queuedByPath.delete(photoPath);
                    const idx = stack.indexOf(trackedJob);
                    if (idx >= 0) stack.splice(idx, 1);
                    opts.onCancel?.(photoPath);
                }
            },
        };
    }

    return {
        request,
        getStats: () => ({ activeCount, queuedCount: stack.length }),
    };
}

let defaultQueue: ReturnType<typeof createThumbQueue> | null = null;
let cachedIpcMod: typeof import('./stores/ipc') | null = null;

async function loadIpcMod() {
    if (!cachedIpcMod) {
        cachedIpcMod = await import('./stores/ipc');
    }
    return cachedIpcMod;
}

/** Tracks thumbnail URLs already decoded on the GPU so GridImage skips cold fade-in. */
export const decodedThumbTracker = new DecodedUrlTracker(500);

const decodingInFlight = new Set<string>();

/**
 * Pre-decode an image URL off the main paint path via HTMLImageElement.decode().
 * Safe no-op in SSR/test environments.
 */
export function warmDecodeUrl(url: string): void {
    if (!url || typeof Image === 'undefined') return;
    if (decodedThumbTracker.has(url) || decodingInFlight.has(url)) return;
    decodingInFlight.add(url);
    const img = new Image();
    img.decoding = 'async';
    img.src = url;
    const finish = (ok: boolean) => {
        decodingInFlight.delete(url);
        if (ok) decodedThumbTracker.markDecoded(url);
    };
    if (typeof img.decode === 'function') {
        img.decode()
            .then(() => finish(true))
            .catch(() => finish(img.complete && img.naturalWidth > 0));
    } else {
        img.onload = () => finish(true);
        img.onerror = () => finish(false);
    }
}

// Micro-batch coalescer: collects thumbnail misses arriving within a 4ms sub-frame
// window (120Hz-friendly) and resolves them via a single `get_thumbnail_paths_batch` IPC call.
interface BatchWaiter {
    sourcePath: string;
    resolve: (url: string) => void;
}
let pendingBatch: BatchWaiter[] = [];
let batchTimer: ReturnType<typeof setTimeout> | null = null;

function flushThumbBatch() {
    batchTimer = null;
    if (pendingBatch.length === 0) return;
    const chunk = pendingBatch.splice(0, 28);
    if (pendingBatch.length > 0) {
        batchTimer = setTimeout(flushThumbBatch, 4);
    }

    const uniquePaths = Array.from(new Set(chunk.map((item) => item.sourcePath)));
    loadIpcMod()
        .then(async (ipc) => {
            if (!ipc.isTauri) {
                for (const item of chunk) {
                    item.resolve(ipc.convertFileSource(item.sourcePath));
                }
                return;
            }
            const map = await ipc.getThumbnailsBatch(uniquePaths);
            for (const item of chunk) {
                const diskPath = map[item.sourcePath];
                item.resolve(diskPath ? ipc.convertFileSource(diskPath) : '');
            }
        })
        .catch(() => {
            for (const item of chunk) item.resolve('');
        });
}

function enqueueBatchedFetch(sourcePath: string): Promise<string> {
    return new Promise((resolve) => {
        pendingBatch.push({ sourcePath, resolve });
        if (pendingBatch.length >= 28) {
            if (batchTimer) clearTimeout(batchTimer);
            flushThumbBatch();
        } else if (!batchTimer) {
            batchTimer = setTimeout(flushThumbBatch, 4);
        }
    });
}

function cancelBatchedFetch(sourcePath: string) {
    if (pendingBatch.length === 0) return;
    for (let i = pendingBatch.length - 1; i >= 0; i--) {
        if (pendingBatch[i].sourcePath === sourcePath) {
            const [removed] = pendingBatch.splice(i, 1);
            removed.resolve('');
        }
    }
}

/**
 * Synchronously return a cached thumbnail URL (or direct browser URL) without triggering IPC.
 * Used for instant frame-0 placeholders in DetailView, Darkroom, Atelier, Boards, and Exhibition.
 */
export function getCachedThumb(photoPath: string): string {
    if (!photoPath) return '';
    if (isDirectBrowserUrl(photoPath)) return photoPath;
    return thumbnailLRU.get(photoPath) ?? '';
}

export function requestThumbnail(photoPath: string): ThumbHandle {
    if (!photoPath) return { promise: Promise.resolve(''), cancel: () => {} };
    if (isDirectBrowserUrl(photoPath)) {
        return { promise: Promise.resolve(photoPath), cancel: () => {} };
    }
    const cached = thumbnailLRU.get(photoPath);
    if (cached) {
        return { promise: Promise.resolve(cached), cancel: () => {} };
    }

    if (!defaultQueue) {
        defaultQueue = createThumbQueue({
            maxConcurrency: 16,
            cache: thumbnailLRU,
            fetcher: (sourcePath: string) => enqueueBatchedFetch(sourcePath),
            onCancel: (sourcePath: string) => cancelBatchedFetch(sourcePath),
        });
    }

    return defaultQueue.request(photoPath);
}

let prefetchIdleHandle: number | null = null;

/**
 * Low-priority directional lookahead pre-warmer: fetches and GPU-decodes upcoming
 * thumbnails ahead of the user's scroll direction during idle frames so scrolling
 * lands on warm, already-decoded tiles with zero pop-in.
 */
export function prefetchThumbnails(photoPaths: string[]): void {
    if (photoPaths.length === 0 || typeof window === 'undefined') return;

    if (prefetchIdleHandle !== null) {
        if ('cancelIdleCallback' in window) {
            (window as Window & { cancelIdleCallback: (id: number) => void }).cancelIdleCallback(prefetchIdleHandle);
        } else {
            clearTimeout(prefetchIdleHandle);
        }
        prefetchIdleHandle = null;
    }

    const run = () => {
        prefetchIdleHandle = null;
        const limited = photoPaths.slice(0, 14);
        for (const p of limited) {
            if (!p) continue;
            if (isDirectBrowserUrl(p)) {
                warmDecodeUrl(p);
                continue;
            }
            const cached = thumbnailLRU.get(p);
            if (cached) {
                warmDecodeUrl(cached);
            } else {
                const handle = requestThumbnail(p);
                handle.promise.then((url) => {
                    if (url) warmDecodeUrl(url);
                });
            }
        }
    };

    if ('requestIdleCallback' in window) {
        prefetchIdleHandle = (
            window as Window & {
                requestIdleCallback: (cb: () => void, opts?: { timeout: number }) => number;
            }
        ).requestIdleCallback(run, { timeout: 120 });
    } else {
        prefetchIdleHandle = setTimeout(run, 36) as unknown as number;
    }
}
