// ── Pure Local Library Import & Responsive Layout Helpers ──
// Pure TypeScript functions decoupled from DOM/Svelte so they can be
// fast unit-tested via `node:test`.

import { isDangerousExtension } from '../security/sanitize';

export interface LocalFileDescriptor {
    name: string;
    type: string;
    size: number;
    lastModified: number;
    webkitRelativePath?: string;
}

const IMAGE_EXTENSIONS = new Set([
    'jpg', 'jpeg', 'png', 'webp', 'avif', 'gif', 'heic', 'heif', 'bmp', 'tif', 'tiff',
]);

const VIDEO_EXTENSIONS = new Set([
    'mp4', 'mov', 'webm', 'm4v', 'mkv', 'avi',
]);

/** Determine whether a selected file is a supported raster photo or video (explicitly blocks SVG/scripts). */
export function detectMediaType(filename: string, mimeType = ''): 'photo' | 'video' | null {
    if (isDangerousExtension(filename)) return null;

    const mime = mimeType.toLowerCase().trim();
    if (mime.includes('svg') || mime.includes('html') || mime.includes('xml') || mime.includes('script')) {
        return null;
    }

    const ext = filename.split('.').pop()?.toLowerCase() ?? '';
    if (IMAGE_EXTENSIONS.has(ext)) return 'photo';
    if (VIDEO_EXTENSIONS.has(ext)) return 'video';

    if (mime.startsWith('image/')) return 'photo';
    if (mime.startsWith('video/')) return 'video';
    return null;
}

/** Extract a clean folder label from webkitRelativePath or fallback name. */
export function deriveFolderLabel(
    files: ReadonlyArray<Pick<LocalFileDescriptor, 'webkitRelativePath'>>,
    fallbackName = 'Local Imports',
): string {
    for (const file of files) {
        const rel = file.webkitRelativePath?.trim();
        if (rel && rel.includes('/')) {
            const top = rel.split('/').filter(Boolean)[0];
            if (top) return top;
        }
    }
    const cleanFallback = fallbackName.trim();
    return cleanFallback || 'Local Imports';
}

/** Validate and normalize a user-entered album / collection name. */
export function validateAlbumName(
    raw: string,
    existingNames: ReadonlyArray<string> = [],
): { valid: true; name: string } | { valid: false; error: string } {
    const trimmed = raw.trim().replace(/\s+/g, ' ');
    if (!trimmed) {
        return { valid: false, error: 'Enter a collection name.' };
    }
    if (trimmed.length > 64) {
        return { valid: false, error: 'Collection name must be 64 characters or fewer.' };
    }
    const lower = trimmed.toLowerCase();
    if (existingNames.some((n) => n.trim().toLowerCase() === lower)) {
        return { valid: false, error: `“${trimmed}” already exists.` };
    }
    return { valid: true, name: trimmed };
}

/** Compute an ergonomic Expressive justified row height for any viewport width. */
export function getResponsiveExpressiveRowHeight(containerWidth: number): number {
    if (containerWidth < 480) return 176;
    if (containerWidth < 768) return 220;
    if (containerWidth < 1120) return 256;
    return 290;
}

/** Decide whether onboarding should open automatically on launch. */
export function shouldAutoOpenOnboarding(searchParams: string, storedDoneFlag: string | null): boolean {
    const params = new URLSearchParams(searchParams.startsWith('?') ? searchParams : `?${searchParams}`);
    if (params.get('autostart') === '1' || params.get('skipOnboarding') === '1') {
        return false;
    }
    if (params.get('onboarding') === '1') {
        return true;
    }
    return storedDoneFlag !== '1';
}
