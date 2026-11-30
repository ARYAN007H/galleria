<script lang="ts">
    import {
        appSettings,
        updateSettings,
        showSettings,
        showLibraryManager,
        showOnboarding,
        invokeCommand,
        isTauri,
        pickFile,
        saveCustomPreset,
        sourceDirectories,
        albums,
        pushToast,
        type AccentColor,
        type ColorPalette,
    } from '../lib/store';
    import { applyDevelopSettings, isDevelopSettings } from '../lib/editing/developSettings';
    import { X, Sun, Moon, FolderArchive, FolderPlus, Compass, Check } from 'lucide-svelte';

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

    let isImporting = false;
    let fileInputEl: HTMLInputElement;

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
            } else {
                pushToast('XMP sidecar parsing requires the Galleria desktop app.', 'info');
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
        class="fixed inset-0 z-[980] flex items-center justify-center bg-black/45 p-3 backdrop-blur-md sm:p-4"
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
        on:click|self={() => showSettings.set(false)}
    >
        <div
            class="flex max-h-[88vh] w-full max-w-md flex-col overflow-hidden rounded-[28px] border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <header class="flex items-center justify-between px-5 pb-2 pt-5 sm:px-6">
                <h2 class="font-display text-lg font-semibold tracking-tight" style="color: var(--text-primary);">
                    Appearance &amp; Library
                </h2>
                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full transition-colors"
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
