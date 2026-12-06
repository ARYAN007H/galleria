/**
 * Pure Darkroom stage geometry & crop-state helpers.
 * Decoupled from Svelte/DOM so aspect-ratio fitting and crop detection
 * can be verified deterministically with node:test.
 */

import type { AdjustmentState } from '../editing/adjustments';

export interface FittedStageBox {
    width: number;
    height: number;
}

/**
 * Compute exact CSS pixel dimensions for the Darkroom canvas stage so the photo
 * always fits completely inside the available viewport container without ever
 * blowing up, cropping, or jumping when the underlying canvas buffer resolution
 * changes (e.g. 400px thumb → 900px draft → 1600px preview).
 */
export function computeFittedStageSize(
    containerWidth: number,
    containerHeight: number,
    imageAspect: number,
    paddingX = 0,
    paddingY = 0,
): FittedStageBox {
    const availW = Math.max(120, containerWidth - paddingX);
    const availH = Math.max(120, containerHeight - paddingY);
    const safeAspect =
        Number.isFinite(imageAspect) && imageAspect > 0.05 && imageAspect < 20
            ? imageAspect
            : 4 / 3;

    if (availW / availH > safeAspect) {
        const height = Math.floor(availH);
        const width = Math.max(1, Math.round(height * safeAspect));
        return { width, height };
    } else {
        const width = Math.floor(availW);
        const height = Math.max(1, Math.round(width / safeAspect));
        return { width, height };
    }
}

/**
 * Returns true if the adjustments include any non-identity crop, rotation,
 * or flip transform that causes cropped vs uncropped preview geometry to differ.
 */
export function hasActiveCropGeometry(adj: AdjustmentState): boolean {
    return (
        adj.cropX > 0.0005 ||
        adj.cropY > 0.0005 ||
        adj.cropWidth < 0.9995 ||
        adj.cropHeight < 0.9995 ||
        Math.abs(adj.cropRotation) > 0.001 ||
        adj.flipH ||
        adj.flipV
    );
}

/**
 * Curated demo archive titles/EXIF/locations must ONLY be used in browser demo mode,
 * never on native Tauri desktop where real SQLite photo IDs also start at 1.
 */
export function shouldUseCuratedDemoRecord(isTauriRuntime: boolean): boolean {
    return !isTauriRuntime;
}
