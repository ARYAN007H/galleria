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
        type Photo,
        type ExhibitionMood,
    } from '../lib/store';
    import { applyPhotoDynamicTint } from '../lib/ambientColor';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { getCenteredWindow, formatPhotoExif } from '../lib/virtualGrid';
    import { getCachedThumb } from '../lib/thumbLoader';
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
                const ctx = c.getContext('2d');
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

    onMount(() => {
        window.addEventListener('keydown', handleKeydown);
    });

    onDestroy(() => {
        window.removeEventListener('keydown', handleKeydown);
        if (timer) clearInterval(timer);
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
    <!-- Quiet Exhibition Lighting Controls -->
    <div class="z-10 flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 py-3 sm:px-6 sm:py-4">
        <div class="flex flex-wrap items-center gap-1.5">
            {#each MOODS as m (m.id)}
                <button
                    type="button"
                    data-exhibition-mood={m.id}
                    class="flex items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors sm:px-3.5 sm:text-xs"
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
                class="flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5"
                style="border-color: {controlBorder}; background: {controlBg}; color: inherit;"
                on:click={toggleWalk}
            >
                {#if autoWalk}<Pause size={13} /> Pause{:else}<Play size={13} /> Auto Walk{/if}
            </button>
            {#if currentPhoto}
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
            <div
                class="relative max-h-[48vh] max-w-[82vw] rounded-sm p-3.5 transition-shadow duration-500 sm:max-h-[60vh] sm:p-7 lg:max-h-[62vh] lg:max-w-[64vw] lg:p-8"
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
                                alt=""
                                aria-hidden="true"
                                class="pointer-events-none absolute inset-0 h-full w-full object-contain"
                            />
                        {/if}
                        <img
                            src={imgSrc}
                            alt={artworkTitle}
                            decoding="async"
                            class="block max-h-[38vh] max-w-full object-contain transition-opacity duration-150 sm:max-h-[48vh] lg:max-h-[52vh]"
                            style="opacity: {plateLoaded || !thumbSrc ? 1 : 0.01};"
                            on:load={() => (plateLoaded = true)}
                            on:error={() => (imgFailed = true)}
                        />
                    {/if}
                </div>
            </div>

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
