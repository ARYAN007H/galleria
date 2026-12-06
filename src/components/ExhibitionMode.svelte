<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import {
        photos,
        exhibitionIndex,
        exhibitionMood,
        editedPreviewCache,
        convertFileSource,
        appSettings,
        applyDynamicAccentOverride,
        pushToast,
        type Photo,
        type ExhibitionMood,
    } from '../lib/store';
    import { applyPhotoDynamicTint } from '../lib/ambientColor';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { getCenteredWindow, formatPhotoExif } from '../lib/virtualGrid';
    import { getCachedThumb } from '../lib/thumbLoader';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import { generateStaticMonographHtml, type MonographPlate } from '../lib/exhibition/monographExporter';
    import {
        ChevronLeft,
        ChevronRight,
        Play,
        Pause,
        SlidersHorizontal,
        Frame,
        Sun,
        Lamp,
        Moon,
        ImageOff,
        Monitor,
        BookOpen,
    } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        openDarkroom: Photo;
        openAtelier: Photo;
    }>();

    let autoWalk = false;
    let timer: ReturnType<typeof setInterval> | null = null;
    let ambientRgb = '201, 162, 91';
    let imgFailed = false;
    let plateLoaded = false;

    // Dual-Display / TV Exhibition Sync over BroadcastChannel
    type ExhibitionSyncRole = 'standalone' | 'wall' | 'remote';
    let syncRole: ExhibitionSyncRole = 'standalone';
    let wallChannel: BroadcastChannel | null = null;
    let isExportingMonograph = false;

    function humanizeTitle(name: string): string {
        return name
            .replace(/\.[^/.]+$/, '')
            .replace(/[_-]+/g, ' ')
            .replace(/\s+/g, ' ')
            .trim();
    }

    $: currentPhoto = $photos[$exhibitionIndex] ?? $photos[0] ?? null;
    $: rec = currentPhoto ? getCuratedRecord(currentPhoto.id) : undefined;
    $: artworkTitle = rec?.title || (currentPhoto ? humanizeTitle(currentPhoto.filename) : '');
    $: exifInfo = currentPhoto ? formatPhotoExif(currentPhoto, rec) : null;
    $: imgSrc = currentPhoto ? ($editedPreviewCache[currentPhoto.id] || convertFileSource(currentPhoto.path)) : '';
    $: thumbSrc = currentPhoto && !$editedPreviewCache[currentPhoto.id] ? getCachedThumb(currentPhoto.path) : null;

    $: dotWindow = getCenteredWindow($photos.length, $exhibitionIndex, 15);
    $: visibleDotIndices = Array.from(
        { length: Math.max(0, dotWindow.end - dotWindow.start) },
        (_, i) => dotWindow.start + i,
    );

    $: if (imgSrc) {
        imgFailed = false;
        plateLoaded = false;
        const sampleSrc = thumbSrc || imgSrc;
        sampleAmbientColor(sampleSrc);
        if (typeof Image !== 'undefined' && $photos.length > 1) {
            const len = $photos.length;
            for (const offset of [-1, 1]) {
                const neighbor = $photos[($exhibitionIndex + offset + len) % len];
                if (neighbor) {
                    const pre = new Image();
                    pre.decoding = 'async';
                    pre.src = $editedPreviewCache[neighbor.id] || convertFileSource(neighbor.path);
                }
            }
        }
        if ($appSettings.dynamicPhotoTint) {
            applyPhotoDynamicTint(sampleSrc, $appSettings.theme).then((tokens) => {
                if (tokens && $appSettings.dynamicPhotoTint) {
                    applyDynamicAccentOverride(tokens);
                }
            });
        } else {
            applyDynamicAccentOverride(null);
        }
    }

    function sampleAmbientColor(src: string) {
        if (typeof document === 'undefined' || !src) return;
        const img = new Image();
        if (!src.startsWith('blob:') && !src.startsWith('data:')) {
            img.crossOrigin = 'anonymous';
        }
        img.onload = () => {
            try {
                const c = document.createElement('canvas');
                c.width = 16;
                c.height = 16;
                const ctx = c.getContext('2d', { willReadFrequently: true });
                if (!ctx) return;
                ctx.drawImage(img, 0, 0, 16, 16);
                const data = ctx.getImageData(0, 0, 16, 16).data;
                let r = 0, g = 0, b = 0, n = 0;
                for (let i = 0; i < data.length; i += 4) {
                    r += data[i];
                    g += data[i + 1];
                    b += data[i + 2];
                    n++;
                }
                if (n > 0) {
                    ambientRgb = `${Math.round(r / n)}, ${Math.round(g / n)}, ${Math.round(b / n)}`;
                }
            } catch {
                // Keep previous warm ambient color if canvas is tainted
            }
        };
        img.src = src;
    }

    function prev() {
        exhibitionIndex.update((i) => (i > 0 ? i - 1 : Math.max(0, $photos.length - 1)));
    }

    function next() {
        exhibitionIndex.update((i) => ($photos.length > 0 ? (i + 1) % $photos.length : 0));
    }

    function toggleWalk() {
        autoWalk = !autoWalk;
        if (timer) {
            clearInterval(timer);
            timer = null;
        }
        if (autoWalk) {
            timer = setInterval(next, 5500);
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === 'ArrowLeft') prev();
        else if (e.key === 'ArrowRight') next();
        else if (e.key === ' ') {
            e.preventDefault();
            toggleWalk();
        }
    }

    function broadcastWallState(idx: number, mood: ExhibitionMood) {
        if (syncRole === 'remote' && wallChannel) {
            wallChannel.postMessage({ type: 'galleria-wall-sync', index: idx, mood });
        }
    }

    function cycleSyncRole() {
        const order: ExhibitionSyncRole[] = ['standalone', 'remote', 'wall'];
        const nextRole = order[(order.indexOf(syncRole) + 1) % order.length];
        syncRole = nextRole;
        if (syncRole === 'remote') {
            broadcastWallState($exhibitionIndex, $exhibitionMood);
            pushToast('Curator Remote active — controlling synced Wall Display windows', 'info');
        } else if (syncRole === 'wall') {
            pushToast('Wall Display active — listening for Curator Remote cues', 'info');
        } else {
            pushToast('Standard Exhibition mode', 'info');
        }
    }

    $: if (syncRole === 'remote') {
        broadcastWallState($exhibitionIndex, $exhibitionMood);
    }

    async function blobToDataUrl(blob: Blob): Promise<string> {
        return new Promise((resolve, reject) => {
            const reader = new FileReader();
            reader.onload = () => resolve(typeof reader.result === 'string' ? reader.result : '');
            reader.onerror = () => reject(new Error('FileReader failed'));
            reader.readAsDataURL(blob);
        });
    }

    async function imageToEmbeddedDataUrl(src: string): Promise<string> {
        if (!src) return '';
        if (src.startsWith('data:image/')) return src;

        const canvasAttempt = await new Promise<string | null>((resolve) => {
            const img = new Image();
            if (!src.startsWith('blob:') && !src.startsWith('data:')) img.crossOrigin = 'anonymous';
            img.onload = () => {
                try {
                    const maxSide = 1200;
                    const scale = Math.min(1, maxSide / Math.max(img.naturalWidth || 1, img.naturalHeight || 1));
                    const w = Math.max(1, Math.round(img.naturalWidth * scale));
                    const h = Math.max(1, Math.round(img.naturalHeight * scale));
                    const c = document.createElement('canvas');
                    c.width = w;
                    c.height = h;
                    const ctx = c.getContext('2d');
                    if (!ctx) return resolve(null);
                    ctx.drawImage(img, 0, 0, w, h);
                    const dataUrl = c.toDataURL('image/jpeg', 0.85);
                    c.width = 0;
                    c.height = 0;
                    resolve(dataUrl);
                } catch {
                    resolve(null);
                }
            };
            img.onerror = () => resolve(null);
            img.src = src;
        });

        if (canvasAttempt) return canvasAttempt;

        // Fallback for Tauri asset:// or blob: URLs where crossOrigin canvas readback was blocked
        try {
            const resp = await fetch(src);
            if (resp.ok) {
                const blob = await resp.blob();
                const dataUrl = await blobToDataUrl(blob);
                if (dataUrl.startsWith('data:image/')) return dataUrl;
            }
        } catch {
            // Fall back to empty string rather than emitting a broken local asset:// URL
        }
        return src.startsWith('https://') || src.startsWith('http://') ? src : '';
    }

    async function exportStaticMonograph() {
        if (isExportingMonograph || $photos.length === 0) return;
        isExportingMonograph = true;
        try {
            const MAX_MONOGRAPH_PLATES = 64;
            const samplePhotos = $photos.slice(0, MAX_MONOGRAPH_PLATES);
            const plates: MonographPlate[] = [];
            for (const p of samplePhotos) {
                const r = getCuratedRecord(p.id);
                const info = formatPhotoExif(p, r);
                const src = $editedPreviewCache[p.id] || convertFileSource(p.path);
                const embedded = await imageToEmbeddedDataUrl(src);
                const exifParts = [
                    info.camera !== '—' ? info.camera : '',
                    info.lens !== '—' ? info.lens : '',
                    info.exposure !== '—' ? info.exposure : '',
                    (r?.iso ?? p.iso) ? `ISO ${r?.iso ?? p.iso}` : '',
                ].filter(Boolean);
                plates.push({
                    title: r?.title || humanizeTitle(p.filename),
                    caption: r?.artistNote || r?.location || '',
                    exifLine: exifParts.join(' · '),
                    imageDataUrl: embedded,
                });
            }

            const html = generateStaticMonographHtml({
                title: 'Galleria Monograph',
                subtitle: `${plates.length} Curated Plates · Offline Exhibition`,
                curatorNote: 'Exported from Galleria Expressive — navigate with arrow keys or spacebar.',
                mood: $exhibitionMood === 'warm-spot' ? 'warm' : $exhibitionMood,
                plates,
            });
            const blob = new Blob([html], { type: 'text/html;charset=utf-8' });
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = 'galleria-monograph.html';
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(url), 1000);
            const capNote =
                $photos.length > MAX_MONOGRAPH_PLATES
                    ? ` (capped at first ${MAX_MONOGRAPH_PLATES} of ${$photos.length} frames)`
                    : '';
            pushToast(`Exported offline Monograph (${plates.length} plates${capNote})`, 'success');
        } finally {
            isExportingMonograph = false;
        }
    }

    onMount(() => {
        window.addEventListener('keydown', handleKeydown);
        if (typeof BroadcastChannel !== 'undefined') {
            wallChannel = new BroadcastChannel('galleria-exhibition-wall');
            wallChannel.onmessage = (ev) => {
                if (syncRole !== 'wall') return;
                const data = ev.data as { type?: string; index?: number; mood?: ExhibitionMood } | null;
                if (data?.type !== 'galleria-wall-sync') return;
                if (typeof data.index === 'number' && data.index >= 0 && data.index < $photos.length) {
                    exhibitionIndex.set(data.index);
                }
                if (data.mood) {
                    exhibitionMood.set(data.mood);
                }
            };
        }
    });

    onDestroy(() => {
        window.removeEventListener('keydown', handleKeydown);
        if (timer) clearInterval(timer);
        wallChannel?.close();
        wallChannel = null;
        applyDynamicAccentOverride(null);
    });

    $: isDaylight = $exhibitionMood === 'daylight';
    $: controlBg = isDaylight ? 'rgba(255,255,255,0.82)' : 'rgba(255,255,255,0.10)';
    $: controlBorder = isDaylight ? 'rgba(23,22,20,0.16)' : 'rgba(243,240,234,0.22)';
    $: controlActiveBg = isDaylight ? 'rgba(10,102,255,0.14)' : 'rgba(96,165,250,0.22)';
    $: controlActiveBorder = isDaylight ? 'var(--accent)' : '#60A5FA';

    $: roomStyle =
        $exhibitionMood === 'daylight'
            ? `background: radial-gradient(circle at 50% 42%, rgba(${ambientRgb}, 0.14), rgba(242,238,230,0.98) 65%), #F2EEE6; color: #171614;`
            : $exhibitionMood === 'warm-spot'
              ? `background: radial-gradient(ellipse 68% 60% at 50% 34%, rgba(${ambientRgb}, 0.24), rgba(24,22,19,0.96) 72%), #141311; color: #F3F0EA;`
              : `background: radial-gradient(circle at 50% 44%, rgba(${ambientRgb}, 0.20), rgba(9,10,12,0.99) 68%), #090A0C; color: #F3F0EA;`;

    const MOODS: Array<{ id: ExhibitionMood; label: string; icon: typeof Sun }> = [
        { id: 'daylight', label: 'Museum Daylight', icon: Sun },
        { id: 'warm-spot', label: 'Warm Gallery Spot', icon: Lamp },
        { id: 'obsidian', label: 'Midnight Obsidian', icon: Moon },
    ];
</script>

<div class="relative flex h-full flex-col overflow-hidden transition-colors duration-500" style={roomStyle}>
    <FramelessDragBar tone={isDaylight ? 'auto' : 'dark'} paddingClass="px-3 sm:px-6" />
    <!-- Quiet Exhibition Lighting Controls -->
    <!-- svelte-ignore a11y-no-static-element-interactions -->
    <div
        data-tauri-drag-region
        on:mousedown={startDragAppWindow}
        class="z-10 flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 sm:px-6 {$windowControlsVisible ? 'pt-0.5 pb-2.5 sm:pb-3' : 'py-3 sm:py-4'}"
    >
        <div class="flex flex-wrap items-center gap-1.5">
                {#each MOODS as m (m.id)}
                    <button
                        type="button"
                        data-exhibition-mood={m.id}
                        class="press-tactile flex items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap sm:px-3.5 sm:text-xs"
                        style="border-color: {$exhibitionMood === m.id ? controlActiveBorder : controlBorder}; background: {$exhibitionMood === m.id ? controlActiveBg : controlBg}; color: inherit;"
                        on:click={() => exhibitionMood.set(m.id)}
                    >
                        <svelte:component this={m.icon} size={13} />
                        <span>{m.label.replace('Museum ', '').replace('Warm Gallery ', 'Warm ').replace('Midnight ', '')}</span>
                    </button>
                {/each}
        </div>

        <div class="flex items-center gap-1.5 sm:gap-2">
            <button
                type="button"
                data-exhibition-wall-sync
                class="flex items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors sm:px-3 sm:text-xs"
                style="border-color: {syncRole !== 'standalone' ? controlActiveBorder : controlBorder}; background: {syncRole !== 'standalone' ? controlActiveBg : controlBg}; color: inherit;"
                title="Cycle Dual-Display Wall Sync: Standard, Curator Remote, or Wall Display"
                on:click={cycleSyncRole}
            >
                <Monitor size={13} />
                <span>{syncRole === 'standalone' ? 'Wall Sync' : syncRole === 'remote' ? 'Remote' : 'Wall Display'}</span>
            </button>
            <button
                type="button"
                data-export-monograph
                disabled={isExportingMonograph}
                class="flex items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-opacity hover:opacity-85 disabled:opacity-50 sm:px-3 sm:text-xs"
                style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                title="Export self-contained offline HTML exhibition monograph"
                on:click={exportStaticMonograph}
            >
                <BookOpen size={13} />
                <span class="hidden sm:inline">{isExportingMonograph ? 'Building…' : 'Monograph'}</span>
            </button>
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5"
                style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                on:click={toggleWalk}
            >
                {#if autoWalk}<Pause size={13} /> Pause{:else}<Play size={13} /> Auto Walk{/if}
            </button>
            {#if currentPhoto && syncRole !== 'wall'}
                <button
                    type="button"
                    class="hidden items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:flex"
                    style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                    on:click={() => dispatch('openDarkroom', currentPhoto)}
                >
                    <SlidersHorizontal size={13} />
                    Edit
                </button>
                <button
                    type="button"
                    class="hidden items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:flex"
                    style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                    on:click={() => dispatch('openAtelier', currentPhoto)}
                >
                    <Frame size={13} />
                    Frame
                </button>
            {/if}
        </div>
    </div>

    <!-- Main Gallery Wall Stage -->
    {#if currentPhoto}
        <div class="relative flex min-h-0 flex-1 flex-col items-center justify-center gap-4 overflow-y-auto px-11 pb-2 sm:gap-6 sm:px-14 lg:flex-row lg:gap-12 lg:overflow-hidden">
            <button
                type="button"
                class="absolute left-2 top-1/2 flex h-9 w-9 -translate-y-1/2 items-center justify-center rounded-full border opacity-85 transition-opacity hover:opacity-100 sm:left-5 sm:h-11 sm:w-11"
                style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                aria-label="Previous exhibition piece"
                on:click={prev}
            >
                <ChevronLeft size={18} />
            </button>

            <!-- Archival Matted Frame Hanging on the Wall -->
            {#key currentPhoto.id}
                <div
                    class="plate-enter relative max-h-[48vh] max-w-[82vw] rounded-sm p-3.5 transition-shadow duration-500 sm:max-h-[60vh] sm:p-7 lg:max-h-[62vh] lg:max-w-[64vw] lg:p-8"
                    style="background: #F6F3EC; box-shadow: 0 32px 84px rgba(0,0,0,0.42), 0 4px 12px rgba(0,0,0,0.18);"
                >
                    <div class="relative overflow-hidden border border-black/10">
                        {#if imgFailed}
                            <div class="flex h-64 w-80 flex-col items-center justify-center gap-2 bg-neutral-200 px-6 text-center text-neutral-600">
                                <ImageOff size={24} />
                                <span class="text-xs font-medium">Unable to load {currentPhoto.filename}</span>
                            </div>
                        {:else}
                            {#if thumbSrc && !plateLoaded}
                                <img
                                    src={thumbSrc}
                                    alt={artworkTitle}
                                    class="block max-h-[38vh] max-w-full object-contain sm:max-h-[48vh] lg:max-h-[52vh]"
                                />
                            {/if}
                            <img
                                src={imgSrc}
                                alt={artworkTitle}
                                decoding="async"
                                class="{thumbSrc && !plateLoaded ? 'absolute inset-0 h-full w-full opacity-0' : 'block max-h-[38vh] max-w-full opacity-100 sm:max-h-[48vh] lg:max-h-[52vh]'} object-contain transition-opacity duration-150"
                                on:load={() => (plateLoaded = true)}
                                on:error={() => (imgFailed = true)}
                            />
                        {/if}
                    </div>
                </div>
            {/key}

            <!-- Museum Wall Placard -->
            <aside class="w-full max-w-xs space-y-2 text-left sm:space-y-3">
                <div class="font-mono-tech text-[10.5px] uppercase tracking-[0.16em] {isDaylight ? 'opacity-80' : 'opacity-65'} sm:text-[11px]">
                    Plate {String($exhibitionIndex + 1).padStart(2, '0')} / {String($photos.length).padStart(2, '0')}
                </div>
                <h1 class="font-display text-xl font-medium leading-tight tracking-tight sm:text-2xl">
                    {artworkTitle}
                </h1>
                {#if rec?.artistNote}
                    <p class="line-clamp-2 text-xs leading-relaxed {isDaylight ? 'opacity-90' : 'opacity-80'} sm:line-clamp-none">
                        {rec.artistNote}
                    </p>
                {/if}
                <div class="space-y-1 border-t pt-2.5 font-mono-tech text-[10.5px] {isDaylight ? 'opacity-85' : 'opacity-75'} sm:pt-3 sm:text-[11px]" style="border-color: {controlBorder};">
                    <div>{[rec?.location || currentPhoto.source || currentPhoto.folderRel || 'Archive', (currentPhoto.takenAt || '').slice(0, 10)].filter(Boolean).join(' · ')}</div>
                    {#if exifInfo && (exifInfo.camera !== '—' || exifInfo.lens !== '—')}
                        <div>{[exifInfo.camera, exifInfo.lens].filter((v) => v && v !== '—').join(' · ')}</div>
                    {/if}
                    {#if exifInfo && (exifInfo.exposure !== '—' || currentPhoto.iso || rec?.iso)}
                        {@const isoLabel = (rec?.iso ?? currentPhoto.iso) ? `ISO ${rec?.iso ?? currentPhoto.iso}` : ''}
                        <div>{[exifInfo.exposure !== '—' ? exifInfo.exposure : '', isoLabel].filter(Boolean).join(' · ')}</div>
                    {/if}
                    {#if rec?.filmStock}
                        <div style="color: {isDaylight ? 'var(--accent)' : '#93C5FD'};">Stock Profile: {rec.filmStock}</div>
                    {/if}
                </div>
            </aside>

            <button
                type="button"
                class="absolute right-2 top-1/2 flex h-9 w-9 -translate-y-1/2 items-center justify-center rounded-full border opacity-85 transition-opacity hover:opacity-100 sm:right-5 sm:h-11 sm:w-11"
                style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                aria-label="Next exhibition piece"
                on:click={next}
            >
                <ChevronRight size={18} />
            </button>
        </div>

        <!-- Windowed Plate Sequence Dots (Capped at 15 dots for 3,000+ photo libraries) -->
        <div class="flex shrink-0 items-center justify-center gap-1.5 pb-24 pt-2">
            {#if dotWindow.start > 0}
                <span class="font-mono-tech text-[10px] opacity-55">+{dotWindow.start}</span>
            {/if}
            {#each visibleDotIndices as idx (idx)}
                <button
                    type="button"
                    class="h-1.5 rounded-full transition-all"
                    style="width: {idx === $exhibitionIndex ? '26px' : '8px'}; background: {idx === $exhibitionIndex ? (isDaylight ? 'var(--accent)' : '#60A5FA') : (isDaylight ? 'rgba(23,22,20,0.28)' : 'rgba(243,240,234,0.34)')};"
                    aria-label={`Jump to plate ${idx + 1}`}
                    on:click={() => exhibitionIndex.set(idx)}
                />
            {/each}
            {#if dotWindow.end < $photos.length}
                <span class="font-mono-tech text-[10px] opacity-55">+{$photos.length - dotWindow.end}</span>
            {/if}
        </div>
    {/if}
</div>
