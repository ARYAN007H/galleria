<script lang="ts">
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
        type StoryboardConfig,
        type StoryboardTemplateId,
    } from '../lib/storyboards/storyboardLayout';
    import { Download, Shuffle, Check } from 'lucide-svelte';

    let canvasEl: HTMLCanvasElement;
    let selectedSlot = 0;
    let imageCache = new Map<string, HTMLImageElement>();
    let renderNonce = 0;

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

    $: if (canvasEl && cfg && slotIds && $photos.length > 0 && $editedPreviewCache) {
        triggerRender();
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
        updateConfig({ template: id });
    }

    function assignPhotoToSlot(photoId: number) {
        storyboardSlotIds.update((arr) => {
            const copy = [...arr];
            while (copy.length <= selectedSlot) copy.push(null);
            copy[selectedSlot] = photoId;
            return copy;
        });
        // Advance to next slot smoothly for rapid storyboarding
        if (selectedSlot < activeTemplate.slotCount - 1) {
            selectedSlot += 1;
        }
    }

    function autoFillSeries() {
        const ids = $photos.map((p) => p.id);
        const shuffled = [...ids].sort(() => Math.random() - 0.5);
        storyboardSlotIds.set(shuffled);
        pushToast('Arranged fresh editorial sequence', 'info');
    }

    function loadImg(src: string): Promise<HTMLImageElement | null> {
        const cached = imageCache.get(src);
        if (cached && cached.complete && cached.naturalWidth > 0) return Promise.resolve(cached);
        return new Promise((resolve) => {
            const img = new Image();
            img.crossOrigin = 'anonymous';
            img.onload = () => {
                imageCache.set(src, img);
                resolve(img);
            };
            img.onerror = () => resolve(null);
            img.src = src;
        });
    }

    async function triggerRender() {
        const token = ++renderNonce;
        const needed = activeTemplate.slotCount;
        const imgs = await Promise.all(
            Array.from({ length: needed }, (_, idx) => {
                const pid = slotIds[idx];
                const p = $photos.find((x) => x.id === pid) ?? $photos[idx % Math.max(1, $photos.length)];
                if (!p) return Promise.resolve(null);
                const src = $editedPreviewCache[p.id] || convertFileSource(p.path);
                return loadImg(src);
            }),
        );
        if (token !== renderNonce || !canvasEl) return;
        renderStoryboardCanvas(canvasEl, cfg, imgs, 1600);
    }

    function handleCanvasClick(e: MouseEvent) {
        if (!canvasEl) return;
        const rect = canvasEl.getBoundingClientRect();
        const cx = ((e.clientX - rect.left) / rect.width) * layoutMeta.canvasW;
        const cy = ((e.clientY - rect.top) / rect.height) * layoutMeta.canvasH;
        const hit = layoutMeta.slots.find(
            (s) => cx >= s.x && cx <= s.x + s.width && cy >= s.y && cy <= s.y + s.height,
        );
        if (hit) selectedSlot = hit.index;
    }

    async function exportStoryboard(format: 'png' | 'jpeg') {
        const needed = activeTemplate.slotCount;
        const imgs = await Promise.all(
            Array.from({ length: needed }, (_, idx) => {
                const pid = slotIds[idx];
                const p = $photos.find((x) => x.id === pid) ?? $photos[idx % Math.max(1, $photos.length)];
                if (!p) return Promise.resolve(null);
                return loadImg($editedPreviewCache[p.id] || convertFileSource(p.path));
            }),
        );
        const outCanvas = document.createElement('canvas');
        renderStoryboardCanvas(outCanvas, cfg, imgs, 2800);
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
</script>

<div class="flex h-full overflow-hidden" style="background: var(--bg-base);">
    <!-- Left Vertical Photo Tray (Keeps bottom completely clear for floating Bottom Pill) -->
    <nav
        class="flex h-full w-[92px] shrink-0 flex-col items-center gap-2 overflow-y-auto px-3 py-4"
        style="background: var(--bg-base);"
        aria-label="Assign photo to storyboard slot"
    >
        <span
            class="mb-1 rounded-full px-2.5 py-1 text-[10px] font-semibold whitespace-nowrap"
            style="background: var(--accent-subtle); color: var(--accent-text);"
        >
            Slot {selectedSlot + 1}
        </span>
        {#each $photos as item (item.id)}
            {@const isPlaced = slotIds.slice(0, activeTemplate.slotCount).includes(item.id)}
            <button
                type="button"
                class="relative h-14 w-14 shrink-0 overflow-hidden rounded-2xl border-2 transition-all hover:scale-[1.04]"
                style="border-color: {isPlaced ? 'var(--accent)' : 'transparent'};"
                title="Click to place in Slot {selectedSlot + 1}"
                on:click={() => assignPhotoToSlot(item.id)}
            >
                <img
                    src={$editedPreviewCache[item.id] || convertFileSource(item.path)}
                    alt={item.filename}
                    class="h-full w-full object-cover"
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
    <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
        <div class="flex h-14 shrink-0 items-center justify-between gap-3 px-5">
            <div class="flex items-baseline gap-2.5">
                <h2 class="font-display text-lg font-semibold tracking-tight" style="color: var(--text-primary);">
                    Boards
                </h2>
                <span class="text-xs font-medium" style="color: var(--text-tertiary);">
                    {activeTemplate.name} · Slot {selectedSlot + 1} of {activeTemplate.slotCount}
                </span>
            </div>

            <div class="flex items-center gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    on:click={autoFillSeries}
                >
                    <Shuffle size={13} />
                    Shuffle
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => exportStoryboard('png')}
                >
                    <Download size={13} />
                    Export PNG
                </button>
            </div>
        </div>

        <div class="flex min-h-0 flex-1 items-center justify-center overflow-hidden px-8 pb-24 pt-2">
            <button
                type="button"
                class="relative inline-flex max-h-full max-w-full cursor-pointer items-center justify-center border-0 bg-transparent p-0"
                on:click={handleCanvasClick}
            >
                <canvas
                    bind:this={canvasEl}
                    class="block max-h-[calc(100vh-190px)] max-w-full rounded-md shadow-[0_24px_64px_rgba(15,23,42,0.22)]"
                />
            </button>
        </div>
    </div>

    <!-- Floating M3 Expressive Right Inspector -->
    <aside
        class="m-3 ml-0 flex w-[332px] shrink-0 flex-col gap-5 overflow-y-auto rounded-3xl border p-4 shadow-sm"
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
                    min="0"
                    max="6"
                    step="0.2"
                    value={cfg.gapPct}
                    class="studio-range"
                    on:input={(e) => updateConfig({ gapPct: inputNum(e) })}
                />
            </div>
        </div>
    </aside>
</div>
