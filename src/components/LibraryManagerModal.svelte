<script lang="ts">
    import {
        showLibraryManager,
        sourceDirectories,
        albums,
        photos,
        filters,
        selectedPhotoIds,
        isIndexing,
        isTauri,
        selectLibrary,
        importLocalFiles,
        removeLocalSourceFolder,
        createAlbum,
        deleteAlbum,
        addToAlbum,
        activeWorkspace,
        pushToast,
    } from '../lib/store';
    import { validateAlbumName } from '../lib/stores/libraryImport';
    import {
        X,
        FolderPlus,
        ImagePlus,
        FolderOpen,
        FolderHeart,
        Plus,
        Trash2,
        Check,
        Sparkles,
    } from 'lucide-svelte';

    let folderInputEl: HTMLInputElement;
    let filesInputEl: HTMLInputElement;
    let newAlbumName = '';
    let albumError = '';
    let creatingAlbum = false;
    let addSelectedToNewAlbum = true;

    function directoryPicker(node: HTMLInputElement) {
        node.setAttribute('webkitdirectory', '');
        node.setAttribute('directory', '');
    }

    async function handleImportFolderClick() {
        if (isTauri) {
            showLibraryManager.set(false);
            await selectLibrary();
            return;
        }
        folderInputEl?.click();
    }

    function handleImportPhotosClick() {
        filesInputEl?.click();
    }

    async function handleFolderFilesSelected(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        const files = input.files;
        if (!files || files.length === 0) return;

        const { importedCount, folderName } = await importLocalFiles(files);
        input.value = '';
        if (importedCount > 0) {
            filters.update((f) => ({ ...f, selectedFolder: null }));
            activeWorkspace.set('gallery');
            pushToast(`Imported ${importedCount} item${importedCount === 1 ? '' : 's'} from “${folderName}”`, 'success');
            showLibraryManager.set(false);
        } else {
            pushToast('No supported image or video files were found in that folder.', 'warning');
        }
    }

    async function handleIndividualFilesSelected(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        const files = input.files;
        if (!files || files.length === 0) return;

        const { importedCount, folderName } = await importLocalFiles(files, 'Local Imports');
        input.value = '';
        if (importedCount > 0) {
            filters.update((f) => ({ ...f, selectedFolder: null }));
            activeWorkspace.set('gallery');
            pushToast(`Added ${importedCount} local file${importedCount === 1 ? '' : 's'} to ${folderName}`, 'success');
            showLibraryManager.set(false);
        } else {
            pushToast('Select JPEG, PNG, WebP, AVIF, HEIC, or MP4/MOV files.', 'warning');
        }
    }

    async function handleCreateAlbum() {
        const check = validateAlbumName(
            newAlbumName,
            $albums.map((a) => a.name),
        );
        if (!check.valid) {
            albumError = check.error;
            return;
        }
        albumError = '';
        creatingAlbum = true;
        try {
            const created = await createAlbum(check.name);
            if (created) {
                const selectedIds = Array.from($selectedPhotoIds);
                if (addSelectedToNewAlbum && selectedIds.length > 0) {
                    await addToAlbum(created.id, selectedIds);
                    pushToast(
                        `Created “${created.name}” with ${selectedIds.length} selected photo${selectedIds.length === 1 ? '' : 's'}`,
                        'success',
                    );
                } else {
                    pushToast(`Created collection “${created.name}”`, 'success');
                }
                newAlbumName = '';
            } else {
                albumError = 'Could not create collection. Please try again.';
            }
        } finally {
            creatingAlbum = false;
        }
    }

    function filterByFolder(folderName: string | null) {
        filters.update((f) => ({
            ...f,
            selectedFolder: f.selectedFolder === folderName ? null : folderName,
        }));
        activeWorkspace.set('gallery');
        showLibraryManager.set(false);
    }

    function handleKeydown(e: KeyboardEvent) {
        if ($showLibraryManager && e.key === 'Escape') {
            showLibraryManager.set(false);
        }
    }

    $: folderGroups = Array.from(
        $photos.reduce((map, p) => {
            if (!p.isDeleted) {
                const key = p.folderRel || 'Archive';
                map.set(key, (map.get(key) ?? 0) + 1);
            }
            return map;
        }, new Map<string, number>()),
    );
</script>

<svelte:window on:keydown={handleKeydown} />

<!-- Hidden real browser pickers (folder webkitdirectory + multi-file) -->
<input
    bind:this={folderInputEl}
    use:directoryPicker
    type="file"
    multiple
    accept="image/*,video/*"
    class="hidden"
    aria-hidden="true"
    on:change={handleFolderFilesSelected}
/>
<input
    bind:this={filesInputEl}
    type="file"
    multiple
    accept="image/*,video/*"
    class="hidden"
    aria-hidden="true"
    on:change={handleIndividualFilesSelected}
/>

{#if $showLibraryManager}
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
    <div
        class="fixed inset-0 z-[1050] flex items-center justify-center bg-black/45 p-3 backdrop-blur-md sm:p-5"
        role="dialog"
        aria-modal="true"
        aria-label="Library & Collections"
        on:click|self={() => showLibraryManager.set(false)}
    >
        <div
            class="flex max-h-[88vh] w-full max-w-lg flex-col overflow-hidden rounded-[28px] border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
        >
            <!-- Header -->
            <header class="flex items-center justify-between gap-3 px-5 pb-3 pt-5 sm:px-6">
                <div>
                    <h2 class="font-display text-lg font-semibold tracking-tight sm:text-xl" style="color: var(--text-primary);">
                        Library &amp; Folders
                    </h2>
                    <p class="mt-0.5 text-xs" style="color: var(--text-tertiary);">
                        Import local folders, add photos, or organize collections
                    </p>
                </div>
                <button
                    type="button"
                    class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Close Library Manager"
                    on:click={() => showLibraryManager.set(false)}
                >
                    <X size={16} />
                </button>
            </header>

            <div class="flex-1 space-y-5 overflow-y-auto px-5 pb-6 pt-1 sm:px-6">
                <!-- Primary Import Actions -->
                <section>
                    <h3 class="mb-2.5 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Add Local Media
                    </h3>
                    <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                        <button
                            type="button"
                            data-library-import-folder
                            disabled={$isIndexing}
                            class="flex items-start gap-3 rounded-2xl border p-3.5 text-left transition-all hover:opacity-95 disabled:opacity-50"
                            style="background: var(--accent-subtle); border-color: var(--accent);"
                            on:click={handleImportFolderClick}
                        >
                            <span
                                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
                                style="background: var(--accent); color: var(--accent-on);"
                            >
                                <FolderPlus size={17} />
                            </span>
                            <div class="min-w-0">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">
                                    {$isIndexing ? 'Scanning Folder…' : 'Import Local Folder'}
                                </div>
                                <div class="mt-0.5 text-[11px] leading-snug" style="color: var(--text-secondary);">
                                    Scan an entire directory of photos &amp; videos
                                </div>
                            </div>
                        </button>

                        <button
                            type="button"
                            data-library-add-photos
                            disabled={$isIndexing}
                            class="flex items-start gap-3 rounded-2xl border p-3.5 text-left transition-all hover:opacity-95 disabled:opacity-50"
                            style="background: var(--bg-surface); border-color: var(--border-subtle);"
                            on:click={handleImportPhotosClick}
                        >
                            <span
                                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
                                style="background: var(--bg-elevated); color: var(--accent-text);"
                            >
                                <ImagePlus size={17} />
                            </span>
                            <div class="min-w-0">
                                <div class="text-xs font-semibold" style="color: var(--text-primary);">
                                    Add Photos / Videos
                                </div>
                                <div class="mt-0.5 text-[11px] leading-snug" style="color: var(--text-tertiary);">
                                    Pick individual files from your device
                                </div>
                            </div>
                        </button>
                    </div>
                </section>

                <!-- Create New Album / Collection -->
                <section class="rounded-2xl p-4" style="background: var(--bg-surface);">
                    <h3 class="mb-2.5 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Create Collection / Album
                    </h3>
                    <form class="flex flex-col gap-2 sm:flex-row" on:submit|preventDefault={handleCreateAlbum}>
                        <input
                            type="text"
                            bind:value={newAlbumName}
                            placeholder="e.g. Kyoto Autumn, Print Proofs…"
                            aria-label="New collection name"
                            data-new-album-input
                            class="h-10 min-w-0 flex-1 rounded-full border px-4 text-xs outline-none transition-colors"
                            style="background: var(--bg-elevated); border-color: {albumError ? 'var(--danger)' : 'var(--border-default)'}; color: var(--text-primary);"
                            on:input={() => {
                                if (albumError) albumError = '';
                            }}
                        />
                        <button
                            type="submit"
                            data-create-album-btn
                            disabled={creatingAlbum}
                            class="flex h-10 shrink-0 items-center justify-center gap-1.5 rounded-full px-4 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 disabled:opacity-50"
                            style="background: var(--accent); color: var(--accent-on);"
                        >
                            <Plus size={14} />
                            Create Album
                        </button>
                    </form>
                    {#if albumError}
                        <p class="mt-1.5 text-[11px] font-medium" style="color: var(--danger);" role="alert">
                            {albumError}
                        </p>
                    {/if}
                    {#if $selectedPhotoIds.size > 0}
                        <label class="mt-2.5 flex items-center gap-2 text-[11px]" style="color: var(--text-secondary);">
                            <input type="checkbox" bind:checked={addSelectedToNewAlbum} />
                            Include {$selectedPhotoIds.size} currently selected photo{$selectedPhotoIds.size === 1 ? '' : 's'}
                        </label>
                    {/if}
                </section>

                <!-- Indexed / Active Folders -->
                <section>
                    <div class="mb-2 flex items-center justify-between">
                        <h3 class="text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                            Folders in Library ({folderGroups.length})
                        </h3>
                        {#if $filters.selectedFolder}
                            <button
                                type="button"
                                class="text-[11px] font-medium hover:underline"
                                style="color: var(--accent-text);"
                                on:click={() => filterByFolder(null)}
                            >
                                Show All
                            </button>
                        {/if}
                    </div>
                    <div class="space-y-1.5">
                        {#each folderGroups as [folderName, count] (folderName)}
                            {@const active = $filters.selectedFolder === folderName}
                            {@const isLocal = $sourceDirectories.some((d) => d.name === folderName && d.rootPath.startsWith('local://'))}
                            <div
                                class="flex items-center justify-between gap-2 rounded-2xl border px-3.5 py-2.5 transition-colors"
                                style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {active ? 'var(--accent)' : 'transparent'};"
                            >
                                <button
                                    type="button"
                                    class="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                                    on:click={() => filterByFolder(folderName)}
                                >
                                    <FolderOpen size={15} style="color: var(--accent-text);" />
                                    <div class="min-w-0">
                                        <div class="truncate text-xs font-semibold" style="color: var(--text-primary);">
                                            {folderName}
                                        </div>
                                        <div class="text-[11px]" style="color: var(--text-tertiary);">
                                            {count} item{count === 1 ? '' : 's'}{isLocal ? ' · Imported from device' : ''}
                                        </div>
                                    </div>
                                </button>
                                <div class="flex shrink-0 items-center gap-1.5">
                                    {#if active}
                                        <span
                                            class="flex h-6 w-6 items-center justify-center rounded-full"
                                            style="background: var(--accent); color: var(--accent-on);"
                                        >
                                            <Check size={12} />
                                        </span>
                                    {/if}
                                    {#if isLocal}
                                        <button
                                            type="button"
                                            class="flex h-7 w-7 items-center justify-center rounded-full opacity-70 transition-opacity hover:opacity-100"
                                            style="color: var(--danger);"
                                            aria-label="Remove folder {folderName}"
                                            on:click={() => {
                                                removeLocalSourceFolder(folderName);
                                                pushToast(`Removed “${folderName}” from session`, 'info');
                                            }}
                                        >
                                            <Trash2 size={13} />
                                        </button>
                                    {/if}
                                </div>
                            </div>
                        {/each}
                    </div>
                </section>

                <!-- Collections / Albums -->
                <section>
                    <h3 class="mb-2 text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Albums ({$albums.length})
                    </h3>
                    {#if $albums.length === 0}
                        <div class="rounded-2xl p-4 text-center text-xs" style="background: var(--bg-surface); color: var(--text-tertiary);">
                            No albums yet — create one above to curate photo sets.
                        </div>
                    {:else}
                        <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                            {#each $albums as alb (alb.id)}
                                <div
                                    data-library-album={alb.name}
                                    class="flex items-center justify-between gap-2 rounded-2xl px-3.5 py-2.5"
                                    style="background: var(--bg-surface);"
                                >
                                    <div class="flex min-w-0 items-center gap-2.5">
                                        <FolderHeart size={14} style="color: var(--accent-text);" />
                                        <div class="min-w-0">
                                            <div class="truncate text-xs font-semibold" style="color: var(--text-primary);">
                                                {alb.name}
                                            </div>
                                            <div class="text-[10.5px]" style="color: var(--text-tertiary);">
                                                {alb.photoCount} photo{alb.photoCount === 1 ? '' : 's'}
                                            </div>
                                        </div>
                                    </div>
                                    <button
                                        type="button"
                                        class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full opacity-60 transition-opacity hover:opacity-100"
                                        style="color: var(--text-tertiary);"
                                        aria-label="Delete album {alb.name}"
                                        on:click={async () => {
                                            await deleteAlbum(alb.id);
                                            pushToast(`Deleted album “${alb.name}”`, 'info');
                                        }}
                                    >
                                        <Trash2 size={12} />
                                    </button>
                                </div>
                            {/each}
                        </div>
                    {/if}
                </section>

                <!-- Privacy note -->
                <div
                    class="flex items-start gap-2.5 rounded-2xl border px-3.5 py-3 text-[11px] leading-relaxed"
                    style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-secondary);"
                >
                    <Sparkles size={14} class="mt-0.5 shrink-0" style="color: var(--accent-text);" />
                    <span>
                        Local-first by design: imported folders and edits stay directly on your device—nothing is uploaded to external servers.
                    </span>
                </div>
            </div>
        </div>
    </div>
{/if}
