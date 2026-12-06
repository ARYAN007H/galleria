<script lang="ts">
    import { onDestroy } from 'svelte';
    import {
        appSettings,
        updateSettings,
        showSettings,
        showLibraryManager,
        showOnboarding,
        invokeCommand,
        isTauri,
        pickFile,
        customPresets,
        saveCustomPreset,
        sourceDirectories,
        albums,
        photos,
        photoRatings,
        photoFlags,
        photoMetaUpdatedAt,
        photoAdjustments,
        setPhotoRating,
        setPhotoFlag,
        setPhotoAdjustments,
        loadAllPhotos,
        pushToast,
        type AccentColor,
        type ColorPalette,
        type WindowControlsMode,
    } from '../lib/store';
    import { applyDevelopSettings, isDevelopSettings, toDevelopSettings } from '../lib/editing/developSettings';
    import { defaultAdjustments } from '../lib/editing/adjustments';
    import { parseXmpSidecar } from '../lib/editing/xmpSidecar';
    import { windowChromeInfo } from '../lib/windowChrome';
    import {
        createLanPairingSession,
        buildLanPairingUri,
        buildSyncPhotoLookup,
        resolveSyncTargetPhoto,
        normalizeLanAdjustments,
        serializeLanAdjustments,
        buildLanSyncRecords,
        mergeLanSyncBundles,
        detectLanSyncConflicts,
        applyLanSyncConflictResolutions,
        serializeLanSyncBundle,
        parseLanSyncBundle,
        type LanSyncBundle,
        type LanSyncConflict,
        type ConflictResolutionChoice,
    } from '../lib/sync/lanSync';
    import LanConflictModal from './LanConflictModal.svelte';
    import { reportFailure } from '../lib/stores/studio';
    import { renderQrSvg } from '../lib/editing/qrCode';
    import {
        neuralPacks,
        installNeuralPack,
        cancelNeuralPackDownload,
        removeNeuralPack,
    } from '../lib/search/semanticSearch';
    import {
        updateState,
        checkForUpdates,
        downloadAvailableUpdate,
        installDownloadedUpdate,
        formatBytes,
    } from '../lib/updater/appUpdater';
    import { customSmartAlbums, addCustomSmartAlbum } from '../lib/albums/smartAlbums';
    import {
        X,
        Sun,
        Moon,
        FolderArchive,
        FolderPlus,
        Compass,
        Check,
        Wifi,
        Cpu,
        RefreshCw,
        Download,
        Upload,
        Trash2,
        AppWindow,
        HardDrive,
        ShieldCheck,
    } from 'lucide-svelte';

    const PALETTES: Array<{
        id: ColorPalette;
        label: string;
        swatchLight: string;
        swatchLightSurface: string;
        swatchDark: string;
        swatchDarkSurface: string;
    }> = [
        { id: 'default', label: 'Pure', swatchLight: '#F6F7FB', swatchLightSurface: '#ECEFF6', swatchDark: '#0E1015', swatchDarkSurface: '#1D212C' },
        { id: 'lavender', label: 'Lavender', swatchLight: '#EFEAF9', swatchLightSurface: '#D6CAF0', swatchDark: '#131020', swatchDarkSurface: '#332C52' },
        { id: 'sage', label: 'Sage', swatchLight: '#E8F2EC', swatchLightSurface: '#C8DFD2', swatchDark: '#0D1612', swatchDarkSurface: '#294036' },
        { id: 'coral', label: 'Coral', swatchLight: '#F9ECE7', swatchLightSurface: '#E9CBC0', swatchDark: '#1A1110', swatchDarkSurface: '#422D29' },
        { id: 'ocean', label: 'Ocean', swatchLight: '#E6F0FA', swatchLightSurface: '#C4DBF3', swatchDark: '#0C141F', swatchDarkSurface: '#253A56' },
        { id: 'mauve', label: 'Mauve', swatchLight: '#F6EBF1', swatchLightSurface: '#E3C6D7', swatchDark: '#191016', swatchDarkSurface: '#432C3C' },
    ];

    const ACCENTS: Array<{ id: AccentColor; label: string; hex: string }> = [
        { id: 'blue', label: 'Cobalt', hex: '#0A66FF' },
        { id: 'indigo', label: 'Indigo', hex: '#4F46E5' },
        { id: 'purple', label: 'Violet', hex: '#7C3AED' },
        { id: 'teal', label: 'Teal', hex: '#0D8A7D' },
        { id: 'green', label: 'Sage', hex: '#1E8E5A' },
        { id: 'amber', label: 'Brass', hex: '#C9A25B' },
    ];

    const WINDOW_CONTROL_MODES: Array<{ id: WindowControlsMode; label: string; desc: string }> = [
        { id: 'auto', label: 'Auto', desc: 'Hidden on Hyprland/tiling WMs' },
        { id: 'show', label: 'Always Show', desc: 'Top-left Close / Min / Max' },
        { id: 'hide', label: 'Always Hide', desc: 'Borderless minimalist' },
    ];

    let isImporting = false;
    let fileInputEl: HTMLInputElement;
    let syncInputEl: HTMLInputElement;
    let pairingSession = createLanPairingSession('Galleria Studio');
    let lanServerRunning = false;
    let lanConnectedPeer: string | null = null;
    let lanServerError: string | null = null;
    let lanUnlistenPeer: (() => void) | null = null;
    let lanUnlistenBundle: (() => void) | null = null;
    let lanUnlistenMedia: (() => void) | null = null;

    // Interactive LAN Sync Conflict Resolution
    let pendingConflicts: LanSyncConflict[] = [];
    let pendingIncomingBundle: LanSyncBundle | null = null;
    let showConflictModal = false;

    // Storage & Cache Quota Meter
    let storageUsage = {
        thumbCacheBytes: 0,
        modelBytes: 0,
        updateCacheBytes: 0,
        totalBytes: 0,
    };
    let pruningCaches = false;

    async function refreshStorageUsage() {
        if (isTauri) {
            try {
                storageUsage = await invokeCommand<typeof storageUsage>('get_storage_usage');
                return;
            } catch {
                // fallback below
            }
        }
        const modelBytes = $neuralPacks
            .filter((p) => p.status === 'installed')
            .reduce((acc, p) => acc + (p.downloadedBytes || p.expectedBytes), 0);
        let browserUsage = 0;
        if (typeof navigator !== 'undefined' && navigator.storage?.estimate) {
            try {
                const est = await navigator.storage.estimate();
                browserUsage = est.usage ?? 0;
            } catch {
                // ignore
            }
        }
        const thumbCacheBytes = Math.max(0, browserUsage - modelBytes);
        storageUsage = {
            thumbCacheBytes,
            modelBytes,
            updateCacheBytes: 0,
            totalBytes: thumbCacheBytes + modelBytes,
        };
    }

    async function handlePruneCaches() {
        pruningCaches = true;
        try {
            if (isTauri) {
                storageUsage = await invokeCommand<typeof storageUsage>('prune_app_caches');
            } else {
                await refreshStorageUsage();
            }
            pushToast('Cleared thumbnail and update caches', 'success');
        } catch (err) {
            reportFailure('Clear caches', err);
        } finally {
            pruningCaches = false;
        }
    }

    $: pairingQrSvg = renderQrSvg(pairingSession.qrUri, { sizePx: 88, quietZone: 2 });

    function commitMergedLanBundle(merged: LanSyncBundle, sourceDeviceName: string, summary: { addedRecords: number; updatedRecords: number; mergedRecipes: number }) {
        const photoLookup = buildSyncPhotoLookup($photos);
        for (const [key, rec] of Object.entries(merged.records)) {
            const target = resolveSyncTargetPhoto(photoLookup, key, rec);
            if (!target) continue;
            const localTs = $photoMetaUpdatedAt[target.id] ?? 0;
            if (rec.updatedAt >= localTs) {
                setPhotoRating(target.id, rec.rating, rec.updatedAt);
                setPhotoFlag(target.id, rec.flag, rec.updatedAt);
                const normAdj = normalizeLanAdjustments(rec.adjustments);
                if (normAdj && Object.keys(normAdj).length > 0) {
                    const mergedAdj = { ...defaultAdjustments, ...normAdj };
                    setPhotoAdjustments(target.id, mergedAdj, rec.updatedAt);
                    invokeCommand('save_edit_params', {
                        photoPath: target.path,
                        photoId: target.id,
                        paramsJson: JSON.stringify(toDevelopSettings(mergedAdj)),
                    }).catch(() => {});
                }
            }
        }
        const existingIds = new Set($customSmartAlbums.map((a) => a.id));
        for (const sa of merged.smartAlbums) {
            if (!existingIds.has(sa.id)) {
                addCustomSmartAlbum(sa.name, sa.rule, sa.description, sa.id);
                existingIds.add(sa.id);
            }
        }
        const existingPresetNames = new Set($customPresets.map((p) => p.name.toLowerCase()));
        for (const recipe of merged.customRecipes ?? []) {
            if (!recipe.name || existingPresetNames.has(recipe.name.toLowerCase())) continue;
            const normRecipeAdj = normalizeLanAdjustments(recipe.adjustments) ?? {};
            saveCustomPreset(recipe.name, { ...defaultAdjustments, ...normRecipeAdj });
            existingPresetNames.add(recipe.name.toLowerCase());
        }
        pushToast(
            `Synced with ${sourceDeviceName}: +${summary.addedRecords} new, ${summary.updatedRecords} updated, +${summary.mergedRecipes} recipes`,
            'success',
        );
    }

    function applyIncomingLanBundle(incoming: LanSyncBundle) {
        const local = buildLocalSyncBundle();
        const conflicts = detectLanSyncConflicts(local, incoming);
        if (conflicts.length > 0) {
            pendingConflicts = conflicts;
            pendingIncomingBundle = incoming;
            showConflictModal = true;
            return;
        }
        const res = mergeLanSyncBundles(local, incoming);
        commitMergedLanBundle(res.merged, incoming.deviceName, res);
    }

    function handleResolveLanConflicts(e: CustomEvent<Record<string, ConflictResolutionChoice>>) {
        if (!pendingIncomingBundle) return;
        const local = buildLocalSyncBundle();
        const base = mergeLanSyncBundles(local, pendingIncomingBundle);
        const resolved = applyLanSyncConflictResolutions(base.merged, pendingConflicts, e.detail);
        commitMergedLanBundle(resolved, pendingIncomingBundle.deviceName, base);
        showConflictModal = false;
        pendingConflicts = [];
        pendingIncomingBundle = null;
    }

    async function startDesktopLanServer(session = pairingSession) {
        if (!isTauri) return;
        lanServerError = null;
        try {
            const bundleJson = serializeLanSyncBundle(buildLocalSyncBundle());
            const info = await invokeCommand<{
                running: boolean;
                host: string | null;
                port: number;
                peerId: string;
                deviceName: string;
                connectedPeer: string | null;
            }>('start_lan_sync_server', {
                peerId: session.peerId,
                deviceName: session.deviceName,
                pin: session.pin,
                token: session.token,
                port: session.port,
                localBundleJson: bundleJson,
            });
            lanServerRunning = info.running;
            const nextBase = {
                peerId: session.peerId,
                deviceName: session.deviceName,
                host: info.host ?? undefined,
                port: info.port,
                pin: session.pin,
                token: session.token,
            };
            pairingSession = {
                ...nextBase,
                qrUri: buildLanPairingUri(nextBase),
                createdAt: session.createdAt,
            };
            if (!lanUnlistenPeer) {
                const { listen } = await import('@tauri-apps/api/event');
                lanUnlistenPeer = await listen<{ peerName: string; peerIp: string }>(
                    'lan-sync-peer-connected',
                    (ev) => {
                        lanConnectedPeer = `${ev.payload.peerName} (${ev.payload.peerIp})`;
                    },
                );
                lanUnlistenBundle = await listen<{ peerIp: string; bundleJson: string }>(
                    'lan-sync-bundle-received',
                    (ev) => {
                        const incoming = parseLanSyncBundle(ev.payload.bundleJson);
                        if (incoming) {
                            applyIncomingLanBundle(incoming);
                            // Keep desktop's outgoing bundle refreshed after merging
                            invokeCommand('update_lan_sync_bundle', {
                                localBundleJson: serializeLanSyncBundle(buildLocalSyncBundle()),
                            }).catch(() => {});
                        }
                    },
                );
                lanUnlistenMedia = await listen<{
                    peerIp: string;
                    filename: string;
                    savedPath: string;
                    syncDir?: string;
                    sizeBytes: number;
                }>('lan-sync-media-received', async (ev) => {
                    pushToast(
                        `Received ${ev.payload.filename} over Wi-Fi (${formatBytes(ev.payload.sizeBytes)})`,
                        'success',
                    );
                    const targetDir = ev.payload.syncDir || ev.payload.savedPath.replace(/[\\/][^\\/]+$/, '');
                    if (targetDir) {
                        try {
                            await invokeCommand('add_library_path', { path: targetDir });
                            await loadAllPhotos();
                        } catch {
                            // Keep received file on disk even if indexing is busy
                        }
                    }
                });
            }
        } catch (err) {
            lanServerRunning = false;
            lanServerError = typeof err === 'string' ? err : err instanceof Error ? err.message : 'LAN server unavailable';
            reportFailure('Start Wi-Fi LAN Sync', err);
        }
    }

    let lanServerManuallyStopped = false;

    async function stopDesktopLanServer(manual = false) {
        if (manual) lanServerManuallyStopped = true;
        if (lanUnlistenPeer) {
            lanUnlistenPeer();
            lanUnlistenPeer = null;
        }
        if (lanUnlistenBundle) {
            lanUnlistenBundle();
            lanUnlistenBundle = null;
        }
        if (lanUnlistenMedia) {
            lanUnlistenMedia();
            lanUnlistenMedia = null;
        }
        if (isTauri && lanServerRunning) {
            await invokeCommand('stop_lan_sync_server').catch(() => {});
        }
        lanServerRunning = false;
        lanConnectedPeer = null;
    }

    $: if ($showSettings) {
        void refreshStorageUsage();
    }

    // Start LAN sync server when Settings opens (unless user explicitly stopped it),
    // and keep it running in the background after closing Settings so phone transfers never drop mid-sync.
    $: if (isTauri && $showSettings && !lanServerRunning && !lanServerError && !lanServerManuallyStopped) {
        void startDesktopLanServer(pairingSession);
    }

    onDestroy(() => {
        if (lanUnlistenPeer) lanUnlistenPeer();
        if (lanUnlistenBundle) lanUnlistenBundle();
        if (lanUnlistenMedia) lanUnlistenMedia();
    });

    function refreshLanPairing() {
        lanConnectedPeer = null;
        lanServerError = null;
        lanServerManuallyStopped = false;
        pairingSession = createLanPairingSession('Galleria Studio');
        if (isTauri) {
            void startDesktopLanServer(pairingSession);
        }
    }

    function parsePresetTimestamp(id: string): number {
        const match = /^custom-(\d+)$/.exec(id);
        return match ? Number.parseInt(match[1], 10) || 1 : 1;
    }

    function buildLocalSyncBundle(): LanSyncBundle {
        const records = buildLanSyncRecords($photos, $photoRatings, $photoFlags, $photoMetaUpdatedAt, $photoAdjustments);
        return {
            schema: 'galleria-lan-sync-v1',
            peerId: pairingSession.peerId,
            deviceName: pairingSession.deviceName,
            exportedAt: Date.now(),
            records,
            smartAlbums: $customSmartAlbums,
            customRecipes: $customPresets.map((p) => ({
                name: p.name,
                updatedAt: parsePresetTimestamp(p.id),
                adjustments: serializeLanAdjustments(p.adjustments) ?? p.adjustments,
            })),
        };
    }

    function exportLanSyncBundleFile() {
        const bundle = buildLocalSyncBundle();
        const raw = serializeLanSyncBundle(bundle);
        const blob = new Blob([raw], { type: 'application/json;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        const dateStamp = new Date().toISOString().slice(0, 10);
        a.download = `galleria-lan-sync-${dateStamp}.json`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
        pushToast(`Exported LAN Sync bundle (${Object.keys(bundle.records).length} records)`, 'success');
    }

    async function handleImportLanSyncBundle(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file) return;
        try {
            const raw = await file.text();
            const incoming = parseLanSyncBundle(raw);
            if (!incoming) {
                pushToast('Selected file is not a valid Galleria LAN Sync bundle.', 'warning');
                return;
            }
            applyIncomingLanBundle(incoming);
        } catch {
            pushToast('Could not read LAN Sync bundle.', 'error');
        }
    }

    async function handleCatalogImport() {
        if (!isTauri) {
            fileInputEl?.click();
            return;
        }
        isImporting = true;
        try {
            const selectedPath = await pickFile('Select XMP Sidecar or Recipe JSON', [
                { name: 'Develop Sidecars & Recipes', extensions: ['xmp', 'json'] },
            ]);
            if (!selectedPath) return;

            const res = await invokeCommand<{ imported_photos: number; imported_presets: number; warnings: string[] }>(
                'import_lightroom_catalog',
                { archivePath: selectedPath, archive_path: selectedPath },
            );
            const total = (res?.imported_presets ?? 0) + (res?.imported_photos ?? 0);
            if (total > 0) {
                pushToast(
                    `Imported ${res.imported_presets} develop recipe${res.imported_presets === 1 ? '' : 's'}`,
                    'success',
                );
            } else {
                pushToast(res?.warnings?.[0] || 'No develop recipes were found in the selected file.', 'info');
            }
        } catch (err) {
            const msg = typeof err === 'string' ? err : err instanceof Error ? err.message : 'Catalog import failed';
            pushToast(msg, 'warning');
        } finally {
            isImporting = false;
        }
    }

    async function handleBrowserRecipeFile(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = '';
        if (!file) return;

        isImporting = true;
        try {
            const text = await file.text();
            if (file.name.toLowerCase().endsWith('.json')) {
                const parsed = JSON.parse(text);
                if (isDevelopSettings(parsed)) {
                    const adj = applyDevelopSettings(parsed);
                    saveCustomPreset(file.name.replace(/\.json$/i, ''), adj);
                } else {
                    pushToast('JSON file is not a LightCraft develop recipe.', 'warning');
                }
            } else if (file.name.toLowerCase().endsWith('.xmp')) {
                const parsed = parseXmpSidecar(text);
                if (parsed) {
                    saveCustomPreset(file.name.replace(/\.xmp$/i, ''), {
                        ...defaultAdjustments,
                        ...parsed.adjustments,
                    });
                    pushToast(`Imported Adobe/Galleria XMP recipe "${file.name}"`, 'success');
                } else {
                    pushToast('No CRS or Galleria develop tags found in XMP sidecar.', 'warning');
                }
            } else {
                pushToast('Unsupported file format — choose .xmp or .json.', 'info');
            }
        } catch {
            pushToast('Could not parse the selected recipe file.', 'error');
        } finally {
            isImporting = false;
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if ($showSettings && e.key === 'Escape') showSettings.set(false);
    }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if $showSettings}
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
    <div
        class="backdrop-enter fixed inset-0 z-[980] flex items-center justify-center bg-black/55 p-3 sm:p-4"
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
        on:click|self={() => showSettings.set(false)}
    >
        <div
            class="modal-spring flex max-h-[88vh] w-full max-w-md flex-col overflow-hidden rounded-[28px] border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <header class="flex items-center justify-between px-5 pb-2 pt-5 sm:px-6">
                <h2 class="font-display text-lg font-semibold tracking-tight" style="color: var(--text-primary);">
                    Appearance &amp; Library
                </h2>
                <button
                    type="button"
                    class="press-tactile flex h-8 w-8 items-center justify-center rounded-full"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Close Settings"
                    on:click={() => showSettings.set(false)}
                >
                    <X size={16} />
                </button>
            </header>

            <div class="space-y-5 overflow-y-auto px-5 pb-6 pt-3 sm:px-6">
                <!-- Light / Dark Mode -->
                <section>
                    <h3 class="mb-2.5 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Theme
                    </h3>
                    <div class="grid grid-cols-2 gap-2.5">
                        <button
                            type="button"
                            class="flex items-center gap-3 rounded-2xl border p-3.5 text-left transition-all"
                            style="background: {$appSettings.theme === 'light' ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {$appSettings.theme === 'light' ? 'var(--accent)' : 'transparent'};"
                            on:click={() => updateSettings({ theme: 'light' })}
                        >
                            <Sun size={18} style="color: var(--accent);" />
                            <div>
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Light</div>
                                <div class="text-[11px]" style="color: var(--text-tertiary);">Airy gallery</div>
                            </div>
                        </button>
                        <button
                            type="button"
                            class="flex items-center gap-3 rounded-2xl border p-3.5 text-left transition-all"
                            style="background: {$appSettings.theme === 'dark' ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {$appSettings.theme === 'dark' ? 'var(--accent)' : 'transparent'};"
                            on:click={() => updateSettings({ theme: 'dark' })}
                        >
                            <Moon size={18} style="color: var(--accent);" />
                            <div>
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Dark</div>
                                <div class="text-[11px]" style="color: var(--text-tertiary);">Midnight studio</div>
                            </div>
                        </button>
                    </div>
                </section>

                <!-- Material 3 Expressive Surface Tonal Palette -->
                <section>
                    <h3 class="mb-2.5 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Tonal Surface
                    </h3>
                    <div class="grid grid-cols-3 gap-2">
                        {#each PALETTES as pal (pal.id)}
                            {@const active = $appSettings.colorPalette === pal.id}
                            {@const bgTone = $appSettings.theme === 'dark' ? pal.swatchDark : pal.swatchLight}
                            {@const surfTone = $appSettings.theme === 'dark' ? pal.swatchDarkSurface : pal.swatchLightSurface}
                            <button
                                type="button"
                                data-palette-option={pal.id}
                                class="flex items-center gap-2.5 rounded-2xl border px-3 py-2.5 text-left text-xs font-medium transition-all"
                                style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {active ? 'var(--accent)' : 'transparent'}; color: var(--text-primary);"
                                on:click={() => updateSettings({ colorPalette: pal.id })}
                            >
                                <span
                                    class="relative flex h-6 w-6 shrink-0 items-center justify-center overflow-hidden rounded-full border border-black/15 shadow-inner"
                                    style="background: linear-gradient(135deg, {bgTone} 48%, {surfTone} 52%);"
                                >
                                    {#if active}
                                        <Check size={11} style="color: var(--accent);" strokeWidth={3} />
                                    {/if}
                                </span>
                                <span class="truncate text-[11.5px]">{pal.label}</span>
                            </button>
                        {/each}
                    </div>
                </section>

                <!-- Accent Swatches -->
                <section>
                    <h3 class="mb-2.5 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Accent
                    </h3>
                    <div class="flex flex-wrap gap-2">
                        {#each ACCENTS as a (a.id)}
                            {@const active = $appSettings.accentColor === a.id}
                            <button
                                type="button"
                                class="flex items-center gap-2 rounded-full border px-3 py-1.5 text-xs font-medium transition-all"
                                style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {active ? a.hex : 'transparent'}; color: var(--text-primary);"
                                on:click={() => updateSettings({ accentColor: a.id })}
                            >
                                <span class="h-3 w-3 rounded-full" style="background: {a.hex};" />
                                {a.label}
                            </button>
                        {/each}
                    </div>
                </section>

                <!-- Photo-Adaptive M3 Expressive Tinting -->
                <section class="flex items-center justify-between rounded-2xl p-4" style="background: var(--bg-surface);">
                    <div class="pr-3">
                        <div class="text-xs font-semibold" style="color: var(--text-primary);">Dynamic Photo Accent</div>
                        <div class="text-[11px]" style="color: var(--text-tertiary);">
                            Adapt Material 3 accent &amp; glow to active photograph in Detail &amp; Exhibition
                        </div>
                    </div>
                    <button
                        type="button"
                        role="switch"
                        aria-checked={$appSettings.dynamicPhotoTint}
                        data-toggle-dynamic-tint
                        class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors"
                        style="background: {$appSettings.dynamicPhotoTint ? 'var(--accent)' : 'var(--border-strong)'};"
                        on:click={() => updateSettings({ dynamicPhotoTint: !$appSettings.dynamicPhotoTint })}
                    >
                        <span
                            class="inline-block h-4 w-4 rounded-full bg-white shadow transition-transform"
                            style="transform: translateX({$appSettings.dynamicPhotoTint ? '22px' : '4px'});"
                        />
                    </button>
                </section>

                <!-- Frameless Window Controls (Hyprland-style Borderless on Windows/macOS/Linux) -->
                <section class="space-y-2.5 rounded-2xl p-4" style="background: var(--bg-surface);">
                    <div class="flex items-center justify-between gap-2">
                        <div class="flex items-center gap-2">
                            <AppWindow size={14} style="color: var(--accent);" />
                            <div class="text-xs font-semibold" style="color: var(--text-primary);">Frameless Window Controls</div>
                        </div>
                        <span class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">
                            {$windowChromeInfo.isTilingWm ? 'Tiling WM' : $windowChromeInfo.os}
                        </span>
                    </div>
                    <p class="text-[11px]" style="color: var(--text-tertiary);">
                        Carves compact Close, Minimize &amp; Maximize controls into the top-left with zero title bar. Auto-hidden on Hyprland, Sway &amp; i3.
                    </p>
                    <div class="grid grid-cols-3 gap-1.5">
                        {#each WINDOW_CONTROL_MODES as mode (mode.id)}
                            <button
                                type="button"
                                data-window-controls-mode={mode.id}
                                class="rounded-xl border px-2 py-2 text-center text-[11px] font-semibold transition-all"
                                style="background: {$appSettings.windowControlsMode === mode.id ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {$appSettings.windowControlsMode === mode.id ? 'var(--accent)' : 'transparent'}; color: {$appSettings.windowControlsMode === mode.id ? 'var(--accent-text)' : 'var(--text-primary)'};"
                                on:click={() => updateSettings({ windowControlsMode: mode.id })}
                            >
                                {mode.label}
                            </button>
                        {/each}
                    </div>
                </section>

                <!-- Photo Libraries & Collections -->
                <section class="flex items-center justify-between rounded-2xl p-4" style="background: var(--bg-surface);">
                    <div class="pr-3">
                        <div class="text-xs font-semibold" style="color: var(--text-primary);">Library &amp; Folders</div>
                        <div class="text-[11px]" style="color: var(--text-tertiary);">
                            {$sourceDirectories.length} folder{$sourceDirectories.length === 1 ? '' : 's'} · {$albums.length} album{$albums.length === 1 ? '' : 's'}
                        </div>
                    </div>
                    <button
                        type="button"
                        class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                        on:click={() => {
                            showSettings.set(false);
                            showLibraryManager.set(true);
                        }}
                    >
                        <FolderPlus size={13} />
                        Manage
                    </button>
                </section>

                <!-- Sidecar & Recipe Import -->
                <section class="flex items-center justify-between rounded-2xl p-4" style="background: var(--bg-surface);">
                    <div class="pr-3">
                        <div class="text-xs font-semibold" style="color: var(--text-primary);">XMP &amp; Recipe Import</div>
                        <div class="text-[11px]" style="color: var(--text-tertiary);">Import .xmp sidecars or .json recipes</div>
                    </div>
                    <input
                        bind:this={fileInputEl}
                        type="file"
                        accept=".xmp,.json"
                        class="hidden"
                        on:change={handleBrowserRecipeFile}
                    />
                    <button
                        type="button"
                        disabled={isImporting}
                        class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                        style="background: var(--accent); color: var(--accent-on);"
                        on:click={handleCatalogImport}
                    >
                        <FolderArchive size={13} />
                        {isImporting ? 'Importing…' : 'Import'}
                    </button>
                </section>

                <!-- Zero-Cloud LAN Peer Sync (Desktop ↔ Android) -->
                <section class="space-y-3 rounded-2xl p-4" style="background: var(--bg-surface);" data-lan-sync-section>
                    <div class="flex items-center justify-between gap-2">
                        <div class="flex items-center gap-2">
                            <Wifi size={14} style="color: var(--accent);" />
                            <div>
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Zero-Cloud LAN Sync</div>
                                <div class="text-[10.5px]" style="color: var(--text-tertiary);">Pair Desktop &amp; Android over local Wi-Fi</div>
                            </div>
                        </div>
                        <div class="flex items-center gap-1.5">
                            {#if isTauri}
                                <button
                                    type="button"
                                    class="rounded-full px-2.5 py-1 text-[10px] font-semibold transition-opacity hover:opacity-85"
                                    style="background: var(--bg-elevated); color: {lanServerRunning ? 'var(--text-secondary)' : 'var(--accent-text)'};"
                                    on:click={() => {
                                        if (lanServerRunning) {
                                            void stopDesktopLanServer(true);
                                        } else {
                                            lanServerManuallyStopped = false;
                                            void startDesktopLanServer(pairingSession);
                                        }
                                    }}
                                >
                                    {lanServerRunning ? 'Stop' : 'Start'}
                                </button>
                            {/if}
                            <button
                                type="button"
                                class="flex h-7 w-7 items-center justify-center rounded-full transition-opacity hover:opacity-80"
                                style="background: var(--bg-elevated); color: var(--text-secondary);"
                                title="Rotate ephemeral pairing token"
                                on:click={refreshLanPairing}
                            >
                                <RefreshCw size={12} />
                            </button>
                        </div>
                    </div>

                    <div class="flex items-center gap-3 rounded-xl p-2.5" style="background: var(--bg-elevated);">
                        <div class="h-[88px] w-[88px] shrink-0 overflow-hidden rounded-lg bg-white p-1">
                            {@html pairingQrSvg}
                        </div>
                        <div class="min-w-0 flex-1 space-y-1">
                            <div class="flex items-center justify-between gap-2">
                                <div class="text-[10.5px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                                    Pairing PIN
                                </div>
                                {#if lanServerRunning}
                                    <span
                                        class="rounded-full px-2 py-0.5 text-[9.5px] font-semibold"
                                        style="background: var(--accent-subtle); color: var(--accent-text);"
                                    >
                                        {lanConnectedPeer ? 'Paired' : 'Wi-Fi Ready'}
                                    </span>
                                {/if}
                            </div>
                            <div class="font-mono-tech text-base font-bold tracking-[0.18em] tabular-nums" style="color: var(--text-primary);">
                                {pairingSession.pin}
                            </div>
                            <div class="font-mono-tech truncate text-[10px]" style="color: var(--text-tertiary);">
                                {#if pairingSession.host}
                                    {pairingSession.host}:{pairingSession.port} · {pairingSession.peerId}
                                {:else}
                                    {pairingSession.peerId} · Port {pairingSession.port}
                                {/if}
                            </div>
                            {#if lanConnectedPeer}
                                <div class="truncate text-[10px] font-medium" style="color: var(--accent-text);">
                                    Connected: {lanConnectedPeer}
                                </div>
                            {:else if lanServerError}
                                <div class="truncate text-[10px]" style="color: #ef4444;">
                                    {lanServerError}
                                </div>
                            {:else}
                                <div class="truncate text-[10px]" style="color: var(--text-tertiary);">
                                    Auto-Discovery UDP 47832 · Recipes &amp; RAW Wi-Fi Transfer
                                </div>
                            {/if}
                        </div>
                    </div>

                    <div class="grid grid-cols-2 gap-2">
                        <button
                            type="button"
                            data-lan-sync-export
                            class="flex items-center justify-center gap-1.5 rounded-xl py-2 text-[11px] font-semibold transition-opacity hover:opacity-90"
                            style="background: var(--bg-elevated); color: var(--text-primary);"
                            on:click={exportLanSyncBundleFile}
                        >
                            <Download size={12} />
                            Export Bundle
                        </button>
                        <input
                            bind:this={syncInputEl}
                            type="file"
                            accept=".json"
                            class="hidden"
                            on:change={handleImportLanSyncBundle}
                        />
                        <button
                            type="button"
                            data-lan-sync-import
                            class="flex items-center justify-center gap-1.5 rounded-xl py-2 text-[11px] font-semibold transition-opacity hover:opacity-90"
                            style="background: var(--accent-subtle); color: var(--accent-text);"
                            on:click={() => syncInputEl?.click()}
                        >
                            <Upload size={12} />
                            Merge Bundle
                        </button>
                    </div>
                </section>

                <!-- Optional On-Device Neural Models (4 Quantized ONNX Packs · Zero Cloud) -->
                <section class="space-y-2.5 rounded-2xl p-4" style="background: var(--bg-surface);" data-neural-packs-section>
                    <div class="flex items-center justify-between gap-2">
                        <div class="flex items-center gap-2">
                            <Cpu size={14} style="color: var(--accent);" />
                            <div>
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">On-Device AI Model Weights (ONNX)</div>
                                <div class="text-[10.5px]" style="color: var(--text-tertiary);">4 quantized INT8 packs · offline cache (desktop uses fast native engines)</div>
                            </div>
                        </div>
                        <span class="font-mono-tech text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                            {$neuralPacks.filter((p) => p.status === 'installed').length}/{$neuralPacks.length}
                        </span>
                    </div>
                    <div class="space-y-2">
                        {#each $neuralPacks as pack (pack.id)}
                            <div class="rounded-xl p-2.5" style="background: var(--bg-elevated);">
                                <div class="flex items-start justify-between gap-2">
                                    <div class="min-w-0">
                                        <div class="text-xs font-semibold" style="color: var(--text-primary);">{pack.name}</div>
                                        <div class="font-mono-tech text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                                            {pack.sizeMb.toFixed(1)} MB · {pack.runtime}
                                        </div>
                                    </div>
                                    {#if pack.status === 'installed'}
                                        <button
                                            type="button"
                                            data-remove-pack={pack.id}
                                            class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[10.5px] font-semibold whitespace-nowrap"
                                            style="background: var(--bg-surface); color: var(--text-secondary);"
                                            on:click={async () => {
                                                await removeNeuralPack(pack.id);
                                                pushToast(`Removed ${pack.name}`, 'info');
                                            }}
                                        >
                                            <Trash2 size={10} />
                                            Remove
                                        </button>
                                    {:else if pack.status === 'downloading'}
                                        <button
                                            type="button"
                                            data-cancel-pack={pack.id}
                                            class="rounded-full px-2.5 py-1 text-[10.5px] font-semibold whitespace-nowrap"
                                            style="background: var(--bg-surface); color: var(--text-secondary);"
                                            on:click={() => cancelNeuralPackDownload(pack.id)}
                                        >
                                            Cancel · {pack.progress}%
                                        </button>
                                    {:else}
                                        <button
                                            type="button"
                                            data-install-pack={pack.id}
                                            class="rounded-full px-2.5 py-1 text-[10.5px] font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                                            style="background: var(--accent); color: var(--accent-on);"
                                            on:click={async () => {
                                                const ok = await installNeuralPack(pack.id);
                                                if (ok) pushToast(`Cached ${pack.name}`, 'success');
                                            }}
                                        >
                                            {pack.status === 'error' ? 'Retry' : 'Download'}
                                        </button>
                                    {/if}
                                </div>
                                {#if pack.status === 'downloading'}
                                    <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full" style="background: var(--bg-surface);">
                                        <div
                                            class="h-full rounded-full transition-[width] duration-150"
                                            style="width: {pack.progress}%; background: var(--accent);"
                                        ></div>
                                    </div>
                                    <div class="font-mono-tech mt-1 text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                                        {formatBytes(pack.downloadedBytes)} / {formatBytes(pack.expectedBytes)}
                                    </div>
                                {:else}
                                    <div
                                        class="mt-1 text-[10.5px]"
                                        style="color: {pack.status === 'installed' ? 'var(--accent-text)' : pack.status === 'error' ? 'var(--danger)' : 'var(--text-tertiary)'};"
                                    >
                                        {#if pack.status === 'installed'}
                                            Weights cached locally ({formatBytes(pack.downloadedBytes || pack.expectedBytes)}) · {pack.fallbackLabel}
                                        {:else if pack.status === 'error' && pack.error}
                                            {pack.error}
                                        {:else}
                                            {pack.fallbackLabel}
                                        {/if}
                                    </div>
                                {/if}
                            </div>
                        {/each}
                    </div>
                </section>

                <!-- App Auto-Updater (GitHub Releases) -->
                <section class="space-y-3 rounded-2xl p-4" style="background: var(--bg-surface);" data-app-updater-section>
                    <div class="flex items-center justify-between gap-2">
                        <div>
                            <div class="text-xs font-semibold" style="color: var(--text-primary);">Software Updates</div>
                            <div class="font-mono-tech text-[10.5px] tabular-nums" style="color: var(--text-tertiary);">
                                Current version v{$updateState.currentVersion}
                            </div>
                        </div>
                        <button
                            type="button"
                            data-check-updates-btn
                            disabled={$updateState.status === 'checking' || $updateState.status === 'downloading'}
                            class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-[11px] font-semibold whitespace-nowrap transition-opacity hover:opacity-90 disabled:opacity-55"
                            style="background: var(--bg-elevated); color: var(--text-primary);"
                            on:click={() => checkForUpdates({ force: true, silent: false })}
                        >
                            <RefreshCw size={12} class={$updateState.status === 'checking' ? 'animate-spin' : ''} />
                            {$updateState.status === 'checking' ? 'Checking…' : 'Check for Updates'}
                        </button>
                    </div>

                    {#if $updateState.info?.available}
                        <div class="space-y-2 rounded-xl p-3" style="background: var(--bg-elevated);">
                            <div class="flex items-center justify-between gap-2">
                                <div class="min-w-0">
                                    <div class="truncate text-xs font-semibold" style="color: var(--accent-text);">
                                        v{$updateState.info.latestVersion} ready · {$updateState.info.platformLabel}
                                    </div>
                                    <div class="font-mono-tech text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                                        {$updateState.info.assetName || 'Release package'}
                                        {#if $updateState.info.assetSize > 0}
                                            · {formatBytes($updateState.info.assetSize)}
                                        {/if}
                                    </div>
                                </div>
                                {#if $updateState.status === 'ready'}
                                    <button
                                        type="button"
                                        class="rounded-full px-3 py-1 text-[11px] font-semibold whitespace-nowrap"
                                        style="background: var(--accent); color: var(--accent-on);"
                                        on:click={installDownloadedUpdate}
                                    >
                                        Install &amp; Restart
                                    </button>
                                {:else}
                                    <button
                                        type="button"
                                        disabled={$updateState.status === 'downloading' || $updateState.status === 'installing'}
                                        class="rounded-full px-3 py-1 text-[11px] font-semibold whitespace-nowrap disabled:opacity-60"
                                        style="background: var(--accent); color: var(--accent-on);"
                                        on:click={downloadAvailableUpdate}
                                    >
                                        {$updateState.status === 'downloading' ? `${$updateState.progress}%` : 'Download'}
                                    </button>
                                {/if}
                            </div>
                            {#if $updateState.status === 'downloading'}
                                <div class="h-1.5 w-full overflow-hidden rounded-full" style="background: var(--bg-surface);">
                                    <div
                                        class="h-full rounded-full transition-[width] duration-150"
                                        style="width: {$updateState.progress}%; background: var(--accent);"
                                    ></div>
                                </div>
                            {/if}
                        </div>
                    {:else if $updateState.status === 'up-to-date'}
                        <div class="text-[11px]" style="color: var(--accent-text);">
                            You're running the latest GitHub release (v{$updateState.currentVersion}).
                        </div>
                    {:else if $updateState.status === 'error' && $updateState.error}
                        <div class="text-[11px]" style="color: var(--danger);">
                            {$updateState.error}
                        </div>
                    {/if}
                    {#if $updateState.checksumVerified}
                        <div class="flex items-center gap-1.5 text-[11px]" style="color: var(--accent-text);">
                            <ShieldCheck size={13} />
                            SHA-256 release checksum verified
                        </div>
                    {/if}
                </section>

                <!-- Storage & Cache Quota Meter -->
                <section class="space-y-2.5 rounded-2xl p-4" style="background: var(--bg-surface);" data-storage-quota-section>
                    <div class="flex items-center justify-between gap-2">
                        <div class="flex items-center gap-2">
                            <HardDrive size={14} style="color: var(--accent);" />
                            <div>
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Storage &amp; Cache Quota</div>
                                <div class="font-mono-tech text-[10.5px] tabular-nums" style="color: var(--text-tertiary);">
                                    {formatBytes(storageUsage.totalBytes)} local footprint
                                </div>
                            </div>
                        </div>
                        <button
                            type="button"
                            data-prune-cache-btn
                            disabled={pruningCaches}
                            class="rounded-full px-3 py-1 text-[11px] font-semibold whitespace-nowrap transition-opacity hover:opacity-90 disabled:opacity-50"
                            style="background: var(--bg-elevated); color: var(--text-primary);"
                            on:click={handlePruneCaches}
                        >
                            {pruningCaches ? 'Clearing…' : 'Clear Cache'}
                        </button>
                    </div>
                    <div class="flex h-2 w-full overflow-hidden rounded-full" style="background: var(--bg-elevated);">
                        {#if storageUsage.totalBytes > 0}
                            <div
                                style="width: {Math.max(4, Math.round((storageUsage.thumbCacheBytes / storageUsage.totalBytes) * 100))}%; background: var(--accent);"
                                title="Thumbnails"
                            ></div>
                            <div
                                style="width: {Math.round((storageUsage.modelBytes / storageUsage.totalBytes) * 100)}%; background: #8B5CF6;"
                                title="ONNX Models"
                            ></div>
                            <div
                                style="width: {Math.round((storageUsage.updateCacheBytes / storageUsage.totalBytes) * 100)}%; background: #10B981;"
                                title="Update Cache"
                            ></div>
                        {/if}
                    </div>
                    <div class="grid grid-cols-3 gap-2 font-mono-tech text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                        <div>Thumbs: {formatBytes(storageUsage.thumbCacheBytes)}</div>
                        <div>Models: {formatBytes(storageUsage.modelBytes)}</div>
                        <div>Updates: {formatBytes(storageUsage.updateCacheBytes)}</div>
                    </div>
                </section>

                <!-- Replay Interactive Onboarding -->
                <section class="flex items-center justify-between rounded-2xl p-4" style="background: var(--bg-surface);">
                    <div class="pr-3">
                        <div class="text-xs font-semibold" style="color: var(--text-primary);">Welcome Walkthrough</div>
                        <div class="text-[11px]" style="color: var(--text-tertiary);">Tour studio features &amp; local photo import</div>
                    </div>
                    <button
                        type="button"
                        class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                        style="background: var(--bg-elevated); color: var(--text-primary);"
                        on:click={() => {
                            showSettings.set(false);
                            showOnboarding.set(true);
                        }}
                    >
                        <Compass size={13} style="color: var(--accent-text);" />
                        Replay Tour
                    </button>
                </section>
            </div>
        </div>
    </div>
{/if}

<LanConflictModal
    open={showConflictModal}
    deviceName={pendingIncomingBundle?.deviceName ?? 'Galleria Android'}
    conflicts={pendingConflicts}
    on:close={() => {
        showConflictModal = false;
        pendingConflicts = [];
        pendingIncomingBundle = null;
    }}
    on:resolve={handleResolveLanConflicts}
/>
