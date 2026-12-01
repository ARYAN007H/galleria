// ── Image Processor (LightCraft v0.21 Bridge) ──
// Supports zero-base64 `GLRF` binary preview IPC on Tauri desktop, fast direct
// Uint8ClampedArray rendering in Browser Studio mode, and single-flight coalescing.

import { invokeCommand, convertFileSource } from '../store';
import { isTauriEnvironment } from '../tauriMock';
import { toDevelopSettings, autoPatchToState, type DevelopSettings } from './developSettings';
import type { AdjustmentState } from './adjustments';

interface ProcessResult {
    previewPath: string;
    width: number;
    height: number;
    pixelsB64: string | null;
    rgba?: Uint8ClampedArray | null;
    histogram: HistogramData | null;
}

export interface LoadSourceResult {
    width: number;
    height: number;
    nativeWidth: number;
    nativeHeight: number;
    raw: boolean;
    engineVersion?: string;
}

export interface HistogramData {
    r: number[];
    g: number[];
    b: number[];
    l: number[];
    hdrHeadroomPct?: number;
}

export interface ProcessOptions {
    draft?: boolean;
    applyCrop?: boolean;
}

export interface ExportImageOptions {
    format: 'jpeg' | 'png' | 'webp' | 'tiff' | 'avif';
    quality: number;
    maxLongEdge: number;
    bitDepth?: 8 | 16;
    hdr?: boolean;
}

let isProcessing = false;
let pendingRequest: {
    path: string;
    settings: DevelopSettings;
    maxEdge?: number;
    opts: ProcessOptions;
    resolve: (v: { imageData: ImageData | null; histogram: HistogramData | null }) => void;
    reject: (e: unknown) => void;
} | null = null;

let requestVersion = 0;

export async function loadEditorSource(imagePath: string): Promise<LoadSourceResult | null> {
    try {
        return await invokeCommand<LoadSourceResult>('load_editor_source', { imagePath, path: imagePath });
    } catch (err) {
        console.error('Failed to load editor source:', err);
        return null;
    }
}

export async function unloadEditorSource(): Promise<void> {
    try {
        await invokeCommand('unload_editor_source');
    } catch (err) {
        console.error('Failed to unload editor source:', err);
    }
}

export async function autoEnhance(
    imagePath: string,
    adjustments: AdjustmentState,
): Promise<Partial<AdjustmentState> | null> {
    try {
        const patch = await invokeCommand<{
            light?: Record<string, number>;
            color?: Record<string, number>;
            wb?: { mode?: string; temp?: number; tint?: number };
        }>('auto_enhance', {
            imagePath,
            settings: toDevelopSettings(adjustments),
        });
        return patch ? autoPatchToState(patch) : null;
    } catch (err) {
        console.error('Auto enhance failed:', err);
        return null;
    }
}

export async function exportImage(
    imagePath: string,
    adjustments: AdjustmentState,
    options: ExportImageOptions,
    outputPath: string,
): Promise<void> {
    await invokeCommand('export_image', {
        imagePath,
        settings: toDevelopSettings(adjustments),
        options,
        outputPath,
        req: {
            source_path: imagePath,
            dest_path: outputPath,
            settings: toDevelopSettings(adjustments),
            format: options.format,
            quality: options.quality,
            max_edge: options.maxLongEdge > 0 ? options.maxLongEdge : null,
            bit_depth: options.bitDepth ?? 8,
            hdr: options.hdr ?? false,
        },
    });
}

export async function writeXmpSidecar(photoPath: string, adjustments: AdjustmentState): Promise<string | null> {
    try {
        return await invokeCommand<string>('write_xmp_sidecar', {
            photoPath,
            photo_path: photoPath,
            settings: toDevelopSettings(adjustments),
        });
    } catch (err) {
        console.error('XMP export failed:', err);
        return null;
    }
}

/** Decode a `GLRF` binary frame (4B magic + 4B LE width + 4B LE height + 4B LE flags + RGBA8). */
function decodeGlrfBinaryFrame(buffer: ArrayBuffer): ImageData | null {
    const HEADER_BYTES = 16;
    if (buffer.byteLength < HEADER_BYTES) return null;
    const view = new DataView(buffer);
    // 'GLRF' = 0x47, 0x4C, 0x52, 0x46
    if (
        view.getUint8(0) !== 0x47 ||
        view.getUint8(1) !== 0x4c ||
        view.getUint8(2) !== 0x52 ||
        view.getUint8(3) !== 0x46
    ) {
        return null;
    }
    const width = view.getUint32(4, true);
    const height = view.getUint32(8, true);
    // Byte 12..16 holds flags (bit0 = HDR); pixels start at byte 16.
    const rgba = new Uint8ClampedArray(buffer, HEADER_BYTES);
    if (rgba.length !== width * height * 4) return null;
    return new ImageData(new Uint8ClampedArray(rgba), width, height);
}

async function base64ToImageData(b64: string, width: number, height: number): Promise<ImageData | null> {
    try {
        const resp = await fetch(`data:application/octet-stream;base64,${b64}`);
        const buf = new Uint8ClampedArray(await resp.arrayBuffer());
        if (buf.length !== width * height * 4) return null;
        return new ImageData(buf, width, height);
    } catch (err) {
        console.error('Failed to decode base64 pixels:', err);
        return null;
    }
}

async function loadPreviewFile(previewPath: string): Promise<ImageData | null> {
    return new Promise((resolve) => {
        const img = new Image();
        img.onload = () => {
            const canvas = document.createElement('canvas');
            canvas.width = img.naturalWidth;
            canvas.height = img.naturalHeight;
            const ctx = canvas.getContext('2d')!;
            ctx.drawImage(img, 0, 0);
            resolve(ctx.getImageData(0, 0, canvas.width, canvas.height));
        };
        img.onerror = () => resolve(null);
        const mapped = convertFileSource(previewPath);
        img.src = mapped.startsWith('data:') ? mapped : mapped + '?t=' + Date.now();
    });
}

async function executeProcess(
    path: string,
    settings: DevelopSettings,
    maxEdge: number | undefined,
    opts: ProcessOptions,
): Promise<{ imageData: ImageData | null; histogram: HistogramData | null }> {
    try {
        // On Tauri desktop, attempt zero-base64 binary GLRF preview IPC first
        if (isTauriEnvironment() && opts.applyCrop !== false) {
            try {
                const raw = await invokeCommand<ArrayBuffer>('process_image_binary', {
                    imagePath: path,
                    settings,
                    draft: opts.draft === true,
                    maxPreviewEdge: maxEdge ?? null,
                    applyCrop: opts.applyCrop !== false,
                });
                if (raw instanceof ArrayBuffer) {
                    const imgData = decodeGlrfBinaryFrame(raw);
                    if (imgData) {
                        return { imageData: imgData, histogram: computeHistogram(imgData) };
                    }
                }
            } catch {
                // Fall back seamlessly to standard process_image command
            }
        }

        const result = await invokeCommand<ProcessResult>('process_image', {
            imagePath: path,
            settings,
            draft: opts.draft === true,
            maxPreviewEdge: maxEdge ?? null,
            applyCrop: opts.applyCrop !== false,
        });

        if (!result || result.width === 0) return { imageData: null, histogram: null };

        if (result.rgba && result.rgba.length === result.width * result.height * 4) {
            const imageData = new ImageData(new Uint8ClampedArray(result.rgba), result.width, result.height);
            return { imageData, histogram: result.histogram ?? computeHistogram(imageData) };
        }

        if (result.pixelsB64 && result.pixelsB64.length > 0) {
            const imageData = await base64ToImageData(result.pixelsB64, result.width, result.height);
            return { imageData, histogram: result.histogram ?? (imageData ? computeHistogram(imageData) : null) };
        }

        if (result.previewPath) {
            const imageData = await loadPreviewFile(result.previewPath);
            return { imageData, histogram: result.histogram ?? (imageData ? computeHistogram(imageData) : null) };
        }
    } catch (err) {
        console.error('Image processing failed:', err);
    }
    return { imageData: null, histogram: null };
}

export function processImage(
    path: string,
    adjustments: AdjustmentState,
    preview = true,
    maxPreviewEdge?: number,
    opts: ProcessOptions = {},
): Promise<{ imageData: ImageData | null; histogram: HistogramData | null }> {
    const version = ++requestVersion;
    const settings = toDevelopSettings(adjustments);
    const edge = preview ? maxPreviewEdge : 2816;

    return new Promise((resolve, reject) => {
        if (isProcessing) {
            if (pendingRequest) {
                pendingRequest.resolve({ imageData: null, histogram: null });
            }
            pendingRequest = { path, settings, maxEdge: edge, opts, resolve, reject };
            return;
        }
        runProcess(path, settings, edge, opts, version, resolve, reject);
    });
}

async function runProcess(
    path: string,
    settings: DevelopSettings,
    maxEdge: number | undefined,
    opts: ProcessOptions,
    version: number,
    resolve: (v: { imageData: ImageData | null; histogram: HistogramData | null }) => void,
    reject: (e: unknown) => void,
): Promise<void> {
    isProcessing = true;
    try {
        const result = await executeProcess(path, settings, maxEdge, opts);
        if (version < requestVersion && pendingRequest) {
            resolve({ imageData: null, histogram: null });
        } else {
            resolve(result);
        }
    } catch (err) {
        reject(err);
    } finally {
        isProcessing = false;
        if (pendingRequest) {
            const req = pendingRequest;
            pendingRequest = null;
            const nextVersion = ++requestVersion;
            queueMicrotask(() => {
                runProcess(req.path, req.settings, req.maxEdge, req.opts, nextVersion, req.resolve, req.reject);
            });
        }
    }
}

export async function processImageFull(
    path: string,
    adjustments: AdjustmentState,
): Promise<{ imageData: ImageData | null; histogram: HistogramData | null }> {
    return executeProcess(path, toDevelopSettings(adjustments), 2816, {});
}

export function computeHistogram(imageData: ImageData): HistogramData {
    const data = imageData.data;
    const r = new Uint32Array(256);
    const g = new Uint32Array(256);
    const b = new Uint32Array(256);
    const l = new Uint32Array(256);
    let bright = 0;
    const total = Math.max(1, data.length / 4);

    for (let i = 0; i < data.length; i += 4) {
        r[data[i]]++;
        g[data[i + 1]]++;
        b[data[i + 2]]++;
        const lum = (0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2] + 0.5) | 0;
        l[Math.min(lum, 255)]++;
        if (lum >= 245) bright++;
    }

    return {
        r: Array.from(r),
        g: Array.from(g),
        b: Array.from(b),
        l: Array.from(l),
        hdrHeadroomPct: Number(((bright / total) * 100).toFixed(2)),
    };
}
