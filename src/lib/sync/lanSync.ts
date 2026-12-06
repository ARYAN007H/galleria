// ── Zero-Cloud LAN Sync Engine (Desktop ↔ Android over Wi-Fi) ──
// Pairs peers via scannable ephemeral QR tokens and merges non-destructive develop recipes,
// culling ratings/flags, and custom smart albums conflict-free by timestamp.

import type { AdjustmentState } from '../editing/adjustments';
import type { SmartAlbum } from '../albums/smartAlbums';

export interface LanPairingSession {
    peerId: string;
    deviceName: string;
    host?: string;
    port: number;
    pin: string;
    token: string;
    qrUri: string;
    createdAt: number;
}

export type SyncedAdjustmentPayload = Partial<AdjustmentState> & {
    /** Cross-platform wire alias emitted by Galleria Android (`LanSyncAdjustmentsDto.monochrome`). */
    monochrome?: boolean;
};

export interface SyncedPhotoRecord {
    filename: string;
    relativeKey?: string;
    rating: number;
    flag: 'pick' | 'reject' | 'none';
    updatedAt: number;
    adjustments?: SyncedAdjustmentPayload;
}

function clampFinite(value: unknown, min: number, max: number): number | undefined {
    if (typeof value !== 'number' || !Number.isFinite(value)) return undefined;
    return Math.min(max, Math.max(min, value));
}

/**
 * Normalizes Desktop or Android wire adjustments into a clean Desktop `Partial<AdjustmentState>`,
 * mapping Android's `monochrome` boolean onto `treatment: 'bw' | 'color'` and clamping scalars.
 */
export function normalizeLanAdjustments(raw: unknown): Partial<AdjustmentState> | undefined {
    if (!raw || typeof raw !== 'object') return undefined;
    const src = raw as Record<string, unknown>;
    const out: Partial<AdjustmentState> = {};

    const exposure = clampFinite(src.exposure, -5, 5);
    if (exposure !== undefined) out.exposure = exposure;
    const contrast = clampFinite(src.contrast, -100, 100);
    if (contrast !== undefined) out.contrast = contrast;
    const highlights = clampFinite(src.highlights, -100, 100);
    if (highlights !== undefined) out.highlights = highlights;
    const shadows = clampFinite(src.shadows, -100, 100);
    if (shadows !== undefined) out.shadows = shadows;
    const whites = clampFinite(src.whites, -100, 100);
    if (whites !== undefined) out.whites = whites;
    const blacks = clampFinite(src.blacks, -100, 100);
    if (blacks !== undefined) out.blacks = blacks;
    const temperature = clampFinite(src.temperature, 2000, 50000);
    if (temperature !== undefined) out.temperature = temperature;
    const tint = clampFinite(src.tint, -150, 150);
    if (tint !== undefined) out.tint = tint;
    const vibrance = clampFinite(src.vibrance, -100, 100);
    if (vibrance !== undefined) out.vibrance = vibrance;
    const saturation = clampFinite(src.saturation, -100, 100);
    if (saturation !== undefined) out.saturation = saturation;
    const clarity = clampFinite(src.clarity, -100, 100);
    if (clarity !== undefined) out.clarity = clarity;
    const texture = clampFinite(src.texture, -100, 100);
    if (texture !== undefined) out.texture = texture;
    const dehaze = clampFinite(src.dehaze, -100, 100);
    if (dehaze !== undefined) out.dehaze = dehaze;
    const grainAmount = clampFinite(src.grainAmount, 0, 100);
    if (grainAmount !== undefined) out.grainAmount = grainAmount;
    const vignetteAmount = clampFinite(src.vignetteAmount, -100, 100);
    if (vignetteAmount !== undefined) out.vignetteAmount = vignetteAmount;

    if (src.treatment === 'bw' || src.treatment === 'color') {
        out.treatment = src.treatment;
    } else if (typeof src.monochrome === 'boolean') {
        out.treatment = src.monochrome ? 'bw' : 'color';
    }

    if (typeof src.lutId === 'string' || src.lutId === null) {
        out.lutId = src.lutId;
    }
    const lutStrength = clampFinite(src.lutStrength, 0, 100);
    if (lutStrength !== undefined) out.lutStrength = lutStrength;

    return Object.keys(out).length > 0 ? out : undefined;
}

/**
 * Serializes Desktop `AdjustmentState` fields for LAN exchange, attaching `monochrome`
 * so Android `LanSyncAdjustmentsDto` preserves B&W treatment alongside scalar sliders.
 */
export function serializeLanAdjustments(
    raw: Partial<AdjustmentState> | undefined,
): SyncedAdjustmentPayload | undefined {
    const normalized = normalizeLanAdjustments(raw);
    if (!normalized) return undefined;
    const payload: SyncedAdjustmentPayload = { ...normalized };
    if (normalized.treatment !== undefined) {
        payload.monochrome = normalized.treatment === 'bw';
    }
    return payload;
}

export interface SyncPhotoLookup<T extends SyncPhotoCandidate> {
    byRelKey: Map<string, T>;
    uniqueByFilename: Map<string, T>;
}

/**
 * Builds a collision-safe lookup index over local photos: exact `folderRel/filename` first,
 * with bare-filename fallback enabled only when a filename appears once across the entire library.
 */
export function buildSyncPhotoLookup<T extends SyncPhotoCandidate>(photos: readonly T[]): SyncPhotoLookup<T> {
    const byRelKey = new Map<string, T>();
    const byFilenameCounts = new Map<string, number>();
    const byFilenameFirst = new Map<string, T>();
    for (const p of photos) {
        byRelKey.set(buildPhotoSyncKey(p.filename, p.folderRel), p);
        const fn = p.filename.trim();
        if (!fn) continue;
        byFilenameCounts.set(fn, (byFilenameCounts.get(fn) ?? 0) + 1);
        byFilenameFirst.set(fn, p);
    }
    const uniqueByFilename = new Map<string, T>();
    for (const [fn, count] of byFilenameCounts.entries()) {
        if (count === 1) {
            const target = byFilenameFirst.get(fn);
            if (target) uniqueByFilename.set(fn, target);
        }
    }
    return { byRelKey, uniqueByFilename };
}

/**
 * Resolves a synced record to a local photo without risking cross-folder collisions.
 */
export function resolveSyncTargetPhoto<T extends SyncPhotoCandidate>(
    lookup: SyncPhotoLookup<T>,
    recordKey: string,
    record: Pick<SyncedPhotoRecord, 'filename' | 'relativeKey'>,
): T | undefined {
    const relKey = (record.relativeKey || recordKey || '').trim();
    if (relKey && lookup.byRelKey.has(relKey)) {
        return lookup.byRelKey.get(relKey);
    }
    const bare = (record.filename || relKey.split('/').pop() || '').trim();
    return bare ? lookup.uniqueByFilename.get(bare) : undefined;
}

/**
 * Builds a collision-safe sync key using folderRel + filename (e.g. "2025/Tokyo/IMG_001.jpg")
 * while keeping bare filename fallback compatibility for peers without subfolder metadata.
 */
export function buildPhotoSyncKey(filename: string, folderRel?: string): string {
    const cleanFile = filename.trim();
    const cleanFolder = (folderRel ?? '')
        .replace(/\\/g, '/')
        .replace(/^\/+|\/+$/g, '')
        .trim();
    return cleanFolder ? `${cleanFolder}/${cleanFile}` : cleanFile;
}

export interface SyncPhotoCandidate {
    id: number;
    filename: string;
    folderRel?: string;
}

/**
 * Builds LAN sync photo records using real persisted mutation timestamps and emitting
 * tombstones (rating: 0, flag: 'none') whenever a photo has a tracked mutation timestamp.
 */
export function buildLanSyncRecords(
    photos: SyncPhotoCandidate[],
    ratings: Record<number, number>,
    flags: Record<number, 'pick' | 'reject' | 'none'>,
    updatedAtMap: Record<number, number>,
    adjustmentsMap?: Record<number, Partial<AdjustmentState>>,
): Record<string, SyncedPhotoRecord> {
    const records: Record<string, SyncedPhotoRecord> = {};
    for (const p of photos) {
        const rating = ratings[p.id] ?? 0;
        const flag = flags[p.id] ?? 'none';
        const trackedTs = updatedAtMap[p.id] ?? 0;
        const adj = serializeLanAdjustments(adjustmentsMap?.[p.id]);
        // Emit record if actively rated/flagged, edited, OR if we have a tracked mutation timestamp (tombstone)
        if (rating > 0 || flag !== 'none' || trackedTs > 0 || (adj && Object.keys(adj).length > 0)) {
            const key = buildPhotoSyncKey(p.filename, p.folderRel);
            records[key] = {
                filename: p.filename,
                relativeKey: key,
                rating,
                flag,
                updatedAt: trackedTs > 0 ? trackedTs : 1,
                ...(adj ? { adjustments: adj } : {}),
            };
        }
    }
    return records;
}

export interface SyncedRecipeRecord {
    name: string;
    updatedAt: number;
    adjustments: SyncedAdjustmentPayload;
}

export interface LanSyncBundle {
    schema: 'galleria-lan-sync-v1';
    peerId: string;
    deviceName: string;
    exportedAt: number;
    records: Record<string, SyncedPhotoRecord>;
    smartAlbums: SmartAlbum[];
    customRecipes?: SyncedRecipeRecord[];
}

export interface LanSyncMergeResult {
    merged: LanSyncBundle;
    addedRecords: number;
    updatedRecords: number;
    mergedSmartAlbums: number;
    mergedRecipes: number;
}

/**
 * Strictly validates an RFC 1918 private LAN IPv4 address (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16).
 */
export function isPrivateLanIpv4(raw: string): boolean {
    const trimmed = raw.trim();
    const parts = trimmed.split('.');
    if (parts.length !== 4) return false;
    const nums = parts.map((p) => (/^\d{1,3}$/.test(p) ? Number.parseInt(p, 10) : NaN));
    if (nums.some((n) => !Number.isFinite(n) || n < 0 || n > 255)) return false;
    const [a, b] = nums;
    return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168);
}

function randomHex(len: number): string {
    const bytes = new Uint8Array(Math.ceil(len / 2));
    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.getRandomValues === 'function') {
        globalThis.crypto.getRandomValues(bytes);
    } else {
        for (let i = 0; i < bytes.length; i++) {
            bytes[i] = Math.floor(Math.random() * 256);
        }
    }
    return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('').slice(0, len);
}

function randomSixDigitPin(): string {
    if (typeof globalThis.crypto !== 'undefined' && typeof globalThis.crypto.getRandomValues === 'function') {
        const buf = new Uint32Array(1);
        globalThis.crypto.getRandomValues(buf);
        return String(100000 + (buf[0] % 900000));
    }
    return String(100000 + Math.floor(Math.random() * 900000));
}

export function buildLanPairingUri(session: Omit<LanPairingSession, 'qrUri' | 'createdAt'>): string {
    const params = new URLSearchParams();
    if (session.host && isPrivateLanIpv4(session.host)) {
        params.set('host', session.host.trim());
    }
    params.set('peer', session.peerId);
    params.set('name', session.deviceName.slice(0, 24));
    params.set('port', String(session.port));
    params.set('tok', session.token);
    params.set('pin', session.pin);
    return `galleria-sync://v1?${params.toString()}`;
}

export function createLanPairingSession(
    deviceName = 'Galleria Desktop',
    port = 47831,
    host?: string,
): LanPairingSession {
    const peerId = `glr-${randomHex(8)}`;
    const token = randomHex(24);
    const pin = randomSixDigitPin();
    const validHost = host && isPrivateLanIpv4(host) ? host.trim() : undefined;
    const base = { peerId, deviceName, host: validHost, port, pin, token };
    return {
        ...base,
        qrUri: buildLanPairingUri(base),
        createdAt: Date.now(),
    };
}

export function parseLanPairingUri(uri: string): Partial<LanPairingSession> | null {
    const trimmed = uri.trim();
    if (!trimmed.startsWith('galleria-sync://v1?')) return null;
    const params = new URLSearchParams(trimmed.slice('galleria-sync://v1?'.length));
    const peerId = params.get('peer');
    const token = params.get('tok');
    if (!peerId || !token) return null;
    const rawHost = params.get('host')?.trim() ?? '';
    const host = rawHost && isPrivateLanIpv4(rawHost) ? rawHost : undefined;
    const rawPort = Number.parseInt(params.get('port') ?? '47831', 10);
    const port = Number.isFinite(rawPort) && rawPort >= 1024 && rawPort <= 65535 ? rawPort : 47831;
    return {
        peerId,
        deviceName: (params.get('name') ?? 'Galleria Peer').slice(0, 40),
        host,
        port,
        pin: params.get('pin') ?? '',
        token,
        qrUri: trimmed,
    };
}

function buildUnambiguousFilenameIndex(records: Record<string, SyncedPhotoRecord>): Map<string, string> {
    const counts = new Map<string, number>();
    const keys = new Map<string, string>();
    for (const [k, rec] of Object.entries(records)) {
        const fn = (rec.filename || k.split('/').pop() || '').trim();
        if (!fn) continue;
        counts.set(fn, (counts.get(fn) ?? 0) + 1);
        keys.set(fn, k);
    }
    const unique = new Map<string, string>();
    for (const [fn, count] of counts.entries()) {
        if (count === 1) {
            const k = keys.get(fn);
            if (k) unique.set(fn, k);
        }
    }
    return unique;
}

function findMatchingLocalKey(
    records: Record<string, SyncedPhotoRecord>,
    uniqueByFilename: Map<string, string>,
    remoteKey: string,
    remoteRec: SyncedPhotoRecord,
): string | null {
    if (remoteRec.relativeKey && records[remoteRec.relativeKey]) return remoteRec.relativeKey;
    if (records[remoteKey]) return remoteKey;
    const fn = (remoteRec.filename || remoteKey.split('/').pop() || '').trim();
    return (fn && uniqueByFilename.get(fn)) || null;
}

/**
 * Conflict-free LWW (Last-Write-Wins by updatedAt) merge between local and remote LAN sync bundles.
 */
export function mergeLanSyncBundles(local: LanSyncBundle, incoming: LanSyncBundle): LanSyncMergeResult {
    const records: Record<string, SyncedPhotoRecord> = { ...local.records };
    const uniqueByFilename = buildUnambiguousFilenameIndex(records);
    let addedRecords = 0;
    let updatedRecords = 0;

    for (const [key, rawRemoteRec] of Object.entries(incoming.records)) {
        const normalizedRemoteAdj = normalizeLanAdjustments(rawRemoteRec.adjustments);
        const remoteRec: SyncedPhotoRecord = {
            ...rawRemoteRec,
            ...(normalizedRemoteAdj ? { adjustments: normalizedRemoteAdj } : { adjustments: undefined }),
        };
        const matchedKey = findMatchingLocalKey(records, uniqueByFilename, key, remoteRec);
        const localRec = matchedKey ? records[matchedKey] : undefined;
        if (!localRec || !matchedKey) {
            records[key] = remoteRec;
            addedRecords++;
        } else if (remoteRec.updatedAt > localRec.updatedAt) {
            records[matchedKey] = {
                ...localRec,
                ...remoteRec,
                relativeKey: localRec.relativeKey ?? matchedKey,
                adjustments: remoteRec.adjustments ?? normalizeLanAdjustments(localRec.adjustments),
            };
            updatedRecords++;
        }
    }

    const albumMap = new Map<string, SmartAlbum>();
    for (const a of local.smartAlbums) albumMap.set(a.id, a);
    let mergedSmartAlbums = 0;
    for (const a of incoming.smartAlbums) {
        if (!albumMap.has(a.id)) {
            albumMap.set(a.id, a);
            mergedSmartAlbums++;
        }
    }

    const recipeMap = new Map<string, SyncedRecipeRecord>();
    for (const r of local.customRecipes ?? []) recipeMap.set(r.name.toLowerCase(), r);
    let mergedRecipes = 0;
    for (const r of incoming.customRecipes ?? []) {
        const key = r.name.trim().toLowerCase();
        if (!key) continue;
        const normalizedRecipe: SyncedRecipeRecord = {
            ...r,
            adjustments: normalizeLanAdjustments(r.adjustments) ?? r.adjustments,
        };
        const existing = recipeMap.get(key);
        if (!existing || normalizedRecipe.updatedAt > existing.updatedAt) {
            recipeMap.set(key, normalizedRecipe);
            mergedRecipes++;
        }
    }

    return {
        merged: {
            schema: 'galleria-lan-sync-v1',
            peerId: local.peerId,
            deviceName: local.deviceName,
            exportedAt: Date.now(),
            records,
            smartAlbums: Array.from(albumMap.values()),
            customRecipes: Array.from(recipeMap.values()),
        },
        addedRecords,
        updatedRecords,
        mergedSmartAlbums,
        mergedRecipes,
    };
}

export interface LanMediaItem {
    filename: string;
    sizeBytes: number;
    modifiedAt: number;
    sha256?: string;
}

export interface LanSyncConflict {
    key: string;
    filename: string;
    local: SyncedPhotoRecord;
    remote: SyncedPhotoRecord;
    diffSummary: string[];
}

export type ConflictResolutionChoice = 'desktop' | 'phone' | 'both';

function canonicalAdjustmentEntries(raw: SyncedAdjustmentPayload | undefined): string {
    const norm = normalizeLanAdjustments(raw);
    if (!norm) return '{}';
    // Omit neutral defaults Android always serializes so unchanged fields never trigger false conflicts
    const defaults: Record<string, unknown> = {
        exposure: 0,
        contrast: 0,
        highlights: 0,
        shadows: 0,
        temperature: 6500,
        tint: 0,
        vibrance: 0,
        saturation: 0,
        clarity: 0,
        grainAmount: 0,
        vignetteAmount: 0,
        treatment: 'color',
    };
    const entries = Object.entries(norm)
        .filter(([k, v]) => v !== undefined && defaults[k] !== v)
        .sort(([a], [b]) => a.localeCompare(b));
    return JSON.stringify(entries);
}

function summarizeRecordDiff(local: SyncedPhotoRecord, remote: SyncedPhotoRecord): string[] {
    const diffs: string[] = [];
    if (local.rating !== remote.rating) {
        diffs.push(`Rating: Desktop ${local.rating}★ vs Phone ${remote.rating}★`);
    }
    if (local.flag !== remote.flag) {
        diffs.push(`Flag: Desktop ${local.flag} vs Phone ${remote.flag}`);
    }
    const localAdj = canonicalAdjustmentEntries(local.adjustments);
    const remoteAdj = canonicalAdjustmentEntries(remote.adjustments);
    if (localAdj !== remoteAdj) {
        diffs.push('Develop adjustments differ');
    }
    return diffs;
}

/**
 * Detect genuine conflicts where both Desktop and Phone modified the same photograph
 * with divergent ratings, flags, or develop adjustments.
 */
export function detectLanSyncConflicts(
    local: LanSyncBundle,
    incoming: LanSyncBundle,
): LanSyncConflict[] {
    const conflicts: LanSyncConflict[] = [];
    const uniqueByFilename = buildUnambiguousFilenameIndex(local.records);
    for (const [key, remoteRec] of Object.entries(incoming.records)) {
        const matchedKey = findMatchingLocalKey(local.records, uniqueByFilename, key, remoteRec);
        if (!matchedKey) continue;
        const localRec = local.records[matchedKey];
        if (!localRec) continue;
        const diffSummary = summarizeRecordDiff(localRec, remoteRec);
        if (diffSummary.length > 0 && localRec.updatedAt > 0 && remoteRec.updatedAt > 0) {
            conflicts.push({
                key: matchedKey,
                filename: localRec.filename || remoteRec.filename || matchedKey,
                local: localRec,
                remote: remoteRec,
                diffSummary,
            });
        }
    }
    return conflicts;
}

/**
 * Apply explicit user conflict choices ('desktop', 'phone', or 'both' virtual copy recipe)
 * on top of a merged LAN sync bundle.
 */
export function applyLanSyncConflictResolutions(
    baseMerged: LanSyncBundle,
    conflicts: LanSyncConflict[],
    choices: Record<string, ConflictResolutionChoice>,
): LanSyncBundle {
    const records: Record<string, SyncedPhotoRecord> = { ...baseMerged.records };
    const extraRecipes: SyncedRecipeRecord[] = [...(baseMerged.customRecipes ?? [])];

    for (const c of conflicts) {
        const choice = choices[c.key] ?? 'desktop';
        if (choice === 'desktop') {
            const normLocalAdj = normalizeLanAdjustments(c.local.adjustments);
            records[c.key] = { ...c.local, adjustments: normLocalAdj, updatedAt: Date.now() };
        } else if (choice === 'phone') {
            const normRemoteAdj = normalizeLanAdjustments(c.remote.adjustments);
            records[c.key] = { ...c.remote, adjustments: normRemoteAdj, updatedAt: Date.now() };
        } else if (choice === 'both') {
            // Keep Desktop primary record and preserve Phone's develop look as a saved recipe
            const normLocalAdj = normalizeLanAdjustments(c.local.adjustments);
            const normRemoteAdj = normalizeLanAdjustments(c.remote.adjustments);
            records[c.key] = { ...c.local, adjustments: normLocalAdj, updatedAt: Date.now() };
            if (normRemoteAdj && Object.keys(normRemoteAdj).length > 0) {
                extraRecipes.push({
                    name: `${c.filename.replace(/\.[^.]+$/, '')} (Phone Copy)`,
                    updatedAt: Date.now(),
                    adjustments: normRemoteAdj,
                });
            }
        }
    }

    return {
        ...baseMerged,
        exportedAt: Date.now(),
        records,
        customRecipes: extraRecipes,
    };
}

export function serializeLanSyncBundle(bundle: LanSyncBundle): string {
    return JSON.stringify(bundle, null, 2);
}

export function parseLanSyncBundle(raw: string): LanSyncBundle | null {
    try {
        const parsed = JSON.parse(raw) as Partial<LanSyncBundle>;
        if (parsed?.schema !== 'galleria-lan-sync-v1' || typeof parsed.records !== 'object' || !parsed.records) {
            return null;
        }
        return {
            schema: 'galleria-lan-sync-v1',
            peerId: String(parsed.peerId ?? 'remote'),
            deviceName: String(parsed.deviceName ?? 'Galleria Peer'),
            exportedAt: Number(parsed.exportedAt ?? Date.now()),
            records: parsed.records,
            smartAlbums: Array.isArray(parsed.smartAlbums) ? parsed.smartAlbums : [],
            customRecipes: Array.isArray(parsed.customRecipes) ? parsed.customRecipes : [],
        };
    } catch {
        return null;
    }
}
