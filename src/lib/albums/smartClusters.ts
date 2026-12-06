// ── Offline Smart Clusters (Trips + People / Pets / Subjects — 100% On-Device) ──
// Zero cloud APIs: clusters photographs into Trip chapters using EXIF GPS + temporal proximity,
// and into visual Subject collections using EXIF cues, orientation, focal length, and offline semantics.

import type { Photo } from '../stores/library';

export type SmartClusterKind = 'trip' | 'subject';

export interface SmartCluster {
    id: string;
    kind: SmartClusterKind;
    title: string;
    subtitle: string;
    queryHint: string;
    photoIds: number[];
    coverPhotoId: number;
    count: number;
}

const EARTH_RADIUS_KM = 6371;

export function haversineKm(lat1: number, lon1: number, lat2: number, lon2: number): number {
    const toRad = (deg: number) => (deg * Math.PI) / 180;
    const dLat = toRad(lat2 - lat1);
    const dLon = toRad(lon2 - lon1);
    const a =
        Math.sin(dLat / 2) * Math.sin(dLat / 2) +
        Math.cos(toRad(lat1)) * Math.cos(toRad(lat2)) * Math.sin(dLon / 2) * Math.sin(dLon / 2);
    return 2 * EARTH_RADIUS_KM * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
}

function getPhotoEpoch(photo: Photo): number {
    const raw = photo.takenAt || photo.modifiedAt;
    const ts = raw ? new Date(raw).getTime() : NaN;
    return Number.isFinite(ts) ? ts : 0;
}

function formatDateSpan(minTs: number, maxTs: number): string {
    if (minTs <= 0) return 'Undated';
    const d1 = new Date(minTs);
    const d2 = new Date(maxTs);
    const fmt = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
    if (d1.toDateString() === d2.toDateString()) return fmt.format(d1);
    const shortFmt = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' });
    return `${shortFmt.format(d1)} – ${fmt.format(d2)}`;
}

/**
 * Group photos into Trip clusters when consecutive photographs are within 5 days and
 * (if GPS is present) within 180 km of each other.
 */
export function buildTripClusters(photos: Photo[]): SmartCluster[] {
    const active = photos.filter((p) => !p.isDeleted);
    if (active.length < 2) return [];

    const sorted = [...active].sort((a, b) => getPhotoEpoch(a) - getPhotoEpoch(b));
    const MAX_GAP_MS = 5 * 24 * 60 * 60 * 1000;
    const MAX_GPS_KM = 180;

    const groups: Photo[][] = [];
    for (const photo of sorted) {
        const ts = getPhotoEpoch(photo);
        const lastGroup = groups[groups.length - 1];
        if (!lastGroup) {
            groups.push([photo]);
            continue;
        }
        const prev = lastGroup[lastGroup.length - 1];
        const prevTs = getPhotoEpoch(prev);
        const timeClose = ts > 0 && prevTs > 0 && Math.abs(ts - prevTs) <= MAX_GAP_MS;

        let geoClose = true;
        if (
            photo.gpsLat !== null &&
            photo.gpsLon !== null &&
            prev.gpsLat !== null &&
            prev.gpsLon !== null
        ) {
            geoClose = haversineKm(prev.gpsLat, prev.gpsLon, photo.gpsLat, photo.gpsLon) <= MAX_GPS_KM;
        }

        if (timeClose && geoClose) {
            lastGroup.push(photo);
        } else {
            groups.push([photo]);
        }
    }

    const clusters: SmartCluster[] = [];
    let idx = 1;
    for (const grp of groups) {
        if (grp.length < 2) continue;
        const times = grp.map(getPhotoEpoch).filter((t) => t > 0);
        const minTs = times.length > 0 ? Math.min(...times) : 0;
        const maxTs = times.length > 0 ? Math.max(...times) : 0;

        // Derive readable label from common folder or GPS coordinates
        const folderCounts = new Map<string, number>();
        for (const p of grp) {
            const label = (p.folderRel || p.source || '').trim();
            if (label && label.toLowerCase() !== 'dcim' && label.toLowerCase() !== 'camera') {
                folderCounts.set(label, (folderCounts.get(label) ?? 0) + 1);
            }
        }
        let dominantFolder = '';
        let bestCount = 0;
        for (const [label, c] of folderCounts.entries()) {
            if (c > bestCount) {
                bestCount = c;
                dominantFolder = label;
            }
        }
        const withGps = grp.find((p) => p.gpsLat !== null && p.gpsLon !== null);
        const title = dominantFolder
            ? `${dominantFolder} Trip`
            : withGps
              ? `Journey (${withGps.gpsLat!.toFixed(1)}°, ${withGps.gpsLon!.toFixed(1)}°)`
              : `Trip Chapter ${idx}`;

        clusters.push({
            id: `trip-${idx}`,
            kind: 'trip',
            title,
            subtitle: `${formatDateSpan(minTs, maxTs)} · ${grp.length} frames`,
            queryHint: dominantFolder || '',
            photoIds: grp.map((p) => p.id),
            coverPhotoId: grp[0].id,
            count: grp.length,
        });
        idx++;
    }

    return clusters.reverse().slice(0, 8);
}

interface SubjectRule {
    id: string;
    title: string;
    subtitle: string;
    queryHint: string;
    keywords: string[];
    match?: (photo: Photo) => boolean;
}

const SUBJECT_RULES: SubjectRule[] = [
    {
        id: 'subject-people',
        title: 'People & Portraits',
        subtitle: 'Vertical framing & portrait optics',
        queryHint: 'portrait',
        keywords: ['portrait', 'person', 'people', 'face', 'selfie', 'friend', 'family', 'human', 'potter', 'artisan', 'couple'],
        match: (p) => {
            const mm = Number.parseFloat((p.focalLength ?? '').replace(/[^0-9.]/g, ''));
            const portraitAspect = Boolean(p.width && p.height && p.height > p.width * 1.05);
            return portraitAspect && Number.isFinite(mm) && mm >= 45 && mm <= 135;
        },
    },
    {
        id: 'subject-pets',
        title: 'Pets & Wildlife',
        subtitle: 'Animals, companions & field telephoto',
        queryHint: 'wildlife',
        keywords: ['dog', 'cat', 'pet', 'puppy', 'kitten', 'fox', 'deer', 'bird', 'wildlife', 'animal'],
    },
    {
        id: 'subject-nature',
        title: 'Landscapes & Coast',
        subtitle: 'Horizons, flora & golden light',
        queryHint: 'coast',
        keywords: ['coast', 'ocean', 'sea', 'beach', 'mountain', 'dolomite', 'alpine', 'forest', 'cactus', 'sunset', 'golden', 'nature', 'park', 'lake', 'boat', 'harbor'],
    },
    {
        id: 'subject-architecture',
        title: 'Architecture & Minimal',
        subtitle: 'Geometry, concrete & urban forms',
        queryHint: 'architecture',
        keywords: ['wall', 'building', 'city', 'street', 'bridge', 'concrete', 'minimal', 'architecture', 'archway', 'stair', 'spiral', 'tower', 'coffee', 'cafe', 'alley'],
    },
    {
        id: 'subject-night',
        title: 'Night & Low-Light',
        subtitle: 'High-ISO nocturnes & evening scenes',
        queryHint: 'night',
        keywords: ['night', 'dark', 'neon', 'lantern', 'dusk', 'evening', 'astro', 'star', 'twilight'],
        match: (p) => (p.iso ?? 0) >= 1600,
    },
];

function tokenizeMetadata(text: string): Set<string> {
    return new Set(
        text
            .toLowerCase()
            .split(/[^a-z0-9]+/g)
            .filter((t) => t.length >= 2),
    );
}

/**
 * Group photos into on-device Subject collections (People, Pets & Wildlife, Landscapes, Architecture, Night).
 */
export function buildSubjectClusters(photos: Photo[]): SmartCluster[] {
    const active = photos.filter((p) => !p.isDeleted);
    const out: SmartCluster[] = [];

    for (const rule of SUBJECT_RULES) {
        const matched = active.filter((p) => {
            const tokens = tokenizeMetadata(`${p.filename} ${p.folderRel}`);
            const hasToken = rule.keywords.some(
                (kw) => tokens.has(kw) || tokens.has(`${kw}s`) || tokens.has(`${kw}es`),
            );
            if (hasToken) return true;
            return rule.match ? rule.match(p) : false;
        });

        if (matched.length > 0) {
            out.push({
                id: rule.id,
                kind: 'subject',
                title: rule.title,
                subtitle: `${matched.length} ${matched.length === 1 ? 'frame' : 'frames'} · ${rule.subtitle}`,
                queryHint: rule.queryHint,
                photoIds: matched.map((p) => p.id),
                coverPhotoId: matched[0].id,
                count: matched.length,
            });
        }
    }

    return out;
}
