// ── Pure GitHub Releases Auto-Updater Math (Zero DOM/Tauri/Asset Dependencies) ──

export interface ReleaseAssetInfo {
    name: string;
    size: number;
    browser_download_url: string;
}

export interface ParsedSemver {
    major: number;
    minor: number;
    patch: number;
    isPrerelease: boolean;
}

export type TargetPlatformStrategy =
    | 'linux-appimage'
    | 'linux-deb'
    | 'linux-rpm'
    | 'windows-installer'
    | 'macos-arm64'
    | 'macos-x64'
    | 'android';

export function parseSemver(raw: string): ParsedSemver | null {
    const trimmed = raw.trim().replace(/^[vV]/, '');
    if (!trimmed) return null;
    const dashIdx = trimmed.indexOf('-');
    const core = dashIdx >= 0 ? trimmed.slice(0, dashIdx) : trimmed;
    const isPrerelease = dashIdx >= 0;
    const parts = core.split('.');
    if (parts.length === 0 || parts.length > 3) return null;
    const nums = parts.map((p) => (/^\d+$/.test(p) ? Number.parseInt(p, 10) : NaN));
    if (nums.some((n) => !Number.isFinite(n))) return null;
    return {
        major: nums[0] ?? 0,
        minor: nums[1] ?? 0,
        patch: nums[2] ?? 0,
        isPrerelease,
    };
}

/**
 * Returns true strictly when `latest` is a newer SemVer release than `current`.
 */
export function isNewerVersion(latest: string, current: string): boolean {
    const l = parseSemver(latest);
    const c = parseSemver(current);
    if (!l || !c) return false;
    if (l.major !== c.major) return l.major > c.major;
    if (l.minor !== c.minor) return l.minor > c.minor;
    if (l.patch !== c.patch) return l.patch > c.patch;
    return !l.isPrerelease && c.isPrerelease;
}

export function isTrustedUpdateUrl(rawUrl: string): boolean {
    try {
        const u = new URL(rawUrl);
        if (u.protocol !== 'https:') return false;
        const h = u.hostname.toLowerCase();
        const path = u.pathname.toLowerCase();
        if (h === 'github.com') {
            return path.startsWith('/aryan007h/galleria/');
        }
        if (h === 'api.github.com') {
            return path.startsWith('/repos/aryan007h/galleria/');
        }
        return (
            h === 'objects.githubusercontent.com' ||
            h === 'release-assets.githubusercontent.com' ||
            h === 'github-releases.githubusercontent.com'
        );
    } catch {
        return false;
    }
}

export function selectReleaseAsset(
    assets: ReleaseAssetInfo[],
    strategy: TargetPlatformStrategy,
): ReleaseAssetInfo | null {
    const bySuffix = (suffix: string) =>
        assets.find((a) => a.name.toLowerCase().endsWith(suffix)) ?? null;

    switch (strategy) {
        case 'windows-installer':
            return bySuffix('-setup.exe') ?? bySuffix('.exe') ?? bySuffix('.msi');
        case 'macos-arm64':
            return bySuffix('aarch64.dmg') ?? bySuffix('arm64.dmg') ?? bySuffix('.dmg');
        case 'macos-x64':
            return bySuffix('x64.dmg') ?? bySuffix('x86_64.dmg') ?? bySuffix('.dmg');
        case 'linux-deb':
            return bySuffix('_amd64.deb') ?? bySuffix('.deb') ?? bySuffix('.appimage');
        case 'linux-rpm':
            return bySuffix('.rpm') ?? bySuffix('.appimage');
        case 'android':
            return bySuffix('universal.apk') ?? bySuffix('arm64-v8a.apk') ?? bySuffix('.apk');
        case 'linux-appimage':
        default:
            return bySuffix('.appimage') ?? bySuffix('_amd64.deb') ?? bySuffix('.rpm');
    }
}

export function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

/**
 * Parse a standard GNU `sha256sum` manifest (`<64-hex>  <filename>`).
 * Returns a lowercase map of basename -> lowercase sha256 hex digest.
 */
export function parseSha256Sums(manifestText: string): Record<string, string> {
    const out: Record<string, string> = {};
    for (const rawLine of manifestText.split(/\r?\n/)) {
        const line = rawLine.trim();
        if (!line || line.startsWith('#')) continue;
        const match = /^([0-9a-fA-F]{64})\s+\*?(.+)$/.exec(line);
        if (!match) continue;
        const digest = match[1].toLowerCase();
        const filePath = match[2].trim();
        const baseName = filePath.split(/[\\/]/).pop()?.trim() ?? '';
        if (baseName) {
            out[baseName.toLowerCase()] = digest;
        }
    }
    return out;
}

export interface Sha256VerificationResult {
    status: 'verified' | 'mismatch' | 'missing';
    expectedHex: string | null;
}

/**
 * Verify a downloaded release asset's SHA-256 digest against the release `SHA256SUMS.txt` manifest.
 */
export function verifyExpectedSha256(
    manifestText: string,
    assetName: string,
    actualHex: string,
): Sha256VerificationResult {
    const table = parseSha256Sums(manifestText);
    const key = assetName.trim().toLowerCase();
    const expected = table[key] ?? null;
    if (!expected) {
        return { status: 'missing', expectedHex: null };
    }
    const actualNorm = actualHex.trim().toLowerCase();
    return {
        status: actualNorm === expected ? 'verified' : 'mismatch',
        expectedHex: expected,
    };
}
