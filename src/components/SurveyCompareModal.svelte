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
    import { X, Star, Flag, Slash, SlidersHorizontal, Frame } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        develop: Photo;
        frame: Photo;
    }>();

    $: comparedPhotos = $surveyPhotoIds
        .map((id) => $photos.find((p) => p.id === id))
        .filter((p): p is Photo => Boolean(p))
        .slice(0, 4);

    function close() {
        showSurveyCompare.set(false);
    }

    function removeFromSurvey(id: number) {
        surveyPhotoIds.update((ids) => ids.filter((x) => x !== id));
    }

    function getSrc(p: Photo): string {
        return $editedPreviewCache[p.id] || convertFileSource(p.path);
    }
</script>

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
                    {comparedPhotos.length} frames · Side-by-Side Culling
                </span>
            </div>
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-colors hover:opacity-90"
                style="border-color: var(--border-default); color: var(--text-primary);"
                on:click={close}
            >
                <X size={14} />
                Done
            </button>
        </header>

        <div
            class="grid flex-1 gap-4 overflow-auto p-5"
            style="grid-template-columns: repeat({Math.max(1, Math.min(comparedPhotos.length, 2))}, minmax(0, 1fr));"
        >
            {#each comparedPhotos as photo (photo.id)}
                {@const rec = getCuratedRecord(photo.id)}
                {@const rating = $photoRatings[photo.id] ?? 0}
                {@const flag = $photoFlags[photo.id] ?? 'none'}
                <div
                    class="flex flex-col overflow-hidden rounded-xl border"
                    style="background: var(--bg-elevated); border-color: {flag === 'pick' ? 'var(--accent)' : 'var(--border-subtle)'};"
                >
                    <div class="relative flex flex-1 items-center justify-center overflow-hidden bg-black/40 p-3">
                        <img
                            src={getSrc(photo)}
                            alt={rec?.title || photo.filename}
                            class="max-h-[58vh] max-w-full rounded object-contain"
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
                                {rec ? `${rec.camera} · ${rec.focalLength} · ${rec.aperture} · ${rec.shutterSpeed} · ISO ${rec.iso}` : `${photo.width}×${photo.height}`}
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
