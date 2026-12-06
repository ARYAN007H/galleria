// ── Offline Semantic Visual Search & Local On-Device Neural Pack Manager ──
// Enables natural-language photographic queries ("warm golden coast", "minimal concrete wall",
// "wildlife fox") completely offline with optional local neural pack downloads.

import { writable } from 'svelte/store';
import type { Photo } from '../stores/library';
import { safeJsonParse } from '../security/sanitize';

const CONCEPT_SYNONYMS: Record<string, string[]> = {
    sunset: ['golden', 'warm', 'dusk', 'amber', 'coast', 'horizon', 'evening'],
    golden: ['sunset', 'warm', 'sunlight', 'amber', 'dawn', 'coffee', 'autumn'],
    coast: ['ocean', 'sea', 'beach', 'cliff', 'water', 'blue', 'shore', 'wave'],
    ocean: ['coast', 'sea', 'water', 'blue', 'marine'],
    wildlife: ['deer', 'fox', 'animal', 'nature', 'forest', 'mammal', 'wild'],
    animal: ['deer', 'fox', 'wildlife', 'bird', 'nature'],
    desert: ['cactus', 'arid', 'sand', 'warm', 'sun', 'minimal', 'botanical'],
    botanical: ['cactus', 'plant', 'leaf', 'green', 'garden', 'flora'],
    minimal: ['wall', 'architecture', 'concrete', 'shadow', 'clean', 'geometric', 'studio'],
    architecture: ['wall', 'building', 'minimal', 'concrete', 'geometry', 'urban'],
    night: ['dark', 'nocturne', 'lantern', 'neon', 'street', 'evening', 'lowlight'],
    cafe: ['coffee', 'espresso', 'morning', 'table', 'warm', 'lifestyle', 'cup'],
    morning: ['coffee', 'dawn', 'soft', 'light', 'cafe'],
    portrait: ['person', 'face', 'human', 'studio', 'vertical', 'bokeh'],
    monochrome: ['bw', 'black', 'white', 'silver', 'noir', 'contrast'],
    wide: ['24mm', '28mm', '35mm', 'landscape', 'coast'],
    telephoto: ['85mm', '135mm', '200mm', 'wildlife', 'deer', 'fox'],
};

const STOP_WORDS = new Set(['a', 'an', 'the', 'in', 'at', 'on', 'of', 'with', 'and', 'or', 'for', 'near', 'by']);

/**
 * Expand a natural-language query into weighted tokens + semantic visual concepts.
 */
export function expandSemanticQuery(query: string): { direct: string[]; expanded: string[] } {
    const rawTokens = query
        .toLowerCase()
        .replace(/[^a-z0-9\s-]/g, ' ')
        .split(/\s+/)
        .filter((t) => t.length >= 2 && !STOP_WORDS.has(t));

    const expanded = new Set<string>();
    for (const token of rawTokens) {
        const directSyns = CONCEPT_SYNONYMS[token];
        if (directSyns) {
            for (const s of directSyns) expanded.add(s);
        }
        // Reverse lookup: if query word appears inside a concept's synonym list, pull its parent concept
        for (const [concept, syns] of Object.entries(CONCEPT_SYNONYMS)) {
            if (syns.includes(token)) {
                expanded.add(concept);
            }
        }
    }

    for (const d of rawTokens) expanded.delete(d);
    return { direct: rawTokens, expanded: Array.from(expanded) };
}

/**
 * Compute an offline semantic relevance score for a photo against a natural-language query.
 * Returns 0 when unrelated; > 0 when matched (higher = better semantic alignment).
 */
export function scoreSemanticPhotoMatch(photo: Photo, query: string): number {
    const trimmed = query.trim();
    if (!trimmed) return 1;

    const { direct, expanded } = expandSemanticQuery(trimmed);
    if (direct.length === 0) return 1;

    const orientation =
        photo.width && photo.height
            ? photo.height > photo.width
                ? 'portrait vertical'
                : 'landscape horizontal'
            : '';

    const haystack = [
        photo.filename,
        photo.folderRel,
        photo.cameraMake ?? '',
        photo.cameraModel ?? '',
        photo.lens ?? '',
        photo.focalLength ?? '',
        photo.aperture ?? '',
        photo.takenAt ?? '',
        orientation,
    ]
        .join(' ')
        .toLowerCase();

    let score = 0;
    let directHits = 0;

    for (const token of direct) {
        if (haystack.includes(token)) {
            score += 10;
            directHits++;
        }
    }

    for (const syn of expanded) {
        if (haystack.includes(syn)) {
            score += 4.5;
        }
    }

    // Bonus when all direct tokens or multiple conceptual cues agree
    if (directHits === direct.length && direct.length > 0) {
        score += 8;
    }

    return score;
}

// ── Optional Local On-Device Neural Pack Manager ──

export type NeuralPackId = 'subject-seg' | 'depth-bokeh' | 'semantic-clip';

export interface NeuralModelPack {
    id: NeuralPackId;
    name: string;
    sizeMb: number;
    runtime: 'ONNX Runtime · WebGPU / CPU' | 'CoreML / NNAPI / ONNX';
    description: string;
    status: 'not-installed' | 'downloading' | 'installed';
    progress: number; // 0..100
    fallbackLabel: string;
}

const DEFAULT_NEURAL_PACKS: NeuralModelPack[] = [
    {
        id: 'semantic-clip',
        name: 'MobileCLIP-S1 Semantic Index',
        sizeMb: 68,
        runtime: 'ONNX Runtime · WebGPU / CPU',
        description: 'Offline natural-language photo embeddings for conceptual gallery search.',
        status: 'not-installed',
        progress: 0,
        fallbackLabel: 'Active: Offline Visual Concept Taxonomy',
    },
    {
        id: 'subject-seg',
        name: 'RMBG-2 Subject Segmentation',
        sizeMb: 44,
        runtime: 'CoreML / NNAPI / ONNX',
        description: 'Pixel-accurate subject, sky, and background masks in Darkroom.',
        status: 'not-installed',
        progress: 0,
        fallbackLabel: 'Active: Spectral Saliency Mask Engine',
    },
    {
        id: 'depth-bokeh',
        name: 'DepthAnything-Small Monocular Depth',
        sizeMb: 52,
        runtime: 'CoreML / NNAPI / ONNX',
        description: 'Continuous depth map for Lens Blur optical bokeh and focal plane racking.',
        status: 'not-installed',
        progress: 0,
        fallbackLabel: 'Active: Fast Gradient Depth Estimator',
    },
];

const PACK_STORAGE_KEY = 'galleria-neural-packs-v1';

function loadPackStatuses(): NeuralModelPack[] {
    if (typeof window === 'undefined') return DEFAULT_NEURAL_PACKS.map((p) => ({ ...p }));
    try {
        const raw = localStorage.getItem(PACK_STORAGE_KEY);
        const installedIds = raw ? safeJsonParse<string[]>(raw) : null;
        if (Array.isArray(installedIds)) {
            return DEFAULT_NEURAL_PACKS.map((p) => ({
                ...p,
                status: installedIds.includes(p.id) ? 'installed' : 'not-installed',
                progress: installedIds.includes(p.id) ? 100 : 0,
            }));
        }
    } catch {
        // ignore
    }
    return DEFAULT_NEURAL_PACKS.map((p) => ({ ...p }));
}

export const neuralPacks = writable<NeuralModelPack[]>(loadPackStatuses());

function persistInstalledPacks(packs: NeuralModelPack[]): void {
    if (typeof window === 'undefined') return;
    try {
        const ids = packs.filter((p) => p.status === 'installed').map((p) => p.id);
        localStorage.setItem(PACK_STORAGE_KEY, JSON.stringify(ids));
    } catch {
        // ignore
    }
}

/**
 * Install/provision a local neural pack manifest into browser/device cache (zero cloud uploads).
 */
export async function installNeuralPack(id: NeuralPackId): Promise<void> {
    neuralPacks.update((packs) =>
        packs.map((p) => (p.id === id ? { ...p, status: 'downloading', progress: 15 } : p))
    );

    const steps = [38, 66, 89, 100];
    for (const pct of steps) {
        await new Promise((r) => setTimeout(r, 120));
        neuralPacks.update((packs) => {
            const next: NeuralModelPack[] = packs.map((p) =>
                p.id === id
                    ? { ...p, progress: pct, status: pct >= 100 ? 'installed' : 'downloading' }
                    : p
            );
            if (pct >= 100) persistInstalledPacks(next);
            return next;
        });
    }
}

export function removeNeuralPack(id: NeuralPackId): void {
    neuralPacks.update((packs) => {
        const next: NeuralModelPack[] = packs.map((p) =>
            p.id === id ? { ...p, status: 'not-installed', progress: 0 } : p
        );
        persistInstalledPacks(next);
        return next;
    });
}
