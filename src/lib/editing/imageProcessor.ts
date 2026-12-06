// ── Image Processor (LightCraft v0.21 Bridge) ──
// Supports zero-base64 `GLRF` binary preview IPC on Tauri desktop, fast direct
// Uint8ClampedArray rendering in Browser Studio mode, and single-flight coalescing.

import { invokeCommand, convertFileSource } from '../store';
import { isTauriEnvironment } from '../tauriMock';
import { isDirectBrowserUrl } from '../thumbLoader';
import { toDevelopSettings, autoPatchToState, type DevelopSettings } from './developSettings';
import { renderBrowserDevelop } from './browserEngine';
import type { AdjustmentState } from './adjustments';
import type { ExportColorSpace } from './exportFormats';
import { resolveCubeLutById } from './cubeLut';
import { serializeXmpSidecar } from './xmpSidecar';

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
    colorSpace?: ExportColorSpace;
    writeXmp?: boolean;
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

// Cached decoded HTMLImageElement for instant JS fallback rendering (bounded to 4 to keep desktop RAM low)
const fallbackImageCache = new Map<string, HTMLImageElement>();
const FALLBACK_CACHE_MAX = 4;

function loadHtmlImageForFallback(rawPath: string): Promise<HTMLImageElement | null> {
    if (typeof document === 'undefined' || !rawPath) return Promise.resolve(null);
    const url = convertFileSource(rawPath);
    const cached = fallbackImageCache.get(url);
    if (cached && cached.complete && cached.naturalWidth > 0) {
        return Promise.resolve(cached);
    }

    const attempt = (useCors: boolean) =>
        new Promise<HTMLImageElement | null>((resolve) => {
            const img = new Image();
            if (useCors) img.crossOrigin = 'anonymous';
            img.onload = () => {
                if (img.naturalWidth > 0) {
                    if (fallbackImageCache.size >= FALLBACK_CACHE_MAX) {
                        const firstKey = fallbackImageCache.keys().next().value;
                        if (firstKey) fallbackImageCache.delete(firstKey);
                    }
                    fallbackImageCache.set(url, img);
                    resolve(img);
                } else {
                    resolve(null);
                }
            };
            img.onerror = () => resolve(null);
            img.src = url;
        });

    const isBlobOrData = url.startsWith('blob:') || url.startsWith('data:');
    return attempt(!isBlobOrData).then((img) => (img ? img : !isBlobOrData ? attempt(false) : null));
}

async function renderFallbackBrowserPipeline(
    rawPath: string,
    settings: DevelopSettings,
    maxEdge: number | undefined,
    opts: ProcessOptions,
): Promise<{ imageData: ImageData | null; histogram: HistogramData | null }> {
    const img = await loadHtmlImageForFallback(rawPath);
    if (!img) return { imageData: null, histogram: null };

    try {
        const effectiveSettings: DevelopSettings =
            opts.applyCrop === false
                ? {
                      ...settings,
                      crop: {
                          geometry: { rect: { x0: 0, y0: 0, x1: 1, y1: 1 }, angle: 0 },
                          flip_h: false,
                          flip_v: false,
                      },
                  }
                : settings;

        const rendered = renderBrowserDevelop(
            img,
            effectiveSettings,
            opts.draft === true,
            maxEdge ?? (opts.draft ? 900 : 1600),
        );
        const imageData = new ImageData(new Uint8ClampedArray(rendered.rgba), rendered.width, rendered.height);
        return { imageData, histogram: computeHistogram(imageData) };
    } catch (err) {
        console.error('Fallback browser develop failed:', err);
        return { imageData: null, histogram: null };
    }
}

export async function loadEditorSource(imagePath: string): Promise<LoadSourceResult | null> {
    if (isDirectBrowserUrl(imagePath)) {
        const img = await loadHtmlImageForFallback(imagePath);
        if (!img) return null;
        return {
            width: img.naturalWidth,
            height: img.naturalHeight,
            nativeWidth: img.naturalWidth,
            nativeHeight: img.naturalHeight,
            raw: false,
            engineVersion: 'lightcraft-web-0.21',
        };
    }
    try {
        return await invokeCommand<LoadSourceResult>('load_editor_source', { imagePath, path: imagePath });
    } catch (err) {
        console.warn('Rust load_editor_source unavailable, using browser fallback:', err);
        const img = await loadHtmlImageForFallback(imagePath);
        if (!img) return null;
        return {
            width: img.naturalWidth,
            height: img.naturalHeight,
            nativeWidth: img.naturalWidth,
            nativeHeight: img.naturalHeight,
            raw: false,
            engineVersion: 'lightcraft-web-0.21',
        };
    }
}

export async function unloadEditorSource(): Promise<void> {
    fallbackImageCache.clear();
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

/**
 * Render a clean (no soft-proof/gamut/clipping) browser-mode frame at the requested export resolution.
 * `maxLongEdge === 0` renders at native source resolution.
 */
export async function renderBrowserExportFrame(
    rawPath: string,
    adjustments: AdjustmentState,
    maxLongEdge: number,
): Promise<{ rgba: Uint8ClampedArray; width: number; height: number } | null> {
    const img = await loadHtmlImageForFallback(rawPath);
    if (!img) return null;
    const edge = maxLongEdge > 0 ? maxLongEdge : Math.max(img.naturalWidth, img.naturalHeight, 1);
    return renderBrowserDevelop(img, adjustments, false, edge);
}

export async function exportImage(
    imagePath: string,
    adjustments: AdjustmentState,
    options: ExportImageOptions,
    outputPath: string,
): Promise<void> {
    const devSettings = toDevelopSettings(adjustments);
    if (adjustments.lutId && devSettings.lut) {
        const resolved = resolveCubeLutById(adjustments.lutId);
        // Attach full table payload only for custom imported .cube LUTs (built-ins run procedurally in Rust)
        if (resolved && resolved.id.startsWith('custom-')) {
            devSettings.lut = {
                id: resolved.id,
                strength: adjustments.lutStrength ?? 100,
                size: resolved.size,
                domain_min: resolved.domainMin,
                domain_max: resolved.domainMax,
                data: Array.from(resolved.data),
            };
        }
    }

    await invokeCommand('export_image', {
        imagePath,
        settings: devSettings,
        options,
        outputPath,
        req: {
            source_path: imagePath,
            dest_path: outputPath,
            settings: devSettings,
            format: options.format,
            quality: options.quality,
            max_edge: options.maxLongEdge > 0 ? options.maxLongEdge : null,
            bit_depth: options.bitDepth ?? 8,
            hdr: options.hdr ?? false,
            color_space: options.colorSpace ?? 'srgb',
        },
    });
}

export async function writeXmpSidecar(
    photoPath: string,
    adjustments: AdjustmentState,
    meta?: { rating?: number; flag?: 'pick' | 'reject' | 'none'; filename?: string }
): Promise<string | null> {
    if (!isTauriEnvironment()) {
        const xml = serializeXmpSidecar(adjustments, {
            rating: meta?.rating,
            flag: meta?.flag,
        });
        if (typeof document !== 'undefined') {
            const stem = (meta?.filename || photoPath.split('/').pop() || 'photograph').replace(/\.[^.]+$/, '');
            const blob = new Blob([xml], { type: 'application/rdf+xml;charset=utf-8' });
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = `${stem}.xmp`;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(url), 2500);
        }
        return xml;
    }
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

/** Pure JS base64 decoding (never relies on `fetch('data:...')`, immune to strict CSP). */
function base64ToImageData(b64: string, width: number, height: number): ImageData | null {
    try {
        const binary = atob(b64);
        const expected = width * height * 4;
        if (binary.length !== expected) return null;
        const buf = new Uint8ClampedArray(expected);
        for (let i = 0; i < expected; i++) {
            buf[i] = binary.charCodeAt(i);
        }
        return new ImageData(buf, width, height);
    } catch (err) {
        console.error('Failed to decode base64 pixels:', err);
        return null;
    }
}

async function loadPreviewFile(previewPath: string): Promise<ImageData | null> {
    const mapped = convertFileSource(previewPath);
    if (!mapped) return null;
    const isBlobOrData = mapped.startsWith('blob:') || mapped.startsWith('data:');
    const srcUrl = isBlobOrData ? mapped : mapped + '?t=' + Date.now();

    const attempt = (withCors: boolean): Promise<ImageData | null> =>
        new Promise((resolve) => {
            const img = new Image();
            if (withCors) img.crossOrigin = 'anonymous';
            img.onload = () => {
                try {
                    const canvas = document.createElement('canvas');
                    canvas.width = img.naturalWidth;
                    canvas.height = img.naturalHeight;
                    const ctx = canvas.getContext('2d', { willReadFrequently: true });
                    if (!ctx) return resolve(null);
                    ctx.drawImage(img, 0, 0);
                    const data = ctx.getImageData(0, 0, canvas.width, canvas.height);
                    canvas.width = 0;
                    canvas.height = 0;
                    resolve(data);
                } catch {
                    resolve(null);
                }
            };
            img.onerror = () => resolve(null);
            img.src = srcUrl;
        });

    const first = await attempt(!isBlobOrData);
    return first ?? (!isBlobOrData ? attempt(false) : null);
}

async function executeProcess(
    path: string,
    settings: DevelopSettings,
    maxEdge: number | undefined,
    opts: ProcessOptions,
): Promise<{ imageData: ImageData | null; histogram: HistogramData | null }> {
    // Imported browser/blob/data URLs cannot be read from disk by Rust — render directly in JS engine!
    if (isDirectBrowserUrl(path)) {
        return renderFallbackBrowserPipeline(path, settings, maxEdge, opts);
    }

    try {
        // On Tauri desktop, attempt zero-base64 binary GLRF preview IPC first
        // (supports both applyCrop: true and applyCrop: false so Crop tab shares identical color science)
        if (isTauriEnvironment()) {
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

        if (result && result.width > 0 && result.height > 0) {
            if (result.rgba && result.rgba.length === result.width * result.height * 4) {
                const imageData = new ImageData(new Uint8ClampedArray(result.rgba), result.width, result.height);
                return { imageData, histogram: result.histogram ?? computeHistogram(imageData) };
            }

            if (result.pixelsB64 && result.pixelsB64.length > 0) {
                const imageData = base64ToImageData(result.pixelsB64, result.width, result.height);
                if (imageData) {
                    return { imageData, histogram: result.histogram ?? computeHistogram(imageData) };
                }
            }

            if (result.previewPath) {
                const imageData = await loadPreviewFile(result.previewPath);
                if (imageData) {
                    return { imageData, histogram: result.histogram ?? computeHistogram(imageData) };
                }
            }
        }
    } catch (err) {
        console.warn('Native Darkroom process failed, falling back to browser develop engine:', err);
    }

    // Guaranteed fallback so Darkroom never shows a blank canvas
    return renderFallbackBrowserPipeline(path, settings, maxEdge, opts);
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
    const edge = maxPreviewEdge ?? (preview ? 900 : 1600);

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
