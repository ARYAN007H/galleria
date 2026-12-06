// ── IPC bootstrap ──
// Conditional Tauri API — real APIs in Tauri, mocks in the browser.
// This is the only module that touches the runtime; every other store module
// goes through `invoke`.

import { isTauri, mockInvoke, mockConvertFileSrc, mockOpen, mockMessage } from '../tauriMock'
import { safeConvertFileSource } from '../thumbLoader'
import type { Photo } from './library'

let invoke: <T>(cmd: string, args?: any) => Promise<T>
let convertFileSrc: (path: string) => string
let open: (options?: any) => Promise<string | string[] | null>
let message: (msg: string, options?: any) => Promise<void>

if (isTauri) {
    // Dynamic import for Tauri runtime
    const tauriCore = await import('@tauri-apps/api/core')
    const tauriDialog = await import('@tauri-apps/plugin-dialog')
    invoke = tauriCore.invoke
    convertFileSrc = tauriCore.convertFileSrc
    open = tauriDialog.open as any
    message = tauriDialog.message as any
} else {
    invoke = mockInvoke
    convertFileSrc = mockConvertFileSrc
    open = mockOpen as any
    message = mockMessage
}

/** Direct command access for components and engine helpers. */
export async function invokeCommand<T>(cmd: string, args?: any): Promise<T> {
    return invoke<T>(cmd, args)
}

/** Asset-protocol URL for a file path (leaves blob:, data:, http(s):, asset:, tauri: intact). */
export function convertFileSource(path: string): string {
    return safeConvertFileSource(path, convertFileSrc)
}

/** Instant photo source — the asset protocol serves the original file directly. */
export function getPhotoSrc(photo: Photo): string {
    return convertFileSource(photo.path)
}

/** Cached thumbnail path for a source photo. */
export async function getThumbnail(photoPath: string): Promise<string> {
    try {
        return await invoke<string>('get_thumbnail_path', { sourcePath: photoPath })
    } catch (err) {
        console.error('Failed to get thumbnail:', err)
        return ''
    }
}

/**
 * Batched thumbnail path resolver for smooth 60-120fps gallery scrolling on Windows/macOS/Linux.
 * Resolves up to 32 source paths in a single Tauri IPC round-trip (instant disk-cache hits first).
 */
export async function getThumbnailsBatch(photoPaths: string[]): Promise<Record<string, string>> {
    if (!photoPaths.length) return {}
    if (!isTauri) {
        const out: Record<string, string> = {}
        for (const p of photoPaths) out[p] = p
        return out
    }
    try {
        const pairs = await invoke<Array<[string, string]>>('get_thumbnail_paths_batch', {
            sourcePaths: photoPaths,
        })
        const out: Record<string, string> = {}
        if (Array.isArray(pairs)) {
            for (const [src, thumb] of pairs) {
                if (src && thumb) out[src] = thumb
            }
        }
        return out
    } catch {
        // Graceful fallback if older backend lacks batch command
        const out: Record<string, string> = {}
        await Promise.all(
            photoPaths.map(async (p) => {
                const thumb = await getThumbnail(p)
                if (thumb) out[p] = thumb
            }),
        )
        return out
    }
}

export async function showMessageBox(msg: string, options?: any): Promise<void> {
    await message(msg, options)
}

export { isTauri }

export async function pickDirectory(title: string): Promise<string | null> {
    const selected = await open({ directory: true, multiple: false, title })
    if (!selected) return null
    return typeof selected === 'string' ? selected : selected[0]
}

export async function pickFile(
    title: string,
    filters?: Array<{ name: string; extensions: string[] }>,
): Promise<string | null> {
    const selected = await open({ directory: false, multiple: false, title, filters })
    if (!selected) return null
    return typeof selected === 'string' ? selected : selected[0]
}

export async function pickMediaFiles(title = 'Select photos or videos to import'): Promise<string[]> {
    const selected = await open({
        directory: false,
        multiple: true,
        title,
        filters: [
            {
                name: 'Photos & Videos',
                extensions: [
                    'jpg', 'jpeg', 'png', 'webp', 'avif', 'heic', 'heif', 'tif', 'tiff', 'bmp', 'gif',
                    'dng', 'cr2', 'cr3', 'nef', 'arw', 'raf', 'orf', 'rw2',
                    'mp4', 'mov', 'webm', 'mkv',
                ],
            },
        ],
    })
    if (!selected) return []
    return Array.isArray(selected) ? selected : [selected]
}

export async function pickSaveFile(
    title: string,
    defaultPath: string,
    filters?: Array<{ name: string; extensions: string[] }>,
): Promise<string | null> {
    if (!isTauri) return null
    const { save } = await import('@tauri-apps/plugin-dialog')
    const chosen = await save({ title, defaultPath, filters })
    return typeof chosen === 'string' && chosen.trim() ? chosen : null
}
