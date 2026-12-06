<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import {
        photos,
        surveyPhotoIds,
        showSurveyCompare,
        photoRatings,
        photoFlags,
        setPhotoRating,
        togglePhotoFlag,
        editedPreviewCache,
        convertFileSource,
        type Photo,
    } from '../lib/store';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { formatPhotoExif } from '../lib/virtualGrid';
    import { X, Star, Flag, Slash, SlidersHorizontal, Frame, ZoomIn, ZoomOut } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        develop: Photo;
        frame: Photo;
    }>();

    let syncedZoom = 1;
    let panX = 0;
    let panY = 0;
    let draggingPan = false;
    let panStart = { x: 0, y: 0, px: 0, py: 0 };

    $: comparedPhotos = $surveyPhotoIds
        .map((id) => $photos.find((p) => p.id === id))
        .filter((p): p is Photo => Boolean(p))
        .slice(0, 4);

    function toggleSyncedZoom() {
        if (syncedZoom > 1.05) {
            syncedZoom = 1;
            panX = 0;
            panY = 0;
        } else {
            syncedZoom = 2.2;
        }
    }

    function startSyncedPan(e: PointerEvent) {
        if (syncedZoom <= 1.05) return;
        draggingPan = true;
        panStart = { x: e.clientX, y: e.clientY, px: panX, py: panY };
    }

    function moveSyncedPan(e: PointerEvent) {
        if (!draggingPan) return;
        const limit = Math.max(0, ((syncedZoom - 1) / (2 * syncedZoom)) * 100);
        panX = Math.max(-limit, Math.min(limit, panStart.px + (e.clientX - panStart.x) * 0.14));
        panY = Math.max(-limit, Math.min(limit, panStart.py + (e.clientY - panStart.y) * 0.14));
    }

    function endSyncedPan() {
        draggingPan = false;
    }

    function close() {
        syncedZoom = 1;
        panX = 0;
        panY = 0;
        showSurveyCompare.set(false);
    }

    function handleKeydown(e: KeyboardEvent) {
        if ($showSurveyCompare && e.key === 'Escape') {
            e.preventDefault();
            close();
        }
    }

    function removeFromSurvey(id: number) {
        surveyPhotoIds.update((ids) => ids.filter((x) => x !== id));
    }

    function getSrc(p: Photo): string {
        return $editedPreviewCache[p.id] || convertFileSource(p.path);
    }
</script>

<svelte:window on:pointermove={moveSyncedPan} on:pointerup={endSyncedPan} on:keydown={handleKeydown} />

{#if $showSurveyCompare}
    <div
        class="fixed inset-0 z-[1050] flex flex-col"
        style="background: var(--bg-base);"
        role="dialog"
        aria-modal="true"
        aria-label="Survey Compare"
    >
        <header
            class="flex h-13 shrink-0 items-center justify-between border-b px-5"
            style="border-color: var(--border-subtle); background: var(--bg-elevated);"
        >
            <div class="flex items-center gap-3">
                <h2 class="font-display text-base font-medium" style="color: var(--text-primary);">
                    Survey Compare
                </h2>
                <span class="font-mono-tech text-xs" style="color: var(--text-tertiary);">
                    {comparedPhotos.length} frames · Synced Culling Loupe
                </span>
            </div>
            <div class="flex items-center gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 font-mono-tech text-xs font-medium whitespace-nowrap transition-colors"
                    style="background: {syncedZoom > 1.05 ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {syncedZoom > 1.05 ? 'var(--accent)' : 'var(--border-default)'}; color: var(--text-primary);"
                    on:click={toggleSyncedZoom}
                >
                    {#if syncedZoom > 1.05}
                        <ZoomOut size={13} /> Synced 220%
                    {:else}
                        <ZoomIn size={13} /> Synced 1:1 Loupe
                    {/if}
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-colors hover:opacity-90"
                    style="border-color: var(--border-default); color: var(--text-primary);"
                    on:click={close}
                >
                    <X size={14} />
                    Done
                </button>
            </div>
        </header>

        <div
            class="grid flex-1 gap-4 overflow-auto p-5"
            style="grid-template-columns: repeat({Math.max(1, Math.min(comparedPhotos.length, 2))}, minmax(0, 1fr));"
        >
            {#each comparedPhotos as photo (photo.id)}
                {@const rec = getCuratedRecord(photo.id)}
                {@const exif = formatPhotoExif(photo, rec)}
                {@const rating = $photoRatings[photo.id] ?? 0}
                {@const flag = $photoFlags[photo.id] ?? 'none'}
                <div
                    class="flex flex-col overflow-hidden rounded-xl border"
                    style="background: var(--bg-elevated); border-color: {flag === 'pick' ? 'var(--accent)' : 'var(--border-subtle)'};"
                >
                    <!-- svelte-ignore a11y-no-static-element-interactions -->
                    <div
                        class="relative flex flex-1 items-center justify-center overflow-hidden bg-black/40 p-3"
                        style="cursor: {syncedZoom > 1.05 ? (draggingPan ? 'grabbing' : 'grab') : 'zoom-in'};"
                        on:pointerdown={startSyncedPan}
                        on:dblclick={toggleSyncedZoom}
                    >
                        <img
                            src={getSrc(photo)}
                            alt={rec?.title || photo.filename}
                            draggable="false"
                            class="max-h-[58vh] max-w-full rounded object-contain transition-transform duration-150 ease-out"
                            style="transform: scale({syncedZoom}) translate({panX}%, {panY}%);"
                        />
                        {#if comparedPhotos.length > 2}
                            <button
                                type="button"
                                class="absolute right-2.5 top-2.5 rounded-md bg-black/65 p-1.5 text-white/80 hover:text-white"
                                aria-label="Remove from survey"
                                on:click={() => removeFromSurvey(photo.id)}
                            >
                                <X size={13} />
                            </button>
                        {/if}
                    </div>

                    <div
                        class="flex flex-wrap items-center justify-between gap-3 border-t px-4 py-3"
                        style="border-color: var(--border-subtle);"
                    >
                        <div class="min-w-0">
                            <p class="truncate text-sm font-medium" style="color: var(--text-primary);">
                                {rec?.title || photo.filename}
                            </p>
                            <p class="font-mono-tech mt-0.5 truncate text-[11px]" style="color: var(--text-secondary);">
                                {exif.subtitle || (photo.width && photo.height ? `${photo.width}×${photo.height}` : photo.filename)}
                            </p>
                        </div>

                        <div class="flex items-center gap-3">
                            <!-- Star Rating -->
                            <div class="flex items-center gap-0.5">
                                {#each [1, 2, 3, 4, 5] as s}
                                    <button
                                        type="button"
                                        class="p-0.5 transition-transform hover:scale-110"
                                        aria-label={`Rate ${s} stars`}
                                        on:click={() => setPhotoRating(photo.id, rating === s ? 0 : s)}
                                    >
                                        <Star
                                            size={13}
                                            fill={s <= rating ? 'currentColor' : 'none'}
                                            style="color: {s <= rating ? 'var(--accent)' : 'var(--text-tertiary)'};"
                                        />
                                    </button>
                                {/each}
                            </div>

                            <!-- Pick / Reject -->
                            <div class="flex items-center gap-1">
                                <button
                                    type="button"
                                    class="rounded-full px-2.5 py-1 text-[11px] font-medium whitespace-nowrap transition-colors"
                                    style="background: {flag === 'pick' ? 'var(--accent)' : 'var(--bg-surface)'}; color: {flag === 'pick' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                    on:click={() => togglePhotoFlag(photo.id, 'pick')}
                                >
                                    <span class="inline-flex items-center gap-1"><Flag size={11} /> Pick</span>
                                </button>
                                <button
                                    type="button"
                                    class="rounded px-2 py-1 text-[11px] font-medium whitespace-nowrap transition-colors"
                                    style="background: {flag === 'reject' ? 'var(--danger)' : 'var(--bg-surface)'}; color: {flag === 'reject' ? '#fff' : 'var(--text-secondary)'};"
                                    on:click={() => togglePhotoFlag(photo.id, 'reject')}
                                >
                                    <span class="inline-flex items-center gap-1"><Slash size={11} /> Reject</span>
                                </button>
                            </div>

                            <button
                                type="button"
                                class="rounded p-1.5 transition-colors hover:opacity-80"
                                style="background: var(--bg-surface); color: var(--text-primary);"
                                title="Develop in Darkroom"
                                on:click={() => {
                                    close();
                                    dispatch('develop', photo);
                                }}
                            >
                                <SlidersHorizontal size={13} />
                            </button>
                            <button
                                type="button"
                                class="rounded p-1.5 transition-colors hover:opacity-80"
                                style="background: var(--bg-surface); color: var(--text-primary);"
                                title="Open in Frame Atelier"
                                on:click={() => {
                                    close();
                                    dispatch('frame', photo);
                                }}
                            >
                                <Frame size={13} />
                            </button>
                        </div>
                    </div>
                </div>
            {/each}
        </div>
    </div>
{/if}
