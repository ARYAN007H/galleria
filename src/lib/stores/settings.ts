// ── Settings ──
// App preferences persisted to localStorage, plus their DOM side effects
// (theme attribute + Tailwind `.dark` class, M3 Expressive accent & tonal palettes).

import { writable } from 'svelte/store';
import { safeJsonParse } from '../security/sanitize';

export type Theme = 'light' | 'dark';
export type ViewMode = 'grid' | 'list';
export type LayoutMode = 'compact' | 'default' | 'expressive';
export type ExpressiveTier = 'essential' | 'balanced' | 'full';
export type AccentColor = 'blue' | 'purple' | 'teal' | 'green' | 'orange' | 'red' | 'amber' | 'pink' | 'indigo';
export type ColorPalette = 'default' | 'lavender' | 'sage' | 'coral' | 'mauve' | 'ocean';
export type WindowControlsMode = 'auto' | 'show' | 'hide';

export interface AppSettings {
    theme: Theme;
    layoutMode: LayoutMode;
    filmstripScrollEnabled: boolean;
    gridZoom: number;
    showSidebar: boolean;
    accentColor: AccentColor;
    colorPalette: ColorPalette;
    hiddenFolders: string[];
    pinnedFolders: string[];
    maxVisibleFolders: number;
    performanceMode: boolean;
    performanceModeAuto: boolean;
    expressiveTier: ExpressiveTier;
    tierAutoDetected: boolean;
    dynamicPhotoTint: boolean;
    windowControlsMode: WindowControlsMode;
    lastSelectedFolder: string | null;
    lastActiveSection: string;
    lastActiveAlbumId: number | null;
}

const defaultSettings: AppSettings = {
    theme: 'light',
    layoutMode: 'expressive',
    filmstripScrollEnabled: true,
    gridZoom: 3,
    showSidebar: false,
    accentColor: 'blue',
    colorPalette: 'default',
    hiddenFolders: [],
    pinnedFolders: [],
    maxVisibleFolders: 8,
    performanceMode: false,
    performanceModeAuto: false,
    expressiveTier: 'balanced',
    tierAutoDetected: false,
    dynamicPhotoTint: true,
    windowControlsMode: 'auto',
    lastSelectedFolder: null,
    lastActiveSection: 'all',
    lastActiveAlbumId: null,
};

const STORAGE_KEY = 'galleria-m3-expressive-v1';

function loadSettings(): AppSettings {
    if (typeof window === 'undefined') return { ...defaultSettings };
    try {
        const stored = localStorage.getItem(STORAGE_KEY);
        if (stored) {
            const parsed = safeJsonParse<Partial<AppSettings>>(stored);
            if (parsed && typeof parsed === 'object') {
                return { ...defaultSettings, ...parsed };
            }
        }
    } catch {
        // Ignore storage read errors
    }
    return { ...defaultSettings };
}

function saveSettings(s: AppSettings): void {
    if (typeof window === 'undefined') return;
    try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(s));
    } catch {
        // Ignore storage write errors
    }
}

export const appSettings = writable<AppSettings>(loadSettings());

function applyTheme(theme: Theme): void {
    if (typeof document === 'undefined') return;
    document.documentElement.setAttribute('data-theme', theme);
    document.documentElement.classList.toggle('dark', theme === 'dark');
}

const accentPresets: Record<
    AccentColor,
    { mainDark: string; mainLight: string; hover: string; textDark: string; subtleLight: string; subtleDark: string }
> = {
    blue: {
        mainDark: '#7EB2FF',
        mainLight: '#0A66FF',
        hover: '#0052DB',
        textDark: '#A8CCFF',
        subtleLight: 'rgba(10, 102, 255, 0.11)',
        subtleDark: 'rgba(126, 178, 255, 0.16)',
    },
    indigo: {
        mainDark: '#A5B4FC',
        mainLight: '#4F46E5',
        hover: '#4338CA',
        textDark: '#C7D2FE',
        subtleLight: 'rgba(79, 70, 229, 0.11)',
        subtleDark: 'rgba(165, 180, 252, 0.16)',
    },
    purple: {
        mainDark: '#C4B5FD',
        mainLight: '#7C3AED',
        hover: '#6D28D9',
        textDark: '#DDD6FE',
        subtleLight: 'rgba(124, 58, 237, 0.11)',
        subtleDark: 'rgba(196, 181, 253, 0.16)',
    },
    teal: {
        mainDark: '#67D5C8',
        mainLight: '#0D8A7D',
        hover: '#0B7368',
        textDark: '#99E6DD',
        subtleLight: 'rgba(13, 138, 125, 0.11)',
        subtleDark: 'rgba(103, 213, 200, 0.16)',
    },
    green: {
        mainDark: '#72D19C',
        mainLight: '#1E8E5A',
        hover: '#177549',
        textDark: '#9CE3BC',
        subtleLight: 'rgba(30, 142, 90, 0.11)',
        subtleDark: 'rgba(114, 209, 156, 0.16)',
    },
    amber: {
        mainDark: '#E0B96F',
        mainLight: '#A8741D',
        hover: '#8E6015',
        textDark: '#EED29B',
        subtleLight: 'rgba(168, 116, 29, 0.12)',
        subtleDark: 'rgba(224, 185, 111, 0.16)',
    },
    orange: {
        mainDark: '#F2A366',
        mainLight: '#D46117',
        hover: '#B85110',
        textDark: '#F8C196',
        subtleLight: 'rgba(212, 97, 23, 0.11)',
        subtleDark: 'rgba(242, 163, 102, 0.16)',
    },
    red: {
        mainDark: '#F28B82',
        mainLight: '#D9382E',
        hover: '#BE2B22',
        textDark: '#F6AEA9',
        subtleLight: 'rgba(217, 56, 46, 0.11)',
        subtleDark: 'rgba(242, 139, 130, 0.16)',
    },
    pink: {
        mainDark: '#F48FB1',
        mainLight: '#D81B60',
        hover: '#AD1457',
        textDark: '#F8BBD0',
        subtleLight: 'rgba(216, 27, 96, 0.11)',
        subtleDark: 'rgba(244, 143, 177, 0.16)',
    },
};

function applyAccent(color: AccentColor, theme: Theme): void {
    if (typeof document === 'undefined') return;
    const p = accentPresets[color] ?? accentPresets.blue;
    const root = document.documentElement;
    const isDark = theme === 'dark';
    root.style.setProperty('--accent', isDark ? p.mainDark : p.mainLight);
    root.style.setProperty('--accent-hover', p.hover);
    root.style.setProperty('--accent-text', isDark ? p.textDark : p.mainLight);
    root.style.setProperty('--accent-subtle', isDark ? p.subtleDark : p.subtleLight);
    root.style.setProperty('--m3-pill-active', isDark ? p.subtleDark : p.subtleLight);
    root.style.setProperty('--accent-on', isDark ? '#0B1220' : '#FFFFFF');
}

function applyPalette(palette: ColorPalette): void {
    if (typeof document === 'undefined') return;
    if (palette === 'default') {
        document.documentElement.removeAttribute('data-palette');
    } else {
        document.documentElement.setAttribute('data-palette', palette);
    }
}

appSettings.subscribe((s) => {
    saveSettings(s);
    applyTheme(s.theme);
    applyPalette(s.colorPalette);
    applyAccent(s.accentColor, s.theme);
});

export function toggleTheme(): void {
    appSettings.update((s) => ({
        ...s,
        theme: s.theme === 'light' ? 'dark' : 'light',
    }));
}

export function updateSettings(partial: Partial<AppSettings>): void {
    appSettings.update((s) => ({ ...s, ...partial }));
}

export function applyDynamicAccentOverride(tokens: {
    accent: string;
    accentText: string;
    accentSubtle: string;
    accentOn: string;
} | null): void {
    if (typeof document === 'undefined') return;
    if (!tokens) {
        let current: AppSettings | null = null;
        const unsub = appSettings.subscribe((s) => (current = s));
        unsub();
        if (current) applyAccent((current as AppSettings).accentColor, (current as AppSettings).theme);
        return;
    }
    const root = document.documentElement;
    root.style.setProperty('--accent', tokens.accent);
    root.style.setProperty('--accent-text', tokens.accentText);
    root.style.setProperty('--accent-subtle', tokens.accentSubtle);
    root.style.setProperty('--m3-pill-active', tokens.accentSubtle);
    root.style.setProperty('--accent-on', tokens.accentOn);
}

