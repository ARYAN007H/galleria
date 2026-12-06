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
        showSettings,
        showLibraryManager,
        showOnboarding,
        surveyPhotoIds,
        selectedPhotoIds,
        photoFlags,
        cullingHud,
        showCullingHud,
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
    import CommandPalette from './components/CommandPalette.svelte';
    import LibraryManagerModal from './components/LibraryManagerModal.svelte';
    import OnboardingModal from './components/OnboardingModal.svelte';
    import AppModalHost from './components/AppModalHost.svelte';
    import ExportQueueDrawer from './components/ExportQueueDrawer.svelte';
    import DemoBanner from './components/DemoBanner.svelte';
    import UpdateBanner from './components/UpdateBanner.svelte';
    import KeyboardShortcutsModal from './components/KeyboardShortcutsModal.svelte';
    import { initAutoUpdateCheck } from './lib/updater/appUpdater';
    import { syncNeuralPackStatus } from './lib/search/semanticSearch';
    import { reportFailure } from './lib/stores/studio';

    /* Browser demo build only — never set in the desktop or Android shells. */
    const showDemoBanner = import.meta.env.VITE_GALLERIA_DEMO === '1';

    let darkroomPhoto: Photo | null = null;
    let showCommandPalette = false;
    let showShortcutsModal = false;
    let pendingDarkroomRecipeId: string | null = null;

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

    function switchWorkspace(next: StudioWorkspace) {
        selectedPhoto.set(null);
        if (next === 'darkroom' && !darkroomPhoto && $photos[0]) {
            darkroomPhoto = $photos[0];
        }
        if (next === 'atelier' && !$activeAtelierPhoto && $photos[0]) {
            activeAtelierPhoto.set(darkroomPhoto ?? $photos[0]);
        }
        activeWorkspace.set(next);
    }

    function handleWorkspaceSwitch(e: CustomEvent<StudioWorkspace>) {
        switchWorkspace(e.detail);
    }

    function handleApplyRecipeFromPalette(e: CustomEvent<string>) {
        pendingDarkroomRecipeId = e.detail;
        const firstSelectedId = Array.from($selectedPhotoIds)[0];
        const selectedFromGrid = firstSelectedId
            ? $photos.find((p) => p.id === firstSelectedId) ?? null
            : null;
        const target =
            $selectedPhoto ??
            selectedFromGrid ??
            ($activeWorkspace === 'atelier' ? $activeAtelierPhoto : null) ??
            darkroomPhoto ??
            $photos[0] ??
            null;
        if (target) {
            darkroomPhoto = target;
        }
        selectedPhoto.set(null);
        activeWorkspace.set('darkroom');
    }

    function handleGlobalKeydown(e: KeyboardEvent) {
        if (showCommandPalette || $showSettings || $showLibraryManager || $showOnboarding) return;
        if (
            e.target instanceof HTMLInputElement ||
            e.target instanceof HTMLTextAreaElement ||
            e.target instanceof HTMLSelectElement
        ) {
            return;
        }
        if (e.metaKey || e.ctrlKey || e.altKey) return;

        if (e.key === '?') {
            e.preventDefault();
            showShortcutsModal = !showShortcutsModal;
            return;
        }
        if (showShortcutsModal) return;

        const lower = e.key.toLowerCase();

        // Single-key workspace jumps when not inside DetailView or Darkroom
        if (!$selectedPhoto && $activeWorkspace !== 'darkroom') {
            if (lower === 'g') {
                e.preventDefault();
                switchWorkspace('gallery');
                return;
            }
            if (lower === 'd') {
                e.preventDefault();
                switchWorkspace('darkroom');
                return;
            }
            if (lower === 'f') {
                e.preventDefault();
                switchWorkspace('atelier');
                return;
            }
            if (lower === 'b') {
                e.preventDefault();
                switchWorkspace('storyboards');
                return;
            }
            if (lower === 'e') {
                e.preventDefault();
                switchWorkspace('exhibition');
                return;
            }
            if (e.key === ',') {
                e.preventDefault();
                showSettings.set(true);
                return;
            }
        }

        if ($activeWorkspace === 'gallery' && !$selectedPhoto) {
            const firstSelected = Array.from($selectedPhotoIds)[0];
            if (lower === 's') {
                const ids = Array.from($selectedPhotoIds);
                surveyPhotoIds.set(
                    ids.length >= 2 ? ids.slice(0, 4) : $filteredPhotos.slice(0, 2).map((p) => p.id),
                );
                showSurveyCompare.set(true);
            } else if (firstSelected) {
                if (lower === 'p') {
                    const prev = $photoFlags[firstSelected] ?? 'none';
                    togglePhotoFlag(firstSelected, 'pick');
                    showCullingHud(prev === 'pick' ? 'Flag Cleared' : 'Picked', undefined, prev === 'pick' ? 'neutral' : 'accent');
                } else if (lower === 'x') {
                    const prev = $photoFlags[firstSelected] ?? 'none';
                    togglePhotoFlag(firstSelected, 'reject');
                    showCullingHud(prev === 'reject' ? 'Flag Cleared' : 'Rejected', undefined, prev === 'reject' ? 'neutral' : 'danger');
                } else if (e.key >= '1' && e.key <= '5') {
                    const stars = Number(e.key);
                    setPhotoRating(firstSelected, stars);
                    showCullingHud('★'.repeat(stars) + '☆'.repeat(5 - stars), `${stars} of 5 Stars`, 'accent');
                } else if (e.key === '0') {
                    setPhotoRating(firstSelected, 0);
                    showCullingHud('Rating Cleared', undefined, 'neutral');
                }
            }
        }
    }

    onMount(() => {
        const stopUpdateTimer = initAutoUpdateCheck();
        void syncNeuralPackStatus();
        void (async () => {
            await initAutoScan();
            await Promise.all([loadTags(), loadAlbums()]);
        })();
        const onUnhandled = (ev: PromiseRejectionEvent) => {
            if (!ev.reason) return;
            const msg = typeof ev.reason === 'string' ? ev.reason : ev.reason?.message ?? '';
            if (msg && !msg.toLowerCase().includes('abort')) {
                reportFailure('Background operation', ev.reason);
            }
        };
        window.addEventListener('unhandledrejection', onUnhandled);
        return () => {
            stopUpdateTimer();
            window.removeEventListener('unhandledrejection', onUnhandled);
        };
    });
</script>

<svelte:window on:keydown={handleGlobalKeydown} />

<div
    class="relative flex h-screen w-screen flex-col overflow-hidden"
    style="background: var(--bg-base); color: var(--text-primary);"
>
    {#if showDemoBanner}
        <DemoBanner />
    {/if}
    <UpdateBanner />
    <main class="relative min-h-0 flex-1 overflow-hidden">
        {#if $activeWorkspace === 'gallery'}
            <PhotoGrid
                on:openDetail={(e) => selectedPhoto.set(e.detail)}
                on:openDarkroom={(e) => openDarkroom(e.detail)}
                on:openAtelier={(e) => openAtelier(e.detail)}
                on:startExhibition={(e) => startExhibition(e.detail)}
                on:openPalette={() => (showCommandPalette = true)}
            />
        {:else if $activeWorkspace === 'darkroom' && activeDarkroomPhoto}
            <PhotoEditor
                photo={activeDarkroomPhoto}
                initialRecipeId={pendingDarkroomRecipeId}
                on:consumedInitialRecipe={() => (pendingDarkroomRecipeId = null)}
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

    <!-- Translucent Spring Culling HUD Overlay -->
    {#if $cullingHud}
        <div
            data-culling-hud
            class="pointer-events-none fixed left-1/2 top-20 z-[1300] -translate-x-1/2 rounded-full border px-5 py-2.5 text-center shadow-2xl backdrop-blur-2xl"
            style="background: var(--bg-glass-strong); border-color: {$cullingHud.tone === 'danger' ? 'var(--danger)' : $cullingHud.tone === 'accent' ? 'var(--accent)' : 'var(--border-default)'}; color: {$cullingHud.tone === 'danger' ? 'var(--danger)' : $cullingHud.tone === 'accent' ? 'var(--accent-text)' : 'var(--text-primary)'};"
        >
            <div class="text-sm font-semibold tracking-wide">{$cullingHud.label}</div>
            {#if $cullingHud.sublabel}
                <div class="mt-0.5 text-[11px] opacity-75" style="color: var(--text-secondary);">
                    {$cullingHud.sublabel}
                </div>
            {/if}
        </div>
    {/if}

    <!-- Spotlight Command Palette (Cmd/Ctrl + K) -->
    <CommandPalette
        bind:open={showCommandPalette}
        on:switchWorkspace={handleWorkspaceSwitch}
        on:openDarkroom={(e) => openDarkroom(e.detail)}
        on:openAtelier={(e) => openAtelier(e.detail)}
        on:openDetail={(e) => selectedPhoto.set(e.detail)}
        on:applyRecipeFromPalette={handleApplyRecipeFromPalette}
    />

    <!-- Overlays & Studio Modals -->
    <DetailView
        on:close={() => selectedPhoto.set(null)}
        on:openDarkroom={(e) => openDarkroom(e.detail)}
        on:openAtelier={(e) => openAtelier(e.detail)}
        on:startExhibition={(e) => startExhibition(e.detail)}
    />

    <SettingsPanel />
    <LibraryManagerModal />
    <OnboardingModal />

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
    <ExportQueueDrawer />
    <KeyboardShortcutsModal open={showShortcutsModal} on:close={() => (showShortcutsModal = false)} />
    <AppModalHost />
</div>

