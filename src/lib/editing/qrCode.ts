// ── Pure TypeScript Scannable QR Code Matrix Encoder (Byte Mode, ECC Level L, Versions 1–10) ──
// Zero external dependencies. Produces standards-compliant ISO/IEC 18004 QR matrices
// suitable for recipe sharing cards and desktop-to-Android LAN sync pairing.

export interface QrMatrix {
    version: number;
    size: number;
    modules: boolean[][];
}

// Capacity (data codewords) & EC codewords per block for Level L, Versions 1..10
// Format: [version, totalCodewords, ecPerBlock, numBlocksGroup1, dataPerBlockG1, numBlocksGroup2, dataPerBlockG2]
const VERSION_TABLE: Array<[number, number, number, number, number, number, number]> = [
    [1, 26, 7, 1, 19, 0, 0],
    [2, 44, 10, 1, 34, 0, 0],
    [3, 70, 15, 1, 55, 0, 0],
    [4, 100, 20, 1, 80, 0, 0],
    [5, 134, 26, 1, 108, 0, 0],
    [6, 172, 18, 2, 68, 0, 0],
    [7, 196, 20, 2, 78, 0, 0],
    [8, 242, 24, 2, 97, 0, 0],
    [9, 292, 30, 2, 116, 0, 0],
    [10, 346, 18, 2, 68, 2, 69],
];

const ALIGNMENT_CENTERS: Record<number, number[]> = {
    1: [],
    2: [6, 18],
    3: [6, 22],
    4: [6, 26],
    5: [6, 30],
    6: [6, 34],
    7: [6, 22, 38],
    8: [6, 24, 42],
    9: [6, 26, 46],
    10: [6, 28, 50],
};

// GF(256) log/exp tables with primitive polynomial 0x11d
const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
    let x = 1;
    for (let i = 0; i < 255; i++) {
        GF_EXP[i] = x;
        GF_LOG[x] = i;
        x <<= 1;
        if (x & 0x100) x ^= 0x11d;
    }
    for (let i = 255; i < 512; i++) {
        GF_EXP[i] = GF_EXP[i - 255];
    }
})();

function gfMul(a: number, b: number): number {
    if (a === 0 || b === 0) return 0;
    return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGeneratorPoly(degree: number): Uint8Array {
    let poly = new Uint8Array([1]);
    for (let i = 0; i < degree; i++) {
        const next = new Uint8Array(poly.length + 1);
        const factor = GF_EXP[i];
        for (let j = 0; j < poly.length; j++) {
            next[j] ^= poly[j];
            next[j + 1] ^= gfMul(poly[j], factor);
        }
        poly = next;
    }
    return poly;
}

function rsComputeRemainder(data: Uint8Array, ecCount: number): Uint8Array {
    const gen = rsGeneratorPoly(ecCount);
    const res = new Uint8Array(ecCount);
    for (let i = 0; i < data.length; i++) {
        const factor = data[i] ^ res[0];
        res.copyWithin(0, 1);
        res[ecCount - 1] = 0;
        if (factor !== 0) {
            for (let j = 0; j < ecCount; j++) {
                res[j] ^= gfMul(gen[j + 1], factor);
            }
        }
    }
    return res;
}

function computeFormatBits(maskPattern: number): number {
    // ECC Level L = 01 (bits 4..3), maskPattern = 0..7 (bits 2..0)
    const data = (0b01 << 3) | (maskPattern & 0b111);
    let rem = data;
    for (let i = 0; i < 10; i++) {
        rem = (rem << 1) ^ (((rem >> 9) & 1) * 0x537);
    }
    return ((data << 10) | rem) ^ 0x5412;
}

function computeVersionBits(version: number): number {
    let rem = version;
    for (let i = 0; i < 12; i++) {
        rem = (rem << 1) ^ (((rem >> 11) & 1) * 0x1f25);
    }
    return (version << 12) | rem;
}

/**
 * Encode arbitrary UTF-8 text (up to ~270 bytes) into a standards-compliant QR matrix.
 */
export function generateQrMatrix(text: string): QrMatrix {
    const bytes = new TextEncoder().encode(text);

    // Pick smallest version that fits byte-mode header + length + bytes
    let spec = VERSION_TABLE[VERSION_TABLE.length - 1];
    for (const row of VERSION_TABLE) {
        const version = row[0];
        const totalDataBytes = row[3] * row[4] + row[5] * row[6];
        const charCountBits = version <= 9 ? 8 : 16;
        const neededBits = 4 + charCountBits + bytes.length * 8;
        if (neededBits <= totalDataBytes * 8) {
            spec = row;
            break;
        }
    }

    const [version, , ecPerBlock, g1Blocks, g1Data, g2Blocks, g2Data] = spec;
    const totalDataBytes = g1Blocks * g1Data + g2Blocks * g2Data;
    const charCountBits = version <= 9 ? 8 : 16;

    // Truncate cleanly if payload exceeds Version 10 capacity
    const maxPayloadBytes = Math.floor((totalDataBytes * 8 - 4 - charCountBits) / 8);
    const payload = bytes.length > maxPayloadBytes ? bytes.slice(0, maxPayloadBytes) : bytes;

    // Bit buffer
    const bits: number[] = [];
    const pushBits = (val: number, len: number) => {
        for (let i = len - 1; i >= 0; i--) bits.push((val >> i) & 1);
    };

    pushBits(0b0100, 4); // Byte mode indicator
    pushBits(payload.length, charCountBits);
    for (const b of payload) pushBits(b, 8);

    // Terminator + pad to byte boundary
    const maxBits = totalDataBytes * 8;
    const term = Math.min(4, maxBits - bits.length);
    for (let i = 0; i < term; i++) bits.push(0);
    while (bits.length % 8 !== 0) bits.push(0);

    const dataCodewords = new Uint8Array(totalDataBytes);
    for (let i = 0; i < bits.length / 8; i++) {
        let byte = 0;
        for (let j = 0; j < 8; j++) byte = (byte << 1) | bits[i * 8 + j];
        dataCodewords[i] = byte;
    }

    const padBytes = [0xec, 0x11];
    let padIdx = 0;
    for (let i = bits.length / 8; i < totalDataBytes; i++) {
        dataCodewords[i] = padBytes[padIdx++ % 2];
    }

    // Split into blocks & compute Reed-Solomon EC codewords
    const dataBlocks: Uint8Array[] = [];
    const ecBlocks: Uint8Array[] = [];
    let offset = 0;
    for (let b = 0; b < g1Blocks; b++) {
        const block = dataCodewords.slice(offset, offset + g1Data);
        offset += g1Data;
        dataBlocks.push(block);
        ecBlocks.push(rsComputeRemainder(block, ecPerBlock));
    }
    for (let b = 0; b < g2Blocks; b++) {
        const block = dataCodewords.slice(offset, offset + g2Data);
        offset += g2Data;
        dataBlocks.push(block);
        ecBlocks.push(rsComputeRemainder(block, ecPerBlock));
    }

    // Interleave codewords
    const finalBytes: number[] = [];
    const maxDataLen = Math.max(g1Data, g2Data);
    for (let i = 0; i < maxDataLen; i++) {
        for (const blk of dataBlocks) {
            if (i < blk.length) finalBytes.push(blk[i]);
        }
    }
    for (let i = 0; i < ecPerBlock; i++) {
        for (const ec of ecBlocks) {
            finalBytes.push(ec[i]);
        }
    }

    // Build matrix
    const size = version * 4 + 17;
    const modules: boolean[][] = Array.from({ length: size }, () => Array<boolean>(size).fill(false));
    const isFunction: boolean[][] = Array.from({ length: size }, () => Array<boolean>(size).fill(false));

    const setFunc = (r: number, c: number, dark: boolean) => {
        if (r < 0 || c < 0 || r >= size || c >= size) return;
        modules[r][c] = dark;
        isFunction[r][c] = true;
    };

    const drawFinder = (top: number, left: number) => {
        for (let dr = -1; dr <= 7; dr++) {
            for (let dc = -1; dc <= 7; dc++) {
                const r = top + dr;
                const c = left + dc;
                if (r < 0 || c < 0 || r >= size || c >= size) continue;
                const inOuter = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6;
                const isBorder = dr === 0 || dr === 6 || dc === 0 || dc === 6;
                const isCenter = dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4;
                setFunc(r, c, inOuter && (isBorder || isCenter));
            }
        }
    };

    drawFinder(0, 0);
    drawFinder(0, size - 7);
    drawFinder(size - 7, 0);

    // Timing patterns
    for (let i = 8; i < size - 8; i++) {
        setFunc(6, i, i % 2 === 0);
        setFunc(i, 6, i % 2 === 0);
    }

    // Alignment patterns
    const centers = ALIGNMENT_CENTERS[version] ?? [];
    for (const r of centers) {
        for (const c of centers) {
            if (
                (r <= 8 && c <= 8) ||
                (r <= 8 && c >= size - 9) ||
                (r >= size - 9 && c <= 8)
            ) {
                continue;
            }
            for (let dr = -2; dr <= 2; dr++) {
                for (let dc = -2; dc <= 2; dc++) {
                    const dist = Math.max(Math.abs(dr), Math.abs(dc));
                    setFunc(r + dr, c + dc, dist !== 1);
                }
            }
        }
    }

    // Reserve format areas + dark module
    for (let i = 0; i <= 8; i++) {
        if (!isFunction[8][i]) setFunc(8, i, false);
        if (!isFunction[i][8]) setFunc(i, 8, false);
    }
    for (let i = size - 8; i < size; i++) {
        if (!isFunction[8][i]) setFunc(8, i, false);
        if (!isFunction[i][8]) setFunc(i, 8, false);
    }
    setFunc(size - 8, 8, true);

    // Version info for v7+
    if (version >= 7) {
        const vBits = computeVersionBits(version);
        for (let i = 0; i < 18; i++) {
            const bit = ((vBits >> i) & 1) === 1;
            const r = Math.floor(i / 3);
            const c = size - 11 + (i % 3);
            setFunc(r, c, bit);
            setFunc(c, r, bit);
        }
    }

    // Place data bits in zigzag columns
    const allBits: boolean[] = [];
    for (const byte of finalBytes) {
        for (let b = 7; b >= 0; b--) allBits.push(((byte >> b) & 1) === 1);
    }

    let bitIdx = 0;
    let upward = true;
    for (let col = size - 1; col >= 1; col -= 2) {
        if (col === 6) col--;
        for (let step = 0; step < size; step++) {
            const row = upward ? size - 1 - step : step;
            for (let dx = 0; dx < 2; dx++) {
                const c = col - dx;
                if (!isFunction[row][c]) {
                    modules[row][c] = bitIdx < allBits.length ? allBits[bitIdx++] : false;
                }
            }
        }
        upward = !upward;
    }

    // Apply mask pattern 0 ((row + col) % 2 === 0) and write format info
    const maskPattern = 0;
    for (let r = 0; r < size; r++) {
        for (let c = 0; c < size; c++) {
            if (!isFunction[r][c] && (r + c) % 2 === 0) {
                modules[r][c] = !modules[r][c];
            }
        }
    }

    const fmt = computeFormatBits(maskPattern);
    // Horizontal & vertical format strips
    const fmtCoordsA: Array<[number, number]> = [
        [8, 0], [8, 1], [8, 2], [8, 3], [8, 4], [8, 5], [8, 7], [8, 8],
        [7, 8], [5, 8], [4, 8], [3, 8], [2, 8], [1, 8], [0, 8],
    ];
    for (let i = 0; i < 15; i++) {
        const bit = ((fmt >> (14 - i)) & 1) === 1;
        const [rA, cA] = fmtCoordsA[i];
        modules[rA][cA] = bit;

        if (i < 7) {
            modules[size - 1 - i][8] = bit;
        } else {
            modules[8][size - 15 + i] = bit;
        }
    }

    return { version, size, modules };
}

/**
 * Render a QR matrix into a crisp standalone SVG data string.
 */
export function renderQrSvg(
    text: string,
    opts: { fg?: string; bg?: string; quietZone?: number; sizePx?: number } = {}
): string {
    const qr = generateQrMatrix(text);
    const qz = opts.quietZone ?? 3;
    const fg = opts.fg ?? '#111114';
    const bg = opts.bg ?? '#ffffff';
    const dim = qr.size + qz * 2;
    const px = opts.sizePx ?? 180;

    let path = '';
    for (let r = 0; r < qr.size; r++) {
        for (let c = 0; c < qr.size; c++) {
            if (qr.modules[r][c]) {
                path += `M${c + qz},${r + qz}h1v1h-1z`;
            }
        }
    }

    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${dim} ${dim}" width="${px}" height="${px}" style="width:100%;height:100%;display:block;" shape-rendering="crispEdges"><rect width="${dim}" height="${dim}" fill="${bg}"/><path d="${path}" fill="${fg}"/></svg>`;
}
