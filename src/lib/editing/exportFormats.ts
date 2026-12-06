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

/**
 * Encode an uncompressed baseline 16-bit-per-channel RGB TIFF (Little Endian `II*`)
 * with embedded Software & ColorSpace description tags. Readable by Photoshop, Lightroom,
 * Preview, GIMP, and darktable with zero external dependencies.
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

    // 12 IFD entries (including Tag 305 Software)
    const entryCount = 12;
    const headerSize = 8;
    const ifdOffset = headerSize;
    const ifdSize = 2 + entryCount * 12 + 4;

    // Extra payload block after IFD: BitsPerSample (6 bytes), XRes (8), YRes (8), Software (N)
    const bpsOffset = ifdOffset + ifdSize;
    const xResOffset = bpsOffset + 6;
    const yResOffset = xResOffset + 8;
    const softwareOffset = yResOffset + 8;
    const rawStripOffset = softwareOffset + softwareBytes.length;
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

    // 16-bit little-endian RGB pixels
    let pPos = stripOffset;
    for (let i = 0; i < rgb16.length; i++) {
        view.setUint16(pPos, rgb16[i], true);
        pPos += 2;
    }

    return u8;
}
