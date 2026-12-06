<script lang="ts">
    import { createEventDispatcher, onMount, tick } from 'svelte';
    import {
        photos,
        activeWorkspace,
        galleryViewMode,
        toggleTheme,
        showSettings,
        showLibraryManager,
        showOnboarding,
        showChronicleAtlas,
        showCuratorDesk,
        showSurveyCompare,
        surveyPhotoIds,
        activeFrameRecipe,
        pushToast,
        type Photo,
        type StudioWorkspace,
        type GalleryViewMode,
    } from '../lib/store';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { filterPresets } from '../lib/editing/adjustments';
    import { FRAME_TEMPLATES } from '../lib/framing/frameEngine';
    import {
        filterAndRankCommands,
        type CommandItem,
    } from '../lib/commands/commandRegistry';
    import {
        Search,
        CornerDownLeft,
        Sparkles,
        SlidersHorizontal,
        Frame,
        LayoutGrid,
        Presentation,
        Sun,
        Settings,
        Compass,
        Columns2,
        Film,
        Image as ImageIcon,
    } from 'lucide-svelte';

    export let open = false;

    const dispatch = createEventDispatcher<{
        close: void;
        switchWorkspace: StudioWorkspace;
        openDarkroom: Photo;
        openAtelier: Photo;
        openDetail: Photo;
        applyRecipeFromPalette: string;
    }>();

    let query = '';
    let selectedIndex = 0;
    let inputEl: HTMLInputElement;
    let wasOpen = false;

    $: if (open && !wasOpen) {
        wasOpen = true;
        query = '';
        selectedIndex = 0;
        tick().then(() => inputEl?.focus());
    } else if (!open && wasOpen) {
        wasOpen = false;
    }

    function runAndClose(fn: () => void) {
        open = false;
        dispatch('close');
        fn();
    }

    $: allCommands = buildCommands($photos);
    $: visibleCommands = filterAndRankCommands(allCommands, query, 14);
    $: if (selectedIndex >= visibleCommands.length) {
        selectedIndex = Math.max(0, visibleCommands.length - 1);
    }

    function buildCommands(photoList: Photo[]): CommandItem[] {
        const items: CommandItem[] = [
            // Studio navigation
            {
                id: 'ws-gallery',
                title: 'Go to Photos Gallery',
                subtitle: 'Browse mosaic, museum wall & contact sheet',
                group: 'Studio',
                shortcut: 'G',
                keywords: ['home', 'library', 'photos'],
                run: () => dispatch('switchWorkspace', 'gallery'),
            },
            {
                id: 'ws-darkroom',
                title: 'Open Darkroom Editor',
                subtitle: 'LightCraft v0.21 color grading, masks & tone curve',
                group: 'Studio',
                shortcut: 'D',
                keywords: ['edit', 'develop', 'raw', 'histogram'],
                run: () => {
                    if (photoList[0]) dispatch('openDarkroom', photoList[0]);
                    else dispatch('switchWorkspace', 'darkroom');
                },
            },
            {
                id: 'ws-atelier',
                title: 'Open Frame Atelier',
                subtitle: 'EXIF borders, camera emblems & signature watermarks',
                group: 'Studio',
                shortcut: 'F',
                keywords: ['border', 'leica', 'fuji', 'polaroid', 'watermark'],
                run: () => dispatch('switchWorkspace', 'atelier'),
            },
            {
                id: 'ws-storyboards',
                title: 'Open Editorial Boards',
                subtitle: 'Diptychs, triptychs, zine spreads & 4:5 carousels',
                group: 'Studio',
                shortcut: 'B',
                keywords: ['collage', 'storyboard', 'carousel', 'instagram'],
                run: () => dispatch('switchWorkspace', 'storyboards'),
            },
            {
                id: 'ws-exhibition',
                title: 'Start Exhibition Mode',
                subtitle: 'Full-screen museum wall with ambient lighting',
                group: 'Studio',
                shortcut: 'E',
                keywords: ['slideshow', 'present', 'museum'],
                run: () => dispatch('switchWorkspace', 'exhibition'),
            },

            // Gallery views & utilities
            ...([
                { id: 'expressive', label: 'Expressive View', desc: 'Justified aspect-ratio rows with monumental date breaks' },
                { id: 'mosaic', label: 'Mosaic View', desc: 'Apple Photos expressive masonry grid' },
                { id: 'wall', label: 'Museum Wall View', desc: 'Spacious gallery print presentation' },
                { id: 'contact', label: 'Contact Sheet View', desc: 'Analog 35mm darkroom proof sheet' },
                { id: 'list', label: 'EXIF Metadata List', desc: 'Detailed table with stars and exposure telemetry' },
            ] as Array<{ id: GalleryViewMode; label: string; desc: string }>).map((vm) => ({
                id: `view-${vm.id}`,
                title: `Switch to ${vm.label}`,
                subtitle: vm.desc,
                group: 'Gallery' as const,
                keywords: ['layout', 'view', vm.id],
                run: () => {
                    activeWorkspace.set('gallery');
                    galleryViewMode.set(vm.id);
                    pushToast(`Switched to ${vm.label}`, 'info');
                },
            })),

            {
                id: 'lib-manage',
                title: 'Library & Folders (Import / Create Album)',
                subtitle: 'Import a local folder, add photos, or create a new album',
                group: 'Gallery',
                keywords: ['library', 'folder', 'import', 'add', 'scan', 'album', 'create'],
                run: () => {
                    showLibraryManager.set(true);
                },
            },
            {
                id: 'app-onboarding',
                title: 'Replay Welcome Tour',
                subtitle: 'Interactive walkthrough of Galleria features & local import',
                group: 'Appearance',
                keywords: ['onboarding', 'tour', 'welcome', 'guide', 'help'],
                run: () => {
                    showOnboarding.set(true);
                },
            },

            {
                id: 'tool-compare',
                title: 'Compare Side-by-Side (Survey)',
                subtitle: 'Inspect up to 4 photographs together',
                group: 'Gallery',
                shortcut: 'S',
                keywords: ['cull', 'survey', 'compare'],
                run: () => {
                    surveyPhotoIds.set(photoList.slice(0, 2).map((p) => p.id));
                    showSurveyCompare.set(true);
                },
            },
            {
                id: 'tool-atlas',
                title: 'Open Chronicle Atlas',
                subtitle: 'Browse library by chapter & timeline',
                group: 'Gallery',
                keywords: ['timeline', 'dates', 'chapters'],
                run: () => showChronicleAtlas.set(true),
            },
            {
                id: 'tool-curator',
                title: 'Open Curator Desk',
                subtitle: 'Smart selections & exhibition curation',
                group: 'Gallery',
                keywords: ['picks', 'curate', 'highlights'],
                run: () => showCuratorDesk.set(true),
            },

            // Appearance
            {
                id: 'app-theme',
                title: 'Toggle Light / Dark Mode',
                subtitle: 'Switch between Airy Gallery and Midnight Studio',
                group: 'Appearance',
                keywords: ['theme', 'dark', 'light', 'night'],
                run: () => toggleTheme(),
            },
            {
                id: 'app-settings',
                title: 'Open Appearance & Library Settings',
                subtitle: 'M3 tonal palettes, dynamic photo accent & catalog import',
                group: 'Appearance',
                shortcut: ',',
                keywords: ['palette', 'lavender', 'sage', 'accent', 'dynamic'],
                run: () => showSettings.set(true),
            },

            // Frame Atelier templates
            ...FRAME_TEMPLATES.slice(0, 6).map((t) => ({
                id: `frame-${t.id}`,
                title: `Frame: ${t.name}`,
                subtitle: t.subtitle,
                group: 'Frames' as const,
                keywords: ['frame', 'border', t.name.toLowerCase()],
                run: () => {
                    activeFrameRecipe.update((r) => ({
                        ...r,
                        template: t.id,
                        paperColor: t.defaultPaper,
                        inkColor: t.defaultInk,
                        accentColor: t.defaultAccent,
                        borderWidth: t.defaultBorder,
                        bottomChinExtra: t.defaultChin,
                    }));
                    dispatch('switchWorkspace', 'atelier');
                    pushToast(`Loaded ${t.name} frame`, 'success');
                },
            })),

            // Curated Film Recipes
            ...filterPresets.slice(0, 8).map((preset) => ({
                id: `recipe-${preset.id}`,
                title: `Recipe: ${preset.name}`,
                subtitle: `${preset.stockCode || 'LUT'} · ${preset.category}`,
                group: 'Darkroom' as const,
                keywords: ['film', 'lut', 'preset', preset.category, preset.stockCode || ''],
                run: () => dispatch('applyRecipeFromPalette', preset.id),
            })),

            // Jump to individual photographs
            ...photoList.map((p) => {
                const rec = getCuratedRecord(p.id);
                return {
                    id: `photo-${p.id}`,
                    title: rec?.title || p.filename,
                    subtitle: rec ? `${rec.camera} · ${rec.location} · ${rec.focalLength}` : p.filename,
                    group: 'Photos' as const,
                    keywords: [rec?.camera || '', rec?.location || '', rec?.filmStock || '', p.filename],
                    run: () => dispatch('openDetail', p),
                };
            }),
        ];

        return items;
    }

    function handleKeydown(e: KeyboardEvent) {
        if (!open) return;
        if (e.key === 'Escape') {
            e.preventDefault();
            open = false;
            dispatch('close');
        } else if (e.key === 'ArrowDown') {
            e.preventDefault();
            selectedIndex = (selectedIndex + 1) % Math.max(1, visibleCommands.length);
        } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            selectedIndex = (selectedIndex - 1 + Math.max(1, visibleCommands.length)) % Math.max(1, visibleCommands.length);
        } else if (e.key === 'Enter' && visibleCommands[selectedIndex]) {
            e.preventDefault();
            runAndClose(visibleCommands[selectedIndex].run);
        }
    }

    function iconForGroup(group: CommandItem['group']) {
        switch (group) {
            case 'Darkroom':
                return Film;
            case 'Frames':
                return Frame;
            case 'Gallery':
                return LayoutGrid;
            case 'Appearance':
                return Sun;
            case 'Photos':
                return ImageIcon;
            default:
                return Sparkles;
        }
    }

    onMount(() => {
        const onGlobalKey = (e: KeyboardEvent) => {
            if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault();
                open = !open;
                if (!open) dispatch('close');
            }
        };
        window.addEventListener('keydown', onGlobalKey);
        return () => window.removeEventListener('keydown', onGlobalKey);
    });
</script>

{#if open}
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
    <div
        class="backdrop-enter fixed inset-0 z-[1200] flex items-start justify-center bg-black/45 px-4 pt-[12vh] backdrop-blur-md"
        role="dialog"
        aria-modal="true"
        aria-label="Command Palette"
        on:click|self={() => {
            open = false;
            dispatch('close');
        }}
    >
        <div
            class="modal-spring w-full max-w-xl overflow-hidden rounded-[28px] border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
        >
            <!-- Search Input Header -->
            <div
                class="flex items-center gap-3 border-b px-5 py-4"
                style="border-color: var(--border-subtle);"
            >
                <Search size={18} style="color: var(--accent);" />
                <input
                    bind:this={inputEl}
                    bind:value={query}
                    type="text"
                    placeholder="Jump to studio, film recipe, frame, or photograph…"
                    aria-label="Command Palette Search"
                    class="min-w-0 flex-1 bg-transparent text-[15px] font-medium outline-none"
                    style="color: var(--text-primary);"
                    on:keydown={handleKeydown}
                />
                <kbd
                    class="rounded-full px-2.5 py-0.5 font-mono-tech text-[10px] font-semibold"
                    style="background: var(--bg-surface); color: var(--text-tertiary);"
                >
                    ESC
                </kbd>
            </div>

            <!-- Results List -->
            <div class="max-h-[54vh] overflow-y-auto p-2.5">
                {#if visibleCommands.length === 0}
                    <div class="py-10 text-center text-xs" style="color: var(--text-tertiary);">
                        No matching commands for “{query}”
                    </div>
                {:else}
                    {#each visibleCommands as cmd, idx (cmd.id)}
                        {@const active = idx === selectedIndex}
                        <button
                            type="button"
                            data-command-id={cmd.id}
                            class="flex w-full items-center justify-between gap-3 rounded-2xl px-3.5 py-2.5 text-left transition-colors"
                            style="background: {active ? 'var(--accent-subtle)' : 'transparent'};"
                            on:mouseenter={() => (selectedIndex = idx)}
                            on:click={() => runAndClose(cmd.run)}
                        >
                            <div class="flex min-w-0 items-center gap-3">
                                <span
                                    class="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl"
                                    style="background: {active ? 'var(--accent)' : 'var(--bg-surface)'}; color: {active ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                >
                                    <svelte:component this={iconForGroup(cmd.group)} size={14} />
                                </span>
                                <div class="min-w-0">
                                    <div
                                        class="truncate text-[13px] font-semibold"
                                        style="color: {active ? 'var(--accent-text)' : 'var(--text-primary)'};"
                                    >
                                        {cmd.title}
                                    </div>
                                    {#if cmd.subtitle}
                                        <div class="truncate text-[11px]" style="color: var(--text-tertiary);">
                                            {cmd.subtitle}
                                        </div>
                                    {/if}
                                </div>
                            </div>
                            <div class="flex shrink-0 items-center gap-2">
                                <span
                                    class="rounded-full px-2 py-0.5 text-[10px] font-medium"
                                    style="background: var(--bg-surface); color: var(--text-tertiary);"
                                >
                                    {cmd.group}
                                </span>
                                {#if cmd.shortcut}
                                    <kbd
                                        class="font-mono-tech rounded-md px-1.5 py-0.5 text-[10px] font-semibold"
                                        style="background: var(--bg-base); color: var(--text-secondary);"
                                    >
                                        {cmd.shortcut}
                                    </kbd>
                                {/if}
                            </div>
                        </button>
                    {/each}
                {/if}
            </div>

            <!-- Quiet Footer Hints -->
            <footer
                class="flex items-center justify-between border-t px-5 py-2.5 text-[11px]"
                style="border-color: var(--border-subtle); color: var(--text-tertiary);"
            >
                <div class="flex items-center gap-3">
                    <span class="inline-flex items-center gap-1">
                        <CornerDownLeft size={11} /> Execute
                    </span>
                    <span>↑↓ Navigate</span>
                </div>
                <span class="font-mono-tech text-[10px]">⌘K / Ctrl+K</span>
            </footer>
        </div>
    </div>
{/if}
