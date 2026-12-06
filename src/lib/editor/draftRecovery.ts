// ── Non-Destructive Darkroom Draft Recovery ──
// Persists unsaved develop adjustments per photo ID so if the app closes unexpectedly
// or crashes mid-edit, reopening the photograph offers instant one-click recovery.

import type { AdjustmentState } from '../editing/adjustments';
import { defaultAdjustments, cloneAdjustments } from '../editing/adjustments';

export interface DarkroomDraft {
    photoId: number;
    filename: string;
    savedAt: number;
    adjustments: AdjustmentState;
}

const DRAFT_KEY_PREFIX = 'galleria-darkroom-draft-v1:';

export function hasSubstantiveDraftDiff(
    candidate: AdjustmentState,
    baseline: AdjustmentState = defaultAdjustments,
): boolean {
    const keys: Array<keyof AdjustmentState> = [
        'exposure', 'contrast', 'highlights', 'shadows', 'whites', 'blacks',
        'temperature', 'tint', 'vibrance', 'saturation', 'texture', 'clarity',
        'dehaze', 'sharpenAmount', 'nrLuminance', 'vignetteAmount', 'grainAmount', 'cropRotation',
        'lensBlurEnabled', 'lensBlurAmount',
    ];
    for (const k of keys) {
        if (candidate[k] !== baseline[k]) return true;
    }
    if (JSON.stringify(candidate.masks ?? []) !== JSON.stringify(baseline.masks ?? [])) return true;
    return false;
}

export function saveDarkroomDraft(photoId: number, filename: string, adjustments: AdjustmentState): void {
    if (typeof window === 'undefined') return;
    try {
        const draft: DarkroomDraft = {
            photoId,
            filename,
            savedAt: Date.now(),
            adjustments: cloneAdjustments(adjustments),
        };
        window.localStorage.setItem(`${DRAFT_KEY_PREFIX}${photoId}`, JSON.stringify(draft));
    } catch {
        // Ignore storage quota errors
    }
}

export function loadDarkroomDraft(photoId: number): DarkroomDraft | null {
    if (typeof window === 'undefined') return null;
    try {
        const raw = window.localStorage.getItem(`${DRAFT_KEY_PREFIX}${photoId}`);
        if (!raw) return null;
        const parsed = JSON.parse(raw) as Partial<DarkroomDraft>;
        if (!parsed || typeof parsed.savedAt !== 'number' || !parsed.adjustments) return null;
        return {
            photoId,
            filename: String(parsed.filename ?? ''),
            savedAt: parsed.savedAt,
            adjustments: { ...defaultAdjustments, ...parsed.adjustments },
        };
    } catch {
        return null;
    }
}

export function clearDarkroomDraft(photoId: number): void {
    if (typeof window === 'undefined') return;
    try {
        window.localStorage.removeItem(`${DRAFT_KEY_PREFIX}${photoId}`);
    } catch {
        // Ignore storage errors
    }
}
