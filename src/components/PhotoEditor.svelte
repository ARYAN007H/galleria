<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy, tick } from 'svelte';
    import {
        photos,
        invokeCommand,
        convertFileSource,
        pickSaveFile,
        copyDevelopSettings,
        developClipboard,
        setEditedPreview,
        setPhotoAdjustments,
        photoAdjustments,
        editedPreviewCache,
        pushToast,
        reportFailure,
        consumeHeroOrigin,
        type Photo,
    } from '../lib/store';
    import {
        saveDarkroomDraft,
        loadDarkroomDraft,
        clearDarkroomDraft,
        hasSubstantiveDraftDiff,
        type DarkroomDraft,
    } from '../lib/editor/draftRecovery';
    import { getCuratedRecord } from '../lib/tauriMock';
    import {
        defaultAdjustments,
        cloneAdjustments,
        filterPresets,
        type AdjustmentState,
        type MaskLayer,
    } from '../lib/editing/adjustments';
    import {
        applyDevelopSettings,
        applyPresetCleanly,
        isDevelopSettings,
        toDevelopSettings,
    } from '../lib/editing/developSettings';
    import {
        loadEditorSource,
        unloadEditorSource,
        processImage,
        autoEnhance,
        exportImage,
        renderBrowserExportFrame,
        writeXmpSidecar,
        type HistogramData,
        type ExportImageOptions,
    } from '../lib/editing/imageProcessor';
    import { evalMaskWeight, type ContentMaskMaps } from '../lib/editing/browserEngine';
    import { computeSkyMap, computeSubjectSaliencyMap } from '../lib/editing/bokehAndMasks';
    import { getCachedThumb } from '../lib/thumbLoader';
    import { createRafCoalescer } from '../lib/motion/motionEngine';
    import {
        applyClippingOverlay,
        computeLoupeZoom,
        clampLoupePan,
        buildRubylithOverlay,
        composeBeforeAfterCard,
        recordBeforeAfterWipe,
        type LoupeState,
    } from '../lib/editing/darkroomTools';
    import { WebGLDevelopRenderer, canUseWebGLFastPath } from '../lib/editing/webglPreview';
    import {
        initHistory,
        pushHistory,
        undoHistory,
        redoHistory,
        canUndo,
        canRedo,
        clearHistory,
    } from '../lib/editor/historyStore';
    import { safeJsonParse } from '../lib/security/sanitize';
    import { getCenteredWindow, formatPhotoExif } from '../lib/virtualGrid';

    import EditingSidebar from '../lib/editing/EditingSidebar.svelte';
    import CropOverlay from '../lib/editing/CropOverlay.svelte';
    import MaskingOverlay from '../lib/editing/MaskingOverlay.svelte';
    import ExportDialog from '../lib/editing/ExportDialog.svelte';
    import RecipeCardModal from '../lib/editing/RecipeCardModal.svelte';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import GridImage from './GridImage.svelte';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import {
        encodeTiff16,
        convertRgba8ToColorSpace,
        injectJpegIccProfile,
        injectPngIccProfile,
        type ExportFileFormat,
    } from '../lib/editing/exportFormats';
    import { enqueueExportJobs } from '../lib/stores/exportQueue';
    import { applyCubeLutRgba, resolveCubeLutById } from '../lib/editing/cubeLut';
    import { applySoftProofRgba } from '../lib/framing/softProof';
    import { isTauriEnvironment } from '../lib/tauriMock';
    import { computeFittedStageSize, hasActiveCropGeometry } from '../lib/editor/stageGeometry';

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
        ZoomIn,
        ZoomOut,
    } from 'lucide-svelte';

    export let photo: Photo;
    export let initialRecipeId: string | null = null;

    const dispatch = createEventDispatcher<{
        close: void;
        selectPhoto: Photo;
        openAtelier: Photo;
        consumedInitialRecipe: void;
    }>();

    type EditorTool = 'adjust' | 'crop' | 'mask' | 'heal' | 'lensblur';

    let adjustments: AdjustmentState = cloneAdjustments(defaultAdjustments);
    let previewAdjustments: AdjustmentState | null = null;
    let histogram: HistogramData | null = null;
    let activeTool: EditorTool = 'adjust';
    let selectedMaskId: string | null = null;

    let healMode: 'heal' | 'clone' = 'heal';
    let healSize = 3;
    let healFeather = 55;
    let healOpacity = 100;

    // Pro Darkroom Overlays & Tools
    let showShadowClipping = false;
    let showHighlightClipping = false;
    let hasShadowClip = false;
    let hasHighlightClip = false;
    let showMaskOverlay = false;
    let maskBrushSize = 7.5;
    let maskBrushFeather = 50;

    // Loupe Zoom & Spacebar Pan
    let loupe: LoupeState = { zoom: 1, panX: 0, panY: 0 };
    let spaceHeld = false;
    let panningLoupe = false;
    let panStart = { x: 0, y: 0, panX: 0, panY: 0 };

    // Live Brush Ring Cursor
    let brushCursor = { x: 0, y: 0, visible: false };

    let isLoading = true;
    let loadError = false;
    let autoEnhancing = false;
    let isSaving = false;
    let isExporting = false;
    let recordingWipe = false;
    let showExportDialog = false;
    let showRecipeCardModal = false;
    let pendingDraft: DarkroomDraft | null = null;

    // Tactile Gestures: Hold-to-Compare, Horizontal Swipe, Two-Finger Pinch
    let holdCompareTimer: ReturnType<typeof setTimeout> | null = null;
    let holdingOriginal = false;
    let swipeStart: { x: number; y: number; time: number } | null = null;
    let pinchStartDist = 0;
    let pinchStartZoom = 1;

    interface VirtualCopyRecord {
        id: string;
        name: string;
        updatedAt: number;
        adjustments: AdjustmentState;
    }
    let virtualCopies: VirtualCopyRecord[] = [];
    let activeVirtualCopyId = 'master';
    let masterAdjustmentsSnapshot: AdjustmentState = cloneAdjustments(defaultAdjustments);

    function vcStorageKey(pid: number) {
        return `galleria-vc-v1-${pid}`;
    }

    function loadVirtualCopies(pid: number) {
        activeVirtualCopyId = 'master';
        if (typeof window === 'undefined') {
            virtualCopies = [];
            return;
        }
        try {
            const raw = localStorage.getItem(vcStorageKey(pid));
            const parsed = raw ? safeJsonParse<VirtualCopyRecord[]>(raw) : null;
            virtualCopies = Array.isArray(parsed) ? parsed : [];
        } catch {
            virtualCopies = [];
        }
    }

    function saveVirtualCopies(pid: number, copies: VirtualCopyRecord[]) {
        if (typeof window === 'undefined') return;
        try {
            localStorage.setItem(vcStorageKey(pid), JSON.stringify(copies));
        } catch {
            // ignore
        }
    }

    function handleCreateVirtualCopy(e: CustomEvent<string>) {
        if (activeVirtualCopyId === 'master') {
            masterAdjustmentsSnapshot = cloneAdjustments(adjustments);
        }
        const vc: VirtualCopyRecord = {
            id: `vc-${Date.now().toString(36)}`,
            name: e.detail,
            updatedAt: Date.now(),
            adjustments: cloneAdjustments(adjustments),
        };
        virtualCopies = [...virtualCopies, vc];
        activeVirtualCopyId = vc.id;
        saveVirtualCopies(photo.id, virtualCopies);
        pushToast(`Created virtual copy “${vc.name}”`, 'success');
    }

    function handleSelectVirtualCopy(e: CustomEvent<string>) {
        const targetId = e.detail;
        if (targetId === activeVirtualCopyId) return;
        // Persist edits on the outgoing branch before switching
        if (activeVirtualCopyId === 'master') {
            masterAdjustmentsSnapshot = cloneAdjustments(adjustments);
        } else {
            virtualCopies = virtualCopies.map((v) =>
                v.id === activeVirtualCopyId ? { ...v, updatedAt: Date.now(), adjustments: cloneAdjustments(adjustments) } : v
            );
            saveVirtualCopies(photo.id, virtualCopies);
        }
        activeVirtualCopyId = targetId;
        if (targetId === 'master') {
            adjustments = cloneAdjustments(masterAdjustmentsSnapshot);
        } else {
            const found = virtualCopies.find((v) => v.id === targetId);
            if (found) adjustments = cloneAdjustments(found.adjustments);
        }
        pushHistory(adjustments, targetId === 'master' ? 'Switch to Master' : 'Switch Virtual Copy');
        runDevelopRender(false);
    }

    function handleDeleteVirtualCopy(e: CustomEvent<string>) {
        const targetId = e.detail;
        virtualCopies = virtualCopies.filter((v) => v.id !== targetId);
        saveVirtualCopies(photo.id, virtualCopies);
        if (activeVirtualCopyId === targetId) {
            activeVirtualCopyId = 'master';
            adjustments = cloneAdjustments(masterAdjustmentsSnapshot);
            runDevelopRender(false);
        }
        pushToast('Removed virtual copy', 'info');
    }

    let compareMode: 'off' | 'original' | 'split' = 'off';
    let splitPct = 50;
    let draggingSplit = false;

    let canvasEl: HTMLCanvasElement;
    let origCanvasEl: HTMLCanvasElement;
    let rubylithCanvasEl: HTMLCanvasElement;
    let stageContainerEl: HTMLDivElement;
    let stageFrameEl: HTMLDivElement;
    let stageBoxW = 0;
    let stageBoxH = 0;
    let thumbNaturalW = 0;
    let thumbNaturalH = 0;
    let stageResizeObserver: ResizeObserver | null = null;
    let lastSavedAdjustments: AdjustmentState = cloneAdjustments(defaultAdjustments);
    let currentPhotoId = -1;
    let paintingBrush = false;
    let draggingFocus = false;
    let maskScrubRaf = 0;
    let renderSeq = 0;
    let initSeq = 0;

    $: activeCanvasAspect =
        lastRenderedW > 0 && lastRenderedH > 0
            ? lastRenderedW / lastRenderedH
            : thumbNaturalW > 0 && thumbNaturalH > 0
              ? thumbNaturalW / thumbNaturalH
              : photo?.width && photo?.height && photo.height > 0
                ? photo.width / photo.height
                : 4 / 3;
    $: fittedStage =
        stageBoxW > 0 && stageBoxH > 0
            ? computeFittedStageSize(stageBoxW, stageBoxH, activeCanvasAspect, 16, 16)
            : null;
    $: stageSizeStyle = fittedStage
        ? `width: ${fittedStage.width}px; height: ${fittedStage.height}px;`
        : '';

    let lastRenderedRgba: Uint8ClampedArray<ArrayBuffer> | null = null;
    let lastRenderedW = 0;
    let lastRenderedH = 0;
    let webglRenderer: WebGLDevelopRenderer | null = null;
    let heroStyle = '';

    $: rec = getCuratedRecord(photo.id);
    $: exifInfo = formatPhotoExif(photo, rec);
    $: photoSrc = convertFileSource(photo.path);
    $: activePhotoIdx = Math.max(0, $photos.findIndex((p) => p.id === photo.id));
    $: filmstripWindow = getCenteredWindow($photos.length, activePhotoIdx, 35);
    $: filmstripPhotos = $photos.slice(filmstripWindow.start, filmstripWindow.end);
    $: selectedMask = adjustments.masks.find((m) => m.id === selectedMaskId) ?? null;
    $: isBrushActive = activeTool === 'mask' && selectedMask?.type === 'brush';
    $: if (photo && photo.id !== currentPhotoId) {
        currentPhotoId = photo.id;
        loadVirtualCopies(photo.id);
        initForPhoto(photo);
    }

    $: if (initialRecipeId && !isLoading) {
        applyPaletteRecipe(initialRecipeId);
    }

    function applyPaletteRecipe(recipeId: string) {
        const preset = filterPresets.find((p) => p.id === recipeId);
        if (preset) {
            adjustments = applyPresetCleanly(adjustments, preset.id, preset.adjustments, 100);
            pushHistory(adjustments, `Recipe: ${preset.name}`);
            runDevelopRender(false);
            pushToast(`Applied ${preset.name} recipe`, 'success');
        }
        dispatch('consumedInitialRecipe');
    }

    async function runHeroEntryAnimation(photoId: number) {
        const origin = consumeHeroOrigin(photoId);
        if (!origin) return;
        await tick();
        if (!stageFrameEl) return;
        const target = stageFrameEl.getBoundingClientRect();
        if (target.width <= 0 || target.height <= 0) return;

        const dx = origin.left + origin.width / 2 - (target.left + target.width / 2);
        const dy = origin.top + origin.height / 2 - (target.top + target.height / 2);
        const sx = Math.max(0.18, origin.width / target.width);
        const sy = Math.max(0.18, origin.height / target.height);
        const s = Math.min(sx, sy);

        heroStyle = `transform: translate(${dx}px, ${dy}px) scale(${s}); opacity: 0.7; transition: none;`;
        requestAnimationFrame(() => {
            requestAnimationFrame(() => {
                heroStyle = 'transform: translate(0, 0) scale(1); opacity: 1; transition: transform 320ms cubic-bezier(0.22, 1, 0.36, 1), opacity 220ms ease-out;';
                setTimeout(() => {
                    heroStyle = '';
                }, 340);
            });
        });
    }

    function isUnmodifiedState(adj: AdjustmentState): boolean {
        try {
            return JSON.stringify(toDevelopSettings(adj)) === JSON.stringify(toDevelopSettings(defaultAdjustments));
        } catch {
            return false;
        }
    }

    function paintInstantThumb(target: Photo, myInit: number): void {
        const quickSrc = $editedPreviewCache[target.id] || getCachedThumb(target.path);
        if (!quickSrc || typeof Image === 'undefined') return;
        const img = new Image();
        img.onload = () => {
            if (myInit !== initSeq || !canvasEl || lastRenderedRgba) return;
            const w = img.naturalWidth;
            const h = img.naturalHeight;
            if (w <= 0 || h <= 0) return;
            thumbNaturalW = w;
            thumbNaturalH = h;
            canvasEl.width = w;
            canvasEl.height = h;
            const ctx = canvasEl.getContext('2d');
            if (ctx) {
                ctx.drawImage(img, 0, 0, w, h);
                isLoading = false;
            }
        };
        img.src = quickSrc;
    }

    async function initForPhoto(target: Photo) {
        const myInit = ++initSeq;
        isLoading = true;
        loadError = false;
        compareMode = 'off';
        activeTool = 'adjust';
        selectedMaskId = null;
        previewAdjustments = null;
        showMaskOverlay = false;
        draggingFocus = false;
        lastRenderedRgba = null;
        lastRenderedW = 0;
        lastRenderedH = 0;
        thumbNaturalW = 0;
        thumbNaturalH = 0;
        loupe = { zoom: 1, panX: 0, panY: 0 };
        clearHistory();

        // Paint cached thumbnail on frame 0 so Darkroom never shows a multi-second black stall
        paintInstantThumb(target, myInit);

        try {
            const [, rawEdit] = await Promise.all([
                loadEditorSource(target.path),
                invokeCommand<string | null>('load_edit_params', {
                    photoPath: target.path,
                    photoId: target.id,
                }).catch(() => null),
            ]);
            if (myInit !== initSeq) return;

            let initial = cloneAdjustments(defaultAdjustments);
            if (rawEdit) {
                const parsed = safeJsonParse<unknown>(rawEdit);
                if (parsed && isDevelopSettings(parsed)) {
                    initial = applyDevelopSettings(parsed);
                }
            } else if ($photoAdjustments[target.id]) {
                initial = { ...initial, ...$photoAdjustments[target.id] };
            }

            if (initialRecipeId) {
                const preset = filterPresets.find((p) => p.id === initialRecipeId);
                if (preset) {
                    initial = applyPresetCleanly(initial, preset.id, preset.adjustments, 100);
                }
                dispatch('consumedInitialRecipe');
            }

            adjustments = initial;
            lastSavedAdjustments = cloneAdjustments(initial);
            initHistory(initial);

            // Crash-safe Draft Recovery: check if an unsaved draft exists for this photo
            const existingDraft = loadDarkroomDraft(target.id);
            if (existingDraft && hasSubstantiveDraftDiff(existingDraft.adjustments, initial)) {
                pendingDraft = existingDraft;
            } else {
                pendingDraft = null;
            }

            if (isUnmodifiedState(initial)) {
                // Single 1600px render populates BOTH origCanvasEl and canvasEl (cuts open time in half!)
                const origRes = await renderOriginalCanvas(target.path, initial, true);
                if (myInit !== initSeq) return;
                if (origRes?.imageData && canvasEl) {
                    if (webglRenderer && origCanvasEl && origCanvasEl.width > 0) {
                        webglRenderer.uploadSource(origCanvasEl);
                    }
                    lastRenderedW = origRes.imageData.width;
                    lastRenderedH = origRes.imageData.height;
                    lastRenderedRgba = new Uint8ClampedArray(origRes.imageData.data);
                    canvasEl.width = origRes.imageData.width;
                    canvasEl.height = origRes.imageData.height;
                    const ctx = canvasEl.getContext('2d');
                    ctx?.putImageData(origRes.imageData, 0, 0);
                    if (origRes.histogram) histogram = origRes.histogram;
                    loadError = false;
                    isLoading = false;
                    runHeroEntryAnimation(target.id);
                } else {
                    const ok = await runDevelopRender(false);
                    if (myInit !== initSeq) return;
                    if (!ok) loadError = true;
                    else runHeroEntryAnimation(target.id);
                }
            } else {
                // Edited photo: render developed canvas first so the user sees edits immediately
                const ok = await runDevelopRender(false);
                if (myInit !== initSeq) return;
                if (!ok) {
                    loadError = true;
                } else {
                    isLoading = false;
                    runHeroEntryAnimation(target.id);
                    // Populate Before/After reference + WebGL source in background
                    renderOriginalCanvas(target.path, initial, true).then(() => {
                        if (myInit === initSeq && webglRenderer && origCanvasEl && origCanvasEl.width > 0) {
                            webglRenderer.uploadSource(origCanvasEl);
                        }
                    });
                }
            }
        } catch (err) {
            if (myInit !== initSeq) return;
            console.error('Failed to open photo in Darkroom:', err);
            loadError = true;
            pushToast('Could not initialize Darkroom source', 'error');
        } finally {
            if (myInit === initSeq) {
                isLoading = false;
            }
        }
    }

    async function renderOriginalCanvas(path: string, stateForCrop?: AdjustmentState, applyCrop = false) {
        const base = cloneAdjustments(defaultAdjustments);
        if (applyCrop && stateForCrop) {
            base.cropX = stateForCrop.cropX;
            base.cropY = stateForCrop.cropY;
            base.cropWidth = stateForCrop.cropWidth;
            base.cropHeight = stateForCrop.cropHeight;
            base.cropRotation = stateForCrop.cropRotation;
            base.flipH = stateForCrop.flipH;
            base.flipV = stateForCrop.flipV;
        }
        const res = await processImage(path, base, false, 1600, {
            draft: false,
            applyCrop,
        });
        if (res.imageData && origCanvasEl) {
            origCanvasEl.width = res.imageData.width;
            origCanvasEl.height = res.imageData.height;
            const ctx = origCanvasEl.getContext('2d');
            ctx?.putImageData(res.imageData, 0, 0);
        }
        return res;
    }

    function renderRubylithCanvas() {
        if (!rubylithCanvasEl) return;
        const ctx = rubylithCanvasEl.getContext('2d');
        if (!ctx) return;

        if (!showMaskOverlay || activeTool !== 'mask' || !selectedMask) {
            ctx.clearRect(0, 0, rubylithCanvasEl.width, rubylithCanvasEl.height);
            return;
        }

        const baseW = lastRenderedW || canvasEl?.width || 600;
        const baseH = lastRenderedH || canvasEl?.height || 400;
        const scale = Math.min(1, 520 / Math.max(1, baseW, baseH));
        const w = Math.max(1, Math.round(baseW * scale));
        const h = Math.max(1, Math.round(baseH * scale));

        if (rubylithCanvasEl.width !== w || rubylithCanvasEl.height !== h) {
            rubylithCanvasEl.width = w;
            rubylithCanvasEl.height = h;
        }

        // Downsample source RGBA when needed for lum/color range or content-aware smart masks
        let sampleRgba: Uint8ClampedArray | undefined;
        let rubylithMaps: ContentMaskMaps | undefined;
        const needsSmartContent =
            selectedMask.type === 'ai_subject' ||
            selectedMask.type === 'ai_background' ||
            selectedMask.type === 'ai_sky';
        if (
            (selectedMask.type === 'luminance_range' ||
                selectedMask.type === 'color_range' ||
                needsSmartContent) &&
            lastRenderedRgba &&
            lastRenderedW > 0
        ) {
            if (selectedMask.type === 'luminance_range' || selectedMask.type === 'color_range') {
                sampleRgba = new Uint8ClampedArray(w * h * 4);
                for (let y = 0; y < h; y++) {
                    const sy = Math.min(lastRenderedH - 1, Math.floor((y / h) * lastRenderedH));
                    for (let x = 0; x < w; x++) {
                        const sx = Math.min(lastRenderedW - 1, Math.floor((x / w) * lastRenderedW));
                        const srcIdx = (sy * lastRenderedW + sx) * 4;
                        const dstIdx = (y * w + x) * 4;
                        sampleRgba[dstIdx] = lastRenderedRgba[srcIdx];
                        sampleRgba[dstIdx + 1] = lastRenderedRgba[srcIdx + 1];
                        sampleRgba[dstIdx + 2] = lastRenderedRgba[srcIdx + 2];
                        sampleRgba[dstIdx + 3] = 255;
                    }
                }
            }
            if (needsSmartContent) {
                rubylithMaps = {
                    subject:
                        selectedMask.type === 'ai_subject' || selectedMask.type === 'ai_background'
                            ? computeSubjectSaliencyMap(lastRenderedRgba, lastRenderedW, lastRenderedH)
                            : undefined,
                    sky:
                        selectedMask.type === 'ai_sky'
                            ? computeSkyMap(lastRenderedRgba, lastRenderedW, lastRenderedH)
                            : undefined,
                };
            }
        }

        const evalWithMaps = rubylithMaps
            ? (m: MaskLayer, u: number, v: number, lum: number, hue: number) =>
                  evalMaskWeight(m, u, v, lum, hue, rubylithMaps)
            : evalMaskWeight;

        const overlay = buildRubylithOverlay(w, h, selectedMask, evalWithMaps, sampleRgba);
        ctx.putImageData(new ImageData(new Uint8ClampedArray(overlay), w, h), 0, 0);
    }

    async function runDevelopRender(draft = false, stateOverride?: AdjustmentState): Promise<boolean> {
        if (!photo || !canvasEl) return false;
        const mySeq = ++renderSeq;
        const effectiveAdj = stateOverride ?? previewAdjustments ?? adjustments;
        const applyCrop = activeTool !== 'crop';

        // 120fps WebGL2 fast path in browser mode only — on Tauri desktop use unified Rust LightCraft
        // color science across both draft scrubs and full renders so colors never shift on release or tab switch.
        if (
            !isTauriEnvironment() &&
            draft &&
            applyCrop &&
            !effectiveAdj.lutId &&
            (!effectiveAdj.softProofProfile || effectiveAdj.softProofProfile === 'off') &&
            webglRenderer?.isAvailable &&
            canUseWebGLFastPath(effectiveAdj)
        ) {
            const ok = webglRenderer.renderToCanvas(
                canvasEl,
                effectiveAdj,
                showShadowClipping,
                showHighlightClipping,
            );
            if (ok) return true;
        }

        const res = await processImage(photo.path, effectiveAdj, draft, draft ? 900 : 1600, {
            draft,
            applyCrop,
        });
        // Discard stale frames if a newer render request superseded this one
        if (mySeq !== renderSeq || !canvasEl) return true;
        if (!res.imageData) return false;

        loadError = false;
        lastRenderedW = res.imageData.width;
        lastRenderedH = res.imageData.height;
        // Keep lastRenderedRgba strictly CLEAN (LUT applied, NO soft-proof/gamut/clipping overlays)
        // so saved previews, exports, and Before/After cards never inherit display overlays.
        lastRenderedRgba = new Uint8ClampedArray(res.imageData.data);

        // In native Tauri mode, browserEngine didn't run — apply 3D LUT post-pass onto the clean frame
        if (isTauriEnvironment() && effectiveAdj.lutId) {
            const lut = resolveCubeLutById(effectiveAdj.lutId);
            if (lut) applyCubeLutRgba(lastRenderedRgba, lut, (effectiveAdj.lutStrength ?? 100) / 100);
        }

        // Display-only overlays (soft-proofing, gamut warning, clipping markers) operate on a separate copy
        const softProofActive = Boolean(effectiveAdj.softProofProfile && effectiveAdj.softProofProfile !== 'off');
        const needsDisplayCopy = softProofActive || showShadowClipping || showHighlightClipping;
        const displayBuf = needsDisplayCopy ? new Uint8ClampedArray(lastRenderedRgba) : lastRenderedRgba;
        if (softProofActive && effectiveAdj.softProofProfile && effectiveAdj.softProofProfile !== 'off') {
            applySoftProofRgba(displayBuf, effectiveAdj.softProofProfile, Boolean(effectiveAdj.showGamutWarning));
        }
        const clipStats = applyClippingOverlay(displayBuf, {
            showShadows: showShadowClipping,
            showHighlights: showHighlightClipping,
        });
        hasShadowClip = clipStats.hasShadowClip;
        hasHighlightClip = clipStats.hasHighlightClip;

        if (canvasEl.width !== res.imageData.width || canvasEl.height !== res.imageData.height) {
            canvasEl.width = res.imageData.width;
            canvasEl.height = res.imageData.height;
        }
        const ctx = canvasEl.getContext('2d');
        if (ctx) {
            ctx.putImageData(new ImageData(displayBuf, res.imageData.width, res.imageData.height), 0, 0);
        }
        if (res.histogram) {
            histogram = res.histogram;
        }
        renderRubylithCanvas();
        return true;
    }

    function repaintClippingOverlayOnly() {
        if (!lastRenderedRgba || !canvasEl || lastRenderedW <= 0 || lastRenderedH <= 0) return;
        const effectiveAdj = previewAdjustments ?? adjustments;
        const displayBuf = new Uint8ClampedArray(lastRenderedRgba);
        if (effectiveAdj.softProofProfile && effectiveAdj.softProofProfile !== 'off') {
            applySoftProofRgba(displayBuf, effectiveAdj.softProofProfile, Boolean(effectiveAdj.showGamutWarning));
        }
        const stats = applyClippingOverlay(displayBuf, {
            showShadows: showShadowClipping,
            showHighlights: showHighlightClipping,
        });
        hasShadowClip = stats.hasShadowClip;
        hasHighlightClip = stats.hasHighlightClip;
        const ctx = canvasEl.getContext('2d');
        ctx?.putImageData(new ImageData(displayBuf, lastRenderedW, lastRenderedH), 0, 0);
    }

    function toggleShadowClipping() {
        showShadowClipping = !showShadowClipping;
        repaintClippingOverlayOnly();
    }

    function toggleHighlightClipping() {
        showHighlightClipping = !showHighlightClipping;
        repaintClippingOverlayOnly();
    }

    function toggleAllClipping() {
        const next = !(showShadowClipping || showHighlightClipping);
        showShadowClipping = next;
        showHighlightClipping = next;
        repaintClippingOverlayOnly();
        pushToast(next ? 'Clipping warnings ON (Shadows blue · Highlights red)' : 'Clipping warnings OFF', 'info');
    }

    function toggleMaskOverlay() {
        showMaskOverlay = !showMaskOverlay;
        renderRubylithCanvas();
    }

    function setLoupeZoom(targetZoom: number, cursorX = 0.5, cursorY = 0.5) {
        loupe = computeLoupeZoom(loupe, targetZoom, cursorX, cursorY);
    }

    function stepLoupeZoom(delta: number) {
        const next = Math.max(1, Math.min(4, Number((loupe.zoom + delta).toFixed(2))));
        setLoupeZoom(next < 1.05 ? 1 : next, 0.5, 0.5);
    }

    function resetLoupeZoom() {
        loupe = { zoom: 1, panX: 0, panY: 0 };
    }

    function cycleLoupeZoom(cursorX = 0.5, cursorY = 0.5) {
        if (loupe.zoom < 1.5) setLoupeZoom(2, cursorX, cursorY);
        else setLoupeZoom(1, 0.5, 0.5);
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

    // Coalesce 120Hz-240Hz slider drags into at most 1 draft develop render per vsync frame
    const scrubRenderCoalescer = createRafCoalescer<boolean>(() => {
        runDevelopRender(true);
    });

    function handleScrub(e: CustomEvent<AdjustmentPatchEvent>) {
        adjustments = applyPatch(e.detail).next;
        if (!adjustments.lensBlurEnabled && activeTool === 'lensblur') {
            activeTool = 'adjust';
            draggingFocus = false;
        }
        scrubRenderCoalescer.schedule(true);
    }

    function handleChange(e: CustomEvent<AdjustmentPatchEvent>) {
        scrubRenderCoalescer.cancel();
        const { next, label } = applyPatch(e.detail);
        adjustments = next;
        if (!adjustments.lensBlurEnabled && activeTool === 'lensblur') {
            activeTool = 'adjust';
            draggingFocus = false;
        }
        pushHistory(adjustments, label);
        runDevelopRender(false);
    }

    function handleReplaceState(e: CustomEvent<AdjustmentState>) {
        scrubRenderCoalescer.cancel();
        previewAdjustments = null;
        adjustments = cloneAdjustments(e.detail);
        if (!adjustments.lensBlurEnabled && activeTool === 'lensblur') {
            activeTool = 'adjust';
            draggingFocus = false;
        }
        pushHistory(adjustments, 'Apply Recipe');
        runDevelopRender(false);
    }

    function handlePreviewState(e: CustomEvent<AdjustmentState | null>) {
        if (!e.detail && !previewAdjustments) return;
        previewAdjustments = e.detail ? cloneAdjustments(e.detail) : null;
        runDevelopRender(Boolean(previewAdjustments));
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
        } catch (err) {
            reportFailure('Auto Enhance', err);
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
                photoPath: photo.path,
                photoId: photo.id,
                paramsJson: JSON.stringify(toDevelopSettings(adjustments)),
            });
            setPhotoAdjustments(photo.id, cloneAdjustments(adjustments));
            const clean = getCleanAfterCanvas();
            if (clean && clean.width > 0) {
                setEditedPreview(photo.id, clean.toDataURL('image/jpeg', 0.9));
            }
            clearDarkroomDraft(photo.id);
            lastSavedAdjustments = cloneAdjustments(adjustments);
            pendingDraft = null;
            pushToast('Saved edits', 'success');
        } catch (err) {
            reportFailure('Save edits', err);
        } finally {
            isSaving = false;
        }
    }

    interface ExportSnapshot {
        photoPath: string;
        photoFilename: string;
        adjustments: AdjustmentState;
        destPathOverride?: string;
    }

    function buildDefaultExportPath(sourcePath: string, filename: string): string {
        const lastSep = Math.max(sourcePath.lastIndexOf('/'), sourcePath.lastIndexOf('\\'));
        if (lastSep > 0) {
            const sep = sourcePath.includes('\\') && !sourcePath.includes('/') ? '\\' : '/';
            return `${sourcePath.slice(0, lastSep)}${sep}${filename}`;
        }
        return filename;
    }

    async function performMasterExport(
        opts: ExportImageOptions,
        snapshot?: ExportSnapshot,
    ): Promise<{ cancelled?: boolean; actualFormatLabel: string }> {
        const snap: ExportSnapshot = snapshot ?? {
            photoPath: photo.path,
            photoFilename: photo.filename,
            adjustments: cloneAdjustments(adjustments),
        };
        const ext = opts.format === 'jpeg' ? 'jpg' : opts.format === 'tiff' ? 'tif' : opts.format;
        const stem = snap.photoFilename.replace(/\.[^.]+$/, '');
        const colorSpace = opts.colorSpace ?? 'srgb';
        let outFilename = `${stem}_galleria_${colorSpace}.${ext}`;
        let actualFormatLabel = opts.format === 'tiff' ? '16-bit TIFF' : opts.format.toUpperCase();

        if (!isTauriEnvironment()) {
            const rendered =
                (await renderBrowserExportFrame(snap.photoPath, snap.adjustments, opts.maxLongEdge)) ??
                (lastRenderedRgba && lastRenderedW > 0 && lastRenderedH > 0
                    ? { rgba: lastRenderedRgba, width: lastRenderedW, height: lastRenderedH }
                    : null);
            if (!rendered) {
                throw new Error('Could not decode source image for export');
            }

            if (opts.format === 'tiff') {
                const tiffBytes = encodeTiff16(
                    rendered.width,
                    rendered.height,
                    rendered.rgba,
                    colorSpace,
                    300,
                );
                const blob = new Blob([tiffBytes.buffer as ArrayBuffer], { type: 'image/tiff' });
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = outFilename;
                document.body.appendChild(a);
                a.click();
                a.remove();
                setTimeout(() => URL.revokeObjectURL(url), 4000);
            } else {
                const exportRgba = convertRgba8ToColorSpace(rendered.rgba, colorSpace);
                const clean = document.createElement('canvas');
                clean.width = rendered.width;
                clean.height = rendered.height;
                const cctx = clean.getContext('2d');
                cctx?.putImageData(new ImageData(exportRgba, rendered.width, rendered.height), 0, 0);

                let mime =
                    opts.format === 'png'
                        ? 'image/png'
                        : opts.format === 'webp'
                          ? 'image/webp'
                          : opts.format === 'avif'
                            ? 'image/avif'
                            : 'image/jpeg';

                const quality = Math.min(1, Math.max(0.5, opts.quality / 100));
                let dataUrl = clean.toDataURL(mime, quality);

                // Detect browsers without canvas AVIF/WebP encoding so we never write mismatched bytes
                if (opts.format === 'avif' && !dataUrl.startsWith('data:image/avif')) {
                    const webpUrl = clean.toDataURL('image/webp', quality);
                    if (webpUrl.startsWith('data:image/webp')) {
                        dataUrl = webpUrl;
                        outFilename = `${stem}_galleria_${colorSpace}.webp`;
                        actualFormatLabel = 'WebP (browser AVIF unavailable)';
                    } else {
                        dataUrl = clean.toDataURL('image/png');
                        outFilename = `${stem}_galleria_${colorSpace}.png`;
                        actualFormatLabel = 'PNG (browser AVIF unavailable)';
                    }
                } else if (opts.format === 'webp' && !dataUrl.startsWith('data:image/webp')) {
                    dataUrl = clean.toDataURL('image/png');
                    outFilename = `${stem}_galleria_${colorSpace}.png`;
                    actualFormatLabel = 'PNG (browser WebP unavailable)';
                }

                let downloadHref = dataUrl;
                let revokeUrl: string | null = null;
                if (dataUrl.startsWith('data:image/jpeg;base64,') || dataUrl.startsWith('data:image/png;base64,')) {
                    const isPng = dataUrl.startsWith('data:image/png;base64,');
                    const bin = atob(dataUrl.slice(dataUrl.indexOf(',') + 1));
                    const rawBytes = new Uint8Array(bin.length);
                    for (let bi = 0; bi < bin.length; bi++) rawBytes[bi] = bin.charCodeAt(bi);
                    const tagged = isPng
                        ? injectPngIccProfile(rawBytes, colorSpace)
                        : injectJpegIccProfile(rawBytes, colorSpace);
                    const blob = new Blob([tagged.buffer as ArrayBuffer], {
                        type: isPng ? 'image/png' : 'image/jpeg',
                    });
                    revokeUrl = URL.createObjectURL(blob);
                    downloadHref = revokeUrl;
                }

                clean.width = 0;
                clean.height = 0;

                const a = document.createElement('a');
                a.href = downloadHref;
                a.download = outFilename;
                document.body.appendChild(a);
                a.click();
                a.remove();
                if (revokeUrl) {
                    setTimeout(() => URL.revokeObjectURL(revokeUrl as string), 4000);
                }
            }
        } else {
            let destPath = snap.destPathOverride ?? null;
            if (!destPath) {
                const defaultPath = buildDefaultExportPath(snap.photoPath, outFilename);
                destPath = await pickSaveFile('Export Photograph', defaultPath, [
                    { name: `${actualFormatLabel} Image`, extensions: [ext] },
                ]);
                if (!destPath) {
                    return { cancelled: true, actualFormatLabel };
                }
            }
            await exportImage(snap.photoPath, snap.adjustments, opts, destPath);
        }

        if (opts.writeXmp) {
            await writeXmpSidecar(snap.photoPath, snap.adjustments, { filename: snap.photoFilename });
        }
        return { actualFormatLabel };
    }

    async function handleExport(e: CustomEvent<ExportImageOptions>) {
        isExporting = true;
        try {
            const res = await performMasterExport(e.detail);
            if (res.cancelled) return;
            showExportDialog = false;
            pushToast(
                `Exported ${res.actualFormatLabel} (${e.detail.colorSpace ?? 'srgb'})`,
                'success',
            );
        } catch (err) {
            console.error(err);
            reportFailure('Export photograph', err);
        } finally {
            isExporting = false;
        }
    }

    async function handleQueueExport(e: CustomEvent<ExportImageOptions>) {
        const opts = { ...e.detail };
        const ext = opts.format === 'jpeg' ? 'jpg' : opts.format === 'tiff' ? 'tif' : opts.format;
        const stem = photo.filename.replace(/\.[^.]+$/, '');
        const colorSpace = opts.colorSpace ?? 'display-p3';
        const outFilename = `${stem}_galleria_${colorSpace}.${ext}`;

        // On desktop, prompt destination once before queuing so background execution never stalls or writes to CWD
        let destPathOverride: string | undefined;
        if (isTauriEnvironment()) {
            const picked = await pickSaveFile(
                'Choose Destination for Queued Export',
                buildDefaultExportPath(photo.path, outFilename),
                [{ name: `${opts.format.toUpperCase()} Image`, extensions: [ext] }],
            );
            if (!picked) return;
            destPathOverride = picked;
        }

        // Snapshot state now so closing Darkroom or switching photos never corrupts queued jobs
        const snapshot: ExportSnapshot = {
            photoPath: photo.path,
            photoFilename: photo.filename,
            adjustments: cloneAdjustments(adjustments),
            destPathOverride,
        };
        const jobFormat: ExportFileFormat =
            opts.format === 'tiff'
                ? 'tiff16'
                : opts.format === 'png'
                  ? 'png'
                  : opts.format === 'webp'
                    ? 'webp'
                    : opts.format === 'avif'
                      ? 'avif'
                      : 'jpeg';
        enqueueExportJobs([
            {
                photoId: photo.id,
                filename: snapshot.photoFilename,
                format: jobFormat,
                colorSpace,
                writeXmp: Boolean(opts.writeXmp),
                execute: async () => {
                    await performMasterExport(opts, snapshot);
                },
            },
        ]);
        showExportDialog = false;
        pushToast(`Queued ${snapshot.photoFilename} in Batch Exporter`, 'info');
    }

    async function handleExportXmp() {
        try {
            await writeXmpSidecar(photo.path, adjustments, { filename: photo.filename });
            pushToast('Exported standard Adobe .xmp sidecar', 'success');
        } catch (err) {
            reportFailure('Export XMP sidecar', err);
        }
    }

    function restorePendingDraft() {
        if (!pendingDraft) return;
        adjustments = cloneAdjustments(pendingDraft.adjustments);
        pushHistory(adjustments, 'Restored Unsaved Draft');
        pendingDraft = null;
        runDevelopRender(false);
        pushToast('Restored unsaved Darkroom draft', 'success');
    }

    function discardPendingDraft() {
        clearDarkroomDraft(photo.id);
        pendingDraft = null;
    }

    function navigateRelativePhoto(delta: number) {
        const idx = $photos.findIndex((p) => p.id === photo.id);
        const next = $photos[idx + delta];
        if (next) dispatch('selectPhoto', next);
    }

    function handleImportRecipe(
        e: CustomEvent<{ name: string; adjustments: Partial<AdjustmentState>; lutId?: string | null }>
    ) {
        adjustments = {
            ...cloneAdjustments(defaultAdjustments),
            ...e.detail.adjustments,
            lutId: e.detail.lutId ?? null,
        };
        pushHistory(adjustments, `Import Recipe: ${e.detail.name}`);
        runDevelopRender(false);
    }

    function getCleanAfterCanvas(): HTMLCanvasElement {
        const clean = document.createElement('canvas');
        if (lastRenderedRgba && lastRenderedW > 0 && lastRenderedH > 0) {
            clean.width = lastRenderedW;
            clean.height = lastRenderedH;
            const ctx = clean.getContext('2d');
            ctx?.putImageData(
                new ImageData(new Uint8ClampedArray(lastRenderedRgba), lastRenderedW, lastRenderedH),
                0,
                0,
            );
            return clean;
        }
        return canvasEl;
    }

    function handleExportBeforeAfterCard() {
        if (!origCanvasEl || !canvasEl) return;
        const afterClean = getCleanAfterCanvas();
        const activeRecipe = filterPresets.find((p) => p.id === adjustments.activePresetId);
        const card = composeBeforeAfterCard(origCanvasEl, afterClean, {
            title: rec?.title || photo.filename,
            subtitle: rec ? `${rec.camera} · ${rec.focalLength} ${rec.aperture}` : photo.filename,
            recipeName: activeRecipe?.name,
            splitPct,
        });
        const a = document.createElement('a');
        a.href = card.toDataURL('image/png');
        const stem = (rec?.title || photo.filename).toLowerCase().replace(/[^a-z0-9]+/g, '_');
        a.download = `${stem}_before_after_card.png`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        pushToast('Exported Before / After Split Card PNG', 'success');
    }

    async function handleExportBeforeAfterWipe() {
        if (!origCanvasEl || !canvasEl || recordingWipe) return;
        recordingWipe = true;
        try {
            const afterClean = getCleanAfterCanvas();
            const activeRecipe = filterPresets.find((p) => p.id === adjustments.activePresetId);
            const blob = await recordBeforeAfterWipe(origCanvasEl, afterClean, {
                title: rec?.title || photo.filename,
                subtitle: rec ? `${rec.camera} · ${rec.focalLength} ${rec.aperture}` : photo.filename,
                recipeName: activeRecipe?.name,
            });
            if (!blob) {
                handleExportBeforeAfterCard();
                return;
            }
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            const stem = (rec?.title || photo.filename).toLowerCase().replace(/[^a-z0-9]+/g, '_');
            a.download = `${stem}_before_after_wipe.webm`;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(url), 4000);
            pushToast('Exported animated Before / After Wipe Reveal (WebM)', 'success');
        } catch (err) {
            console.error(err);
            pushToast('Wipe recording unavailable — exported Split Card PNG instead', 'info');
            handleExportBeforeAfterCard();
        } finally {
            recordingWipe = false;
        }
    }

    function handleSendToAtelier() {
        if (canvasEl && canvasEl.width > 0) {
            const clean = getCleanAfterCanvas();
            setEditedPreview(photo.id, clean.toDataURL('image/jpeg', 0.92));
        }
        showExportDialog = false;
        dispatch('openAtelier', photo);
    }

    async function setTool(tool: EditorTool) {
        const prev = activeTool;
        activeTool = tool;
        if (tool !== 'lensblur') {
            draggingFocus = false;
        }
        if (tool === 'crop') {
            loupe = { zoom: 1, panX: 0, panY: 0 };
        }
        if (tool === 'lensblur') {
            // Ensure lens blur is visible immediately when the user activates focus picking
            if (!adjustments.lensBlurEnabled || adjustments.lensBlurAmount <= 0) {
                adjustments = {
                    ...adjustments,
                    lensBlurEnabled: true,
                    lensBlurAmount: adjustments.lensBlurAmount > 0 ? adjustments.lensBlurAmount : 38,
                };
                await runDevelopRender(false);
            }
        }
        if ((prev === 'crop' || tool === 'crop') && hasActiveCropGeometry(adjustments)) {
            await renderOriginalCanvas(photo.path, adjustments, tool !== 'crop');
            await runDevelopRender(false);
        }
        renderRubylithCanvas();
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

    function resetCropAndOrientation() {
        adjustments = {
            ...adjustments,
            cropX: 0,
            cropY: 0,
            cropWidth: 1,
            cropHeight: 1,
            cropRotation: 0,
            flipH: false,
            flipV: false,
        };
        pushHistory(adjustments, 'Reset Crop');
        renderOriginalCanvas(photo.path, adjustments, activeTool !== 'crop');
        runDevelopRender(false);
    }

    function commitCrop() {
        pushHistory(adjustments, 'Apply Crop');
        setTool('adjust');
    }

    function getCanvasNormCoords(e: PointerEvent | MouseEvent): { x: number; y: number } | null {
        if (!canvasEl) return null;
        const rect = canvasEl.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) return null;
        return {
            x: Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)),
            y: Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height)),
        };
    }

    function handleCanvasDblClick(e: MouseEvent) {
        if (activeTool !== 'adjust') return;
        const pt = getCanvasNormCoords(e);
        cycleLoupeZoom(pt?.x ?? 0.5, pt?.y ?? 0.5);
    }

    function handleCanvasWheel(e: WheelEvent) {
        if (e.ctrlKey || e.metaKey) {
            // Trackpad pinch-to-zoom or Ctrl+Wheel Loupe zoom
            e.preventDefault();
            const pt = getCanvasNormCoords(e);
            const factor = e.deltaY < 0 ? 1.15 : 0.87;
            const nextZoom = Math.max(1, Math.min(4, Number((loupe.zoom * factor).toFixed(2))));
            loupe = computeLoupeZoom(loupe, nextZoom < 1.05 ? 1 : nextZoom, pt?.x ?? 0.5, pt?.y ?? 0.5);
            return;
        }
        if (!isBrushActive) return;
        e.preventDefault();
        const delta = e.deltaY < 0 ? 1.2 : -1.2;
        maskBrushSize = Math.max(1.5, Math.min(25, Number((maskBrushSize + delta).toFixed(1))));
    }

    function handleCanvasTouchStart(e: TouchEvent) {
        if (e.touches.length === 2) {
            const dx = e.touches[0].clientX - e.touches[1].clientX;
            const dy = e.touches[0].clientY - e.touches[1].clientY;
            pinchStartDist = Math.hypot(dx, dy);
            pinchStartZoom = loupe.zoom;
        }
    }

    function handleCanvasTouchMove(e: TouchEvent) {
        if (e.touches.length === 2 && pinchStartDist > 10) {
            e.preventDefault();
            const dx = e.touches[0].clientX - e.touches[1].clientX;
            const dy = e.touches[0].clientY - e.touches[1].clientY;
            const ratio = Math.hypot(dx, dy) / pinchStartDist;
            const nextZoom = Math.max(1, Math.min(4, Number((pinchStartZoom * ratio).toFixed(2))));
            loupe = computeLoupeZoom(loupe, nextZoom < 1.05 ? 1 : nextZoom, 0.5, 0.5);
        }
    }

    function handleCanvasTouchEnd(e: TouchEvent) {
        if (e.touches.length < 2) pinchStartDist = 0;
    }

    function clearHoldCompare() {
        if (holdCompareTimer) {
            clearTimeout(holdCompareTimer);
            holdCompareTimer = null;
        }
        if (holdingOriginal) {
            holdingOriginal = false;
            if (compareMode === 'original') compareMode = 'off';
        }
    }

    function handleCanvasPointerDown(e: PointerEvent) {
        // Spacebar Hand-Pan or zoomed drag in adjust mode
        if ((spaceHeld || activeTool === 'adjust') && loupe.zoom > 1.01) {
            panningLoupe = true;
            panStart = { x: e.clientX, y: e.clientY, panX: loupe.panX, panY: loupe.panY };
            return;
        }

        // In default adjust mode at 1x zoom: support press-and-hold Before/After + horizontal swipe between frames
        if (activeTool === 'adjust' && loupe.zoom <= 1.01 && e.button === 0) {
            swipeStart = { x: e.clientX, y: e.clientY, time: Date.now() };
            clearHoldCompare();
            holdCompareTimer = setTimeout(() => {
                if (swipeStart && compareMode === 'off') {
                    holdingOriginal = true;
                    compareMode = 'original';
                }
            }, 280);
            return;
        }

        const pt = getCanvasNormCoords(e);
        if (!pt) return;

        if (activeTool === 'lensblur') {
            draggingFocus = true;
            adjustments = {
                ...adjustments,
                lensBlurEnabled: true,
                lensBlurAmount: adjustments.lensBlurAmount > 0 ? adjustments.lensBlurAmount : 38,
                lensBlurAiFocus: false,
                lensBlurFocusX: pt.x,
                lensBlurFocusY: pt.y,
            };
            runDevelopRender(true);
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
                    size: maskBrushSize / 100,
                    feather: maskBrushFeather,
                    flow: 78,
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
        if (panningLoupe && canvasEl) {
            const rect = canvasEl.getBoundingClientRect();
            const dx = (e.clientX - panStart.x) / Math.max(1, rect.width);
            const dy = (e.clientY - panStart.y) / Math.max(1, rect.height);
            const clamped = clampLoupePan(loupe.zoom, panStart.panX + dx, panStart.panY + dy);
            loupe = { ...loupe, ...clamped };
            return;
        }

        if (draggingSplit && canvasEl) {
            const rect = canvasEl.getBoundingClientRect();
            splitPct = Math.max(4, Math.min(96, ((e.clientX - rect.left) / rect.width) * 100));
            return;
        }

        if (isBrushActive && stageFrameEl) {
            const rect = stageFrameEl.getBoundingClientRect();
            const inside =
                e.clientX >= rect.left &&
                e.clientX <= rect.right &&
                e.clientY >= rect.top &&
                e.clientY <= rect.bottom;
            brushCursor = {
                x: e.clientX - rect.left,
                y: e.clientY - rect.top,
                visible: inside,
            };
        } else if (brushCursor.visible) {
            brushCursor = { ...brushCursor, visible: false };
        }

        if (draggingFocus) {
            const pt = getCanvasNormCoords(e);
            if (!pt) return;
            adjustments = {
                ...adjustments,
                lensBlurEnabled: true,
                lensBlurAiFocus: false,
                lensBlurFocusX: pt.x,
                lensBlurFocusY: pt.y,
            };
            runDevelopRender(true);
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

    function handleCanvasPointerUp(e?: PointerEvent) {
        if (swipeStart && e && !holdingOriginal) {
            const dx = e.clientX - swipeStart.x;
            const dy = e.clientY - swipeStart.y;
            const dt = Date.now() - swipeStart.time;
            if (dt < 450 && Math.abs(dx) > 72 && Math.abs(dx) > Math.abs(dy) * 1.6) {
                navigateRelativePhoto(dx < 0 ? 1 : -1);
            }
        }
        swipeStart = null;
        clearHoldCompare();
        if (panningLoupe) panningLoupe = false;
        if (draggingSplit) draggingSplit = false;
        if (draggingFocus) {
            draggingFocus = false;
            pushHistory(adjustments, 'Set Bokeh Focus');
            runDevelopRender(false);
        }
        if (paintingBrush) {
            paintingBrush = false;
            pushHistory(adjustments, 'Brush Mask Stroke');
            runDevelopRender(false);
        }
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
        const lower = e.key.toLowerCase();
        if ((e.metaKey || e.ctrlKey) && lower === 'z') {
            e.preventDefault();
            if (e.shiftKey) handleRedo();
            else handleUndo();
        } else if (e.key === '\\') {
            e.preventDefault();
            compareMode = compareMode === 'original' ? 'off' : 'original';
        } else if (lower === 'y' && !e.metaKey && !e.ctrlKey) {
            e.preventDefault();
            compareMode = compareMode === 'split' ? 'off' : 'split';
        } else if (lower === 'j' && !e.metaKey && !e.ctrlKey) {
            e.preventDefault();
            toggleAllClipping();
        } else if (lower === 'z' && !e.metaKey && !e.ctrlKey) {
            e.preventDefault();
            cycleLoupeZoom(0.5, 0.5);
        } else if ((e.key === '+' || e.key === '=') && !e.altKey) {
            e.preventDefault();
            stepLoupeZoom(0.5);
        } else if (e.key === '-' && !e.altKey) {
            e.preventDefault();
            stepLoupeZoom(-0.5);
        } else if (e.key === '0' && !e.altKey) {
            e.preventDefault();
            resetLoupeZoom();
        } else if (lower === 'o' && !e.metaKey && !e.ctrlKey && activeTool === 'mask') {
            e.preventDefault();
            toggleMaskOverlay();
        } else if (e.key === '[' && isBrushActive) {
            e.preventDefault();
            maskBrushSize = Math.max(1.5, Number((maskBrushSize - 1.5).toFixed(1)));
        } else if (e.key === ']' && isBrushActive) {
            e.preventDefault();
            maskBrushSize = Math.min(25, Number((maskBrushSize + 1.5).toFixed(1)));
        } else if (e.key === ' ' && loupe.zoom > 1.01) {
            e.preventDefault();
            spaceHeld = true;
        } else if (e.key === 'Escape') {
            if (activeTool !== 'adjust') {
                setTool('adjust');
            } else if (loupe.zoom > 1.01) {
                resetLoupeZoom();
            }
        }
    }

    function handleKeyup(e: KeyboardEvent) {
        if (e.key === ' ') spaceHeld = false;
    }

    onMount(() => {
        webglRenderer = new WebGLDevelopRenderer();
        window.addEventListener('keydown', handleKeydown);
        window.addEventListener('keyup', handleKeyup);
        window.addEventListener('pointermove', handleCanvasPointerMove);
        window.addEventListener('pointerup', handleCanvasPointerUp);
        if (stageContainerEl && typeof ResizeObserver !== 'undefined') {
            const measure = () => {
                if (!stageContainerEl) return;
                stageBoxW = stageContainerEl.clientWidth;
                stageBoxH = stageContainerEl.clientHeight;
            };
            measure();
            stageResizeObserver = new ResizeObserver(measure);
            stageResizeObserver.observe(stageContainerEl);
        }
    });

    onDestroy(() => {
        clearHoldCompare();
        if (photo && hasSubstantiveDraftDiff(adjustments, lastSavedAdjustments)) {
            saveDarkroomDraft(photo.id, photo.filename, adjustments);
        }
        stageResizeObserver?.disconnect();
        stageResizeObserver = null;
        window.removeEventListener('keydown', handleKeydown);
        window.removeEventListener('keyup', handleKeyup);
        window.removeEventListener('pointermove', handleCanvasPointerMove);
        window.removeEventListener('pointerup', handleCanvasPointerUp);
        scrubRenderCoalescer.cancel();
        if (maskScrubRaf) cancelAnimationFrame(maskScrubRaf);
        webglRenderer?.dispose();
        webglRenderer = null;
        lastRenderedRgba = null;
        if (canvasEl) { canvasEl.width = 0; canvasEl.height = 0; }
        if (origCanvasEl) { origCanvasEl.width = 0; origCanvasEl.height = 0; }
        if (rubylithCanvasEl) { rubylithCanvasEl.width = 0; rubylithCanvasEl.height = 0; }
        unloadEditorSource();
    });

    $: brushDiameterPx = canvasEl
        ? Math.max(14, Math.round((maskBrushSize / 100) * Math.min(canvasEl.clientWidth || 600, canvasEl.clientHeight || 400) * 2))
        : 36;
</script>

<!-- Dedicated Neutral Darkroom Surface (Apple Photos Edit aesthetic — single ultra-clean header) -->
<div class="darkroom-surface flex h-full flex-col overflow-hidden" style="background: var(--bg-base); color: var(--text-primary);">
    <FramelessDragBar tone="dark" paddingClass="px-3 sm:px-5" />
    <!-- Single Minimalist Top Bar (Zero Duplicate Tools!) -->
    <!-- svelte-ignore a11y-no-static-element-interactions -->
    <header
        on:mousedown={startDragAppWindow}
        class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 sm:px-5 sm:gap-3 {$windowControlsVisible ? 'min-h-11 pt-0.5 pb-1.5' : 'min-h-14 py-2'}"
    >
        <!-- Left: Circular Back + Quiet Title -->
        <div class="flex min-w-0 items-center gap-2.5 sm:gap-3">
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
            <div class="min-w-0 max-w-[140px] sm:max-w-[220px] md:max-w-none">
                <p class="truncate text-[13px] font-semibold leading-tight sm:text-[13.5px]" style="color: var(--text-primary);">
                    {rec?.title || photo.filename}
                </p>
                <p class="hidden truncate text-[11px] sm:block" style="color: var(--text-tertiary);">
                    {exifInfo.subtitle}
                </p>
            </div>
        </div>

        <!-- Center: Quiet Floating Compare, Loupe Zoom & Undo Pill -->
        <div
            class="order-3 flex w-full items-center justify-center gap-1 overflow-x-auto rounded-full p-1 md:order-2 md:w-auto"
            style="background: var(--bg-elevated); border: 1px solid var(--border-subtle);"
        >
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:px-3"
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
                class="flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium whitespace-nowrap transition-colors sm:px-3"
                style="background: {compareMode === 'split' ? 'var(--accent-subtle)' : 'transparent'}; color: {compareMode === 'split' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                title="Split Before / After (Y)"
                on:click={() => (compareMode = compareMode === 'split' ? 'off' : 'split')}
            >
                <SplitSquareHorizontal size={13} />
                Split
            </button>
            <span class="mx-0.5 h-3.5 w-px" style="background: var(--border-subtle);" />
            <div class="flex items-center gap-0.5">
                <button
                    type="button"
                    data-loupe-zoom-out
                    disabled={loupe.zoom <= 1.01}
                    class="flex h-7 w-7 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-white/5"
                    style="color: var(--text-secondary);"
                    title="Zoom Out (-)"
                    aria-label="Zoom out"
                    on:click={() => stepLoupeZoom(-0.5)}
                >
                    <ZoomOut size={12} />
                </button>
                <button
                    type="button"
                    data-loupe-zoom
                    class="flex items-center gap-1 rounded-full px-2 py-1 font-mono-tech text-[11px] font-medium whitespace-nowrap transition-colors"
                    style="background: {loupe.zoom > 1.01 ? 'var(--accent-subtle)' : 'transparent'}; color: {loupe.zoom > 1.01 ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                    title={loupe.zoom > 1.01 ? 'Reset to Fit (0 or Z)' : 'Toggle 200% Loupe Zoom (Z)'}
                    on:click={() => cycleLoupeZoom(0.5, 0.5)}
                >
                    {loupe.zoom > 1.01 ? `${Math.round(loupe.zoom * 100)}%` : 'Fit'}
                </button>
                <button
                    type="button"
                    data-loupe-zoom-in
                    disabled={loupe.zoom >= 3.99}
                    class="flex h-7 w-7 items-center justify-center rounded-full transition-opacity disabled:opacity-30 hover:bg-white/5"
                    style="color: var(--text-secondary);"
                    title="Zoom In (+)"
                    aria-label="Zoom in"
                    on:click={() => stepLoupeZoom(0.5)}
                >
                    <ZoomIn size={12} />
                </button>
            </div>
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
        <div class="order-2 flex shrink-0 items-center gap-1.5 sm:gap-2 md:order-3">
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
                class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-colors hover:opacity-90 sm:px-3.5 sm:py-2"
                style="background: var(--bg-surface); color: var(--text-primary);"
                on:click={handleSaveEdits}
            >
                <Save size={13} />
                <span>{isSaving ? 'Saving…' : 'Save'}</span>
            </button>
            <button
                type="button"
                class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 sm:px-4 sm:py-2"
                style="background: var(--accent); color: var(--accent-on);"
                on:click={() => (showExportDialog = true)}
            >
                <Download size={13} />
                Export
            </button>
        </div>
    </header>

    <!-- Main Studio Body: Tight flush layout with zero wasted bottom space -->
    <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden px-2.5 pb-2 sm:px-3.5 lg:flex-row lg:gap-3">
        <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
            {#if pendingDraft}
                <div
                    data-draft-recovery-banner
                    class="mx-2 mb-1 flex shrink-0 items-center justify-between gap-2 rounded-xl border px-3 py-1.5 text-xs"
                    style="background: var(--accent-subtle); border-color: var(--accent); color: var(--text-primary);"
                >
                    <span class="truncate">Unsaved Darkroom draft found from an earlier session.</span>
                    <div class="flex shrink-0 items-center gap-1.5">
                        <button
                            type="button"
                            class="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                            style="background: var(--bg-elevated); color: var(--text-secondary);"
                            on:click={discardPendingDraft}
                        >
                            Discard
                        </button>
                        <button
                            type="button"
                            data-restore-draft-btn
                            class="rounded-full px-3 py-0.5 text-[11px] font-semibold"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={restorePendingDraft}
                        >
                            Restore Draft
                        </button>
                    </div>
                </div>
            {/if}
            <!-- Canvas Stage -->
            <div
                bind:this={stageContainerEl}
                class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden p-1.5 sm:p-2.5"
            >
                <div
                    bind:this={stageFrameEl}
                    data-darkroom-stage-frame
                    class="relative flex items-center justify-center overflow-hidden rounded-xl shadow-[0_24px_64px_rgba(0,0,0,0.65)]"
                    style="{stageSizeStyle} {heroStyle}"
                >
                    <div
                        class="relative h-full w-full transition-transform duration-150 ease-out"
                        style="transform: scale({loupe.zoom}) translate({loupe.panX * 100}%, {loupe.panY * 100}%); transform-origin: center center;"
                    >
                        <canvas
                            bind:this={canvasEl}
                            data-darkroom-canvas
                            on:pointerdown={handleCanvasPointerDown}
                            on:dblclick={handleCanvasDblClick}
                            on:wheel={handleCanvasWheel}
                            on:touchstart={handleCanvasTouchStart}
                            on:touchmove={handleCanvasTouchMove}
                            on:touchend={handleCanvasTouchEnd}
                            class="block h-full w-full object-contain"
                            style="cursor: {panningLoupe ? 'grabbing' : (spaceHeld || (activeTool === 'adjust' && loupe.zoom > 1.01)) ? 'grab' : activeTool === 'heal' || activeTool === 'lensblur' ? 'crosshair' : isBrushActive ? 'none' : 'default'}; opacity: {compareMode === 'original' || loadError ? 0 : 1}; touch-action: none;"
                        />

                        <!-- Rubylith Mask Coverage Overlay (O key) -->
                        <canvas
                            bind:this={rubylithCanvasEl}
                            data-rubylith-canvas
                            class="pointer-events-none absolute inset-0 z-10 h-full w-full"
                            style="opacity: {showMaskOverlay && activeTool === 'mask' && selectedMask ? 1 : 0};"
                        />

                        <!-- Original Overlay for Original / Split Curtain -->
                        <canvas
                            bind:this={origCanvasEl}
                            class="pointer-events-none absolute inset-0 h-full w-full object-contain"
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

                        <!-- Bokeh Focus Crosshair (Active whenever Focus Picker is active or Lens Blur is enabled) -->
                        {#if activeTool === 'lensblur'}
                            <div
                                data-focus-crosshair
                                class="pointer-events-none absolute z-30 -translate-x-1/2 -translate-y-1/2 transition-transform duration-75"
                                style="left: {adjustments.lensBlurFocusX * 100}%; top: {adjustments.lensBlurFocusY * 100}%;"
                            >
                                <!-- Outer focal-range ring -->
                                <div
                                    class="flex h-12 w-12 items-center justify-center rounded-full border-2 shadow-[0_0_0_2px_rgba(0,0,0,0.45)]"
                                    style="border-color: var(--accent); background: rgba(0, 0, 0, 0.16);"
                                >
                                    <div
                                        class="h-2 w-2 rounded-full shadow-sm"
                                        style="background: var(--accent);"
                                    />
                                </div>
                                <!-- Crosshair ticks -->
                                <span class="absolute left-1/2 -top-2 h-2 w-0.5 -translate-x-1/2 rounded-full" style="background: var(--accent);" />
                                <span class="absolute left-1/2 -bottom-2 h-2 w-0.5 -translate-x-1/2 rounded-full" style="background: var(--accent);" />
                                <span class="absolute -left-2 top-1/2 h-0.5 w-2 -translate-y-1/2 rounded-full" style="background: var(--accent);" />
                                <span class="absolute -right-2 top-1/2 h-0.5 w-2 -translate-y-1/2 rounded-full" style="background: var(--accent);" />
                                <!-- Live focal coordinate badge -->
                                <span class="absolute left-1/2 top-14 -translate-x-1/2 whitespace-nowrap rounded-full bg-black/75 px-2 py-0.5 font-mono-tech text-[10px] font-medium text-white backdrop-blur-md">
                                    {Math.round(adjustments.lensBlurFocusX * 100)}% · {Math.round(adjustments.lensBlurFocusY * 100)}%
                                </span>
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

                        <!-- Interactive Linear/Radial Mask Overlay -->
                        {#if activeTool === 'mask' && selectedMaskId && canvasEl}
                            <MaskingOverlay
                                masks={adjustments.masks}
                                activeMaskId={selectedMaskId}
                                previewWidth={canvasEl.clientWidth || 800}
                                previewHeight={canvasEl.clientHeight || 600}
                                on:select={(e) => {
                                    selectedMaskId = e.detail;
                                    renderRubylithCanvas();
                                }}
                                on:scrub={handleMaskOverlayScrub}
                                on:changeEnd={handleMaskOverlayEnd}
                            />
                        {/if}
                    </div>

                    <!-- Live Brush Size & Feather Ring Cursor -->
                    {#if isBrushActive && brushCursor.visible}
                        <div
                            class="pointer-events-none absolute z-40 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white/90 shadow-[0_0_0_1px_rgba(0,0,0,0.65)]"
                            style="left: {brushCursor.x}px; top: {brushCursor.y}px; width: {brushDiameterPx}px; height: {brushDiameterPx}px;"
                        >
                            <div
                                class="absolute inset-0 m-auto rounded-full border border-dashed border-white/55"
                                style="width: {Math.max(20, 100 - maskBrushFeather * 0.65)}%; height: {Math.max(20, 100 - maskBrushFeather * 0.65)}%;"
                            />
                        </div>
                    {/if}

                    <!-- Live Recipe Hover Preview Indicator -->
                    {#if previewAdjustments}
                        <span class="pointer-events-none absolute bottom-3 left-1/2 z-30 -translate-x-1/2 rounded-full bg-black/70 px-3 py-1 text-[11px] font-medium text-white backdrop-blur-md">
                            Previewing Recipe · Click to apply
                        </span>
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
                            class="rounded-full px-2.5 py-1 text-[11px] font-medium whitespace-nowrap transition-colors hover:bg-white/10"
                            style="color: var(--text-secondary);"
                            on:click={resetCropAndOrientation}
                        >
                            Reset
                        </button>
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
                        data-focus-picker-banner
                        class="absolute bottom-2 left-1/2 z-[60] flex -translate-x-1/2 items-center gap-2.5 rounded-full border px-4 py-1.5 text-xs shadow-xl backdrop-blur-xl"
                        style="background: var(--bg-glass-strong); border-color: var(--border-default); color: var(--text-primary);"
                    >
                        <span>Click or drag on the photo to set focal plane</span>
                        <button
                            type="button"
                            data-focus-picker-done
                            class="rounded-full px-2.5 py-0.5 text-[11px] font-semibold"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={() => setTool('adjust')}
                        >
                            Done
                        </button>
                    </div>
                {:else if loupe.zoom > 1.01}
                    <div
                        class="absolute bottom-2 left-1/2 z-[50] flex -translate-x-1/2 items-center gap-2 rounded-full bg-black/75 px-3 py-1 text-[11px] text-white/95 shadow-lg backdrop-blur-md"
                    >
                        <span>{Math.round(loupe.zoom * 100)}% Loupe · Drag to pan</span>
                        <button
                            type="button"
                            data-loupe-reset-fit
                            class="rounded-full px-2 py-0.5 text-[10.5px] font-semibold transition-opacity hover:opacity-90"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={resetLoupeZoom}
                        >
                            Reset to Fit
                        </button>
                    </div>
                {/if}

                {#if isLoading}
                    <div class="pointer-events-none absolute inset-0 flex items-center justify-center">
                        <span class="rounded-full bg-black/80 px-4 py-2 text-xs text-white">
                            Opening Darkroom…
                        </span>
                    </div>
                {:else if loadError}
                    <div class="absolute inset-0 flex flex-col items-center justify-center gap-3 px-6 text-center">
                        <p class="text-sm font-medium" style="color: var(--text-primary);">
                            Unable to decode photograph
                        </p>
                        <p class="max-w-xs text-xs" style="color: var(--text-tertiary);">
                            Check that “{photo.filename}” is still accessible on disk or try another photo from the filmstrip.
                        </p>
                        <button
                            type="button"
                            class="rounded-full px-4 py-1.5 text-xs font-semibold"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={() => initForPhoto(photo)}
                        >
                            Retry Decode
                        </button>
                    </div>
                {/if}
            </div>

            <!-- Compact Windowed Rounded Bottom Filmstrip (flush with bottom edge, bounded to <= 35 thumbnails) -->
            <div class="hidden h-14 shrink-0 items-center justify-center gap-1.5 overflow-x-auto px-2 py-0.5 sm:flex">
                {#each filmstripPhotos as item (item.id)}
                    {@const isCurr = item.id === photo.id}
                    <button
                        type="button"
                        class="relative h-11 w-14 shrink-0 overflow-hidden rounded-lg transition-transform duration-150"
                        style="box-shadow: {isCurr ? '0 0 0 2px var(--accent)' : 'none'}; opacity: {isCurr ? 1 : 0.58}; transform: {isCurr ? 'scale(1.04)' : 'scale(1)'};"
                        title={item.filename}
                        on:click={() => dispatch('selectPhoto', item)}
                    >
                        <GridImage
                            path={item.path}
                            overrideSrc={$editedPreviewCache[item.id] ?? null}
                            alt={item.filename}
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
            {photoSrc}
            {showShadowClipping}
            {showHighlightClipping}
            {hasShadowClip}
            {hasHighlightClip}
            {showMaskOverlay}
            bind:maskBrushSize
            bind:maskBrushFeather
            bind:healMode
            bind:healSize
            bind:healFeather
            bind:healOpacity
            {virtualCopies}
            {activeVirtualCopyId}
            photoId={photo.id}
            photoFilename={rec?.title || photo.filename}
            on:scrub={handleScrub}
            on:change={handleChange}
            on:replaceState={handleReplaceState}
            on:previewState={handlePreviewState}
            on:autoEnhance={handleAutoEnhance}
            on:resetAll={handleResetAll}
            on:selectMask={(e) => {
                selectedMaskId = e.detail;
                if (e.detail) setTool('mask');
                renderRubylithCanvas();
            }}
            on:activateTool={(e) => setTool(e.detail)}
            on:applyCropRatio={(e) => applyCropRatio(e.detail)}
            on:commitCrop={commitCrop}
            on:copySettings={handleCopySettings}
            on:pasteSettings={handlePasteSettings}
            on:toggleShadowClip={toggleShadowClipping}
            on:toggleHighlightClip={toggleHighlightClipping}
            on:toggleMaskOverlay={toggleMaskOverlay}
            on:openQrRecipeCard={() => (showRecipeCardModal = true)}
            on:createVirtualCopy={handleCreateVirtualCopy}
            on:selectVirtualCopy={handleSelectVirtualCopy}
            on:deleteVirtualCopy={handleDeleteVirtualCopy}
        />
    </div>

    {#if showExportDialog}
        <ExportDialog
            photoFilename={photo.filename}
            exporting={isExporting}
            hdrEnabled={adjustments.hdrEnabled}
            {recordingWipe}
            on:close={() => (showExportDialog = false)}
            on:export={handleExport}
            on:queueExport={handleQueueExport}
            on:exportXmp={handleExportXmp}
            on:sendToAtelier={handleSendToAtelier}
            on:exportBeforeAfterCard={handleExportBeforeAfterCard}
            on:exportBeforeAfterWipe={handleExportBeforeAfterWipe}
        />
    {/if}

    {#if showRecipeCardModal}
        <RecipeCardModal
            recipeName={filterPresets.find((p) => p.id === adjustments.activePresetId)?.name || rec?.title || 'Galleria Look'}
            subtitle={exifInfo.subtitle}
            {adjustments}
            previewCanvas={canvasEl}
            on:close={() => (showRecipeCardModal = false)}
            on:importRecipe={handleImportRecipe}
        />
    {/if}
</div>

