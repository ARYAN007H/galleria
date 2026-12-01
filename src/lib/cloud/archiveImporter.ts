// ── Hardened Google Takeout & Apple Photos ZIP Archive Importer ──
// Zero-dependency ZIP reader using native Web `DecompressionStream('deflate-raw')`
// with strict Zip Slip protection, zip-bomb ratio/byte caps, symlink blocking,
// magic-byte verification, and Google Takeout JSON sidecar metadata hydration.

import {
    isSafeZipEntryPath,
    sanitizeFilename,
    safeJsonParse,
    sniffMediaMagicBytes,
    MAX_SINGLE_MEDIA_BYTES,
} from '../security/sanitize';

export const MAX_ZIP_ENTRIES = 500;
export const MAX_TOTAL_UNCOMPRESSED_BYTES = 250 * 1024 * 1024; // 250 MB total extraction budget
export const MAX_COMPRESSION_RATIO = 100; // Block zip bombs (>100:1 expansion)

export interface ArchiveMediaItem {
    filename: string;
    folderName: string;
    mediaType: 'photo' | 'video';
    mimeType: string;
    bytes: Uint8Array;
    takenAt: string | null;
    gpsLat: number | null;
    gpsLon: number | null;
    title: string | null;
}

export interface ArchiveImportReport {
    items: ArchiveMediaItem[];
    skippedUnsafe: number;
    skippedUnsupported: number;
    metadataMatched: number;
    warnings: string[];
}

interface RawZipEntry {
    name: string;
    method: number;
    compressedSize: number;
    uncompressedSize: number;
    localHeaderOffset: number;
    externalAttrs: number;
}

interface TakeoutMetadata {
    takenAt: string | null;
    gpsLat: number | null;
    gpsLon: number | null;
    title: string | null;
}

function readUint16LE(view: DataView, offset: number): number {
    return view.getUint16(offset, true);
}

function readUint32LE(view: DataView, offset: number): number {
    return view.getUint32(offset, true);
}

/** Find End-Of-Central-Directory record from the tail of a ZIP buffer. */
function findEocdOffset(bytes: Uint8Array): number {
    const minOffset = Math.max(0, bytes.length - 65557);
    for (let i = bytes.length - 22; i >= minOffset; i--) {
        if (
            bytes[i] === 0x50 &&
            bytes[i + 1] === 0x4b &&
            bytes[i + 2] === 0x05 &&
            bytes[i + 3] === 0x06
        ) {
            return i;
        }
    }
    return -1;
}

/** Parse ZIP Central Directory entries safely without executing decompression yet. */
function parseCentralDirectory(bytes: Uint8Array): RawZipEntry[] {
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const eocd = findEocdOffset(bytes);
    if (eocd < 0) {
        throw new Error('Invalid ZIP archive: missing central directory.');
    }

    const totalEntries = readUint16LE(view, eocd + 10);
    const cdSize = readUint32LE(view, eocd + 12);
    const cdOffset = readUint32LE(view, eocd + 16);

    if (totalEntries > MAX_ZIP_ENTRIES) {
        throw new Error(`Archive exceeds the safety limit of ${MAX_ZIP_ENTRIES} entries.`);
    }
    if (cdOffset + cdSize > bytes.length) {
        throw new Error('Corrupt ZIP archive: central directory out of bounds.');
    }

    const decoder = new TextDecoder('utf-8', { fatal: false });
    const entries: RawZipEntry[] = [];
    let pos = cdOffset;

    for (let i = 0; i < totalEntries; i++) {
        if (pos + 46 > bytes.length) break;
        const sig = readUint32LE(view, pos);
        if (sig !== 0x02014b50) break;

        const method = readUint16LE(view, pos + 10);
        const compressedSize = readUint32LE(view, pos + 20);
        const uncompressedSize = readUint32LE(view, pos + 24);
        const nameLen = readUint16LE(view, pos + 28);
        const extraLen = readUint16LE(view, pos + 30);
        const commentLen = readUint16LE(view, pos + 32);
        const externalAttrs = readUint32LE(view, pos + 38);
        const localHeaderOffset = readUint32LE(view, pos + 42);

        if (pos + 46 + nameLen > bytes.length) break;
        const name = decoder.decode(bytes.subarray(pos + 46, pos + 46 + nameLen));

        entries.push({
            name,
            method,
            compressedSize,
            uncompressedSize,
            localHeaderOffset,
            externalAttrs,
        });

        pos += 46 + nameLen + extraLen + commentLen;
    }

    return entries;
}

async function inflateRawBounded(
    compressed: Uint8Array,
    maxOutBytes: number,
): Promise<Uint8Array> {
    if (typeof DecompressionStream === 'undefined') {
        throw new Error('Browser decompression stream is unavailable.');
    }
    const ds = new DecompressionStream('deflate-raw');
    const writer = ds.writable.getWriter();
    const reader = ds.readable.getReader();

    const writePromise = (async () => {
        try {
            await writer.write(new Uint8Array(compressed));
            await writer.close();
        } catch {
            // Stream aborted on overflow
        }
    })();

    const chunks: Uint8Array[] = [];
    let total = 0;
    while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        if (!value) continue;
        total += value.byteLength;
        if (total > maxOutBytes) {
            await reader.cancel();
            throw new Error('Archive entry exceeded maximum uncompressed byte budget.');
        }
        chunks.push(value);
    }
    await writePromise;

    const out = new Uint8Array(total);
    let offset = 0;
    for (const chunk of chunks) {
        out.set(chunk, offset);
        offset += chunk.byteLength;
    }
    return out;
}

async function extractEntryBytes(
    archive: Uint8Array,
    entry: RawZipEntry,
    maxBytes: number,
): Promise<Uint8Array> {
    const view = new DataView(archive.buffer, archive.byteOffset, archive.byteLength);
    const off = entry.localHeaderOffset;
    if (off + 30 > archive.length || readUint32LE(view, off) !== 0x04034b50) {
        throw new Error(`Invalid local header for "${entry.name}".`);
    }
    const nameLen = readUint16LE(view, off + 26);
    const extraLen = readUint16LE(view, off + 28);
    const dataStart = off + 30 + nameLen + extraLen;
    const dataEnd = dataStart + entry.compressedSize;
    if (dataEnd > archive.length) {
        throw new Error(`Truncated payload for "${entry.name}".`);
    }

    const slice = archive.subarray(dataStart, dataEnd);
    if (entry.method === 0) {
        if (slice.byteLength > maxBytes) {
            throw new Error(`Entry "${entry.name}" exceeds maximum allowed file size.`);
        }
        return new Uint8Array(slice);
    }
    if (entry.method === 8) {
        return inflateRawBounded(slice, maxBytes);
    }
    throw new Error(`Unsupported compression method (${entry.method}) for "${entry.name}".`);
}

function parseTakeoutSidecar(jsonText: string): TakeoutMetadata | null {
    const parsed = safeJsonParse<Record<string, any>>(jsonText, 256 * 1024);
    if (!parsed || typeof parsed !== 'object') return null;

    let takenAt: string | null = null;
    const rawTs = parsed.photoTakenTime?.timestamp ?? parsed.creationTime?.timestamp;
    if (rawTs !== undefined) {
        const secs = Number(rawTs);
        if (Number.isFinite(secs) && secs > 0) {
            takenAt = new Date(secs * 1000).toISOString();
        }
    }

    const geo = parsed.geoDataExif ?? parsed.geoData;
    const lat = typeof geo?.latitude === 'number' && geo.latitude !== 0 ? geo.latitude : null;
    const lon = typeof geo?.longitude === 'number' && geo.longitude !== 0 ? geo.longitude : null;
    const title = typeof parsed.title === 'string' && parsed.title.trim() ? parsed.title.trim().slice(0, 120) : null;

    return { takenAt, gpsLat: lat, gpsLon: lon, title };
}

function deriveArchiveFolder(entryPath: string, archiveFallback: string): string {
    const parts = entryPath.split('/').filter(Boolean);
    if (parts.length >= 2) {
        // Use the most specific album folder (e.g., "Takeout/Google Photos/Kyoto 2025/IMG_01.jpg" -> "Kyoto 2025")
        const parent = parts[parts.length - 2];
        if (parent && parent.toLowerCase() !== 'takeout') {
            return sanitizeFilename(parent, archiveFallback);
        }
    }
    return sanitizeFilename(archiveFallback, 'Archive Import');
}

/**
 * Safely extract media files and Google Takeout JSON metadata sidecars from a
 * `.zip` archive buffer with full Zip Slip, symlink, zip-bomb, and magic-byte defenses.
 */
export async function extractSafePhotoArchive(
    archiveBytes: Uint8Array,
    archiveLabel = 'Cloud Archive',
): Promise<ArchiveImportReport> {
    const entries = parseCentralDirectory(archiveBytes);
    const warnings: string[] = [];
    const sidecars = new Map<string, TakeoutMetadata>();
    const mediaEntries: RawZipEntry[] = [];

    let skippedUnsafe = 0;
    let skippedUnsupported = 0;
    let totalPlannedBytes = 0;

    for (const entry of entries) {
        // Skip directories
        if (entry.name.endsWith('/')) continue;

        // 1. Zip Slip & path traversal guard
        if (!isSafeZipEntryPath(entry.name)) {
            skippedUnsafe++;
            warnings.push(`Blocked unsafe archive path: ${entry.name.slice(0, 80)}`);
            continue;
        }

        // 2. Unix symlink guard (S_IFLNK = 0o120000 in upper 16 bits of external attributes)
        const unixMode = (entry.externalAttrs >>> 16) & 0o170000;
        if (unixMode === 0o120000) {
            skippedUnsafe++;
            warnings.push(`Blocked symbolic link inside archive: ${entry.name.slice(0, 80)}`);
            continue;
        }

        // 3. Zip-bomb size & compression ratio guard
        if (entry.uncompressedSize > MAX_SINGLE_MEDIA_BYTES) {
            skippedUnsafe++;
            warnings.push(`Skipped oversized entry (>50 MB): ${sanitizeFilename(entry.name)}`);
            continue;
        }
        if (
            entry.compressedSize > 0 &&
            entry.uncompressedSize / entry.compressedSize > MAX_COMPRESSION_RATIO &&
            entry.uncompressedSize > 64 * 1024
        ) {
            skippedUnsafe++;
            warnings.push(`Blocked suspicious compression ratio (zip-bomb defense): ${sanitizeFilename(entry.name)}`);
            continue;
        }
        totalPlannedBytes += entry.uncompressedSize;
        if (totalPlannedBytes > MAX_TOTAL_UNCOMPRESSED_BYTES) {
            warnings.push('Reached 250 MB archive extraction safety cap; remaining entries skipped.');
            break;
        }

        const lower = entry.name.toLowerCase();
        if (lower.endsWith('.json') && entry.uncompressedSize <= 256 * 1024) {
            try {
                const rawJsonBytes = await extractEntryBytes(archiveBytes, entry, 256 * 1024);
                const text = new TextDecoder('utf-8', { fatal: false }).decode(rawJsonBytes);
                const meta = parseTakeoutSidecar(text);
                if (meta) {
                    // Normalize key so "folder/IMG_1.jpg.json" and "folder/IMG_1.jpg.supplemental-metadata.json" both match "folder/IMG_1.jpg"
                    const baseKey = entry.name
                        .replace(/\.supplemental-metadata\.json$/i, '')
                        .replace(/\.json$/i, '')
                        .toLowerCase();
                    sidecars.set(baseKey, meta);
                }
            } catch {
                // Non-fatal metadata error
            }
            continue;
        }

        mediaEntries.push(entry);
    }

    const items: ArchiveMediaItem[] = [];
    let metadataMatched = 0;

    for (const entry of mediaEntries) {
        const cleanName = sanitizeFilename(entry.name, 'archive_photo.jpg');
        try {
            const bytes = await extractEntryBytes(archiveBytes, entry, MAX_SINGLE_MEDIA_BYTES);
            // Post-decompression ratio defense against spoofed Central Directory sizes
            if (
                entry.method === 8 &&
                entry.compressedSize > 0 &&
                bytes.byteLength > 64 * 1024 &&
                bytes.byteLength / entry.compressedSize > MAX_COMPRESSION_RATIO
            ) {
                skippedUnsafe++;
                warnings.push(`Blocked spoofed zip-bomb payload: ${cleanName}`);
                continue;
            }
            const sniff = sniffMediaMagicBytes(bytes, cleanName);
            if (!sniff.safe || !sniff.mediaType || !sniff.detectedMime) {
                const reasonLower = (sniff.reason || '').toLowerCase();
                if (reasonLower.includes('blocked') || reasonLower.includes('executable')) {
                    skippedUnsafe++;
                    warnings.push(`Blocked ${cleanName}: ${sniff.reason}`);
                } else {
                    skippedUnsupported++;
                }
                continue;
            }

            const meta = sidecars.get(entry.name.toLowerCase()) ?? null;
            if (meta) metadataMatched++;

            items.push({
                filename: cleanName,
                folderName: deriveArchiveFolder(entry.name, archiveLabel),
                mediaType: sniff.mediaType,
                mimeType: sniff.detectedMime,
                bytes,
                takenAt: meta?.takenAt ?? null,
                gpsLat: meta?.gpsLat ?? null,
                gpsLon: meta?.gpsLon ?? null,
                title: meta?.title ?? null,
            });
        } catch (err) {
            skippedUnsafe++;
            warnings.push(`Rejected ${cleanName}: ${err instanceof Error ? err.message : 'extraction failed'}`);
        }
    }

    return {
        items,
        skippedUnsafe,
        skippedUnsupported,
        metadataMatched,
        warnings,
    };
}

/**
 * Helper to build a valid uncompressed (STORE method 0) ZIP archive in memory.
 * Used for unit testing and end-to-end verification of Takeout/Apple Photos archives.
 */
export function buildStoreZip(
    entries: Array<{ name: string; content: Uint8Array | string; unixMode?: number }>,
): Uint8Array {
    const encoder = new TextEncoder();
    const localParts: Uint8Array[] = [];
    const centralParts: Uint8Array[] = [];
    let offset = 0;

    for (const item of entries) {
        const nameBytes = encoder.encode(item.name);
        const data = typeof item.content === 'string' ? encoder.encode(item.content) : item.content;

        const local = new Uint8Array(30 + nameBytes.length + data.length);
        const lv = new DataView(local.buffer);
        lv.setUint32(0, 0x04034b50, true); // Local file header signature
        lv.setUint16(4, 20, true);         // Version needed
        lv.setUint16(8, 0, true);          // Method 0 = STORE
        lv.setUint32(18, data.length, true);
        lv.setUint32(22, data.length, true);
        lv.setUint16(26, nameBytes.length, true);
        local.set(nameBytes, 30);
        local.set(data, 30 + nameBytes.length);
        localParts.push(local);

        const central = new Uint8Array(46 + nameBytes.length);
        const cv = new DataView(central.buffer);
        cv.setUint32(0, 0x02014b50, true); // Central directory header signature
        cv.setUint16(4, 0x0314, true);     // Made by Unix
        cv.setUint16(6, 20, true);         // Version needed
        cv.setUint16(10, 0, true);         // Method 0 = STORE
        cv.setUint32(20, data.length, true);
        cv.setUint32(24, data.length, true);
        cv.setUint16(28, nameBytes.length, true);
        cv.setUint32(38, ((item.unixMode ?? 0o100644) << 16) >>> 0, true);
        cv.setUint32(42, offset, true);
        central.set(nameBytes, 46);
        centralParts.push(central);

        offset += local.length;
    }

    const cdSize = centralParts.reduce((sum, p) => sum + p.length, 0);
    const eocd = new Uint8Array(22);
    const ev = new DataView(eocd.buffer);
    ev.setUint32(0, 0x06054b50, true);
    ev.setUint16(8, entries.length, true);
    ev.setUint16(10, entries.length, true);
    ev.setUint32(12, cdSize, true);
    ev.setUint32(16, offset, true);

    const totalLen = offset + cdSize + 22;
    const out = new Uint8Array(totalLen);
    let cursor = 0;
    for (const p of localParts) {
        out.set(p, cursor);
        cursor += p.length;
    }
    for (const p of centralParts) {
        out.set(p, cursor);
        cursor += p.length;
    }
    out.set(eocd, cursor);
    return out;
}
