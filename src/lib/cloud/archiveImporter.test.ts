import test from 'node:test';
import assert from 'node:assert/strict';
import zlib from 'node:zlib';
import { extractSafePhotoArchive } from './archiveImporter';

interface TestZipEntry {
    name: string;
    data: Uint8Array;
    deflate?: boolean;
    externalAttrs?: number;
}

/** Build a genuine binary ZIP archive in memory for deterministic security & metadata testing. */
function buildTestZip(entries: TestZipEntry[]): Uint8Array {
    const encoder = new TextEncoder();
    const localParts: Uint8Array[] = [];
    const cdParts: Uint8Array[] = [];
    let offset = 0;

    for (const entry of entries) {
        const nameBytes = encoder.encode(entry.name);
        const compressed = entry.deflate ? new Uint8Array(zlib.deflateRawSync(entry.data)) : entry.data;
        const method = entry.deflate ? 8 : 0;

        // Local file header (30 bytes + name + data)
        const lh = new Uint8Array(30 + nameBytes.length + compressed.length);
        const lhv = new DataView(lh.buffer);
        lhv.setUint32(0, 0x04034b50, true);
        lhv.setUint16(4, 20, true);
        lhv.setUint16(6, 0, true);
        lhv.setUint16(8, method, true);
        lhv.setUint32(18, compressed.length, true);
        lhv.setUint32(22, entry.data.length, true);
        lhv.setUint16(26, nameBytes.length, true);
        lhv.setUint16(28, 0, true);
        lh.set(nameBytes, 30);
        lh.set(compressed, 30 + nameBytes.length);
        localParts.push(lh);

        // Central directory entry (46 bytes + name)
        const cd = new Uint8Array(46 + nameBytes.length);
        const cdv = new DataView(cd.buffer);
        cdv.setUint32(0, 0x02014b50, true);
        cdv.setUint16(4, 0x031e, true); // Unix creator
        cdv.setUint16(6, 20, true);
        cdv.setUint16(8, 0, true);
        cdv.setUint16(10, method, true);
        cdv.setUint32(20, compressed.length, true);
        cdv.setUint32(24, entry.data.length, true);
        cdv.setUint16(28, nameBytes.length, true);
        cdv.setUint32(38, entry.externalAttrs ?? 0, true);
        cdv.setUint32(42, offset, true);
        cd.set(nameBytes, 46);
        cdParts.push(cd);

        offset += lh.length;
    }

    const cdSize = cdParts.reduce((sum, p) => sum + p.length, 0);
    const eocd = new Uint8Array(22);
    const ev = new DataView(eocd.buffer);
    ev.setUint32(0, 0x06054b50, true);
    ev.setUint16(8, entries.length, true);
    ev.setUint16(10, entries.length, true);
    ev.setUint32(12, cdSize, true);
    ev.setUint32(16, offset, true);

    const totalLen = offset + cdSize + eocd.length;
    const out = new Uint8Array(totalLen);
    let cursor = 0;
    for (const p of [...localParts, ...cdParts, eocd]) {
        out.set(p, cursor);
        cursor += p.length;
    }
    return out;
}

const VALID_JPEG = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01]);
const VALID_PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d]);

test('extractSafePhotoArchive imports Google Takeout photos and hydrates JSON sidecar timestamp & GPS', async () => {
    const sidecarJson = JSON.stringify({
        title: 'Kyoto Sunset',
        photoTakenTime: { timestamp: '1700000000' },
        geoDataExif: { latitude: 35.0116, longitude: 135.7681 },
    });

    const zipBytes = buildTestZip([
        {
            name: 'Takeout/Google Photos/Kyoto 2025/IMG_001.jpg',
            data: VALID_JPEG,
            deflate: true,
        },
        {
            name: 'Takeout/Google Photos/Kyoto 2025/IMG_001.jpg.supplemental-metadata.json',
            data: new TextEncoder().encode(sidecarJson),
            deflate: true,
        },
    ]);

    const report = await extractSafePhotoArchive(zipBytes, 'Takeout');
    assert.equal(report.items.length, 1);
    assert.equal(report.skippedUnsafe, 0);
    assert.equal(report.metadataMatched, 1);
    assert.equal(report.items[0].filename, 'IMG_001.jpg');
    assert.equal(report.items[0].folderName, 'Kyoto 2025');
    assert.equal(report.items[0].gpsLat, 35.0116);
    assert.equal(report.items[0].gpsLon, 135.7681);
    assert.equal(report.items[0].takenAt, new Date(1700000000 * 1000).toISOString());
});

test('extractSafePhotoArchive defeats Zip Slip, disguised SVG XSS, Unix symlinks, and zip bombs', async () => {
    const svgPayload = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"></svg>');
    // 200 KB of zeroes compresses to ~200 bytes (>900:1 compression ratio => zip bomb!)
    const bombPayload = new Uint8Array(200 * 1024);
    bombPayload.set(VALID_JPEG, 0);

    const zipBytes = buildTestZip([
        // 1. Zip Slip attack
        { name: '../../../etc/cron.d/evil.jpg', data: VALID_JPEG },
        // 2. Disguised SVG XSS renamed to .jpg
        { name: 'Apple Export/vacation.jpg', data: svgPayload },
        // 3. Unix symbolic link entry (0o120777 << 16)
        { name: 'Apple Export/symlink.jpg', data: VALID_JPEG, externalAttrs: 0o120777 << 16 },
        // 4. Zip bomb (>100:1 expansion ratio)
        { name: 'Apple Export/bomb.jpg', data: bombPayload, deflate: true },
        // 5. One genuine safe photo that SHOULD survive
        { name: 'Apple Export/genuine.png', data: VALID_PNG, deflate: true },
    ]);

    const report = await extractSafePhotoArchive(zipBytes, 'Apple Photos');
    assert.equal(report.items.length, 1);
    assert.equal(report.items[0].filename, 'genuine.png');
    assert.equal(report.items[0].mimeType, 'image/png');
    assert.equal(report.skippedUnsafe, 4);
    assert.ok(report.warnings.length >= 4);
});
