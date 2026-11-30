// ── Galleria Defensive Security & Input Sanitization Utilities ──
// Pure, zero-dependency security guards shared across local file imports,
// Google Drive / Picker cloud downloads, Takeout/Apple Photos ZIP extraction,
// and persisted JSON settings/recipes.

const CONTROL_CHARS_RE = /[\u0000-\u001f\u007f]/g;
const WINDOWS_RESERVED_RE = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i;
const DRIVE_FILE_ID_RE = /^[A-Za-z0-9_-]{8,128}$/;

export const MAX_SINGLE_MEDIA_BYTES = 50 * 1024 * 1024; // 50 MB per imported media file
export const MAX_JSON_PARSE_BYTES = 2 * 1024 * 1024;    // 2 MB max JSON payload

const DANGEROUS_EXTENSIONS = new Set([
    'svg', 'svgz', 'html', 'htm', 'xhtml', 'mhtml', 'xml', 'xsl', 'xslt',
    'js', 'mjs', 'cjs', 'ts', 'jsx', 'tsx', 'wasm',
    'exe', 'dll', 'scr', 'com', 'bat', 'cmd', 'ps1', 'vbs', 'vbe', 'jse', 'wsf', 'hta',
    'sh', 'bash', 'zsh', 'csh', 'ksh', 'command', 'app', 'dmg', 'pkg', 'msi', 'deb', 'rpm',
    'lnk', 'url', 'desktop', 'php', 'phtml', 'jsp', 'asp', 'aspx', 'cgi', 'py', 'rb', 'pl',
]);

const ALLOWED_CLOUD_HOSTS = new Set([
    'www.googleapis.com',
    'content.googleapis.com',
    'drive.usercontent.google.com',
    'lh3.googleusercontent.com',
    'lh4.googleusercontent.com',
    'lh5.googleusercontent.com',
    'lh6.googleusercontent.com',
]);

/** Returns true if a filename carries an active/scriptable/executable extension. */
export function isDangerousExtension(filename: string): boolean {
    const clean = filename.trim().toLowerCase();
    const parts = clean.split('.');
    if (parts.length < 2) return false;
    const ext = parts[parts.length - 1];
    return DANGEROUS_EXTENSIONS.has(ext);
}

/**
 * Normalize an untrusted filename into a safe single path segment:
 * - Strips path separators, `..`, null bytes, and ASCII control characters
 * - Prevents Windows reserved device names (`CON`, `NUL`, `COM1`, etc.)
 * - Bounds total length to 180 characters
 */
export function sanitizeFilename(raw: string, fallback = 'untitled.jpg'): string {
    const base = String(raw || '')
        .replace(CONTROL_CHARS_RE, '')
        .split(/[\\/]/)
        .filter((seg) => seg.length > 0 && seg !== '.' && seg !== '..')
        .pop() ?? '';

    let cleaned = base
        .replace(/[<>:"|?*]/g, '_')
        .replace(/^\.+/, '')
        .replace(/[\s.]+$/, '')
        .trim();

    if (!cleaned || cleaned === '.' || cleaned === '..') {
        cleaned = fallback;
    }

    if (WINDOWS_RESERVED_RE.test(cleaned)) {
        cleaned = `file_${cleaned}`;
    }

    if (cleaned.length > 180) {
        const dot = cleaned.lastIndexOf('.');
        if (dot > 0 && cleaned.length - dot <= 12) {
            const ext = cleaned.slice(dot);
            cleaned = `${cleaned.slice(0, 180 - ext.length)}${ext}`;
        } else {
            cleaned = cleaned.slice(0, 180);
        }
    }

    return cleaned;
}

/**
 * Validate a ZIP entry path against Zip Slip traversal, absolute paths,
 * Windows drive prefixes, null bytes, and macOS resource forks.
 */
export function isSafeZipEntryPath(entryPath: string): boolean {
    if (!entryPath || entryPath.length > 512) return false;
    if (CONTROL_CHARS_RE.test(entryPath)) return false;
    if (entryPath.includes('\\')) return false;
    if (entryPath.startsWith('/') || entryPath.startsWith('~')) return false;
    // Block Windows drive letters (e.g., C:/Windows/...)
    if (/^[A-Za-z]:/.test(entryPath)) return false;

    const segments = entryPath.split('/');
    for (const seg of segments) {
        if (seg === '..' || seg === '.') return false;
    }

    // Ignore macOS Finder archive noise
    if (segments[0] === '__MACOSX') return false;
    const leaf = segments[segments.length - 1];
    if (leaf.startsWith('._')) return false;

    return true;
}

/** Validate a Google Drive file ID strictly so path injection is impossible. */
export function validateDriveFileId(fileId: string): boolean {
    return typeof fileId === 'string' && DRIVE_FILE_ID_RE.test(fileId);
}

/** Returns true if a hostname resolves to a loopback, link-local, or RFC1918 IP literal. */
function isPrivateOrLoopbackHost(hostname: string): boolean {
    const h = hostname.toLowerCase().replace(/^\[|\]$/g, '');
    if (
        h === 'localhost' ||
        h.endsWith('.localhost') ||
        h.endsWith('.local') ||
        h.endsWith('.internal') ||
        h === '::1' ||
        h === '0:0:0:0:0:0:0:1' ||
        h.startsWith('fe80:') ||
        h.startsWith('fc') ||
        h.startsWith('fd')
    ) {
        return true;
    }
    const ipv4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(h);
    if (ipv4) {
        const [a, b] = [Number(ipv4[1]), Number(ipv4[2])];
        if (a === 0 || a === 10 || a === 127) return true;
        if (a === 169 && b === 254) return true;
        if (a === 172 && b >= 16 && b <= 31) return true;
        if (a === 192 && b === 168) return true;
        if (a === 100 && b >= 64 && b <= 127) return true;
    }
    return false;
}

/**
 * Strictly validate an outbound cloud media download URL:
 * - Must be `https:`
 * - Must not embed username/password credentials
 * - Must not target private/loopback/metadata addresses
 * - Hostname must match the explicit Google Drive / Photos CDN allowlist
 */
export function validateCloudDownloadUrl(
    rawUrl: string,
): { valid: true; url: URL } | { valid: false; reason: string } {
    let parsed: URL;
    try {
        parsed = new URL(rawUrl);
    } catch {
        return { valid: false, reason: 'Malformed URL' };
    }
    if (parsed.protocol !== 'https:') {
        return { valid: false, reason: 'Only HTTPS cloud URLs are allowed' };
    }
    if (parsed.username || parsed.password) {
        return { valid: false, reason: 'Embedded URL credentials are forbidden' };
    }
    if (isPrivateOrLoopbackHost(parsed.hostname)) {
        return { valid: false, reason: 'Private or loopback hosts are blocked' };
    }
    if (!ALLOWED_CLOUD_HOSTS.has(parsed.hostname.toLowerCase())) {
        return { valid: false, reason: `Host "${parsed.hostname}" is not in the cloud media allowlist` };
    }
    return { valid: true, url: parsed };
}

/** Validate any user/external hyperlink so `javascript:`, `data:`, and `file:` are blocked. */
export function validateExternalHref(rawUrl: string): string | null {
    try {
        const parsed = new URL(rawUrl);
        if (parsed.protocol === 'https:') return parsed.toString();
        return null;
    } catch {
        return null;
    }
}

/**
 * Prototype-pollution-safe JSON parser with strict size bound.
 * Strips `__proto__`, `constructor`, and `prototype` keys recursively.
 */
export function safeJsonParse<T = unknown>(
    raw: string,
    maxBytes = MAX_JSON_PARSE_BYTES,
): T | null {
    if (typeof raw !== 'string' || raw.length === 0 || raw.length > maxBytes) {
        return null;
    }
    try {
        return JSON.parse(raw, (key, value) => {
            if (key === '__proto__' || key === 'constructor' || key === 'prototype') {
                return undefined;
            }
            return value;
        }) as T;
    } catch {
        return null;
    }
}

export interface MagicSniffResult {
    safe: boolean;
    mediaType: 'photo' | 'video' | null;
    detectedMime: string | null;
    reason?: string;
}

/**
 * Inspect the leading magic bytes of an imported or cloud-downloaded file.
 * Blocks SVG/HTML/XML/JS/executables even if disguised with a `.jpg` filename.
 */
export function sniffMediaMagicBytes(bytes: Uint8Array, filename = ''): MagicSniffResult {
    if (isDangerousExtension(filename)) {
        return { safe: false, mediaType: null, detectedMime: null, reason: 'Blocked dangerous file extension' };
    }
    if (!bytes || bytes.length < 4) {
        return { safe: false, mediaType: null, detectedMime: null, reason: 'File is empty or truncated' };
    }

    // Reject Windows PE (`MZ`), Linux ELF (`\x7fELF`), Mach-O, and shebang (`#!`)
    if (
        (bytes[0] === 0x4d && bytes[1] === 0x5a) ||
        (bytes[0] === 0x7f && bytes[1] === 0x45 && bytes[2] === 0x4c && bytes[3] === 0x46) ||
        (bytes[0] === 0x23 && bytes[1] === 0x21)
    ) {
        return { safe: false, mediaType: null, detectedMime: null, reason: 'Executable binary blocked' };
    }

    // Reject text-based markup / SVG / HTML / JS payloads disguised as images
    const headText = new TextDecoder('utf-8', { fatal: false })
        .decode(bytes.subarray(0, Math.min(256, bytes.length)))
        .trimStart()
        .toLowerCase();
    if (
        headText.startsWith('<!doctype') ||
        headText.startsWith('<html') ||
        headText.startsWith('<svg') ||
        headText.startsWith('<?xml') ||
        headText.startsWith('<script')
    ) {
        return { safe: false, mediaType: null, detectedMime: null, reason: 'Active markup/SVG content blocked' };
    }

    // JPEG: FF D8 FF
    if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/jpeg' };
    }
    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if (
        bytes.length >= 8 &&
        bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47 &&
        bytes[4] === 0x0d && bytes[5] === 0x0a && bytes[6] === 0x1a && bytes[7] === 0x0a
    ) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/png' };
    }
    // GIF87a / GIF89a
    if (
        bytes.length >= 6 &&
        bytes[0] === 0x47 && bytes[1] === 0x49 && bytes[2] === 0x46 && bytes[3] === 0x38 &&
        (bytes[4] === 0x37 || bytes[4] === 0x39) && bytes[5] === 0x61
    ) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/gif' };
    }
    // WebP: RIFF....WEBP
    if (
        bytes.length >= 12 &&
        bytes[0] === 0x52 && bytes[1] === 0x49 && bytes[2] === 0x46 && bytes[3] === 0x46 &&
        bytes[8] === 0x57 && bytes[9] === 0x45 && bytes[10] === 0x42 && bytes[11] === 0x50
    ) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/webp' };
    }
    // BMP: BM
    if (bytes[0] === 0x42 && bytes[1] === 0x4d) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/bmp' };
    }
    // TIFF / DNG / RAW (Little or Big Endian)
    if (
        (bytes[0] === 0x49 && bytes[1] === 0x49 && bytes[2] === 0x2a && bytes[3] === 0x00) ||
        (bytes[0] === 0x4d && bytes[1] === 0x4d && bytes[2] === 0x00 && bytes[3] === 0x2a)
    ) {
        return { safe: true, mediaType: 'photo', detectedMime: 'image/tiff' };
    }
    // WebM / Matroska: 1A 45 DF A3
    if (bytes[0] === 0x1a && bytes[1] === 0x45 && bytes[2] === 0xdf && bytes[3] === 0xa3) {
        return { safe: true, mediaType: 'video', detectedMime: 'video/webm' };
    }
    // ISO BMFF (`....ftyp`): AVIF, HEIC/HEIF, MP4, MOV
    if (
        bytes.length >= 12 &&
        bytes[4] === 0x66 && bytes[5] === 0x74 && bytes[6] === 0x79 && bytes[7] === 0x70
    ) {
        const brand = String.fromCharCode(bytes[8], bytes[9], bytes[10], bytes[11]).toLowerCase();
        if (brand === 'avif' || brand === 'avis') {
            return { safe: true, mediaType: 'photo', detectedMime: 'image/avif' };
        }
        if (brand === 'heic' || brand === 'heix' || brand === 'hevc' || brand === 'mif1' || brand === 'msf1') {
            return { safe: true, mediaType: 'photo', detectedMime: 'image/heic' };
        }
        return { safe: true, mediaType: 'video', detectedMime: 'video/mp4' };
    }

    return { safe: false, mediaType: null, detectedMime: null, reason: 'Unrecognized or unsupported binary signature' };
}
