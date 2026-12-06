// ── Studio Store (Galleria Expressive v0.21) ──
// Centralized reactive state for the 5 studio workspaces, culling (stars/flags/survey),
// persistent global Copy/Paste & Batch Sync, Frame Atelier, Storyboards, Exhibition mode,
// and in-app Toasts & Dialogs (eliminating all window.alert/confirm/prompt calls).

import { writable, get } from 'svelte/store';
import { isTauri } from '../tauriMock';
import type { Photo } from './library';
import type { AdjustmentState, FilterPreset } from '../editing/adjustments';
import { cloneAdjustments } from '../editing/adjustments';
import {
    defaultFrameRecipe,
    type FrameRecipe,
} from '../framing/frameEngine';
import {
    defaultStoryboardConfig,
    type StoryboardConfig,
} from '../storyboards/storyboardLayout';

export type StudioWorkspace = 'gallery' | 'darkroom' | 'atelier' | 'storyboards' | 'exhibition';
export type GalleryViewMode = 'expressive' | 'mosaic' | 'wall' | 'contact' | 'list';
export type CullFlag = 'none' | 'pick' | 'reject';
export type CullFilter = 'all' | 'picked' | 'rated' | 'rejected';
export type ExhibitionMood = 'daylight' | 'warm-spot' | 'obsidian';

function readJson<T>(key: string, fallback: T): T {
    if (typeof window === 'undefined') return fallback;
    try {
        const raw = window.localStorage.getItem(key);
        return raw ? (JSON.parse(raw) as T) : fallback;
    } catch {
        return fallback;
    }
}

function writeJson(key: string, value: unknown): void {
    if (typeof window === 'undefined') return;
    try {
        window.localStorage.setItem(key, JSON.stringify(value));
    } catch {
        // Ignore storage quota errors
    }
}

// ── Navigation & Gallery Display ──
export const activeWorkspace = writable<StudioWorkspace>('gallery');
export const galleryViewMode = writable<GalleryViewMode>(
    readJson<GalleryViewMode>('galleria_gallery_view', 'expressive'),
);
galleryViewMode.subscribe((v) => writeJson('galleria_gallery_view', v));

export const cullFilter = writable<CullFilter>('all');

// ── Pro DAM Culling: Star Ratings (0-5), Flags (Pick/Reject), Survey Compare ──
// Demo fixture culling marks apply ONLY to the browser showcase, never real desktop libraries.
const DEMO_DEFAULT_RATINGS: Record<number, number> = isTauri
    ? {}
    : { 1: 5, 2: 5, 3: 4, 4: 5, 5: 4, 6: 4, 7: 5 };

const DEMO_DEFAULT_FLAGS: Record<number, CullFlag> = isTauri
    ? {}
    : { 1: 'pick', 2: 'pick', 4: 'pick', 7: 'pick' };

export const photoRatings = writable<Record<number, number>>(
    readJson<Record<number, number>>('galleria_ratings', DEMO_DEFAULT_RATINGS),
);
photoRatings.subscribe((v) => writeJson('galleria_ratings', v));

export const photoFlags = writable<Record<number, CullFlag>>(
    readJson<Record<number, CullFlag>>('galleria_flags', DEMO_DEFAULT_FLAGS),
);
photoFlags.subscribe((v) => writeJson('galleria_flags', v));

export const photoMetaUpdatedAt = writable<Record<number, number>>(
    readJson<Record<number, number>>('galleria_meta_updated_at', {}),
);
photoMetaUpdatedAt.subscribe((v) => writeJson('galleria_meta_updated_at', v));

export const photoAdjustments = writable<Record<number, Partial<AdjustmentState>>>(
    readJson<Record<number, Partial<AdjustmentState>>>('galleria_photo_adjustments', {}),
);
photoAdjustments.subscribe((v) => writeJson('galleria_photo_adjustments', v));

function touchPhotoMetaTimestamp(photoId: number, updatedAt?: number): void {
    const ts = typeof updatedAt === 'number' && Number.isFinite(updatedAt) && updatedAt > 0
        ? Math.floor(updatedAt)
        : Date.now();
    photoMetaUpdatedAt.update((m) => ({ ...m, [photoId]: ts }));
}

export function setPhotoAdjustments(
    photoId: number,
    adjustments: Partial<AdjustmentState>,
    updatedAt?: number,
): void {
    photoAdjustments.update((m) => ({ ...m, [photoId]: { ...adjustments } }));
    touchPhotoMetaTimestamp(photoId, updatedAt);
}

export function setPhotoRating(photoId: number, stars: number, updatedAt?: number): void {
    const clamped = Math.max(0, Math.min(5, Math.round(stars)));
    photoRatings.update((m) => ({ ...m, [photoId]: clamped }));
    touchPhotoMetaTimestamp(photoId, updatedAt);
}

export function setPhotoFlag(photoId: number, flag: CullFlag, updatedAt?: number): void {
    photoFlags.update((m) => ({ ...m, [photoId]: flag }));
    touchPhotoMetaTimestamp(photoId, updatedAt);
}

export function togglePhotoFlag(photoId: number, flag: 'pick' | 'reject', updatedAt?: number): void {
    photoFlags.update((m) => ({
        ...m,
        [photoId]: m[photoId] === flag ? 'none' : flag,
    }));
    touchPhotoMetaTimestamp(photoId, updatedAt);
}

// Survey Compare (2-4 photographs side by side)
export const surveyPhotoIds = writable<number[]>([]);
export const showSurveyCompare = writable<boolean>(false);

// ── Live Edited Preview Data URLs (so Gallery / Detail / Atelier reflect live Darkroom edits) ──
// Bounded LRU(20) so long editing sessions never bloat desktop/browser RAM.
export const EDITED_PREVIEW_CACHE_MAX = 20;
const editedPreviewOrder: number[] = [];
export const editedPreviewCache = writable<Record<number, string>>({});

export function setEditedPreview(photoId: number, dataUrl: string): void {
    const existingIdx = editedPreviewOrder.indexOf(photoId);
    if (existingIdx !== -1) editedPreviewOrder.splice(existingIdx, 1);
    editedPreviewOrder.push(photoId);

    const evictedIds: number[] = [];
    while (editedPreviewOrder.length > EDITED_PREVIEW_CACHE_MAX) {
        const oldest = editedPreviewOrder.shift();
        if (oldest !== undefined) evictedIds.push(oldest);
    }

    editedPreviewCache.update((m) => {
        const next: Record<number, string> = { ...m, [photoId]: dataUrl };
        for (const id of evictedIds) {
            delete next[id];
        }
        return next;
    });
}

// ── Global Develop Clipboard & Batch Sync (fixes local-only copy/paste bug) ──
export interface DevelopClipboardEntry {
    sourcePhotoId: number;
    sourceFilename: string;
    settings: AdjustmentState;
    copiedAt: number;
}

export const developClipboard = writable<DevelopClipboardEntry | null>(null);
export const showBatchSyncModal = writable<boolean>(false);
export const batchSyncTargetIds = writable<number[]>([]);

export function copyDevelopSettings(photoId: number, filename: string, settings: AdjustmentState): void {
    developClipboard.set({
        sourcePhotoId: photoId,
        sourceFilename: filename,
        settings: cloneAdjustments(settings),
        copiedAt: Date.now(),
    });
    pushToast(`Copied develop recipe from ${filename}`, 'success');
}

// ── Custom User Presets ──
export const customPresets = writable<FilterPreset[]>(
    readJson<FilterPreset[]>('galleria_custom_presets', []),
);
customPresets.subscribe((v) => writeJson('galleria_custom_presets', v));

export function saveCustomPreset(name: string, adjustments: AdjustmentState): FilterPreset {
    const preset: FilterPreset = {
        id: `custom-${Date.now()}`,
        name: name.trim() || 'Untitled Recipe',
        category: 'custom',
        stockCode: 'USER',
        swatch: ['#C9A25B', '#6E665C', '#1D1E22'],
        adjustments: cloneAdjustments(adjustments),
    };
    customPresets.update((list) => [preset, ...list]);
    pushToast(`Saved recipe "${preset.name}"`, 'success');
    return preset;
}

export function deleteCustomPreset(id: string): void {
    customPresets.update((list) => list.filter((p) => p.id !== id));
}

// ── Print & Frame Atelier State ──
export const activeAtelierPhoto = writable<Photo | null>(null);
export const activeFrameRecipe = writable<FrameRecipe>(
    readJson<FrameRecipe>('galleria_active_frame', defaultFrameRecipe),
);
activeFrameRecipe.subscribe((v) => writeJson('galleria_active_frame', v));

export const savedFramePresets = writable<FrameRecipe[]>(
    readJson<FrameRecipe[]>('galleria_frame_presets', [
        { ...defaultFrameRecipe, id: 'preset-leica-ivory', name: 'Leica Archival Ivory' },
        {
            ...defaultFrameRecipe,
            id: 'preset-fuji-noir',
            name: 'Fuji Midnight Strip',
            template: 'fuji-recipe',
            paperColor: '#141519',
            inkColor: '#F3EFE6',
            accentColor: '#C9A25B',
            borderWidth: 32,
            bottomChinExtra: 58,
        },
        {
            ...defaultFrameRecipe,
            id: 'preset-museum-mat',
            name: 'Gallery Double Mat',
            template: 'museum-mat',
            paperColor: '#EFECE5',
            inkColor: '#1F1E1C',
            accentColor: '#8D8475',
            borderWidth: 66,
            bottomChinExtra: 44,
        },
    ]),
);
savedFramePresets.subscribe((v) => writeJson('galleria_frame_presets', v));

// ── Storyboards State ──
export const storyboardConfig = writable<StoryboardConfig>(defaultStoryboardConfig);
export const storyboardSlotIds = writable<Array<number | null>>(
    isTauri ? [] : [1, 2, 4, 3, 5, 6, 7, 8, 9, 10, 11, 12],
);

// ── Exhibition Mode State ──
export const exhibitionMood = writable<ExhibitionMood>('warm-spot');
export const exhibitionIndex = writable<number>(0);

// ── Ambient Wall Color (sampled from focused photo) ──
export const ambientWallHex = writable<string>('#26231F');

// ── In-App Toast Bus (zero window.alert) ──
export interface ToastItem {
    id: number;
    message: string;
    detail?: string;
    tone: 'info' | 'success' | 'warning' | 'error';
}

let nextToastId = 1;
export const toasts = writable<ToastItem[]>([]);

export const MAX_VISIBLE_TOASTS = 3;

export function pushToast(
    message: string,
    tone: ToastItem['tone'] = 'info',
    durationMs?: number,
    detail?: string,
): void {
    const id = nextToastId++;
    const resolvedDuration = durationMs ?? (tone === 'error' ? 5600 : tone === 'warning' ? 4200 : 2800);
    toasts.update((list) => {
        const deduped = list.filter((t) => t.message !== message);
        return [...deduped.slice(-(MAX_VISIBLE_TOASTS - 1)), { id, message, detail, tone }];
    });
    if (typeof window !== 'undefined') {
        window.setTimeout(() => {
            toasts.update((list) => list.filter((t) => t.id !== id));
        }, resolvedDuration);
    }
}

/**
 * Format any thrown error into a clear, user-readable reason and show an error toast.
 */
export function formatErrorReason(err: unknown): string {
    if (typeof err === 'string' && err.trim()) return err.trim();
    if (err instanceof Error && err.message.trim()) return err.message.trim();
    if (err && typeof err === 'object' && 'message' in err && typeof (err as { message?: unknown }).message === 'string') {
        const msg = ((err as { message: string }).message).trim();
        if (msg) return msg;
    }
    return 'An unexpected error occurred. Check permissions or disk access and try again.';
}

export function reportFailure(action: string, err: unknown): void {
    const reason = formatErrorReason(err);
    pushToast(`${action} failed`, 'error', 6000, reason);
}

export function dismissToast(id: number): void {
    toasts.update((list) => list.filter((t) => t.id !== id));
}

// ── In-App Confirm / Prompt Dialog (zero window.confirm / window.prompt) ──
export interface AppModalRequest {
    mode: 'confirm' | 'prompt';
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    placeholder?: string;
    defaultValue?: string;
    resolve: (result: string | boolean | null) => void;
}

export const activeModal = writable<AppModalRequest | null>(null);

export function openConfirmDialog(opts: {
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
}): Promise<boolean> {
    return new Promise((resolve) => {
        activeModal.set({
            mode: 'confirm',
            title: opts.title,
            message: opts.message,
            confirmLabel: opts.confirmLabel ?? 'Confirm',
            cancelLabel: opts.cancelLabel ?? 'Cancel',
            danger: opts.danger ?? false,
            resolve: (res) => resolve(res === true),
        });
    });
}

export function openPromptDialog(opts: {
    title: string;
    message: string;
    placeholder?: string;
    defaultValue?: string;
    confirmLabel?: string;
}): Promise<string | null> {
    return new Promise((resolve) => {
        activeModal.set({
            mode: 'prompt',
            title: opts.title,
            message: opts.message,
            placeholder: opts.placeholder ?? '',
            defaultValue: opts.defaultValue ?? '',
            confirmLabel: opts.confirmLabel ?? 'Save',
            cancelLabel: 'Cancel',
            resolve: (res) => resolve(typeof res === 'string' ? res : null),
        });
    });
}

export function resolveActiveModal(result: string | boolean | null): void {
    const req = get(activeModal);
    activeModal.set(null);
    req?.resolve(result);
}
