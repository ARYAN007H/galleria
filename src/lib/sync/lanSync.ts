// ── Zero-Cloud LAN Sync Engine (Desktop ↔ Android over Wi-Fi) ──
// Pairs peers via scannable ephemeral QR tokens and merges non-destructive develop recipes,
// culling ratings/flags, and custom smart albums conflict-free by timestamp.

import type { AdjustmentState } from '../editing/adjustments';
import type { SmartAlbum } from '../albums/smartAlbums';

export interface LanPairingSession {
    peerId: string;
    deviceName: string;
    port: number;
    pin: string;
    token: string;
    qrUri: string;
    createdAt: number;
}

export interface SyncedPhotoRecord {
    filename: string;
    rating: number;
    flag: 'pick' | 'reject' | 'none';
    updatedAt: number;
    adjustments?: Partial<AdjustmentState>;
}

export interface LanSyncBundle {
    schema: 'galleria-lan-sync-v1';
    peerId: string;
    deviceName: string;
    exportedAt: number;
    records: Record<string, SyncedPhotoRecord>;
    smartAlbums: SmartAlbum[];
}

export interface LanSyncMergeResult {
    merged: LanSyncBundle;
    addedRecords: number;
    updatedRecords: number;
    mergedSmartAlbums: number;
}

function randomHex(len: number): string {
    const chars = '0123456789abcdef';
    let out = '';
    for (let i = 0; i < len; i++) {
        out += chars[Math.floor(Math.random() * chars.length)];
    }
    return out;
}

export function createLanPairingSession(deviceName = 'Galleria Desktop', port = 47831): LanPairingSession {
    const peerId = `glr-${randomHex(8)}`;
    const token = randomHex(16);
    const pin = String(100000 + Math.floor(Math.random() * 900000));
    const params = new URLSearchParams({
        peer: peerId,
        name: deviceName.slice(0, 24),
        port: String(port),
        tok: token,
        pin,
    });
    return {
        peerId,
        deviceName,
        port,
        pin,
        token,
        qrUri: `galleria-sync://v1?${params.toString()}`,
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
    return {
        peerId,
        deviceName: params.get('name') ?? 'Galleria Peer',
        port: Number.parseInt(params.get('port') ?? '47831', 10) || 47831,
        pin: params.get('pin') ?? '',
        token,
        qrUri: trimmed,
    };
}

/**
 * Conflict-free LWW (Last-Write-Wins by updatedAt) merge between local and remote LAN sync bundles.
 */
export function mergeLanSyncBundles(local: LanSyncBundle, incoming: LanSyncBundle): LanSyncMergeResult {
    const records: Record<string, SyncedPhotoRecord> = { ...local.records };
    let addedRecords = 0;
    let updatedRecords = 0;

    for (const [key, remoteRec] of Object.entries(incoming.records)) {
        const localRec = records[key];
        if (!localRec) {
            records[key] = remoteRec;
            addedRecords++;
        } else if (remoteRec.updatedAt > localRec.updatedAt) {
            records[key] = {
                ...localRec,
                ...remoteRec,
                adjustments: remoteRec.adjustments ?? localRec.adjustments,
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

    return {
        merged: {
            schema: 'galleria-lan-sync-v1',
            peerId: local.peerId,
            deviceName: local.deviceName,
            exportedAt: Date.now(),
            records,
            smartAlbums: Array.from(albumMap.values()),
        },
        addedRecords,
        updatedRecords,
        mergedSmartAlbums,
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
        };
    } catch {
        return null;
    }
}
