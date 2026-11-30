// ── Apple Photos–Style Hero Transition & Spring Culling HUD Store ──
// Stores the clicked thumbnail's viewport DOMRect so DetailView / Darkroom can
// perform a crisp FLIP spring zoom directly from the mosaic tile, plus a brief
// translucent HUD feedback pill for keyboard culling (Pick, Reject, 1-5 Stars).

import { writable } from 'svelte/store';

export interface HeroOriginRect {
    photoId: number;
    left: number;
    top: number;
    width: number;
    height: number;
    borderRadius: number;
    capturedAt: number;
}

export const heroOriginRect = writable<HeroOriginRect | null>(null);

export function captureHeroOrigin(photoId: number, el: HTMLElement | null, borderRadius = 20): void {
    if (!el || typeof window === 'undefined') return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    heroOriginRect.set({
        photoId,
        left: rect.left,
        top: rect.top,
        width: rect.width,
        height: rect.height,
        borderRadius,
        capturedAt: Date.now(),
    });
}

export function consumeHeroOrigin(photoId: number): HeroOriginRect | null {
    let found: HeroOriginRect | null = null;
    heroOriginRect.update((cur) => {
        if (cur && cur.photoId === photoId && Date.now() - cur.capturedAt < 900) {
            found = cur;
            return null;
        }
        return null;
    });
    return found;
}

export interface CullingHudFeedback {
    id: number;
    label: string;
    sublabel?: string;
    tone: 'accent' | 'danger' | 'neutral';
}

export const cullingHud = writable<CullingHudFeedback | null>(null);

let hudTimer: ReturnType<typeof setTimeout> | null = null;
let hudSeq = 1;

export function showCullingHud(
    label: string,
    sublabel?: string,
    tone: CullingHudFeedback['tone'] = 'accent',
): void {
    const id = hudSeq++;
    cullingHud.set({ id, label, sublabel, tone });
    if (hudTimer) clearTimeout(hudTimer);
    if (typeof window !== 'undefined') {
        hudTimer = setTimeout(() => {
            cullingHud.update((cur) => (cur?.id === id ? null : cur));
        }, 1250);
    }
}
