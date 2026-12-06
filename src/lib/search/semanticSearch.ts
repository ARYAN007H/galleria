// ── Offline Semantic Visual Search & Local On-Device Neural Pack Manager ──
// Enables natural-language photographic queries ("warm golden coast", "minimal concrete wall",
// "wildlife fox") completely offline with optional local neural pack downloads.

import { writable } from 'svelte/store';
import type { Photo } from '../stores/library';
import { safeJsonParse } from '../security/sanitize';

function hasTauriRuntime(): boolean {
    return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function callTauriCommand<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invokeCommand } = await import('../stores/ipc');
    return invokeCommand<T>(cmd, args);
}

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

function tokenMatchesHaystack(haystack: string, token: string): boolean {
    if (token.length <= 3) {
        const escaped = token.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
        return new RegExp(`(?:^|[^a-z0-9])${escaped}(?:$|[^a-z0-9])`, 'i').test(haystack);
    }
    return haystack.includes(token);
}

/**
 * Compute an offline semantic relevance score for a photo against a natural-language query.
 * Returns 0 when unrelated; > 0 when matched (higher = better semantic alignment).
 */
export function scoreSemanticPhotoMatch(photo: Photo, query: string): number {
    const trimmed = query.trim();
    if (!trimmed) return 1;

    const { direct, expanded } = expandSemanticQuery(trimmed);
    // Stop-word-only queries (e.g. "in", "the") must not falsely match every photo in the library
    if (direct.length === 0 && expanded.length === 0) return 0;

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
        if (tokenMatchesHaystack(haystack, token)) {
            score += 10;
            directHits++;
        }
    }

    for (const syn of expanded) {
        if (tokenMatchesHaystack(haystack, syn)) {
            score += 4.5;
        }
    }

    // Bonus when all direct tokens or multiple conceptual cues agree
    if (directHits === direct.length && direct.length > 0) {
        score += 8;
    }

    return score;
}

const installedPackCache = new Set<NeuralPackId>();

export function isNeuralPackInstalled(id: NeuralPackId): boolean {
    return installedPackCache.has(id);
}

export function getActiveEngineBadge(id: NeuralPackId): { label: string; neural: boolean } {
    const installed = installedPackCache.has(id);
    switch (id) {
        case 'semantic-clip':
            return installed
                ? { label: 'Lexicon · Weights Cached', neural: false }
                : { label: 'Visual Taxonomy', neural: false };
        case 'subject-seg':
            return installed
                ? { label: 'Saliency · Weights Cached', neural: false }
                : { label: 'Edge-Refined Saliency', neural: false };
        case 'depth-bokeh':
            return installed
                ? { label: 'Optical Depth · Weights Cached', neural: false }
                : { label: 'Optical Depth Engine', neural: false };
        case 'neural-denoise':
            return installed
                ? { label: 'Guided Denoise · Weights Cached', neural: false }
                : { label: 'LightCraft Guided Denoise', neural: false };
    }
}

// ── Real On-Device ONNX Neural Model Manager (4 Small Quantized Models · Zero Cloud) ──

export type NeuralPackId = 'semantic-clip' | 'subject-seg' | 'depth-bokeh' | 'neural-denoise';

export interface NeuralModelPack {
    id: NeuralPackId;
    name: string;
    sizeMb: number;
    expectedBytes: number;
    downloadedBytes: number;
    runtime: string;
    description: string;
    downloadUrl: string;
    status: 'not-installed' | 'downloading' | 'installed' | 'error';
    progress: number; // 0..100
    error?: string | null;
    localPath?: string | null;
    fallbackLabel: string;
}

export const ONNX_MODEL_CATALOG: ReadonlyArray<Omit<NeuralModelPack, 'status' | 'progress' | 'downloadedBytes'>> = [
    {
        id: 'semantic-clip',
        name: 'MobileCLIP-S0 Vision (INT8)',
        sizeMb: 11.3,
        expectedBytes: 11_846_843,
        runtime: 'ONNX Weights · Offline Cache',
        description: 'Pre-staged INT8 ONNX weights (offline cache; Android runs live ORT, desktop uses fast local visual taxonomy).',
        downloadUrl: 'https://huggingface.co/Xenova/mobileclip_s0/resolve/main/onnx/vision_model_quantized.onnx',
        fallbackLabel: 'Active Engine: Offline Visual Concept Taxonomy',
    },
    {
        id: 'subject-seg',
        name: 'MODNet Subject Matting (INT8)',
        sizeMb: 6.3,
        expectedBytes: 6_632_188,
        runtime: 'ONNX Weights · Offline Cache',
        description: 'Pre-staged INT8 ONNX portrait matting weights (Android runs live ORT; desktop uses edge-refined saliency).',
        downloadUrl: 'https://huggingface.co/Xenova/modnet/resolve/main/onnx/model_quantized.onnx',
        fallbackLabel: 'Active Engine: Spectral Saliency Mask Engine',
    },
    {
        id: 'depth-bokeh',
        name: 'Depth Anything V2 Small (INT8)',
        sizeMb: 26.0,
        expectedBytes: 27_258_801,
        runtime: 'ONNX Weights · Offline Cache',
        description: 'Pre-staged INT8 ONNX monocular depth weights (Android runs live ORT; desktop uses local optical depth).',
        downloadUrl: 'https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/main/onnx/model_quantized.onnx',
        fallbackLabel: 'Active Engine: Local Optical Depth & Bilateral Estimator',
    },
    {
        id: 'neural-denoise',
        name: 'Swin2SR Neural Restore & Denoise (INT8)',
        sizeMb: 20.5,
        expectedBytes: 21_471_413,
        runtime: 'ONNX Weights · Offline Cache',
        description: 'Pre-staged INT8 ONNX restore weights (Android runs live ORT; desktop uses LightCraft guided denoise).',
        downloadUrl: 'https://huggingface.co/Xenova/swin2SR-classical-sr-x2-64/resolve/main/onnx/model_quantized.onnx',
        fallbackLabel: 'Active Engine: LightCraft Guided Filter Denoise',
    },
];

const PACK_STORAGE_KEY = 'galleria-neural-packs-v2';
const BROWSER_CACHE_NAME = 'galleria-onnx-models-v1';
const browserAbortControllers = new Map<NeuralPackId, AbortController>();

function makeInitialPacks(): NeuralModelPack[] {
    let installedIds: string[] = [];
    if (typeof window !== 'undefined') {
        try {
            const raw = localStorage.getItem(PACK_STORAGE_KEY);
            const parsed = raw ? safeJsonParse<string[]>(raw) : null;
            if (Array.isArray(parsed)) installedIds = parsed;
        } catch {
            // ignore
        }
    }
    return ONNX_MODEL_CATALOG.map((m) => ({
        ...m,
        status: installedIds.includes(m.id) ? 'installed' : 'not-installed',
        progress: installedIds.includes(m.id) ? 100 : 0,
        downloadedBytes: installedIds.includes(m.id) ? m.expectedBytes : 0,
        error: null,
        localPath: null,
    }));
}

export const neuralPacks = writable<NeuralModelPack[]>(makeInitialPacks());

neuralPacks.subscribe((packs) => {
    installedPackCache.clear();
    for (const p of packs) {
        if (p.status === 'installed') installedPackCache.add(p.id);
    }
});

function persistInstalledPacks(packs: NeuralModelPack[]): void {
    if (typeof window === 'undefined') return;
    try {
        const ids = packs.filter((p) => p.status === 'installed').map((p) => p.id);
        localStorage.setItem(PACK_STORAGE_KEY, JSON.stringify(ids));
    } catch {
        // ignore
    }
}

export function isTrustedModelUrl(rawUrl: string): boolean {
    try {
        const u = new URL(rawUrl);
        if (u.protocol !== 'https:') return false;
        const h = u.hostname.toLowerCase();
        return (
            h === 'huggingface.co' ||
            h.endsWith('.huggingface.co') ||
            h === 'hf.co' ||
            h.endsWith('.hf.co') ||
            h === 'github.com' ||
            h.endsWith('.githubusercontent.com')
        );
    } catch {
        return false;
    }
}

/**
 * Reconcile displayed model statuses with real files on disk (Tauri) or Browser Cache Storage.
 */
export async function syncNeuralPackStatus(): Promise<void> {
    if (hasTauriRuntime()) {
        try {
            const remoteList = await callTauriCommand<
                Array<{
                    id: NeuralPackId;
                    installed: boolean;
                    installedBytes: number;
                    localPath: string | null;
                }>
            >('get_model_catalog_status');

            const byId = new Map(remoteList.map((r) => [r.id, r]));
            neuralPacks.update((packs) => {
                const next: NeuralModelPack[] = packs.map((p) => {
                    const m = byId.get(p.id);
                    if (!m || p.status === 'downloading') return p;
                    return {
                        ...p,
                        status: m.installed ? 'installed' : 'not-installed',
                        progress: m.installed ? 100 : 0,
                        downloadedBytes: m.installedBytes,
                        localPath: m.localPath,
                        error: null,
                    };
                });
                persistInstalledPacks(next);
                return next;
            });
        } catch {
            // Keep existing status if backend unavailable
        }
        return;
    }

    if (typeof caches !== 'undefined') {
        try {
            const cache = await caches.open(BROWSER_CACHE_NAME);
            const matches = await Promise.all(
                ONNX_MODEL_CATALOG.map(async (m) => ({
                    id: m.id,
                    hit: Boolean(await cache.match(m.downloadUrl)),
                })),
            );
            const hitSet = new Set(matches.filter((m) => m.hit).map((m) => m.id));
            neuralPacks.update((packs) => {
                const next: NeuralModelPack[] = packs.map((p) =>
                    p.status === 'downloading'
                        ? p
                        : {
                              ...p,
                              status: hitSet.has(p.id) ? 'installed' : 'not-installed',
                              progress: hitSet.has(p.id) ? 100 : 0,
                              downloadedBytes: hitSet.has(p.id) ? p.expectedBytes : 0,
                              error: null,
                          },
                );
                persistInstalledPacks(next);
                return next;
            });
        } catch {
            // ignore Cache API restrictions
        }
    }
}

/**
 * Download and store a real quantized `.onnx` model locally (Tauri disk or Browser Cache Storage).
 */
export async function installNeuralPack(id: NeuralPackId): Promise<boolean> {
    const entry = ONNX_MODEL_CATALOG.find((m) => m.id === id);
    if (!entry || !isTrustedModelUrl(entry.downloadUrl)) return false;

    neuralPacks.update((packs) =>
        packs.map((p) =>
            p.id === id
                ? { ...p, status: 'downloading', progress: 1, downloadedBytes: 0, error: null }
                : p,
        ),
    );

    if (hasTauriRuntime()) {
        let unlisten: (() => void) | null = null;
        try {
            const { listen } = await import('@tauri-apps/api/event');
            unlisten = await listen<{
                id: string;
                downloadedBytes: number;
                totalBytes: number;
                percent: number;
            }>('model-download-progress', (ev) => {
                if (ev.payload.id !== id) return;
                neuralPacks.update((packs) =>
                    packs.map((p) =>
                        p.id === id
                            ? {
                                  ...p,
                                  downloadedBytes: ev.payload.downloadedBytes,
                                  progress: Math.max(1, ev.payload.percent),
                              }
                            : p,
                    ),
                );
            });

            const res = await callTauriCommand<{
                installedBytes: number;
                localPath: string | null;
            }>('download_neural_model', { modelId: id });

            neuralPacks.update((packs) => {
                const next: NeuralModelPack[] = packs.map((p) =>
                    p.id === id
                        ? {
                              ...p,
                              status: 'installed',
                              progress: 100,
                              downloadedBytes: res.installedBytes,
                              localPath: res.localPath,
                              error: null,
                          }
                        : p,
                );
                persistInstalledPacks(next);
                return next;
            });
            return true;
        } catch (err) {
            const msg =
                typeof err === 'string'
                    ? err
                    : err instanceof Error
                      ? err.message
                      : 'Model download failed';
            const cancelled = msg.toLowerCase().includes('cancel');
            neuralPacks.update((packs) =>
                packs.map((p) =>
                    p.id === id
                        ? {
                              ...p,
                              status: cancelled ? 'not-installed' : 'error',
                              progress: 0,
                              downloadedBytes: 0,
                              error: cancelled ? null : msg,
                          }
                        : p,
                ),
            );
            return false;
        } finally {
            if (unlisten) unlisten();
        }
    }

    // Browser preview path: real streaming fetch into Cache Storage with AbortController
    const controller = new AbortController();
    browserAbortControllers.set(id, controller);
    try {
        const resp = await fetch(entry.downloadUrl, { signal: controller.signal });
        if (!resp.ok) {
            throw new Error(`HTTP ${resp.status} while downloading ${entry.name}`);
        }
        const total = Number(resp.headers.get('content-length')) || entry.expectedBytes;
        const reader = resp.body?.getReader();
        const chunks: BlobPart[] = [];
        let received = 0;

        if (reader) {
            while (true) {
                const { done, value } = await reader.read();
                if (done) break;
                if (value) {
                    chunks.push(value);
                    received += value.byteLength;
                    const pct = total > 0 ? Math.min(99, Math.round((received * 100) / total)) : 50;
                    neuralPacks.update((packs) =>
                        packs.map((p) =>
                            p.id === id ? { ...p, downloadedBytes: received, progress: Math.max(1, pct) } : p,
                        ),
                    );
                }
            }
        } else {
            const buf = await resp.arrayBuffer();
            chunks.push(buf);
            received = buf.byteLength;
        }

        if (typeof caches !== 'undefined') {
            const cache = await caches.open(BROWSER_CACHE_NAME);
            const blob = new Blob(chunks, { type: 'application/octet-stream' });
            await cache.put(entry.downloadUrl, new Response(blob));
        }

        neuralPacks.update((packs) => {
            const next: NeuralModelPack[] = packs.map((p) =>
                p.id === id
                    ? { ...p, status: 'installed', progress: 100, downloadedBytes: received, error: null }
                    : p,
            );
            persistInstalledPacks(next);
            return next;
        });
        return true;
    } catch (err) {
        const isAbort = err instanceof DOMException && err.name === 'AbortError';
        const msg = err instanceof Error ? err.message : 'Network error';
        neuralPacks.update((packs) =>
            packs.map((p) =>
                p.id === id
                    ? {
                          ...p,
                          status: isAbort ? 'not-installed' : 'error',
                          progress: 0,
                          downloadedBytes: 0,
                          error: isAbort ? null : msg,
                      }
                    : p,
            ),
        );
        return false;
    } finally {
        browserAbortControllers.delete(id);
    }
}

export async function cancelNeuralPackDownload(id: NeuralPackId): Promise<void> {
    if (hasTauriRuntime()) {
        await callTauriCommand('cancel_model_download', { modelId: id }).catch(() => {});
        return;
    }
    browserAbortControllers.get(id)?.abort();
    browserAbortControllers.delete(id);
}

export async function removeNeuralPack(id: NeuralPackId): Promise<void> {
    const entry = ONNX_MODEL_CATALOG.find((m) => m.id === id);
    if (hasTauriRuntime()) {
        await callTauriCommand('delete_neural_model', { modelId: id }).catch(() => {});
    } else if (entry && typeof caches !== 'undefined') {
        try {
            const cache = await caches.open(BROWSER_CACHE_NAME);
            await cache.delete(entry.downloadUrl);
        } catch {
            // ignore
        }
    }

    neuralPacks.update((packs) => {
        const next: NeuralModelPack[] = packs.map((p) =>
            p.id === id
                ? { ...p, status: 'not-installed', progress: 0, downloadedBytes: 0, localPath: null, error: null }
                : p,
        );
        persistInstalledPacks(next);
        return next;
    });
}

