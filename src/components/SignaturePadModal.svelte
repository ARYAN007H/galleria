<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import { X, RotateCcw, Check, PenTool } from 'lucide-svelte';

    export let open = false;
    export let defaultInk = '#17171A';

    const dispatch = createEventDispatcher<{
        close: void;
        commit: { dataUrl: string; inkColor: string };
    }>();

    let padCanvas: HTMLCanvasElement;
    let isDrawing = false;
    let hasStrokes = false;
    let inkColor = defaultInk;
    let strokeWidth = 4;
    let lastPt: { x: number; y: number } | null = null;

    const INK_SWATCHES = [
        { label: 'Obsidian Ink', hex: '#141519' },
        { label: 'Warm Ivory', hex: '#FBF9F5' },
        { label: 'Gallery Brass', hex: '#C9A25B' },
        { label: 'Crimson Seal', hex: '#C4382A' },
    ];

    $: if (open) {
        inkColor = defaultInk;
        hasStrokes = false;
    }

    function getCanvasPt(e: PointerEvent): { x: number; y: number } | null {
        if (!padCanvas) return null;
        const rect = padCanvas.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0) return null;
        return {
            x: ((e.clientX - rect.left) / rect.width) * padCanvas.width,
            y: ((e.clientY - rect.top) / rect.height) * padCanvas.height,
        };
    }

    function handlePointerDown(e: PointerEvent) {
        const pt = getCanvasPt(e);
        if (!pt || !padCanvas) return;
        padCanvas.setPointerCapture?.(e.pointerId);
        isDrawing = true;
        hasStrokes = true;
        lastPt = pt;

        const ctx = padCanvas.getContext('2d');
        if (!ctx) return;
        ctx.fillStyle = inkColor;
        ctx.beginPath();
        ctx.arc(pt.x, pt.y, strokeWidth * 0.55, 0, Math.PI * 2);
        ctx.fill();
    }

    function handlePointerMove(e: PointerEvent) {
        if (!isDrawing || !lastPt || !padCanvas) return;
        const pt = getCanvasPt(e);
        if (!pt) return;
        const ctx = padCanvas.getContext('2d');
        if (!ctx) return;

        // Smooth tapered calligraphy stroke
        const dist = Math.hypot(pt.x - lastPt.x, pt.y - lastPt.y);
        const dynamicWidth = Math.max(1.5, strokeWidth * (1.18 - Math.min(0.45, dist / 65)));
        const midX = (lastPt.x + pt.x) / 2;
        const midY = (lastPt.y + pt.y) / 2;

        ctx.strokeStyle = inkColor;
        ctx.lineWidth = dynamicWidth;
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        ctx.beginPath();
        ctx.moveTo(lastPt.x, lastPt.y);
        ctx.quadraticCurveTo(lastPt.x, lastPt.y, midX, midY);
        ctx.lineTo(pt.x, pt.y);
        ctx.stroke();

        lastPt = pt;
    }

    function handlePointerUp() {
        isDrawing = false;
        lastPt = null;
    }

    function clearPad() {
        if (!padCanvas) return;
        const ctx = padCanvas.getContext('2d');
        ctx?.clearRect(0, 0, padCanvas.width, padCanvas.height);
        hasStrokes = false;
    }

    function commitSignature() {
        if (!padCanvas || !hasStrokes) return;
        // Trim transparent margins tightly so signature scales cleanly on the print
        const ctx = padCanvas.getContext('2d');
        if (!ctx) return;
        const { width, height } = padCanvas;
        const data = ctx.getImageData(0, 0, width, height).data;
        let minX = width, minY = height, maxX = 0, maxY = 0;
        for (let y = 0; y < height; y++) {
            for (let x = 0; x < width; x++) {
                if (data[(y * width + x) * 4 + 3] > 10) {
                    if (x < minX) minX = x;
                    if (y < minY) minY = y;
                    if (x > maxX) maxX = x;
                    if (y > maxY) maxY = y;
                }
            }
        }
        if (maxX <= minX || maxY <= minY) return;

        const pad = 16;
        const cropW = Math.min(width, maxX - minX + pad * 2);
        const cropH = Math.min(height, maxY - minY + pad * 2);
        const trimCanvas = document.createElement('canvas');
        trimCanvas.width = cropW;
        trimCanvas.height = cropH;
        const tCtx = trimCanvas.getContext('2d');
        tCtx?.drawImage(
            padCanvas,
            Math.max(0, minX - pad),
            Math.max(0, minY - pad),
            cropW,
            cropH,
            0,
            0,
            cropW,
            cropH,
        );
        dispatch('commit', { dataUrl: trimCanvas.toDataURL('image/png'), inkColor });
        open = false;
    }

    onMount(() => {
        const onKey = (e: KeyboardEvent) => {
            if (open && e.key === 'Escape') dispatch('close');
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    });
</script>

{#if open}
    <!-- svelte-ignore a11y-click-events-have-key-events a11y-no-noninteractive-element-interactions -->
    <div
        class="fixed inset-0 z-[1150] flex items-center justify-center bg-black/55 p-4 backdrop-blur-md"
        role="dialog"
        aria-modal="true"
        aria-label="Draw Artist Signature"
        on:click|self={() => dispatch('close')}
    >
        <div
            class="w-full max-w-lg overflow-hidden rounded-[28px] border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <header class="flex items-center justify-between border-b px-5 py-4" style="border-color: var(--border-subtle);">
                <div class="flex items-center gap-2.5">
                    <span
                        class="flex h-8 w-8 items-center justify-center rounded-full"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                    >
                        <PenTool size={14} />
                    </span>
                    <div>
                        <h2 class="font-display text-base font-semibold" style="color: var(--text-primary);">
                            Artist Signature Pad
                        </h2>
                        <p class="text-[11px]" style="color: var(--text-tertiary);">
                            Draw your signature with mouse or stylus — saved as a crisp transparent mark
                        </p>
                    </div>
                </div>
                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Close Signature Pad"
                    on:click={() => dispatch('close')}
                >
                    <X size={15} />
                </button>
            </header>

            <div class="space-y-4 p-5">
                <!-- Drawing Surface -->
                <div
                    class="relative overflow-hidden rounded-2xl border"
                    style="background: {inkColor === '#FBF9F5' ? '#16181F' : '#F8F6F1'}; border-color: var(--border-default);"
                >
                    <canvas
                        bind:this={padCanvas}
                        data-testid="signature-pad-canvas"
                        width={920}
                        height={340}
                        class="block h-[190px] w-full cursor-crosshair touch-none"
                        on:pointerdown={handlePointerDown}
                        on:pointermove={handlePointerMove}
                        on:pointerup={handlePointerUp}
                        on:pointercancel={handlePointerUp}
                    />
                    {#if !hasStrokes}
                        <span
                            class="pointer-events-none absolute inset-0 flex items-center justify-center font-display text-sm italic opacity-40"
                            style="color: {inkColor === '#FBF9F5' ? '#FFFFFF' : '#18181B'};"
                        >
                            Sign here…
                        </span>
                    {/if}
                    <div
                        class="pointer-events-none absolute inset-x-8 bottom-8 border-b border-dashed opacity-20"
                        style="border-color: {inkColor === '#FBF9F5' ? '#FFFFFF' : '#18181B'};"
                    />
                </div>

                <!-- Ink & Pen Controls -->
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <div class="flex items-center gap-2">
                        <span class="text-[11px] font-medium" style="color: var(--text-tertiary);">Ink</span>
                        {#each INK_SWATCHES as sw (sw.hex)}
                            <button
                                type="button"
                                aria-label={sw.label}
                                title={sw.label}
                                class="h-6 w-6 rounded-full border-2 transition-transform hover:scale-110"
                                style="background: {sw.hex}; border-color: {inkColor === sw.hex ? 'var(--accent)' : 'rgba(128,128,128,0.35)'};"
                                on:click={() => (inkColor = sw.hex)}
                            />
                        {/each}
                    </div>
                    <div class="flex items-center gap-2">
                        <span class="text-[11px] font-medium" style="color: var(--text-tertiary);">Nib</span>
                        <input
                            type="range"
                            min="2"
                            max="9"
                            step="0.5"
                            bind:value={strokeWidth}
                            class="studio-range w-24"
                            aria-label="Pen nib width"
                        />
                    </div>
                </div>
            </div>

            <footer class="flex items-center justify-between border-t px-5 py-3.5" style="border-color: var(--border-subtle);">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-medium"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    on:click={clearPad}
                >
                    <RotateCcw size={13} />
                    Clear
                </button>
                <button
                    type="button"
                    disabled={!hasStrokes}
                    class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold transition-opacity hover:opacity-90 disabled:opacity-40"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={commitSignature}
                >
                    <Check size={13} />
                    Add Signature to Print
                </button>
            </footer>
        </div>
    </div>
{/if}
