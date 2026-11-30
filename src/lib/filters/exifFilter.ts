// ── EXIF Smart Library Filters (Pure Logic) ──
// Faceted filtering across camera body, focal length range, orientation,
// edited status, and favorites without coupling to Svelte components.

export type FocalBucket = 'all' | 'wide' | 'standard' | 'telephoto';
export type OrientationFilter = 'all' | 'landscape' | 'portrait';
export type StatusFilter = 'all' | 'edited' | 'favorites';

export interface ExifFilterCriteria {
    camera: string | null;
    focalBucket: FocalBucket;
    orientation: OrientationFilter;
    status: StatusFilter;
}

export const defaultExifFilter: ExifFilterCriteria = {
    camera: null,
    focalBucket: 'all',
    orientation: 'all',
    status: 'all',
};

export interface FilterablePhotoItem {
    id: number;
    width: number;
    height: number;
    isFavorite?: boolean;
    camera?: string;
    focalLength?: string;
    hasEdits?: boolean;
}

export function parseFocalLengthMm(raw?: string): number | null {
    if (!raw) return null;
    const match = raw.match(/(\d+(?:\.\d+)?)/);
    if (!match) return null;
    const val = Number(match[1]);
    return Number.isFinite(val) ? val : null;
}

export function classifyFocalBucket(raw?: string): Exclude<FocalBucket, 'all'> | null {
    const mm = parseFocalLengthMm(raw);
    if (mm === null) return null;
    if (mm < 35) return 'wide';
    if (mm <= 70) return 'standard';
    return 'telephoto';
}

export function extractCameraFacets(items: FilterablePhotoItem[]): string[] {
    const set = new Set<string>();
    for (const item of items) {
        if (item.camera && item.camera.trim()) set.add(item.camera.trim());
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
}

export function matchesExifFilter(item: FilterablePhotoItem, criteria: ExifFilterCriteria): boolean {
    if (criteria.camera && item.camera !== criteria.camera) {
        return false;
    }

    if (criteria.focalBucket !== 'all') {
        const bucket = classifyFocalBucket(item.focalLength);
        if (bucket !== criteria.focalBucket) return false;
    }

    if (criteria.orientation !== 'all') {
        const isLandscape = item.width >= item.height;
        if (criteria.orientation === 'landscape' && !isLandscape) return false;
        if (criteria.orientation === 'portrait' && isLandscape) return false;
    }

    if (criteria.status === 'edited' && !item.hasEdits) {
        return false;
    }

    if (criteria.status === 'favorites' && !item.isFavorite) {
        return false;
    }

    return true;
}

export function isExifFilterActive(criteria: ExifFilterCriteria): boolean {
    return (
        criteria.camera !== null ||
        criteria.focalBucket !== 'all' ||
        criteria.orientation !== 'all' ||
        criteria.status !== 'all'
    );
}
