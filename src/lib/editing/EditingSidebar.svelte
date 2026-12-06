<script lang="ts">
    import { createEventDispatcher, tick } from 'svelte';
    import {
        defaultAdjustments,
        filterPresets,
        type AdjustmentState,
        type FilterPreset,
    } from './adjustments';
    import { applyPresetCleanly } from './developSettings';
    import { renderBrowserDevelop } from './browserEngine';
    import type { HistogramData } from './imageProcessor';
    import {
        customPresets,
        saveCustomPreset,
        deleteCustomPreset,
        developClipboard,
        showBatchSyncModal,
        batchSyncTargetIds,
        photos,
        openPromptDialog,
        pushToast,
    } from '../store';

    import Histogram from './Histogram.svelte';
    import SliderRow from './SliderRow.svelte';
    import BasicPanel from './panels/BasicPanel.svelte';
    import ToneCurvePanel from './panels/ToneCurvePanel.svelte';
    import HSLPanel from './panels/HSLPanel.svelte';
    import PointColorPanel from './panels/PointColorPanel.svelte';
    import ColorGradingPanel from './panels/ColorGradingPanel.svelte';
    import LensBlurPanel from './panels/LensBlurPanel.svelte';
    import DetailPanel from './panels/DetailPanel.svelte';
    import LensPanel from './panels/LensPanel.svelte';
    import TransformPanel from './panels/TransformPanel.svelte';
    import EffectsPanel from './panels/EffectsPanel.svelte';
    import CalibrationPanel from './panels/CalibrationPanel.svelte';
    import MaskingPanel from './panels/MaskingPanel.svelte';
    import HealPanel from './panels/HealPanel.svelte';
    import HistoryPanel from './panels/HistoryPanel.svelte';
    import SnapshotPanel from './panels/SnapshotPanel.svelte';

    import {
        BUILT_IN_LUTS,
        parseCubeLut,
        registerCustomCubeLut,
        getCustomCubeLuts,
    } from './cubeLut';
    import { SOFT_PROOF_PROFILES, type SoftProofProfileId } from '../framing/softProof';
    import { computeSegmentedTabTransform } from '../motion/motionEngine';

    import {
        SlidersHorizontal,
        Film,
        Crop,
        Layers,
        Bandage,
        History,
        ChevronRight,
        Copy,
        ClipboardPaste,
        Share2,
        Plus,
        Trash2,
        RotateCcw,
        RotateCw,
        FlipHorizontal2,
        FlipVertical2,
        Check,
        QrCode,
        Upload,
        GitBranch,
    } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let histogram: HistogramData | null = null;
    export let selectedMaskId: string | null = null;
    export let autoEnhancing = false;
    export let activeTool: 'adjust' | 'crop' | 'mask' | 'heal' | 'lensblur' = 'adjust';
    export let healMode: 'heal' | 'clone' = 'heal';
    export let healSize = 3;
    export let healFeather = 55;
    export let healOpacity = 100;
    export let photoId = 0;
    export let photoFilename = '';
    export let photoSrc = '';
    export let showShadowClipping = false;
    export let showHighlightClipping = false;
    export let hasShadowClip = false;
    export let hasHighlightClip = false;
    export let showMaskOverlay = false;
    export let maskBrushSize = 7.5;
    export let maskBrushFeather = 50;
    $: void photoFilename.length;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown } | Partial<AdjustmentState>;
        scrub: { key: keyof AdjustmentState; value: unknown } | Partial<AdjustmentState>;
        replaceState: AdjustmentState;
        previewState: AdjustmentState | null;
        autoEnhance: void;
        resetAll: void;
        selectMask: string | null;
        activateTool: 'adjust' | 'crop' | 'mask' | 'heal' | 'lensblur';
        applyCropRatio: number | null;
        commitCrop: void;
        copySettings: void;
        pasteSettings: void;
        toggleShadowClip: void;
        toggleHighlightClip: void;
        toggleMaskOverlay: void;
        openQrRecipeCard: void;
        createVirtualCopy: string;
        selectVirtualCopy: string;
        deleteVirtualCopy: string;
    }>();

    export let virtualCopies: Array<{ id: string; name: string; updatedAt: number }> = [];
    export let activeVirtualCopyId: string = 'master';

    let customLuts = getCustomCubeLuts();
    let cubeFileInput: HTMLInputElement;

    async function handleImportCubeLut(e: Event) {
        const file = (e.currentTarget as HTMLInputElement).files?.[0];
        if (!file) return;
        try {
            const text = await file.text();
            const parsed = parseCubeLut(text, file.name.replace(/\.cube$/i, ''));
            registerCustomCubeLut(parsed);
            customLuts = getCustomCubeLuts();
            dispatch('change', { lutId: parsed.id, lutStrength: 100 });
            pushToast(`Loaded 3D LUT “${parsed.title}” (${parsed.size}³)`, 'success');
        } catch (err) {
            pushToast(err instanceof Error ? err.message : 'Invalid .cube LUT file', 'error');
        }
        (e.currentTarget as HTMLInputElement).value = '';
    }

    async function handleCreateVirtualCopy() {
        const name = await openPromptDialog({
            title: 'Create Virtual Copy',
            message: 'Branch an independent non-destructive look for this frame without duplicating the source file.',
            placeholder: 'e.g. Monochrome Print Edit',
            confirmLabel: 'Create Copy',
        });
        if (!name) return;
        dispatch('createVirtualCopy', name);
    }

    type SidebarTab = 'develop' | 'recipes' | 'crop' | 'masks' | 'retouch' | 'history';
    let activeTab: SidebarTab = 'develop';
    let lastTool: typeof activeTool = activeTool;

    // Only return to Adjust when activeTool transitions FROM crop -> adjust (e.g. after Apply Crop)
    $: if (activeTool !== lastTool) {
        if (lastTool === 'crop' && activeTool === 'adjust' && activeTab === 'crop') {
            activeTab = 'develop';
        }
        lastTool = activeTool;
    }

    let openSections: Record<string, boolean> = {
        basic: true,
        curve: false,
        hsl: false,
        pointColor: false,
        grading: false,
        lensBlur: false,
        detail: false,
        effects: true,
        transform: false,
        optics: false,
        calibration: false,
    };

    let presetAmount = 100;
    let recipeThumbMap: Record<string, string> = {};
    let thumbGenNonce = 0;
    let lastThumbPhotoKey = '';

    $: allPresets = [...$customPresets, ...filterPresets];
    $: activePresetObj = allPresets.find((p) => p.id === adjustments.activePresetId) ?? null;

    // Generate crisp live 160px previews of the active photo for every Film Recipe when Recipes tab opens
    $: if (activeTab === 'recipes' && photoSrc && `${photoId}:${photoSrc}:${allPresets.length}` !== lastThumbPhotoKey) {
        lastThumbPhotoKey = `${photoId}:${photoSrc}:${allPresets.length}`;
        generateRecipeThumbnails(photoSrc, allPresets);
    }

    function generateRecipeThumbnails(src: string, presets: FilterPreset[]) {
        if (typeof document === 'undefined' || !src) return;
        const nonce = ++thumbGenNonce;
        const isBlobOrData = src.startsWith('blob:') || src.startsWith('data:');

        const renderFromImg = async (img: HTMLImageElement) => {
            if (nonce !== thumbGenNonce || img.naturalWidth === 0) return;
            try {
                const scale = Math.min(1, 160 / Math.max(1, img.naturalWidth, img.naturalHeight));
                const baseW = Math.max(1, Math.round(img.naturalWidth * scale));
                const baseH = Math.max(1, Math.round(img.naturalHeight * scale));
                const baseCanvas = document.createElement('canvas');
                baseCanvas.width = baseW;
                baseCanvas.height = baseH;
                const bCtx = baseCanvas.getContext('2d', { willReadFrequently: true });
                if (!bCtx) return;
                bCtx.drawImage(img, 0, 0, baseW, baseH);

                const outCanvas = document.createElement('canvas');
                const nextMap: Record<string, string> = {};
                for (const preset of presets) {
                    if (nonce !== thumbGenNonce) return;
                    const state = applyPresetCleanly(defaultAdjustments, preset.id, preset.adjustments, 100);
                    const rendered = renderBrowserDevelop(baseCanvas, state, true, 160);
                    outCanvas.width = rendered.width;
                    outCanvas.height = rendered.height;
                    const oCtx = outCanvas.getContext('2d');
                    if (oCtx) {
                        oCtx.putImageData(
                            new ImageData(new Uint8ClampedArray(rendered.rgba), rendered.width, rendered.height),
                            0,
                            0,
                        );
                        nextMap[preset.id] = outCanvas.toDataURL('image/jpeg', 0.82);
                        recipeThumbMap = { ...nextMap };
                    }
                    await new Promise((r) => setTimeout(r, 0));
                }
            } catch (err) {
                console.warn('Recipe thumbnail generation skipped:', err);
            }
        };

        const loadAttempt = (useCors: boolean) => {
            const img = new Image();
            if (useCors) img.crossOrigin = 'anonymous';
            img.onload = () => renderFromImg(img);
            img.onerror = () => {
                if (useCors && nonce === thumbGenNonce) {
                    loadAttempt(false);
                }
            };
            img.src = src;
        };

        loadAttempt(!isBlobOrData);
    }

    function toggleSection(id: string, e?: MouseEvent) {
        const opening = !openSections[id];
        openSections = { ...openSections, [id]: opening };
        if (id === 'lensBlur' && !opening && activeTool === 'lensblur') {
            dispatch('activateTool', 'adjust');
        }
        if (opening && e?.currentTarget instanceof HTMLElement) {
            const sectionEl = e.currentTarget.closest('section');
            if (sectionEl) {
                tick().then(() => {
                    sectionEl.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
                });
            }
        }
    }

    function applyRecipe(preset: FilterPreset) {
        presetAmount = 100;
        dispatch('previewState', null);
        const next = applyPresetCleanly(adjustments, preset.id, preset.adjustments, 100);
        dispatch('replaceState', next);
    }

    function previewRecipeHover(preset: FilterPreset) {
        const next = applyPresetCleanly(adjustments, preset.id, preset.adjustments, 100);
        dispatch('previewState', next);
    }

    function clearRecipeHover() {
        dispatch('previewState', null);
    }

    function handlePresetAmountInput(e: Event) {
        presetAmount = Number((e.currentTarget as HTMLInputElement).value);
        if (!activePresetObj) return;
        const next = applyPresetCleanly(adjustments, activePresetObj.id, activePresetObj.adjustments, presetAmount);
        dispatch('replaceState', next);
    }

    async function handleSaveCustomRecipe() {
        const name = await openPromptDialog({
            title: 'Save Custom Film Recipe',
            message: 'Store the current color, tone, and grain adjustments as a reusable recipe.',
            placeholder: 'e.g. Kyoto Warm Night',
            confirmLabel: 'Save Recipe',
        });
        if (!name) return;
        saveCustomPreset(name, adjustments);
        pushToast(`Saved "${name}" to Recipes`, 'success');
    }

    function openBatchSync() {
        dispatch('copySettings');
        batchSyncTargetIds.set($photos.map((p) => p.id));
        showBatchSyncModal.set(true);
    }

    function selectTab(id: SidebarTab) {
        activeTab = id;
        if (id === 'crop') dispatch('activateTool', 'crop');
        else if (id === 'masks') dispatch('activateTool', 'mask');
        else if (id === 'retouch') dispatch('activateTool', 'heal');
        else dispatch('activateTool', 'adjust');
    }

    function emit(key: keyof AdjustmentState, value: unknown) {
        dispatch('change', { key, value });
    }

    function scrub(key: keyof AdjustmentState, value: unknown) {
        dispatch('scrub', { key, value });
    }

    const TABS: Array<{ id: SidebarTab; label: string; icon: typeof SlidersHorizontal }> = [
        { id: 'develop', label: 'Adjust', icon: SlidersHorizontal },
        { id: 'recipes', label: 'Recipes', icon: Film },
        { id: 'crop', label: 'Crop', icon: Crop },
        { id: 'masks', label: 'Masks', icon: Layers },
        { id: 'retouch', label: 'Heal', icon: Bandage },
        { id: 'history', label: 'History', icon: History },
    ];

    $: activeTabIndex = Math.max(0, TABS.findIndex((t) => t.id === activeTab));
    $: tabTransform = computeSegmentedTabTransform(activeTabIndex, TABS.length);

    const CROP_RATIOS: Array<{ label: string; ratio: number | null }> = [
        { label: 'Free', ratio: null },
        { label: '1:1', ratio: 1 },
        { label: '4:5', ratio: 4 / 5 },
        { label: '3:2', ratio: 3 / 2 },
        { label: '16:9', ratio: 16 / 9 },
    ];
</script>

<aside
    class="flex h-[42vh] w-full shrink-0 flex-col overflow-hidden rounded-2xl border lg:h-full lg:w-[332px] lg:rounded-3xl"
    style="background: var(--bg-elevated); border-color: var(--border-subtle);"
>
    <!-- Histogram + Clean 6-Icon Segmented Inspector Switcher -->
    <div class="shrink-0 space-y-2.5 border-b p-3" style="border-color: var(--border-subtle);">
        <Histogram
            {histogram}
            hdrEnabled={adjustments.hdrEnabled}
            hdrMaxBoost={adjustments.hdrMaxBoost}
            {showShadowClipping}
            {showHighlightClipping}
            {hasShadowClip}
            {hasHighlightClip}
            on:toggleShadowClip
            on:toggleHighlightClip
        />

        <div
            class="relative grid grid-cols-6 rounded-2xl p-1"
            style="background: var(--bg-base);"
            role="tablist"
            aria-label="Darkroom Inspector Tabs"
        >
            <!-- Compositor-only sliding segmented capsule -->
            <div
                aria-hidden="true"
                data-darkroom-tab-indicator
                class="pointer-events-none absolute bottom-1 left-1 top-1 rounded-xl"
                style="width: calc((100% - 8px) / 6); transform: translate3d({tabTransform.translatePct}%, 0, 0); background: var(--accent-subtle); transition: transform 230ms var(--ease-spring);"
            />
            {#each TABS as tab (tab.id)}
                {@const active = activeTab === tab.id}
                <button
                    type="button"
                    role="tab"
                    aria-selected={active}
                    data-darkroom-tab={tab.id}
                    class="press-tactile relative z-10 flex flex-col items-center justify-center gap-0.5 rounded-xl py-1.5 text-[10px] font-medium"
                    style="color: {active ? 'var(--accent-text)' : 'var(--text-tertiary)'};"
                    on:click={() => selectTab(tab.id)}
                >
                    <svelte:component this={tab.icon} size={13} strokeWidth={active ? 2.1 : 1.7} />
                    <span>{tab.label}</span>
                </button>
            {/each}
        </div>
    </div>

    <!-- Scrollable Inspector Content -->
    <div class="flex-1 overflow-y-auto px-3 py-3">
        {#if activeTab === 'develop'}
            <div class="space-y-2.5">
                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('basic', e)}
                    >
                        <span>Light &amp; Color</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.basic ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.basic}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <BasicPanel
                                {adjustments}
                                {autoEnhancing}
                                on:change
                                on:scrub
                                on:autoEnhance
                            />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('curve', e)}
                    >
                        <span>Tone Curve</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.curve ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.curve}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <ToneCurvePanel {adjustments} histogramData={histogram} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('hsl', e)}
                    >
                        <span>Color Mixer · HSL</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.hsl ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.hsl}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <HSLPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('pointColor', e)}
                    >
                        <span>Point Color</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.pointColor ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.pointColor}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <PointColorPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('grading', e)}
                    >
                        <span>Color Grading</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.grading ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.grading}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <ColorGradingPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('lensBlur', e)}
                    >
                        <span>Lens Blur · Bokeh</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.lensBlur ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.lensBlur}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <LensBlurPanel
                                {adjustments}
                                focusPickerActive={activeTool === 'lensblur'}
                                on:change
                                on:scrub
                                on:activateFocusPicker={() =>
                                    dispatch('activateTool', activeTool === 'lensblur' ? 'adjust' : 'lensblur')
                                }
                            />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('effects', e)}
                    >
                        <span>Vignette &amp; Film Grain</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.effects ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.effects}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <EffectsPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('transform', e)}
                    >
                        <span>Upright &amp; Geometry</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.transform ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.transform}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <TransformPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('detail', e)}
                    >
                        <span>Detail &amp; Noise</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.detail ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.detail}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <DetailPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('optics', e)}
                    >
                        <span>Optics &amp; Defringe</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.optics ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.optics}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <LensPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>

                <section class="overflow-hidden rounded-2xl" style="background: var(--bg-surface);">
                    <button
                        type="button"
                        class="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-xs font-semibold transition-colors hover:opacity-90"
                        style="color: var(--text-primary);"
                        on:click={(e) => toggleSection('calibration', e)}
                    >
                        <span>Camera Calibration</span>
                        <span class="inline-flex transition-transform duration-200 {openSections.calibration ? 'rotate-90' : ''}">
                            <ChevronRight size={14} />
                        </span>
                    </button>
                    {#if openSections.calibration}
                        <div class="panel-reveal border-t px-3.5 pb-3.5 pt-2.5" style="border-color: var(--border-subtle);">
                            <CalibrationPanel {adjustments} on:change on:scrub />
                        </div>
                    {/if}
                </section>
            </div>

        {:else if activeTab === 'recipes'}
            <div class="space-y-4">
                <div class="flex items-center justify-between gap-1.5">
                    <span class="text-xs font-semibold" style="color: var(--text-secondary);">
                        Film Recipes
                    </span>
                    <div class="flex items-center gap-1.5">
                        <button
                            type="button"
                            class="flex items-center gap-1 rounded-full border px-2.5 py-1 text-[11px] font-medium whitespace-nowrap"
                            style="border-color: var(--border-subtle); color: var(--text-primary); background: var(--bg-surface);"
                            title="Export or import a scannable QR Recipe Card"
                            on:click={() => dispatch('openQrRecipeCard')}
                        >
                            <QrCode size={12} /> QR Card
                        </button>
                        <button
                            type="button"
                            class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium whitespace-nowrap"
                            style="background: var(--accent-subtle); color: var(--accent-text);"
                            on:click={handleSaveCustomRecipe}
                        >
                            <Plus size={12} /> Save
                        </button>
                    </div>
                </div>

                <!-- 3D .cube LUT Engine -->
                <div class="rounded-2xl p-3 space-y-2.5" style="background: var(--bg-surface);">
                    <div class="flex items-center justify-between gap-2">
                        <span class="text-[11px] font-semibold uppercase tracking-[0.08em]" style="color: var(--text-secondary);">
                            3D .cube LUTs
                        </span>
                        <button
                            type="button"
                            class="flex items-center gap-1 text-[11px] font-medium hover:underline"
                            style="color: var(--accent-text);"
                            on:click={() => cubeFileInput?.click()}
                        >
                            <Upload size={11} /> Import .cube
                        </button>
                        <input
                            bind:this={cubeFileInput}
                            type="file"
                            accept=".cube"
                            class="hidden"
                            on:change={handleImportCubeLut}
                        />
                    </div>
                    <div class="flex flex-wrap gap-1.5">
                        <button
                            type="button"
                            class="rounded-lg border px-2 py-1 text-[11px] font-medium"
                            style="background: {!adjustments.lutId ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {!adjustments.lutId ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                            on:click={() => dispatch('change', { lutId: null })}
                        >
                            None
                        </button>
                        {#each BUILT_IN_LUTS as lut (lut.id)}
                            <button
                                type="button"
                                class="rounded-lg border px-2 py-1 text-[11px] font-medium"
                                style="background: {adjustments.lutId === lut.id ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {adjustments.lutId === lut.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                                title={lut.description}
                                on:click={() => dispatch('change', { lutId: lut.id, lutStrength: adjustments.lutStrength ?? 100 })}
                            >
                                {lut.name}
                            </button>
                        {/each}
                        {#each customLuts as clut (clut.id)}
                            <button
                                type="button"
                                class="rounded-lg border px-2 py-1 text-[11px] font-medium"
                                style="background: {adjustments.lutId === clut.id ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {adjustments.lutId === clut.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                                on:click={() => dispatch('change', { lutId: clut.id, lutStrength: adjustments.lutStrength ?? 100 })}
                            >
                                {clut.title} ({clut.size}³)
                            </button>
                        {/each}
                    </div>
                    {#if adjustments.lutId}
                        <div>
                            <div class="mb-1 flex items-center justify-between text-[11px]">
                                <span style="color: var(--text-tertiary);">LUT Strength</span>
                                <span class="font-mono-tech tabular-nums" style="color: var(--accent-text);">{Math.round(adjustments.lutStrength ?? 100)}%</span>
                            </div>
                            <input
                                type="range"
                                min="0"
                                max="100"
                                value={adjustments.lutStrength ?? 100}
                                class="studio-range"
                                on:input={(e) => scrub('lutStrength', Number(e.currentTarget.value))}
                                on:change={(e) => emit('lutStrength', Number(e.currentTarget.value))}
                            />
                        </div>
                    {/if}
                </div>

                <!-- Print Soft Proofing Quick Check -->
                <div class="rounded-2xl p-3 space-y-2" style="background: var(--bg-surface);">
                    <div class="flex items-center justify-between">
                        <span class="text-[11px] font-semibold uppercase tracking-[0.08em]" style="color: var(--text-secondary);">
                            Print Soft Proof
                        </span>
                        {#if adjustments.softProofProfile && adjustments.softProofProfile !== 'off'}
                            <button
                                type="button"
                                class="text-[10.5px] font-medium px-2 py-0.5 rounded-md"
                                style="background: {adjustments.showGamutWarning ? 'rgba(236, 72, 153, 0.2)' : 'var(--bg-elevated)'}; color: {adjustments.showGamutWarning ? '#f472b6' : 'var(--text-secondary)'};"
                                on:click={() => emit('showGamutWarning', !adjustments.showGamutWarning)}
                            >
                                {adjustments.showGamutWarning ? 'Gamut Overlay ON' : 'Check Gamut'}
                            </button>
                        {/if}
                    </div>
                    <div class="flex flex-wrap gap-1.5">
                        {#each SOFT_PROOF_PROFILES as prof (prof.id)}
                            <button
                                type="button"
                                class="rounded-lg border px-2 py-1 text-[10.5px] font-medium"
                                style="background: {(adjustments.softProofProfile ?? 'off') === prof.id ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {(adjustments.softProofProfile ?? 'off') === prof.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                                title={prof.description}
                                on:click={() => emit('softProofProfile', prof.id)}
                            >
                                {prof.shortName}
                            </button>
                        {/each}
                    </div>
                </div>

                {#if activePresetObj}
                    <div class="rounded-2xl p-3" style="background: var(--bg-surface);">
                        <div class="mb-1.5 flex items-center justify-between text-xs">
                            <span class="font-medium" style="color: var(--text-primary);">{activePresetObj.name}</span>
                            <span class="font-mono-tech text-[11px]" style="color: var(--accent-text);">{presetAmount}%</span>
                        </div>
                        <input
                            type="range"
                            min="0"
                            max="200"
                            value={presetAmount}
                            class="studio-range"
                            on:input={handlePresetAmountInput}
                        />
                    </div>
                {/if}

                <div class="grid grid-cols-2 gap-2" role="list" on:mouseleave={clearRecipeHover}>
                    {#each allPresets as preset (preset.id)}
                        {@const isActive = adjustments.activePresetId === preset.id}
                        {@const thumbUrl = recipeThumbMap[preset.id]}
                        <div
                            class="group relative flex flex-col overflow-hidden rounded-2xl transition-all"
                            style="background: {isActive ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; box-shadow: {isActive ? 'inset 0 0 0 1.5px var(--accent)' : 'none'};"
                        >
                            <button
                                type="button"
                                data-recipe-card={preset.id}
                                class="flex flex-col text-left"
                                on:mouseenter={() => previewRecipeHover(preset)}
                                on:focus={() => previewRecipeHover(preset)}
                                on:blur={clearRecipeHover}
                                on:click={() => applyRecipe(preset)}
                            >
                                <!-- Live Mini Photo Preview Swatch -->
                                <div class="relative aspect-[16/10] w-full overflow-hidden bg-black/20">
                                    {#if thumbUrl}
                                        <img
                                            src={thumbUrl}
                                            alt="{preset.name} preview"
                                            class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                                        />
                                    {:else}
                                        <div
                                            class="h-full w-full"
                                            style="background: linear-gradient(135deg, {preset.swatch[0]}, {preset.swatch[1]} 55%, {preset.swatch[2]});"
                                        />
                                    {/if}
                                    <span
                                        class="font-mono-tech absolute right-1.5 top-1.5 rounded-full bg-black/60 px-1.5 py-0.5 text-[9px] font-semibold text-white backdrop-blur-sm"
                                    >
                                        {preset.stockCode || 'LUT'}
                                    </span>
                                </div>
                                <div class="px-2.5 py-2">
                                    <div class="flex items-center justify-between gap-1">
                                        <span class="truncate text-[11.5px] font-semibold" style="color: var(--text-primary);">
                                            {preset.name}
                                        </span>
                                    </div>
                                    <div class="mt-0.5 flex items-center justify-between">
                                        <span class="text-[10px] capitalize" style="color: var(--text-tertiary);">
                                            {preset.category}
                                        </span>
                                        <div class="flex items-center gap-0.5">
                                            {#each preset.swatch as hex}
                                                <span class="h-2 w-2 rounded-full" style="background: {hex};" />
                                            {/each}
                                        </div>
                                    </div>
                                </div>
                            </button>
                            {#if preset.category === 'custom'}
                                <button
                                    type="button"
                                    class="absolute left-1.5 top-1.5 rounded-full bg-black/60 p-1 opacity-0 transition-opacity group-hover:opacity-100"
                                    style="color: #FCA5A5;"
                                    aria-label="Delete custom recipe"
                                    on:click={() => deleteCustomPreset(preset.id)}
                                >
                                    <Trash2 size={11} />
                                </button>
                            {/if}
                        </div>
                    {/each}
                </div>
            </div>

        {:else if activeTab === 'crop'}
            <div class="space-y-4">
                <div class="rounded-2xl p-3.5 space-y-3" style="background: var(--bg-surface);">
                    <p class="text-xs font-semibold" style="color: var(--text-primary);">Aspect Ratio</p>
                    <div class="grid grid-cols-3 gap-1.5">
                        {#each CROP_RATIOS as ar (ar.label)}
                            <button
                                type="button"
                                class="rounded-xl py-2 text-xs font-medium transition-colors hover:opacity-90"
                                style="background: var(--bg-elevated); color: var(--text-primary);"
                                on:click={() => dispatch('applyCropRatio', ar.ratio)}
                            >
                                {ar.label}
                            </button>
                        {/each}
                    </div>
                </div>

                <div class="rounded-2xl p-3.5 space-y-2.5" style="background: var(--bg-surface);">
                    <p class="text-xs font-semibold" style="color: var(--text-primary);">Orientation</p>
                    <SliderRow
                        label="Straighten"
                        value={adjustments.cropRotation}
                        min={-45}
                        max={45}
                        step={0.5}
                        defaultValue={0}
                        unit="°"
                        on:scrub={(e) => scrub('cropRotation', e.detail)}
                        on:change={(e) => emit('cropRotation', e.detail)}
                    />
                    <div class="grid grid-cols-3 gap-1.5 pt-1">
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1 rounded-xl py-2 text-xs font-medium"
                            style="background: var(--bg-elevated); color: var(--text-primary);"
                            on:click={() => {
                                const raw = ((adjustments.cropRotation || 0) + 90) % 360;
                                const normalized = raw > 180 ? raw - 360 : raw;
                                emit('cropRotation', normalized);
                            }}
                        >
                            <RotateCw size={13} /> 90°
                        </button>
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1 rounded-xl py-2 text-xs font-medium"
                            style="background: {adjustments.flipH ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; color: {adjustments.flipH ? 'var(--accent-text)' : 'var(--text-primary)'};"
                            on:click={() => emit('flipH', !adjustments.flipH)}
                        >
                            <FlipHorizontal2 size={13} /> Flip H
                        </button>
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1 rounded-xl py-2 text-xs font-medium"
                            style="background: {adjustments.flipV ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; color: {adjustments.flipV ? 'var(--accent-text)' : 'var(--text-primary)'};"
                            on:click={() => emit('flipV', !adjustments.flipV)}
                        >
                            <FlipVertical2 size={13} /> Flip V
                        </button>
                    </div>
                </div>

                <button
                    type="button"
                    class="flex w-full items-center justify-center gap-1.5 rounded-full py-2.5 text-xs font-semibold"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => dispatch('commitCrop')}
                >
                    <Check size={14} /> Apply Crop
                </button>
            </div>

        {:else if activeTab === 'masks'}
            <MaskingPanel
                {adjustments}
                {selectedMaskId}
                {showMaskOverlay}
                bind:brushSize={maskBrushSize}
                bind:brushFeather={maskBrushFeather}
                on:change
                on:scrub
                on:selectMask
                on:toggleMaskOverlay
            />

        {:else if activeTab === 'retouch'}
            <HealPanel
                {adjustments}
                active={activeTool === 'heal'}
                bind:healMode
                bind:brushSize={healSize}
                bind:brushFeather={healFeather}
                bind:brushOpacity={healOpacity}
                on:change
                on:activateHealTool={() =>
                    dispatch('activateTool', activeTool === 'heal' ? 'adjust' : 'heal')
                }
            />

        {:else if activeTab === 'history'}
            <div class="space-y-4">
                <!-- Virtual Copies (Independent Non-Destructive Variants) -->
                <div class="rounded-2xl p-3 space-y-2.5" style="background: var(--bg-surface);">
                    <div class="flex items-center justify-between">
                        <span class="flex items-center gap-1.5 text-xs font-semibold" style="color: var(--text-primary);">
                            <GitBranch size={13} style="color: var(--accent);" />
                            Virtual Copies
                        </span>
                        <button
                            type="button"
                            class="flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium"
                            style="background: var(--accent-subtle); color: var(--accent-text);"
                            on:click={handleCreateVirtualCopy}
                        >
                            <Plus size={11} /> New Copy
                        </button>
                    </div>
                    <div class="space-y-1">
                        <button
                            type="button"
                            class="flex w-full items-center justify-between rounded-xl px-2.5 py-2 text-left text-xs transition-colors"
                            style="background: {activeVirtualCopyId === 'master' ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; color: var(--text-primary);"
                            on:click={() => dispatch('selectVirtualCopy', 'master')}
                        >
                            <span class="font-medium">Master Original</span>
                            <span class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">
                                {activeVirtualCopyId === 'master' ? 'ACTIVE' : 'BASE'}
                            </span>
                        </button>
                        {#each virtualCopies as vc (vc.id)}
                            <div
                                class="flex items-center justify-between gap-1 rounded-xl px-2.5 py-1.5 text-xs"
                                style="background: {activeVirtualCopyId === vc.id ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; color: var(--text-primary);"
                            >
                                <button
                                    type="button"
                                    class="min-w-0 flex-1 truncate text-left font-medium"
                                    on:click={() => dispatch('selectVirtualCopy', vc.id)}
                                >
                                    {vc.name}
                                </button>
                                <button
                                    type="button"
                                    class="rounded-md p-1 opacity-60 hover:opacity-100"
                                    style="color: var(--text-tertiary);"
                                    aria-label={`Delete virtual copy ${vc.name}`}
                                    on:click={() => dispatch('deleteVirtualCopy', vc.id)}
                                >
                                    <Trash2 size={11} />
                                </button>
                            </div>
                        {/each}
                    </div>
                </div>

                <SnapshotPanel
                    {adjustments}
                    expanded={true}
                    on:restore={(e) => dispatch('replaceState', e.detail)}
                />
                <div class="border-t pt-3" style="border-color: var(--border-subtle);">
                    <HistoryPanel
                        expanded={true}
                        on:restore={(e) => {
                            if (e.detail && 'exposure' in e.detail) {
                                dispatch('replaceState', e.detail);
                            } else {
                                dispatch('resetAll');
                            }
                        }}
                    />
                </div>
            </div>
        {/if}
    </div>

    <!-- Clean Rounded Bottom Clipboard & Reset Bar -->
    <footer
        class="flex shrink-0 items-center justify-between gap-1.5 border-t px-3.5 py-2.5"
        style="border-color: var(--border-subtle); background: var(--bg-elevated);"
    >
        <div class="flex items-center gap-1">
            <button
                type="button"
                class="flex items-center gap-1 rounded-full px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors hover:opacity-90"
                style="background: var(--bg-surface); color: var(--text-primary);"
                title="Copy Edits"
                on:click={() => dispatch('copySettings')}
            >
                <Copy size={11} />
                Copy
            </button>
            <button
                type="button"
                disabled={!$developClipboard}
                class="flex items-center gap-1 rounded-full px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap disabled:opacity-35"
                style="background: var(--bg-surface); color: var(--text-primary);"
                title="Paste Edits"
                on:click={() => dispatch('pasteSettings')}
            >
                <ClipboardPaste size={11} />
                Paste
            </button>
            <button
                type="button"
                class="flex items-center gap-1 rounded-full px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap"
                style="background: var(--accent-subtle); color: var(--accent-text);"
                title="Batch Sync Edits"
                on:click={openBatchSync}
            >
                <Share2 size={11} />
                Sync
            </button>
        </div>

        <button
            type="button"
            class="flex items-center gap-1 rounded-full px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap hover:underline"
            style="color: var(--text-tertiary);"
            on:click={() => dispatch('resetAll')}
        >
            <RotateCcw size={11} />
            Reset
        </button>
    </footer>
</aside>
