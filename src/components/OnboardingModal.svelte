<script lang="ts">
    import { onMount } from 'svelte';
    import {
        showOnboarding,
        showLibraryManager,
        appSettings,
        updateSettings,
        isTauri,
        selectLibrary,
        importLocalFiles,
        activeWorkspace,
        pushToast,
        type ColorPalette,
    } from '../lib/store';
    import { shouldAutoOpenOnboarding } from '../lib/stores/libraryImport';
    import {
        X,
        ChevronLeft,
        ChevronRight,
        Sun,
        Moon,
        LayoutDashboard,
        SlidersHorizontal,
        Frame,
        FolderPlus,
        ImagePlus,
        Sparkles,
        Command,
        Check,
    } from 'lucide-svelte';

    const ONBOARDING_STORAGE_KEY = 'galleria_onboarding_done';

    let step = 0;
    let folderInputEl: HTMLInputElement;
    let filesInputEl: HTMLInputElement;

    function directoryPicker(node: HTMLInputElement) {
        node.setAttribute('webkitdirectory', '');
        node.setAttribute('directory', '');
    }

    const PALETTES: Array<{ id: ColorPalette; label: string; light: string; dark: string }> = [
        { id: 'default', label: 'Pure', light: '#F6F7FB', dark: '#0E1015' },
        { id: 'lavender', label: 'Lavender', light: '#E3DBF5', dark: '#282241' },
        { id: 'sage', label: 'Sage', light: '#D9E9E0', dark: '#1F3129' },
        { id: 'coral', label: 'Coral', light: '#F2DDD5', dark: '#342320' },
        { id: 'ocean', label: 'Ocean', light: '#D6E6F7', dark: '#1C2C42' },
        { id: 'mauve', label: 'Mauve', light: '#EDD9E4', dark: '#34222F' },
    ];

    const TOTAL_STEPS = 5;

    function finishOnboarding() {
        try {
            localStorage.setItem(ONBOARDING_STORAGE_KEY, '1');
        } catch {
            // Ignore storage errors
        }
        showOnboarding.set(false);
        step = 0;
    }

    function nextStep() {
        if (step < TOTAL_STEPS - 1) step += 1;
        else finishOnboarding();
    }

    function prevStep() {
        if (step > 0) step -= 1;
    }

    async function handleImportFolder() {
        if (isTauri) {
            finishOnboarding();
            await selectLibrary();
            return;
        }
        folderInputEl?.click();
    }

    function handleAddPhotos() {
        filesInputEl?.click();
    }

    async function handlePickedFiles(e: Event, fallbackFolder: string) {
        const input = e.currentTarget as HTMLInputElement;
        const files = input.files;
        if (!files || files.length === 0) return;
        const { importedCount, folderName } = await importLocalFiles(files, fallbackFolder);
        input.value = '';
        if (importedCount > 0) {
            activeWorkspace.set('gallery');
            pushToast(`Imported ${importedCount} local item${importedCount === 1 ? '' : 's'} from “${folderName}”`, 'success');
            finishOnboarding();
        } else {
            pushToast('No supported image or video files were found.', 'warning');
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if (!$showOnboarding) return;
        if (e.key === 'Escape') finishOnboarding();
        else if (e.key === 'ArrowRight') nextStep();
        else if (e.key === 'ArrowLeft') prevStep();
    }

    onMount(() => {
        if (typeof window === 'undefined') return;
        const stored = window.localStorage.getItem(ONBOARDING_STORAGE_KEY);
        if (shouldAutoOpenOnboarding(window.location.search, stored)) {
            step = 0;
            showOnboarding.set(true);
        }
    });
</script>

<svelte:window on:keydown={handleKeydown} />

<input
    bind:this={folderInputEl}
    use:directoryPicker
    type="file"
    multiple
    accept="image/*,video/*"
    class="hidden"
    aria-hidden="true"
    on:change={(e) => handlePickedFiles(e, 'My Folder')}
/>
<input
    bind:this={filesInputEl}
    type="file"
    multiple
    accept="image/*,video/*"
    class="hidden"
    aria-hidden="true"
    on:change={(e) => handlePickedFiles(e, 'Local Imports')}
/>

{#if $showOnboarding}
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
    <div
        class="fixed inset-0 z-[1150] flex items-center justify-center bg-black/50 p-3 backdrop-blur-md sm:p-6"
        role="dialog"
        aria-modal="true"
        aria-label="Welcome to Galleria"
        data-onboarding-modal
        on:click|self={finishOnboarding}
    >
        <div
            class="flex max-h-[90vh] w-full max-w-xl flex-col overflow-hidden rounded-[30px] border shadow-2xl transition-colors duration-300"
            style="background: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
        >
            <!-- Top bar: Step indicator + Prominent Skip -->
            <header class="flex items-center justify-between gap-3 px-5 pb-2 pt-5 sm:px-7">
                <div class="flex items-center gap-1.5" aria-label="Onboarding progress">
                    {#each Array(TOTAL_STEPS) as _, idx}
                        <button
                            type="button"
                            class="h-1.5 rounded-full transition-all duration-300"
                            style="width: {idx === step ? '26px' : '8px'}; background: {idx === step ? 'var(--accent)' : idx < step ? 'var(--accent-subtle)' : 'var(--border-default)'};"
                            aria-label="Go to step {idx + 1}"
                            on:click={() => (step = idx)}
                        />
                    {/each}
                    <span class="ml-2 font-mono-tech text-[11px]" style="color: var(--text-tertiary);">
                        {step + 1} / {TOTAL_STEPS}
                    </span>
                </div>

                <div class="flex items-center gap-2">
                    <button
                        type="button"
                        data-onboarding-skip
                        class="rounded-full px-3.5 py-1.5 text-xs font-semibold transition-colors hover:opacity-85"
                        style="background: var(--bg-surface); color: var(--text-secondary);"
                        on:click={finishOnboarding}
                    >
                        Skip
                    </button>
                    <button
                        type="button"
                        class="flex h-8 w-8 items-center justify-center rounded-full transition-colors"
                        style="background: var(--bg-surface); color: var(--text-tertiary);"
                        aria-label="Close Welcome Tour"
                        on:click={finishOnboarding}
                    >
                        <X size={15} />
                    </button>
                </div>
            </header>

            <!-- Step Content -->
            <div class="flex-1 overflow-y-auto px-5 py-4 sm:px-7">
                {#if step === 0}
                    <div class="space-y-5">
                        <div class="flex items-center gap-3">
                            <span
                                class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl"
                                style="background: var(--accent-subtle); color: var(--accent-text);"
                            >
                                <Sparkles size={22} />
                            </span>
                            <div>
                                <p class="font-mono-tech text-[10px] uppercase tracking-[0.16em]" style="color: var(--accent-text);">
                                    Galleria Studio
                                </p>
                                <h2 class="font-display text-2xl font-semibold tracking-tight sm:text-[26px]" style="color: var(--text-primary);">
                                    Your local-first photo sanctuary
                                </h2>
                            </div>
                        </div>

                        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
                            Browse edge-to-edge photography, develop non-destructively in LightCraft v0.21, craft archival EXIF frames, and host gallery exhibitions—all on your own device.
                        </p>

                        <!-- Interactive Live Theme & Tonal Surface Preview -->
                        <div class="space-y-3 rounded-3xl p-4" style="background: var(--bg-surface);">
                            <div class="flex flex-wrap items-center justify-between gap-2">
                                <span class="text-xs font-semibold" style="color: var(--text-primary);">
                                    Try your Material 3 Tonal Surface live
                                </span>
                                <div class="flex items-center gap-1 rounded-full p-1" style="background: var(--bg-elevated);">
                                    <button
                                        type="button"
                                        class="flex items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold transition-colors"
                                        style="background: {$appSettings.theme === 'light' ? 'var(--accent-subtle)' : 'transparent'}; color: {$appSettings.theme === 'light' ? 'var(--accent-text)' : 'var(--text-tertiary)'};"
                                        on:click={() => updateSettings({ theme: 'light' })}
                                    >
                                        <Sun size={12} /> Light
                                    </button>
                                    <button
                                        type="button"
                                        class="flex items-center gap-1 rounded-full px-3 py-1 text-[11px] font-semibold transition-colors"
                                        style="background: {$appSettings.theme === 'dark' ? 'var(--accent-subtle)' : 'transparent'}; color: {$appSettings.theme === 'dark' ? 'var(--accent-text)' : 'var(--text-tertiary)'};"
                                        on:click={() => updateSettings({ theme: 'dark' })}
                                    >
                                        <Moon size={12} /> Dark
                                    </button>
                                </div>
                            </div>

                            <div class="grid grid-cols-3 gap-2 sm:grid-cols-6">
                                {#each PALETTES as pal (pal.id)}
                                    {@const active = $appSettings.colorPalette === pal.id}
                                    <button
                                        type="button"
                                        data-onboarding-palette={pal.id}
                                        class="flex flex-col items-center gap-1.5 rounded-2xl border py-2.5 text-[11px] font-medium transition-all"
                                        style="background: {active ? 'var(--bg-elevated)' : 'transparent'}; border-color: {active ? 'var(--accent)' : 'transparent'}; color: var(--text-primary);"
                                        on:click={() => updateSettings({ colorPalette: pal.id })}
                                    >
                                        <span
                                            class="flex h-7 w-7 items-center justify-center rounded-full border border-black/15 shadow-inner"
                                            style="background: {$appSettings.theme === 'dark' ? pal.dark : pal.light};"
                                        >
                                            {#if active}
                                                <Check size={12} style="color: var(--accent);" strokeWidth={3} />
                                            {/if}
                                        </span>
                                        <span>{pal.label}</span>
                                    </button>
                                {/each}
                            </div>
                        </div>
                    </div>

                {:else if step === 1}
                    <div class="space-y-4">
                        <div class="flex items-center gap-3">
                            <span
                                class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                style="background: var(--accent-subtle); color: var(--accent-text);"
                            >
                                <LayoutDashboard size={20} />
                            </span>
                            <div>
                                <p class="font-mono-tech text-[10px] uppercase tracking-[0.16em]" style="color: var(--accent-text);">
                                    Expressive Gallery &amp; Pro Culling
                                </p>
                                <h2 class="font-display text-2xl font-semibold tracking-tight" style="color: var(--text-primary);">
                                    Five museum-grade views &amp; instant ⌘K
                                </h2>
                            </div>
                        </div>

                        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
                            Switch seamlessly between <strong>Expressive</strong> justified rows with monumental date breaks, <strong>Mosaic</strong>, <strong>Museum Wall</strong>, <strong>Analog Contact Sheet</strong>, and <strong>EXIF List</strong>.
                        </p>

                        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                            <div class="rounded-2xl p-3.5" style="background: var(--bg-surface);">
                                <div class="flex items-center gap-2 text-xs font-semibold" style="color: var(--text-primary);">
                                    <Command size={14} style="color: var(--accent-text);" />
                                    Spotlight Command Palette
                                </div>
                                <p class="mt-1 text-[11.5px] leading-relaxed" style="color: var(--text-secondary);">
                                    Press <kbd class="font-mono-tech rounded px-1.5 py-0.5 text-[10px]" style="background: var(--bg-elevated);">⌘K</kbd> anywhere to jump between workspaces, apply film recipes, or filter by camera.
                                </p>
                            </div>
                            <div class="rounded-2xl p-3.5" style="background: var(--bg-surface);">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">
                                    Rapid Keyboard Culling
                                </div>
                                <p class="mt-1 text-[11.5px] leading-relaxed" style="color: var(--text-secondary);">
                                    Use <kbd class="font-mono-tech rounded px-1 py-0.5 text-[10px]" style="background: var(--bg-elevated);">P</kbd> Pick, <kbd class="font-mono-tech rounded px-1 py-0.5 text-[10px]" style="background: var(--bg-elevated);">X</kbd> Reject, <kbd class="font-mono-tech rounded px-1 py-0.5 text-[10px]" style="background: var(--bg-elevated);">1–5</kbd> Stars, and <kbd class="font-mono-tech rounded px-1 py-0.5 text-[10px]" style="background: var(--bg-elevated);">S</kbd> Side-by-Side Survey.
                                </p>
                            </div>
                        </div>
                    </div>

                {:else if step === 2}
                    <div class="space-y-4">
                        <div class="flex items-center gap-3">
                            <span
                                class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                style="background: var(--accent-subtle); color: var(--accent-text);"
                            >
                                <SlidersHorizontal size={20} />
                            </span>
                            <div>
                                <p class="font-mono-tech text-[10px] uppercase tracking-[0.16em]" style="color: var(--accent-text);">
                                    LightCraft v0.21 Darkroom
                                </p>
                                <h2 class="font-display text-2xl font-semibold tracking-tight" style="color: var(--text-primary);">
                                    Precision color, masks &amp; film recipes
                                </h2>
                            </div>
                        </div>

                        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
                            Open any photograph in Darkroom for GPU-accelerated scrubbing, real-time RGB histograms, non-destructive film recipes, and batch-syncing edits across sets.
                        </p>

                        <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
                            <div class="rounded-2xl p-3.5" style="background: var(--bg-surface);">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Masks &amp; Rubylith</div>
                                <p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
                                    AI Subject/Sky, Brush, Linear &amp; Radial masks with <kbd class="font-mono-tech">O</kbd> overlay.
                                </p>
                            </div>
                            <div class="rounded-2xl p-3.5" style="background: var(--bg-surface);">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">200% Loupe &amp; Clip</div>
                                <p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
                                    Press <kbd class="font-mono-tech">Z</kbd> to inspect fine grain and <kbd class="font-mono-tech">J</kbd> for shadow/highlight warnings.
                                </p>
                            </div>
                            <div class="rounded-2xl p-3.5" style="background: var(--bg-surface);">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">Live Film Recipes</div>
                                <p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
                                    Hover any film stock thumbnail to preview instantly, plus XMP sidecar export.
                                </p>
                            </div>
                        </div>
                    </div>

                {:else if step === 3}
                    <div class="space-y-4">
                        <div class="flex items-center gap-3">
                            <span
                                class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                style="background: var(--accent-subtle); color: var(--accent-text);"
                            >
                                <Frame size={20} />
                            </span>
                            <div>
                                <p class="font-mono-tech text-[10px] uppercase tracking-[0.16em]" style="color: var(--accent-text);">
                                    Presentation &amp; Print Craft
                                </p>
                                <h2 class="font-display text-2xl font-semibold tracking-tight" style="color: var(--text-primary);">
                                    Frame Atelier, Boards &amp; Exhibition
                                </h2>
                            </div>
                        </div>

                        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
                            Use the floating bottom pill to glide from Photos into bespoke print framing, editorial spreads, and ambient-lit exhibition rooms.
                        </p>

                        <div class="space-y-2">
                            <div class="flex items-center justify-between rounded-2xl px-4 py-3" style="background: var(--bg-surface);">
                                <div>
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Frame Atelier</div>
                                    <div class="text-[11px]" style="color: var(--text-secondary);">Leica, Fuji, Polaroid &amp; Museum Mat borders + handwritten signature pad</div>
                                </div>
                                <span class="font-mono-tech text-[10px] font-semibold" style="color: var(--accent-text);">F</span>
                            </div>
                            <div class="flex items-center justify-between rounded-2xl px-4 py-3" style="background: var(--bg-surface);">
                                <div>
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Editorial Boards</div>
                                    <div class="text-[11px]" style="color: var(--text-secondary);">Diptychs, triptychs &amp; 3-slide seamless 4:5 Instagram carousel export</div>
                                </div>
                                <span class="font-mono-tech text-[10px] font-semibold" style="color: var(--accent-text);">B</span>
                            </div>
                            <div class="flex items-center justify-between rounded-2xl px-4 py-3" style="background: var(--bg-surface);">
                                <div>
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Exhibition Mode</div>
                                    <div class="text-[11px]" style="color: var(--text-secondary);">Photo-adaptive ambient lighting, daylight/warm-spot moods &amp; Auto Walk</div>
                                </div>
                                <span class="font-mono-tech text-[10px] font-semibold" style="color: var(--accent-text);">E</span>
                            </div>
                        </div>
                    </div>

                {:else}
                    <div class="space-y-4">
                        <div class="flex items-center gap-3">
                            <span
                                class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                style="background: var(--accent-subtle); color: var(--accent-text);"
                            >
                                <FolderPlus size={20} />
                            </span>
                            <div>
                                <p class="font-mono-tech text-[10px] uppercase tracking-[0.16em]" style="color: var(--accent-text);">
                                    Import Your Own Library
                                </p>
                                <h2 class="font-display text-2xl font-semibold tracking-tight" style="color: var(--text-primary);">
                                    Bring in your local photos anytime
                                </h2>
                            </div>
                        </div>

                        <p class="text-sm leading-relaxed" style="color: var(--text-secondary);">
                            Start immediately with your own local folder or individual images, or explore the curated demo showcase first. You can open <strong>Library</strong> in the top-right header anytime to add folders or create albums.
                        </p>

                        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                            <button
                                type="button"
                                data-onboarding-import-folder
                                class="flex items-center gap-3 rounded-2xl border p-4 text-left transition-all hover:opacity-95"
                                style="background: var(--accent-subtle); border-color: var(--accent);"
                                on:click={handleImportFolder}
                            >
                                <span
                                    class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                                    style="background: var(--accent); color: var(--accent-on);"
                                >
                                    <FolderPlus size={18} />
                                </span>
                                <div>
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Import Local Folder</div>
                                    <div class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">Pick a directory of photos &amp; videos</div>
                                </div>
                            </button>

                            <button
                                type="button"
                                data-onboarding-add-photos
                                class="flex items-center gap-3 rounded-2xl border p-4 text-left transition-all hover:opacity-95"
                                style="background: var(--bg-surface); border-color: var(--border-subtle);"
                                on:click={handleAddPhotos}
                            >
                                <span
                                    class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                                    style="background: var(--bg-elevated); color: var(--accent-text);"
                                >
                                    <ImagePlus size={18} />
                                </span>
                                <div>
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Add Photos / Videos</div>
                                    <div class="mt-0.5 text-[11px]" style="color: var(--text-tertiary);">Select one or more local files</div>
                                </div>
                            </button>
                        </div>

                        <button
                            type="button"
                            class="w-full rounded-2xl border px-4 py-2.5 text-center text-xs font-medium transition-colors hover:opacity-90"
                            style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-secondary);"
                            on:click={() => {
                                finishOnboarding();
                                showLibraryManager.set(true);
                            }}
                        >
                            Or open Library Manager to create custom albums
                        </button>
                    </div>
                {/if}
            </div>

            <!-- Footer Controls -->
            <footer
                class="flex items-center justify-between gap-3 border-t px-5 py-4 sm:px-7"
                style="border-color: var(--border-subtle);"
            >
                <button
                    type="button"
                    disabled={step === 0}
                    class="flex items-center gap-1 rounded-full px-3.5 py-2 text-xs font-semibold transition-opacity disabled:opacity-30"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    on:click={prevStep}
                >
                    <ChevronLeft size={14} />
                    Back
                </button>

                <button
                    type="button"
                    data-onboarding-next
                    class="flex items-center gap-1.5 rounded-full px-5 py-2 text-xs font-semibold transition-opacity hover:opacity-90"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={nextStep}
                >
                    {#if step < TOTAL_STEPS - 1}
                        Next
                        <ChevronRight size={14} />
                    {:else}
                        Explore Gallery
                    {/if}
                </button>
            </footer>
        </div>
    </div>
{/if}
