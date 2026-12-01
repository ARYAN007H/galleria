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

export interface MasonryLayoutResult<T extends PhotoLike = PhotoLike> {
    tiles: MasonryTile<T>[];
    totalHeight: number;
    columns: number;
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
        return { tiles: [], totalHeight: 0, columns: 1 };
    }

    const columns = getMasonryColumnCount(containerWidth);
    const colWidth = Math.max(120, (containerWidth - gap * (columns - 1)) / columns);
    const colHeights = new Float64Array(columns);
    const tiles: MasonryTile<T>[] = new Array(photos.length);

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

        tiles[i] = {
            photo,
            x,
            y,
            width: Math.round(colWidth),
            height,
            column: bestCol,
        };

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
    };
}

/** Return only masonry tiles intersecting [scrollTop - overscan, scrollTop + viewport + overscan]. */
export function getVisibleMasonryTiles<T extends PhotoLike>(
    tiles: MasonryTile<T>[],
    scrollTop: number,
    viewportHeight: number,
    overscanPx = 700,
): MasonryTile<T>[] {
    if (tiles.length === 0) return [];
    const minY = Math.max(0, scrollTop - overscanPx);
    const maxY = scrollTop + Math.max(viewportHeight, 400) + overscanPx;
    const out: MasonryTile<T>[] = [];
    for (let i = 0; i < tiles.length; i++) {
        const t = tiles[i];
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

/**
 * O(log N) binary-search windowing for Expressive justified mosaic items.
 * Assumes items are sorted ascending by `yOffset` (guaranteed by `calculateMosaicLayout`).
 */
export function getVisibleMosaicItems<T extends PhotoLike>(
    items: MosaicItem<T>[],
    scrollTop: number,
    viewportHeight: number,
    overscanPx = 750,
): MosaicItem<T>[] {
    const n = items.length;
    if (n === 0) return [];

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
    if (start >= n) return [];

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
