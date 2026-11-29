<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import {
        selectedPhoto,
        filteredPhotos,
        editedPreviewCache,
        photoRatings,
        photoFlags,
        setPhotoRating,
        togglePhotoFlag,
        toggleFavorite,
        deletePhotos,
        convertFileSource,
        tags,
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
    } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        close: void;
        openDarkroom: Photo;
        openAtelier: Photo;
        startExhibition: number;
    }>();

    let showInfo = true;
    let photoTags: Tag[] = [];

    $: currentPhoto = $selectedPhoto;
    $: currentIdx = currentPhoto ? $filteredPhotos.findIndex((p) => p.id === currentPhoto.id) : -1;
    $: rec = currentPhoto ? getCuratedRecord(currentPhoto.id) : undefined;
    $: rating = currentPhoto ? ($photoRatings[currentPhoto.id] ?? 0) : 0;
    $: flag = currentPhoto ? ($photoFlags[currentPhoto.id] ?? 'none') : 'none';
    $: imgSrc = currentPhoto ? ($editedPreviewCache[currentPhoto.id] || convertFileSource(currentPhoto.path)) : '';

    $: if (currentPhoto) {
        loadTagsFor(currentPhoto.id);
    }

    async function loadTagsFor(photoId: number) {
        try {
            photoTags = (await invokeCommand<Tag[]>('get_photo_tags', { photoId })) ?? [];
        } catch {
            photoTags = [];
        }
    }

    function prev() {
        if (currentIdx > 0) selectedPhoto.set($filteredPhotos[currentIdx - 1]);
    }

    function next() {
        if (currentIdx >= 0 && currentIdx < $filteredPhotos.length - 1) {
            selectedPhoto.set($filteredPhotos[currentIdx + 1]);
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
        if (e.key === 'Escape') dispatch('close');
        else if (e.key === 'ArrowLeft') prev();
        else if (e.key === 'ArrowRight') next();
        else if (e.key === 'i' || e.key === 'I') showInfo = !showInfo;
        else if (e.key === 'p' || e.key === 'P') togglePhotoFlag(currentPhoto.id, 'pick');
        else if (e.key === 'x' || e.key === 'X') togglePhotoFlag(currentPhoto.id, 'reject');
        else if (e.key === 'd' || e.key === 'D') dispatch('openDarkroom', currentPhoto);
        else if (e.key >= '1' && e.key <= '5') setPhotoRating(currentPhoto.id, Number(e.key));
        else if (e.key === '0') setPhotoRating(currentPhoto.id, 0);
    }

    onMount(() => {
        window.addEventListener('keydown', handleKeydown);
        return () => window.removeEventListener('keydown', handleKeydown);
    });
</script>

{#if currentPhoto}
    <div
        class="fixed inset-0 z-[900] flex flex-col"
        style="background: var(--bg-base);"
        role="dialog"
        aria-modal="true"
        aria-label="Photograph Inspection"
    >
        <!-- Top Inspection Bar -->
        <header
            class="flex h-13 shrink-0 items-center justify-between gap-4 border-b px-5"
            style="border-color: var(--border-subtle); background: var(--bg-elevated);"
        >
            <div class="flex min-w-0 items-center gap-3">
                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-md transition-colors hover:opacity-80"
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
                    <p class="font-mono-tech truncate text-[10px]" style="color: var(--text-tertiary);">
                        {currentIdx + 1} / {$filteredPhotos.length} · {currentPhoto.filename}
                    </p>
                </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => dispatch('openDarkroom', currentPhoto)}
                >
                    <SlidersHorizontal size={13} />
                    Edit
                </button>

                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85"
                    style="color: var(--text-primary); background: var(--bg-surface);"
                    on:click={() => dispatch('openAtelier', currentPhoto)}
                >
                    <Frame size={13} />
                    Frame
                </button>

                <button
                    type="button"
                    class="hidden items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap sm:flex"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    on:click={() => dispatch('startExhibition', Math.max(0, currentIdx))}
                >
                    <Presentation size={13} />
                    Exhibit
                </button>

                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-md"
                    style="color: {currentPhoto.isFavorite ? '#E06459' : 'var(--text-secondary)'};"
                    aria-label="Favorite"
                    on:click={() => toggleFavorite(currentPhoto.id)}
                >
                    <Heart size={15} fill={currentPhoto.isFavorite ? 'currentColor' : 'none'} />
                </button>

                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-md"
                    style="color: {showInfo ? 'var(--accent)' : 'var(--text-secondary)'};"
                    aria-label="Toggle EXIF Inspector"
                    on:click={() => (showInfo = !showInfo)}
                >
                    <Info size={15} />
                </button>

                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-md"
                    style="color: var(--text-tertiary);"
                    aria-label="Move to Trash"
                    on:click={handleDelete}
                >
                    <Trash2 size={15} />
                </button>
            </div>
        </header>

        <!-- Center Stage + Inspector -->
        <div class="flex min-h-0 flex-1 overflow-hidden">
            <div class="relative flex flex-1 items-center justify-center overflow-hidden p-6">
                {#if currentIdx > 0}
                    <button
                        type="button"
                        class="absolute left-4 z-10 flex h-10 w-10 items-center justify-center rounded-full border backdrop-blur-md transition-opacity hover:opacity-100"
                        style="background: var(--bg-glass); border-color: var(--border-default); color: var(--text-primary);"
                        aria-label="Previous photograph"
                        on:click={prev}
                    >
                        <ChevronLeft size={18} />
                    </button>
                {/if}

                <img
                    src={imgSrc}
                    alt={rec?.title || currentPhoto.filename}
                    class="max-h-full max-w-full rounded object-contain shadow-2xl"
                />

                {#if currentIdx >= 0 && currentIdx < $filteredPhotos.length - 1}
                    <button
                        type="button"
                        class="absolute right-4 z-10 flex h-10 w-10 items-center justify-center rounded-full border backdrop-blur-md transition-opacity hover:opacity-100"
                        style="background: var(--bg-glass); border-color: var(--border-default); color: var(--text-primary);"
                        aria-label="Next photograph"
                        on:click={next}
                    >
                        <ChevronRight size={18} />
                    </button>
                {/if}
            </div>

            {#if showInfo}
                <aside
                    class="flex w-80 shrink-0 flex-col gap-5 overflow-y-auto border-l p-5"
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
                                    class="p-0.5"
                                    aria-label={`Rate ${s} stars`}
                                    on:click={() => setPhotoRating(currentPhoto.id, rating === s ? 0 : s)}
                                >
                                    <Star
                                        size={14}
                                        fill={s <= rating ? 'currentColor' : 'none'}
                                        style="color: {s <= rating ? 'var(--accent)' : 'var(--text-tertiary)'};"
                                    />
                                </button>
                            {/each}
                        </div>
                        <div class="flex items-center gap-1.5">
                            <button
                                type="button"
                                class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium"
                                style="background: {flag === 'pick' ? 'var(--accent)' : 'var(--bg-surface)'}; color: {flag === 'pick' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                                on:click={() => togglePhotoFlag(currentPhoto.id, 'pick')}
                            >
                                <Flag size={11} /> Pick
                            </button>
                            <button
                                type="button"
                                class="flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium"
                                style="background: {flag === 'reject' ? 'var(--danger)' : 'var(--bg-surface)'}; color: {flag === 'reject' ? '#fff' : 'var(--text-secondary)'};"
                                on:click={() => togglePhotoFlag(currentPhoto.id, 'reject')}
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
                            <dd class="text-right font-medium" style="color: var(--text-primary);">{rec?.camera || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Lens</dt>
                            <dd class="truncate text-right" style="color: var(--text-secondary);">{rec?.lens || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Exposure</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-primary);">
                                {rec ? `${rec.focalLength} · ${rec.aperture} · ${rec.shutterSpeed}` : '—'}
                            </dd>
                            <dt style="color: var(--text-tertiary);">ISO / Stock</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-secondary);">
                                {rec ? `ISO ${rec.iso} · ${rec.filmStock}` : '—'}
                            </dd>
                            <dt style="color: var(--text-tertiary);">Location</dt>
                            <dd class="text-right" style="color: var(--text-secondary);">{rec?.location || '—'}</dd>
                            <dt style="color: var(--text-tertiary);">Dimensions</dt>
                            <dd class="font-mono-tech text-right" style="color: var(--text-secondary);">
                                {currentPhoto.width} × {currentPhoto.height}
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
                            class="mt-2 w-full rounded-md border px-2.5 py-1.5 text-xs outline-none"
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
