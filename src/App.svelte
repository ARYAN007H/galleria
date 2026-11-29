<script lang="ts">
    import { onMount } from 'svelte';
    import {
        photos,
        filteredPhotos,
        selectedPhoto,
        activeWorkspace,
        activeAtelierPhoto,
        exhibitionIndex,
        showChronicleAtlas,
        showCuratorDesk,
        showSurveyCompare,
        surveyPhotoIds,
        selectedPhotoIds,
        setPhotoRating,
        togglePhotoFlag,
        initAutoScan,
        loadTags,
        loadAlbums,
        type Photo,
        type StudioWorkspace,
    } from './lib/store';

    import BottomPill from './components/BottomPill.svelte';
    import PhotoGrid from './components/PhotoGrid.svelte';
    import DetailView from './components/DetailView.svelte';
    import PhotoEditor from './components/PhotoEditor.svelte';
    import FrameAtelier from './components/FrameAtelier.svelte';
    import StoryboardStudio from './components/StoryboardStudio.svelte';
    import ExhibitionMode from './components/ExhibitionMode.svelte';
    import SettingsPanel from './components/SettingsPanel.svelte';
    import ChronicleAtlas from './components/ChronicleAtlas.svelte';
    import CuratorDesk from './components/CuratorDesk.svelte';
    import SurveyCompareModal from './components/SurveyCompareModal.svelte';
    import BatchSyncModal from './components/BatchSyncModal.svelte';
    import AppModalHost from './components/AppModalHost.svelte';

    let darkroomPhoto: Photo | null = null;

    $: activeDarkroomPhoto = darkroomPhoto ?? $selectedPhoto ?? $photos[0] ?? null;
    $: currentAtelierPhoto = $activeAtelierPhoto ?? darkroomPhoto ?? $selectedPhoto ?? $photos[0] ?? null;

    function openDarkroom(photo: Photo) {
        darkroomPhoto = photo;
        selectedPhoto.set(null);
        activeWorkspace.set('darkroom');
    }

    function openAtelier(photo: Photo) {
        activeAtelierPhoto.set(photo);
        selectedPhoto.set(null);
        activeWorkspace.set('atelier');
    }

    function startExhibition(index: number) {
        exhibitionIndex.set(index);
        selectedPhoto.set(null);
        activeWorkspace.set('exhibition');
    }

    function handleWorkspaceSwitch(e: CustomEvent<StudioWorkspace>) {
        const next = e.detail;
        selectedPhoto.set(null);
        if (next === 'darkroom' && !darkroomPhoto && $photos[0]) {
            darkroomPhoto = $photos[0];
        }
        if (next === 'atelier' && !$activeAtelierPhoto && $photos[0]) {
            activeAtelierPhoto.set(darkroomPhoto ?? $photos[0]);
        }
        activeWorkspace.set(next);
    }

    function handleGlobalKeydown(e: KeyboardEvent) {
        if (
            e.target instanceof HTMLInputElement ||
            e.target instanceof HTMLTextAreaElement ||
            e.target instanceof HTMLSelectElement
        ) {
            return;
        }
        if ($activeWorkspace === 'gallery' && !$selectedPhoto) {
            const firstSelected = Array.from($selectedPhotoIds)[0];
            if (e.key.toLowerCase() === 's' && !e.metaKey && !e.ctrlKey) {
                const ids = Array.from($selectedPhotoIds);
                surveyPhotoIds.set(
                    ids.length >= 2 ? ids.slice(0, 4) : $filteredPhotos.slice(0, 2).map((p) => p.id),
                );
                showSurveyCompare.set(true);
            } else if (firstSelected) {
                if (e.key.toLowerCase() === 'p') togglePhotoFlag(firstSelected, 'pick');
                else if (e.key.toLowerCase() === 'x') togglePhotoFlag(firstSelected, 'reject');
                else if (e.key >= '1' && e.key <= '5') setPhotoRating(firstSelected, Number(e.key));
            }
        }
    }

    onMount(async () => {
        await initAutoScan();
        await Promise.all([loadTags(), loadAlbums()]);
    });
</script>

<svelte:window on:keydown={handleGlobalKeydown} />

<div
    class="relative flex h-screen w-screen flex-col overflow-hidden"
    style="background: var(--bg-base); color: var(--text-primary);"
>
    <main class="relative min-h-0 flex-1 overflow-hidden">
        {#if $activeWorkspace === 'gallery'}
            <PhotoGrid
                on:openDetail={(e) => selectedPhoto.set(e.detail)}
                on:openDarkroom={(e) => openDarkroom(e.detail)}
                on:openAtelier={(e) => openAtelier(e.detail)}
                on:startExhibition={(e) => startExhibition(e.detail)}
            />
        {:else if $activeWorkspace === 'darkroom' && activeDarkroomPhoto}
            <PhotoEditor
                photo={activeDarkroomPhoto}
                on:close={() => activeWorkspace.set('gallery')}
                on:selectPhoto={(e) => (darkroomPhoto = e.detail)}
                on:openAtelier={(e) => openAtelier(e.detail)}
            />
        {:else if $activeWorkspace === 'atelier' && currentAtelierPhoto}
            <FrameAtelier
                photo={currentAtelierPhoto}
                on:selectPhoto={(e) => activeAtelierPhoto.set(e.detail)}
                on:openDarkroom={(e) => openDarkroom(e.detail)}
            />
        {:else if $activeWorkspace === 'storyboards'}
            <StoryboardStudio />
        {:else if $activeWorkspace === 'exhibition'}
            <ExhibitionMode
                on:openDarkroom={(e) => openDarkroom(e.detail)}
                on:openAtelier={(e) => openAtelier(e.detail)}
            />
        {/if}
    </main>

    <!-- Simple Floating Material 3 Expressive Navigation Pill -->
    <BottomPill on:switchWorkspace={handleWorkspaceSwitch} />

    <!-- Overlays & Studio Modals -->
    <DetailView
        on:close={() => selectedPhoto.set(null)}
        on:openDarkroom={(e) => openDarkroom(e.detail)}
        on:openAtelier={(e) => openAtelier(e.detail)}
        on:startExhibition={(e) => startExhibition(e.detail)}
    />

    <SettingsPanel />

    {#if $showChronicleAtlas}
        <ChronicleAtlas />
    {/if}

    {#if $showCuratorDesk}
        <CuratorDesk />
    {/if}

    <SurveyCompareModal
        on:develop={(e) => openDarkroom(e.detail)}
        on:frame={(e) => openAtelier(e.detail)}
    />

    <BatchSyncModal />
    <AppModalHost />
</div>
