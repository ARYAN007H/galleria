import { derived, writable } from 'svelte/store';
import { appSettings, type WindowControlsMode } from './stores/settings';

export interface WindowChromeInfo {
    os: 'windows' | 'macos' | 'linux' | 'web';
    isTilingWm: boolean;
    desktopEnv: string;
    preferWindowControls: boolean;
    isTauri: boolean;
}

export const DEFAULT_WINDOW_CHROME: WindowChromeInfo = {
    os: 'web',
    isTilingWm: false,
    desktopEnv: '',
    preferWindowControls: false,
    isTauri: false,
};

export const windowChromeInfo = writable<WindowChromeInfo>(DEFAULT_WINDOW_CHROME);
export const windowIsMaximized = writable<boolean>(false);

export const windowControlsVisible = derived(
    [appSettings, windowChromeInfo],
    ([$settings, $info]) => shouldShowWindowControls($settings.windowControlsMode, $info),
);

/**
 * Pure decision function determining whether the integrated top-left
 * close/minimize/maximize controls should render in the active header.
 */
export function shouldShowWindowControls(
    mode: WindowControlsMode,
    info: WindowChromeInfo
): boolean {
    if (mode === 'show') return true;
    if (mode === 'hide') return false;
    return info.isTauri && info.preferWindowControls && !info.isTilingWm;
}

let initialized = false;
let cachedTauriWindow: Awaited<ReturnType<typeof import('@tauri-apps/api/window')['getCurrentWindow']>> | null = null;

async function getCachedWindow() {
    if (cachedTauriWindow) return cachedTauriWindow;
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    cachedTauriWindow = getCurrentWindow();
    return cachedTauriWindow;
}

export async function initWindowChrome(): Promise<void> {
    if (initialized || typeof window === 'undefined') return;
    initialized = true;

    const isTauri = '__TAURI_INTERNALS__' in window;
    if (!isTauri) {
        windowChromeInfo.set({
            os: 'web',
            isTilingWm: false,
            desktopEnv: '',
            preferWindowControls: false,
            isTauri: false,
        });
        return;
    }

    // Warm up Tauri window handle immediately so mousedown dragging is synchronous on Windows
    const winPromise = getCachedWindow().catch(() => null);

    try {
        const { invoke } = await import('@tauri-apps/api/core');
        const info = await invoke<{
            os: string;
            isTilingWm: boolean;
            desktopEnv: string;
            preferWindowControls: boolean;
        }>('get_window_chrome_info');

        const normalizedOs =
            info.os === 'windows' || info.os === 'macos' || info.os === 'linux'
                ? info.os
                : 'linux';

        windowChromeInfo.set({
            os: normalizedOs,
            isTilingWm: Boolean(info.isTilingWm),
            desktopEnv: info.desktopEnv ?? '',
            preferWindowControls: Boolean(info.preferWindowControls),
            isTauri: true,
        });

        const win = await winPromise;
        if (win) {
            windowIsMaximized.set(await win.isMaximized().catch(() => false));
            await win.onResized(async () => {
                windowIsMaximized.set(await win.isMaximized().catch(() => false));
            });
        }
    } catch {
        // Fallback: infer from userAgent inside Tauri when command isn't available yet
        const ua = navigator.userAgent.toLowerCase();
        const os: WindowChromeInfo['os'] = ua.includes('mac')
            ? 'macos'
            : ua.includes('win')
              ? 'windows'
              : 'linux';
        windowChromeInfo.set({
            os,
            isTilingWm: false,
            desktopEnv: '',
            preferWindowControls: os === 'windows' || os === 'macos',
            isTauri: true,
        });
        await winPromise;
    }
}

export async function minimizeAppWindow(): Promise<void> {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    try {
        const win = await getCachedWindow();
        await win.minimize();
    } catch {
        // ignore outside Tauri
    }
}

export async function toggleMaximizeAppWindow(): Promise<void> {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    try {
        const win = await getCachedWindow();
        await win.toggleMaximize();
        windowIsMaximized.set(await win.isMaximized().catch(() => false));
    } catch {
        // ignore outside Tauri
    }
}

export async function closeAppWindow(): Promise<void> {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    try {
        const win = await getCachedWindow();
        await win.close();
    } catch {
        // ignore outside Tauri
    }
}

export function startDragAppWindow(e?: MouseEvent): void {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    if (e && e.button !== 0) return;
    if (
        e &&
        (e.target as HTMLElement | null)?.closest(
            'button, input, select, textarea, a, [role="button"], [role="slider"], .window-controls-cluster, [data-no-drag]',
        )
    ) {
        return;
    }
    if (e && e.detail === 2) {
        void toggleMaximizeAppWindow();
        return;
    }
    if (cachedTauriWindow) {
        void cachedTauriWindow.startDragging().catch(() => {});
        return;
    }
    void getCachedWindow()
        .then((win) => win.startDragging())
        .catch(() => {});
}
