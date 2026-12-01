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
                    if (!w.cancelled) w.resolve(url);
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
            let cancelled = false;
            const promise = inFlight.then((url) => (cancelled ? '' : url));
            return {
                promise,
                cancel: () => {
                    cancelled = true;
                },
            };
        }

        let waiter!: { resolve: (url: string) => void; cancelled: boolean };
        const promise = new Promise<string>((resolve) => {
            waiter = { resolve, cancelled: false };
        });

        const existing = queuedByPath.get(photoPath);
        if (existing) {
            existing.waiters.push(waiter);
            // Bump priority to top of stack
            const idx = stack.indexOf(existing);
            if (idx >= 0 && idx !== stack.length - 1) {
                stack.splice(idx, 1);
                stack.push(existing);
            }
        } else {
            const job: PendingJob = { photoPath, waiters: [waiter] };
            queuedByPath.set(photoPath, job);
            stack.push(job);
            pump();
        }

        return {
            promise,
            cancel: () => {
                waiter.cancelled = true;
            },
        };
    }

    return {
        request,
        getStats: () => ({ activeCount, queuedCount: stack.length }),
    };
}

let defaultQueue: ReturnType<typeof createThumbQueue> | null = null;

/**
 * Request a cached, concurrency-bounded thumbnail URL for any photo path.
 * In browser mode or for blob/data URLs, returns the direct URL immediately.
 * In Tauri mode, calls `get_thumbnail_path` and converts to an asset URL, falling
 * back cleanly to the original converted file URL if thumbnail generation fails.
 */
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
            maxConcurrency: 5,
            cache: thumbnailLRU,
            fetcher: async (sourcePath: string) => {
                const { isTauri, getThumbnail, convertFileSource } = await import('./stores/ipc');
                if (!isTauri) {
                    return convertFileSource(sourcePath);
                }
                const thumbDiskPath = await getThumbnail(sourcePath);
                if (thumbDiskPath) {
                    return convertFileSource(thumbDiskPath);
                }
                // Fallback to original file if thumbnail generation failed
                return convertFileSource(sourcePath);
            },
        });
    }

    return defaultQueue.request(photoPath);
}
