/**
 * Pure Virtualization, Masonry Layout & EXIF Formatting Math
 *
 * Keeps DOM node counts bounded (~25-60 nodes) across 10,000+ photo libraries
 * for locked 120fps scrolling on both WebKitGTK (Linux/Wayland) and Chromium.
 */

import type { MosaicItem, MosaicRow, PhotoLike } from './mosaicLayout';
import { isMosaicDateBreak } from './mosaicLayout';

export interface MasonryTile<T extends PhotoLike = PhotoLike> {
    photo: T;
    x: number;
    y: number;
    width: number;
    height: number;
    column: number;
}

export const MASONRY_BUCKET_SIZE = 600;

export interface MasonryLayoutResult<T extends PhotoLike = PhotoLike> {
    tiles: MasonryTile<T>[];
    totalHeight: number;
    columns: number;
    bucketSize: number;
    buckets: MasonryTile<T>[][];
}

export interface GridRange {
    startIndex: number;
    endIndex: number; // exclusive
    topPadding: number;
    bottomPadding: number;
    totalHeight: number;
    columns: number;
}

export interface CenteredWindow {
    start: number;
    end: number; // exclusive
    hasLeading: boolean;
    hasTrailing: boolean;
}

export interface FormattedExif {
    camera: string;
    lens: string;
    exposure: string;
    isoText: string;
    dimensions: string;
    subtitle: string;
}

export interface PhotoExifLike {
    filename: string;
    width?: number | null;
    height?: number | null;
    cameraMake?: string | null;
    cameraModel?: string | null;
    lens?: string | null;
    focalLength?: string | null;
    aperture?: string | null;
    shutterSpeed?: string | null;
    iso?: number | null;
    folderRel?: string | null;
    source?: string | null;
}

export interface CuratedExifLike {
    title?: string | null;
    camera?: string | null;
    lens?: string | null;
    focalLength?: string | null;
    aperture?: string | null;
    shutterSpeed?: string | null;
    iso?: number | null;
    location?: string | null;
    filmStock?: string | null;
}

/** Determine masonry column count matching Tailwind breakpoints cleanly. */
export function getMasonryColumnCount(containerWidth: number): number {
    if (containerWidth >= 1280) return 4;
    if (containerWidth >= 900) return 3;
    if (containerWidth >= 560) return 2;
    return 1;
}

/** Safe aspect ratio for masonry tiles so unloaded/missing-EXIF images never collapse. */
export function getSafePhotoAspectRatio(photo: PhotoLike): number {
    const w = photo.width ?? 0;
    const h = photo.height ?? 0;
    if (w > 0 && h > 0) {
        return Math.max(0.45, Math.min(2.4, w / h));
    }
    return 4 / 3;
}

/**
 * Compute shortest-column masonry positions with explicit pixel coordinates.
 * Replaces CSS `columns-*` so tiles can be strictly virtualized and never collapse.
 */
export function computeMasonryLayout<T extends PhotoLike>(
    photos: T[],
    containerWidth: number,
    gap = 14,
): MasonryLayoutResult<T> {
    if (photos.length === 0 || containerWidth <= 0) {
        return { tiles: [], totalHeight: 0, columns: 1, bucketSize: MASONRY_BUCKET_SIZE, buckets: [] };
    }

    const columns = getMasonryColumnCount(containerWidth);
    const colWidth = Math.max(120, (containerWidth - gap * (columns - 1)) / columns);
    const colHeights = new Float64Array(columns);
    const tiles: MasonryTile<T>[] = new Array(photos.length);
    const bucketSize = MASONRY_BUCKET_SIZE;
    const buckets: MasonryTile<T>[][] = [];

    for (let i = 0; i < photos.length; i++) {
        // Pick shortest column
        let bestCol = 0;
        let minH = colHeights[0];
        for (let c = 1; c < columns; c++) {
            if (colHeights[c] < minH) {
                minH = colHeights[c];
                bestCol = c;
            }
        }

        const photo = photos[i];
        const ar = getSafePhotoAspectRatio(photo);
        const height = Math.max(96, Math.round(colWidth / ar));
        const x = Math.round(bestCol * (colWidth + gap));
        const y = Math.round(colHeights[bestCol]);

        const tile: MasonryTile<T> = {
            photo,
            x,
            y,
            width: Math.round(colWidth),
            height,
            column: bestCol,
        };
        tiles[i] = tile;

        // Index tile into every Y-bucket it spans for O(visible) scroll queries
        const bStart = Math.floor(y / bucketSize);
        const bEnd = Math.floor((y + height) / bucketSize);
        for (let b = bStart; b <= bEnd; b++) {
            let bucket = buckets[b];
            if (!bucket) {
                bucket = [];
                buckets[b] = bucket;
            }
            bucket.push(tile);
        }

        colHeights[bestCol] = y + height + gap;
    }

    let totalHeight = 0;
    for (let c = 0; c < columns; c++) {
        if (colHeights[c] > totalHeight) totalHeight = colHeights[c];
    }

    return {
        tiles,
        totalHeight: Math.max(0, totalHeight - gap),
        columns,
        bucketSize,
        buckets,
    };
}

/**
 * Return only masonry tiles intersecting [scrollTop - overscan, scrollTop + viewport + overscan].
 * Uses O(visible) Y-bucket lookup when passed a `MasonryLayoutResult` (scales cleanly to 15,000+ photos),
 * with backward-compatible fallback for raw `MasonryTile[]` arrays.
 */
export function getVisibleMasonryTiles<T extends PhotoLike>(
    layoutOrTiles: MasonryLayoutResult<T> | MasonryTile<T>[],
    scrollTop: number,
    viewportHeight: number,
    overscanPx = 700,
): MasonryTile<T>[] {
    const minY = Math.max(0, scrollTop - overscanPx);
    const maxY = scrollTop + Math.max(viewportHeight, 400) + overscanPx;

    if (!Array.isArray(layoutOrTiles)) {
        const { buckets, bucketSize } = layoutOrTiles;
        if (buckets.length === 0) return [];
        const startBucket = Math.max(0, Math.floor(minY / bucketSize));
        const endBucket = Math.min(buckets.length - 1, Math.floor(maxY / bucketSize));
        const out: MasonryTile<T>[] = [];
        for (let b = startBucket; b <= endBucket; b++) {
            const bucket = buckets[b];
            if (!bucket) continue;
            for (let i = 0; i < bucket.length; i++) {
                const t = bucket[i];
                // Emit multi-bucket tiles exactly once (on their first intersecting bucket)
                const tileStartBucket = Math.floor(t.y / bucketSize);
                if (b !== startBucket && tileStartBucket !== b) continue;
                if (t.y + t.height >= minY && t.y <= maxY) {
                    out.push(t);
                }
            }
        }
        return out;
    }

    if (layoutOrTiles.length === 0) return [];
    const out: MasonryTile<T>[] = [];
    for (let i = 0; i < layoutOrTiles.length; i++) {
        const t = layoutOrTiles[i];
        if (t.y + t.height >= minY && t.y <= maxY) {
            out.push(t);
        }
    }
    return out;
}

function getMosaicItemBottom<T extends PhotoLike>(item: MosaicItem<T>): number {
    if (isMosaicDateBreak(item)) {
        return item.yOffset + item.height;
    }
    return item.yOffset + (item as MosaicRow<T>).rowHeight;
}

export interface IndexRange {
    start: number;
    end: number; // exclusive
}

/**
 * Quantize scrollTop into fixed vertical buckets so virtualized slice queries
 * stay referentially stable across sub-bucket scroll pixels (critical for 60-120fps
 * on Windows WebView2 where per-pixel Svelte {#each} diffs stall the compositor).
 */
export function quantizeScrollPosition(scrollTop: number, bucketPx = 140): number {
    if (scrollTop <= 0) return 0;
    const step = Math.max(1, Math.floor(bucketPx));
    return Math.floor(scrollTop / step) * step;
}

/**
 * O(log N) binary-search index range for Expressive justified mosaic items.
 * Returning `{ start, end }` lets callers skip `items.slice()` entirely whenever
 * the visible row range hasn't changed between scroll frames.
 */
export function getVisibleMosaicRange<T extends PhotoLike>(
    items: MosaicItem<T>[],
    scrollTop: number,
    viewportHeight: number,
    overscanPx = 420,
): IndexRange {
    const n = items.length;
    if (n === 0) return { start: 0, end: 0 };

    const minY = Math.max(0, scrollTop - overscanPx);
    const maxY = scrollTop + Math.max(viewportHeight, 400) + overscanPx;

    // Find first item whose bottom >= minY
    let lo = 0;
    let hi = n - 1;
    let start = n;
    while (lo <= hi) {
        const mid = (lo + hi) >>> 1;
        if (getMosaicItemBottom(items[mid]) >= minY) {
            start = mid;
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    if (start >= n) return { start: 0, end: 0 };

    // Find last item whose yOffset <= maxY
    lo = start;
    hi = n - 1;
    let end = start;
    while (lo <= hi) {
        const mid = (lo + hi) >>> 1;
        if (items[mid].yOffset <= maxY) {
            end = mid + 1;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }

    return { start, end };
}

/**
 * O(log N) binary-search windowing for Expressive justified mosaic items.
 * Assumes items are sorted ascending by `yOffset` (guaranteed by `calculateMosaicLayout`).
 */
export function getVisibleMosaicItems<T extends PhotoLike>(
    items: MosaicItem<T>[],
    scrollTop: number,
    viewportHeight: number,
    overscanPx = 420,
): MosaicItem<T>[] {
    const { start, end } = getVisibleMosaicRange(items, scrollTop, viewportHeight, overscanPx);
    if (end <= start) return [];
    return items.slice(start, end);
}

/**
 * O(1) virtual row range for uniform grids (`wall`, `contact`) and tables (`list`).
 */
export function getVisibleGridRange(
    totalItems: number,
    columns: number,
    rowHeight: number,
    rowGap: number,
    scrollTop: number,
    viewportHeight: number,
    overscanRows = 3,
): GridRange {
    const cols = Math.max(1, Math.floor(columns));
    if (totalItems <= 0) {
        return { startIndex: 0, endIndex: 0, topPadding: 0, bottomPadding: 0, totalHeight: 0, columns: cols };
    }

    const totalRows = Math.ceil(totalItems / cols);
    const stride = Math.max(1, rowHeight + rowGap);
    const totalHeight = Math.max(0, totalRows * stride - rowGap);

    const firstRow = Math.max(0, Math.floor(scrollTop / stride) - overscanRows);
    const lastRow = Math.min(
        totalRows - 1,
        Math.ceil((scrollTop + Math.max(viewportHeight, 400)) / stride) + overscanRows,
    );

    const startIndex = firstRow * cols;
    const endIndex = Math.min(totalItems, (lastRow + 1) * cols);
    const topPadding = firstRow * stride;
    const renderedRows = Math.max(0, lastRow - firstRow + 1);
    const bottomPadding = Math.max(0, totalHeight - topPadding - Math.max(0, renderedRows * stride - rowGap));

    return {
        startIndex,
        endIndex,
        topPadding,
        bottomPadding,
        totalHeight,
        columns: cols,
    };
}

/**
 * Compute a centered sliding window around `activeIndex` for filmstrips & dot indicators.
 */
export function getCenteredWindow(
    totalLength: number,
    activeIndex: number,
    maxVisible: number,
): CenteredWindow {
    if (totalLength <= 0 || maxVisible <= 0) {
        return { start: 0, end: 0, hasLeading: false, hasTrailing: false };
    }
    if (totalLength <= maxVisible) {
        return { start: 0, end: totalLength, hasLeading: false, hasTrailing: false };
    }

    const clampedActive = Math.max(0, Math.min(totalLength - 1, activeIndex));
    const half = Math.floor(maxVisible / 2);
    let start = clampedActive - half;
    let end = start + maxVisible;

    if (start < 0) {
        start = 0;
        end = maxVisible;
    } else if (end > totalLength) {
        end = totalLength;
        start = Math.max(0, totalLength - maxVisible);
    }

    return {
        start,
        end,
        hasLeading: start > 0,
        hasTrailing: end < totalLength,
    };
}

/**
 * Unified EXIF formatter: combines curated demo metadata with real desktop SQLite EXIF fields
 * so desktop photos show real camera/lens/exposure data instead of placeholders.
 */
export function formatPhotoExif(photo: PhotoExifLike, rec?: CuratedExifLike): FormattedExif {
    const rawCamera = rec?.camera || [photo.cameraMake, photo.cameraModel]
        .filter((s): s is string => Boolean(s && s.trim()))
        .reduce((acc, part) => {
            if (!acc) return part.trim();
            if (part.trim().toLowerCase().startsWith(acc.toLowerCase())) return part.trim();
            return `${acc} ${part.trim()}`;
        }, '');
    const camera = rawCamera || '—';
    const lens = rec?.lens || photo.lens?.trim() || '—';

    const expParts: string[] = [];
    const focal = rec?.focalLength || photo.focalLength?.trim();
    const aperture = rec?.aperture || photo.aperture?.trim();
    const shutter = rec?.shutterSpeed || photo.shutterSpeed?.trim();
    if (focal) expParts.push(focal);
    if (aperture) expParts.push(aperture);
    if (shutter) expParts.push(shutter);
    const exposure = expParts.length > 0 ? expParts.join(' · ') : '—';

    const isoVal = rec?.iso ?? photo.iso ?? null;
    const isoText = isoVal
        ? rec?.filmStock
            ? `ISO ${isoVal} · ${rec.filmStock}`
            : `ISO ${isoVal}`
        : rec?.filmStock || '—';

    const dimensions =
        photo.width && photo.height && photo.width > 0 && photo.height > 0
            ? `${photo.width} × ${photo.height}`
            : '—';

    const subParts: string[] = [];
    if (rec?.location) subParts.push(rec.location);
    else if (photo.source) subParts.push(photo.source);
    else if (photo.folderRel) subParts.push(photo.folderRel);

    if (camera !== '—') subParts.push(camera);
    else if (dimensions !== '—') subParts.push(dimensions);

    return {
        camera,
        lens,
        exposure,
        isoText,
        dimensions,
        subtitle: subParts.join(' · ') || photo.filename,
    };
}
