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
    } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        openDarkroom: Photo;
        openAtelier: Photo;
    }>();

    let autoWalk = false;
    let timer: ReturnType<typeof setInterval> | null = null;
    let ambientRgb = '201, 162, 91';

    $: currentPhoto = $photos[$exhibitionIndex] ?? $photos[0] ?? null;
    $: rec = currentPhoto ? getCuratedRecord(currentPhoto.id) : undefined;
    $: imgSrc = currentPhoto ? ($editedPreviewCache[currentPhoto.id] || convertFileSource(currentPhoto.path)) : '';

    $: if (imgSrc) {
        sampleAmbientColor(imgSrc);
        if ($appSettings.dynamicPhotoTint) {
            applyPhotoDynamicTint(imgSrc, $exhibitionMood === 'daylight' ? 'light' : 'dark').then((tokens) => {
                if (tokens && $appSettings.dynamicPhotoTint) {
                    applyDynamicAccentOverride(tokens);
                }
            });
        } else {
            applyDynamicAccentOverride(null);
        }
    }

    function sampleAmbientColor(src: string) {
        if (typeof document === 'undefined') return;
        const img = new Image();
        img.crossOrigin = 'anonymous';
        img.onload = () => {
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

<div class="relative flex h-full flex-col overflow-hidden transition-colors duration-700" style={roomStyle}>
    <!-- Quiet Exhibition Lighting Controls -->
    <div class="z-10 flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 py-3 sm:px-6 sm:py-4">
        <div class="flex flex-wrap items-center gap-1.5">
            {#each MOODS as m (m.id)}
                <button
                    type="button"
                    data-exhibition-mood={m.id}
                    class="flex items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap backdrop-blur-md transition-all sm:px-3.5 sm:text-xs"
                    style="border-color: {$exhibitionMood === m.id ? 'var(--accent)' : 'rgba(128,128,128,0.22)'}; background: {$exhibitionMood === m.id ? 'var(--accent-subtle)' : 'rgba(128,128,128,0.08)'}; color: inherit;"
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
                class="flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium whitespace-nowrap backdrop-blur-md transition-opacity hover:opacity-85 sm:px-3.5"
                style="border-color: rgba(128,128,128,0.24); background: rgba(128,128,128,0.08); color: inherit;"
                on:click={toggleWalk}
            >
                {#if autoWalk}<Pause size={13} /> Pause{:else}<Play size={13} /> Auto Walk{/if}
            </button>
            {#if currentPhoto}
                <button
                    type="button"
                    class="hidden items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-medium whitespace-nowrap backdrop-blur-md transition-opacity hover:opacity-85 sm:flex"
                    style="border-color: rgba(128,128,128,0.24); background: rgba(128,128,128,0.08); color: inherit;"
                    on:click={() => dispatch('openDarkroom', currentPhoto)}
                >
                    <SlidersHorizontal size={13} />
                    Edit
                </button>
                <button
                    type="button"
                    class="hidden items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-medium whitespace-nowrap backdrop-blur-md transition-opacity hover:opacity-85 sm:flex"
                    style="border-color: rgba(128,128,128,0.24); background: rgba(128,128,128,0.08); color: inherit;"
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
                class="absolute left-2 top-1/2 flex h-9 w-9 -translate-y-1/2 items-center justify-center rounded-full border opacity-75 backdrop-blur-md transition-opacity hover:opacity-100 sm:left-5 sm:h-11 sm:w-11"
                style="border-color: rgba(128,128,128,0.3); background: rgba(128,128,128,0.08);"
                aria-label="Previous exhibition piece"
                on:click={prev}
            >
                <ChevronLeft size={18} />
            </button>

            <!-- Archival Matted Frame Hanging on the Wall -->
            <div
                class="relative max-h-[48vh] max-w-[82vw] rounded-sm p-3.5 transition-all duration-500 sm:max-h-[60vh] sm:p-7 lg:max-h-[62vh] lg:max-w-[64vw] lg:p-8"
                style="background: #F6F3EC; box-shadow: 0 32px 84px rgba(0,0,0,0.42), 0 4px 12px rgba(0,0,0,0.18);"
            >
                <div class="overflow-hidden border border-black/10">
                    <img
                        src={imgSrc}
                        alt={rec?.title || currentPhoto.filename}
                        class="block max-h-[38vh] max-w-full object-contain sm:max-h-[48vh] lg:max-h-[52vh]"
                    />
                </div>
            </div>

            <!-- Museum Wall Placard -->
            <aside class="w-full max-w-xs space-y-2 text-left sm:space-y-3">
                <div class="font-mono-tech text-[10.5px] uppercase tracking-[0.16em] opacity-55 sm:text-[11px]">
                    Plate {String($exhibitionIndex + 1).padStart(2, '0')} / {String($photos.length).padStart(2, '0')}
                </div>
                <h1 class="font-display text-xl font-medium leading-tight tracking-tight sm:text-2xl">
                    {rec?.title || currentPhoto.filename}
                </h1>
                {#if rec?.artistNote}
                    <p class="line-clamp-2 text-xs leading-relaxed opacity-75 sm:line-clamp-none">
                        {rec.artistNote}
                    </p>
                {/if}
                <div class="space-y-1 border-t pt-2.5 font-mono-tech text-[10.5px] opacity-70 sm:pt-3 sm:text-[11px]" style="border-color: rgba(128,128,128,0.28);">
                    <div>{rec?.location || currentPhoto.folderRel} · {(currentPhoto.takenAt || '').slice(0, 10)}</div>
                    <div>{rec ? `${rec.camera} · ${rec.lens}` : currentPhoto.filename}</div>
                    <div>{rec ? `${rec.focalLength} · ${rec.aperture} · ${rec.shutterSpeed} · ISO ${rec.iso}` : ''}</div>
                    {#if rec?.filmStock}
                        <div style="color: {$exhibitionMood === 'daylight' ? 'var(--accent)' : '#93C5FD'};">Stock Profile: {rec.filmStock}</div>
                    {/if}
                </div>
            </aside>

            <button
                type="button"
                class="absolute right-2 top-1/2 flex h-9 w-9 -translate-y-1/2 items-center justify-center rounded-full border opacity-75 backdrop-blur-md transition-opacity hover:opacity-100 sm:right-5 sm:h-11 sm:w-11"
                style="border-color: rgba(128,128,128,0.3); background: rgba(128,128,128,0.08);"
                aria-label="Next exhibition piece"
                on:click={next}
            >
                <ChevronRight size={18} />
            </button>
        </div>

        <!-- Subtle Plate Sequence Dots (Positioned cleanly above the floating Bottom Pill) -->
        <div class="flex shrink-0 items-center justify-center gap-1.5 pb-24 pt-2">
            {#each $photos as p, idx (p.id)}
                <button
                    type="button"
                    class="h-1.5 rounded-full transition-all"
                    style="width: {idx === $exhibitionIndex ? '26px' : '8px'}; background: {idx === $exhibitionIndex ? 'var(--accent)' : 'rgba(128,128,128,0.35)'};"
                    aria-label={`Jump to plate ${idx + 1}`}
                    on:click={() => exhibitionIndex.set(idx)}
                />
            {/each}
        </div>
    {/if}
</div>
