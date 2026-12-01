<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import {
        filteredPhotos,
        photos,
        filters,
        albums,
        activeAlbumId,
        clearActiveAlbum,
        isIndexing,
        searchQuery,
        appSettings,
        toggleTheme,
        showSettings,
        showLibraryManager,
        showChronicleAtlas,
        showCuratorDesk,
        galleryViewMode,
        cullFilter,
        photoRatings,
        photoFlags,
        setPhotoRating,
        togglePhotoFlag,
        selectedPhotoIds,
        togglePhotoSelection,
        clearSelection,
        surveyPhotoIds,
        showSurveyCompare,
        editedPreviewCache,
        developClipboard,
        showBatchSyncModal,
        batchSyncTargetIds,
        convertFileSource,
        toggleFavorite,
        pushToast,
        captureHeroOrigin,
        type Photo,
        type GalleryViewMode,
        type CullFilter,
    } from '../lib/store';
    import {
        calculateMosaicLayout,
        getMosaicTotalHeight,
        isMosaicDateBreak,
        type MosaicItem,
        type MosaicRow,
    } from '../lib/mosaicLayout';
    import { getResponsiveExpressiveRowHeight } from '../lib/stores/libraryImport';
    import DateBreak from './DateBreak.svelte';
    import { getCuratedRecord } from '../lib/tauriMock';
    import {
        defaultExifFilter,
        extractCameraFacets,
        isExifFilterActive,
        matchesExifFilter,
        type ExifFilterCriteria,
        type FocalBucket,
        type OrientationFilter,
        type StatusFilter,
    } from '../lib/filters/exifFilter';
    import {
        Search,
        SlidersHorizontal,
        Sun,
        Moon,
        Settings,
        LayoutGrid,
        LayoutDashboard,
        GalleryHorizontalEnd,
        Grid3x3,
        List,
        Star,
        Flag,
        Heart,
        Frame,
        Columns2,
        Copy,
        Check,
        X,
        Compass,
        Sparkles,
        Pencil,
        Command,
        FolderPlus,
        Play,
    } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        openDetail: Photo;
        openDarkroom: Photo;
        openAtelier: Photo;
        startExhibition: number;
        openPalette: void;
    }>();

    let selectedCategory: string | null = null;
    let showPopover = false;
    let showMobileSearch = false;
    let exifFilter: ExifFilterCriteria = { ...defaultExifFilter };
    let expressiveHostEl: HTMLDivElement;
    let expressiveWidth = 1120;

    onMount(() => {
        if (typeof ResizeObserver === 'undefined') return;
        const ro = new ResizeObserver((entries) => {
            const w = entries[0]?.contentRect?.width;
            if (w && w > 0) expressiveWidth = Math.floor(w);
        });
        if (expressiveHostEl) ro.observe(expressiveHostEl);
        return () => ro.disconnect();
    });

    $: categoryNames = Array.from(
        new Set($photos.map((p) => getCuratedRecord(p.id)?.category || p.folderRel || 'Archive')),
    );

    $: cameraFacets = extractCameraFacets(
        $photos.map((p) => ({
            id: p.id,
            width: p.width ?? 1600,
            height: p.height ?? 1200,
            camera: getCuratedRecord(p.id)?.camera ?? undefined,
        })),
    );

    $: visiblePhotos = $filteredPhotos.filter((p) => {
        const rec = getCuratedRecord(p.id);
        if (selectedCategory) {
            const cat = rec?.category || p.folderRel || 'Archive';
            if (cat !== selectedCategory) return false;
        }
        const rating = $photoRatings[p.id] ?? 0;
        const flag = $photoFlags[p.id] ?? 'none';
        if ($cullFilter === 'picked' && flag !== 'pick') return false;
        if ($cullFilter === 'rated' && rating < 4) return false;
        if ($cullFilter === 'rejected' && flag !== 'reject') return false;

        return matchesExifFilter(
            {
                id: p.id,
                width: p.width ?? 1600,
                height: p.height ?? 1200,
                isFavorite: p.isFavorite,
                camera: rec?.camera ?? undefined,
                focalLength: rec?.focalLength ?? undefined,
                hasEdits: Boolean($editedPreviewCache[p.id]),
            },
            exifFilter,
        );
    });

    $: activeAlbumObj = $activeAlbumId !== null ? $albums.find((a) => a.id === $activeAlbumId) ?? null : null;
    $: selectedCount = $selectedPhotoIds.size;
    $: hasActiveFilter =
        activeAlbumObj !== null ||
        selectedCategory !== null ||
        $filters.selectedFolder !== null ||
        $cullFilter !== 'all' ||
        $searchQuery.trim().length > 0 ||
        isExifFilterActive(exifFilter);

    $: expressiveRowHeight = getResponsiveExpressiveRowHeight(expressiveWidth);
    $: expressiveItems =
        $galleryViewMode === 'expressive' && visiblePhotos.length > 0
            ? (calculateMosaicLayout(visiblePhotos, Math.max(280, expressiveWidth), expressiveRowHeight, expressiveWidth < 520 ? 6 : 8) as MosaicItem<Photo>[])
            : [];
    $: expressiveTotalHeight = getMosaicTotalHeight(expressiveItems);

    function asMosaicRow(item: MosaicItem<Photo>): MosaicRow<Photo> {
        return item as MosaicRow<Photo>;
    }

    const VIEW_MODES: Array<{ id: GalleryViewMode; label: string; icon: typeof LayoutGrid }> = [
        { id: 'expressive', label: 'Expressive', icon: LayoutDashboard },
        { id: 'mosaic', label: 'Mosaic', icon: LayoutGrid },
        { id: 'wall', label: 'Museum Wall', icon: GalleryHorizontalEnd },
        { id: 'contact', label: 'Contact Sheet', icon: Grid3x3 },
        { id: 'list', label: 'List', icon: List },
    ];

    const CULL_FILTERS: Array<{ id: CullFilter; label: string }> = [
        { id: 'all', label: 'All' },
        { id: 'picked', label: 'Picked' },
        { id: 'rated', label: '4★+' },
        { id: 'rejected', label: 'Rejected' },
    ];

    const FOCAL_FILTERS: Array<{ id: FocalBucket; label: string }> = [
        { id: 'all', label: 'Any' },
        { id: 'wide', label: 'Wide <35' },
        { id: 'standard', label: 'Std 35–70' },
        { id: 'telephoto', label: 'Tele >70' },
    ];

    const ORIENTATION_FILTERS: Array<{ id: OrientationFilter; label: string }> = [
        { id: 'all', label: 'Any' },
        { id: 'landscape', label: 'Landscape' },
        { id: 'portrait', label: 'Portrait' },
    ];

    const STATUS_FILTERS: Array<{ id: StatusFilter; label: string }> = [
        { id: 'all', label: 'All' },
        { id: 'favorites', label: 'Favorites' },
        { id: 'edited', label: 'Edited' },
    ];

    function getSrc(p: Photo): string {
        return $editedPreviewCache[p.id] || convertFileSource(p.path);
    }

    function openSurvey() {
        showPopover = false;
        const ids = Array.from($selectedPhotoIds);
        if (ids.length >= 2) {
            surveyPhotoIds.set(ids.slice(0, 4));
            showSurveyCompare.set(true);
        } else if (visiblePhotos.length >= 2) {
            surveyPhotoIds.set(visiblePhotos.slice(0, 2).map((p) => p.id));
            showSurveyCompare.set(true);
        } else {
            pushToast('Select at least 2 photos to compare side-by-side', 'info');
        }
    }

    function openBatchSync() {
        if (!$developClipboard) {
            pushToast('Copy edits in Darkroom first to batch sync', 'info');
            return;
        }
        batchSyncTargetIds.set(Array.from($selectedPhotoIds));
        showBatchSyncModal.set(true);
    }

    function handleTileClick(e: MouseEvent, photo: Photo) {
        if (e.metaKey || e.ctrlKey || e.shiftKey) {
            e.preventDefault();
            togglePhotoSelection(photo.id);
            return;
        }
        const el = (e.currentTarget as HTMLElement)?.querySelector('img') as HTMLElement | null;
        captureHeroOrigin(photo.id, el ?? (e.currentTarget as HTMLElement), 20);
        dispatch('openDetail', photo);
    }

    function openDarkroomWithHero(e: MouseEvent, photo: Photo) {
        const card = (e.currentTarget as HTMLElement)?.closest('article');
        const img = card?.querySelector('img') as HTMLElement | null;
        captureHeroOrigin(photo.id, img, 20);
        dispatch('openDarkroom', photo);
    }

    function clearAllFilters() {
        selectedCategory = null;
        clearActiveAlbum();
        filters.update((f) => ({ ...f, selectedFolder: null }));
        exifFilter = { ...defaultExifFilter };
        cullFilter.set('all');
        searchQuery.set('');
    }

    function handleWindowClick() {
        if (showPopover) showPopover = false;
    }
</script>

<svelte:window on:click={handleWindowClick} />

<div class="relative flex h-full flex-col overflow-hidden" style="background: var(--bg-base);">
    <!-- Single Scrollable Canvas: Airy Apple Photos Header + Edge-to-Edge Photography -->
    <div class="flex-1 overflow-y-auto px-4 pb-28 pt-5 sm:px-6 md:px-9 md:pt-6">
        <!-- Minimal, Quiet Top Title Row (Zero Stacked Toolbars) -->
        <header class="mb-5 flex flex-wrap items-center justify-between gap-3 sm:mb-6">
            <div class="flex min-w-0 items-baseline gap-2.5 sm:gap-3">
                <h1
                    class="truncate text-[24px] font-semibold tracking-[-0.03em] leading-none sm:text-[28px]"
                    style="color: var(--text-primary);"
                >
                    {activeAlbumObj?.name || selectedCategory || $filters.selectedFolder || 'Photos'}
                </h1>
                <span class="shrink-0 text-sm font-medium tabular-nums" style="color: var(--text-tertiary);">
                    {visiblePhotos.length}
                </span>
                {#if hasActiveFilter}
                    <button
                        type="button"
                        class="ml-1 shrink-0 text-xs font-medium hover:underline"
                        style="color: var(--accent-text);"
                        on:click={clearAllFilters}
                    >
                        Reset
                    </button>
                {/if}
            </div>

            <!-- Compact M3 Expressive Utility Cluster -->
            <div class="relative flex items-center gap-1.5 sm:gap-2">
                <!-- Soft Tonal Search Pill (Desktop/Tablet) -->
                <div class="relative hidden sm:flex items-center w-44 md:w-52 focus-within:w-60 transition-all duration-200">
                    <Search
                        size={14}
                        class="pointer-events-none absolute left-3.5"
                        style="color: var(--text-tertiary);"
                    />
                    <input
                        type="text"
                        bind:value={$searchQuery}
                        placeholder="Search"
                        aria-label="Search photographs"
                        class="h-10 w-full rounded-full pl-9 pr-8 text-[13px] outline-none transition-colors"
                        style="background: var(--bg-surface); color: var(--text-primary);"
                    />
                    {#if $searchQuery}
                        <button
                            type="button"
                            class="absolute right-3 opacity-60 hover:opacity-100"
                            style="color: var(--text-secondary);"
                            aria-label="Clear search"
                            on:click={() => searchQuery.set('')}
                        >
                            <X size={13} />
                        </button>
                    {/if}
                </div>

                <!-- Mobile Search Toggle -->
                <button
                    type="button"
                    aria-label="Toggle search"
                    aria-expanded={showMobileSearch}
                    class="flex h-9 w-9 items-center justify-center rounded-full transition-colors sm:hidden"
                    style="background: {showMobileSearch || $searchQuery ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {showMobileSearch || $searchQuery ? 'var(--accent-text)' : 'var(--text-primary)'};"
                    on:click={() => (showMobileSearch = !showMobileSearch)}
                >
                    <Search size={15} strokeWidth={1.9} />
                </button>

                <!-- Library & Folder Import Trigger (Always reachable on all viewports) -->
                <button
                    type="button"
                    data-open-library
                    aria-label="Manage Library and Folders"
                    class="flex h-9 items-center gap-1.5 rounded-full px-3 text-xs font-semibold transition-colors sm:h-10 sm:px-3.5"
                    style="background: var(--accent-subtle); color: var(--accent-text);"
                    title="Import folder, add photos, or create album"
                    on:click={() => showLibraryManager.set(true)}
                >
                    <FolderPlus size={14} strokeWidth={2} />
                    <span class="hidden sm:inline">Library</span>
                </button>

                <!-- Spotlight Command Palette Trigger -->
                <button
                    type="button"
                    data-open-palette
                    aria-label="Open Command Palette"
                    class="hidden h-10 items-center gap-1.5 rounded-full px-3 text-xs font-medium transition-colors lg:flex"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    title="Command Palette (Ctrl/Cmd + K)"
                    on:click={() => dispatch('openPalette')}
                >
                    <Command size={13} />
                    <span class="font-mono-tech text-[11px]">K</span>
                </button>

                <!-- View, Filter & Tools Popover Trigger -->
                <button
                    type="button"
                    aria-label="View and filter options"
                    aria-expanded={showPopover}
                    class="flex h-9 w-9 items-center justify-center rounded-full transition-colors sm:h-10 sm:w-10"
                    style="background: {showPopover || hasActiveFilter ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {showPopover || hasActiveFilter ? 'var(--accent-text)' : 'var(--text-primary)'};"
                    title="Layout, Filters & Tools"
                    on:click|stopPropagation={() => (showPopover = !showPopover)}
                >
                    <SlidersHorizontal size={15} strokeWidth={1.9} />
                </button>

                <!-- Theme Toggle -->
                <button
                    type="button"
                    aria-label="Toggle Light and Dark Theme"
                    class="flex h-9 w-9 items-center justify-center rounded-full transition-colors sm:h-10 sm:w-10"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    title={$appSettings.theme === 'dark' ? 'Switch to Light Mode' : 'Switch to Dark Mode'}
                    on:click={toggleTheme}
                >
                    {#if $appSettings.theme === 'dark'}
                        <Sun size={15} strokeWidth={1.9} />
                    {:else}
                        <Moon size={15} strokeWidth={1.9} />
                    {/if}
                </button>

                <!-- Settings -->
                <button
                    type="button"
                    aria-label="Open Studio Settings"
                    class="flex h-9 w-9 items-center justify-center rounded-full transition-colors sm:h-10 sm:w-10"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    title="Settings"
                    on:click={() => showSettings.set(true)}
                >
                    <Settings size={15} strokeWidth={1.9} />
                </button>

                <!-- Floating Material 3 Expressive Filter & View Popover -->
                {#if showPopover}
                    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
                    <div
                        class="absolute right-0 top-12 z-[150] max-h-[76vh] w-[min(20rem,calc(100vw-2rem))] overflow-y-auto rounded-3xl border p-4 shadow-2xl backdrop-blur-2xl"
                        style="background: var(--bg-glass-strong); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
                        on:click|stopPropagation
                        role="dialog"
                        aria-label="Gallery Options"
                    >
                        <!-- Layout Style -->
                        <div class="mb-4">
                            <p class="mb-2 text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                Layout
                            </p>
                            <div class="grid grid-cols-2 gap-1.5" role="tablist" aria-label="Gallery View Mode">
                                {#each VIEW_MODES as vm (vm.id)}
                                    {@const active = $galleryViewMode === vm.id}
                                    <button
                                        type="button"
                                        role="tab"
                                        aria-selected={active}
                                        data-viewmode={vm.id}
                                        class="flex items-center gap-2 rounded-2xl px-3 py-2 text-xs font-medium transition-colors {vm.id === 'expressive' ? 'col-span-2 justify-between' : ''}"
                                        style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {active ? 'var(--accent-text)' : 'var(--text-primary)'};"
                                        on:click={() => {
                                            galleryViewMode.set(vm.id);
                                            showPopover = false;
                                        }}
                                    >
                                        <span class="flex items-center gap-2">
                                            <svelte:component this={vm.icon} size={14} />
                                            <span>{vm.label}</span>
                                        </span>
                                        {#if vm.id === 'expressive'}
                                            <span class="text-[10px] opacity-70">Justified + Dates</span>
                                        {/if}
                                    </button>
                                {/each}
                            </div>
                        </div>

                        <!-- Category -->
                        <div class="mb-4 border-t pt-3.5" style="border-color: var(--border-subtle);">
                            <p class="mb-2 text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                Collection
                            </p>
                            <div class="flex flex-wrap gap-1.5">
                                <button
                                    type="button"
                                    class="rounded-full px-3 py-1 text-xs font-medium transition-colors"
                                    style="background: {!selectedCategory ? 'var(--accent)' : 'var(--bg-surface)'}; color: {!selectedCategory ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                    on:click={() => (selectedCategory = null)}
                                >
                                    All
                                </button>
                                {#each categoryNames as cat (cat)}
                                    <button
                                        type="button"
                                        class="rounded-full px-3 py-1 text-xs font-medium transition-colors"
                                        style="background: {selectedCategory === cat ? 'var(--accent)' : 'var(--bg-surface)'}; color: {selectedCategory === cat ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                        on:click={() => (selectedCategory = selectedCategory === cat ? null : cat)}
                                    >
                                        {cat}
                                    </button>
                                {/each}
                            </div>
                        </div>

                        <!-- Culling -->
                        <div class="mb-4 border-t pt-3.5" style="border-color: var(--border-subtle);">
                            <p class="mb-2 text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                Culling
                            </p>
                            <div class="grid grid-cols-4 gap-1">
                                {#each CULL_FILTERS as cf (cf.id)}
                                    <button
                                        type="button"
                                        class="rounded-xl py-1.5 text-[11.5px] font-medium transition-colors"
                                        style="background: {$cullFilter === cf.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {$cullFilter === cf.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                        on:click={() => cullFilter.set(cf.id)}
                                    >
                                        {cf.label}
                                    </button>
                                {/each}
                            </div>
                        </div>

                        <!-- EXIF Smart Filters (Camera, Focal Length, Orientation, Status) -->
                        <div class="mb-4 space-y-3 border-t pt-3.5" style="border-color: var(--border-subtle);">
                            <div class="flex items-center justify-between">
                                <p class="text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                    EXIF Smart Filter
                                </p>
                                {#if isExifFilterActive(exifFilter)}
                                    <button
                                        type="button"
                                        class="text-[11px] font-medium hover:underline"
                                        style="color: var(--accent-text);"
                                        on:click={() => (exifFilter = { ...defaultExifFilter })}
                                    >
                                        Clear
                                    </button>
                                {/if}
                            </div>

                            {#if cameraFacets.length > 0}
                                <div>
                                    <span class="mb-1.5 block text-[10px] font-medium" style="color: var(--text-tertiary);">Camera Body</span>
                                    <div class="flex flex-wrap gap-1">
                                        {#each cameraFacets as cam (cam)}
                                            <button
                                                type="button"
                                                data-filter-camera={cam}
                                                class="rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors"
                                                style="background: {exifFilter.camera === cam ? 'var(--accent)' : 'var(--bg-surface)'}; color: {exifFilter.camera === cam ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                                on:click={() => (exifFilter = { ...exifFilter, camera: exifFilter.camera === cam ? null : cam })}
                                            >
                                                {cam}
                                            </button>
                                        {/each}
                                    </div>
                                </div>
                            {/if}

                            <div>
                                <span class="mb-1.5 block text-[10px] font-medium" style="color: var(--text-tertiary);">Focal Length</span>
                                <div class="grid grid-cols-4 gap-1">
                                    {#each FOCAL_FILTERS as ff (ff.id)}
                                        <button
                                            type="button"
                                            data-filter-focal={ff.id}
                                            class="rounded-xl py-1 text-[10.5px] font-medium transition-colors"
                                            style="background: {exifFilter.focalBucket === ff.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {exifFilter.focalBucket === ff.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                            on:click={() => (exifFilter = { ...exifFilter, focalBucket: ff.id })}
                                        >
                                            {ff.label}
                                        </button>
                                    {/each}
                                </div>
                            </div>

                            <div class="grid grid-cols-2 gap-2">
                                <div>
                                    <span class="mb-1.5 block text-[10px] font-medium" style="color: var(--text-tertiary);">Orientation</span>
                                    <div class="grid grid-cols-3 gap-0.5">
                                        {#each ORIENTATION_FILTERS as ofl (ofl.id)}
                                            <button
                                                type="button"
                                                data-filter-orientation={ofl.id}
                                                class="rounded-lg py-1 text-[10px] font-medium transition-colors"
                                                style="background: {exifFilter.orientation === ofl.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {exifFilter.orientation === ofl.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                                on:click={() => (exifFilter = { ...exifFilter, orientation: ofl.id })}
                                            >
                                                {ofl.label === 'Landscape' ? 'Land' : ofl.label === 'Portrait' ? 'Port' : 'Any'}
                                            </button>
                                        {/each}
                                    </div>
                                </div>
                                <div>
                                    <span class="mb-1.5 block text-[10px] font-medium" style="color: var(--text-tertiary);">Status</span>
                                    <div class="grid grid-cols-3 gap-0.5">
                                        {#each STATUS_FILTERS as sf (sf.id)}
                                            <button
                                                type="button"
                                                data-filter-status={sf.id}
                                                class="rounded-lg py-1 text-[10px] font-medium transition-colors"
                                                style="background: {exifFilter.status === sf.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {exifFilter.status === sf.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                                on:click={() => (exifFilter = { ...exifFilter, status: sf.id })}
                                            >
                                                {sf.label === 'Favorites' ? 'Fav' : sf.label}
                                            </button>
                                        {/each}
                                    </div>
                                </div>
                            </div>
                        </div>

                        <!-- Utilities -->
                        <div class="space-y-1 border-t pt-3" style="border-color: var(--border-subtle);">
                            <button
                                type="button"
                                class="flex w-full items-center gap-2.5 rounded-2xl px-3 py-2 text-left text-xs font-medium transition-colors hover:opacity-85"
                                style="color: var(--text-primary); background: var(--bg-surface);"
                                on:click={() => {
                                    showPopover = false;
                                    showLibraryManager.set(true);
                                }}
                            >
                                <FolderPlus size={14} style="color: var(--accent-text);" />
                                <span>Manage Library &amp; Folders</span>
                            </button>
                            <button
                                type="button"
                                class="flex w-full items-center gap-2.5 rounded-2xl px-3 py-2 text-left text-xs font-medium transition-colors hover:opacity-85"
                                style="color: var(--text-primary); background: var(--bg-surface);"
                                on:click={openSurvey}
                            >
                                <Columns2 size={14} style="color: var(--accent-text);" />
                                <span>Compare Side-by-Side</span>
                            </button>
                            <button
                                type="button"
                                class="flex w-full items-center gap-2.5 rounded-2xl px-3 py-2 text-left text-xs font-medium transition-colors hover:opacity-85"
                                style="color: var(--text-primary); background: var(--bg-surface);"
                                on:click={() => {
                                    showPopover = false;
                                    showChronicleAtlas.set(true);
                                }}
                            >
                                <Compass size={14} style="color: var(--accent-text);" />
                                <span>Chronicle Atlas</span>
                            </button>
                            <button
                                type="button"
                                class="flex w-full items-center gap-2.5 rounded-2xl px-3 py-2 text-left text-xs font-medium transition-colors hover:opacity-85"
                                style="color: var(--text-primary); background: var(--bg-surface);"
                                on:click={() => {
                                    showPopover = false;
                                    showCuratorDesk.set(true);
                                }}
                            >
                                <Sparkles size={14} style="color: var(--accent-text);" />
                                <span>Curator Desk</span>
                            </button>
                        </div>
                    </div>
                {/if}
            </div>
        </header>

        <!-- Mobile Expandable Search Bar -->
        {#if showMobileSearch}
            <div class="relative mb-4 flex items-center sm:hidden">
                <Search
                    size={14}
                    class="pointer-events-none absolute left-3.5"
                    style="color: var(--text-tertiary);"
                />
                <input
                    type="text"
                    bind:value={$searchQuery}
                    placeholder="Search photographs, folders, cameras…"
                    aria-label="Search photographs"
                    class="h-10 w-full rounded-full pl-9 pr-9 text-[13px] outline-none"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                />
                {#if $searchQuery}
                    <button
                        type="button"
                        class="absolute right-3 opacity-70 hover:opacity-100"
                        style="color: var(--text-secondary);"
                        aria-label="Clear search"
                        on:click={() => searchQuery.set('')}
                    >
                        <X size={14} />
                    </button>
                {/if}
            </div>
        {/if}

        <!-- Empty Library State (Fresh Install) vs. Empty Filter State -->
        <div bind:this={expressiveHostEl} class="w-full">
        {#if $photos.length === 0}
            <div class="mx-auto flex min-h-[56vh] max-w-md flex-col items-center justify-center px-4 text-center">
                <div
                    class="mb-5 flex h-16 w-16 items-center justify-center rounded-[22px]"
                    style="background: var(--accent-subtle); color: var(--accent-text);"
                >
                    <FolderPlus size={28} strokeWidth={1.7} />
                </div>
                <h2 class="font-display text-2xl font-semibold tracking-tight" style="color: var(--text-primary);">
                    {$isIndexing ? 'Indexing Your Library…' : 'Open a Photo Library'}
                </h2>
                <p class="mt-2 text-sm leading-relaxed" style="color: var(--text-tertiary);">
                    Import a local folder or pick individual photos and videos to browse in Expressive view, develop in Darkroom, and frame archival prints.
                </p>
                <button
                    type="button"
                    data-import-folder-btn
                    disabled={$isIndexing}
                    class="mt-6 flex items-center gap-2 rounded-full px-6 py-2.5 text-xs font-semibold shadow-sm transition-opacity hover:opacity-90 disabled:opacity-50"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => showLibraryManager.set(true)}
                >
                    <FolderPlus size={14} />
                    {$isIndexing ? 'Scanning Folder…' : 'Import Local Folder or Photos'}
                </button>
            </div>
        {:else if visiblePhotos.length === 0}
            <div class="flex h-72 flex-col items-center justify-center text-center">
                <p class="text-lg font-semibold" style="color: var(--text-primary);">No matching photos</p>
                <p class="mt-1 text-sm" style="color: var(--text-tertiary);">
                    Clear your search or collection filter to see your library.
                </p>
                <button
                    type="button"
                    class="mt-5 rounded-full px-5 py-2 text-xs font-semibold transition-opacity hover:opacity-90"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={clearAllFilters}
                >
                    Show All Photos
                </button>
            </div>

        <!-- VIEW 0: EXPRESSIVE MODE (Justified Aspect-Ratio Rows + Monumental Date Breaks + Panorama Heroes) -->
        {:else if $galleryViewMode === 'expressive'}
            <div
                data-expressive-grid
                class="relative w-full"
                style="height: {Math.max(320, expressiveTotalHeight + 24)}px;"
            >
                {#each expressiveItems as item (isMosaicDateBreak(item) ? `db-${item.yOffset}-${item.month}-${item.year}` : `row-${item.yOffset}`)}
                    {#if isMosaicDateBreak(item)}
                        <div
                            class="absolute left-0 right-0"
                            style="top: {item.yOffset}px; height: {item.height}px;"
                        >
                            <DateBreak month={item.month} year={item.year} />
                        </div>
                    {:else}
                        {@const row = asMosaicRow(item)}
                        {#each row.photos as lp (lp.photo.id)}
                            {@const photo = lp.photo}
                            {@const rec = getCuratedRecord(photo.id)}
                            {@const isSel = $selectedPhotoIds.has(photo.id)}
                            {@const flag = $photoFlags[photo.id] ?? 'none'}
                            <article
                                data-expressive-tile={photo.id}
                                class="group absolute overflow-hidden transition-all duration-300 {row.isHero ? 'rounded-[24px]' : 'rounded-[18px]'}"
                                style="left: {lp.x}px; top: {row.yOffset}px; width: {lp.width}px; height: {lp.height}px; background: var(--bg-surface); box-shadow: {isSel ? '0 0 0 3px var(--accent)' : 'var(--shadow-sm)'}; opacity: {flag === 'reject' ? 0.45 : 1};"
                            >
                                <button
                                    type="button"
                                    class="block h-full w-full text-left focus-visible:outline-none"
                                    on:click={(e) => handleTileClick(e, photo)}
                                >
                                    <img
                                        src={getSrc(photo)}
                                        alt={rec?.title || photo.filename}
                                        loading="lazy"
                                        class="block h-full w-full object-cover transition-transform duration-500 ease-out group-hover:scale-[1.03]"
                                    />
                                </button>

                                {#if photo.mediaType === 'video'}
                                    <span
                                        class="pointer-events-none absolute left-3 bottom-3 flex items-center gap-1 rounded-full bg-black/60 px-2.5 py-1 text-[10px] font-semibold text-white backdrop-blur-md"
                                    >
                                        <Play size={10} fill="currentColor" /> Video
                                    </span>
                                {/if}

                                <!-- Top-left Select Circle -->
                                <button
                                    type="button"
                                    class="absolute left-3 top-3 flex h-7 w-7 items-center justify-center rounded-full backdrop-blur-md transition-all duration-150 {isSel ? 'opacity-100 scale-100' : 'opacity-0 scale-90 group-hover:opacity-100 group-hover:scale-100'}"
                                    style="background: {isSel ? 'var(--accent)' : 'rgba(15, 18, 25, 0.48)'}; color: {isSel ? 'var(--accent-on)' : '#fff'}; border: 1.5px solid {isSel ? 'var(--accent)' : 'rgba(255,255,255,0.65)'};"
                                    aria-label="Select photograph"
                                    aria-pressed={isSel}
                                    on:click|stopPropagation={() => togglePhotoSelection(photo.id)}
                                >
                                    {#if isSel}
                                        <Check size={13} strokeWidth={2.8} />
                                    {/if}
                                </button>

                                <!-- Top-right Quiet Frosted Hover Actions -->
                                <div class="absolute right-3 top-3 flex items-center gap-1.5 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
                                    {#if photo.mediaType !== 'video'}
                                        <button
                                            type="button"
                                            class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                            title="Edit in Darkroom"
                                            aria-label="Develop in Darkroom"
                                            on:click|stopPropagation={(e) => openDarkroomWithHero(e, photo)}
                                        >
                                            <Pencil size={13} />
                                        </button>
                                        <button
                                            type="button"
                                            class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                            title="Frame & Watermark"
                                            aria-label="Open in Frame Atelier"
                                            on:click|stopPropagation={() => dispatch('openAtelier', photo)}
                                        >
                                            <Frame size={13} />
                                        </button>
                                    {/if}
                                    <button
                                        type="button"
                                        class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                        style="color: {photo.isFavorite ? '#FF5E7E' : '#FFFFFF'};"
                                        title="Favorite"
                                        aria-label="Toggle Favorite"
                                        on:click|stopPropagation={() => toggleFavorite(photo.id)}
                                    >
                                        <Heart size={13} fill={photo.isFavorite ? 'currentColor' : 'none'} />
                                    </button>
                                </div>

                                <!-- Bottom Whisper Hover Caption -->
                                <div class="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/70 via-black/25 to-transparent px-4 pb-3 pt-10 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
                                    <p class="truncate text-[13.5px] font-medium text-white">
                                        {rec?.title || photo.filename}
                                    </p>
                                    <p class="mt-0.5 truncate text-[11px] text-white/75">
                                        {rec ? `${rec.location} · ${rec.camera}` : `${photo.width ?? ''} × ${photo.height ?? ''}`}
                                    </p>
                                </div>
                            </article>
                        {/each}
                    {/if}
                {/each}
            </div>

        <!-- VIEW 1: MOSAIC (Apple Photos × M3 Expressive Squircle Masonry) -->
        {:else if $galleryViewMode === 'mosaic'}
            <div class="columns-1 gap-3.5 sm:columns-2 lg:columns-3 xl:columns-4">
                {#each visiblePhotos as photo (photo.id)}
                    {@const rec = getCuratedRecord(photo.id)}
                    {@const isSel = $selectedPhotoIds.has(photo.id)}
                    {@const flag = $photoFlags[photo.id] ?? 'none'}
                    <article
                        class="group relative mb-3.5 break-inside-avoid overflow-hidden rounded-[20px] transition-all duration-300"
                        style="background: var(--bg-surface); box-shadow: {isSel ? '0 0 0 3px var(--accent)' : 'var(--shadow-sm)'}; opacity: {flag === 'reject' ? 0.45 : 1};"
                    >
                        <button
                            type="button"
                            class="block w-full text-left focus-visible:outline-none"
                            on:click={(e) => handleTileClick(e, photo)}
                        >
                            <img
                                src={getSrc(photo)}
                                alt={rec?.title || photo.filename}
                                loading="lazy"
                                class="block w-full object-cover transition-transform duration-500 ease-out group-hover:scale-[1.022]"
                            />
                        </button>

                        <!-- Top-left Select Circle (only visible on hover or when selected) -->
                        <button
                            type="button"
                            class="absolute left-3 top-3 flex h-7 w-7 items-center justify-center rounded-full backdrop-blur-md transition-all duration-150 {isSel ? 'opacity-100 scale-100' : 'opacity-0 scale-90 group-hover:opacity-100 group-hover:scale-100'}"
                            style="background: {isSel ? 'var(--accent)' : 'rgba(15, 18, 25, 0.48)'}; color: {isSel ? 'var(--accent-on)' : '#fff'}; border: 1.5px solid {isSel ? 'var(--accent)' : 'rgba(255,255,255,0.65)'};"
                            aria-label="Select photograph"
                            aria-pressed={isSel}
                            on:click|stopPropagation={() => togglePhotoSelection(photo.id)}
                        >
                            {#if isSel}
                                <Check size={13} strokeWidth={2.8} />
                            {/if}
                        </button>

                        <!-- Top-right Quiet Frosted Hover Actions -->
                        <div class="absolute right-3 top-3 flex items-center gap-1.5 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
                            <button
                                type="button"
                                class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                title="Edit in Darkroom"
                                aria-label="Develop in Darkroom"
                                on:click|stopPropagation={(e) => openDarkroomWithHero(e, photo)}
                            >
                                <Pencil size={13} />
                            </button>
                            <button
                                type="button"
                                class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                title="Frame & Watermark"
                                aria-label="Open in Frame Atelier"
                                on:click|stopPropagation={() => dispatch('openAtelier', photo)}
                            >
                                <Frame size={13} />
                            </button>
                            <button
                                type="button"
                                class="flex h-8 w-8 items-center justify-center rounded-full bg-black/50 backdrop-blur-md transition-transform hover:scale-105 hover:bg-black/70"
                                style="color: {photo.isFavorite ? '#FF5E7E' : '#FFFFFF'};"
                                title="Favorite"
                                aria-label="Toggle Favorite"
                                on:click|stopPropagation={() => toggleFavorite(photo.id)}
                            >
                                <Heart size={13} fill={photo.isFavorite ? 'currentColor' : 'none'} />
                            </button>
                        </div>

                        <!-- Bottom Whisper Hover Caption -->
                        <div class="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/70 via-black/25 to-transparent px-4 pb-3 pt-10 opacity-0 transition-opacity duration-200 group-hover:opacity-100">
                            <p class="truncate text-[13.5px] font-medium text-white">
                                {rec?.title || photo.filename}
                            </p>
                            <p class="mt-0.5 truncate text-[11px] text-white/75">
                                {rec ? `${rec.location} · ${rec.camera}` : `${photo.width} × ${photo.height}`}
                            </p>
                        </div>
                    </article>
                {/each}
            </div>

        <!-- VIEW 2: MUSEUM WALL -->
        {:else if $galleryViewMode === 'wall'}
            <div class="mx-auto grid max-w-6xl grid-cols-1 gap-10 py-2 md:grid-cols-2">
                {#each visiblePhotos as photo, idx (photo.id)}
                    {@const rec = getCuratedRecord(photo.id)}
                    <article class="group flex flex-col">
                        <button
                            type="button"
                            class="relative overflow-hidden rounded-[22px] p-6 text-left transition-transform duration-300 group-hover:-translate-y-0.5"
                            style="background: var(--bg-elevated); box-shadow: var(--shadow-md);"
                            on:click={() => dispatch('openDetail', photo)}
                        >
                            <div class="aspect-[4/3] w-full overflow-hidden rounded-xl bg-black/5">
                                <img
                                    src={getSrc(photo)}
                                    alt={rec?.title || photo.filename}
                                    loading="lazy"
                                    class="h-full w-full object-cover transition-transform duration-500 group-hover:scale-[1.02]"
                                />
                            </div>
                        </button>

                        <div class="mt-3.5 flex items-baseline justify-between gap-4 px-2">
                            <div class="min-w-0">
                                <h3 class="truncate font-display text-[17px] font-normal" style="color: var(--text-primary);">
                                    {rec?.title || photo.filename}
                                </h3>
                                <p class="mt-0.5 truncate text-xs" style="color: var(--text-tertiary);">
                                    {String(idx + 1).padStart(2, '0')} · {rec ? `${rec.location} · ${rec.camera}` : photo.filename}
                                </p>
                            </div>
                            <div class="flex shrink-0 items-center gap-1.5">
                                <button
                                    type="button"
                                    class="rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors"
                                    style="background: var(--bg-surface); color: var(--text-primary);"
                                    on:click={() => dispatch('openDarkroom', photo)}
                                >
                                    Edit
                                </button>
                                <button
                                    type="button"
                                    class="rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors"
                                    style="background: var(--accent-subtle); color: var(--accent-text);"
                                    on:click={() => dispatch('openAtelier', photo)}
                                >
                                    Frame
                                </button>
                            </div>
                        </div>
                    </article>
                {/each}
            </div>

        <!-- VIEW 3: ANALOG CONTACT SHEET -->
        {:else if $galleryViewMode === 'contact'}
            <div class="mx-auto max-w-7xl rounded-[28px] bg-[#121318] p-6 text-[#EDEBE5] shadow-2xl">
                <div class="mb-5 flex items-center justify-between border-b border-white/10 pb-3 font-mono-tech text-[11px] uppercase tracking-[0.16em] text-white/55">
                    <span>Galleria Proof Sheet · 120 / 35mm</span>
                    <span>{visiblePhotos.length} Frames</span>
                </div>
                <div class="grid grid-cols-2 gap-5 sm:grid-cols-3 lg:grid-cols-4">
                    {#each visiblePhotos as photo, idx (photo.id)}
                        {@const rec = getCuratedRecord(photo.id)}
                        <div class="group flex flex-col">
                            <div class="mb-1.5 flex items-center justify-between font-mono-tech text-[10px] text-[#7EB2FF]">
                                <span>{String(idx + 1).padStart(2, '0')}A</span>
                                <span class="text-white/45">{rec?.filmStock || 'RAW'}</span>
                            </div>
                            <button
                                type="button"
                                class="aspect-[3/2] overflow-hidden rounded-xl border border-white/10 bg-black transition-all group-hover:border-[#7EB2FF]/70"
                                on:click={() => dispatch('openDetail', photo)}
                            >
                                <img
                                    src={getSrc(photo)}
                                    alt={rec?.title || photo.filename}
                                    loading="lazy"
                                    class="h-full w-full object-cover"
                                />
                            </button>
                            <div class="mt-2 flex items-center justify-between text-[11px] text-white/75">
                                <span class="truncate">{rec?.title || photo.filename}</span>
                                <button
                                    type="button"
                                    class="ml-2 shrink-0 text-[10px] text-[#A8CCFF] hover:underline"
                                    on:click={() => dispatch('openDarkroom', photo)}
                                >
                                    Edit
                                </button>
                            </div>
                        </div>
                    {/each}
                </div>
            </div>

        <!-- VIEW 4: PRO METADATA LIST -->
        {:else}
            <div class="mx-auto max-w-6xl overflow-x-auto rounded-3xl" style="background: var(--bg-elevated); box-shadow: var(--shadow-sm);">
                <table class="w-full min-w-[640px] border-collapse text-left text-xs">
                    <thead>
                        <tr class="border-b text-[11px] font-medium" style="border-color: var(--border-subtle); color: var(--text-tertiary);">
                            <th class="px-5 py-3.5">Work</th>
                            <th class="px-3 py-3.5">Camera &amp; Lens</th>
                            <th class="px-3 py-3.5">Exposure</th>
                            <th class="px-3 py-3.5">Rating</th>
                            <th class="px-5 py-3.5 text-right">Actions</th>
                        </tr>
                    </thead>
                    <tbody>
                        {#each visiblePhotos as photo (photo.id)}
                            {@const rec = getCuratedRecord(photo.id)}
                            {@const rating = $photoRatings[photo.id] ?? 0}
                            {@const flag = $photoFlags[photo.id] ?? 'none'}
                            <tr class="border-b transition-colors hover:bg-black/[0.025] dark:hover:bg-white/[0.025]" style="border-color: var(--border-subtle);">
                                <td class="px-5 py-3">
                                    <button
                                        type="button"
                                        class="flex items-center gap-3.5 text-left"
                                        on:click={() => dispatch('openDetail', photo)}
                                    >
                                        <img
                                            src={getSrc(photo)}
                                            alt={rec?.title || photo.filename}
                                            class="h-11 w-14 shrink-0 rounded-xl object-cover"
                                        />
                                        <div>
                                            <div class="text-[13px] font-medium" style="color: var(--text-primary);">
                                                {rec?.title || photo.filename}
                                            </div>
                                            <div class="text-[11px]" style="color: var(--text-tertiary);">
                                                {rec?.location || photo.folderRel}
                                            </div>
                                        </div>
                                    </button>
                                </td>
                                <td class="px-3 py-3" style="color: var(--text-secondary);">
                                    <div>{rec?.camera || '—'}</div>
                                    <div class="text-[11px]" style="color: var(--text-tertiary);">{rec?.lens || ''}</div>
                                </td>
                                <td class="font-mono-tech px-3 py-3 text-[11px]" style="color: var(--text-secondary);">
                                    {rec ? `${rec.focalLength} · ${rec.aperture} · ${rec.shutterSpeed}` : '—'}
                                </td>
                                <td class="px-3 py-3">
                                    <div class="flex items-center gap-1">
                                        {#each [1, 2, 3, 4, 5] as star}
                                            <button
                                                type="button"
                                                aria-label="Rate {star} stars"
                                                on:click={() => setPhotoRating(photo.id, rating === star ? 0 : star)}
                                            >
                                                <Star
                                                    size={13}
                                                    fill={star <= rating ? 'var(--accent)' : 'none'}
                                                    style="color: {star <= rating ? 'var(--accent)' : 'var(--text-tertiary)'};"
                                                />
                                            </button>
                                        {/each}
                                        <button
                                            type="button"
                                            class="ml-2 opacity-70 hover:opacity-100"
                                            style="color: {flag === 'pick' ? 'var(--accent)' : 'var(--text-tertiary)'};"
                                            aria-label="Pick photograph"
                                            on:click={() => togglePhotoFlag(photo.id, 'pick')}
                                        >
                                            <Flag size={13} />
                                        </button>
                                    </div>
                                </td>
                                <td class="px-5 py-3 text-right">
                                    <div class="inline-flex items-center gap-1.5">
                                        <button
                                            type="button"
                                            class="rounded-full px-3 py-1.5 text-[11.5px] font-medium"
                                            style="background: var(--bg-surface); color: var(--text-primary);"
                                            on:click={() => dispatch('openDarkroom', photo)}
                                        >
                                            Edit
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-full px-3 py-1.5 text-[11.5px] font-medium"
                                            style="background: var(--accent-subtle); color: var(--accent-text);"
                                            on:click={() => dispatch('openAtelier', photo)}
                                        >
                                            Frame
                                        </button>
                                    </div>
                                </td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
            </div>
        {/if}
        </div>
    </div>

    <!-- Floating Multi-Select Action Pill (only appears when selecting photos) -->
    {#if selectedCount > 0}
        <div
            class="fixed bottom-20 left-1/2 z-[125] flex -translate-x-1/2 items-center gap-2 rounded-full border px-4 py-2 backdrop-blur-2xl"
            style="background: var(--m3-pill-bg); border-color: var(--border-subtle); box-shadow: var(--m3-pill-shadow);"
        >
            <span class="text-xs font-semibold tabular-nums" style="color: var(--text-primary);">
                {selectedCount} selected
            </span>
            <span class="h-3.5 w-px" style="background: var(--border-default);" />
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium"
                style="background: var(--bg-surface); color: var(--text-primary);"
                on:click={openSurvey}
            >
                <Columns2 size={12} />
                Compare
            </button>
            {#if $developClipboard}
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={openBatchSync}
                >
                    <Copy size={12} />
                    Batch Sync
                </button>
            {/if}
            <button
                type="button"
                class="rounded-full p-1 opacity-70 hover:opacity-100"
                style="color: var(--text-secondary);"
                aria-label="Clear selection"
                on:click={clearSelection}
            >
                <X size={14} />
            </button>
        </div>
    {/if}
</div>
