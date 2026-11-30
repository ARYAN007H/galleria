<script lang="ts">
    import { onMount } from 'svelte';
    import {
        invokeCommand,
        showCuratorDesk,
        deletePhotos,
        openConfirmDialog,
        pushToast,
        surveyPhotoIds,
        showSurveyCompare,
        convertFileSource,
        type Photo,
    } from '../lib/store';
    import { X, RefreshCw, Columns2, Trash2 } from 'lucide-svelte';

    interface DuplicateGroup {
        group_id: string;
        similarity: number;
        reason?: string;
        photos: Photo[];
    }

    let groups: DuplicateGroup[] = [];
    let isIndexing = false;

    async function loadGroups() {
        try {
            groups = (await invokeCommand<DuplicateGroup[]>('get_duplicate_groups')) ?? [];
        } catch (err) {
            console.error('Curator load failed:', err);
        }
    }

    async function runIndex() {
        isIndexing = true;
        try {
            await invokeCommand('run_phash_indexing');
            await loadGroups();
            pushToast('Perceptual similarity scan complete', 'success');
        } finally {
            isIndexing = false;
        }
    }

    function compareGroup(group: DuplicateGroup) {
        surveyPhotoIds.set(group.photos.slice(0, 4).map((p) => p.id));
        showCuratorDesk.set(false);
        showSurveyCompare.set(true);
    }

    async function keepFirstTrashRest(group: DuplicateGroup) {
        if (group.photos.length < 2) return;
        const rest = group.photos.slice(1);
        const confirmed = await openConfirmDialog({
            title: 'Trim Similar Frames',
            message: `Keep "${group.photos[0].filename}" and move ${rest.length} similar frame(s) to Trash?`,
            confirmLabel: 'Move Similar to Trash',
            danger: true,
        });
        if (!confirmed) return;
        await deletePhotos(rest.map((p) => p.id));
        pushToast(`Moved ${rest.length} frame(s) to Trash`, 'info');
        await loadGroups();
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === 'Escape') showCuratorDesk.set(false);
    }

    onMount(loadGroups);
</script>

<svelte:window on:keydown={handleKeydown} />

<div
    class="fixed inset-0 z-[960] flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Curator Desk"
>
    <div
        class="flex max-h-[85vh] w-full max-w-4xl flex-col overflow-hidden rounded-xl border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-default);"
    >
        <header
            class="flex items-center justify-between border-b px-6 py-4"
            style="border-color: var(--border-subtle);"
        >
            <div>
                <h2 class="font-display text-lg font-medium" style="color: var(--text-primary);">
                    Curator Desk
                </h2>
                <p class="font-mono-tech text-[11px]" style="color: var(--text-tertiary);">
                    Perceptual Similarity & Burst Culling · {groups.length} Visual Sets
                </p>
            </div>
            <div class="flex items-center gap-2">
                <button
                    type="button"
                    disabled={isIndexing}
                    class="flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-primary);"
                    on:click={runIndex}
                >
                    <RefreshCw size={12} class={isIndexing ? 'animate-spin' : ''} />
                    {isIndexing ? 'Scanning…' : 'Rescan Archive'}
                </button>
                <button
                    type="button"
                    class="rounded-md p-1.5 opacity-75 hover:opacity-100"
                    style="color: var(--text-secondary);"
                    aria-label="Close Curator Desk"
                    on:click={() => showCuratorDesk.set(false)}
                >
                    <X size={16} />
                </button>
            </div>
        </header>

        <div class="flex-1 space-y-5 overflow-y-auto p-6">
            {#if groups.length === 0}
                <p class="py-12 text-center text-sm" style="color: var(--text-tertiary);">
                    No visual bursts or near-duplicates detected in the archive.
                </p>
            {:else}
                {#each groups as group (group.group_id)}
                    <div
                        class="rounded-lg border p-4"
                        style="background: var(--bg-surface); border-color: var(--border-subtle);"
                    >
                        <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                            <div>
                                <p class="text-xs font-semibold" style="color: var(--text-primary);">
                                    {group.reason || 'Visual Burst Cluster'}
                                </p>
                                <p class="font-mono-tech text-[11px]" style="color: var(--text-tertiary);">
                                    {group.photos.length} frames · {group.similarity}% perceptual match
                                </p>
                            </div>
                            <div class="flex items-center gap-2">
                                <button
                                    type="button"
                                    class="flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium whitespace-nowrap"
                                    style="border-color: var(--border-default); color: var(--text-primary);"
                                    on:click={() => compareGroup(group)}
                                >
                                    <Columns2 size={12} />
                                    Survey Compare
                                </button>
                                <button
                                    type="button"
                                    class="flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium whitespace-nowrap"
                                    style="border-color: var(--border-default); color: var(--danger);"
                                    on:click={() => keepFirstTrashRest(group)}
                                >
                                    <Trash2 size={12} />
                                    Keep Lead
                                </button>
                            </div>
                        </div>

                        <div class="grid grid-cols-2 gap-3 sm:grid-cols-3">
                            {#each group.photos as p, idx (p.id)}
                                <div class="overflow-hidden rounded border" style="border-color: var(--border-subtle);">
                                    <img
                                        src={convertFileSource(p.path)}
                                        alt={p.filename}
                                        class="aspect-[4/3] w-full object-cover"
                                    />
                                    <div class="flex items-center justify-between px-2.5 py-1.5 text-[11px]">
                                        <span class="truncate" style="color: var(--text-secondary);">{p.filename}</span>
                                        {#if idx === 0}
                                            <span class="font-mono-tech text-[10px]" style="color: var(--accent-text);">LEAD</span>
                                        {/if}
                                    </div>
                                </div>
                            {/each}
                        </div>
                    </div>
                {/each}
            {/if}
        </div>
    </div>
</div>
