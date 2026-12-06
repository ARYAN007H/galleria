// ── Smart Albums Rule Engine, Archive Gear Analytics & Offline Geo Map Clusters ──

import { writable } from 'svelte/store';
import type { Photo } from '../stores/library';
import { safeJsonParse } from '../security/sanitize';

export interface SmartAlbumRule {
    minRating?: number; // 0-5
    flag?: 'pick' | 'reject' | 'any';
    favoritesOnly?: boolean;
    editedOnly?: boolean;
    cameraContains?: string;
    minFocalMm?: number;
    maxFocalMm?: number;
    orientation?: 'all' | 'landscape' | 'portrait';
}

export interface SmartAlbum {
    id: string;
    name: string;
    description: string;
    builtIn?: boolean;
    rule: SmartAlbumRule;
}

export interface PhotoEvalMeta {
    rating?: number;
    flag?: 'pick' | 'reject' | 'none';
    hasEdits?: boolean;
    recipeName?: string;
}

export const DEFAULT_SMART_ALBUMS: SmartAlbum[] = [
    {
        id: 'smart-picks',
        name: 'Top Picks & 4★+',
        description: 'Picked keepers or 4–5 star rated frames',
        builtIn: true,
        rule: { minRating: 4, flag: 'any' },
    },
    {
        id: 'smart-favorites',
        name: 'Curated Favorites',
        description: 'All starred frames ready for framing or exhibition',
        builtIn: true,
        rule: { favoritesOnly: true },
    },
    {
        id: 'smart-edited',
        name: 'Darkroom Developed',
        description: 'Frames with active non-destructive color grades',
        builtIn: true,
        rule: { editedOnly: true },
    },
    {
        id: 'smart-wide',
        name: 'Wide Angle ≤ 35mm',
        description: 'Environmental street & landscape perspectives',
        builtIn: true,
        rule: { maxFocalMm: 35 },
    },
    {
        id: 'smart-portraits',
        name: 'Portrait Frames',
        description: 'Vertical 4:5 & 2:3 frames ideal for editorial layouts',
        builtIn: true,
        rule: { orientation: 'portrait' },
    },
];

const CUSTOM_STORAGE_KEY = 'galleria-smart-albums-v1';

function loadCustomSmartAlbums(): SmartAlbum[] {
    if (typeof window === 'undefined') return [];
    try {
        const raw = localStorage.getItem(CUSTOM_STORAGE_KEY);
        const parsed = raw ? safeJsonParse<SmartAlbum[]>(raw) : null;
        return Array.isArray(parsed) ? parsed : [];
    } catch {
        return [];
    }
}

export const customSmartAlbums = writable<SmartAlbum[]>(loadCustomSmartAlbums());

customSmartAlbums.subscribe((list) => {
    if (typeof window === 'undefined') return;
    try {
        localStorage.setItem(CUSTOM_STORAGE_KEY, JSON.stringify(list));
    } catch {
        // ignore storage failure
    }
});

export function addCustomSmartAlbum(
    name: string,
    rule: SmartAlbumRule,
    description = 'Custom rule',
    explicitId?: string,
): SmartAlbum {
    const album: SmartAlbum = {
        id: explicitId && explicitId.trim() ? explicitId.trim() : `smart-custom-${Date.now().toString(36)}`,
        name: name.trim() || 'Untitled Smart Album',
        description,
        builtIn: false,
        rule,
    };
    customSmartAlbums.update((list) => {
        const idx = list.findIndex((a) => a.id === album.id);
        if (idx >= 0) {
            const next = list.slice();
            next[idx] = album;
            return next;
        }
        return [album, ...list];
    });
    return album;
}

export function deleteCustomSmartAlbum(id: string): void {
    customSmartAlbums.update((list) => list.filter((a) => a.id !== id));
}

export function parseFocalMm(focal: string | null | undefined): number | null {
    if (!focal) return null;
    const m = focal.match(/(\d+(?:\.\d+)?)/);
    if (!m) return null;
    const val = Number.parseFloat(m[1]);
    return Number.isFinite(val) ? val : null;
}

export function matchesSmartAlbumRule(
    photo: Photo,
    rule: SmartAlbumRule,
    meta: PhotoEvalMeta = {}
): boolean {
    if (rule.favoritesOnly && !photo.isFavorite) return false;
    if (rule.editedOnly && !meta.hasEdits) return false;

    if (rule.minRating && rule.minRating > 0) {
        const rating = meta.rating ?? (photo.isFavorite ? 4 : 0);
        const isPickBonus = rule.flag === 'any' && meta.flag === 'pick';
        if (rating < rule.minRating && !isPickBonus) return false;
    }

    if (rule.flag && rule.flag !== 'any') {
        if ((meta.flag ?? 'none') !== rule.flag) return false;
    }

    if (rule.cameraContains && rule.cameraContains.trim()) {
        const needle = rule.cameraContains.trim().toLowerCase();
        const cam = `${photo.cameraMake ?? ''} ${photo.cameraModel ?? ''}`.toLowerCase();
        if (!cam.includes(needle)) return false;
    }

    if (rule.minFocalMm !== undefined || rule.maxFocalMm !== undefined) {
        const mm = parseFocalMm(photo.focalLength);
        if (mm === null) return false;
        if (rule.minFocalMm !== undefined && mm < rule.minFocalMm) return false;
        if (rule.maxFocalMm !== undefined && mm > rule.maxFocalMm) return false;
    }

    if (rule.orientation && rule.orientation !== 'all') {
        const w = photo.width ?? 1600;
        const h = photo.height ?? 1200;
        if (rule.orientation === 'landscape' && w < h) return false;
        if (rule.orientation === 'portrait' && h <= w) return false;
    }

    return true;
}

export function evaluateSmartAlbum(
    photos: Photo[],
    album: SmartAlbum,
    metaById: Record<number, PhotoEvalMeta> = {}
): Photo[] {
    return photos.filter((p) => matchesSmartAlbumRule(p, album.rule, metaById[p.id]));
}

// ── Archive Gear Analytics ──

export interface HistogramBucket {
    label: string;
    count: number;
    share: number; // 0..100
}

export interface GearAnalyticsSummary {
    totalPhotos: number;
    totalMegabytes: number;
    cameras: HistogramBucket[];
    focalBuckets: HistogramBucket[];
    apertures: HistogramBucket[];
    editedCount: number;
    geotaggedCount: number;
}

function toTopBuckets(counts: Map<string, number>, total: number, limit = 6): HistogramBucket[] {
    const denom = Math.max(1, total);
    return Array.from(counts.entries())
        .sort((a, b) => b[1] - a[1])
        .slice(0, limit)
        .map(([label, count]) => ({
            label,
            count,
            share: Number(((count / denom) * 100).toFixed(1)),
        }));
}

export function computeGearAnalytics(
    photos: Photo[],
    editedPhotoIds: Set<number> = new Set()
): GearAnalyticsSummary {
    const camMap = new Map<string, number>();
    const focalMap = new Map<string, number>();
    const apMap = new Map<string, number>();

    let totalBytes = 0;
    let geotaggedCount = 0;
    let editedCount = 0;

    for (const p of photos) {
        totalBytes += p.sizeBytes ?? 0;
        if (p.gpsLat != null && p.gpsLon != null) geotaggedCount++;
        if (editedPhotoIds.has(p.id)) editedCount++;

        const cam = (p.cameraModel || p.cameraMake || 'Studio Archive').trim();
        camMap.set(cam, (camMap.get(cam) ?? 0) + 1);

        const mm = parseFocalMm(p.focalLength);
        const focalLabel =
            mm === null
                ? 'Unspecified'
                : mm <= 24
                  ? 'Ultra-Wide (≤24mm)'
                  : mm <= 38
                    ? 'Street (28–35mm)'
                    : mm <= 65
                      ? 'Standard (40–65mm)'
                      : mm <= 105
                        ? 'Portrait (70–105mm)'
                        : 'Telephoto (105mm+)';
        focalMap.set(focalLabel, (focalMap.get(focalLabel) ?? 0) + 1);

        const ap = (p.aperture || 'f/2.8').trim();
        apMap.set(ap, (apMap.get(ap) ?? 0) + 1);
    }

    return {
        totalPhotos: photos.length,
        totalMegabytes: Number((totalBytes / (1024 * 1024)).toFixed(1)),
        cameras: toTopBuckets(camMap, photos.length, 5),
        focalBuckets: toTopBuckets(focalMap, photos.length, 5),
        apertures: toTopBuckets(apMap, photos.length, 5),
        editedCount,
        geotaggedCount,
    };
}

// ── Offline Vector World Map Clustering ──

export interface GeoCluster {
    id: string;
    label: string;
    lat: number;
    lon: number;
    /** Equirectangular SVG coordinates on 1000×500 viewBox */
    x: number;
    y: number;
    photoIds: number[];
    coverPhoto: Photo;
}

/** Fallback geographic coordinates for bundled showcase frames when EXIF GPS is absent */
const SHOWCASE_GEO_HINTS: Array<{ match: RegExp; lat: number; lon: number; label: string }> = [
    { match: /kyoto|lantern|tokyo|japan/i, lat: 35.01, lon: 135.76, label: 'Kyoto, Japan' },
    { match: /coast|ocean|sea|cliff|wave/i, lat: 36.27, lon: -121.8, label: 'Big Sur Coast' },
    { match: /desert|cactus|dune|canyon/i, lat: 33.83, lon: -116.54, label: 'Mojave Desert' },
    { match: /deer|forest|pine|mountain|alpine/i, lat: 46.54, lon: 7.98, label: 'Bernese Oberland' },
    { match: /fox|nordic|snow|fjord/i, lat: 68.23, lon: 14.56, label: 'Lofoten, Norway' },
    { match: /coffee|cafe|paris|studio|wall/i, lat: 48.85, lon: 2.35, label: 'Paris, France' },
];

export function projectLatLonToSvg(lat: number, lon: number, width = 1000, height = 500): { x: number; y: number } {
    const x = ((lon + 180) / 360) * width;
    const y = ((90 - lat) / 180) * height;
    return {
        x: Math.max(12, Math.min(width - 12, x)),
        y: Math.max(12, Math.min(height - 12, y)),
    };
}

export function clusterGeoLocations(photos: Photo[]): GeoCluster[] {
    const clusters = new Map<string, GeoCluster>();

    for (const p of photos) {
        let lat = p.gpsLat;
        let lon = p.gpsLon;
        let label = p.folderRel || 'Location';

        if (lat == null || lon == null) {
            // Only infer showcase coordinates for bundled demo archive frames — NEVER falsely pin real user photos without GPS!
            const isDemoFrame =
                p.path.startsWith('/gallery/') ||
                p.path.includes('/assets/images/gallery_') ||
                p.source === 'Curated Collection';
            if (!isDemoFrame) continue;
            const hay = `${p.filename} ${p.folderRel} ${p.path}`;
            const hint = SHOWCASE_GEO_HINTS.find((h) => h.match.test(hay));
            if (!hint) continue;
            lat = hint.lat;
            lon = hint.lon;
            label = hint.label;
        } else {
            label = `${lat.toFixed(1)}°, ${lon.toFixed(1)}°`;
        }

        // Quantize to ~4° grid cells for clean world-map clustering
        const cellKey = `${Math.round(lat / 4) * 4},${Math.round(lon / 4) * 4}`;
        const existing = clusters.get(cellKey);
        if (existing) {
            existing.photoIds.push(p.id);
        } else {
            const { x, y } = projectLatLonToSvg(lat, lon);
            clusters.set(cellKey, {
                id: cellKey,
                label,
                lat,
                lon,
                x,
                y,
                photoIds: [p.id],
                coverPhoto: p,
            });
        }
    }

    return Array.from(clusters.values()).sort((a, b) => b.photoIds.length - a.photoIds.length);
}
