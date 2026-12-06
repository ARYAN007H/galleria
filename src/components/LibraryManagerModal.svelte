<script lang="ts">
    import { onMount } from 'svelte';
    import {
        showLibraryManager,
        sourceDirectories,
        photos,
        albums,
        activeAlbumId,
        albumPhotoMap,
        filters,
        selectedPhotoIds,
        isIndexing,
        selectLibrary,
        importNativePhotoFiles,
        importLocalFiles,
        importArchiveZip,
        removeLocalSourceFolder,
        removeDesktopSourceFolder,
        rescanDesktopSourceFolder,
        loadAlbums,
        createAlbum,
        renameAlbum,
        deleteAlbum,
        addToAlbum,
        removeFromAlbum,
        selectAlbum,
        clearActiveAlbum,
        activeClusterFilter,
        convertFileSource,
        searchPhotos,
        pushToast,
        type Album,
        type SourceDirectory,
    } from '../lib/store';
    import { buildTripClusters, buildSubjectClusters, type SmartCluster } from '../lib/albums/smartClusters';
    import GridImage from './GridImage.svelte';
    import { isTauri } from '../lib/tauriMock';
    import {
        initGoogleCloudAuth,
        signInWithGoogleCloud,
        signOutGoogleCloud,
        openGooglePhotoPicker,
        listGoogleCloudPhotos,
        downloadGoogleMediaToDevice,
        type CloudMediaItem,
    } from '../lib/cloud/googlePhotos';
    import {
        X,
        FolderPlus,
        ImagePlus,
        FolderOpen,
        Trash2,
        Plus,
        BookImage,
        Check,
        Sparkles,
        Upload,
        Cloud,
        Download,
        FileArchive,
        Pencil,
        LogOut,
        ShieldCheck,
        RefreshCw,
        Images,
        AlertTriangle,
        ArrowRight,
    } from 'lucide-svelte';

    type TabId = 'folders' | 'albums' | 'cloud';

    let activeTab: TabId = 'folders';
    let folderInputEl: HTMLInputElement;
    let fileInputEl: HTMLInputElement;
    let archiveInputEl: HTMLInputElement;
    let isDragOver = false;
    let isArchiveDragOver = false;
    let importingArchive = false;

    // Albums state
    let newAlbumName = '';
    let includeSelectedInNewAlbum = true;
    let creatingAlbum = false;
    let editingAlbumId: number | null = null;
    let editingAlbumName = '';
    let confirmDeleteAlbumId: number | null = null;
    let managingAlbumId: number | null = null;
    let albumSearch = '';
    let albumPickerLimit = 60;
    let confirmRemoveSourcePath: string | null = null;
    let busySourcePath: string | null = null;

    // Google Cloud & Picker state
    let googleUserEmail: string | null = null;
    let googleUserName: string | null = null;
    let googleUserPhoto: string | null = null;
    let googleConnected = false;
    let googleBusy = false;
    let googleError: string | null = null;
    let cloudItems: CloudMediaItem[] = [];
    let downloadingIds = new Set<string>();
    let downloadedIds = new Set<string>();
    let saveLocalCopyToDevice = true;
    let archiveSummary: {
        importedCount: number;
        skippedUnsafe: number;
        metadataMatched: number;
        folderName: string;
        warnings: string[];
    } | null = null;

    $: localPhotoCount = $photos.filter((p) => p.path.startsWith('blob:')).length;
    $: folderCounts = $photos.reduce<Record<string, number>>((acc, p) => {
        const key = p.source || p.folderRel || 'Archive';
        acc[key] = (acc[key] || 0) + 1;
        if (p.folderRel && p.folderRel !== key) {
            acc[p.folderRel] = (acc[p.folderRel] || 0) + 1;
        }
        return acc;
    }, {});
    $: managingAlbum = managingAlbumId !== null ? $albums.find((a) => a.id === managingAlbumId) ?? null : null;
    $: managingMemberIds = new Set(managingAlbumId !== null ? ($albumPhotoMap[managingAlbumId] ?? []) : []);
    $: filteredManagePhotos = albumSearch.trim()
        ? $photos.filter((p) => {
              const q = albumSearch.trim().toLowerCase();
              return (
                  p.filename.toLowerCase().includes(q) ||
                  (p.source || '').toLowerCase().includes(q) ||
                  (p.folderRel || '').toLowerCase().includes(q)
              );
          })
        : $photos;
    $: visibleManagePhotos = filteredManagePhotos.slice(0, albumPickerLimit);
    $: tripClusters = $showLibraryManager ? buildTripClusters($photos) : [];
    $: subjectClusters = $showLibraryManager ? buildSubjectClusters($photos) : [];

    function openSmartCluster(cluster: SmartCluster) {
        clearActiveAlbum();
        searchPhotos('');
        filters.update((f) => ({ ...f, selectedFolder: null, selectedYear: null, selectedMonth: null }));
        activeClusterFilter.set({ title: cluster.title, photoIds: cluster.photoIds });
        pushToast(`Opened "${cluster.title}" (${cluster.count} frames)`, 'info');
        close();
    }

    onMount(() => {
        loadAlbums();
        const unsubAuth = initGoogleCloudAuth(
            (user) => {
                googleConnected = true;
                googleUserEmail = user.email;
                googleUserName = user.displayName;
                googleUserPhoto = user.photoURL;
            },
            () => {
                googleConnected = false;
                googleUserEmail = null;
                googleUserName = null;
                googleUserPhoto = null;
            },
        );
        return () => unsubAuth();
    });

    function close() {
        showLibraryManager.set(false);
    }

    function handleKeydown(e: KeyboardEvent) {
        if ($showLibraryManager && e.key === 'Escape') close();
    }

    function triggerFolderPicker() {
        if (isTauri) {
            selectLibrary();
            return;
        }
        folderInputEl?.click();
    }

    async function triggerFilePicker() {
        if (isTauri) {
            const res = await importNativePhotoFiles();
            if (res.importedCount > 0) {
                pushToast(
                    `Indexed ${res.folderCount} folder${res.folderCount === 1 ? '' : 's'} containing your selected photos`,
                    'success',
                );
            }
            return;
        }
        fileInputEl?.click();
    }

    function triggerArchivePicker() {
        archiveInputEl?.click();
    }

    async function handleFilesChosen(files: FileList | File[] | null, fallbackName?: string) {
        if (!files || files.length === 0) return;
        const arr = Array.from(files);

        // Route .zip archives cleanly to the hardened Takeout / Apple Photos importer
        const zipFiles = arr.filter((f) => f.name.toLowerCase().endsWith('.zip'));
        const mediaFiles = arr.filter((f) => !f.name.toLowerCase().endsWith('.zip'));

        if (zipFiles.length > 0) {
            for (const z of zipFiles) {
                await handleArchiveFile(z);
            }
        }

        if (mediaFiles.length > 0) {
            const result = await importLocalFiles(mediaFiles, fallbackName);
            if (result.importedCount > 0) {
                const blockedNote =
                    result.skippedUnsafe > 0 ? ` (${result.skippedUnsafe} unsafe skipped)` : '';
                pushToast(
                    `Imported ${result.importedCount} item${result.importedCount === 1 ? '' : 's'} into "${result.folderName}"${blockedNote}`,
                    'success',
                );
            } else if (result.skippedUnsafe > 0) {
                pushToast(
                    `Blocked ${result.skippedUnsafe} unsupported or unsafe file${result.skippedUnsafe === 1 ? '' : 's'}`,
                    'error',
                );
            } else {
                pushToast('No supported image or video files were found', 'info');
            }
        }
    }

    async function handleFolderInputChange(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        await handleFilesChosen(input.files);
        input.value = '';
    }

    async function handleFileInputChange(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        await handleFilesChosen(input.files, 'Imported Photos');
        input.value = '';
    }

    async function handleArchiveFile(file: File) {
        importingArchive = true;
        archiveSummary = null;
        try {
            const res = await importArchiveZip(file);
            archiveSummary = res;
            if (res.importedCount > 0) {
                const metaNote = res.metadataMatched > 0 ? ` · ${res.metadataMatched} EXIF/JSON dates restored` : '';
                pushToast(`Imported ${res.importedCount} archive items${metaNote}`, 'success');
            } else if (res.skippedUnsafe > 0) {
                pushToast(`Blocked ${res.skippedUnsafe} unsafe archive entries — no valid media found`, 'error');
            } else {
                pushToast('Archive contained no supported image or video files', 'info');
            }
        } catch (err) {
            console.error(err);
            pushToast(err instanceof Error ? err.message : 'Failed to extract archive', 'error');
        } finally {
            importingArchive = false;
        }
    }

    async function handleArchiveInputChange(e: Event) {
        const input = e.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        if (file) await handleArchiveFile(file);
        input.value = '';
    }

    function handleDrop(e: DragEvent) {
        e.preventDefault();
        isDragOver = false;
        const files = e.dataTransfer?.files;
        if (files && files.length > 0) {
            handleFilesChosen(files, 'Dropped Imports');
        }
    }

    function handleArchiveDrop(e: DragEvent) {
        e.preventDefault();
        isArchiveDragOver = false;
        const files = e.dataTransfer?.files;
        if (!files || files.length === 0) return;
        const firstZip = Array.from(files).find((f) => f.name.toLowerCase().endsWith('.zip'));
        if (firstZip) {
            handleArchiveFile(firstZip);
        } else {
            handleFilesChosen(files, 'Cloud Imports');
        }
    }

    function filterByFolder(folderName: string) {
        clearActiveAlbum();
        filters.update((f) => ({
            ...f,
            selectedFolder: f.selectedFolder === folderName ? null : folderName,
        }));
        close();
    }

    async function handleRemoveSource(dir: SourceDirectory) {
        if (dir.rootPath.startsWith('local://')) {
            removeLocalSourceFolder(dir.name);
            pushToast(`Removed "${dir.name}" from this session`, 'info');
            confirmRemoveSourcePath = null;
            return;
        }
        busySourcePath = dir.rootPath;
        try {
            await removeDesktopSourceFolder(dir);
            pushToast(`Disconnected source "${dir.name}"`, 'info');
            confirmRemoveSourcePath = null;
        } catch {
            pushToast(`Failed to remove source "${dir.name}"`, 'error');
        } finally {
            busySourcePath = null;
        }
    }

    async function handleRescanSource(dir: SourceDirectory) {
        if (dir.rootPath.startsWith('local://')) return;
        busySourcePath = dir.rootPath;
        try {
            await rescanDesktopSourceFolder(dir.rootPath);
            pushToast(`Refreshed "${dir.name}"`, 'success');
        } catch {
            pushToast(`Could not rescan "${dir.name}"`, 'error');
        } finally {
            busySourcePath = null;
        }
    }

    // ── Albums CRUD ──

    async function handleCreateAlbum() {
        const trimmed = newAlbumName.trim();
        if (!trimmed) return;
        creatingAlbum = true;
        try {
            const initialIds =
                includeSelectedInNewAlbum && $selectedPhotoIds.size > 0
                    ? Array.from($selectedPhotoIds)
                    : [];
            const created = await createAlbum(trimmed, initialIds);
            if (created) {
                newAlbumName = '';
                pushToast(
                    initialIds.length > 0
                        ? `Created album "${created.name}" with ${initialIds.length} photos`
                        : `Created album "${created.name}"`,
                    'success',
                );
            }
        } finally {
            creatingAlbum = false;
        }
    }

    async function handleOpenAlbum(album: Album) {
        filters.update((f) => ({ ...f, selectedFolder: null }));
        await selectAlbum(album.id);
        pushToast(`Viewing album "${album.name}"`, 'info');
        close();
    }

    function startRenameAlbum(album: Album) {
        editingAlbumId = album.id;
        editingAlbumName = album.name;
    }

    async function saveRenameAlbum(albumId: number) {
        const trimmed = editingAlbumName.trim();
        if (!trimmed) {
            editingAlbumId = null;
            return;
        }
        await renameAlbum(albumId, trimmed);
        editingAlbumId = null;
        pushToast(`Renamed album to "${trimmed}"`, 'success');
    }

    async function confirmAndDeleteAlbum(album: Album) {
        await deleteAlbum(album.id);
        confirmDeleteAlbumId = null;
        if (managingAlbumId === album.id) managingAlbumId = null;
        pushToast(`Deleted album "${album.name}"`, 'info');
    }

    async function togglePhotoInManagingAlbum(photoId: number) {
        if (managingAlbumId === null) return;
        if (managingMemberIds.has(photoId)) {
            await removeFromAlbum(managingAlbumId, [photoId]);
        } else {
            await addToAlbum(managingAlbumId, [photoId]);
        }
    }

    function getAlbumCover(album: Album): string | null {
        const memberIds = $albumPhotoMap[album.id];
        if (memberIds && memberIds.length > 0) {
            const p = $photos.find((item) => item.id === memberIds[0]);
            if (p) return convertFileSource(p.path);
        }
        return album.coverPath ? convertFileSource(album.coverPath) : null;
    }

    // ── Google Drive & Picker Actions ──

    async function handleGoogleConnect() {
        googleError = null;
        googleBusy = true;
        try {
            const { user } = await signInWithGoogleCloud();
            googleConnected = true;
            googleUserEmail = user.email;
            googleUserName = user.displayName;
            googleUserPhoto = user.photoURL;
            pushToast(`Connected to Google as ${user.email || user.displayName || 'account'}`, 'success');
            await handleBrowseGoogleDrive();
        } catch (err) {
            googleError = err instanceof Error ? err.message : 'Google sign-in was cancelled or blocked.';
        } finally {
            googleBusy = false;
        }
    }

    async function handleGoogleSignOut() {
        await signOutGoogleCloud();
        googleConnected = false;
        googleUserEmail = null;
        googleUserName = null;
        googleUserPhoto = null;
        cloudItems = [];
        downloadedIds = new Set();
        pushToast('Disconnected Google account and cleared in-memory token', 'info');
    }

    async function handleOpenGooglePicker() {
        googleError = null;
        googleBusy = true;
        try {
            const picked = await openGooglePhotoPicker();
            if (picked.length > 0) {
                const byId = new Map(cloudItems.map((i) => [i.id, i]));
                for (const item of picked) byId.set(item.id, item);
                cloudItems = Array.from(byId.values());
                pushToast(`Selected ${picked.length} item${picked.length === 1 ? '' : 's'} from Google Picker`, 'success');
            }
        } catch (err) {
            googleError = err instanceof Error ? err.message : 'Could not open Google Picker.';
        } finally {
            googleBusy = false;
        }
    }

    async function handleBrowseGoogleDrive() {
        googleError = null;
        googleBusy = true;
        try {
            const items = await listGoogleCloudPhotos(24);
            cloudItems = items;
            if (items.length === 0) {
                pushToast('No image or video files found in Drive — try Google Picker to select specific photos', 'info');
            }
        } catch (err) {
            googleError = err instanceof Error ? err.message : 'Could not load Google Drive media.';
        } finally {
            googleBusy = false;
        }
    }

    async function handleOneClickCloudDownload(item: CloudMediaItem) {
        if (downloadingIds.has(item.id)) return;
        googleError = null;
        downloadingIds = new Set([...downloadingIds, item.id]);
        try {
            const file = await downloadGoogleMediaToDevice(item, saveLocalCopyToDevice);
            const res = await importLocalFiles([file], 'Google Cloud');
            if (res.importedCount > 0) {
                downloadedIds = new Set([...downloadedIds, item.id]);
                pushToast(
                    saveLocalCopyToDevice
                        ? `Saved "${item.name}" to your device and added to Library`
                        : `Added "${item.name}" to Library`,
                    'success',
                );
            } else {
                googleError = `Security check blocked "${item.name}".`;
            }
        } catch (err) {
            googleError = err instanceof Error ? err.message : `Failed to download "${item.name}".`;
        } finally {
            const next = new Set(downloadingIds);
            next.delete(item.id);
            downloadingIds = next;
        }
    }

    async function handleDownloadAllCloud() {
        const pending = cloudItems.filter((item) => !downloadedIds.has(item.id)).slice(0, 12);
        if (pending.length === 0) return;
        for (const item of pending) {
            await handleOneClickCloudDownload(item);
        }
    }

    function formatSize(bytes: number): string {
        if (!bytes) return '';
        if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
        return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }

    // Svelte 4 action: `webkitdirectory` is a non-standard attribute with no
    // typed DOM property, so set it imperatively instead of spreading props.
    function directoryPicker(node: HTMLInputElement) {
        node.setAttribute('webkitdirectory', '');
        node.setAttribute('directory', '');
    }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if $showLibraryManager}
<!-- Hidden real browser inputs -->
<input
    bind:this={folderInputEl}
    type="file"
    use:directoryPicker
    multiple
    class="hidden"
    data-folder-input
    on:change={handleFolderInputChange}
/>
<input
    bind:this={fileInputEl}
    type="file"
    accept="image/jpeg,image/png,image/webp,image/avif,image/gif,image/heic,image/heif,video/mp4,video/quicktime,video/webm"
    multiple
    class="hidden"
    data-file-input
    on:change={handleFileInputChange}
/>
<input
    bind:this={archiveInputEl}
    type="file"
    accept=".zip,application/zip"
    class="hidden"
    data-archive-input
    on:change={handleArchiveInputChange}
/>

<!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
<div
    class="fixed inset-0 z-[230] flex items-center justify-center bg-black/55 p-3 sm:p-5"
    on:click={close}
    role="dialog"
    aria-modal="true"
    aria-label="Library & Cloud Manager"
    data-library-modal
>
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-static-element-interactions -->
    <div
        class="flex max-h-[90vh] w-full max-w-[780px] flex-col overflow-hidden rounded-[28px] border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); box-shadow: var(--shadow-lg);"
        on:click|stopPropagation
    >
        <!-- Clean Apple Photos + M3 Header -->
        <header class="flex items-center justify-between gap-3 px-6 pb-4 pt-5">
            <div class="min-w-0">
                <h2 class="text-[20px] font-semibold tracking-[-0.025em]" style="color: var(--text-primary);">
                    Library
                </h2>
                <p class="mt-0.5 text-xs" style="color: var(--text-tertiary);">
                    {$photos.length} {$photos.length === 1 ? 'item' : 'items'} · {$sourceDirectories.length} {$sourceDirectories.length === 1 ? 'source' : 'sources'} · {$albums.length} {$albums.length === 1 ? 'album' : 'albums'}{localPhotoCount > 0 ? ` · ${localPhotoCount} imported` : ''}
                </p>
            </div>
            <button
                type="button"
                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full transition-colors hover:opacity-80"
                style="background: var(--bg-surface); color: var(--text-secondary);"
                aria-label="Close Library Manager"
                on:click={close}
            >
                <X size={16} />
            </button>
        </header>

        <!-- Segmented M3 Expressive Navigation Pill -->
        <div class="px-6 pb-4">
            <div
                class="grid grid-cols-3 gap-1 rounded-full p-1"
                style="background: var(--bg-surface);"
                role="tablist"
                aria-label="Library sections"
            >
                <button
                    type="button"
                    role="tab"
                    data-library-tab="folders"
                    aria-selected={activeTab === 'folders'}
                    class="flex items-center justify-center gap-2 rounded-full px-3 py-2 text-xs font-semibold transition-all"
                    style="background: {activeTab === 'folders' ? 'var(--bg-elevated)' : 'transparent'}; color: {activeTab === 'folders' ? 'var(--text-primary)' : 'var(--text-secondary)'}; box-shadow: {activeTab === 'folders' ? 'var(--shadow-sm)' : 'none'};"
                    on:click={() => (activeTab = 'folders')}
                >
                    <FolderOpen size={14} />
                    <span>Sources</span>
                </button>
                <button
                    type="button"
                    role="tab"
                    data-library-tab="albums"
                    aria-selected={activeTab === 'albums'}
                    class="flex items-center justify-center gap-2 rounded-full px-3 py-2 text-xs font-semibold transition-all"
                    style="background: {activeTab === 'albums' ? 'var(--bg-elevated)' : 'transparent'}; color: {activeTab === 'albums' ? 'var(--text-primary)' : 'var(--text-secondary)'}; box-shadow: {activeTab === 'albums' ? 'var(--shadow-sm)' : 'none'};"
                    on:click={() => (activeTab = 'albums')}
                >
                    <BookImage size={14} />
                    <span>Albums</span>
                </button>
                <button
                    type="button"
                    role="tab"
                    data-library-tab="cloud"
                    aria-selected={activeTab === 'cloud'}
                    class="flex items-center justify-center gap-1.5 whitespace-nowrap rounded-full px-3 py-2 text-xs font-semibold transition-all"
                    style="background: {activeTab === 'cloud' ? 'var(--bg-elevated)' : 'transparent'}; color: {activeTab === 'cloud' ? 'var(--text-primary)' : 'var(--text-secondary)'}; box-shadow: {activeTab === 'cloud' ? 'var(--shadow-sm)' : 'none'};"
                    on:click={() => (activeTab = 'cloud')}
                >
                    <Cloud size={14} class="shrink-0" />
                    <span>Cloud<span class="hidden sm:inline">&nbsp;&amp; Archives</span></span>
                </button>
            </div>
        </div>

        <!-- Scrollable Content Body -->
        <div class="flex-1 overflow-y-auto px-6 pb-6">
            {#if activeTab === 'folders'}
                <!-- Unified Local Drop Zone & Quick Actions -->
                <div
                    role="region"
                    aria-label="Drop photos, folders, or archives to import"
                    class="mb-5 rounded-[24px] border-2 border-dashed p-5 text-center transition-all"
                    style="border-color: {isDragOver ? 'var(--accent)' : 'var(--border-default)'}; background: {isDragOver ? 'var(--accent-subtle)' : 'var(--bg-surface)'};"
                    on:dragover|preventDefault={() => (isDragOver = true)}
                    on:dragleave={() => (isDragOver = false)}
                    on:drop={handleDrop}
                >
                    <div
                        class="mx-auto mb-3 flex h-11 w-11 items-center justify-center rounded-2xl"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                    >
                        <Upload size={19} />
                    </div>
                    <p class="text-[14px] font-semibold" style="color: var(--text-primary);">
                        Import local folders, photos, or ZIP exports
                    </p>
                    <p class="mx-auto mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
                        Files stay private on your device. Every import is verified by magic bytes before entering your library.
                    </p>
                    {#if isTauri}
                        <p class="mx-auto mt-1 max-w-md text-[11px]" style="color: var(--text-tertiary);">
                            Tip: Native folder dialogs hide individual images — select a folder and click Open, or use Add Photos to pick files directly.
                        </p>
                    {/if}

                    <div class="mt-4 flex flex-wrap items-center justify-center gap-2">
                        <button
                            type="button"
                            data-import-folder-btn
                            disabled={$isIndexing}
                            class="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-50"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={triggerFolderPicker}
                        >
                            <FolderPlus size={14} />
                            {$isIndexing ? 'Importing…' : 'Import Folder'}
                        </button>
                        <button
                            type="button"
                            data-add-photos-btn
                            disabled={$isIndexing}
                            class="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold transition-colors hover:opacity-90 disabled:opacity-50"
                            style="background: var(--bg-elevated); color: var(--text-primary); border: 1px solid var(--border-subtle);"
                            on:click={triggerFilePicker}
                        >
                            <ImagePlus size={14} />
                            Add Photos
                        </button>
                        <button
                            type="button"
                            class="flex items-center gap-2 rounded-full px-3.5 py-2 text-xs font-medium transition-colors hover:opacity-90"
                            style="background: var(--bg-elevated); color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                            on:click={() => (activeTab = 'cloud')}
                        >
                            <Cloud size={13} />
                            Cloud / Takeout ZIP
                        </button>
                    </div>
                </div>

                <!-- Connected Sources List -->
                <div class="space-y-2.5">
                    <div class="flex items-center justify-between px-1">
                        <h3 class="text-[11px] font-semibold uppercase tracking-[0.06em]" style="color: var(--text-tertiary);">
                            Connected Sources
                        </h3>
                        {#if $filters.selectedFolder}
                            <button
                                type="button"
                                class="text-xs font-medium hover:underline"
                                style="color: var(--accent-text);"
                                on:click={() => filters.update((f) => ({ ...f, selectedFolder: null }))}
                            >
                                Show All Folders
                            </button>
                        {/if}
                    </div>

                    <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                        {#each $sourceDirectories as dir (dir.rootPath || dir.id)}
                            {@const isLocal = dir.rootPath.startsWith('local://')}
                            {@const isActive = $filters.selectedFolder === dir.name}
                            {@const liveCount = Math.max(folderCounts[dir.name] ?? 0, dir.photoCount || 0)}
                            {@const isConfirming = confirmRemoveSourcePath === dir.rootPath}
                            {@const isBusy = busySourcePath === dir.rootPath}
                            <div
                                class="flex items-center justify-between gap-2 rounded-2xl border p-3 transition-colors"
                                style="background: {isActive ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {isActive ? 'var(--accent)' : 'var(--border-subtle)'};"
                            >
                                <button
                                    type="button"
                                    class="flex min-w-0 flex-1 items-center gap-3 text-left"
                                    title={dir.rootPath}
                                    on:click={() => filterByFolder(dir.name)}
                                >
                                    <div
                                        class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                                        style="background: var(--bg-elevated); color: {isActive ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                    >
                                        {#if isLocal}
                                            <FolderOpen size={17} />
                                        {:else}
                                            <Sparkles size={17} />
                                        {/if}
                                    </div>
                                    <div class="min-w-0">
                                        <p class="truncate text-[13px] font-semibold" style="color: var(--text-primary);">
                                            {dir.name}
                                        </p>
                                        <p class="truncate text-[11px]" style="color: var(--text-tertiary);">
                                            {liveCount} {liveCount === 1 ? 'item' : 'items'} · {isLocal ? 'Local session' : 'Library folder'}
                                        </p>
                                    </div>
                                </button>

                                <div class="flex shrink-0 items-center gap-1">
                                    {#if isConfirming}
                                        <button
                                            type="button"
                                            disabled={isBusy}
                                            class="rounded-full bg-red-600 px-2.5 py-1 text-[10.5px] font-semibold text-white disabled:opacity-50"
                                            on:click={() => handleRemoveSource(dir)}
                                        >
                                            Remove
                                        </button>
                                        <button
                                            type="button"
                                            class="rounded-full px-2 py-1 text-[10.5px]"
                                            style="color: var(--text-secondary);"
                                            on:click={() => (confirmRemoveSourcePath = null)}
                                        >
                                            Cancel
                                        </button>
                                    {:else}
                                        {#if isActive}
                                            <span
                                                class="flex h-6 w-6 items-center justify-center rounded-full"
                                                style="background: var(--accent); color: var(--accent-on);"
                                            >
                                                <Check size={12} />
                                            </span>
                                        {/if}
                                        {#if !isLocal && isTauri}
                                            <button
                                                type="button"
                                                disabled={isBusy || $isIndexing}
                                                class="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:bg-black/5 dark:hover:bg-white/10 disabled:opacity-40"
                                                style="color: var(--text-tertiary);"
                                                title="Rescan folder"
                                                aria-label="Rescan folder {dir.name}"
                                                on:click={() => handleRescanSource(dir)}
                                            >
                                                <RefreshCw size={13} class={isBusy ? 'animate-spin' : ''} />
                                            </button>
                                        {/if}
                                        {#if isLocal || isTauri}
                                            <button
                                                type="button"
                                                disabled={isBusy}
                                                class="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:bg-red-500/15"
                                                style="color: var(--text-tertiary);"
                                                title={isLocal ? 'Remove imported folder' : 'Disconnect library folder'}
                                                aria-label="Remove source {dir.name}"
                                                on:click={() => (isLocal ? handleRemoveSource(dir) : (confirmRemoveSourcePath = dir.rootPath))}
                                            >
                                                <Trash2 size={14} />
                                            </button>
                                        {/if}
                                    {/if}
                                </div>
                            </div>
                        {/each}
                    </div>
                </div>
            {:else if activeTab === 'albums'}
                {#if managingAlbum}
                    <!-- Inline Manage Album Photos Drawer -->
                    <div class="space-y-4" data-manage-album-view>
                        <div class="flex flex-wrap items-center justify-between gap-2">
                            <div>
                                <h3 class="text-[15px] font-semibold" style="color: var(--text-primary);">
                                    Select photos for “{managingAlbum.name}”
                                </h3>
                                <p class="text-xs" style="color: var(--text-tertiary);">
                                    {managingMemberIds.size} selected · Tap any photo to include or remove
                                </p>
                            </div>
                            <div class="flex items-center gap-2">
                                <input
                                    type="text"
                                    bind:value={albumSearch}
                                    placeholder="Filter photos…"
                                    class="h-9 w-40 rounded-full border px-3.5 text-xs outline-none"
                                    style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                                />
                                <button
                                    type="button"
                                    class="rounded-full px-4 py-2 text-xs font-semibold"
                                    style="background: var(--accent); color: var(--accent-on);"
                                    on:click={() => {
                                        managingAlbumId = null;
                                        albumSearch = '';
                                    }}
                                >
                                    Done
                                </button>
                            </div>
                        </div>

                        <div class="grid grid-cols-3 gap-2 sm:grid-cols-4 md:grid-cols-5">
                            {#each visibleManagePhotos as p (p.id)}
                                {@const included = managingMemberIds.has(p.id)}
                                <button
                                    type="button"
                                    data-album-photo-toggle={p.id}
                                    class="group relative aspect-square overflow-hidden rounded-2xl border-2 transition-colors"
                                    style="border-color: {included ? 'var(--accent)' : 'transparent'}; background: var(--bg-surface);"
                                    on:click={() => togglePhotoInManagingAlbum(p.id)}
                                >
                                    <GridImage
                                        path={p.path}
                                        alt={p.filename}
                                        imgClass="h-full w-full object-cover transition-transform duration-200 group-hover:scale-105"
                                    />
                                    <span
                                        class="absolute right-2 top-2 flex h-6 w-6 items-center justify-center rounded-full border shadow-sm transition-colors"
                                        style="background: {included ? 'var(--accent)' : 'rgba(0,0,0,0.6)'}; border-color: {included ? 'var(--accent)' : 'rgba(255,255,255,0.65)'}; color: {included ? 'var(--accent-on)' : '#fff'};"
                                    >
                                        {#if included}
                                            <Check size={13} strokeWidth={2.5} />
                                        {/if}
                                    </span>
                                </button>
                            {/each}
                        </div>
                        {#if filteredManagePhotos.length > albumPickerLimit}
                            <div class="flex justify-center pt-2">
                                <button
                                    type="button"
                                    class="rounded-full px-4 py-1.5 text-xs font-medium transition-opacity hover:opacity-85"
                                    style="background: var(--bg-surface); color: var(--text-primary);"
                                    on:click={() => (albumPickerLimit += 60)}
                                >
                                    Show more ({filteredManagePhotos.length - albumPickerLimit} remaining)
                                </button>
                            </div>
                        {/if}
                    </div>
                {:else}
                    <!-- Create Album Composer -->
                    <form
                        class="mb-5 rounded-[22px] border p-4"
                        style="background: var(--bg-surface); border-color: var(--border-subtle);"
                        on:submit|preventDefault={handleCreateAlbum}
                    >
                        <div class="flex flex-col gap-2 sm:flex-row">
                            <input
                                type="text"
                                bind:value={newAlbumName}
                                placeholder="New album name (e.g. Kyoto Autumn, Print Proofs)…"
                                maxlength="80"
                                data-new-album-input
                                class="h-10 flex-1 rounded-full border px-4 text-xs outline-none transition-colors"
                                style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                            />
                            <button
                                type="submit"
                                disabled={!newAlbumName.trim() || creatingAlbum}
                                data-create-album-btn
                                class="flex h-10 items-center justify-center gap-1.5 rounded-full px-5 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-40"
                                style="background: var(--accent); color: var(--accent-on);"
                            >
                                <Plus size={14} />
                                Create Album
                            </button>
                        </div>

                        {#if $selectedPhotoIds.size > 0}
                            <label class="mt-3 flex cursor-pointer items-center gap-2 text-xs" style="color: var(--text-secondary);">
                                <input type="checkbox" bind:checked={includeSelectedInNewAlbum} class="rounded accent-[var(--accent)]" />
                                <span>Include {$selectedPhotoIds.size} currently selected photo{$selectedPhotoIds.size === 1 ? '' : 's'}</span>
                            </label>
                        {/if}
                    </form>

                    <!-- On-Device Smart Clusters: Trips & Subjects (100% offline) -->
                    {#if tripClusters.length > 0 || subjectClusters.length > 0}
                        <section
                            data-smart-clusters-section
                            class="mb-5 rounded-[22px] border p-4"
                            style="background: var(--bg-surface); border-color: var(--border-subtle);"
                        >
                            <div class="mb-3 flex items-center justify-between">
                                <div>
                                    <h3 class="text-[11px] font-semibold uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                                        Smart Clusters · 100% On-Device
                                    </h3>
                                    <p class="mt-0.5 text-[11px]" style="color: var(--text-secondary);">
                                        Auto-grouped offline from GPS, timestamps, and local scene metadata
                                    </p>
                                </div>
                            </div>

                            {#if subjectClusters.length > 0}
                                <div class="mb-3 flex flex-wrap gap-2">
                                    {#each subjectClusters as cluster (cluster.id)}
                                        <button
                                            type="button"
                                            data-smart-cluster={cluster.id}
                                            class="flex items-center gap-2 rounded-xl border px-3 py-1.5 text-left text-xs transition-colors hover:border-[var(--accent)]"
                                            style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                                            on:click={() => openSmartCluster(cluster)}
                                        >
                                            <span class="font-medium">{cluster.title}</span>
                                            <span class="text-[10px]" style="color: var(--text-tertiary);">{cluster.photoIds.length}</span>
                                        </button>
                                    {/each}
                                </div>
                            {/if}

                            {#if tripClusters.length > 0}
                                <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                                    {#each tripClusters.slice(0, 6) as trip (trip.id)}
                                        {@const coverPhoto = $photos.find((p) => p.id === trip.coverPhotoId)}
                                        <button
                                            type="button"
                                            data-trip-cluster={trip.id}
                                            class="flex items-center gap-3 rounded-xl border p-2 text-left transition-colors hover:border-[var(--accent)]"
                                            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
                                            on:click={() => openSmartCluster(trip)}
                                        >
                                            <div class="h-10 w-10 shrink-0 overflow-hidden rounded-lg" style="background: var(--bg-surface);">
                                                {#if coverPhoto}
                                                    <GridImage path={coverPhoto.path} alt={trip.title} imgClass="h-full w-full object-cover" />
                                                {/if}
                                            </div>
                                            <div class="min-w-0 flex-1">
                                                <div class="truncate text-xs font-semibold" style="color: var(--text-primary);">
                                                    {trip.title}
                                                </div>
                                                <div class="truncate text-[11px]" style="color: var(--text-tertiary);">
                                                    {trip.subtitle}
                                                </div>
                                            </div>
                                        </button>
                                    {/each}
                                </div>
                            {/if}
                        </section>
                    {/if}

                    <!-- Active Album Banner -->
                    {#if $activeAlbumId !== null}
                        <div
                            class="mb-4 flex items-center justify-between rounded-2xl px-4 py-2.5 text-xs"
                            style="background: var(--accent-subtle); color: var(--accent-text);"
                        >
                            <span class="font-medium">Gallery is currently filtered to an album.</span>
                            <button
                                type="button"
                                class="font-semibold hover:underline"
                                on:click={() => {
                                    clearActiveAlbum();
                                    pushToast('Showing all photos', 'info');
                                }}
                            >
                                Show All Photos
                            </button>
                        </div>
                    {/if}

                    <!-- Visual Albums Grid -->
                    {#if $albums.length === 0}
                        <div
                            class="rounded-[24px] border border-dashed p-10 text-center"
                            style="border-color: var(--border-subtle); background: var(--bg-surface);"
                        >
                            <BookImage size={26} class="mx-auto mb-2.5 opacity-45" style="color: var(--text-secondary);" />
                            <p class="text-sm font-medium" style="color: var(--text-primary);">No albums yet</p>
                            <p class="mt-1 text-xs" style="color: var(--text-tertiary);">
                                Create an album above to group photographs into curated stories without duplicating files.
                            </p>
                        </div>
                    {:else}
                        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                            {#each $albums as album (album.id)}
                                {@const cover = getAlbumCover(album)}
                                {@const isSelectedAlbum = $activeAlbumId === album.id}
                                {@const memberCount = ($albumPhotoMap[album.id] ?? []).length || album.photoCount}
                                <div
                                    data-album-card={album.id}
                                    class="flex flex-col overflow-hidden rounded-[22px] border transition-colors"
                                    style="background: var(--bg-surface); border-color: {isSelectedAlbum ? 'var(--accent)' : 'var(--border-subtle)'};"
                                >
                                    <!-- Cover Thumbnail + Open Trigger -->
                                    <button
                                        type="button"
                                        data-open-album={album.id}
                                        class="group relative h-32 w-full overflow-hidden text-left"
                                        style="background: var(--bg-elevated);"
                                        on:click={() => handleOpenAlbum(album)}
                                    >
                                        {#if cover}
                                            <img
                                                src={cover}
                                                alt={album.name}
                                                class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                                            />
                                            <div class="absolute inset-0 bg-gradient-to-t from-black/65 via-black/15 to-transparent" />
                                        {:else}
                                            <div class="flex h-full w-full items-center justify-center opacity-35" style="color: var(--text-secondary);">
                                                <BookImage size={28} />
                                            </div>
                                        {/if}
                                        <div class="absolute bottom-2.5 left-3 right-3 flex items-end justify-between">
                                            <span class="rounded-full bg-black/55 px-2.5 py-0.5 text-[10.5px] font-medium text-white backdrop-blur-md">
                                                {memberCount} {memberCount === 1 ? 'photo' : 'photos'}
                                            </span>
                                            <span class="flex items-center gap-1 rounded-full bg-black/55 px-2.5 py-0.5 text-[10.5px] font-medium text-white opacity-0 backdrop-blur-md transition-opacity group-hover:opacity-100">
                                                Open <ArrowRight size={11} />
                                            </span>
                                        </div>
                                    </button>

                                    <!-- Metadata & Inline Actions -->
                                    <div class="flex items-center justify-between gap-2 p-3">
                                        {#if editingAlbumId === album.id}
                                            <form
                                                class="flex flex-1 items-center gap-1.5"
                                                on:submit|preventDefault={() => saveRenameAlbum(album.id)}
                                            >
                                                <input
                                                    type="text"
                                                    bind:value={editingAlbumName}
                                                    maxlength="80"
                                                    class="h-8 flex-1 rounded-full border px-3 text-xs outline-none"
                                                    style="background: var(--bg-elevated); border-color: var(--accent); color: var(--text-primary);"
                                                />
                                                <button
                                                    type="submit"
                                                    class="flex h-8 w-8 items-center justify-center rounded-full"
                                                    style="background: var(--accent); color: var(--accent-on);"
                                                    aria-label="Save album name"
                                                >
                                                    <Check size={13} />
                                                </button>
                                            </form>
                                        {:else}
                                            <div class="min-w-0 flex-1">
                                                <p class="truncate text-[13.5px] font-semibold" style="color: var(--text-primary);">
                                                    {album.name}
                                                </p>
                                                <p class="text-[11px]" style="color: var(--text-tertiary);">
                                                    Created {album.createdAt}
                                                </p>
                                            </div>
                                        {/if}

                                        {#if confirmDeleteAlbumId === album.id}
                                            <div class="flex items-center gap-1">
                                                <button
                                                    type="button"
                                                    class="rounded-full bg-red-600 px-2.5 py-1 text-[11px] font-semibold text-white"
                                                    on:click={() => confirmAndDeleteAlbum(album)}
                                                >
                                                    Delete
                                                </button>
                                                <button
                                                    type="button"
                                                    class="rounded-full px-2 py-1 text-[11px]"
                                                    style="color: var(--text-secondary);"
                                                    on:click={() => (confirmDeleteAlbumId = null)}
                                                >
                                                    Cancel
                                                </button>
                                            </div>
                                        {:else if editingAlbumId !== album.id}
                                            <div class="flex shrink-0 items-center gap-1">
                                                <button
                                                    type="button"
                                                    data-manage-album={album.id}
                                                    class="flex h-8 items-center gap-1 rounded-full px-2.5 text-[11px] font-medium transition-colors hover:opacity-90"
                                                    style="background: var(--bg-elevated); color: var(--text-primary);"
                                                    title="Add or remove photos in this album"
                                                    on:click={() => (managingAlbumId = album.id)}
                                                >
                                                    <Images size={12} />
                                                    <span>Photos</span>
                                                </button>
                                                <button
                                                    type="button"
                                                    class="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:opacity-80"
                                                    style="background: var(--bg-elevated); color: var(--text-secondary);"
                                                    title="Rename album"
                                                    aria-label="Rename album {album.name}"
                                                    on:click={() => startRenameAlbum(album)}
                                                >
                                                    <Pencil size={12} />
                                                </button>
                                                <button
                                                    type="button"
                                                    class="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:bg-red-500/15"
                                                    style="color: var(--text-tertiary);"
                                                    title="Delete album"
                                                    aria-label="Delete album {album.name}"
                                                    on:click={() => (confirmDeleteAlbumId = album.id)}
                                                >
                                                    <Trash2 size={13} />
                                                </button>
                                            </div>
                                        {/if}
                                    </div>
                                </div>
                            {/each}
                        </div>
                    {/if}
                {/if}
            {:else}
                <!-- CLOUD & ARCHIVES TAB -->
                <div class="space-y-4">
                    <!-- 1. Google Drive & Photos OAuth + Picker Card -->
                    <section
                        class="rounded-[24px] border p-5"
                        style="background: var(--bg-surface); border-color: var(--border-subtle);"
                        data-google-cloud-panel
                    >
                        <div class="flex flex-wrap items-start justify-between gap-3">
                            <div class="flex items-start gap-3">
                                <div
                                    class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                    style="background: var(--accent-subtle); color: var(--accent-text);"
                                >
                                    <Cloud size={20} />
                                </div>
                                <div>
                                    <h3 class="text-[14.5px] font-semibold" style="color: var(--text-primary);">
                                        Google Drive &amp; Photos
                                    </h3>
                                    <p class="mt-0.5 max-w-md text-xs" style="color: var(--text-secondary);">
                                        Browse your cloud photos with Google Picker and download original copies to your device in one click.
                                    </p>
                                </div>
                            </div>

                            {#if googleConnected}
                                <div class="flex items-center gap-2">
                                    {#if googleUserPhoto}
                                        <img
                                            src={googleUserPhoto}
                                            alt={googleUserName || 'Google Account'}
                                            referrerpolicy="no-referrer"
                                            class="h-7 w-7 rounded-full object-cover"
                                        />
                                    {/if}
                                    <div class="hidden text-right sm:block">
                                        <p class="text-[11.5px] font-semibold leading-tight" style="color: var(--text-primary);">
                                            {googleUserName || 'Google Connected'}
                                        </p>
                                        <p class="text-[10.5px]" style="color: var(--text-tertiary);">
                                            {googleUserEmail || ''}
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        class="flex h-8 items-center gap-1 rounded-full px-3 text-[11px] font-medium transition-colors hover:opacity-80"
                                        style="background: var(--bg-elevated); color: var(--text-secondary);"
                                        on:click={handleGoogleSignOut}
                                    >
                                        <LogOut size={12} />
                                        Sign out
                                    </button>
                                </div>
                            {:else}
                                <button
                                    type="button"
                                    disabled={googleBusy}
                                    data-google-connect-btn
                                    class="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-50"
                                    style="background: var(--accent); color: var(--accent-on);"
                                    on:click={handleGoogleConnect}
                                >
                                    <Cloud size={14} />
                                    {googleBusy ? 'Connecting…' : 'Connect Google'}
                                </button>
                            {/if}
                        </div>

                        {#if googleError}
                            <div
                                class="mt-3 flex items-start gap-2 rounded-2xl border px-3.5 py-2.5 text-xs"
                                style="background: rgba(220, 38, 38, 0.08); border-color: rgba(220, 38, 38, 0.25); color: var(--text-primary);"
                            >
                                <AlertTriangle size={14} class="mt-0.5 shrink-0 text-red-500" />
                                <span>{googleError}</span>
                            </div>
                        {/if}

                        {#if googleConnected}
                            <div class="mt-4 flex flex-wrap items-center justify-between gap-2 border-t pt-4" style="border-color: var(--border-subtle);">
                                <div class="flex flex-wrap items-center gap-2">
                                    <button
                                        type="button"
                                        disabled={googleBusy}
                                        data-google-picker-btn
                                        class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-50"
                                        style="background: var(--accent); color: var(--accent-on);"
                                        on:click={handleOpenGooglePicker}
                                    >
                                        <Images size={13} />
                                        Open Google Picker
                                    </button>
                                    <button
                                        type="button"
                                        disabled={googleBusy}
                                        class="flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium transition-colors hover:opacity-90 disabled:opacity-50"
                                        style="background: var(--bg-elevated); color: var(--text-primary); border: 1px solid var(--border-subtle);"
                                        on:click={handleBrowseGoogleDrive}
                                    >
                                        <RefreshCw size={12} class={googleBusy ? 'animate-spin' : ''} />
                                        Refresh Drive
                                    </button>
                                    {#if cloudItems.length > 0}
                                        <button
                                            type="button"
                                            class="flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium transition-colors hover:opacity-90"
                                            style="background: var(--bg-elevated); color: var(--accent-text); border: 1px solid var(--border-subtle);"
                                            on:click={handleDownloadAllCloud}
                                        >
                                            <Download size={12} />
                                            Download All ({cloudItems.filter((i) => !downloadedIds.has(i.id)).length})
                                        </button>
                                    {/if}
                                </div>

                                <label class="flex cursor-pointer items-center gap-1.5 text-[11.5px]" style="color: var(--text-secondary);">
                                    <input type="checkbox" bind:checked={saveLocalCopyToDevice} class="rounded accent-[var(--accent)]" />
                                    <span>Also save file to device Downloads</span>
                                </label>
                            </div>

                            {#if cloudItems.length > 0}
                                <div class="mt-4 grid grid-cols-2 gap-2.5 sm:grid-cols-3">
                                    {#each cloudItems as item (item.id)}
                                        {@const isBusy = downloadingIds.has(item.id)}
                                        {@const isDone = downloadedIds.has(item.id)}
                                        <div
                                            class="flex flex-col overflow-hidden rounded-2xl border"
                                            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
                                        >
                                            <div class="relative aspect-[4/3] w-full overflow-hidden" style="background: var(--bg-surface);">
                                                {#if item.thumbnailUrl}
                                                    <img
                                                        src={item.thumbnailUrl}
                                                        alt={item.name}
                                                        referrerpolicy="no-referrer"
                                                        class="h-full w-full object-cover"
                                                    />
                                                {:else}
                                                    <div class="flex h-full w-full items-center justify-center opacity-40" style="color: var(--text-secondary);">
                                                        <Images size={22} />
                                                    </div>
                                                {/if}
                                                {#if item.sizeBytes > 0}
                                                    <span class="absolute bottom-1.5 left-1.5 rounded-full bg-black/60 px-2 py-0.5 text-[10px] font-medium text-white backdrop-blur-md">
                                                        {formatSize(item.sizeBytes)}
                                                    </span>
                                                {/if}
                                            </div>
                                            <div class="flex items-center justify-between gap-2 p-2.5">
                                                <p class="truncate text-[11.5px] font-medium" style="color: var(--text-primary);" title={item.name}>
                                                    {item.name}
                                                </p>
                                                <button
                                                    type="button"
                                                    disabled={isBusy}
                                                    class="flex h-7 shrink-0 items-center gap-1 rounded-full px-2.5 text-[11px] font-semibold transition-opacity hover:opacity-90 disabled:opacity-50"
                                                    style="background: {isDone ? 'var(--accent-subtle)' : 'var(--accent)'}; color: {isDone ? 'var(--accent-text)' : 'var(--accent-on)'};"
                                                    on:click={() => handleOneClickCloudDownload(item)}
                                                >
                                                    {#if isDone}
                                                        <Check size={11} />
                                                        Saved
                                                    {:else if isBusy}
                                                        …
                                                    {:else}
                                                        <Download size={11} />
                                                        Get
                                                    {/if}
                                                </button>
                                            </div>
                                        </div>
                                    {/each}
                                </div>
                            {/if}
                        {/if}

                        <div class="mt-4 flex items-start gap-2 text-[11px]" style="color: var(--text-tertiary);">
                            <ShieldCheck size={14} class="mt-0.5 shrink-0" style="color: var(--accent-text);" />
                            <span>OAuth tokens stay strictly in memory (never written to localStorage) and every download is magic-byte verified.</span>
                        </div>
                    </section>

                    <!-- 2. Apple Photos / iCloud & Google Takeout Archive Importer -->
                    <section
                        aria-label="Import Apple Photos or Google Takeout ZIP archive"
                        class="rounded-[24px] border-2 border-dashed p-5 transition-colors"
                        style="border-color: {isArchiveDragOver ? 'var(--accent)' : 'var(--border-subtle)'}; background: {isArchiveDragOver ? 'var(--accent-subtle)' : 'var(--bg-surface)'};"
                        on:dragover|preventDefault={() => (isArchiveDragOver = true)}
                        on:dragleave={() => (isArchiveDragOver = false)}
                        on:drop={handleArchiveDrop}
                        data-archive-import-panel
                    >
                        <div class="flex flex-wrap items-start justify-between gap-3">
                            <div class="flex items-start gap-3">
                                <div
                                    class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl"
                                    style="background: var(--bg-elevated); color: var(--text-primary);"
                                >
                                    <FileArchive size={20} />
                                </div>
                                <div>
                                    <h3 class="text-[14.5px] font-semibold" style="color: var(--text-primary);">
                                        Apple Photos (iCloud) & Google Takeout Archives
                                    </h3>
                                    <p class="mt-0.5 max-w-md text-xs" style="color: var(--text-secondary);">
                                        Drop a <code class="font-mono-tech">.zip</code> export from iCloud.com, macOS Photos, or Google Takeout. Restores albums, EXIF/JSON dates, and GPS automatically.
                                    </p>
                                </div>
                            </div>

                            <button
                                type="button"
                                disabled={importingArchive}
                                data-import-archive-btn
                                class="flex items-center gap-2 rounded-full px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-50"
                                style="background: var(--bg-elevated); color: var(--text-primary); border: 1px solid var(--border-default);"
                                on:click={triggerArchivePicker}
                            >
                                <FileArchive size={14} />
                                {importingArchive ? 'Unpacking…' : 'Import .zip Archive'}
                            </button>
                        </div>

                        {#if archiveSummary}
                            <div
                                class="mt-4 rounded-2xl border p-3.5 text-xs"
                                style="background: var(--bg-elevated); border-color: var(--border-subtle);"
                                data-archive-summary
                            >
                                <p class="font-semibold" style="color: var(--text-primary);">
                                    Imported {archiveSummary.importedCount} media item{archiveSummary.importedCount === 1 ? '' : 's'} into “{archiveSummary.folderName}”
                                    {#if archiveSummary.metadataMatched > 0}
                                        · {archiveSummary.metadataMatched} JSON timestamps restored
                                    {/if}
                                </p>
                                {#if archiveSummary.skippedUnsafe > 0}
                                    <p class="mt-1 font-medium text-amber-500">
                                        Security shield blocked {archiveSummary.skippedUnsafe} unsafe or traversal archive entr{archiveSummary.skippedUnsafe === 1 ? 'y' : 'ies'}.
                                    </p>
                                {/if}
                                {#if archiveSummary.warnings.length > 0}
                                    <ul class="mt-1.5 list-disc space-y-0.5 pl-4 text-[11px]" style="color: var(--text-tertiary);">
                                        {#each archiveSummary.warnings.slice(0, 4) as w}
                                            <li>{w}</li>
                                        {/each}
                                    </ul>
                                {/if}
                            </div>
                        {/if}
                    </section>
                </div>
            {/if}
        </div>
    </div>
</div>
{/if}
