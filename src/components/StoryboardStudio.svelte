<script lang="ts">
    import { onMount, onDestroy } from 'svelte';
    import {
        photos,
        storyboardConfig,
        storyboardSlotIds,
        editedPreviewCache,
        convertFileSource,
        pushToast,
    } from '../lib/store';
    import {
        STORYBOARD_TEMPLATES,
        computeStoryboardSlots,
        renderStoryboardCanvas,
        sliceCarouselSlides,
        defaultSlotTransform,
        type SlotTransform,
        type StoryboardConfig,
        type StoryboardTemplateId,
    } from '../lib/storyboards/storyboardLayout';
    import { getCachedThumb } from '../lib/thumbLoader';
    import GridImage from './GridImage.svelte';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import { Download, Shuffle, Check, ArrowLeftRight, RotateCcw, Layers } from 'lucide-svelte';

    const IMAGE_CACHE_MAX = 16;

    let canvasEl: HTMLCanvasElement;
    let selectedSlot = 0;
    let imageCache = new Map<string, HTMLImageElement>();
    let renderNonce = 0;
    let renderRaf = 0;

    let slotTransforms: Record<number, SlotTransform> = {};
    let draggedPhotoId: number | null = null;
    let dragOverSlot: number | null = null;
    let panningSlot: number | null = null;
    let panStart = { x: 0, y: 0, panX: 0, panY: 0 };

    const PAPER_THEMES = [
        { name: 'Archival Cream', paper: '#F5F1E9', ink: '#18181B' },
        { name: 'Gallery White', paper: '#FFFFFF', ink: '#141416' },
        { name: 'Warm Stone', paper: '#E7E1D5', ink: '#1F1D1A' },
        { name: 'Obsidian Proof', paper: '#111215', ink: '#F3EFE6' },
    ];

    $: cfg = $storyboardConfig;
    $: slotIds = $storyboardSlotIds;
    $: layoutMeta = computeStoryboardSlots(cfg, 1600);
    $: activeTemplate = STORYBOARD_TEMPLATES.find((t) => t.id === cfg.template) ?? STORYBOARD_TEMPLATES[0];
    $: activeSlotTransform = slotTransforms[selectedSlot] ?? defaultSlotTransform;
    // Keep photo tray stable so clicking a slot never destroys & remounts all 60 tray thumbnails
    $: trayPhotos = $photos.slice(0, 80);

    // Ensure desktop libraries always initialize storyboard slots from actual photo IDs (never stale demo IDs)
    $: if ($photos.length > 0) {
        const photoIdSet = new Set($photos.map((p) => p.id));
        const hasAnyValid = slotIds.slice(0, activeTemplate.slotCount).some((id) => id !== null && photoIdSet.has(id));
        if (!hasAnyValid) {
            storyboardSlotIds.set($photos.slice(0, 12).map((p) => p.id));
        }
    }

    $: if (canvasEl && cfg && slotIds && $photos.length > 0 && $editedPreviewCache && slotTransforms) {
        scheduleRender();
    }

    function updateConfig(patch: Partial<StoryboardConfig>) {
        storyboardConfig.update((c) => ({ ...c, ...patch }));
    }

    function inputVal(e: Event): string {
        return (e.currentTarget as HTMLInputElement).value;
    }

    function inputNum(e: Event): number {
        return Number((e.currentTarget as HTMLInputElement).value);
    }

    function inputChecked(e: Event): boolean {
        return (e.currentTarget as HTMLInputElement).checked;
    }

    function selectTemplate(id: StoryboardTemplateId) {
        selectedSlot = 0;
        slotTransforms = {};
        updateConfig({ template: id });
    }

    function updateSlotTransform(slotIdx: number, patch: Partial<SlotTransform>) {
        const cur = slotTransforms[slotIdx] ?? { ...defaultSlotTransform };
        slotTransforms = {
            ...slotTransforms,
            [slotIdx]: {
                panX: Math.max(-1, Math.min(1, patch.panX ?? cur.panX)),
                panY: Math.max(-1, Math.min(1, patch.panY ?? cur.panY)),
                zoom: Math.max(1, Math.min(2.5, patch.zoom ?? cur.zoom)),
            },
        };
    }

    function resetSlotTransform(slotIdx: number) {
        slotTransforms = { ...slotTransforms, [slotIdx]: { ...defaultSlotTransform } };
    }

    function assignPhotoToSlot(photoId: number, targetSlot = selectedSlot, autoAdvance = true) {
        storyboardSlotIds.update((arr) => {
            const copy = [...arr];
            while (copy.length <= targetSlot) copy.push(null);
            copy[targetSlot] = photoId;
            return copy;
        });
        resetSlotTransform(targetSlot);
        if (autoAdvance && selectedSlot < activeTemplate.slotCount - 1) {
            selectedSlot += 1;
        }
    }

    function swapSlots(a: number, b: number) {
        if (a === b || a < 0 || b < 0 || a >= activeTemplate.slotCount || b >= activeTemplate.slotCount) return;
        storyboardSlotIds.update((arr) => {
            const copy = [...arr];
            while (copy.length < activeTemplate.slotCount) {
                copy.push($photos[copy.length % Math.max(1, $photos.length)]?.id ?? null);
            }
            const tmp = copy[a];
            copy[a] = copy[b];
            copy[b] = tmp;
            return copy;
        });
        const ta = slotTransforms[a] ?? { ...defaultSlotTransform };
        const tb = slotTransforms[b] ?? { ...defaultSlotTransform };
        slotTransforms = { ...slotTransforms, [a]: tb, [b]: ta };
        selectedSlot = b;
        pushToast(`Swapped Slot ${a + 1} ↔ Slot ${b + 1}`, 'info');
    }

    function autoFillSeries() {
        const ids = $photos.map((p) => p.id);
        const shuffled = [...ids].sort(() => Math.random() - 0.5);
        storyboardSlotIds.set(shuffled);
        slotTransforms = {};
        pushToast('Arranged fresh editorial sequence', 'info');
    }

    function cacheImageLru(src: string, img: HTMLImageElement) {
        if (imageCache.has(src)) imageCache.delete(src);
        imageCache.set(src, img);
        while (imageCache.size > IMAGE_CACHE_MAX) {
            const oldest = imageCache.keys().next().value;
            if (oldest) imageCache.delete(oldest);
            else break;
        }
    }

    function loadImg(src: string): Promise<HTMLImageElement | null> {
        if (!src) return Promise.resolve(null);
        const cached = imageCache.get(src);
        if (cached && cached.complete && cached.naturalWidth > 0) {
            cacheImageLru(src, cached);
            return Promise.resolve(cached);
        }
        return new Promise((resolve) => {
            const needsCors = !src.startsWith('blob:') && !src.startsWith('data:');
            const img = new Image();
            if (needsCors) img.crossOrigin = 'anonymous';
            img.onload = () => {
                cacheImageLru(src, img);
                resolve(img);
            };
            img.onerror = () => {
                if (needsCors) {
                    const retry = new Image();
                    retry.onload = () => {
                        cacheImageLru(src, retry);
                        resolve(retry);
                    };
                    retry.onerror = () => resolve(null);
                    retry.src = src;
                } else {
                    resolve(null);
                }
            };
            img.src = src;
        });
    }

    function resolveSlotPhotos() {
        const needed = activeTemplate.slotCount;
        return Array.from({ length: needed }, (_, idx) => {
            const pid = slotIds[idx];
            return $photos.find((x) => x.id === pid) ?? $photos[idx % Math.max(1, $photos.length)] ?? null;
        });
    }

    async function collectSlotImages(preferThumb = false) {
        const resolved = resolveSlotPhotos();
        return Promise.all(
            resolved.map((p) => {
                if (!p) return Promise.resolve(null);
                const fullSrc = $editedPreviewCache[p.id] || convertFileSource(p.path);
                // If full-res is already cached in memory, always use it immediately
                if (imageCache.has(fullSrc)) return loadImg(fullSrc);
                if (preferThumb) {
                    const thumb = getCachedThumb(p.path);
                    if (thumb) return loadImg(thumb);
                }
                return loadImg(fullSrc);
            }),
        );
    }

    function scheduleRender() {
        if (renderRaf) return;
        renderRaf = requestAnimationFrame(() => {
            renderRaf = 0;
            triggerRender();
        });
    }

    async function triggerRender() {
        const token = ++renderNonce;
        // Stage 1: instant render from cached thumbnails/memory so slots NEVER stay blank gray
        const fastImgs = await collectSlotImages(true);
        if (token !== renderNonce || !canvasEl) return;
        renderStoryboardCanvas(canvasEl, cfg, fastImgs, 1600, slotTransforms, true);

        // Stage 2: progressively upgrade any thumbnail slots to crisp full-res
        const resolved = resolveSlotPhotos();
        const needsUpgrade = resolved.some((p) => {
            if (!p) return false;
            const fullSrc = $editedPreviewCache[p.id] || convertFileSource(p.path);
            return !imageCache.has(fullSrc);
        });
        if (!needsUpgrade) return;

        const fullImgs = await collectSlotImages(false);
        if (token !== renderNonce || !canvasEl) return;
        renderStoryboardCanvas(canvasEl, cfg, fullImgs, 1600, slotTransforms, true);
    }

    function hitTestSlot(clientX: number, clientY: number): number | null {
        if (!canvasEl) return null;
        const rect = canvasEl.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) return null;
        const cx = ((clientX - rect.left) / rect.width) * layoutMeta.canvasW;
        const cy = ((clientY - rect.top) / rect.height) * layoutMeta.canvasH;
        const hit = layoutMeta.slots.find(
            (s) => cx >= s.x && cx <= s.x + s.width && cy >= s.y && cy <= s.y + s.height,
        );
        return hit ? hit.index : null;
    }

    function handleCanvasPointerDown(e: PointerEvent) {
        const idx = hitTestSlot(e.clientX, e.clientY);
        if (idx === null) return;
        selectedSlot = idx;
        panningSlot = idx;
        const cur = slotTransforms[idx] ?? defaultSlotTransform;
        panStart = { x: e.clientX, y: e.clientY, panX: cur.panX, panY: cur.panY };
    }

    function handleWindowPointerMove(e: PointerEvent) {
        if (panningSlot === null || !canvasEl) return;
        const rect = canvasEl.getBoundingClientRect();
        const dx = (e.clientX - panStart.x) / Math.max(120, rect.width * 0.28);
        const dy = (e.clientY - panStart.y) / Math.max(120, rect.height * 0.28);
        updateSlotTransform(panningSlot, {
            panX: panStart.panX + dx,
            panY: panStart.panY + dy,
        });
    }

    function handleWindowPointerUp() {
        panningSlot = null;
    }

    function handleCanvasDragOver(e: DragEvent) {
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
        dragOverSlot = hitTestSlot(e.clientX, e.clientY);
    }

    function handleCanvasDragLeave() {
        dragOverSlot = null;
    }

    function handleCanvasDrop(e: DragEvent) {
        e.preventDefault();
        const raw = e.dataTransfer?.getData('text/plain');
        const pid = draggedPhotoId ?? (raw ? Number(raw) : null);
        draggedPhotoId = null;
        dragOverSlot = null;
        if (!pid) return;
        const hitIdx = hitTestSlot(e.clientX, e.clientY);
        const target = hitIdx ?? selectedSlot;
        selectedSlot = target;
        assignPhotoToSlot(pid, target, false);
        pushToast(`Placed photograph in Slot ${target + 1}`, 'info');
    }

    async function exportStoryboard(format: 'png' | 'jpeg') {
        const imgs = await collectSlotImages();
        const outCanvas = document.createElement('canvas');
        renderStoryboardCanvas(outCanvas, cfg, imgs, 2800, slotTransforms, false);
        const mime = format === 'png' ? 'image/png' : 'image/jpeg';
        const url = outCanvas.toDataURL(mime, 0.95);
        const a = document.createElement('a');
        a.href = url;
        a.download = `galleria_${cfg.template}_${Date.now()}.${format === 'jpeg' ? 'jpg' : 'png'}`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        pushToast(`Exported HiDPI ${activeTemplate.name}`, 'success');
    }

    async function exportCarouselSlides() {
        const imgs = await collectSlotImages();
        const master = document.createElement('canvas');
        // Exact 3 × 1080×1350 (4:5 Instagram Carousel resolution)
        renderStoryboardCanvas(master, cfg, imgs, 3240, slotTransforms, false);
        const slides = sliceCarouselSlides(master, 3);
        for (let i = 0; i < slides.length; i++) {
            const a = document.createElement('a');
            a.href = slides[i].toDataURL('image/png');
            a.download = `galleria_carousel_4x5_slide_0${i + 1}.png`;
            document.body.appendChild(a);
            a.click();
            a.remove();
            await new Promise((r) => setTimeout(r, 180));
        }
        pushToast('Exported 3 seamless 4:5 Carousel slides (1080×1350)', 'success');
    }

    onMount(() => {
        window.addEventListener('pointermove', handleWindowPointerMove);
        window.addEventListener('pointerup', handleWindowPointerUp);
    });

    onDestroy(() => {
        window.removeEventListener('pointermove', handleWindowPointerMove);
        window.removeEventListener('pointerup', handleWindowPointerUp);
        if (renderRaf) cancelAnimationFrame(renderRaf);
        imageCache.clear();
        if (canvasEl) {
            canvasEl.width = 0;
            canvasEl.height = 0;
        }
    });
</script>

<div class="flex h-full flex-col overflow-hidden" style="background: var(--bg-base);">
    <FramelessDragBar paddingClass="px-3.5 sm:px-5" />
    <div class="flex min-h-0 flex-1 flex-col overflow-hidden lg:flex-row">
    <!-- Responsive Photo Tray (Horizontal strip on mobile/tablet, Vertical rail on desktop) -->
    <nav
        class="flex w-full shrink-0 flex-row items-center gap-2 overflow-x-auto px-3 py-2 lg:h-full lg:w-[92px] lg:flex-col lg:overflow-x-hidden lg:overflow-y-auto {$windowControlsVisible ? 'lg:pt-1.5 lg:pb-4' : 'lg:py-4'}"
        style="background: var(--bg-base);"
        aria-label="Assign photo to storyboard slot"
    >
        <span
            class="shrink-0 rounded-full px-2.5 py-1 text-[10px] font-semibold whitespace-nowrap lg:mb-1"
            style="background: var(--accent-subtle); color: var(--accent-text);"
        >
            Slot {selectedSlot + 1}
        </span>
        {#each trayPhotos as item (item.id)}
            {@const isPlaced = slotIds.slice(0, activeTemplate.slotCount).includes(item.id)}
            <button
                type="button"
                draggable="true"
                class="relative h-11 w-11 shrink-0 cursor-grab overflow-hidden rounded-xl border-2 transition-transform duration-150 hover:scale-[1.04] active:cursor-grabbing lg:h-14 lg:w-14 lg:rounded-2xl"
                style="border-color: {isPlaced ? 'var(--accent)' : 'transparent'};"
                title="Click or drag onto any slot"
                on:dragstart={(e) => {
                    draggedPhotoId = item.id;
                    if (e.dataTransfer) {
                        e.dataTransfer.effectAllowed = 'copy';
                        e.dataTransfer.setData('text/plain', String(item.id));
                    }
                }}
                on:dragend={() => {
                    draggedPhotoId = null;
                    dragOverSlot = null;
                }}
                on:click={() => assignPhotoToSlot(item.id)}
            >
                <GridImage
                    path={item.path}
                    overrideSrc={$editedPreviewCache[item.id] || null}
                    alt={item.filename}
                    imgClass="block h-full w-full object-cover pointer-events-none"
                />
                {#if isPlaced}
                    <span
                        class="absolute right-1 top-1 flex h-4 w-4 items-center justify-center rounded-full"
                        style="background: var(--accent); color: var(--accent-on);"
                    >
                        <Check size={10} strokeWidth={3} />
                    </span>
                {/if}
            </button>
        {/each}
    </nav>

    <!-- Center Storyboard Stage -->
    <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <!-- svelte-ignore a11y-no-static-element-interactions -->
        <div
            data-tauri-drag-region
            on:mousedown={startDragAppWindow}
            class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 sm:px-5 {$windowControlsVisible ? 'min-h-10 py-1 lg:h-11' : 'min-h-12 py-1.5 lg:h-14'}"
        >
            <div class="flex min-w-0 items-baseline gap-2">
                <h2 class="font-display text-base font-semibold tracking-tight sm:text-lg" style="color: var(--text-primary);">
                    Boards
                </h2>
                <span class="truncate text-xs font-medium" style="color: var(--text-tertiary);">
                    {activeTemplate.name} · Slot {selectedSlot + 1}/{activeTemplate.slotCount}
                </span>
            </div>

            <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5 sm:py-2"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    on:click={autoFillSeries}
                >
                    <Shuffle size={13} />
                    <span class="hidden sm:inline">Shuffle</span>
                </button>
                {#if cfg.template === 'carousel-4x5'}
                    <button
                        type="button"
                        data-export-carousel-slides
                        class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 sm:px-3.5 sm:py-2"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                        on:click={exportCarouselSlides}
                    >
                        <Layers size={13} />
                        3 Slides
                    </button>
                {/if}
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 sm:px-4 sm:py-2"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => exportStoryboard('png')}
                >
                    <Download size={13} />
                    PNG
                </button>
            </div>
        </div>

        <div class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden px-4 pb-2 pt-1 lg:px-8 lg:pb-24 lg:pt-2">
            <!-- svelte-ignore a11y-no-static-element-interactions -->
            <div
                class="relative inline-flex max-h-full max-w-full items-center justify-center"
                on:dragover={handleCanvasDragOver}
                on:dragleave={handleCanvasDragLeave}
                on:drop={handleCanvasDrop}
            >
                <canvas
                    bind:this={canvasEl}
                    on:pointerdown={handleCanvasPointerDown}
                    class="block max-h-[30vh] max-w-full rounded-md shadow-[0_24px_64px_rgba(15,23,42,0.22)] sm:max-h-[36vh] lg:max-h-[calc(100vh-190px)]"
                    style="cursor: {panningSlot !== null ? 'grabbing' : 'grab'};"
                />
                {#if dragOverSlot !== null && layoutMeta.slots[dragOverSlot]}
                    {@const s = layoutMeta.slots[dragOverSlot]}
                    <div
                        class="pointer-events-none absolute rounded border-2 border-dashed transition-all duration-75"
                        style="left: {(s.x / layoutMeta.canvasW) * 100}%; top: {(s.y / layoutMeta.canvasH) * 100}%; width: {(s.width / layoutMeta.canvasW) * 100}%; height: {(s.height / layoutMeta.canvasH) * 100}%; border-color: var(--accent); background: rgba(10, 102, 255, 0.14);"
                    />
                {/if}
            </div>

            <span
                class="pointer-events-none absolute bottom-[88px] left-1/2 hidden -translate-x-1/2 rounded-full px-3 py-1 text-[11px] font-medium lg:inline-block"
                style="background: var(--bg-surface); color: var(--text-secondary);"
            >
                Drag inside any slot to reframe · Drag photos from tray to drop
            </span>
        </div>
    </div>

    <!-- Floating M3 Expressive Inspector (Bottom sheet on mobile/tablet, Right panel on desktop) -->
    <aside
        class="mx-3 mb-20 flex h-[38vh] shrink-0 flex-col gap-5 overflow-y-auto rounded-3xl border p-4 shadow-sm lg:m-3 lg:ml-0 lg:h-auto lg:w-[332px]"
        style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
        <!-- Template Picker -->
        <div>
            <span class="mb-2.5 block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                Layout Templates
            </span>
            <div class="grid grid-cols-1 gap-2">
                {#each STORYBOARD_TEMPLATES as tmpl (tmpl.id)}
                    {@const active = cfg.template === tmpl.id}
                    <button
                        type="button"
                        data-storyboard-template={tmpl.id}
                        class="flex items-center justify-between rounded-2xl border px-3.5 py-2.5 text-left transition-all"
                        style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {active ? 'var(--accent)' : 'transparent'};"
                        on:click={() => selectTemplate(tmpl.id)}
                    >
                        <div class="min-w-0 pr-2">
                            <div class="text-xs font-semibold" style="color: var(--text-primary);">{tmpl.name}</div>
                            <div class="truncate text-[11px]" style="color: var(--text-tertiary);">{tmpl.description}</div>
                        </div>
                        <span class="font-mono-tech shrink-0 text-[11px] font-semibold" style="color: var(--accent-text);">
                            {tmpl.slotCount}F
                        </span>
                    </button>
                {/each}
            </div>
        </div>

        <!-- Direct Manipulation Controls for Selected Slot -->
        <div class="space-y-3 rounded-2xl p-3.5" style="background: var(--bg-surface);">
            <div class="flex items-center justify-between">
                <span class="text-xs font-semibold" style="color: var(--text-primary);">
                    Slot {selectedSlot + 1} Framing
                </span>
                <div class="flex items-center gap-1">
                    <button
                        type="button"
                        data-slot-swap
                        class="flex items-center gap-1 rounded-full px-2 py-1 text-[10.5px] font-medium"
                        style="background: var(--bg-elevated); color: var(--text-secondary);"
                        title="Swap with next slot"
                        on:click={() => swapSlots(selectedSlot, (selectedSlot + 1) % activeTemplate.slotCount)}
                    >
                        <ArrowLeftRight size={11} />
                        Swap
                    </button>
                    <button
                        type="button"
                        class="flex items-center justify-center rounded-full p-1"
                        style="background: var(--bg-elevated); color: var(--text-tertiary);"
                        title="Reset slot crop & zoom"
                        aria-label="Reset slot framing"
                        on:click={() => resetSlotTransform(selectedSlot)}
                    >
                        <RotateCcw size={11} />
                    </button>
                </div>
            </div>

            <div>
                <div class="mb-1 flex justify-between text-[11px]">
                    <span style="color: var(--text-secondary);">Crop Zoom</span>
                    <span class="font-mono-tech" style="color: var(--text-primary);">{activeSlotTransform.zoom.toFixed(2)}×</span>
                </div>
                <input
                    type="range"
                    data-slot-zoom
                    min="1"
                    max="2.5"
                    step="0.05"
                    value={activeSlotTransform.zoom}
                    class="studio-range"
                    on:input={(e) => updateSlotTransform(selectedSlot, { zoom: inputNum(e) })}
                />
            </div>
        </div>

        <!-- Editorial Typography -->
        <div class="space-y-2.5 border-t pt-4" style="border-color: var(--border-subtle);">
            <span class="font-mono-tech block text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                Editorial Colophon
            </span>
            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                Series Title
                <input
                    type="text"
                    value={cfg.title}
                    class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                    style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                    on:input={(e) => updateConfig({ title: inputVal(e) })}
                />
            </label>
            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                Subtitle / Edition
                <input
                    type="text"
                    value={cfg.subtitle}
                    class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                    style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                    on:input={(e) => updateConfig({ subtitle: inputVal(e) })}
                />
            </label>
            <div class="flex items-center justify-between pt-1 text-xs">
                <span style="color: var(--text-secondary);">Show Header</span>
                <input
                    type="checkbox"
                    checked={cfg.showHeader}
                    on:change={(e) => updateConfig({ showHeader: inputChecked(e) })}
                />
            </div>
            <div class="flex items-center justify-between text-xs">
                <span style="color: var(--text-secondary);">Plate Numbers</span>
                <input
                    type="checkbox"
                    checked={cfg.showFrameNumbers}
                    on:change={(e) => updateConfig({ showFrameNumbers: inputChecked(e) })}
                />
            </div>
        </div>

        <!-- Paper Theme & Proportions -->
        <div class="space-y-3 border-t pt-4" style="border-color: var(--border-subtle);">
            <span class="font-mono-tech block text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                Paper &amp; Rhythm
            </span>
            <div class="flex flex-wrap gap-1.5">
                {#each PAPER_THEMES as pt}
                    <button
                        type="button"
                        class="flex items-center gap-1.5 rounded border px-2 py-1 text-[11px]"
                        style="background: var(--bg-base); border-color: {cfg.paperColor === pt.paper ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-secondary);"
                        on:click={() => updateConfig({ paperColor: pt.paper, inkColor: pt.ink })}
                    >
                        <span class="h-2.5 w-2.5 rounded-full border border-white/25" style="background: {pt.paper};" />
                        {pt.name}
                    </button>
                {/each}
            </div>

            <div>
                <div class="mb-1 flex justify-between text-[11px]">
                    <span style="color: var(--text-secondary);">Outer Margin</span>
                    <span class="font-mono-tech" style="color: var(--text-primary);">{cfg.marginPct.toFixed(1)}%</span>
                </div>
                <input
                    type="range"
                    aria-label="Outer Margin"
                    min="2"
                    max="14"
                    step="0.5"
                    value={cfg.marginPct}
                    class="studio-range"
                    on:input={(e) => updateConfig({ marginPct: inputNum(e) })}
                />
            </div>

            <div>
                <div class="mb-1 flex justify-between text-[11px]">
                    <span style="color: var(--text-secondary);">Gutter Gap</span>
                    <span class="font-mono-tech" style="color: var(--text-primary);">{cfg.gapPct.toFixed(1)}%</span>
                </div>
                <input
                    type="range"
                    aria-label="Gutter Gap"
                    min="0"
                    max="6"
                    step="0.2"
                    value={cfg.gapPct}
                    class="studio-range"
                    on:input={(e) => updateConfig({ gapPct: inputNum(e) })}
                />
            </div>

            <div>
                <div class="mb-1 flex justify-between text-[11px]">
                    <span style="color: var(--text-secondary);">Photo Corners</span>
                    <span class="font-mono-tech" style="color: var(--text-primary);">{cfg.cornerRadius ?? 0}px</span>
                </div>
                <input
                    type="range"
                    aria-label="Photo Corners"
                    min="0"
                    max="32"
                    step="1"
                    value={cfg.cornerRadius ?? 0}
                    class="studio-range"
                    on:input={(e) => updateConfig({ cornerRadius: inputNum(e) })}
                />
            </div>
        </div>
    </aside>
    </div>
</div>

