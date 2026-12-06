// ── Cross-Platform GitHub Releases Auto-Updater (Desktop Tauri + Browser Preview) ──
// Checks ARYAN007H/galleria latest release, matches the exact OS/arch/package binary,
// streams with real byte progress & SHA-256 verification, and prompts before installing.

import { writable, get } from 'svelte/store';
import { invokeCommand, isTauri, pushToast } from '../store';
import {
    parseSemver,
    isNewerVersion,
    isTrustedUpdateUrl,
    selectReleaseAsset,
    formatBytes,
    type ReleaseAssetInfo,
    type ParsedSemver,
    type TargetPlatformStrategy,
} from './updaterMath';

export {
    parseSemver,
    isNewerVersion,
    isTrustedUpdateUrl,
    selectReleaseAsset,
    formatBytes,
    type ReleaseAssetInfo,
    type ParsedSemver,
    type TargetPlatformStrategy,
};

export const APP_VERSION = '0.27.8';
export const GITHUB_RELEASES_API = 'https://api.github.com/repos/ARYAN007H/galleria/releases/latest';
const AUTO_CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000; // 6 hours (protects GitHub unauth rate limit)
const STORAGE_DISMISSED_KEY = 'galleria-update-dismissed-version-v1';
const STORAGE_LAST_CHECK_KEY = 'galleria-update-last-check-v1';

export type UpdateStatus =
    | 'idle'
    | 'checking'
    | 'up-to-date'
    | 'available'
    | 'downloading'
    | 'ready'
    | 'installing'
    | 'error';

export interface UpdateInfo {
    available: boolean;
    currentVersion: string;
    latestVersion: string;
    releaseName: string;
    releaseNotes: string;
    releaseUrl: string;
    publishedAt: string;
    assetName: string | null;
    assetSize: number;
    assetUrl: string | null;
    checksumUrl?: string | null;
    platformLabel: string;
    installStrategy: string;
}

export interface AppUpdateState {
    status: UpdateStatus;
    currentVersion: string;
    info: UpdateInfo | null;
    downloadedBytes: number;
    totalBytes: number;
    progress: number; // 0..100
    downloadedPath: string | null;
    sha256: string | null;
    checksumVerified: boolean;
    error: string | null;
    lastCheckedAt: number | null;
    dismissedVersion: string | null;
    bannerVisible: boolean;
}

function readStorage(key: string): string | null {
    if (typeof window === 'undefined') return null;
    try {
        return localStorage.getItem(key);
    } catch {
        return null;
    }
}

function writeStorage(key: string, value: string | null): void {
    if (typeof window === 'undefined') return;
    try {
        if (value === null) localStorage.removeItem(key);
        else localStorage.setItem(key, value);
    } catch {
        // ignore storage quota / private mode errors
    }
}

function detectBrowserPlatformStrategy(): { label: string; strategy: TargetPlatformStrategy } {
    if (typeof navigator === 'undefined') {
        return { label: 'Linux AppImage', strategy: 'linux-appimage' };
    }
    const ua = navigator.userAgent.toLowerCase();
    if (ua.includes('android')) return { label: 'Android APK', strategy: 'android' };
    if (ua.includes('win')) return { label: 'Windows x64', strategy: 'windows-installer' };
    if (ua.includes('mac')) return { label: 'macOS Apple Silicon', strategy: 'macos-arm64' };
    return { label: 'Linux AppImage', strategy: 'linux-appimage' };
}

const initialDismissed = readStorage(STORAGE_DISMISSED_KEY);
const initialLastCheckRaw = readStorage(STORAGE_LAST_CHECK_KEY);
const initialLastCheck = initialLastCheckRaw ? Number(initialLastCheckRaw) || null : null;

export const updateState = writable<AppUpdateState>({
    status: 'idle',
    currentVersion: APP_VERSION,
    info: null,
    downloadedBytes: 0,
    totalBytes: 0,
    progress: 0,
    downloadedPath: null,
    sha256: null,
    checksumVerified: false,
    error: null,
    lastCheckedAt: initialLastCheck,
    dismissedVersion: initialDismissed,
    bannerVisible: false,
});

let checkInFlight = false;
let checkIsSilent = false;
let activeCheckAbort: AbortController | null = null;

export async function checkForUpdates(opts: { force?: boolean; silent?: boolean } = {}): Promise<UpdateInfo | null> {
    const force = opts.force ?? true;
    const silent = opts.silent ?? false;
    if (checkInFlight) {
        if (!force || !checkIsSilent) {
            return get(updateState).info;
        }
        // User clicked Check for Updates while a background silent check was still pending:
        // cancel the slow background request so the manual check runs immediately.
        activeCheckAbort?.abort();
        activeCheckAbort = null;
        checkInFlight = false;
    }

    const currentState = get(updateState);
    const now = Date.now();
    if (
        !force &&
        currentState.lastCheckedAt !== null &&
        now - currentState.lastCheckedAt < AUTO_CHECK_INTERVAL_MS
    ) {
        return currentState.info;
    }

    if (typeof navigator !== 'undefined' && navigator.onLine === false) {
        if (!silent) {
            updateState.update((s) => ({
                ...s,
                status: 'error',
                error: 'Offline — connect to the internet to check GitHub Releases.',
            }));
        }
        return null;
    }

    const prevStatus = currentState.status;
    checkInFlight = true;
    checkIsSilent = silent;
    if (!silent) {
        updateState.update((s) => ({ ...s, status: 'checking', error: null }));
    }

    const controller = new AbortController();
    activeCheckAbort = controller;

    try {
        let info: UpdateInfo;
        if (isTauri) {
            info = await invokeCommand<UpdateInfo>('check_for_app_update');
        } else {
            const timer = setTimeout(() => controller.abort(), 10_000);
            let resp: Response;
            try {
                resp = await fetch(GITHUB_RELEASES_API, {
                    headers: { Accept: 'application/vnd.github+json' },
                    signal: controller.signal,
                });
            } finally {
                clearTimeout(timer);
            }
            if (resp.status === 403 || resp.status === 429) {
                throw new Error('GitHub API rate limit reached — try again in a few minutes.');
            }
            if (!resp.ok) {
                throw new Error(`GitHub Releases returned HTTP ${resp.status}`);
            }
            const data = (await resp.json()) as {
                tag_name: string;
                name?: string;
                body?: string;
                html_url: string;
                published_at?: string;
                draft?: boolean;
                prerelease?: boolean;
                assets?: ReleaseAssetInfo[];
            };
            const latestVersion = (data.tag_name || '').replace(/^[vV]/, '');
            const { label, strategy } = detectBrowserPlatformStrategy();
            const chosen = selectReleaseAsset(data.assets ?? [], strategy);
            const available =
                !data.draft &&
                !data.prerelease &&
                isNewerVersion(latestVersion, APP_VERSION);

            const checksumAsset = (data.assets ?? []).find((a) => a.name.toLowerCase() === 'sha256sums.txt');
            info = {
                available,
                currentVersion: APP_VERSION,
                latestVersion: latestVersion || APP_VERSION,
                releaseName: data.name || data.tag_name || '',
                releaseNotes: (data.body || '').slice(0, 4000),
                releaseUrl: data.html_url || 'https://github.com/ARYAN007H/galleria/releases',
                publishedAt: data.published_at || '',
                assetName: chosen?.name ?? null,
                assetSize: chosen?.size ?? 0,
                assetUrl: chosen?.browser_download_url ?? null,
                checksumUrl: checksumAsset?.browser_download_url ?? null,
                platformLabel: label,
                installStrategy: strategy,
            };
        }

        writeStorage(STORAGE_LAST_CHECK_KEY, String(Date.now()));
        const dismissed = force ? null : get(updateState).dismissedVersion;
        if (force && info.available) {
            writeStorage(STORAGE_DISMISSED_KEY, null);
        }

        const shouldShowBanner =
            info.available && dismissed !== info.latestVersion;

        updateState.update((s) => ({
            ...s,
            status: info.available ? 'available' : 'up-to-date',
            currentVersion: info.currentVersion,
            info,
            error: null,
            lastCheckedAt: Date.now(),
            dismissedVersion: dismissed,
            bannerVisible: shouldShowBanner,
        }));

        if (!silent && !info.available) {
            pushToast(`Galleria v${info.currentVersion} is up to date`, 'success');
        }
        return info;
    } catch (err) {
        const msg =
            typeof err === 'string'
                ? err
                : err instanceof Error
                  ? err.message
                  : 'Update check failed';
        updateState.update((s) => ({
            ...s,
            status: silent ? (prevStatus === 'checking' ? 'idle' : prevStatus) : 'error',
            error: silent ? null : msg,
        }));
        return null;
    } finally {
        if (activeCheckAbort === controller) {
            activeCheckAbort = null;
            checkInFlight = false;
            checkIsSilent = false;
        }
    }
}

export async function downloadAvailableUpdate(): Promise<boolean> {
    const state = get(updateState);
    const info = state.info;
    if (!info || !info.available) return false;
    if (!info.assetUrl || !info.assetName || !isTrustedUpdateUrl(info.assetUrl)) {
        updateState.update((s) => ({
            ...s,
            status: 'error',
            error: `No compatible installer found for ${info.platformLabel} in this release.`,
        }));
        return false;
    }
    if (state.status === 'downloading') return false;

    if (!isTauri) {
        // In browser preview, start a direct HTTPS download of the verified GitHub Release asset
        const a = document.createElement('a');
        a.href = info.assetUrl;
        a.rel = 'noopener noreferrer';
        a.download = info.assetName;
        document.body.appendChild(a);
        a.click();
        a.remove();
        pushToast(`Downloading ${info.assetName} from GitHub Releases`, 'success');
        return true;
    }

    updateState.update((s) => ({
        ...s,
        status: 'downloading',
        downloadedBytes: 0,
        totalBytes: info.assetSize,
        progress: 0,
        error: null,
        bannerVisible: true,
    }));

    let unlisten: (() => void) | null = null;
    try {
        const { listen } = await import('@tauri-apps/api/event');
        unlisten = await listen<{ downloadedBytes: number; totalBytes: number; percent: number }>(
            'app-update-progress',
            (ev) => {
                updateState.update((s) => ({
                    ...s,
                    downloadedBytes: ev.payload.downloadedBytes,
                    totalBytes: ev.payload.totalBytes,
                    progress: ev.payload.percent,
                }));
            },
        );

        const res = await invokeCommand<{
            filePath: string;
            sha256: string;
            sizeBytes: number;
            checksumVerified?: boolean;
        }>('download_app_update', {
            assetUrl: info.assetUrl,
            assetName: info.assetName,
            expectedSize: info.assetSize,
            checksumUrl: info.checksumUrl ?? null,
        });

        updateState.update((s) => ({
            ...s,
            status: 'ready',
            downloadedBytes: res.sizeBytes,
            totalBytes: res.sizeBytes,
            progress: 100,
            downloadedPath: res.filePath,
            sha256: res.sha256,
            checksumVerified: Boolean(res.checksumVerified),
            bannerVisible: true,
        }));
        pushToast(
            res.checksumVerified
                ? `Galleria v${info.latestVersion} SHA-256 verified and ready to install`
                : `Galleria v${info.latestVersion} downloaded and ready to install`,
            'success',
        );
        return true;
    } catch (err) {
        const msg =
            typeof err === 'string'
                ? err
                : err instanceof Error
                  ? err.message
                  : 'Failed downloading update';
        updateState.update((s) => ({
            ...s,
            status: 'error',
            error: msg,
        }));
        pushToast('Update download failed', 'error', 6000, msg);
        return false;
    } finally {
        if (unlisten) unlisten();
    }
}

export async function installDownloadedUpdate(): Promise<void> {
    const state = get(updateState);
    if (!state.downloadedPath || !isTauri) return;
    updateState.update((s) => ({ ...s, status: 'installing', error: null }));
    try {
        const resultMsg = await invokeCommand<string>('install_app_update', {
            downloadedPath: state.downloadedPath,
        });
        pushToast(resultMsg || 'Launching installer...', 'success');
    } catch (err) {
        const msg =
            typeof err === 'string'
                ? err
                : err instanceof Error
                  ? err.message
                  : 'Could not launch installer';
        updateState.update((s) => ({
            ...s,
            status: 'error',
            error: msg,
        }));
        pushToast(msg, 'error');
    }
}

export function dismissUpdateBanner(): void {
    const latest = get(updateState).info?.latestVersion ?? null;
    if (latest) {
        writeStorage(STORAGE_DISMISSED_KEY, latest);
    }
    updateState.update((s) => ({
        ...s,
        dismissedVersion: latest ?? s.dismissedVersion,
        bannerVisible: false,
    }));
}

/**
 * Run a throttled silent background check 2.5s after launch so startup stays 120fps smooth.
 */
export function initAutoUpdateCheck(): () => void {
    if (typeof window === 'undefined') return () => {};
    const timer = window.setTimeout(() => {
        void checkForUpdates({ force: false, silent: true });
    }, 2500);
    return () => window.clearTimeout(timer);
}
