// ── Color-Managed 16-Bit Export & Color Space Transforms ──
// Pure TypeScript sRGB -> Display P3 / Adobe RGB conversion + uncompressed 16-bit RGB TIFF encoder.

export type ExportColorSpace = 'srgb' | 'display-p3' | 'adobe-rgb';
export type ExportFileFormat = 'jpeg' | 'png' | 'webp' | 'avif' | 'tiff16';

export interface ExportSpec {
    format: ExportFileFormat;
    colorSpace: ExportColorSpace;
    quality: number; // 0.5..1.0 for JPEG
    writeXmpSidecar: boolean;
}

export const COLOR_SPACE_LABELS: Record<ExportColorSpace, { label: string; gamut: string }> = {
    srgb: { label: 'sRGB IEC61966-2.1', gamut: 'Standard Web & Display' },
    'display-p3': { label: 'Display P3', gamut: 'Wide Gamut Apple / OLED' },
    'adobe-rgb': { label: 'Adobe RGB (1998)', gamut: 'Archival & Print Lab' },
};

function clamp01(v: number): number {
    return v < 0 ? 0 : v > 1 ? 1 : v;
}

function srgbToLinear(c: number): number {
    return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

function linearToSrgb(c: number): number {
    const v = clamp01(c);
    return v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055;
}

function linearToAdobeGamma(c: number): number {
    return Math.pow(clamp01(c), 1 / 2.19921875);
}

// Linear sRGB -> Linear Display P3 (D65)
const M_SRGB_TO_P3 = [
    0.8224621, 0.177538, 0.0,
    0.0331942, 0.9668058, 0.0,
    0.0170826, 0.0723974, 0.91052,
];

// Linear sRGB -> Linear Adobe RGB (1998, D65)
const M_SRGB_TO_ADOBE = [
    0.715146, 0.284856, 0.0,
    0.0, 1.0, 0.0,
    0.0, 0.041166, 0.958839,
];

/**
 * Convert an sRGB [0..1] RGB triplet into target color space RGB [0..1].
 */
export function convertSrgbTripletToColorSpace(
    r: number,
    g: number,
    b: number,
    space: ExportColorSpace
): [number, number, number] {
    if (space === 'srgb') return [clamp01(r), clamp01(g), clamp01(b)];

    const lr = srgbToLinear(clamp01(r));
    const lg = srgbToLinear(clamp01(g));
    const lb = srgbToLinear(clamp01(b));

    const m = space === 'display-p3' ? M_SRGB_TO_P3 : M_SRGB_TO_ADOBE;
    const tr = m[0] * lr + m[1] * lg + m[2] * lb;
    const tg = m[3] * lr + m[4] * lg + m[5] * lb;
    const tb = m[6] * lr + m[7] * lg + m[8] * lb;

    if (space === 'display-p3') {
        return [linearToSrgb(tr), linearToSrgb(tg), linearToSrgb(tb)];
    }
    return [linearToAdobeGamma(tr), linearToAdobeGamma(tg), linearToAdobeGamma(tb)];
}

/**
 * Convert an 8-bit sRGB RGBA buffer into a 16-bit RGB Uint16Array in the target color space.
 */
export function rgba8ToRgb16(
    rgba: Uint8ClampedArray,
    space: ExportColorSpace
): Uint16Array {
    const pixelCount = Math.floor(rgba.length / 4);
    const out = new Uint16Array(pixelCount * 3);
    const inv255 = 1 / 255;

    for (let p = 0; p < pixelCount; p++) {
        const si = p * 4;
        const di = p * 3;
        const [r, g, b] = convertSrgbTripletToColorSpace(
            rgba[si] * inv255,
            rgba[si + 1] * inv255,
            rgba[si + 2] * inv255,
            space
        );
        out[di] = Math.round(r * 65535);
        out[di + 1] = Math.round(g * 65535);
        out[di + 2] = Math.round(b * 65535);
    }
    return out;
}

/**
 * Convert an 8-bit sRGB RGBA buffer into target color space RGB (in a fresh Uint8ClampedArray).
 */
export function convertRgba8ToColorSpace(
    rgba: Uint8ClampedArray,
    space: ExportColorSpace
): Uint8ClampedArray<ArrayBuffer> {
    const out = new Uint8ClampedArray(new ArrayBuffer(rgba.length));
    if (space === 'srgb') {
        out.set(rgba);
        return out;
    }
    const inv255 = 1 / 255;
    for (let i = 0; i < rgba.length; i += 4) {
        const [r, g, b] = convertSrgbTripletToColorSpace(
            rgba[i] * inv255,
            rgba[i + 1] * inv255,
            rgba[i + 2] * inv255,
            space
        );
        out[i] = Math.round(r * 255);
        out[i + 1] = Math.round(g * 255);
        out[i + 2] = Math.round(b * 255);
        out[i + 3] = rgba[i + 3];
    }
    return out;
}

function encodeS15Fixed16(v: number): number {
    return Math.round(v * 65536) | 0;
}

function writeAscii(u8: Uint8Array, offset: number, str: string): void {
    for (let i = 0; i < str.length; i++) {
        u8[offset + i] = str.charCodeAt(i) & 0x7f;
    }
}

function pad4(n: number): number {
    return (n + 3) & ~3;
}

/**
 * Generates a compact, spec-compliant ICC v2.1 matrix RGB profile for sRGB, Display P3,
 * or Adobe RGB (1998) with Bradford-adapted D50 primaries and exact TRC transfer curves.
 */
export function buildRgbIccProfile(colorSpace: ExportColorSpace): Uint8Array {
    const descStr = COLOR_SPACE_LABELS[colorSpace].label;
    const cprtStr = 'Copyright Galleria Expressive';

    // Bradford-adapted D50 RGB primaries (sum to D50 PCS illuminant 0.9642, 1.0000, 0.8249)
    const primaries: Record<
        ExportColorSpace,
        { r: [number, number, number]; g: [number, number, number]; b: [number, number, number] }
    > = {
        srgb: {
            r: [0.436066, 0.222488, 0.013916],
            g: [0.385147, 0.716873, 0.097076],
            b: [0.143066, 0.060608, 0.714096],
        },
        'display-p3': {
            r: [0.515121, 0.241196, -0.001053],
            g: [0.291977, 0.692245, 0.041885],
            b: [0.157104, 0.066574, 0.784073],
        },
        'adobe-rgb': {
            r: [0.609741, 0.311111, 0.01947],
            g: [0.205276, 0.625671, 0.060867],
            b: [0.149185, 0.063217, 0.744568],
        },
    };
    const p = primaries[colorSpace];

    const makeXyzTag = (x: number, y: number, z: number): Uint8Array => {
        const buf = new Uint8Array(20);
        const dv = new DataView(buf.buffer);
        writeAscii(buf, 0, 'XYZ ');
        dv.setInt32(8, encodeS15Fixed16(x), false);
        dv.setInt32(12, encodeS15Fixed16(y), false);
        dv.setInt32(16, encodeS15Fixed16(z), false);
        return buf;
    };

    // textDescriptionType ('desc') per ICC v2.1 spec
    const asciiLen = descStr.length + 1;
    const descSize = 12 + asciiLen + 8 + 3 + 67;
    const descTag = new Uint8Array(descSize);
    const descDv = new DataView(descTag.buffer);
    writeAscii(descTag, 0, 'desc');
    descDv.setUint32(8, asciiLen, false);
    writeAscii(descTag, 12, descStr);

    // textType ('text') for copyright
    const cprtTag = new Uint8Array(8 + cprtStr.length + 1);
    writeAscii(cprtTag, 0, 'text');
    writeAscii(cprtTag, 8, cprtStr);

    const wtptTag = makeXyzTag(0.95045, 1.0, 1.08905); // D65 media white point
    const rXyzTag = makeXyzTag(p.r[0], p.r[1], p.r[2]);
    const gXyzTag = makeXyzTag(p.g[0], p.g[1], p.g[2]);
    const bXyzTag = makeXyzTag(p.b[0], p.b[1], p.b[2]);

    // curveType ('curv'): exact Adobe RGB 2.19921875 gamma, or 65-point sRGB/Display P3 piecewise TRC
    let trcTag: Uint8Array;
    if (colorSpace === 'adobe-rgb') {
        trcTag = new Uint8Array(14);
        const dv = new DataView(trcTag.buffer);
        writeAscii(trcTag, 0, 'curv');
        dv.setUint32(8, 1, false);
        dv.setUint16(12, 0x0233, false); // 2 + 51/256 = 2.19921875
    } else {
        const count = 65;
        trcTag = new Uint8Array(12 + count * 2);
        const dv = new DataView(trcTag.buffer);
        writeAscii(trcTag, 0, 'curv');
        dv.setUint32(8, count, false);
        for (let i = 0; i < count; i++) {
            const lin = srgbToLinear(i / (count - 1));
            dv.setUint16(12 + i * 2, Math.round(clamp01(lin) * 65535), false);
        }
    }

    const uniquePayloads: Array<{ sigs: string[]; data: Uint8Array }> = [
        { sigs: ['desc'], data: descTag },
        { sigs: ['cprt'], data: cprtTag },
        { sigs: ['wtpt'], data: wtptTag },
        { sigs: ['rXYZ'], data: rXyzTag },
        { sigs: ['gXYZ'], data: gXyzTag },
        { sigs: ['bXYZ'], data: bXyzTag },
        { sigs: ['rTRC', 'gTRC', 'bTRC'], data: trcTag },
    ];

    const tagCount = 9;
    const headerSize = 128;
    const tableSize = 4 + tagCount * 12;
    let cursor = headerSize + tableSize;

    const entries: Array<{ sig: string; offset: number; size: number }> = [];
    const placements: Array<{ offset: number; data: Uint8Array }> = [];
    for (const item of uniquePayloads) {
        const off = cursor;
        placements.push({ offset: off, data: item.data });
        for (const sig of item.sigs) {
            entries.push({ sig, offset: off, size: item.data.byteLength });
        }
        cursor = pad4(cursor + item.data.byteLength);
    }

    const totalSize = cursor;
    const out = new Uint8Array(totalSize);
    const dv = new DataView(out.buffer);

    dv.setUint32(0, totalSize, false);
    dv.setUint32(8, 0x02100000, false); // ICC v2.1.0
    writeAscii(out, 12, 'mntr');
    writeAscii(out, 16, 'RGB ');
    writeAscii(out, 20, 'XYZ ');
    dv.setUint16(24, 2026, false);
    dv.setUint16(26, 1, false);
    dv.setUint16(28, 1, false);
    writeAscii(out, 36, 'acsp');
    writeAscii(out, 40, 'APPL');
    // PCS Illuminant D50 (ICC spec exact constants)
    dv.setInt32(68, 0x0000f6d6, false);
    dv.setInt32(72, 0x00010000, false);
    dv.setInt32(76, 0x0000d32d, false);
    writeAscii(out, 80, 'GLRA');

    // Tag table
    dv.setUint32(headerSize, tagCount, false);
    let tPos = headerSize + 4;
    for (const e of entries) {
        writeAscii(out, tPos, e.sig);
        dv.setUint32(tPos + 4, e.offset, false);
        dv.setUint32(tPos + 8, e.size, false);
        tPos += 12;
    }

    for (const pl of placements) {
        out.set(pl.data, pl.offset);
    }

    return out;
}

const CRC32_TABLE = (() => {
    const t = new Uint32Array(256);
    for (let i = 0; i < 256; i++) {
        let c = i;
        for (let k = 0; k < 8; k++) {
            c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
        }
        t[i] = c >>> 0;
    }
    return t;
})();

function crc32(bytes: Uint8Array): number {
    let c = 0xffffffff;
    for (let i = 0; i < bytes.length; i++) {
        c = CRC32_TABLE[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
    }
    return (c ^ 0xffffffff) >>> 0;
}

function adler32(bytes: Uint8Array): number {
    let s1 = 1;
    let s2 = 0;
    for (let i = 0; i < bytes.length; i++) {
        s1 = (s1 + bytes[i]) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    return ((s2 << 16) | s1) >>> 0;
}

/** Wraps raw bytes in a valid RFC 1950 zlib stream using uncompressed DEFLATE stored blocks. */
function zlibStore(data: Uint8Array): Uint8Array {
    // Profile sizes are < 1 KB, well under the 65535-byte single stored-block limit
    const len = data.length;
    const nlen = (~len) & 0xffff;
    const out = new Uint8Array(2 + 5 + len + 4);
    out[0] = 0x78;
    out[1] = 0x01;
    out[2] = 0x01; // BFINAL=1, BTYPE=00 (stored)
    out[3] = len & 0xff;
    out[4] = (len >>> 8) & 0xff;
    out[5] = nlen & 0xff;
    out[6] = (nlen >>> 8) & 0xff;
    out.set(data, 7);
    const adler = adler32(data);
    const dv = new DataView(out.buffer);
    dv.setUint32(7 + len, adler, false);
    return out;
}

/**
 * Injects an APP2 ICC_PROFILE segment immediately after the JPEG SOI (`FF D8`) marker.
 */
export function injectJpegIccProfile(jpegBytes: Uint8Array, colorSpace: ExportColorSpace): Uint8Array {
    if (jpegBytes.length < 4 || jpegBytes[0] !== 0xff || jpegBytes[1] !== 0xd8) {
        return jpegBytes;
    }
    const icc = buildRgbIccProfile(colorSpace);
    const header = new TextEncoder().encode('ICC_PROFILE\0');
    const segLen = 2 + header.length + 2 + icc.length;
    const out = new Uint8Array(jpegBytes.length + 2 + segLen);
    out[0] = 0xff;
    out[1] = 0xd8;
    out[2] = 0xff;
    out[3] = 0xe2; // APP2
    out[4] = (segLen >>> 8) & 0xff;
    out[5] = segLen & 0xff;
    out.set(header, 6);
    out[6 + header.length] = 1; // chunk 1 of 1
    out[7 + header.length] = 1;
    out.set(icc, 8 + header.length);
    out.set(jpegBytes.subarray(2), 8 + header.length + icc.length);
    return out;
}

/**
 * Injects a PNG `iCCP` chunk immediately after the `IHDR` chunk so browsers and image editors
 * interpret wide-gamut Display P3 and Adobe RGB exports accurately.
 */
export function injectPngIccProfile(pngBytes: Uint8Array, colorSpace: ExportColorSpace): Uint8Array {
    // Verify 8-byte PNG signature + minimum IHDR chunk
    if (pngBytes.length < 33 || pngBytes[0] !== 0x89 || pngBytes[1] !== 0x50 || pngBytes[2] !== 0x4e || pngBytes[3] !== 0x47) {
        return pngBytes;
    }
    const dvIn = new DataView(pngBytes.buffer, pngBytes.byteOffset, pngBytes.byteLength);
    const ihdrLen = dvIn.getUint32(8, false);
    const insertAt = 8 + 4 + 4 + ihdrLen + 4;
    if (insertAt > pngBytes.length) return pngBytes;

    const icc = buildRgbIccProfile(colorSpace);
    const compressed = zlibStore(icc);
    const nameBytes = new TextEncoder().encode(COLOR_SPACE_LABELS[colorSpace].label);
    const chunkData = new Uint8Array(nameBytes.length + 2 + compressed.length);
    chunkData.set(nameBytes, 0);
    chunkData[nameBytes.length] = 0; // NUL separator
    chunkData[nameBytes.length + 1] = 0; // Compression method 0 (zlib/deflate)
    chunkData.set(compressed, nameBytes.length + 2);

    const chunkTypeAndData = new Uint8Array(4 + chunkData.length);
    writeAscii(chunkTypeAndData, 0, 'iCCP');
    chunkTypeAndData.set(chunkData, 4);
    const checksum = crc32(chunkTypeAndData);

    const chunkTotal = 4 + chunkTypeAndData.length + 4;
    const out = new Uint8Array(pngBytes.length + chunkTotal);
    out.set(pngBytes.subarray(0, insertAt), 0);
    const dvOut = new DataView(out.buffer);
    dvOut.setUint32(insertAt, chunkData.length, false);
    out.set(chunkTypeAndData, insertAt + 4);
    dvOut.setUint32(insertAt + 4 + chunkTypeAndData.length, checksum, false);
    out.set(pngBytes.subarray(insertAt), insertAt + chunkTotal);
    return out;
}

/**
 * Encode an uncompressed baseline 16-bit-per-channel RGB TIFF (Little Endian `II*`)
 * with embedded Software tag and Tag 34675 (`ICCProfile`) for accurate wide-gamut rendering.
 */
export function encodeTiff16(
    width: number,
    height: number,
    rgba: Uint8ClampedArray,
    colorSpace: ExportColorSpace = 'srgb',
    dpi = 300
): Uint8Array {
    if (width <= 0 || height <= 0) {
        throw new Error('Invalid TIFF dimensions');
    }

    const rgb16 = rgba8ToRgb16(rgba, colorSpace);
    const pixelByteLength = rgb16.length * 2;
    const softwareStr = `Galleria Expressive (${COLOR_SPACE_LABELS[colorSpace].label})\0`;
    const softwareBytes = new TextEncoder().encode(softwareStr);
    const iccBytes = buildRgbIccProfile(colorSpace);

    // 13 IFD entries (including Tag 305 Software and Tag 34675 ICCProfile)
    const entryCount = 13;
    const headerSize = 8;
    const ifdOffset = headerSize;
    const ifdSize = 2 + entryCount * 12 + 4;

    // Extra payload block after IFD: BitsPerSample (6 bytes), XRes (8), YRes (8), Software (N), ICCProfile (M)
    const bpsOffset = ifdOffset + ifdSize;
    const xResOffset = bpsOffset + 6;
    const yResOffset = xResOffset + 8;
    const softwareOffset = yResOffset + 8;
    const rawIccOffset = softwareOffset + softwareBytes.length;
    const iccOffset = rawIccOffset + (rawIccOffset % 2);
    const rawStripOffset = iccOffset + iccBytes.length;
    const stripOffset = rawStripOffset + (rawStripOffset % 2); // word-align pixel data

    const totalBytes = stripOffset + pixelByteLength;
    const buf = new ArrayBuffer(totalBytes);
    const view = new DataView(buf);
    const u8 = new Uint8Array(buf);

    // TIFF Header: "II", magic 42, offset to IFD0
    view.setUint8(0, 0x49);
    view.setUint8(1, 0x49);
    view.setUint16(2, 42, true);
    view.setUint32(4, ifdOffset, true);

    // IFD0 entry count
    let pos = ifdOffset;
    view.setUint16(pos, entryCount, true);
    pos += 2;

    const writeEntry = (tag: number, type: number, count: number, valueOrOffset: number) => {
        view.setUint16(pos, tag, true);
        view.setUint16(pos + 2, type, true);
        view.setUint32(pos + 4, count, true);
        if (type === 3 && count === 1) {
            view.setUint16(pos + 8, valueOrOffset, true);
            view.setUint16(pos + 10, 0, true);
        } else {
            view.setUint32(pos + 8, valueOrOffset, true);
        }
        pos += 12;
    };

    // Tags MUST be sorted in ascending tag ID order per TIFF 6.0 spec
    writeEntry(256, 4, 1, width);                       // ImageWidth (LONG)
    writeEntry(257, 4, 1, height);                      // ImageLength (LONG)
    writeEntry(258, 3, 3, bpsOffset);                   // BitsPerSample: [16, 16, 16]
    writeEntry(259, 3, 1, 1);                           // Compression: 1 (None)
    writeEntry(262, 3, 1, 2);                           // PhotometricInterpretation: 2 (RGB)
    writeEntry(273, 4, 1, stripOffset);                 // StripOffsets
    writeEntry(277, 3, 1, 3);                           // SamplesPerPixel: 3
    writeEntry(278, 4, 1, height);                      // RowsPerStrip
    writeEntry(279, 4, 1, pixelByteLength);             // StripByteCounts
    writeEntry(282, 5, 1, xResOffset);                  // XResolution (RATIONAL)
    writeEntry(283, 5, 1, yResOffset);                  // YResolution (RATIONAL)
    writeEntry(305, 2, softwareBytes.length, softwareOffset); // Software (ASCII, NUL-terminated)
    writeEntry(34675, 7, iccBytes.length, iccOffset);   // ICCProfile (UNDEFINED)

    // Next IFD offset = 0
    view.setUint32(pos, 0, true);

    // Extra values
    view.setUint16(bpsOffset, 16, true);
    view.setUint16(bpsOffset + 2, 16, true);
    view.setUint16(bpsOffset + 4, 16, true);

    view.setUint32(xResOffset, Math.max(72, Math.round(dpi)), true);
    view.setUint32(xResOffset + 4, 1, true);
    view.setUint32(yResOffset, Math.max(72, Math.round(dpi)), true);
    view.setUint32(yResOffset + 4, 1, true);
    u8.set(softwareBytes, softwareOffset);
    u8.set(iccBytes, iccOffset);

    // 16-bit little-endian RGB pixels
    let pPos = stripOffset;
    for (let i = 0; i < rgb16.length; i++) {
        view.setUint16(pPos, rgb16[i], true);
        pPos += 2;
    }

    return u8;
}
