<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy, tick } from 'svelte';
    import {
        selectedPhoto,
        filteredPhotos,
        editedPreviewCache,
        photoRatings,
        photoFlags,
        appSettings,
        applyDynamicAccentOverride,
        consumeHeroOrigin,
        showCullingHud,
        setPhotoRating,
        togglePhotoFlag,
        toggleFavorite,
        deletePhotos,
        convertFileSource,
        albums,
        createTag,
        tagPhotos,
        untagPhotos,
        addToAlbum,
        invokeCommand,
        openConfirmDialog,
        openPromptDialog,
        pushToast,
        type Photo,
        type Tag,
    } from '../lib/store';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { applyPhotoDynamicTint, type PhotoM3Tokens } from '../lib/ambientColor';
    import { computeLoupeZoom, clampLoupePan, type LoupeState } from '../lib/editing/darkroomTools';
    import { formatPhotoExif } from '../lib/virtualGrid';
    import { getCachedThumb } from '../lib/thumbLoader';
    import { computeFocusPeakingOverlay } from '../lib/culling/burstStack';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import {
        X,
        ChevronLeft,
        ChevronRight,
        SlidersHorizontal,
        Frame,
        Presentation,
        Heart,
        Star,
        Flag,
        Slash,
        Info,
        Trash2,
        Plus,
        ZoomIn,
        ZoomOut,
        ImageOff,
        Focus,
        FastForward,
    } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        close: void;
        openDarkroom: Photo;
        openAtelier: Photo;
        startExhibition: number;
    }>();

    let showInfo = typeof window !== 'undefined' ? window.innerWidth >= 768 : true;
    let photoTags: Tag[] = [];
    let heroImgEl: HTMLImageElement;
    let heroAnimStyle = '';
    let lastHeroId = -1;
    let dynamicTokens: PhotoM3Tokens | null = null;
    let lastTintKey = '';
    let imgFailed = false;
    let fullImgLoaded = false;

    // 100%/200% Loupe Zoom & Pan + Touch/Trackpad Gestures + Focus-Peaking + Auto-Advance Culling
    let loupe: LoupeState = { zoom: 1, panX: 0, panY: 0 };
    let panning = false;
    let panStart = { x: 0, y: 0, panX: 0, panY: 0 };
    let gestureSwipeStart: { x: number; y: number; time: number } | null = null;
    let focusPeakingEnabled = false;
    let autoAdvanceCulling = false;
    let focusSharpPercent = 0;
    let focusCanvasEl: HTMLCanvasElement;
    let navDirection: 'next' | 'prev' | null = null;
    let navDirectionTimer: ReturnType<typeof setTimeout> | null = null;
    let heartPopTick = 0;
    let starPopIndex = 0;

    async function drawFocusPeakFromElement(img: HTMLImageElement): Promise<boolean> {
        if (!focusCanvasEl || !img.complete || img.naturalWidth === 0) return false;
        const scale = Math.min(1, 680 / Math.max(1, img.naturalWidth, img.naturalHeight));
        const w = Math.max(8, Math.round(img.naturalWidth * scale));
        const h = Math.max(8, Math.round(img.naturalHeight * scale));
        focusCanvasEl.width = w;
        focusCanvasEl.height = h;
        const ctx = focusCanvasEl.getContext('2d', { willReadFrequently: true });
        if (!ctx) return false;
        ctx.drawImage(img, 0, 0, w, h);
        const imgData = ctx.getImageData(0, 0, w, h);
        const peak = computeFocusPeakingOverlay(imgData.data, w, h, { threshold: 72 });
        focusSharpPercent = peak.sharpPercent;
        ctx.clearRect(0, 0, w, h);
        ctx.putImageData(new ImageData(new Uint8ClampedArray(peak.overlay), w, h), 0, 0);
        return true;
    }

    async function renderFocusPeakOverlay() {
        if (!focusCanvasEl || !focusPeakingEnabled) return;
        if (heroImgEl && heroImgEl.complete && heroImgEl.naturalWidth > 0) {
            try {
                if (await drawFocusPeakFromElement(heroImgEl)) return;
            } catch {
                // Fall through to CORS-clean thumbnail/reloaded image
            }
        }
        const fallback = thumbFallbackSrc || imgSrc;
        if (!fallback) return;
        const probe = new Image();
        if (!fallback.startsWith('blob:') && !fallback.startsWith('data:')) {
            probe.crossOrigin = 'anonymous';
        }
        probe.onload = async () => {
            if (!focusPeakingEnabled) return;
            try {
                await drawFocusPeakFromElement(probe);
            } catch {
                const ctx = focusCanvasEl?.getContext('2d', { willReadFrequently: true });
                if (ctx && focusCanvasEl) ctx.clearRect(0, 0, focusCanvasEl.width, focusCanvasEl.height);
                pushToast('Focus Peaking unavailable for this image source (cross-origin protected)', 'info');
            }
        };
        probe.src = fallback;
    }

    function toggleFocusPeaking() {
        focusPeakingEnabled = !focusPeakingEnabled;
        if (focusPeakingEnabled) {
            tick().then(() => void renderFocusPeakOverlay());
            pushToast('Focus Peaking ON — sharp edges highlighted in amber', 'info');
        } else {
            focusSharpPercent = 0;
            pushToast('Focus Peaking OFF', 'info');
        }
    }

    function toggleAutoAdvance() {
        autoAdvanceCulling = !autoAdvanceCulling;
        pushToast(
            autoAdvanceCulling
                ? 'Auto-Next ON — advances automatically after rating (1–5) or flagging (P/X)'
                : 'Auto-Next OFF',
            'info',
        );
    }

    $: currentPhoto = $selectedPhoto;
    $: isVideo = currentPhoto?.mediaType === 'video';
    $: currentIdx = currentPhoto ? $filteredPhotos.findIndex((p) => p.id === currentPhoto.id) : -1;
    $: rec = currentPhoto ? getCuratedRecord(currentPhoto.id) : undefined;
    $: exif = currentPhoto ? formatPhotoExif(currentPhoto, rec) : null;
    $: rating = currentPhoto ? ($photoRatings[currentPhoto.id] ?? 0) : 0;
    $: flag = currentPhoto ? ($photoFlags[currentPhoto.id] ?? 'none') : 'none';
    $: imgSrc = currentPhoto ? ($editedPreviewCache[currentPhoto.id] || convertFileSource(currentPhoto.path)) : '';
    $: thumbFallbackSrc = currentPhoto && !$editedPreviewCache[currentPhoto.id] ? getCachedThumb(currentPhoto.path) : null;

    $: if (currentPhoto) {
        loadTagsFor(currentPhoto.id);
        if (currentPhoto.id !== lastHeroId) {
            lastHeroId = currentPhoto.id;
            imgFailed = false;
            fullImgLoaded = false;
            focusSharpPercent = 0;
            loupe = { zoom: 1, panX: 0, panY: 0 };
            runHeroFlip(currentPhoto.id);
            // Warm adjacent prev/next full images so arrow navigation has zero white flash
            if (typeof Image !== 'undefined') {
                for (const offset of [-1, 1]) {
                    const neighbor = $filteredPhotos[currentIdx + offset];
                    if (neighbor && neighbor.mediaType !== 'video') {
                        const preload = new Image();
                        preload.decoding = 'async';
                        preload.src = $editedPreviewCache[neighbor.id] || convertFileSource(neighbor.path);
                    }
                }
            }
        }
    } else {
        if (lastHeroId !== -1) {
            lastHeroId = -1;
            lastTintKey = '';
            dynamicTokens = null;
            applyDynamicAccentOverride(null);
        }
    }

    // Photo-Adaptive M3 Expressive Dynamic Tinting (sample from cached thumbnail to save 40-100MB RAM)
    $: if (currentPhoto && imgSrc) {
        const tintSource = thumbFallbackSrc || imgSrc;
        const key = `${currentPhoto.id}:${tintSource}:${$appSettings.theme}:${$appSettings.dynamicPhotoTint}`;
        if (key !== lastTintKey) {
            lastTintKey = key;
            if ($appSettings.dynamicPhotoTint && !isVideo) {
                applyPhotoDynamicTint(tintSource, $appSettings.theme).then((tokens) => {
                    if ($selectedPhoto?.id === currentPhoto.id && $appSettings.dynamicPhotoTint && tokens) {
                        dynamicTokens = tokens;
                        applyDynamicAccentOverride(tokens);
                    }
                });
            } else {
                dynamicTokens = null;
                applyDynamicAccentOverride(null);
            }
        }
    }

    async function runHeroFlip(photoId: number) {
        const origin = consumeHeroOrigin(photoId);
        if (!origin) return;
        await tick();
        if (!heroImgEl) return;
        const target = heroImgEl.getBoundingClientRect();
        if (target.width <= 0 || target.height <= 0) return;

        const dx = origin.left + origin.width / 2 - (target.left + target.width / 2);
        const dy = origin.top + origin.height / 2 - (target.top + target.height / 2);
        const s = Math.max(0.18, Math.min(origin.width / target.width, origin.height / target.height));

        heroAnimStyle = `transform: translate(${dx}px, ${dy}px) scale(${s}); border-radius: ${origin.borderRadius}px; opacity: 0.72; transition: none;`;
        requestAnimationFrame(() => {
            requestAnimationFrame(() => {
                heroAnimStyle = 'transform: translate(0, 0) scale(1); border-radius: 12px; opacity: 1; transition: transform 320ms cubic-bezier(0.22, 1, 0.36, 1), opacity 220ms ease-out, border-radius 320ms ease;';
                setTimeout(() => {
                    heroAnimStyle = '';
                }, 350);
            });
        });
    }

    async function loadTagsFor(photoId: number) {
        try {
            photoTags = (await invokeCommand<Tag[]>('get_photo_tags', { photoId })) ?? [];
        } catch {
            photoTags = [];
        }
    }

    function triggerNavDirection(dir: 'next' | 'prev') {
        navDirection = dir;
        if (navDirectionTimer) clearTimeout(navDirectionTimer);
        navDirectionTimer = setTimeout(() => {
            navDirection = null;
            navDirectionTimer = null;
        }, 240);
    }

    function prev() {
        if (currentIdx > 0) {
            triggerNavDirection('prev');
            selectedPhoto.set($filteredPhotos[currentIdx - 1]);
        }
    }

    function next() {
        if (currentIdx >= 0 && currentIdx < $filteredPhotos.length - 1) {
            triggerNavDirection('next');
            selectedPhoto.set($filteredPhotos[currentIdx + 1]);
        }
    }

    function toggleDetailLoupe(cx = 0.5, cy = 0.5) {
        loupe = computeLoupeZoom(loupe, loupe.zoom > 1.01 ? 1 : 2.2, cx, cy);
    }

    function stepDetailLoupe(delta: number) {
        const next = Math.max(1, Math.min(4, Number((loupe.zoom + delta).toFixed(2))));
        loupe = computeLoupeZoom(loupe, next < 1.05 ? 1 : next, 0.5, 0.5);
    }

    function resetDetailLoupe() {
        loupe = { zoom: 1, panX: 0, panY: 0 };
    }

    function handleStageDblClick(e: MouseEvent) {
        if (!heroImgEl) return;
        const rect = heroImgEl.getBoundingClientRect();
        const cx = Math.max(0, Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)));
        const cy = Math.max(0, Math.min(1, (e.clientY - rect.top) / Math.max(1, rect.height)));
        toggleDetailLoupe(cx, cy);
    }

    function handleStageWheel(e: WheelEvent) {
        if (!e.ctrlKey && !e.metaKey) return;
        e.preventDefault();
        const factor = e.deltaY < 0 ? 1.15 : 0.87;
        const nextZoom = Math.max(1, Math.min(4, Number((loupe.zoom * factor).toFixed(2))));
        loupe = computeLoupeZoom(loupe, nextZoom < 1.05 ? 1 : nextZoom, 0.5, 0.5);
    }

    function handleStagePointerDown(e: PointerEvent) {
        if (loupe.zoom <= 1.01) {
            if (e.button === 0) {
                gestureSwipeStart = { x: e.clientX, y: e.clientY, time: Date.now() };
            }
            return;
        }
        panning = true;
        panStart = { x: e.clientX, y: e.clientY, panX: loupe.panX, panY: loupe.panY };
    }

    function handleWindowPointerMove(e: PointerEvent) {
        if (!panning || !heroImgEl) return;
        const rect = heroImgEl.getBoundingClientRect();
        const dx = (e.clientX - panStart.x) / Math.max(1, rect.width);
        const dy = (e.clientY - panStart.y) / Math.max(1, rect.height);
        loupe = { ...loupe, ...clampLoupePan(loupe.zoom, panStart.panX + dx, panStart.panY + dy) };
    }

    function handleWindowPointerUp(e?: PointerEvent) {
        if (gestureSwipeStart && e && loupe.zoom <= 1.01) {
            const dx = e.clientX - gestureSwipeStart.x;
            const dy = e.clientY - gestureSwipeStart.y;
            const dt = Date.now() - gestureSwipeStart.time;
            if (dt < 450) {
                if (dy > 95 && Math.abs(dy) > Math.abs(dx) * 1.5) {
                    dispatch('close');
                } else if (Math.abs(dx) > 72 && Math.abs(dx) > Math.abs(dy) * 1.5) {
                    if (dx < 0) next();
                    else prev();
                }
            }
        }
        gestureSwipeStart = null;
        panning = false;
    }

    function rateWithHud(photoId: number, stars: number) {
        starPopIndex = stars;
        setPhotoRating(photoId, stars);
        if (stars === 0) showCullingHud('Rating Cleared', rec?.title || currentPhoto?.filename, 'neutral');
        else showCullingHud('★'.repeat(stars) + '☆'.repeat(5 - stars), `${stars} of 5 Stars`, 'accent');
        if (autoAdvanceCulling && stars > 0) {
            setTimeout(() => next(), 160);
        }
    }

    function flagWithHud(photoId: number, kind: 'pick' | 'reject') {
        const prevFlag = $photoFlags[photoId] ?? 'none';
        togglePhotoFlag(photoId, kind);
        if (prevFlag === kind) {
            showCullingHud('Flag Cleared', rec?.title || currentPhoto?.filename, 'neutral');
        } else if (kind === 'pick') {
            showCullingHud('Picked', 'Added to keeper selection', 'accent');
            if (autoAdvanceCulling) setTimeout(() => next(), 160);
        } else {
            showCullingHud('Rejected', 'Marked for archive cleanup', 'danger');
            if (autoAdvanceCulling) setTimeout(() => next(), 160);
        }
    }

    async function handleAddTag() {
        if (!currentPhoto) return;
        const name = await openPromptDialog({
            title: 'Add Tag',
            message: `Assign a keyword tag to ${rec?.title || currentPhoto.filename}.`,
            placeholder: 'e.g. Kyoto, Monochrome, Print Ready',
            confirmLabel: 'Add Tag',
        });
        if (!name) return;
        const created = await createTag(name);
        if (created) {
            await tagPhotos([currentPhoto.id], created.id);
            await loadTagsFor(currentPhoto.id);
            pushToast(`Tagged "${name}"`, 'success');
        }
    }

    async function handleRemoveTag(tagId: number) {
        if (!currentPhoto) return;
        await untagPhotos([currentPhoto.id], tagId);
        await loadTagsFor(currentPhoto.id);
    }

    async function handleAddToAlbum(e: Event) {
        if (!currentPhoto) return;
        const sel = e.target as HTMLSelectElement;
        const albumId = Number(sel.value);
        if (!albumId) return;
        await addToAlbum(albumId, [currentPhoto.id]);
        const alb = $albums.find((a) => a.id === albumId);
        pushToast(`Added to album "${alb?.name ?? 'Album'}"`, 'success');
        sel.value = '';
    }

    async function handleDelete() {
        if (!currentPhoto) return;
        const confirmed = await openConfirmDialog({
            title: 'Move to Archive Trash',
            message: `Move "${rec?.title || currentPhoto.filename}" to Trash? You can restore it later.`,
            confirmLabel: 'Move to Trash',
            danger: true,
        });
        if (!confirmed) return;
        await deletePhotos([currentPhoto.id]);
        pushToast('Moved photograph to Trash', 'info');
        selectedPhoto.set(null);
        dispatch('close');
    }

    function handleKeydown(e: KeyboardEvent) {
        if (!currentPhoto) return;
        if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
        const lower = e.key.toLowerCase();
        if (e.key === 'Escape') {
            if (loupe.zoom > 1.01) resetDetailLoupe();
            else dispatch('close');
        } else if (e.key === 'ArrowLeft') prev();
        else if (e.key === 'ArrowRight') next();
        else if (lower === 'i') showInfo = !showInfo;
        else if (lower === 'z' && !e.metaKey && !e.ctrlKey) {
            e.preventDefault();
            toggleDetailLoupe(0.5, 0.5);
        } else if ((e.key === '+' || e.key === '=') && !e.altKey) {
            e.preventDefault();
            stepDetailLoupe(0.5);
        } else if (e.key === '-' && !e.altKey) {
            e.preventDefault();
            stepDetailLoupe(-0.5);
        } else if (lower === 'p') flagWithHud(currentPhoto.id, 'pick');
        else if (lower === 'x') flagWithHud(currentPhoto.id, 'reject');
        else if (lower === 'd') dispatch('openDarkroom', currentPhoto);
        else if (e.key >= '1' && e.key <= '5') rateWithHud(currentPhoto.id, Number(e.key));
        else if (e.key === '0') rateWithHud(currentPhoto.id, 0);
    }

    onMount(() => {
        window.addEventListener('keydown', handleKeydown);
        window.addEventListener('pointermove', handleWindowPointerMove);
        window.addEventListener('pointerup', handleWindowPointerUp);
    });

    onDestroy(() => {
        if (navDirectionTimer) clearTimeout(navDirectionTimer);
        window.removeEventListener('keydown', handleKeydown);
        window.removeEventListener('pointermove', handleWindowPointerMove);
        window.removeEventListener('pointerup', handleWindowPointerUp);
        applyDynamicAccentOverride(null);
    });
</script>

{#if currentPhoto}
    <div
        class="backdrop-enter fixed inset-0 z-[900] flex flex-col transition-colors duration-500"
        style="background: {dynamicTokens ? `radial-gradient(circle at 42% 48%, ${dynamicTokens.surfaceTint}, transparent 68%), var(--bg-base)` : 'var(--bg-base)'};"
        role="dialog"
        aria-modal="true"
        aria-label="Photograph Inspection"
    >
        <!-- Seamless Top Frameless Drag Bar -->
        <FramelessDragBar bg="var(--bg-elevated)" paddingClass="px-3 sm:px-5" />

        <!-- Top Inspection Bar -->
        <!-- svelte-ignore a11y-no-static-element-interactions -->
        <header
            data-tauri-drag-region
            on:mousedown={startDragAppWindow}
            class="flex shrink-0 items-center justify-between gap-2 border-b px-3 sm:gap-4 sm:px-5 {$windowControlsVisible ? 'h-11' : 'h-13'}"
            style="border-color: var(--border-subtle); background: var(--bg-elevated);"
        >
            <div class="flex min-w-0 items-center gap-2 sm:gap-3">
                <button
                    type="button"
                    class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors hover:opacity-80"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    aria-label="Close lightbox"
                    on:click={() => dispatch('close')}
                >
                    <X size={16} />
                </button>
                <div class="min-w-0">
                    <h2 class="font-display truncate text-sm font-medium" style="color: var(--text-primary);">
                        {rec?.title || currentPhoto.filename}
                    </h2>
                    <p class="font-mono-tech hidden truncate text-[10px] sm:block" style="color: var(--text-tertiary);">
                        {currentIdx + 1} / {$filteredPhotos.length} · {currentPhoto.filename}{#if focusPeakingEnabled && focusSharpPercent > 0} · Peak {focusSharpPercent}%{/if}
                    </p>
                </div>
            </div>

            <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
                {#if !isVideo}
                    <button
                        type="button"
                        data-detail-focus-peak
                        aria-pressed={focusPeakingEnabled}
                        class="hidden items-center gap-1 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors md:flex"
                        style="background: {focusPeakingEnabled ? 'rgba(245, 158, 11, 0.2)' : 'var(--bg-surface)'}; border-color: {focusPeakingEnabled ? '#f59e0b' : 'transparent'}; color: {focusPeakingEnabled ? '#f59e0b' : 'var(--text-secondary)'};"
                        title="Toggle 1:1 Focus-Peaking Sharpness Overlay"
                        on:click={toggleFocusPeaking}
                    >
                        <Focus size={12} />
                        Focus Peak
                    </button>

                    <button
                        type="button"
                        data-detail-auto-next
                        aria-pressed={autoAdvanceCulling}
                        class="hidden items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors lg:flex"
                        style="background: {autoAdvanceCulling ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {autoAdvanceCulling ? 'var(--accent)' : 'transparent'}; color: {autoAdvanceCulling ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                        title="Automatically advance to next frame after rating (1–5) or flagging (P/X)"
                        on:click={toggleAutoAdvance}
                    >
                        <FastForward size={12} />
                        Auto-Next
                        {#if autoAdvanceCulling}
                            <span class="h-1.5 w-1.5 rounded-full" style="background: var(--accent);" />
                        {/if}
                    </button>

                    <div
                        class="hidden items-center gap-0.5 rounded-full p-0.5 sm:flex"
                        style="background: var(--bg-surface);"
                    >
                        <button
                            type="button"
                            data-detail-zoom-out
                            disabled={loupe.zoom <= 1.01}
                            class="flex h-6 w-6 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-black/5"
                            style="color: var(--text-secondary);"
                            title="Zoom Out (-)"
                            aria-label="Zoom out"
                            on:click={() => stepDetailLoupe(-0.5)}
                        >
                            <ZoomOut size={12} />
                        </button>
                        <button
                            type="button"
                            data-detail-loupe
                            class="flex items-center gap-1 rounded-full px-2 py-1 font-mono-tech text-[11px] font-medium whitespace-nowrap transition-colors"
                            style="background: {loupe.zoom > 1.01 ? 'var(--accent-subtle)' : 'transparent'}; color: {loupe.zoom > 1.01 ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                            title={loupe.zoom > 1.01 ? 'Reset to Fit (Z or Esc)' : 'Toggle Loupe Zoom (Z)'}
                            on:click={() => toggleDetailLoupe(0.5, 0.5)}
                        >
                            {loupe.zoom > 1.01 ? `${Math.round(loupe.zoom * 100)}%` : 'Fit'}
                        </button>
                        <button
                            type="button"
                            data-detail-zoom-in
                            disabled={loupe.zoom >= 3.99}
                            class="flex h-6 w-6 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-black/5"
                            style="color: var(--text-secondary);"
                            title="Zoom In (+)"
                            aria-label="Zoom in"
                            on:click={() => stepDetailLoupe(0.5)}
                        >
                            <ZoomIn size={12} />
                        </button>
                    </div>

                    <button
                        type="button"
                        class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 sm:px-4"
                        style="background: var(--accent); color: var(--accent-on);"
                        on:click={() => dispatch('openDarkroom', currentPhoto)}
                    >
                        <SlidersHorizontal size={13} />
                        Edit
                    </button>

                    <button
                        type="button"
                        class="flex items-center gap-1.5 rounded-full px-2.5 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5"
                        style="color: var(--text-primary); background: var(--bg-surface);"
                        on:click={() => dispatch('openAtelier', currentPhoto)}
                    >
                        <Frame size={13} />
                        <span class="hidden sm:inline">Frame</span>
                    </button>

                    <button
                        type="button"
                        class="hidden items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap md:flex"
                        style="background: var(--bg-surface); color: var(--text-secondary);"
                        on:click={() => dispatch('startExhibition', Math.max(0, currentIdx))}
                    >
                        <Presentation size={13} />
                        Exhibit
                    </button>
                {/if}

                <button
                    type="button"
                    class="press-tactile flex h-8 w-8 items-center justify-center rounded-full"
                    style="color: {currentPhoto.isFavorite ? '#E06459' : 'var(--text-secondary)'};"
                    aria-label="Favorite"
                    on:click={() => {
                        heartPopTick += 1;
                        toggleFavorite(currentPhoto.id);
                    }}
                >
                    {#key `${currentPhoto.id}-${currentPhoto.isFavorite}-${heartPopTick}`}
                        <span class={currentPhoto.isFavorite && heartPopTick > 0 ? 'heart-pop inline-flex' : 'inline-flex'}>
                            <Heart size={15} fill={currentPhoto.isFavorite ? 'currentColor' : 'none'} />
                        </span>
                    {/key}
                </button>

                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full"
                    style="color: {showInfo ? 'var(--accent)' : 'var(--text-secondary)'};"
                    aria-label="Toggle EXIF Inspector"
                    on:click={() => (showInfo = !showInfo)}
                >
                    <Info size={15} />
                </button>

                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full"
                    style="color: var(--text-tertiary);"
                    aria-label="Move to Trash"
                    on:click={handleDelete}
                >
                    <Trash2 size={15} />
                </button>
            </div>
        </header>

        <!-- Center Stage + Inspector -->
        <div class="relative flex min-h-0 flex-1 overflow-hidden">
            <div class="relative flex flex-1 items-center justify-center overflow-hidden p-3 sm:p-6">
                {#if currentIdx > 0}
                    <button
                        type="button"
                        class="press-tactile absolute left-2 z-10 flex h-9 w-9 items-center justify-center rounded-full border opacity-85 hover:opacity-100 sm:left-4 sm:h-10 sm:w-10"
                        style="background: var(--bg-glass-strong); border-color: var(--border-default); color: var(--text-primary);"
                        aria-label="Previous photograph"
                        on:click={prev}
                    >
                        <ChevronLeft size={18} />
                    </button>
                {/if}

                {#key currentPhoto.id}
                <div
                    class="relative flex max-h-full max-w-full items-center justify-center overflow-hidden rounded-xl {!heroAnimStyle && navDirection === 'next' ? 'photo-slide-next' : !heroAnimStyle && navDirection === 'prev' ? 'photo-slide-prev' : ''}"
                    style={heroAnimStyle}
                >
                    {#if isVideo}
                        <!-- svelte-ignore a11y-media-has-caption -->
                        <video
                            src={imgSrc}
                            controls
                            autoplay
                            playsinline
                            class="max-h-[calc(100vh-110px)] max-w-full rounded-xl bg-black shadow-2xl"
                        />
                    {:else if imgFailed}
                        <div
                            class="flex h-72 w-96 max-w-[80vw] flex-col items-center justify-center gap-2 rounded-2xl border p-6 text-center"
                            style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-tertiary);"
                        >
                            <ImageOff size={28} strokeWidth={1.6} />
                            <p class="max-w-full truncate text-sm font-medium" style="color: var(--text-primary);">
                                {currentPhoto.filename}
                            </p>
                            <p class="text-xs">Image file could not be loaded.</p>
                        </div>
                    {:else}
                        <!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
                        <div class="relative inline-flex items-center justify-center">
                            {#if thumbFallbackSrc && !fullImgLoaded}
                                <img
                                    src={thumbFallbackSrc}
                                    alt={rec?.title || currentPhoto.filename}
                                    draggable="false"
                                    class="max-h-[calc(100vh-110px)] max-w-full select-none rounded-xl object-contain shadow-2xl"
                                />
                            {/if}
                            <img
                                bind:this={heroImgEl}
                                src={imgSrc}
                                crossorigin={imgSrc.startsWith('blob:') || imgSrc.startsWith('data:') ? undefined : 'anonymous'}
                                alt={rec?.title || currentPhoto.filename}
                                draggable="false"
                                decoding="async"
                                on:error={() => (imgFailed = true)}
                                on:load={() => {
                                    imgFailed = false;
                                    fullImgLoaded = true;
                                    if (focusPeakingEnabled) void renderFocusPeakOverlay();
                                }}
                                on:dblclick={handleStageDblClick}
                                on:pointerdown={handleStagePointerDown}
                                on:wheel={handleStageWheel}
                                class="{thumbFallbackSrc && !fullImgLoaded ? 'absolute inset-0 h-full w-full opacity-0' : 'max-h-[calc(100vh-110px)] max-w-full opacity-100'} select-none rounded-xl object-contain shadow-2xl transition-[transform,opacity] duration-150 ease-out"
                                style="transform: scale({loupe.zoom}) translate({loupe.panX * 100}%, {loupe.panY * 100}%); cursor: {loupe.zoom > 1.01 ? (panning ? 'grabbing' : 'grab') : 'zoom-in'};"
                            />
                            {#if focusPeakingEnabled}
                                <canvas
                                    bind:this={focusCanvasEl}
                                    data-testid="focus-peak-canvas"
                                    class="pointer-events-none absolute inset-0 h-full w-full rounded-xl object-contain transition-transform duration-150 ease-out"
                                    style="transform: scale({loupe.zoom}) translate({loupe.panX * 100}%, {loupe.panY * 100}%);"
                                ></canvas>
                            {/if}
                        </div>
                    {/if}
                </div>
                {/key}

                {#if !isVideo && loupe.zoom > 1.01}
                    <div
                        class="absolute bottom-3 left-1/2 z-20 flex -translate-x-1/2 items-center gap-2 rounded-full bg-black/75 px-3 py-1 text-[11px] text-white/95 shadow-lg backdrop-blur-md"
                    >
                        <span>{Math.round(loupe.zoom * 100)}% Loupe · Drag to pan</span>
                        <button
                            type="button"
                            data-detail-reset-fit
                            class="rounded-full px-2 py-0.5 text-[10.5px] font-semibold transition-opacity hover:opacity-90"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={resetDetailLoupe}
                        >
                            Reset to Fit
                        </button>
                    </div>
                {/if}

                {#if currentIdx >= 0 && currentIdx < $filteredPhotos.length - 1}
                    <button
                        type="button"
                        class="press-tactile absolute right-2 z-10 flex h-9 w-9 items-center justify-center rounded-full border opacity-85 hover:opacity-100 sm:right-4 sm:h-10 sm:w-10"
                        style="background: var(--bg-glass-strong); border-color: var(--border-default); color: var(--text-primary);"
                        aria-label="Next photograph"
                        on:click={next}
                    >
                        <ChevronRight size={18} />
                    </button>
                {/if}
            </div>

            {#if showInfo}
                <aside
                    class="fixed inset-y-[52px] right-0 z-30 flex w-[min(20rem,88vw)] shrink-0 flex-col gap-5 overflow-y-auto border-l p-5 shadow-2xl md:static md:w-80 md:shadow-none"
                    style="border-color: var(--border-subtle); background: var(--bg-elevated);"
                >
                    <div>
                        <h3 class="font-display text-lg font-normal" style="color: var(--text-primary);">
                            {rec?.title || currentPhoto.filename}
                        </h3>
                        {#if rec?.artistNote}
                            <p class="mt-1.5 text-xs leading-relaxed" style="color: var(--text-secondary);">
                                {rec.artistNote}
                            </p>
                        {/if}
                    </div>

                    <!-- Culling Bar -->
                    <div class="flex items-center justify-between border-y py-3" style="border-color: var(--border-subtle);">
                        <div class="flex items-center gap-1">
                            {#each [1, 2, 3, 4, 5] as s}
                                <button
                                    type="button"
                                    class="press-tactile p-0.5"
                                    aria-label={`Rate ${s} stars`}
                                    on:click={() => rateWithHud(currentPhoto.id, rating === s ? 0 : s)}
                                >
                                    <span class={s === starPopIndex && s <= rating ? 'star-pop inline-flex' : 'inline-flex'}>
                                        <Star
                                            size={14}
                                            fill={s <= rating ? 'currentColor' : 'none'}
                                            style="color: {s <= rating ? 'var(--accent)' : 'var(--text-tertiary)'};"
                                        />
                                    </span>
                                </button>
                            {/each}
                        </div>
                        <div class="flex items-center gap-1.5">
                            <button
                                type="button"
                                class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium"
                                style="background: {flag === 'pick' ? 'var(--accent)' : 'var(--bg-surface)'}; color: {flag === 'pick' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                on:click={() => flagWithHud(currentPhoto.id, 'pick')}
                            >
                                <Flag size={11} /> Pick
                            </button>
                            <button
                                type="button"
                                class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium"
                                style="background: {flag === 'reject' ? 'var(--danger)' : 'var(--bg-surface)'}; color: {flag === 'reject' ? '#fff' : 'var(--text-secondary)'};"
                                on:click={() => flagWithHud(currentPhoto.id, 'reject')}
                            >
                                <Slash size={11} /> Reject
                            </button>
                        </div>
                    </div>

                    <!-- EXIF Telemetry -->
                    <div>
                        <p class="font-mono-tech text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                            Camera & Exposure
                        </p>
                        <dl class="mt-2.5 grid grid-cols-2 gap-y-2 text-xs">
                            <dt style="color: var(--text-tertiary);">Camera</dt>
                            <dd class="truncate text-right font-medium" style="color: var(--text-primary);">{exif?.camera || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Lens</dt>
                            <dd class="truncate text-right" style="color: var(--text-secondary);">{exif?.lens || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Exposure</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-primary);">
                                {exif?.exposure || '—'}
                            </dd>
                            <dt style="color: var(--text-tertiary);">ISO / Stock</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-secondary);">
                                {exif?.isoText || '—'}
                            </dd>
                            <dt style="color: var(--text-tertiary);">Source</dt>
                            <dd class="truncate text-right" style="color: var(--text-secondary);">{rec?.location || currentPhoto.source || currentPhoto.folderRel || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Dimensions</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-secondary);">
                                {exif?.dimensions || '—'}
                            </dd>
                        </dl>
                    </div>

                    <!-- Keywords / Tags -->
                    <div class="border-t pt-4" style="border-color: var(--border-subtle);">
                        <div class="flex items-center justify-between">
                            <p class="font-mono-tech text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                                Keywords
                            </p>
                            <button
                                type="button"
                                class="flex items-center gap-1 text-[11px] font-medium hover:underline"
                                style="color: var(--accent-text);"
                                on:click={handleAddTag}
                            >
                                <Plus size={12} /> Add
                            </button>
                        </div>
                        <div class="mt-2 flex flex-wrap gap-2 text-xs">
                            {#if photoTags.length === 0}
                                <span style="color: var(--text-tertiary);">No keywords assigned</span>
                            {:else}
                                {#each photoTags as tag (tag.id)}
                                    <span class="inline-flex items-center gap-1 font-mono-tech text-[11px]" style="color: var(--text-secondary);">
                                        #{tag.name}
                                        <button
                                            type="button"
                                            class="opacity-50 hover:opacity-100"
                                            aria-label={`Remove ${tag.name}`}
                                            on:click={() => handleRemoveTag(tag.id)}
                                        >
                                            ×
                                        </button>
                                    </span>
                                {/each}
                            {/if}
                        </div>
                    </div>

                    <!-- Album Assignment -->
                    <div class="border-t pt-4" style="border-color: var(--border-subtle);">
                        <label
                            for="detail-album-select"
                            class="font-mono-tech block text-[10px] uppercase tracking-[0.14em]"
                            style="color: var(--text-tertiary);"
                        >
                            Add to Album
                        </label>
                        <select
                            id="detail-album-select"
                            class="mt-2 w-full rounded-xl border px-2.5 py-1.5 text-xs outline-none"
                            style="background: var(--bg-surface); border-color: var(--border-default); color: var(--text-primary);"
                            on:change={handleAddToAlbum}
                        >
                            <option value="">Choose album…</option>
                            {#each $albums as alb (alb.id)}
                                <option value={alb.id}>{alb.name} ({alb.photoCount})</option>
                            {/each}
                        </select>
                    </div>
                </aside>
            {/if}
        </div>
    </div>
{/if}

