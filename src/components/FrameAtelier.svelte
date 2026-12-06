<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import {
        photos,
        activeFrameRecipe,
        savedFramePresets,
        editedPreviewCache,
        selectedPhotoIds,
        convertFileSource,
        openPromptDialog,
        pushToast,
        type Photo,
    } from '../lib/store';
    import { getCuratedRecord } from '../lib/tauriMock';
    import { getCenteredWindow } from '../lib/virtualGrid';
    import { getCachedThumb } from '../lib/thumbLoader';
    import GridImage from './GridImage.svelte';
    import SignaturePadModal from './SignaturePadModal.svelte';
    import FramelessDragBar from './FramelessDragBar.svelte';
    import { startDragAppWindow, windowControlsVisible } from '../lib/windowChrome';
    import {
        FRAME_TEMPLATES,
        renderFramedCanvas,
        snapWatermarkPosition,
        type FrameAspectPreset,
        type FrameExifMeta,
        type FrameRecipe,
        type FrameTemplateId,
        type WatermarkLayer,
    } from '../lib/framing/frameEngine';
    import {
        SOFT_PROOF_PROFILES,
        applySoftProofRgba,
        PRINT_SIZES,
        computePrintLayout,
        type SoftProofProfileId,
        type PrintSizeId,
    } from '../lib/framing/softProof';
    import { encodeTiff16 } from '../lib/editing/exportFormats';
    import {
        Download,
        Plus,
        Type,
        PenTool,
        ImagePlus,
        Trash2,
        Bookmark,
        Eye,
        EyeOff,
        SlidersHorizontal,
        Layers,
        Feather,
        Printer,
    } from 'lucide-svelte';

    export let photo: Photo;

    const dispatch = createEventDispatcher<{
        selectPhoto: Photo;
        openDarkroom: Photo;
    }>();

    let canvasEl: HTMLCanvasElement;
    let sourceImg: HTMLImageElement | null = null;
    let loadedPhotoKey = '';
    let loadedLogos: Record<string, HTMLImageElement> = {};
    let renderRaf = 0;

    let exif: FrameExifMeta = {
        camera: '',
        lens: '',
        focalLength: '',
        aperture: '',
        shutter: '',
        iso: '',
        dateTaken: '',
        location: '',
        title: '',
        filmStock: '',
    };

    type AtelierTabId = 'frame' | 'print' | 'exif' | 'watermark' | 'presets';
    let activePanel: AtelierTabId = 'frame';
    let selectedWatermarkId: string | null = null;
    let draggingWatermarkId: string | null = null;
    let snapGuideX = false;
    let snapGuideY = false;
    let logoInput: HTMLInputElement;
    let showSignaturePad = false;
    let batchFraming = false;
    let batchStatus = '';

    // Print Lab state (soft proofing, out-of-gamut highlight, 300 DPI sizing & crop marks)
    let printSizeId: PrintSizeId = 'original';
    let printDpi = 300;
    let includeBleedAndCropMarks = false;
    let softProofId: SoftProofProfileId = 'off';
    let showGamutWarning = false;
    let outOfGamutPct = 0;

    const ATELIER_TABS: Array<{ id: AtelierTabId; label: string }> = [
        { id: 'frame', label: 'Frames' },
        { id: 'print', label: 'Print' },
        { id: 'exif', label: 'EXIF' },
        { id: 'watermark', label: 'Mark' },
        { id: 'presets', label: 'Presets' },
    ];
    const WM_FONTS: Array<WatermarkLayer['fontFamily']> = ['serif', 'sans', 'mono', 'script'];
    const ASPECTS: FrameAspectPreset[] = ['original', '4:5', '1:1', '3:2', '16:9'];
    const PAPER_SWATCHES = [
        { name: 'Warm Ivory', paper: '#FBF9F5', ink: '#17171A' },
        { name: 'Museum Cotton', paper: '#EFECE5', ink: '#1E1D1B' },
        { name: 'Linen Sand', paper: '#E8E0D1', ink: '#26211B' },
        { name: 'Obsidian Slate', paper: '#141519', ink: '#F3EFE6' },
        { name: 'Darkroom Black', paper: '#0B0B0D', ink: '#E3B05C' },
    ];

    function inputVal(e: Event): string {
        return (e.currentTarget as HTMLInputElement).value;
    }

    function inputNum(e: Event): number {
        return Number((e.currentTarget as HTMLInputElement).value);
    }

    function inputChecked(e: Event): boolean {
        return (e.currentTarget as HTMLInputElement).checked;
    }

    $: recipe = $activeFrameRecipe;
    $: activeWm = recipe.watermarks.find((w) => w.id === selectedWatermarkId) ?? recipe.watermarks[0] ?? null;
    $: photoSrc = $editedPreviewCache[photo.id] || convertFileSource(photo.path);

    $: if (photo && `${photo.id}:${photoSrc}` !== loadedPhotoKey) {
        loadedPhotoKey = `${photo.id}:${photoSrc}`;
        loadPhotoForAtelier(photo, photoSrc);
    }

    function computeBleedPadPx(innerW: number, innerH: number): number {
        const innerMin = Math.max(1, Math.min(innerW, innerH));
        const trimMin = Math.max(1, Math.min(printLayout.trimWidthPx, printLayout.trimHeightPx));
        const ratio = printLayout.bleedPx > 0 ? printLayout.bleedPx / trimMin : 0.032;
        return Math.max(14, Math.round(innerMin * ratio));
    }

    function composeBleedAndCropCanvas(innerCanvas: HTMLCanvasElement): HTMLCanvasElement {
        const bleedPad = computeBleedPadPx(innerCanvas.width, innerCanvas.height);
        const outer = document.createElement('canvas');
        outer.width = innerCanvas.width + bleedPad * 2;
        outer.height = innerCanvas.height + bleedPad * 2;
        const octx = outer.getContext('2d', { willReadFrequently: true });
        if (!octx) return innerCanvas;

        octx.fillStyle = recipe.paperColor || '#ffffff';
        octx.fillRect(0, 0, outer.width, outer.height);
        octx.drawImage(innerCanvas, bleedPad, bleedPad);

        // Place trim marks cleanly in the outer bleed zone (never cutting across the artwork)
        octx.save();
        octx.strokeStyle = 'rgba(20, 20, 20, 0.72)';
        octx.lineWidth = Math.max(1.5, Math.round(bleedPad / 18));
        const gap = Math.max(4, Math.round(bleedPad * 0.22));
        const markLen = Math.max(8, bleedPad - gap - 2);
        const trimCorners: Array<[number, number, number, number]> = [
            [bleedPad, bleedPad, -1, -1],
            [outer.width - bleedPad, bleedPad, 1, -1],
            [bleedPad, outer.height - bleedPad, -1, 1],
            [outer.width - bleedPad, outer.height - bleedPad, 1, 1],
        ];
        for (const [cx, cy, dx, dy] of trimCorners) {
            octx.beginPath();
            octx.moveTo(cx + dx * gap, cy);
            octx.lineTo(cx + dx * (gap + markLen), cy);
            octx.moveTo(cx, cy + dy * gap);
            octx.lineTo(cx, cy + dy * (gap + markLen));
            octx.stroke();
        }
        octx.restore();
        return outer;
    }

    function scheduleFrameRender() {
        if (renderRaf || !canvasEl || !sourceImg) return;
        renderRaf = requestAnimationFrame(() => {
            renderRaf = 0;
            if (!canvasEl || !sourceImg) return;

            if (includeBleedAndCropMarks) {
                const inner = document.createElement('canvas');
                renderFramedCanvas(inner, sourceImg, recipe, exif, 1400, loadedLogos, printAspectRatio);
                const ictx = inner.getContext('2d', { willReadFrequently: true });
                if (ictx && softProofId !== 'off') {
                    const imgData = ictx.getImageData(0, 0, inner.width, inner.height);
                    const stats = applySoftProofRgba(imgData.data, softProofId, showGamutWarning);
                    outOfGamutPct = stats.outOfGamutPercent;
                    ictx.putImageData(imgData, 0, 0);
                } else {
                    outOfGamutPct = 0;
                }
                const outer = composeBleedAndCropCanvas(inner);
                canvasEl.width = outer.width;
                canvasEl.height = outer.height;
                const dctx = canvasEl.getContext('2d');
                dctx?.drawImage(outer, 0, 0);
                inner.width = 0;
                inner.height = 0;
                if (outer !== inner) {
                    outer.width = 0;
                    outer.height = 0;
                }
            } else {
                renderFramedCanvas(canvasEl, sourceImg, recipe, exif, 1400, loadedLogos, printAspectRatio);
                const ctx = canvasEl.getContext('2d', { willReadFrequently: true });
                if (ctx && softProofId !== 'off') {
                    const imgData = ctx.getImageData(0, 0, canvasEl.width, canvasEl.height);
                    const stats = applySoftProofRgba(imgData.data, softProofId, showGamutWarning);
                    outOfGamutPct = stats.outOfGamutPercent;
                    ctx.putImageData(imgData, 0, 0);
                } else {
                    outOfGamutPct = 0;
                }
            }
        });
    }

    $: printLayout = computePrintLayout(
        printSizeId,
        sourceImg?.naturalWidth || photo.width || 3000,
        sourceImg?.naturalHeight || photo.height || 2000,
        printDpi,
        includeBleedAndCropMarks,
    );
    $: printAspectRatio =
        printSizeId === 'original'
            ? undefined
            : printLayout.trimWidthPx / Math.max(1, printLayout.trimHeightPx);

    $: if (canvasEl && sourceImg && recipe && exif && (softProofId || !softProofId) && (showGamutWarning || !showGamutWarning) && (includeBleedAndCropMarks || !includeBleedAndCropMarks) && (printAspectRatio || !printAspectRatio)) {
        scheduleFrameRender();
    }

    $: activePhotoIdx = Math.max(0, $photos.findIndex((p) => p.id === photo.id));
    $: railWindow = getCenteredWindow($photos.length, activePhotoIdx, 60);
    $: railPhotos = $photos.slice(railWindow.start, railWindow.end);

    function humanizeFilename(name: string): string {
        return name
            .replace(/\.[^/.]+$/, '')
            .replace(/[_-]+/g, ' ')
            .replace(/\s+/g, ' ')
            .trim();
    }

    function buildExifMeta(p: Photo): FrameExifMeta {
        const rec = getCuratedRecord(p.id);
        const desktopCamera = [p.cameraMake, p.cameraModel].filter(Boolean).join(' ').trim();
        const rawIso = p.iso ?? rec?.iso;
        return {
            camera: desktopCamera || rec?.camera || '',
            lens: p.lens || rec?.lens || '',
            focalLength: p.focalLength || rec?.focalLength || '',
            aperture: p.aperture || rec?.aperture || '',
            shutter: p.shutterSpeed || rec?.shutterSpeed || '',
            iso: rawIso ? String(rawIso) : '',
            dateTaken: (p.takenAt || '').slice(0, 10),
            location: rec?.location || p.source || p.folderRel || '',
            title: rec?.title || humanizeFilename(p.filename),
            filmStock: rec?.filmStock || '',
        };
    }

    function loadImgAsync(src: string): Promise<HTMLImageElement | null> {
        return new Promise((resolve) => {
            if (!src) {
                resolve(null);
                return;
            }
            const needsCors = !src.startsWith('blob:') && !src.startsWith('data:');
            const img = new Image();
            if (needsCors) img.crossOrigin = 'anonymous';
            img.onload = () => resolve(img);
            img.onerror = () => {
                if (needsCors) {
                    const retry = new Image();
                    retry.onload = () => resolve(retry);
                    retry.onerror = () => resolve(null);
                    retry.src = src;
                } else {
                    resolve(null);
                }
            };
            img.src = src;
        });
    }

    async function loadPhotoForAtelier(p: Photo, src: string) {
        const nextExif = buildExifMeta(p);
        exif = nextExif;
        const targetKey = `${p.id}:${src}`;
        // Paint cached thumbnail immediately while full-res decodes in background
        const cachedThumb = !$editedPreviewCache[p.id] ? getCachedThumb(p.path) : null;
        if (cachedThumb && cachedThumb !== src) {
            loadImgAsync(cachedThumb).then((thumbImg) => {
                if (thumbImg && loadedPhotoKey === targetKey && sourceImg !== thumbImg) {
                    if (!sourceImg || sourceImg.src !== src) {
                        sourceImg = thumbImg;
                        scheduleFrameRender();
                    }
                }
            });
        }
        const img = await loadImgAsync(src);
        if (!img || loadedPhotoKey !== targetKey) return;
        sourceImg = img;
        scheduleFrameRender();
    }

    function updateRecipe(patch: Partial<FrameRecipe>) {
        activeFrameRecipe.update((r) => ({ ...r, ...patch }));
    }

    function selectTemplate(id: FrameTemplateId) {
        const t = FRAME_TEMPLATES.find((x) => x.id === id);
        if (!t) return;
        updateRecipe({
            template: t.id,
            paperColor: t.defaultPaper,
            inkColor: t.defaultInk,
            accentColor: t.defaultAccent,
            borderWidth: t.defaultBorder,
            bottomChinExtra: t.defaultChin,
        });
    }

    function addWatermark(kind: 'text' | 'signature') {
        const wm: WatermarkLayer = {
            id: `wm-${Date.now()}`,
            kind,
            text: kind === 'signature' ? 'A. Studio' : '© GALLERIA ARCHIVE',
            x: 0.5,
            y: kind === 'signature' ? 0.84 : 0.88,
            scale: kind === 'signature' ? 1.15 : 0.72,
            opacity: 0.78,
            rotation: kind === 'signature' ? -4 : 0,
            color: recipe.inkColor,
            fontFamily: kind === 'signature' ? 'script' : 'mono',
            blendMode: 'source-over',
            visible: true,
        };
        updateRecipe({ watermarks: [...recipe.watermarks, wm] });
        selectedWatermarkId = wm.id;
        activePanel = 'watermark';
    }

    function handleLogoUpload(e: Event) {
        const file = (e.target as HTMLInputElement).files?.[0];
        if (!file) return;
        const reader = new FileReader();
        reader.onload = () => {
            const dataUrl = String(reader.result || '');
            const id = `wm-logo-${Date.now()}`;
            const img = new Image();
            img.onload = () => {
                loadedLogos = { ...loadedLogos, [id]: img };
                const wm: WatermarkLayer = {
                    id,
                    kind: 'logo',
                    text: file.name,
                    logoDataUrl: dataUrl,
                    x: 0.86,
                    y: 0.86,
                    scale: 0.9,
                    opacity: 0.85,
                    rotation: 0,
                    color: '#ffffff',
                    fontFamily: 'sans',
                    blendMode: 'source-over',
                    visible: true,
                };
                updateRecipe({ watermarks: [...recipe.watermarks, wm] });
                selectedWatermarkId = id;
                pushToast('Added custom PNG logo watermark', 'success');
            };
            img.src = dataUrl;
        };
        reader.readAsDataURL(file);
    }

    function handleSignatureCommit(e: CustomEvent<{ dataUrl: string; inkColor: string }>) {
        const { dataUrl, inkColor } = e.detail;
        const id = `wm-sig-${Date.now()}`;
        const img = new Image();
        img.onload = () => {
            loadedLogos = { ...loadedLogos, [id]: img };
            const isLightInk = inkColor.toLowerCase() === '#fbf9f5';
            const hasChin = recipe.bottomChinExtra >= 0.04;
            const wm: WatermarkLayer = {
                id,
                kind: 'logo',
                text: 'Handwritten Signature',
                logoDataUrl: dataUrl,
                x: !isLightInk && hasChin ? 0.5 : 0.82,
                y: !isLightInk && hasChin ? 0.915 : 0.85,
                scale: !isLightInk && hasChin ? 0.95 : 0.88,
                opacity: 0.92,
                rotation: -2,
                color: inkColor,
                fontFamily: 'script',
                blendMode: 'source-over',
                visible: true,
            };
            updateRecipe({ watermarks: [...recipe.watermarks, wm] });
            selectedWatermarkId = id;
            activePanel = 'watermark';
            pushToast('Added handwritten signature to print', 'success');
        };
        img.src = dataUrl;
    }

    function updateWatermark(id: string, patch: Partial<WatermarkLayer>) {
        updateRecipe({
            watermarks: recipe.watermarks.map((w) => (w.id === id ? { ...w, ...patch } : w)),
        });
    }

    function deleteWatermark(id: string) {
        const next = recipe.watermarks.filter((w) => w.id !== id);
        updateRecipe({ watermarks: next });
        if (selectedWatermarkId === id) selectedWatermarkId = next[0]?.id ?? null;
    }

    // Direct canvas drag for watermark positioning with magnetic center/edge snap guides
    function handleCanvasPointerDown(e: PointerEvent) {
        if (!canvasEl || recipe.watermarks.length === 0) return;
        const rect = canvasEl.getBoundingClientRect();
        const nx = (e.clientX - rect.left) / rect.width;
        const ny = (e.clientY - rect.top) / rect.height;

        let closest: WatermarkLayer | null = null;
        let minDist = 0.14;
        for (const wm of recipe.watermarks) {
            if (!wm.visible) continue;
            const d = Math.hypot(wm.x - nx, wm.y - ny);
            if (d < minDist) {
                minDist = d;
                closest = wm;
            }
        }
        if (closest) {
            selectedWatermarkId = closest.id;
            draggingWatermarkId = closest.id;
        }
    }

    function handleWindowPointerMove(e: PointerEvent) {
        if (!draggingWatermarkId || !canvasEl) return;
        const rect = canvasEl.getBoundingClientRect();
        const rawX = (e.clientX - rect.left) / rect.width;
        const rawY = (e.clientY - rect.top) / rect.height;
        const snapped = snapWatermarkPosition(rawX, rawY);
        snapGuideX = snapped.snappedX;
        snapGuideY = snapped.snappedY;
        updateWatermark(draggingWatermarkId, { x: snapped.x, y: snapped.y });
    }

    function handleWindowPointerUp() {
        draggingWatermarkId = null;
        snapGuideX = false;
        snapGuideY = false;
    }

    async function saveCurrentAsPreset() {
        const name = await openPromptDialog({
            title: 'Save Frame Preset',
            message: 'Save this EXIF border, paper tone, and watermark setup for one-click reuse.',
            placeholder: 'e.g. Leica Ivory + Signature',
            confirmLabel: 'Save Preset',
        });
        if (!name) return;
        const copy: FrameRecipe = JSON.parse(JSON.stringify(recipe));
        copy.id = `frame-${Date.now()}`;
        copy.name = name;
        savedFramePresets.update((list) => [copy, ...list]);
        pushToast(`Saved frame preset "${name}"`, 'success');
    }

    function exportFramedPrint(format: 'png' | 'jpeg' | 'tiff16') {
        if (!sourceImg) return;
        const innerCanvas = document.createElement('canvas');
        const targetEdge =
            printSizeId === 'original'
                ? 2600
                : Math.min(6000, Math.max(printLayout.totalWidthPx, printLayout.totalHeightPx));
        renderFramedCanvas(innerCanvas, sourceImg, recipe, exif, targetEdge, loadedLogos, printAspectRatio);

        let exportCanvas = innerCanvas;
        if (includeBleedAndCropMarks) {
            const outer = composeBleedAndCropCanvas(innerCanvas);
            if (outer !== innerCanvas) {
                innerCanvas.width = 0;
                innerCanvas.height = 0;
                exportCanvas = outer;
            }
        }

        const ctx = exportCanvas.getContext('2d', { willReadFrequently: true });
        const stem = (exif.title || photo.filename).toLowerCase().replace(/[^a-z0-9]+/g, '_');

        if (format === 'tiff16' && ctx) {
            const imgData = ctx.getImageData(0, 0, exportCanvas.width, exportCanvas.height);
            const tiffBytes = encodeTiff16(
                exportCanvas.width,
                exportCanvas.height,
                imgData.data,
                'adobe-rgb',
                printDpi,
            );
            const blob = new Blob([tiffBytes.buffer as ArrayBuffer], { type: 'image/tiff' });
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = `${stem}_${recipe.template}_16bit_adobeRGB.tif`;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(url), 1000);
            exportCanvas.width = 0;
            exportCanvas.height = 0;
            pushToast(`Exported 16-bit Adobe RGB TIFF (${printDpi} DPI)`, 'success');
            return;
        }

        const mime = format === 'png' ? 'image/png' : 'image/jpeg';
        const url = exportCanvas.toDataURL(mime, 0.95);
        exportCanvas.width = 0;
        exportCanvas.height = 0;
        const a = document.createElement('a');
        a.href = url;
        a.download = `${stem}_${recipe.template}.${format === 'jpeg' ? 'jpg' : 'png'}`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        pushToast(`Exported HiDPI framed ${format.toUpperCase()} print`, 'success');
    }

    async function handleBatchFrame() {
        if (batchFraming) return;
        const selectedIds = Array.from($selectedPhotoIds);
        const targets =
            selectedIds.length > 0
                ? $photos.filter((p) => selectedIds.includes(p.id))
                : $photos.slice(0, Math.min(3, $photos.length));
        if (targets.length === 0) return;

        batchFraming = true;
        let done = 0;
        try {
            const outCanvas = document.createElement('canvas');
            for (const item of targets) {
                batchStatus = `Framing ${done + 1}/${targets.length}…`;
                const src = $editedPreviewCache[item.id] || convertFileSource(item.path);
                const img = await loadImgAsync(src);
                if (!img) continue;
                const itemExif = buildExifMeta(item);
                renderFramedCanvas(outCanvas, img, recipe, itemExif, 2200, loadedLogos, printAspectRatio);
                const url = outCanvas.toDataURL('image/jpeg', 0.94);
                const a = document.createElement('a');
                a.href = url;
                const stem = (itemExif.title || item.filename).toLowerCase().replace(/[^a-z0-9]+/g, '_');
                a.download = `${stem}_${recipe.template}.jpg`;
                document.body.appendChild(a);
                a.click();
                a.remove();
                done++;
                await new Promise((r) => setTimeout(r, 180));
            }
            pushToast(`Batch framed ${done} photograph${done === 1 ? '' : 's'}`, 'success');
        } finally {
            batchFraming = false;
            batchStatus = '';
        }
    }

    onMount(() => {
        window.addEventListener('pointermove', handleWindowPointerMove);
        window.addEventListener('pointerup', handleWindowPointerUp);
    });

    onDestroy(() => {
        window.removeEventListener('pointermove', handleWindowPointerMove);
        window.removeEventListener('pointerup', handleWindowPointerUp);
        if (renderRaf) cancelAnimationFrame(renderRaf);
        sourceImg = null;
        loadedLogos = {};
        if (canvasEl) {
            canvasEl.width = 0;
            canvasEl.height = 0;
        }
    });
</script>

<div class="flex h-full flex-col overflow-hidden" style="background: var(--bg-base);">
    <FramelessDragBar paddingClass="px-3.5 sm:px-5" />
    <div class="flex min-h-0 flex-1 flex-col overflow-hidden lg:flex-row">
    <!-- Responsive Photo Rail (Horizontal strip on mobile/tablet, Vertical rail on desktop) -->
    <nav
        class="flex w-full shrink-0 flex-row items-center gap-2 overflow-x-auto px-3 py-2 lg:h-full lg:w-[88px] lg:flex-col lg:overflow-x-hidden lg:overflow-y-auto {$windowControlsVisible ? 'lg:pt-1.5 lg:pb-4' : 'lg:py-4'}"
        style="background: var(--bg-base);"
        aria-label="Choose photo to frame"
    >
        {#each railPhotos as item (item.id)}
            {@const active = item.id === photo.id}
            <button
                type="button"
                class="relative h-11 w-11 shrink-0 overflow-hidden rounded-xl transition-transform duration-150 lg:h-14 lg:w-14 lg:rounded-2xl {active ? 'ring-2 ring-offset-2 scale-[1.03]' : 'opacity-70 hover:opacity-100'}"
                style="--tw-ring-color: var(--accent); --tw-ring-offset-color: var(--bg-base);"
                on:click={() => dispatch('selectPhoto', item)}
            >
                <GridImage
                    path={item.path}
                    overrideSrc={$editedPreviewCache[item.id] || null}
                    alt={item.filename}
                    imgClass="block h-full w-full object-cover"
                />
            </button>
        {/each}
    </nav>

    <!-- Center Framed Artwork Stage -->
    <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <!-- Minimal Airy Action Row -->
        <!-- svelte-ignore a11y-no-static-element-interactions -->
        <div
            on:mousedown={startDragAppWindow}
            class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-3 sm:px-5 {$windowControlsVisible ? 'min-h-10 py-1 lg:h-11' : 'min-h-12 py-1.5 lg:h-14'}"
        >
            <div class="flex min-w-0 items-baseline gap-2">
                <h2 class="font-display text-base font-semibold tracking-tight whitespace-nowrap sm:text-lg" style="color: var(--text-primary);">
                    Frame
                </h2>
                <span class="hidden truncate text-xs font-medium sm:inline" style="color: var(--text-tertiary);">
                    {exif.title} · {recipe.aspect.toUpperCase()}{#if softProofId !== 'off'} · Proof: {SOFT_PROOF_PROFILES.find((p) => p.id === softProofId)?.shortName}{/if}
                </span>
            </div>

            <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5 sm:py-2"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    on:click={() => dispatch('openDarkroom', photo)}
                >
                    <SlidersHorizontal size={13} />
                    <span class="hidden sm:inline">Darkroom</span>
                </button>
                <button
                    type="button"
                    data-batch-frame
                    disabled={batchFraming}
                    class="hidden items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 disabled:opacity-50 md:flex"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    title="Apply this frame recipe to selected photos (or first 3 photos)"
                    on:click={handleBatchFrame}
                >
                    <Layers size={13} />
                    {batchFraming ? batchStatus || 'Batching…' : `Batch Frame${$selectedPhotoIds.size > 0 ? ` (${$selectedPhotoIds.size})` : ''}`}
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium whitespace-nowrap transition-opacity hover:opacity-85 sm:px-3.5 sm:py-2"
                    style="background: var(--bg-surface); color: var(--text-primary);"
                    on:click={() => exportFramedPrint('jpeg')}
                >
                    <Download size={13} />
                    JPG
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 sm:px-4 sm:py-2"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => exportFramedPrint('png')}
                >
                    <Download size={13} />
                    PNG
                </button>
            </div>
        </div>

        <!-- Centered Archival Stage -->
        <div class="relative flex min-h-0 flex-1 items-center justify-center overflow-hidden px-4 pb-2 pt-1 lg:px-8 lg:pb-24 lg:pt-2">
            <div class="relative inline-flex max-h-full max-w-full items-center justify-center">
                <canvas
                    bind:this={canvasEl}
                    on:pointerdown={handleCanvasPointerDown}
                    class="block max-h-[30vh] max-w-full rounded-md shadow-[0_24px_64px_rgba(15,23,42,0.22)] sm:max-h-[36vh] lg:max-h-[calc(100vh-190px)]"
                    style="cursor: {recipe.watermarks.length > 0 ? 'move' : 'default'};"
                />

                <!-- Magnetic Snap Guides while dragging watermarks -->
                {#if snapGuideX}
                    <div class="pointer-events-none absolute inset-y-0 left-1/2 w-px -translate-x-1/2" style="background: var(--accent);" />
                {/if}
                {#if snapGuideY}
                    <div class="pointer-events-none absolute inset-x-0 top-1/2 h-px -translate-y-1/2" style="background: var(--accent);" />
                {/if}
            </div>

            {#if recipe.watermarks.length > 0}
                <span
                    class="pointer-events-none absolute bottom-[88px] left-1/2 hidden -translate-x-1/2 rounded-full px-3 py-1 text-[11px] font-medium lg:inline-block"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                >
                    Drag watermark directly on print
                </span>
            {/if}
        </div>
    </div>

    <!-- Floating M3 Expressive Inspector (Bottom sheet on mobile/tablet with BottomPill clearance, Right panel on desktop) -->
    <aside
        class="mx-3 mb-20 flex h-[38vh] shrink-0 flex-col overflow-hidden rounded-3xl border shadow-sm lg:m-3 lg:ml-0 lg:h-auto lg:w-[340px]"
        style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
        <!-- 5 Inspector Tabs -->
        <div class="shrink-0 p-3 pb-2">
            <div class="grid grid-cols-5 gap-1 rounded-2xl p-1" style="background: var(--bg-surface);">
                {#each ATELIER_TABS as tab}
                    <button
                        type="button"
                        data-atelier-tab={tab.id}
                        class="rounded-xl py-1.5 text-[11px] font-semibold transition-all"
                        style="background: {activePanel === tab.id ? 'var(--bg-elevated)' : 'transparent'}; color: {activePanel === tab.id ? 'var(--accent-text)' : 'var(--text-tertiary)'}; box-shadow: {activePanel === tab.id ? '0 2px 8px rgba(0,0,0,0.06)' : 'none'};"
                        on:click={() => (activePanel = tab.id)}
                    >
                        {tab.label}
                    </button>
                {/each}
            </div>
        </div>

        <div class="flex-1 space-y-5 overflow-y-auto px-4 pb-5 pt-2">
            {#if activePanel === 'print'}
                <!-- Print Lab: Paper Soft Proofing, Gamut Check & 300 DPI Physical Sizing -->
                <div class="space-y-4">
                    <div>
                        <span class="mb-2 block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                            Paper Soft Proofing
                        </span>
                        <div class="space-y-1.5">
                            {#each SOFT_PROOF_PROFILES as prof (prof.id)}
                                <button
                                    type="button"
                                    data-soft-proof={prof.id}
                                    class="flex w-full items-center justify-between rounded-xl border px-3 py-2 text-left transition-all"
                                    style="background: {softProofId === prof.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {softProofId === prof.id ? 'var(--accent)' : 'transparent'};"
                                    on:click={() => (softProofId = prof.id)}
                                >
                                    <div class="min-w-0 pr-2">
                                        <div class="truncate text-xs font-semibold" style="color: var(--text-primary);">{prof.name}</div>
                                        <div class="truncate text-[10.5px]" style="color: var(--text-tertiary);">{prof.description}</div>
                                    </div>
                                    <span
                                        class="h-4 w-4 shrink-0 rounded-full border border-black/15"
                                        style="background: rgb({Math.round(prof.paperWhite[0] * 255)}, {Math.round(prof.paperWhite[1] * 255)}, {Math.round(prof.paperWhite[2] * 255)});"
                                    />
                                </button>
                            {/each}
                        </div>

                        {#if softProofId !== 'off'}
                            <div class="mt-2.5 flex items-center justify-between rounded-xl px-3 py-2" style="background: var(--bg-surface);">
                                <div>
                                    <div class="text-xs font-medium" style="color: var(--text-primary);">Out-of-Gamut Overlay</div>
                                    <div class="font-mono-tech text-[10.5px] tabular-nums" style="color: {outOfGamutPct > 2 ? '#e11d48' : 'var(--text-tertiary)'};">
                                        {outOfGamutPct.toFixed(1)}% pixels exceed substrate gamut
                                    </div>
                                </div>
                                <input
                                    type="checkbox"
                                    checked={showGamutWarning}
                                    data-gamut-warning-toggle
                                    on:change={(e) => (showGamutWarning = inputChecked(e))}
                                    class="h-4 w-4 accent-[var(--accent)]"
                                />
                            </div>
                        {/if}
                    </div>

                    <div>
                        <span class="mb-2 block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                            Physical Print Size ({printDpi} DPI)
                        </span>
                        <div class="grid grid-cols-2 gap-1.5">
                            {#each PRINT_SIZES as sz (sz.id)}
                                <button
                                    type="button"
                                    data-print-size={sz.id}
                                    class="rounded-xl border px-2.5 py-2 text-left transition-all"
                                    style="background: {printSizeId === sz.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {printSizeId === sz.id ? 'var(--accent)' : 'transparent'};"
                                    on:click={() => (printSizeId = sz.id)}
                                >
                                    <div class="text-xs font-semibold" style="color: var(--text-primary);">{sz.label}</div>
                                    <div class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">{sz.metricLabel}</div>
                                </button>
                            {/each}
                        </div>

                        <div class="mt-2.5 space-y-1.5 rounded-xl border p-3" style="background: var(--bg-base); border-color: var(--border-subtle);">
                            <div class="flex items-center justify-between text-[11px]">
                                <span style="color: var(--text-tertiary);">Output Dimensions</span>
                                <span class="font-mono-tech font-medium tabular-nums" style="color: var(--text-primary);">
                                    {printLayout.totalWidthPx} × {printLayout.totalHeightPx} px
                                </span>
                            </div>
                            <div class="flex items-center justify-between text-[11px]">
                                <span style="color: var(--text-tertiary);">Effective Density</span>
                                <span class="font-mono-tech font-semibold tabular-nums" style="color: var(--accent-text);">
                                    {printLayout.effectiveDpi} DPI · {printLayout.qualityVerdict}
                                </span>
                            </div>
                        </div>

                        <label class="mt-2.5 flex cursor-pointer items-center justify-between rounded-xl px-3 py-2" style="background: var(--bg-surface);">
                            <div>
                                <div class="text-xs font-medium" style="color: var(--text-primary);">1/8&quot; Bleed &amp; Crop Marks</div>
                                <div class="text-[10.5px]" style="color: var(--text-tertiary);">Draws archival trim guides onto print output</div>
                            </div>
                            <input
                                type="checkbox"
                                checked={includeBleedAndCropMarks}
                                data-crop-marks-toggle
                                on:change={(e) => (includeBleedAndCropMarks = inputChecked(e))}
                                class="h-4 w-4 accent-[var(--accent)]"
                            />
                        </label>
                    </div>

                    <button
                        type="button"
                        data-export-tiff16
                        class="flex w-full items-center justify-center gap-2 rounded-xl py-2.5 text-xs font-semibold transition-opacity hover:opacity-90"
                        style="background: var(--accent); color: var(--accent-on);"
                        on:click={() => exportFramedPrint('tiff16')}
                    >
                        <Printer size={14} />
                        Export 16-Bit Print TIFF (Adobe RGB)
                    </button>
                </div>
            {:else if activePanel === 'frame'}
                <!-- 8 EXIF Camera Frame Templates -->
                <div>
                    <span class="mb-2.5 block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                        Archival Frames
                    </span>
                    <div class="grid grid-cols-2 gap-2">
                        {#each FRAME_TEMPLATES as tmpl (tmpl.id)}
                            {@const active = recipe.template === tmpl.id}
                            <button
                                type="button"
                                data-frame-template={tmpl.id}
                                class="rounded-2xl border p-3 text-left transition-all"
                                style="background: {active ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {active ? 'var(--accent)' : 'transparent'};"
                                on:click={() => selectTemplate(tmpl.id)}
                            >
                                <div class="flex items-center justify-between gap-1">
                                    <span class="truncate text-xs font-semibold" style="color: var(--text-primary);">
                                        {tmpl.name}
                                    </span>
                                    <span
                                        class="h-3.5 w-3.5 shrink-0 rounded-full border border-black/15"
                                        style="background: {tmpl.defaultPaper};"
                                    />
                                </div>
                                <p class="mt-1 line-clamp-1 text-[10.5px]" style="color: var(--text-tertiary);">
                                    {tmpl.subtitle}
                                </p>
                            </button>
                        {/each}
                    </div>
                </div>

                <!-- Output Aspect Lock -->
                <div>
                    <span class="font-mono-tech mb-2 block text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                        Print Aspect Ratio
                    </span>
                    <div class="grid grid-cols-5 gap-1">
                        {#each ASPECTS as asp}
                            <button
                                type="button"
                                class="rounded border py-1.5 font-mono-tech text-[10.5px] uppercase transition-colors"
                                style="background: {recipe.aspect === asp ? 'var(--accent-subtle)' : 'var(--bg-base)'}; border-color: {recipe.aspect === asp ? 'var(--accent)' : 'var(--border-subtle)'}; color: {recipe.aspect === asp ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                on:click={() => updateRecipe({ aspect: asp })}
                            >
                                {asp === 'original' ? 'Auto' : asp}
                            </button>
                        {/each}
                    </div>
                </div>

                <!-- Paper Stock Swatches -->
                <div>
                    <span class="font-mono-tech mb-2 block text-[10px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                        Paper Stock &amp; Ink
                    </span>
                    <div class="flex flex-wrap gap-1.5">
                        {#each PAPER_SWATCHES as sw}
                            <button
                                type="button"
                                class="flex items-center gap-1.5 rounded border px-2 py-1 text-[11px]"
                                style="background: var(--bg-base); border-color: {recipe.paperColor === sw.paper ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-secondary);"
                                on:click={() => updateRecipe({ paperColor: sw.paper, inkColor: sw.ink })}
                            >
                                <span class="h-3 w-3 rounded-full border border-white/20" style="background: {sw.paper};" />
                                {sw.name}
                            </button>
                        {/each}
                    </div>
                </div>

                <!-- Border & Texture Sliders -->
                <div class="space-y-3 border-t pt-4" style="border-color: var(--border-subtle);">
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Border Width</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.borderWidth}</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Border Width"
                            min="0"
                            max="100"
                            value={recipe.borderWidth}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ borderWidth: inputNum(e) })}
                        />
                    </div>
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Bottom Chin</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.bottomChinExtra}</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Bottom Chin"
                            min="0"
                            max="100"
                            value={recipe.bottomChinExtra}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ bottomChinExtra: inputNum(e) })}
                        />
                    </div>
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Photo Corners</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.photoCornerRadius ?? 0}px</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Photo Corners"
                            min="0"
                            max="40"
                            value={recipe.photoCornerRadius ?? 0}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ photoCornerRadius: inputNum(e) })}
                        />
                    </div>
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Inner Keyline</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.innerBorderWidth ?? 0}px</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Inner Keyline"
                            min="0"
                            max="10"
                            step="0.5"
                            value={recipe.innerBorderWidth ?? 0}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ innerBorderWidth: inputNum(e) })}
                        />
                    </div>
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Print Drop Shadow</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.shadowStrength}%</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Print Drop Shadow"
                            min="0"
                            max="100"
                            value={recipe.shadowStrength}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ shadowStrength: inputNum(e) })}
                        />
                    </div>
                    <div>
                        <div class="mb-1 flex justify-between text-[11px]">
                            <span style="color: var(--text-secondary);">Paper Cotton Grain</span>
                            <span class="font-mono-tech" style="color: var(--text-primary);">{recipe.paperGrain}%</span>
                        </div>
                        <input
                            type="range"
                            aria-label="Paper Cotton Grain"
                            min="0"
                            max="100"
                            value={recipe.paperGrain}
                            class="studio-range"
                            on:input={(e) => updateRecipe({ paperGrain: inputNum(e) })}
                        />
                    </div>
                </div>

            {:else if activePanel === 'exif'}
                <div class="space-y-3">
                    <div class="flex items-center justify-between text-xs">
                        <span style="color: var(--text-secondary);">Show EXIF Typography</span>
                        <input
                            type="checkbox"
                            checked={recipe.showExif}
                            on:change={(e) => updateRecipe({ showExif: inputChecked(e) })}
                        />
                    </div>
                    <div class="flex items-center justify-between text-xs">
                        <span style="color: var(--text-secondary);">Show Camera Emblem</span>
                        <input
                            type="checkbox"
                            checked={recipe.showLogoMark}
                            on:change={(e) => updateRecipe({ showLogoMark: inputChecked(e) })}
                        />
                    </div>

                    <!-- Granular EXIF Field Toggles -->
                    {#if recipe.showExif}
                        <div class="rounded-2xl p-3 space-y-2" style="background: var(--bg-surface);">
                            <span class="font-mono-tech block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                                Printed Fields
                            </span>
                            <div class="flex flex-wrap gap-1.5">
                                {#each [
                                    { key: 'showCamera', label: 'Camera', active: recipe.showCamera !== false },
                                    { key: 'showLens', label: 'Lens', active: recipe.showLens !== false },
                                    { key: 'showExposure', label: 'Exposure', active: recipe.showExposure !== false },
                                    { key: 'showFilmStock', label: 'Film Stock', active: recipe.showFilmStock !== false },
                                    { key: 'showLocation', label: 'Location', active: recipe.showLocation !== false },
                                    { key: 'showDate', label: 'Date', active: recipe.showDate !== false },
                                ] as field (field.key)}
                                    <button
                                        type="button"
                                        data-exif-toggle={field.key}
                                        class="rounded-full px-2.5 py-1 text-[11px] font-medium transition-colors"
                                        style="background: {field.active ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; color: {field.active ? 'var(--accent-text)' : 'var(--text-tertiary)'};"
                                        on:click={() => updateRecipe({ [field.key]: !field.active })}
                                    >
                                        {field.label}
                                    </button>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <div class="space-y-2.5 border-t pt-3" style="border-color: var(--border-subtle);">
                        <label class="block text-[11px]" style="color: var(--text-tertiary);">
                            Custom Caption / Edition Note
                            <input
                                type="text"
                                value={recipe.customCaption}
                                placeholder="Optional handwritten or curatorial subtitle…"
                                class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                                style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                                on:input={(e) => updateRecipe({ customCaption: inputVal(e) })}
                            />
                        </label>
                        <label class="block text-[11px]" style="color: var(--text-tertiary);">
                            Camera Body
                            <input
                                type="text"
                                bind:value={exif.camera}
                                class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                                style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            />
                        </label>
                        <label class="block text-[11px]" style="color: var(--text-tertiary);">
                            Lens
                            <input
                                type="text"
                                bind:value={exif.lens}
                                class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                                style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            />
                        </label>
                        <div class="grid grid-cols-2 gap-2">
                            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                                Focal
                                <input type="text" bind:value={exif.focalLength} class="font-mono-tech mt-1 w-full rounded border px-2 py-1 text-xs outline-none" style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);" />
                            </label>
                            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                                Aperture
                                <input type="text" bind:value={exif.aperture} class="font-mono-tech mt-1 w-full rounded border px-2 py-1 text-xs outline-none" style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);" />
                            </label>
                            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                                Shutter
                                <input type="text" bind:value={exif.shutter} class="font-mono-tech mt-1 w-full rounded border px-2 py-1 text-xs outline-none" style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);" />
                            </label>
                            <label class="block text-[11px]" style="color: var(--text-tertiary);">
                                ISO
                                <input type="text" bind:value={exif.iso} class="font-mono-tech mt-1 w-full rounded border px-2 py-1 text-xs outline-none" style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);" />
                            </label>
                        </div>
                        <label class="block text-[11px]" style="color: var(--text-tertiary);">
                            Film Recipe / Stock Tag
                            <input
                                type="text"
                                bind:value={exif.filmStock}
                                class="font-mono-tech mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                                style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            />
                        </label>
                    </div>
                </div>

            {:else if activePanel === 'watermark'}
                <div class="space-y-4">
                    <div class="grid grid-cols-2 gap-1.5">
                        <button
                            type="button"
                            data-open-signature-pad
                            class="flex items-center justify-center gap-1.5 rounded-xl border py-2.5 text-[11px] font-semibold transition-colors hover:opacity-90"
                            style="background: var(--accent-subtle); border-color: var(--accent); color: var(--accent-text);"
                            on:click={() => (showSignaturePad = true)}
                        >
                            <Feather size={13} />
                            Draw Signature
                        </button>
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1.5 rounded-xl border py-2.5 text-[11px] font-medium"
                            style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            on:click={() => addWatermark('signature')}
                        >
                            <PenTool size={13} style="color: var(--accent);" />
                            Script Type
                        </button>
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1.5 rounded-xl border py-2 text-[11px] font-medium"
                            style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            on:click={() => addWatermark('text')}
                        >
                            <Type size={13} style="color: var(--accent);" />
                            Text Mark
                        </button>
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1.5 rounded-xl border py-2 text-[11px] font-medium"
                            style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                            on:click={() => logoInput?.click()}
                        >
                            <ImagePlus size={13} style="color: var(--accent);" />
                            PNG Logo
                        </button>
                        <input
                            bind:this={logoInput}
                            type="file"
                            accept="image/png,image/svg+xml,image/webp"
                            class="hidden"
                            on:change={handleLogoUpload}
                        />
                    </div>

                    {#if recipe.watermarks.length > 0}
                        <div class="space-y-1.5">
                            {#each recipe.watermarks as wm (wm.id)}
                                <div
                                    class="flex items-center justify-between gap-2 rounded border px-2.5 py-1.5 text-xs"
                                    style="background: {activeWm?.id === wm.id ? 'var(--accent-subtle)' : 'var(--bg-base)'}; border-color: {activeWm?.id === wm.id ? 'var(--accent)' : 'var(--border-subtle)'};"
                                >
                                    <button
                                        type="button"
                                        class="min-w-0 flex-1 truncate text-left font-medium"
                                        style="color: var(--text-primary);"
                                        on:click={() => (selectedWatermarkId = wm.id)}
                                    >
                                        {wm.text}
                                    </button>
                                    <button
                                        type="button"
                                        style="color: var(--text-secondary);"
                                        on:click={() => updateWatermark(wm.id, { visible: !wm.visible })}
                                    >
                                        {#if wm.visible}<Eye size={12} />{:else}<EyeOff size={12} />{/if}
                                    </button>
                                    <button
                                        type="button"
                                        style="color: var(--danger);"
                                        on:click={() => deleteWatermark(wm.id)}
                                    >
                                        <Trash2 size={12} />
                                    </button>
                                </div>
                            {/each}
                        </div>
                    {/if}

                    {#if activeWm}
                        <div class="space-y-3 border-t pt-3" style="border-color: var(--border-subtle);">
                            {#if activeWm.kind !== 'logo'}
                                <label class="block text-[11px]" style="color: var(--text-tertiary);">
                                    Watermark Text
                                    <input
                                        type="text"
                                        value={activeWm.text}
                                        class="mt-1 w-full rounded border px-2.5 py-1.5 text-xs outline-none"
                                        style="background: var(--bg-base); border-color: var(--border-subtle); color: var(--text-primary);"
                                        on:input={(e) => updateWatermark(activeWm.id, { text: inputVal(e) })}
                                    />
                                </label>
                                <div class="grid grid-cols-4 gap-1">
                                    {#each WM_FONTS as fam}
                                        <button
                                            type="button"
                                            class="rounded border py-1 text-[10.5px] capitalize"
                                            style="background: {activeWm.fontFamily === fam ? 'var(--accent-subtle)' : 'var(--bg-base)'}; border-color: {activeWm.fontFamily === fam ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                                            on:click={() => updateWatermark(activeWm.id, { fontFamily: fam })}
                                        >
                                            {fam}
                                        </button>
                                    {/each}
                                </div>
                                <div class="flex items-center justify-between text-xs">
                                    <span style="color: var(--text-secondary);">Ink Color</span>
                                    <input
                                        type="color"
                                        value={activeWm.color}
                                        on:input={(e) => updateWatermark(activeWm.id, { color: inputVal(e) })}
                                    />
                                </div>
                            {/if}

                            <div>
                                <div class="mb-1 flex justify-between text-[11px]">
                                    <span style="color: var(--text-secondary);">Scale</span>
                                    <span class="font-mono-tech" style="color: var(--text-primary);">{Math.round(activeWm.scale * 100)}%</span>
                                </div>
                                <input
                                    type="range"
                                    min="0.3"
                                    max="2.5"
                                    step="0.05"
                                    value={activeWm.scale}
                                    class="studio-range"
                                    on:input={(e) => updateWatermark(activeWm.id, { scale: inputNum(e) })}
                                />
                            </div>
                            <div>
                                <div class="mb-1 flex justify-between text-[11px]">
                                    <span style="color: var(--text-secondary);">Opacity</span>
                                    <span class="font-mono-tech" style="color: var(--text-primary);">{Math.round(activeWm.opacity * 100)}%</span>
                                </div>
                                <input
                                    type="range"
                                    min="0.1"
                                    max="1"
                                    step="0.02"
                                    value={activeWm.opacity}
                                    class="studio-range"
                                    on:input={(e) => updateWatermark(activeWm.id, { opacity: inputNum(e) })}
                                />
                            </div>
                            <div>
                                <div class="mb-1 flex justify-between text-[11px]">
                                    <span style="color: var(--text-secondary);">Angle</span>
                                    <span class="font-mono-tech" style="color: var(--text-primary);">{activeWm.rotation}°</span>
                                </div>
                                <input
                                    type="range"
                                    min="-45"
                                    max="45"
                                    step="1"
                                    value={activeWm.rotation}
                                    class="studio-range"
                                    on:input={(e) => updateWatermark(activeWm.id, { rotation: inputNum(e) })}
                                />
                            </div>
                        </div>
                    {:else}
                        <p class="py-4 text-center text-xs" style="color: var(--text-tertiary);">
                            Add a typography watermark, artist signature, or transparent PNG studio logo above.
                        </p>
                    {/if}
                </div>

            {:else}
                <!-- Reusable Frame Presets -->
                <div class="space-y-3">
                    <button
                        type="button"
                        class="flex w-full items-center justify-center gap-1.5 rounded-lg border py-2 text-xs font-medium"
                        style="border-color: var(--accent); background: var(--accent-subtle); color: var(--accent-text);"
                        on:click={saveCurrentAsPreset}
                    >
                        <Plus size={13} /> Save Current Frame Preset
                    </button>

                    <div class="space-y-1.5">
                        {#each $savedFramePresets as preset (preset.id)}
                            <div
                                class="flex items-center justify-between gap-2 rounded-lg border p-2.5"
                                style="background: var(--bg-base); border-color: var(--border-subtle);"
                            >
                                <button
                                    type="button"
                                    class="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                                    on:click={() => {
                                        activeFrameRecipe.set(JSON.parse(JSON.stringify(preset)));
                                        pushToast(`Applied "${preset.name}"`, 'success');
                                    }}
                                >
                                    <Bookmark size={13} style="color: var(--accent);" />
                                    <div class="min-w-0">
                                        <div class="truncate text-xs font-medium" style="color: var(--text-primary);">{preset.name}</div>
                                        <div class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">
                                            {preset.template} · {preset.watermarks.length} watermark(s)
                                        </div>
                                    </div>
                                </button>
                                <button
                                    type="button"
                                    class="p-1 opacity-60 hover:opacity-100"
                                    style="color: var(--danger);"
                                    on:click={() => savedFramePresets.update((l) => l.filter((x) => x.id !== preset.id))}
                                >
                                    <Trash2 size={12} />
                                </button>
                            </div>
                        {/each}
                    </div>
                </div>
            {/if}
        </div>
    </aside>

    <SignaturePadModal
        bind:open={showSignaturePad}
        defaultInk={recipe.inkColor}
        on:close={() => (showSignaturePad = false)}
        on:commit={handleSignatureCommit}
    />
    </div>
</div>
