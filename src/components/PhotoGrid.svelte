<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import {
        filteredPhotos,
        photos,
        filters,
        albums,
        activeAlbumId,
        clearActiveAlbum,
        activeClusterFilter,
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
        toggleFavorite,
        pushToast,
        captureHeroOrigin,
        setGalleryScrolling,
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
    import {
        computeMasonryLayout,
        getVisibleMasonryTiles,
        getVisibleMosaicRange,
        getVisibleGridRange,
        quantizeScrollPosition,
        formatPhotoExif,
    } from '../lib/virtualGrid';
    import { getResponsiveExpressiveRowHeight } from '../lib/stores/libraryImport';
    import DateBreak from './DateBreak.svelte';
    import GridImage from './GridImage.svelte';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import { prefetchThumbnails } from '../lib/thumbLoader';
    import { computePrefetchSlice } from '../lib/motion/motionEngine';
    import { buildBurstStacks } from '../lib/culling/burstStack';
    import {
        DEFAULT_SMART_ALBUMS,
        customSmartAlbums,
        matchesSmartAlbumRule,
    } from '../lib/albums/smartAlbums';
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
    let activeSmartAlbumId: string | null = null;
    let stackBursts = false;
    let expandedBurstIds: Set<string> = new Set();
    let showPopover = false;
    let showMobileSearch = false;
    let exifFilter: ExifFilterCriteria = { ...defaultExifFilter };

    let scrollContainerEl: HTMLDivElement;
    let expressiveHostEl: HTMLDivElement;
    let containerWidth = 1120;
    let scrollBucket = 0;
    let viewportHeight = 860;
    let isScrolling = false;
    let scrollRaf = 0;
    let lastScrollTop = 0;
    let scrollDirection: 1 | -1 = 1;
    let heartPopPhotoId: number | null = null;
    let heartPopTimer: ReturnType<typeof setTimeout> | null = null;
    let scrollEndTimer: ReturnType<typeof setTimeout> | null = null;
    let resizeTimer: ReturnType<typeof setTimeout> | null = null;

    const SCROLL_BUCKET_PX = 140;
    const VIRTUAL_OVERSCAN_PX = 420;

    function triggerTileFavorite(photoId: number) {
        heartPopPhotoId = photoId;
        if (heartPopTimer) clearTimeout(heartPopTimer);
        heartPopTimer = setTimeout(() => {
            heartPopPhotoId = null;
            heartPopTimer = null;
        }, 280);
        toggleFavorite(photoId);
    }

    function handleScroll() {
        if (!isScrolling) {
            isScrolling = true;
            setGalleryScrolling(true);
        }
        if (scrollEndTimer) clearTimeout(scrollEndTimer);
        scrollEndTimer = setTimeout(() => {
            scrollEndTimer = null;
            isScrolling = false;
            setGalleryScrolling(false);
        }, 150);

        if (scrollRaf) return;
        scrollRaf = requestAnimationFrame(() => {
            scrollRaf = 0;
            if (!scrollContainerEl) return;
            const currentTop = scrollContainerEl.scrollTop;
            if (currentTop !== lastScrollTop) {
                scrollDirection = currentTop >= lastScrollTop ? 1 : -1;
                lastScrollTop = currentTop;
            }
            const nextBucket = quantizeScrollPosition(currentTop, SCROLL_BUCKET_PX);
            const nextVh = scrollContainerEl.clientHeight || 860;
            if (nextBucket !== scrollBucket) scrollBucket = nextBucket;
            if (nextVh !== viewportHeight) viewportHeight = nextVh;
        });
    }

    onMount(() => {
        if (scrollContainerEl) {
            viewportHeight = scrollContainerEl.clientHeight || 860;
            scrollContainerEl.addEventListener('scroll', handleScroll, { passive: true });
        }
        if (expressiveHostEl && expressiveHostEl.clientWidth > 0) {
            containerWidth = Math.floor(expressiveHostEl.clientWidth);
        }

        const ro =
            typeof ResizeObserver !== 'undefined'
                ? new ResizeObserver((entries) => {
                      const rect = entries[0]?.contentRect;
                      if (!rect) return;
                      const nextW = Math.floor(rect.width);
                      if (nextW > 0 && Math.abs(nextW - containerWidth) >= 2) {
                          if (resizeTimer) clearTimeout(resizeTimer);
                          resizeTimer = setTimeout(() => {
                              containerWidth = nextW;
                              if (scrollContainerEl) {
                                  viewportHeight = scrollContainerEl.clientHeight || 860;
                              }
                          }, 60);
                      }
                  })
                : null;
        if (ro && expressiveHostEl) ro.observe(expressiveHostEl);
        return () => {
            ro?.disconnect();
            scrollContainerEl?.removeEventListener('scroll', handleScroll);
            if (scrollRaf) cancelAnimationFrame(scrollRaf);
            if (scrollEndTimer) clearTimeout(scrollEndTimer);
            if (resizeTimer) clearTimeout(resizeTimer);
            if (heartPopTimer) clearTimeout(heartPopTimer);
            setGalleryScrolling(false);
        };
    });

    // Compute filter popover facets ONLY when the popover is open (saves O(N) EXIF formatting on every load/hydration!)
    $: categoryNames = showPopover
        ? Array.from(
              new Set($photos.map((p) => getCuratedRecord(p.id)?.category || p.source || p.folderRel || 'Archive')),
          ).slice(0, 24)
        : [];

    $: cameraFacets = showPopover
        ? extractCameraFacets(
              $photos.map((p) => {
                  const rec = getCuratedRecord(p.id);
                  const exif = formatPhotoExif(p, rec);
                  return {
                      id: p.id,
                      width: p.width ?? 1600,
                      height: p.height ?? 1200,
                      camera: exif.camera !== '—' ? exif.camera : undefined,
                  };
              }),
          )
        : [];

    $: exifActive = isExifFilterActive(exifFilter);

    $: allSmartAlbums = [...DEFAULT_SMART_ALBUMS, ...$customSmartAlbums];
    $: activeSmartAlbum = activeSmartAlbumId
        ? allSmartAlbums.find((a) => a.id === activeSmartAlbumId) ?? null
        : null;

    // O(1) fast path when no extra category/cull/EXIF/SmartAlbum filter is active
    $: baseVisiblePhotos =
        selectedCategory === null && $cullFilter === 'all' && !exifActive && !activeSmartAlbum
            ? $filteredPhotos
            : $filteredPhotos.filter((p) => {
                  const rec = getCuratedRecord(p.id);
                  if (activeSmartAlbum) {
                      const ok = matchesSmartAlbumRule(p, activeSmartAlbum.rule, {
                          rating: $photoRatings[p.id] ?? 0,
                          flag: $photoFlags[p.id] ?? 'none',
                          hasEdits: Boolean($editedPreviewCache[p.id]),
                      });
                      if (!ok) return false;
                  }
                  if (selectedCategory) {
                      const cat = rec?.category || p.source || p.folderRel || 'Archive';
                      if (cat !== selectedCategory) return false;
                  }
                  if ($cullFilter !== 'all') {
                      const rating = $photoRatings[p.id] ?? 0;
                      const flag = $photoFlags[p.id] ?? 'none';
                      if ($cullFilter === 'picked' && flag !== 'pick') return false;
                      if ($cullFilter === 'rated' && rating < 4) return false;
                      if ($cullFilter === 'rejected' && flag !== 'reject') return false;
                  }
                  if (!exifActive) return true;

                  const exif = formatPhotoExif(p, rec);
                  return matchesExifFilter(
                      {
                          id: p.id,
                          width: p.width ?? 1600,
                          height: p.height ?? 1200,
                          isFavorite: p.isFavorite,
                          camera: exif.camera !== '—' ? exif.camera : undefined,
                          focalLength: rec?.focalLength ?? p.focalLength ?? undefined,
                          hasEdits: Boolean($editedPreviewCache[p.id]),
                      },
                      exifFilter,
                  );
              });

    $: burstStacks = stackBursts
        ? buildBurstStacks(baseVisiblePhotos, 8, expandedBurstIds, {
              ratings: $photoRatings,
              flags: $photoFlags,
          })
        : [];
    $: visiblePhotos = stackBursts ? burstStacks.map((s) => s.cover) : baseVisiblePhotos;
    $: burstInfoByPhotoId = stackBursts
        ? new Map(
              burstStacks
                  .filter((s) => s.members.length > 1)
                  .map((s) => [s.cover.id, { stackId: s.stackId, count: s.members.length, expanded: expandedBurstIds.has(s.stackId) }]),
          )
        : new Map<number, { stackId: string; count: number; expanded: boolean }>();
    $: collapsedBurstCount = stackBursts ? Math.max(0, baseVisiblePhotos.length - visiblePhotos.length) : 0;

    function toggleBurstStack(stackId: string) {
        const next = new Set(expandedBurstIds);
        if (next.has(stackId)) next.delete(stackId);
        else next.add(stackId);
        expandedBurstIds = next;
    }

    $: activeAlbumObj = $activeAlbumId !== null ? $albums.find((a) => a.id === $activeAlbumId) ?? null : null;
    $: selectedCount = $selectedPhotoIds.size;
    $: hasActiveFilter =
        activeAlbumObj !== null ||
        activeSmartAlbum !== null ||
        $activeClusterFilter !== null ||
        selectedCategory !== null ||
        $filters.selectedFolder !== null ||
        $filters.selectedYear !== null ||
        $filters.selectedMonth !== null ||
        $cullFilter !== 'all' ||
        $searchQuery.trim().length > 0 ||
        exifActive ||
        stackBursts;

    // Reset scroll cleanly when active view or top-level filter changes
    let lastContextKey = '';
    $: {
        const ctxKey = `${$galleryViewMode}|${$activeAlbumId ?? ''}|${$filters.selectedFolder ?? ''}|${selectedCategory ?? ''}`;
        if (ctxKey !== lastContextKey) {
            lastContextKey = ctxKey;
            if (scrollContainerEl && scrollContainerEl.scrollTop > 0) {
                scrollContainerEl.scrollTop = 0;
                scrollBucket = 0;
            }
        }
    }

    // ── VIEW 0: Virtualized Expressive Justified Layout (Range-stable slicing for 60-120fps) ──
    $: expressiveRowHeight = getResponsiveExpressiveRowHeight(containerWidth);
    $: expressiveItems =
        $galleryViewMode === 'expressive' && visiblePhotos.length > 0
            ? (calculateMosaicLayout(
                  visiblePhotos,
                  Math.max(280, containerWidth),
                  expressiveRowHeight,
                  containerWidth < 520 ? 6 : 8,
              ) as MosaicItem<Photo>[])
            : [];
    $: expressiveTotalHeight = getMosaicTotalHeight(expressiveItems);

    let lastExprSource: MosaicItem<Photo>[] | null = null;
    let lastExprStart = -1;
    let lastExprEnd = -1;
    let visibleExpressiveItems: MosaicItem<Photo>[] = [];
    $: if ($galleryViewMode === 'expressive') {
        const range = getVisibleMosaicRange(
            expressiveItems,
            Math.max(0, scrollBucket - 80),
            viewportHeight,
            VIRTUAL_OVERSCAN_PX,
        );
        if (
            expressiveItems !== lastExprSource ||
            range.start !== lastExprStart ||
            range.end !== lastExprEnd
        ) {
            lastExprSource = expressiveItems;
            lastExprStart = range.start;
            lastExprEnd = range.end;
            visibleExpressiveItems =
                range.end > range.start ? expressiveItems.slice(range.start, range.end) : [];
        }
    } else if (visibleExpressiveItems.length > 0) {
        lastExprSource = null;
        lastExprStart = -1;
        lastExprEnd = -1;
        visibleExpressiveItems = [];
    }

    // ── VIEW 1: Virtualized Shortest-Column Masonry (Replaces unvirtualized CSS columns) ──
    $: masonryLayout =
        $galleryViewMode === 'mosaic' && visiblePhotos.length > 0
            ? computeMasonryLayout(visiblePhotos, Math.max(280, containerWidth), containerWidth < 520 ? 10 : 14)
            : { tiles: [], totalHeight: 0, columns: 1, bucketSize: 600, buckets: [] };
    $: visibleMasonryTiles =
        $galleryViewMode === 'mosaic'
            ? getVisibleMasonryTiles(masonryLayout, Math.max(0, scrollBucket - 80), viewportHeight, VIRTUAL_OVERSCAN_PX)
            : [];

    // ── VIEW 2: Virtualized Museum Wall ──
    $: wallCols = containerWidth >= 768 ? 2 : 1;
    $: wallCardWidth = Math.min(1152, containerWidth) / wallCols;
    $: wallRowHeight = Math.round((wallCardWidth - 48) * 0.75 + 118);
    $: wallRange =
        $galleryViewMode === 'wall'
            ? getVisibleGridRange(visiblePhotos.length, wallCols, wallRowHeight, 40, Math.max(0, scrollBucket - 80), viewportHeight, 2)
            : { startIndex: 0, endIndex: 0, topPadding: 0, bottomPadding: 0, totalHeight: 0, columns: 2 };
    $: visibleWallPhotos = $galleryViewMode === 'wall' ? visiblePhotos.slice(wallRange.startIndex, wallRange.endIndex) : [];

    // ── VIEW 3: Virtualized Contact Sheet ──
    $: contactCols = containerWidth >= 1024 ? 4 : containerWidth >= 640 ? 3 : 2;
    $: contactCellW = Math.max(140, (Math.min(1280, containerWidth) - 48 - (contactCols - 1) * 20) / contactCols);
    $: contactRowHeight = Math.round((contactCellW * 2) / 3 + 52);
    $: contactRange =
        $galleryViewMode === 'contact'
            ? getVisibleGridRange(visiblePhotos.length, contactCols, contactRowHeight, 20, Math.max(0, scrollBucket - 130), viewportHeight, 2)
            : { startIndex: 0, endIndex: 0, topPadding: 0, bottomPadding: 0, totalHeight: 0, columns: 4 };
    $: visibleContactPhotos =
        $galleryViewMode === 'contact' ? visiblePhotos.slice(contactRange.startIndex, contactRange.endIndex) : [];

    // ── VIEW 4: Virtualized Pro Metadata List ──
    $: listRange =
        $galleryViewMode === 'list'
            ? getVisibleGridRange(visiblePhotos.length, 1, 69, 0, Math.max(0, scrollBucket - 120), viewportHeight, 5)
            : { startIndex: 0, endIndex: 0, topPadding: 0, bottomPadding: 0, totalHeight: 0, columns: 1 };
    $: visibleListPhotos = $galleryViewMode === 'list' ? visiblePhotos.slice(listRange.startIndex, listRange.endIndex) : [];

    // Directional idle lookahead pre-warmer: fetches & GPU-decodes upcoming rows ahead of scroll
    $: {
        let lookaheadPaths: string[] = [];
        if ($galleryViewMode === 'expressive' && expressiveItems.length > 0 && lastExprEnd > lastExprStart) {
            const slice = computePrefetchSlice(lastExprStart, lastExprEnd, expressiveItems.length, scrollDirection, 4);
            for (let i = slice.start; i < slice.end; i++) {
                const it = expressiveItems[i];
                if (it && !isMosaicDateBreak(it)) {
                    for (const lp of (it as MosaicRow<Photo>).photos) {
                        lookaheadPaths.push(lp.photo.path);
                    }
                }
            }
        } else if ($galleryViewMode === 'wall' && visiblePhotos.length > 0) {
            const slice = computePrefetchSlice(wallRange.startIndex, wallRange.endIndex, visiblePhotos.length, scrollDirection, 8);
            lookaheadPaths = visiblePhotos.slice(slice.start, slice.end).map((p) => p.path);
        } else if ($galleryViewMode === 'contact' && visiblePhotos.length > 0) {
            const slice = computePrefetchSlice(contactRange.startIndex, contactRange.endIndex, visiblePhotos.length, scrollDirection, 12);
            lookaheadPaths = visiblePhotos.slice(slice.start, slice.end).map((p) => p.path);
        } else if ($galleryViewMode === 'list' && visiblePhotos.length > 0) {
            const slice = computePrefetchSlice(listRange.startIndex, listRange.endIndex, visiblePhotos.length, scrollDirection, 12);
            lookaheadPaths = visiblePhotos.slice(slice.start, slice.end).map((p) => p.path);
        } else if ($galleryViewMode === 'mosaic' && visibleMasonryTiles.length > 0 && visiblePhotos.length > 0) {
            const lastVisibleId = visibleMasonryTiles[visibleMasonryTiles.length - 1]?.photo.id;
            const anchorIdx = lastVisibleId ? visiblePhotos.findIndex((p) => p.id === lastVisibleId) : -1;
            if (anchorIdx >= 0) {
                const slice = computePrefetchSlice(
                    Math.max(0, anchorIdx - visibleMasonryTiles.length),
                    anchorIdx + 1,
                    visiblePhotos.length,
                    scrollDirection,
                    12,
                );
                lookaheadPaths = visiblePhotos.slice(slice.start, slice.end).map((p) => p.path);
            }
        }
        if (lookaheadPaths.length > 0) {
            prefetchThumbnails(lookaheadPaths);
        }
    }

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
        activeSmartAlbumId = null;
        stackBursts = false;
        expandedBurstIds = new Set();
        clearActiveAlbum();
        activeClusterFilter.set(null);
        filters.update((f) => ({ ...f, selectedFolder: null, selectedYear: null, selectedMonth: null }));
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
    <FramelessDragBar paddingClass="px-4 sm:px-6 md:px-9" />
    <!-- Single Scrollable Canvas: Airy Apple Photos Header + Virtualized 120fps Photography -->
    <div
        bind:this={scrollContainerEl}
        class="flex-1 overflow-y-auto px-4 pb-28 sm:px-6 md:px-9 {$windowControlsVisible ? 'pt-0.5' : 'pt-5 md:pt-6'} {isScrolling ? 'gallery-scrolling' : ''}"
        style="will-change: scroll-position; contain: strict;"
    >
        <!-- Minimal, Quiet Top Title Row -->
        <!-- svelte-ignore a11y-no-static-element-interactions -->
        <header
            on:mousedown={startDragAppWindow}
            class="mb-5 flex flex-wrap items-center justify-between gap-3 sm:mb-6"
        >
            <div class="flex min-w-0 items-baseline gap-2.5 sm:gap-3">
                <h1
                    class="truncate text-[24px] font-semibold tracking-[-0.03em] leading-none sm:text-[28px]"
                    style="color: var(--text-primary);"
                >
                    {$activeClusterFilter?.title || activeSmartAlbum?.name || activeAlbumObj?.name || selectedCategory || $filters.selectedFolder || ($filters.selectedYear !== null ? ($filters.selectedMonth !== null ? `${new Date($filters.selectedYear, $filters.selectedMonth, 1).toLocaleString('en-US', { month: 'long' })} ${$filters.selectedYear}` : String($filters.selectedYear)) : 'Photos')}
                </h1>
                    <span class="shrink-0 text-sm font-medium tabular-nums" style="color: var(--text-tertiary);">
                        {visiblePhotos.length}{#if collapsedBurstCount > 0} · {collapsedBurstCount} stacked{/if}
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
                <!-- Soft Tonal Search Pill (Desktop/Tablet — Offline Semantic + EXIF) -->
                <div class="relative hidden sm:flex items-center w-48 md:w-56 focus-within:w-64 transition-[width] duration-200">
                    <Search
                        size={14}
                        class="pointer-events-none absolute left-3.5"
                        style="color: var(--text-tertiary);"
                    />
                    <input
                        type="text"
                        bind:value={$searchQuery}
                        placeholder="Search scenes or EXIF…"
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

                <!-- Library & Folder Import Trigger -->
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
                    class="press-tactile flex h-9 w-9 items-center justify-center rounded-full sm:h-10 sm:w-10"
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
                    class="press-tactile flex h-9 w-9 items-center justify-center rounded-full sm:h-10 sm:w-10"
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
                    class="press-tactile flex h-9 w-9 items-center justify-center rounded-full sm:h-10 sm:w-10"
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
                        class="popover-spring absolute right-0 top-12 z-[150] max-h-[76vh] w-[min(20rem,calc(100vw-2rem))] overflow-y-auto rounded-3xl border p-4 shadow-2xl"
                        style="background: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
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

                        <!-- Category / Source -->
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

                        <!-- Culling & Burst Auto-Stacking -->
                        <div class="mb-4 border-t pt-3.5 space-y-2.5" style="border-color: var(--border-subtle);">
                            <div class="flex items-center justify-between">
                                <p class="text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                    Culling & Bursts
                                </p>
                                <button
                                    type="button"
                                    class="rounded-full px-2.5 py-0.5 text-[11px] font-medium transition-colors"
                                    style="background: {stackBursts ? 'var(--accent)' : 'var(--bg-surface)'}; color: {stackBursts ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                    on:click={() => (stackBursts = !stackBursts)}
                                >
                                    {stackBursts ? 'Bursts Stacked' : 'Stack Bursts'}
                                </button>
                            </div>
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

                        <!-- Smart Albums -->
                        <div class="mb-4 border-t pt-3.5" style="border-color: var(--border-subtle);">
                            <div class="mb-2 flex items-center justify-between">
                                <p class="text-[11px] font-semibold tracking-wide" style="color: var(--text-tertiary);">
                                    Smart Albums
                                </p>
                                <button
                                    type="button"
                                    class="text-[11px] font-medium hover:underline"
                                    style="color: var(--accent-text);"
                                    on:click={() => {
                                        showPopover = false;
                                        showChronicleAtlas.set(true);
                                    }}
                                >
                                    Atlas & Gear →
                                </button>
                            </div>
                            <div class="flex flex-wrap gap-1.5">
                                {#each allSmartAlbums as sa (sa.id)}
                                    <button
                                        type="button"
                                        class="rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors"
                                        style="background: {activeSmartAlbumId === sa.id ? 'var(--accent)' : 'var(--bg-surface)'}; color: {activeSmartAlbumId === sa.id ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                        title={sa.description}
                                        on:click={() => (activeSmartAlbumId = activeSmartAlbumId === sa.id ? null : sa.id)}
                                    >
                                        {sa.name}
                                    </button>
                                {/each}
                            </div>
                        </div>

                        <!-- EXIF Smart Filters -->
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

        <!-- Empty Library State vs. Empty Filter State vs. Virtualized Views -->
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

        <!-- VIEW 0: VIRTUALIZED EXPRESSIVE MODE (Justified Aspect-Ratio Rows + Date Breaks + Panorama Heroes) -->
        {:else if $galleryViewMode === 'expressive'}
            <div
                data-expressive-grid
                class="relative w-full"
                style="height: {Math.max(320, expressiveTotalHeight + 24)}px; contain: layout style;"
            >
                {#each visibleExpressiveItems as item (isMosaicDateBreak(item) ? `db-${item.yOffset}-${item.month}-${item.year}` : `row-${item.yOffset}`)}
                    {#if isMosaicDateBreak(item)}
                        <div
                            class="absolute left-0 right-0 top-0"
                            style="transform: translate3d(0, {item.yOffset}px, 0); height: {item.height}px; contain: layout style;"
                        >
                            <DateBreak month={item.month} year={item.year} />
                        </div>
                    {:else}
                        {@const row = asMosaicRow(item)}
                        {#each row.photos as lp (lp.photo.id)}
                            {@const photo = lp.photo}
                            {@const rec = getCuratedRecord(photo.id)}
                            {@const exif = formatPhotoExif(photo, rec)}
                            {@const isSel = $selectedPhotoIds.has(photo.id)}
                            {@const flag = $photoFlags[photo.id] ?? 'none'}
                            <article
                                data-expressive-tile={photo.id}
                                class="gallery-tile group absolute left-0 top-0 overflow-hidden {row.isHero ? 'rounded-[24px]' : 'rounded-[18px]'}"
                                style="transform: translate3d({Math.round(lp.x)}px, {Math.round(row.yOffset)}px, 0); width: {Math.round(lp.width)}px; height: {Math.round(lp.height)}px; background: var(--bg-surface); outline: {isSel ? '3px solid var(--accent)' : '1px solid var(--border-subtle)'}; outline-offset: {isSel ? '-3px' : '-1px'}; opacity: {flag === 'reject' ? 0.45 : 1}; contain: layout style paint;"
                            >
                                <button
                                    type="button"
                                    class="tile-press block h-full w-full text-left focus-visible:outline-none"
                                    on:click={(e) => handleTileClick(e, photo)}
                                >
                                    <GridImage
                                        path={photo.path}
                                        overrideSrc={$editedPreviewCache[photo.id] ?? null}
                                        alt={rec?.title || photo.filename}
                                        fallbackLabel={photo.filename}
                                        imgClass="gallery-tile-img block h-full w-full object-cover transition-transform duration-300 ease-out group-hover:scale-[1.032]"
                                    />
                                </button>

                                {#if photo.mediaType === 'video'}
                                    <span
                                        class="pointer-events-none absolute left-3 bottom-3 flex items-center gap-1 rounded-full bg-black/75 px-2.5 py-1 text-[10px] font-semibold text-white"
                                    >
                                        <Play size={10} fill="currentColor" /> Video
                                    </span>
                                {/if}

                                {#if stackBursts}
                                    {@const bInfo = burstInfoByPhotoId.get(photo.id)}
                                    {#if bInfo}
                                        <button
                                            type="button"
                                            data-burst-stack-toggle={bInfo.stackId}
                                            class="absolute left-3 bottom-3 z-10 flex items-center gap-1 rounded-full bg-black/80 px-2.5 py-1 font-mono-tech text-[10px] font-semibold text-white shadow hover:bg-black"
                                            title={bInfo.expanded ? 'Collapse burst stack' : 'Expand burst stack'}
                                            on:click|stopPropagation={() => toggleBurstStack(bInfo.stackId)}
                                        >
                                            <span>{bInfo.count} shots · {bInfo.expanded ? 'Collapse' : 'Expand'}</span>
                                        </button>
                                    {/if}
                                {/if}

                                <!-- Top-left Select Circle (zero backdrop-blur for 120fps WebKitGTK) -->
                                <button
                                    type="button"
                                    class="absolute left-3 top-3 flex h-7 w-7 items-center justify-center rounded-full transition-opacity duration-150 {isSel ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'}"
                                    style="background: {isSel ? 'var(--accent)' : 'rgba(12, 15, 22, 0.72)'}; color: {isSel ? 'var(--accent-on)' : '#fff'}; border: 1.5px solid {isSel ? 'var(--accent)' : 'rgba(255,255,255,0.68)'};"
                                    aria-label="Select photograph"
                                    aria-pressed={isSel}
                                    on:click|stopPropagation={() => togglePhotoSelection(photo.id)}
                                >
                                    {#if isSel}
                                        <Check size={13} strokeWidth={2.8} />
                                    {/if}
                                </button>

                                <!-- Top-right Quiet Hover Actions -->
                                <div class="absolute right-3 top-3 flex items-center gap-1.5 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                                    {#if photo.mediaType !== 'video'}
                                        <button
                                            type="button"
                                            class="flex h-8 w-8 items-center justify-center rounded-full bg-black/70 text-white transition-transform hover:scale-105 hover:bg-black/85"
                                            title="Edit in Darkroom"
                                            aria-label="Develop in Darkroom"
                                            on:click|stopPropagation={(e) => openDarkroomWithHero(e, photo)}
                                        >
                                            <Pencil size={13} />
                                        </button>
                                        <button
                                            type="button"
                                            class="flex h-8 w-8 items-center justify-center rounded-full bg-black/70 text-white transition-transform hover:scale-105 hover:bg-black/85"
                                            title="Frame & Watermark"
                                            aria-label="Open in Frame Atelier"
                                            on:click|stopPropagation={() => dispatch('openAtelier', photo)}
                                        >
                                            <Frame size={13} />
                                        </button>
                                    {/if}
                                    <button
                                        type="button"
                                        class="press-tactile flex h-8 w-8 items-center justify-center rounded-full bg-black/70 hover:scale-105 hover:bg-black/85"
                                        style="color: {photo.isFavorite ? '#FF5E7E' : '#FFFFFF'};"
                                        title="Favorite"
                                        aria-label="Toggle Favorite"
                                        on:click|stopPropagation={() => triggerTileFavorite(photo.id)}
                                    >
                                        <span class={heartPopPhotoId === photo.id ? 'heart-pop inline-flex' : 'inline-flex'}>
                                            <Heart size={13} fill={photo.isFavorite ? 'currentColor' : 'none'} />
                                        </span>
                                    </button>
                                </div>

                                <!-- Bottom Whisper Hover Caption -->
                                <div class="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/75 via-black/30 to-transparent px-4 pb-3 pt-10 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                                    <p class="truncate text-[13.5px] font-medium text-white">
                                        {rec?.title || photo.filename}
                                    </p>
                                    <p class="mt-0.5 truncate text-[11px] text-white/75">
                                        {exif.subtitle}
                                    </p>
                                </div>
                            </article>
                        {/each}
                    {/if}
                {/each}
            </div>

        <!-- VIEW 1: VIRTUALIZED MOSAIC (Shortest-Column Squircle Masonry — Never Collapses!) -->
        {:else if $galleryViewMode === 'mosaic'}
            <div
                data-mosaic-grid
                class="relative w-full"
                style="height: {Math.max(320, masonryLayout.totalHeight + 24)}px; contain: layout style;"
            >
                {#each visibleMasonryTiles as tile (tile.photo.id)}
                    {@const photo = tile.photo}
                    {@const rec = getCuratedRecord(photo.id)}
                    {@const exif = formatPhotoExif(photo, rec)}
                    {@const isSel = $selectedPhotoIds.has(photo.id)}
                    {@const flag = $photoFlags[photo.id] ?? 'none'}
                    <article
                        data-mosaic-tile={photo.id}
                        class="gallery-tile group absolute left-0 top-0 overflow-hidden rounded-[20px]"
                        style="transform: translate3d({tile.x}px, {tile.y}px, 0); width: {tile.width}px; height: {tile.height}px; background: var(--bg-surface); outline: {isSel ? '3px solid var(--accent)' : '1px solid var(--border-subtle)'}; outline-offset: {isSel ? '-3px' : '-1px'}; opacity: {flag === 'reject' ? 0.45 : 1}; contain: layout style paint;"
                    >
                        <button
                            type="button"
                            class="tile-press block h-full w-full text-left focus-visible:outline-none"
                            on:click={(e) => handleTileClick(e, photo)}
                        >
                            <GridImage
                                path={photo.path}
                                overrideSrc={$editedPreviewCache[photo.id] ?? null}
                                alt={rec?.title || photo.filename}
                                fallbackLabel={photo.filename}
                                imgClass="gallery-tile-img block h-full w-full object-cover transition-transform duration-300 ease-out group-hover:scale-[1.028]"
                            />
                        </button>

                        {#if photo.mediaType === 'video'}
                            <span class="pointer-events-none absolute left-3 bottom-3 flex items-center gap-1 rounded-full bg-black/75 px-2.5 py-1 text-[10px] font-semibold text-white">
                                <Play size={10} fill="currentColor" /> Video
                            </span>
                        {/if}

                        {#if stackBursts}
                            {@const bInfo = burstInfoByPhotoId.get(photo.id)}
                            {#if bInfo}
                                <button
                                    type="button"
                                    data-burst-stack-toggle={bInfo.stackId}
                                    class="absolute left-3 bottom-3 z-10 flex items-center gap-1 rounded-full bg-black/80 px-2.5 py-1 font-mono-tech text-[10px] font-semibold text-white shadow hover:bg-black"
                                    title={bInfo.expanded ? 'Collapse burst stack' : 'Expand burst stack'}
                                    on:click|stopPropagation={() => toggleBurstStack(bInfo.stackId)}
                                >
                                    <span>{bInfo.count} shots · {bInfo.expanded ? 'Collapse' : 'Expand'}</span>
                                </button>
                            {/if}
                        {/if}

                        <!-- Top-left Select Circle -->
                        <button
                            type="button"
                            class="absolute left-3 top-3 flex h-7 w-7 items-center justify-center rounded-full transition-opacity duration-150 {isSel ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'}"
                            style="background: {isSel ? 'var(--accent)' : 'rgba(12, 15, 22, 0.72)'}; color: {isSel ? 'var(--accent-on)' : '#fff'}; border: 1.5px solid {isSel ? 'var(--accent)' : 'rgba(255,255,255,0.68)'};"
                            aria-label="Select photograph"
                            aria-pressed={isSel}
                            on:click|stopPropagation={() => togglePhotoSelection(photo.id)}
                        >
                            {#if isSel}
                                <Check size={13} strokeWidth={2.8} />
                            {/if}
                        </button>

                        <!-- Top-right Quiet Hover Actions -->
                        <div class="absolute right-3 top-3 flex items-center gap-1.5 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                            {#if photo.mediaType !== 'video'}
                                <button
                                    type="button"
                                    class="flex h-8 w-8 items-center justify-center rounded-full bg-black/70 text-white transition-transform hover:scale-105 hover:bg-black/85"
                                    title="Edit in Darkroom"
                                    aria-label="Develop in Darkroom"
                                    on:click|stopPropagation={(e) => openDarkroomWithHero(e, photo)}
                                >
                                    <Pencil size={13} />
                                </button>
                                <button
                                    type="button"
                                    class="flex h-8 w-8 items-center justify-center rounded-full bg-black/70 text-white transition-transform hover:scale-105 hover:bg-black/85"
                                    title="Frame & Watermark"
                                    aria-label="Open in Frame Atelier"
                                    on:click|stopPropagation={() => dispatch('openAtelier', photo)}
                                >
                                    <Frame size={13} />
                                </button>
                            {/if}
                            <button
                                type="button"
                                class="flex h-8 w-8 items-center justify-center rounded-full bg-black/70 transition-transform hover:scale-105 hover:bg-black/85"
                                style="color: {photo.isFavorite ? '#FF5E7E' : '#FFFFFF'};"
                                title="Favorite"
                                aria-label="Toggle Favorite"
                                on:click|stopPropagation={() => toggleFavorite(photo.id)}
                            >
                                <Heart size={13} fill={photo.isFavorite ? 'currentColor' : 'none'} />
                            </button>
                        </div>

                        <!-- Bottom Whisper Hover Caption -->
                        <div class="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/75 via-black/30 to-transparent px-4 pb-3 pt-10 opacity-0 transition-opacity duration-150 group-hover:opacity-100">
                            <p class="truncate text-[13.5px] font-medium text-white">
                                {rec?.title || photo.filename}
                            </p>
                            <p class="mt-0.5 truncate text-[11px] text-white/75">
                                {exif.subtitle}
                            </p>
                        </div>
                    </article>
                {/each}
            </div>

        <!-- VIEW 2: VIRTUALIZED MUSEUM WALL -->
        {:else if $galleryViewMode === 'wall'}
            <div
                class="mx-auto max-w-6xl py-2"
                style="padding-top: {wallRange.topPadding}px; padding-bottom: {wallRange.bottomPadding}px;"
            >
                <div class="grid grid-cols-1 gap-10 md:grid-cols-2">
                    {#each visibleWallPhotos as photo, i (photo.id)}
                        {@const idx = wallRange.startIndex + i}
                        {@const rec = getCuratedRecord(photo.id)}
                        {@const exif = formatPhotoExif(photo, rec)}
                        <article class="group flex flex-col" style="contain: layout style;">
                            <div
                                class="relative overflow-hidden rounded-[22px] p-6 text-left transition-transform duration-300 group-hover:-translate-y-0.5"
                                style="background: var(--bg-elevated); box-shadow: var(--shadow-md);"
                            >
                                <div class="relative aspect-[4/3] w-full overflow-hidden rounded-xl bg-black/5">
                                    <button
                                        type="button"
                                        class="h-full w-full text-left"
                                        on:click={() => dispatch('openDetail', photo)}
                                    >
                                        <GridImage
                                            path={photo.path}
                                            overrideSrc={$editedPreviewCache[photo.id] ?? null}
                                            alt={rec?.title || photo.filename}
                                            fallbackLabel={photo.filename}
                                            imgClass="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                                        />
                                    </button>
                                    {#if stackBursts}
                                        {@const bInfo = burstInfoByPhotoId.get(photo.id)}
                                        {#if bInfo}
                                            <button
                                                type="button"
                                                data-burst-stack-toggle={bInfo.stackId}
                                                class="absolute left-3 bottom-3 z-10 flex items-center gap-1 rounded-full bg-black/80 px-2.5 py-1 font-mono-tech text-[10px] font-semibold text-white shadow hover:bg-black"
                                                title={bInfo.expanded ? 'Collapse burst stack' : 'Expand burst stack'}
                                                on:click|stopPropagation={() => toggleBurstStack(bInfo.stackId)}
                                            >
                                                <span>{bInfo.count} shots · {bInfo.expanded ? 'Collapse' : 'Expand'}</span>
                                            </button>
                                        {/if}
                                    {/if}
                                </div>
                            </div>

                            <div class="mt-3.5 flex items-baseline justify-between gap-4 px-2">
                                <div class="min-w-0">
                                    <h3 class="truncate font-display text-[17px] font-normal" style="color: var(--text-primary);">
                                        {rec?.title || photo.filename}
                                    </h3>
                                    <p class="mt-0.5 truncate text-xs" style="color: var(--text-tertiary);">
                                        {String(idx + 1).padStart(2, '0')} · {exif.subtitle}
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
            </div>

        <!-- VIEW 3: VIRTUALIZED ANALOG CONTACT SHEET -->
        {:else if $galleryViewMode === 'contact'}
            <div class="mx-auto max-w-7xl rounded-[28px] bg-[#121318] p-6 text-[#EDEBE5] shadow-2xl">
                <div class="mb-5 flex items-center justify-between border-b border-white/10 pb-3 font-mono-tech text-[11px] uppercase tracking-[0.16em] text-white/55">
                    <span>Galleria Proof Sheet · 120 / 35mm</span>
                    <span>{visiblePhotos.length} Frames</span>
                </div>
                <div style="padding-top: {contactRange.topPadding}px; padding-bottom: {contactRange.bottomPadding}px;">
                    <div class="grid grid-cols-2 gap-5 sm:grid-cols-3 lg:grid-cols-4">
                        {#each visibleContactPhotos as photo, i (photo.id)}
                            {@const idx = contactRange.startIndex + i}
                            {@const rec = getCuratedRecord(photo.id)}
                            <div class="group flex flex-col" style="contain: layout style;">
                                <div class="mb-1.5 flex items-center justify-between font-mono-tech text-[10px] text-[#7EB2FF]">
                                    <span>{String(idx + 1).padStart(2, '0')}A</span>
                                    <span class="text-white/45">{rec?.filmStock || photo.source || 'RAW'}</span>
                                </div>
                                <div class="relative aspect-[3/2] overflow-hidden rounded-xl border border-white/10 bg-black transition-colors group-hover:border-[#7EB2FF]/70">
                                    <button
                                        type="button"
                                        class="h-full w-full"
                                        on:click={() => dispatch('openDetail', photo)}
                                    >
                                        <GridImage
                                            path={photo.path}
                                            overrideSrc={$editedPreviewCache[photo.id] ?? null}
                                            alt={rec?.title || photo.filename}
                                            fallbackLabel={photo.filename}
                                        />
                                    </button>
                                    {#if stackBursts}
                                        {@const bInfo = burstInfoByPhotoId.get(photo.id)}
                                        {#if bInfo}
                                            <button
                                                type="button"
                                                data-burst-stack-toggle={bInfo.stackId}
                                                class="absolute left-2 bottom-2 z-10 flex items-center gap-1 rounded-full bg-black/85 px-2 py-0.5 font-mono-tech text-[9.5px] font-semibold text-white shadow hover:bg-black"
                                                title={bInfo.expanded ? 'Collapse burst stack' : 'Expand burst stack'}
                                                on:click|stopPropagation={() => toggleBurstStack(bInfo.stackId)}
                                            >
                                                <span>{bInfo.count} · {bInfo.expanded ? 'Collapse' : 'Expand'}</span>
                                            </button>
                                        {/if}
                                    {/if}
                                </div>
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
            </div>

        <!-- VIEW 4: VIRTUALIZED PRO METADATA LIST -->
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
                        {#if listRange.topPadding > 0}
                            <tr aria-hidden="true"><td colspan="5" style="height: {listRange.topPadding}px; padding: 0;" /></tr>
                        {/if}
                        {#each visibleListPhotos as photo (photo.id)}
                            {@const rec = getCuratedRecord(photo.id)}
                            {@const exif = formatPhotoExif(photo, rec)}
                            {@const rating = $photoRatings[photo.id] ?? 0}
                            {@const flag = $photoFlags[photo.id] ?? 'none'}
                            <tr class="border-b transition-colors hover:bg-black/[0.025] dark:hover:bg-white/[0.025]" style="border-color: var(--border-subtle);">
                                <td class="px-5 py-3">
                                    <button
                                        type="button"
                                        class="flex items-center gap-3.5 text-left"
                                        on:click={() => dispatch('openDetail', photo)}
                                    >
                                        <div class="h-11 w-14 shrink-0 overflow-hidden rounded-xl">
                                            <GridImage
                                                path={photo.path}
                                                overrideSrc={$editedPreviewCache[photo.id] ?? null}
                                                alt={rec?.title || photo.filename}
                                            />
                                        </div>
                                        <div class="min-w-0 max-w-[220px]">
                                            <div class="truncate text-[13px] font-medium" style="color: var(--text-primary);">
                                                {rec?.title || photo.filename}
                                            </div>
                                            <div class="truncate text-[11px]" style="color: var(--text-tertiary);">
                                                {rec?.location || photo.source || photo.folderRel || 'Archive'}
                                            </div>
                                        </div>
                                    </button>
                                </td>
                                <td class="px-3 py-3" style="color: var(--text-secondary);">
                                    <div>{exif.camera}</div>
                                    <div class="text-[11px]" style="color: var(--text-tertiary);">{exif.lens !== '—' ? exif.lens : ''}</div>
                                </td>
                                <td class="font-mono-tech px-3 py-3 text-[11px]" style="color: var(--text-secondary);">
                                    {exif.exposure}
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
                        {#if listRange.bottomPadding > 0}
                            <tr aria-hidden="true"><td colspan="5" style="height: {listRange.bottomPadding}px; padding: 0;" /></tr>
                        {/if}
                    </tbody>
                </table>
            </div>
        {/if}
        </div>
    </div>

    <!-- Floating Multi-Select Action Pill -->
    {#if selectedCount > 0}
        <div
            class="fixed bottom-20 left-1/2 z-[125] flex -translate-x-1/2 items-center gap-2 rounded-full border px-4 py-2"
            style="background: var(--bg-glass-strong); border-color: var(--border-subtle); box-shadow: var(--m3-pill-shadow);"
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
