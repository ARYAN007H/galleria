// ── Pro Culling: Burst Auto-Stacking & 1:1 Sobel Focus-Peaking ──

import type { Photo } from '../stores/library';

export interface BurstStackEntry {
    /** Representative hero photo shown when stack is collapsed */
    cover: Photo;
    /** All photos in this burst stack (length === 1 for standalone photos) */
    members: Photo[];
    /** Stable key derived from cover photo ID */
    stackId: string;
}

function getPhotoEpochMs(photo: Photo): number {
    const raw = photo.takenAt || photo.modifiedAt;
    const ms = Date.parse(raw);
    return Number.isFinite(ms) ? ms : 0;
}

/**
 * Group chronologically adjacent photos taken within `windowSeconds` (and same camera when known)
 * into clean burst stacks. Preserves input order while keeping stack computation O(n).
 */
export function buildBurstStacks(
    photos: Photo[],
    windowSeconds = 8,
    expandedStackIds: Set<string> = new Set()
): BurstStackEntry[] {
    if (photos.length === 0) return [];
    const thresholdMs = Math.max(1, windowSeconds) * 1000;
    const grouped: BurstStackEntry[] = [];

    let currentGroup: Photo[] = [photos[0]];
    let prevTime = getPhotoEpochMs(photos[0]);

    const flush = () => {
        if (currentGroup.length === 0) return;
        const cover = currentGroup[0];
        const stackId = `stack-${cover.id}`;
        if (currentGroup.length > 1 && expandedStackIds.has(stackId)) {
            // When expanded, emit each member individually while still letting UI know it came from a stack
            for (const member of currentGroup) {
                grouped.push({ cover: member, members: currentGroup, stackId });
            }
        } else {
            grouped.push({ cover, members: currentGroup, stackId });
        }
    };

    for (let i = 1; i < photos.length; i++) {
        const photo = photos[i];
        const t = getPhotoEpochMs(photo);
        const sameCamera =
            !photo.cameraModel ||
            !currentGroup[0].cameraModel ||
            photo.cameraModel === currentGroup[0].cameraModel;

        if (prevTime > 0 && t > 0 && Math.abs(t - prevTime) <= thresholdMs && sameCamera) {
            currentGroup.push(photo);
        } else {
            flush();
            currentGroup = [photo];
        }
        prevTime = t;
    }
    flush();

    return grouped;
}

export interface FocusPeakResult {
    /** RGBA overlay buffer (transparent except sharp in-focus edges) */
    overlay: Uint8ClampedArray;
    /** Percentage [0..100] of pixels above sharpness threshold */
    sharpPercent: number;
    /** Peak Sobel gradient magnitude observed */
    maxGradient: number;
}

/**
 * Compute a real-time 1:1 Sobel focus-peaking sharpness overlay from an RGBA buffer.
 * Highlights razor-sharp high-frequency micro-contrast edges (eyelashes, textures, architectural lines)
 * in crisp photographic amber-cyan without obscuring the underlying image.
 */
export function computeFocusPeakingOverlay(
    rgba: Uint8ClampedArray,
    width: number,
    height: number,
    opts: { threshold?: number; color?: [number, number, number] } = {}
): FocusPeakResult {
    const threshold = opts.threshold ?? 115;
    const [cr, cg, cb] = opts.color ?? [245, 158, 11]; // Photographic focus-peak amber
    const overlay = new Uint8ClampedArray(width * height * 4);

    if (width < 3 || height < 3) {
        return { overlay, sharpPercent: 0, maxGradient: 0 };
    }

    // Fast luminance plane
    const luma = new Float32Array(width * height);
    for (let i = 0, p = 0; p < luma.length; p++, i += 4) {
        luma[p] = 0.299 * rgba[i] + 0.587 * rgba[i + 1] + 0.114 * rgba[i + 2];
    }

    let sharpCount = 0;
    let maxGrad = 0;

    for (let y = 1; y < height - 1; y++) {
        const row = y * width;
        const rowUp = (y - 1) * width;
        const rowDn = (y + 1) * width;
        for (let x = 1; x < width - 1; x++) {
            const tl = luma[rowUp + x - 1];
            const tc = luma[rowUp + x];
            const tr = luma[rowUp + x + 1];
            const ml = luma[row + x - 1];
            const mr = luma[row + x + 1];
            const bl = luma[rowDn + x - 1];
            const bc = luma[rowDn + x];
            const br = luma[rowDn + x + 1];

            const gx = -tl + tr - 2 * ml + 2 * mr - bl + br;
            const gy = -tl - 2 * tc - tr + bl + 2 * bc + br;
            const mag = Math.sqrt(gx * gx + gy * gy);

            if (mag > maxGrad) maxGrad = mag;
            if (mag >= threshold) {
                sharpCount++;
                const idx = (row + x) * 4;
                const intensity = Math.min(1, (mag - threshold) / 140);
                overlay[idx] = cr;
                overlay[idx + 1] = cg;
                overlay[idx + 2] = cb;
                overlay[idx + 3] = Math.round(130 + intensity * 125);
            }
        }
    }

    const interior = Math.max(1, (width - 2) * (height - 2));
    return {
        overlay,
        sharpPercent: Number(((sharpCount / interior) * 100).toFixed(2)),
        maxGradient: Math.round(maxGrad),
    };
}
