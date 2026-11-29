<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import {
        photos,
        invokeCommand,
        convertFileSource,
        copyDevelopSettings,
        developClipboard,
        setEditedPreview,
        editedPreviewCache,
        pushToast,
        type Photo,
    } from '../lib/store';
    import { getCuratedRecord } from '../lib/tauriMock';
    import {
        defaultAdjustments,
        cloneAdjustments,
        type AdjustmentState,
        type MaskLayer,
    } from '../lib/editing/adjustments';
    import {
        applyDevelopSettings,
        isDevelopSettings,
        toDevelopSettings,
    } from '../lib/editing/developSettings';
    import {
        loadEditorSource,
        unloadEditorSource,
        processImage,
        autoEnhance,
        exportImage,
        writeXmpSidecar,
        type HistogramData,
        type ExportImageOptions,
    } from '../lib/editing/imageProcessor';
    import {
        initHistory,
        pushHistory,
        undoHistory,
        redoHistory,
        canUndo,
        canRedo,
        clearHistory,
    } from '../lib/editor/historyStore';

    import EditingSidebar from '../lib/editing/EditingSidebar.svelte';
    import CropOverlay from '../lib/editing/CropOverlay.svelte';
    import MaskingOverlay from '../lib/editing/MaskingOverlay.svelte';
    import ExportDialog from '../lib/editing/ExportDialog.svelte';

    import {
        ArrowLeft,
        Undo2,
        Redo2,
        SplitSquareHorizontal,
        Save,
        Download,
        Frame,
        Eye,
        Check,
    } from 'lucide-svelte';

    export let photo: Photo;

    const dispatch = createEventDispatcher<{
        close: void;
        selectPhoto: Photo;
        openAtelier: Photo;
    }>();

    type EditorTool = 'adjust' | 'crop' | 'mask' | 'heal' | 'lensblur';

    let adjustments: AdjustmentState = cloneAdjustments(defaultAdjustments);
    let histogram: HistogramData | null = null;
    let activeTool: EditorTool = 'adjust';
    let selectedMaskId: string | null = null;

    let healMode: 'heal' | 'clone' = 'heal';
    let healSize = 3;
    let healFeather = 55;
    let healOpacity = 100;

    let isLoading = true;
    let autoEnhancing = false;
    let isSaving = false;
    let isExporting = false;
    let showExportDialog = false;

    let compareMode: 'off' | 'original' | 'split' = 'off';
    let splitPct = 50;
    let draggingSplit = false;

    let canvasEl: HTMLCanvasElement;
    let origCanvasEl: HTMLCanvasElement;
    let currentPhotoId = -1;
    let paintingBrush = false;
    let maskScrubRaf = 0;

    $: rec = getCuratedRecord(photo.id);
    $: if (photo && photo.id !== currentPhotoId) {
        currentPhotoId = photo.id;
        initForPhoto(photo);
    }

    async function initForPhoto(target: Photo) {
        isLoading = true;
        compareMode = 'off';
        activeTool = 'adjust';
        selectedMaskId = null;
        clearHistory();

        try {
            await loadEditorSource(target.path);

            let initial = cloneAdjustments(defaultAdjustments);
            try {
                const raw = await invokeCommand<string | null>('load_edit_params', { photoId: target.id });
                if (raw) {
                    const parsed = JSON.parse(raw);
                    if (isDevelopSettings(parsed)) {
                        initial = applyDevelopSettings(parsed);
                    }
                }
            } catch {
                // Fresh start
            }

            adjustments = initial;
            initHistory(initial);

            await renderOriginalCanvas(target.path);
            await runDevelopRender(false);
        } catch (err) {
            console.error('Failed to open photo in Darkroom:', err);
            pushToast('Could not initialize Darkroom source', 'error');
        } finally {
            isLoading = false;
        }
    }

    async function renderOriginalCanvas(path: string) {
        const res = await processImage(path, cloneAdjustments(defaultAdjustments), false, 1600, {
            draft: false,
            applyCrop: false,
        });
        if (res.imageData && origCanvasEl) {
            origCanvasEl.width = res.imageData.width;
            origCanvasEl.height = res.imageData.height;
            const ctx = origCanvasEl.getContext('2d');
            ctx?.putImageData(res.imageData, 0, 0);
        }
    }

    async function runDevelopRender(draft = false) {
        if (!photo || !canvasEl) return;
        const applyCrop = activeTool !== 'crop';
        const res = await processImage(photo.path, adjustments, draft, draft ? 900 : 1600, {
            draft,
            applyCrop,
        });
        if (!res.imageData) return;

        if (canvasEl.width !== res.imageData.width || canvasEl.height !== res.imageData.height) {
            canvasEl.width = res.imageData.width;
            canvasEl.height = res.imageData.height;
        }
        const ctx = canvasEl.getContext('2d');
        if (ctx) {
            ctx.putImageData(res.imageData, 0, 0);
        }
        if (res.histogram) {
            histogram = res.histogram;
        }
    }

    type AdjustmentPatchEvent = { key: keyof AdjustmentState; value: unknown } | Partial<AdjustmentState>;

    function applyPatch(detail: AdjustmentPatchEvent): { next: AdjustmentState; label: string } {
        if ('key' in detail && 'value' in detail && typeof detail.key === 'string') {
            return {
                next: { ...adjustments, [detail.key]: detail.value },
                label: `Adjust ${detail.key}`,
            };
        }
        const keys = Object.keys(detail);
        return {
            next: { ...adjustments, ...(detail as Partial<AdjustmentState>) },
            label: keys.length === 1 ? `Adjust ${keys[0]}` : 'Adjust Color & Tone',
        };
    }

    function handleScrub(e: CustomEvent<AdjustmentPatchEvent>) {
        adjustments = applyPatch(e.detail).next;
        runDevelopRender(true);
    }

    function handleChange(e: CustomEvent<AdjustmentPatchEvent>) {
        const { next, label } = applyPatch(e.detail);
        adjustments = next;
        pushHistory(adjustments, label);
        runDevelopRender(false);
    }

    function handleReplaceState(e: CustomEvent<AdjustmentState>) {
        adjustments = cloneAdjustments(e.detail);
        pushHistory(adjustments, 'Apply Recipe');
        runDevelopRender(false);
    }

    function handleMaskOverlayScrub(e: CustomEvent<MaskLayer[]>) {
        adjustments = { ...adjustments, masks: e.detail };
        if (!maskScrubRaf) {
            maskScrubRaf = requestAnimationFrame(() => {
                maskScrubRaf = 0;
                runDevelopRender(true);
            });
        }
    }

    function handleMaskOverlayEnd(e: CustomEvent<MaskLayer[]>) {
        adjustments = { ...adjustments, masks: e.detail };
        pushHistory(adjustments, 'Adjust Mask');
        runDevelopRender(false);
    }

    async function handleAutoEnhance() {
        autoEnhancing = true;
        try {
            const patch = await autoEnhance(photo.path, adjustments);
            if (patch) {
                adjustments = { ...adjustments, ...patch };
                pushHistory(adjustments, 'Auto Tone');
                await runDevelopRender(false);
                pushToast('Applied Auto Tone & White Balance', 'success');
            }
        } finally {
            autoEnhancing = false;
        }
    }

    function handleUndo() {
        const prev = undoHistory();
        if (prev) {
            adjustments = cloneAdjustments(prev);
            runDevelopRender(false);
        }
    }

    function handleRedo() {
        const next = redoHistory();
        if (next) {
            adjustments = cloneAdjustments(next);
            runDevelopRender(false);
        }
    }

    function handleResetAll() {
        adjustments = cloneAdjustments(defaultAdjustments);
        pushHistory(adjustments, 'Reset All');
        runDevelopRender(false);
        pushToast('Reset all edits', 'info');
    }

    function handleCopySettings() {
        copyDevelopSettings(photo.id, rec?.title || photo.filename, adjustments);
    }

    function handlePasteSettings() {
        if (!$developClipboard) return;
        adjustments = cloneAdjustments($developClipboard.settings);
        pushHistory(adjustments, `Paste from ${$developClipboard.sourceFilename}`);
        runDevelopRender(false);
        pushToast(`Pasted edits from ${$developClipboard.sourceFilename}`, 'success');
    }

    async function handleSaveEdits() {
        isSaving = true;
        try {
            await invokeCommand('save_edit_params', {
                photoId: photo.id,
                paramsJson: JSON.stringify(toDevelopSettings(adjustments)),
            });
            if (canvasEl && canvasEl.width > 0) {
                setEditedPreview(photo.id, canvasEl.toDataURL('image/jpeg', 0.9));
            }
            pushToast('Saved edits', 'success');
        } catch (err) {
            console.error(err);
            pushToast('Failed to save edits', 'error');
        } finally {
            isSaving = false;
        }
    }

    async function handleExport(e: CustomEvent<ExportImageOptions>) {
        isExporting = true;
        try {
            const ext = e.detail.format === 'jpeg' ? 'jpg' : e.detail.format;
            const stem = photo.filename.replace(/\.[^.]+$/, '');
            await exportImage(photo.path, adjustments, e.detail, `${stem}_galleria_01.${ext}`);
            showExportDialog = false;
            pushToast(`Exported ${e.detail.format.toUpperCase()}`, 'success');
        } catch (err) {
            console.error(err);
            pushToast('Export failed', 'error');
        } finally {
            isExporting = false;
        }
    }

    async function handleExportXmp() {
        await writeXmpSidecar(photo.path, adjustments);
        pushToast('Exported XMP sidecar', 'success');
    }

    function handleSendToAtelier() {
        if (canvasEl && canvasEl.width > 0) {
            setEditedPreview(photo.id, canvasEl.toDataURL('image/jpeg', 0.92));
        }
        showExportDialog = false;
        dispatch('openAtelier', photo);
    }

    function setTool(tool: EditorTool) {
        const prev = activeTool;
        activeTool = tool;
        if (prev === 'crop' || tool === 'crop') {
            runDevelopRender(false);
        }
    }

    function applyCropRatio(ratio: number | null) {
        if (!canvasEl) return;
        if (!ratio) {
            adjustments = { ...adjustments, cropX: 0, cropY: 0, cropWidth: 1, cropHeight: 1 };
            return;
        }
        const imgRatio = (canvasEl.width || 1) / Math.max(1, canvasEl.height || 1);
        let w = 0.85;
        let h = (w * imgRatio) / ratio;
        if (h > 0.9) {
            h = 0.9;
            w = (h * ratio) / imgRatio;
        }
        w = Math.min(1, w);
        h = Math.min(1, h);
        adjustments = {
            ...adjustments,
            cropX: (1 - w) / 2,
            cropY: (1 - h) / 2,
            cropWidth: w,
            cropHeight: h,
        };
    }

    function commitCrop() {
        pushHistory(adjustments, 'Apply Crop');
        setTool('adjust');
    }

    function getCanvasNormCoords(e: PointerEvent): { x: number; y: number } | null {
        if (!canvasEl) return null;
        const rect = canvasEl.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) return null;
        return {
            x: Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)),
            y: Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height)),
        };
    }

    function handleCanvasPointerDown(e: PointerEvent) {
        const pt = getCanvasNormCoords(e);
        if (!pt) return;

        if (activeTool === 'lensblur') {
            adjustments = {
                ...adjustments,
                lensBlurEnabled: true,
                lensBlurAiFocus: false,
                lensBlurFocusX: pt.x,
                lensBlurFocusY: pt.y,
            };
            pushHistory(adjustments, 'Set Bokeh Focus');
            runDevelopRender(false);
            return;
        }

        if (activeTool === 'heal') {
            const spot = {
                id: `spot-${Date.now()}`,
                mode: healMode,
                x: pt.x,
                y: pt.y,
                srcX: Math.min(0.96, pt.x + 0.055),
                srcY: Math.max(0.04, pt.y - 0.03),
                radius: healSize / 100,
                feather: healFeather,
                opacity: healOpacity,
            };
            adjustments = { ...adjustments, spots: [...adjustments.spots, spot] };
            pushHistory(adjustments, `${healMode === 'heal' ? 'Heal' : 'Clone'} Spot`);
            runDevelopRender(false);
            return;
        }

        if (activeTool === 'mask' && selectedMaskId) {
            const m = adjustments.masks.find((x) => x.id === selectedMaskId);
            if (m?.type === 'brush') {
                paintingBrush = true;
                const stroke = {
                    points: [pt],
                    size: 0.075,
                    feather: 50,
                    flow: 75,
                    density: 100,
                    erase: e.altKey,
                };
                const updated = adjustments.masks.map((mask) =>
                    mask.id === m.id ? { ...mask, strokes: [...(mask.strokes ?? []), stroke] } : mask,
                );
                adjustments = { ...adjustments, masks: updated };
                runDevelopRender(true);
            }
        }
    }

    function handleCanvasPointerMove(e: PointerEvent) {
        if (draggingSplit && canvasEl) {
            const rect = canvasEl.getBoundingClientRect();
            splitPct = Math.max(4, Math.min(96, ((e.clientX - rect.left) / rect.width) * 100));
            return;
        }

        if (paintingBrush && selectedMaskId) {
            const pt = getCanvasNormCoords(e);
            if (!pt) return;
            const updated = adjustments.masks.map((mask) => {
                if (mask.id !== selectedMaskId || !mask.strokes?.length) return mask;
                const strokes = [...mask.strokes];
                const last = { ...strokes[strokes.length - 1], points: [...strokes[strokes.length - 1].points, pt] };
                strokes[strokes.length - 1] = last;
                return { ...mask, strokes };
            });
            adjustments = { ...adjustments, masks: updated };
            runDevelopRender(true);
        }
    }

    function handleCanvasPointerUp() {
        if (draggingSplit) draggingSplit = false;
        if (paintingBrush) {
            paintingBrush = false;
            pushHistory(adjustments, 'Brush Mask Stroke');
            runDevelopRender(false);
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
            e.preventDefault();
            if (e.shiftKey) handleRedo();
            else handleUndo();
        } else if (e.key === '\\') {
            e.preventDefault();
            compareMode = compareMode === 'original' ? 'off' : 'original';
        } else if (e.key.toLowerCase() === 'y' && !e.metaKey && !e.ctrlKey) {
            e.preventDefault();
            compareMode = compareMode === 'split' ? 'off' : 'split';
        } else if (e.key === 'Escape' && activeTool !== 'adjust') {
            setTool('adjust');
        }
    }

    onMount(() => {
        window.addEventListener('keydown', handleKeydown);
        window.addEventListener('pointermove', handleCanvasPointerMove);
        window.addEventListener('pointerup', handleCanvasPointerUp);
    });

    onDestroy(() => {
        window.removeEventListener('keydown', handleKeydown);
        window.removeEventListener('pointermove', handleCanvasPointerMove);
        window.removeEventListener('pointerup', handleCanvasPointerUp);
        if (maskScrubRaf) cancelAnimationFrame(maskScrubRaf);
        unloadEditorSource();
    });
</script>

<!-- Dedicated Neutral Darkroom Surface (Apple Photos Edit aesthetic — single ultra-clean header) -->
<div class="darkroom-surface flex h-full flex-col overflow-hidden" style="background: var(--bg-base); color: var(--text-primary);">
    <!-- Single Minimalist Top Bar (Zero Duplicate Tools!) -->
    <header class="flex h-14 shrink-0 items-center justify-between gap-4 px-5">
        <!-- Left: Circular Back + Quiet Title -->
        <div class="flex min-w-0 items-center gap-3">
            <button
                type="button"
                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full transition-colors hover:opacity-90"
                style="background: var(--bg-surface); color: var(--text-primary);"
                aria-label="Back to Photos"
                title="Back to Photos"
                on:click={() => dispatch('close')}
            >
                <ArrowLeft size={16} />
            </button>
            <div class="min-w-0">
                <p class="truncate text-[13.5px] font-semibold leading-tight" style="color: var(--text-primary);">
                    {rec?.title || photo.filename}
                </p>
                <p class="truncate text-[11px]" style="color: var(--text-tertiary);">
                    {rec ? `${rec.camera} · ${rec.focalLength} ${rec.aperture}` : photo.filename}
                </p>
            </div>
        </div>

        <!-- Center: Quiet Floating Compare & Undo Pill -->
        <div
            class="flex items-center gap-1 rounded-full p-1"
            style="background: var(--bg-elevated); border: 1px solid var(--border-subtle);"
        >
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap transition-colors"
                style="background: {compareMode === 'original' ? 'var(--accent-subtle)' : 'transparent'}; color: {compareMode === 'original' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                title="Show Original (\)"
                on:click={() => (compareMode = compareMode === 'original' ? 'off' : 'original')}
            >
                <Eye size={13} />
                Original
            </button>
            <button
                type="button"
                data-split-curtain
                class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap transition-colors"
                style="background: {compareMode === 'split' ? 'var(--accent-subtle)' : 'transparent'}; color: {compareMode === 'split' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                title="Split Before / After (Y)"
                on:click={() => (compareMode = compareMode === 'split' ? 'off' : 'split')}
            >
                <SplitSquareHorizontal size={13} />
                Split
            </button>
            <span class="mx-0.5 h-3.5 w-px" style="background: var(--border-subtle);" />
            <button
                type="button"
                disabled={!$canUndo}
                class="flex h-7 w-7 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-white/5"
                style="color: var(--text-secondary);"
                title="Undo (Ctrl+Z)"
                aria-label="Undo"
                on:click={handleUndo}
            >
                <Undo2 size={14} />
            </button>
            <button
                type="button"
                disabled={!$canRedo}
                class="flex h-7 w-7 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-white/5"
                style="color: var(--text-secondary);"
                title="Redo (Ctrl+Shift+Z)"
                aria-label="Redo"
                on:click={handleRedo}
            >
                <Redo2 size={14} />
            </button>
        </div>

        <!-- Right: Frame, Save, Primary Pill Export -->
        <div class="flex shrink-0 items-center gap-2">
            <button
                type="button"
                class="hidden items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium whitespace-nowrap transition-colors hover:opacity-90 lg:flex"
                style="background: var(--bg-surface); color: var(--text-primary);"
                on:click={handleSendToAtelier}
            >
                <Frame size={13} />
                Frame
            </button>
            <button
                type="button"
                disabled={isSaving}
                class="flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium whitespace-nowrap transition-colors hover:opacity-90"
                style="background: var(--bg-surface); color: var(--text-primary);"
                on:click={handleSaveEdits}
            >
                <Save size={13} />
                {isSaving ? 'Saving…' : 'Save'}
            </button>
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                style="background: var(--accent); color: var(--accent-on);"
                on:click={() => (showExportDialog = true)}
            >
                <Download size={13} />
                Export
            </button>
        </div>
    </header>

    <!-- Main Studio Body: Canvas + Filmstrip on Left, Floating Rounded Inspector on Right -->
    <div class="flex min-h-0 flex-1 gap-3 overflow-hidden px-4 pb-3">
        <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
            <!-- Canvas Stage -->
            <div class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden p-4">
                <div class="relative inline-flex max-h-full max-w-full items-center justify-center">
                    <canvas
                        bind:this={canvasEl}
                        data-darkroom-canvas
                        on:pointerdown={handleCanvasPointerDown}
                        class="block max-h-[calc(100vh-174px)] max-w-full rounded-xl shadow-[0_24px_64px_rgba(0,0,0,0.65)]"
                        style="cursor: {activeTool === 'heal' || activeTool === 'lensblur' ? 'crosshair' : activeTool === 'mask' ? 'default' : 'default'}; opacity: {compareMode === 'original' ? 0 : 1};"
                    />

                    <!-- Original Overlay for Original / Split Curtain -->
                    <canvas
                        bind:this={origCanvasEl}
                        class="pointer-events-none absolute inset-0 h-full w-full rounded-xl object-contain"
                        style="opacity: {compareMode === 'off' ? 0 : 1}; clip-path: {compareMode === 'split' ? `inset(0 ${100 - splitPct}% 0 0)` : 'none'};"
                    />

                    <!-- Draggable Split-Curtain Handle -->
                    {#if compareMode === 'split'}
                        <div
                            class="absolute inset-y-0 z-20 flex -translate-x-1/2 cursor-ew-resize items-center"
                            style="left: {splitPct}%;"
                            on:pointerdown|stopPropagation={() => (draggingSplit = true)}
                        >
                            <div class="h-full w-[2px] bg-white shadow-[0_0_8px_rgba(0,0,0,0.75)]" />
                            <div class="absolute left-1/2 top-1/2 flex h-8 w-8 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-white/80 bg-black/75 text-white shadow-lg backdrop-blur-md">
                                <SplitSquareHorizontal size={14} />
                            </div>
                        </div>
                        <span class="pointer-events-none absolute left-3 top-3 z-20 rounded-full bg-black/65 px-2.5 py-0.5 text-[10.5px] font-medium text-white backdrop-blur-md">
                            Before
                        </span>
                        <span class="pointer-events-none absolute right-3 top-3 z-20 rounded-full bg-black/65 px-2.5 py-0.5 text-[10.5px] font-medium text-white backdrop-blur-md">
                            After
                        </span>
                    {:else if compareMode === 'original'}
                        <span class="pointer-events-none absolute left-3 top-3 z-20 rounded-full bg-black/65 px-2.5 py-0.5 text-[10.5px] font-medium text-white backdrop-blur-md">
                            Original
                        </span>
                    {/if}

                    <!-- Bokeh Focus Crosshair -->
                    {#if activeTool === 'lensblur' && adjustments.lensBlurEnabled}
                        <div
                            class="pointer-events-none absolute z-20 h-9 w-9 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 shadow-lg"
                            style="left: {adjustments.lensBlurFocusX * 100}%; top: {adjustments.lensBlurFocusY * 100}%; border-color: var(--accent);"
                        >
                            <div
                                class="absolute left-1/2 top-1/2 h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full"
                                style="background: var(--accent);"
                            />
                        </div>
                    {/if}

                    <!-- Heal Spot Rings -->
                    {#if activeTool === 'heal'}
                        {#each adjustments.spots as sp (sp.id)}
                            <div
                                class="pointer-events-none absolute z-20 -translate-x-1/2 -translate-y-1/2 rounded-full border border-dashed"
                                style="left: {sp.x * 100}%; top: {sp.y * 100}%; width: {Math.max(16, sp.radius * 420)}px; height: {Math.max(16, sp.radius * 420)}px; border-color: var(--accent);"
                            />
                        {/each}
                    {/if}

                    <!-- Interactive Crop Overlay -->
                    {#if activeTool === 'crop' && canvasEl}
                        <CropOverlay
                            bind:cropX={adjustments.cropX}
                            bind:cropY={adjustments.cropY}
                            bind:cropWidth={adjustments.cropWidth}
                            bind:cropHeight={adjustments.cropHeight}
                            previewWidth={canvasEl.clientWidth || 800}
                            previewHeight={canvasEl.clientHeight || 600}
                            on:change={() => {
                                adjustments = { ...adjustments };
                            }}
                        />
                    {/if}

                    <!-- Fixed Interactive Linear/Radial Mask Overlay (Zero Cursor Glitch!) -->
                    {#if activeTool === 'mask' && selectedMaskId && canvasEl}
                        <MaskingOverlay
                            masks={adjustments.masks}
                            activeMaskId={selectedMaskId}
                            previewWidth={canvasEl.clientWidth || 800}
                            previewHeight={canvasEl.clientHeight || 600}
                            on:select={(e) => (selectedMaskId = e.detail)}
                            on:scrub={handleMaskOverlayScrub}
                            on:changeEnd={handleMaskOverlayEnd}
                        />
                    {/if}
                </div>

                <!-- Floating Contextual Action Pill for Crop or Bokeh Focus -->
                {#if activeTool === 'crop' && canvasEl}
                    <div
                        class="absolute bottom-2 left-1/2 z-[60] flex -translate-x-1/2 items-center gap-1 rounded-full border px-2.5 py-1.5 shadow-2xl backdrop-blur-xl"
                        style="background: var(--bg-glass-strong); border-color: var(--border-default);"
                    >
                        {#each [
                            { label: 'Free', ratio: null },
                            { label: '1:1', ratio: 1 },
                            { label: '4:5', ratio: 4 / 5 },
                            { label: '3:2', ratio: 3 / 2 },
                            { label: '16:9', ratio: 16 / 9 },
                        ] as ar}
                            <button
                                type="button"
                                class="rounded-full px-2.5 py-1 text-[11px] font-medium whitespace-nowrap transition-colors hover:bg-white/10"
                                style="color: var(--text-primary);"
                                on:click={() => applyCropRatio(ar.ratio)}
                            >
                                {ar.label}
                            </button>
                        {/each}
                        <button
                            type="button"
                            class="ml-1 flex items-center gap-1 rounded-full px-3.5 py-1 text-[11.5px] font-semibold whitespace-nowrap"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={commitCrop}
                        >
                            <Check size={12} />
                            Apply Crop
                        </button>
                    </div>
                {:else if activeTool === 'lensblur'}
                    <div
                        class="absolute bottom-2 left-1/2 z-[60] flex -translate-x-1/2 items-center gap-2.5 rounded-full border px-4 py-1.5 text-xs shadow-xl backdrop-blur-xl"
                        style="background: var(--bg-glass-strong); border-color: var(--border-default); color: var(--text-primary);"
                    >
                        <span>Click anywhere on the photo to set focus point</span>
                        <button
                            type="button"
                            class="rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={() => setTool('adjust')}
                        >
                            Done
                        </button>
                    </div>
                {/if}

                {#if isLoading}
                    <div class="pointer-events-none absolute inset-0 flex items-center justify-center">
                        <span class="rounded-full bg-black/70 px-4 py-2 text-xs text-white backdrop-blur-md">
                            Opening Darkroom…
                        </span>
                    </div>
                {/if}
            </div>

            <!-- Sleek Rounded Bottom Filmstrip -->
            <div class="flex h-16 shrink-0 items-center justify-center gap-2 overflow-x-auto px-3 py-1">
                {#each $photos as item (item.id)}
                    {@const isCurr = item.id === photo.id}
                    <button
                        type="button"
                        class="relative h-12 w-16 shrink-0 overflow-hidden rounded-xl transition-all duration-200"
                        style="box-shadow: {isCurr ? '0 0 0 2.5px var(--accent)' : 'none'}; opacity: {isCurr ? 1 : 0.55}; transform: {isCurr ? 'scale(1.04)' : 'scale(1)'};"
                        title={item.filename}
                        on:click={() => dispatch('selectPhoto', item)}
                    >
                        <img
                            src={$editedPreviewCache[item.id] || convertFileSource(item.path)}
                            alt={item.filename}
                            class="h-full w-full object-cover"
                        />
                    </button>
                {/each}
            </div>
        </div>

        <!-- Unified Rounded Right Inspector (Single Source of Truth: Adjust, Recipes, Crop, Masks, Heal, History) -->
        <EditingSidebar
            {adjustments}
            {histogram}
            {selectedMaskId}
            {autoEnhancing}
            {activeTool}
            bind:healMode
            bind:healSize
            bind:healFeather
            bind:healOpacity
            photoId={photo.id}
            photoFilename={rec?.title || photo.filename}
            on:scrub={handleScrub}
            on:change={handleChange}
            on:replaceState={handleReplaceState}
            on:autoEnhance={handleAutoEnhance}
            on:resetAll={handleResetAll}
            on:selectMask={(e) => {
                selectedMaskId = e.detail;
                if (e.detail) setTool('mask');
            }}
            on:activateTool={(e) => setTool(e.detail)}
            on:applyCropRatio={(e) => applyCropRatio(e.detail)}
            on:commitCrop={commitCrop}
            on:copySettings={handleCopySettings}
            on:pasteSettings={handlePasteSettings}
        />
    </div>

    {#if showExportDialog}
        <ExportDialog
            photoFilename={photo.filename}
            exporting={isExporting}
            hdrEnabled={adjustments.hdrEnabled}
            on:close={() => (showExportDialog = false)}
            on:export={handleExport}
            on:exportXmp={handleExportXmp}
            on:sendToAtelier={handleSendToAtelier}
        />
    {/if}
</div>
