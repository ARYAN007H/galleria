<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import type { HistogramData } from './imageProcessor';

    export let histogram: HistogramData | null = null;
    export let hdrEnabled = false;
    export let hdrMaxBoost = 2.0;
    export let showShadowClipping = false;
    export let showHighlightClipping = false;
    export let hasShadowClip = false;
    export let hasHighlightClip = false;

    const dispatch = createEventDispatcher<{
        toggleShadowClip: void;
        toggleHighlightClip: void;
    }>();

    let canvas: HTMLCanvasElement;

    $: if (canvas && histogram) {
        drawHistogram(histogram);
    }

    function drawHistogram(h: HistogramData) {
        const ctx = canvas.getContext('2d');
        if (!ctx) return;

        const w = canvas.width;
        const height = canvas.height;
        ctx.clearRect(0, 0, w, height);

        // Subtle darkroom scope grid
        ctx.strokeStyle = 'rgba(255,255,255,0.06)';
        ctx.lineWidth = 1;
        for (let i = 1; i < 4; i++) {
            const gx = Math.round((w * i) / 4) + 0.5;
            ctx.beginPath();
            ctx.moveTo(gx, 0);
            ctx.lineTo(gx, height);
            ctx.stroke();
        }

        // HDR Headroom zone highlight on right 18% when HDR mode is enabled
        if (hdrEnabled) {
            const hdrX = Math.round(w * 0.82);
            const grad = ctx.createLinearGradient(hdrX, 0, w, 0);
            grad.addColorStop(0, 'rgba(201, 162, 91, 0.04)');
            grad.addColorStop(1, 'rgba(201, 162, 91, 0.20)');
            ctx.fillStyle = grad;
            ctx.fillRect(hdrX, 0, w - hdrX, height);
        }

        // Compute robust max excluding pure 0/255 clipping spikes
        let maxVal = 1;
        for (let i = 2; i < 254; i++) {
            maxVal = Math.max(maxVal, h.r[i] || 0, h.g[i] || 0, h.b[i] || 0, h.l[i] || 0);
        }

        const drawChannel = (bins: number[], fill: string, stroke: string) => {
            ctx.beginPath();
            ctx.moveTo(0, height);
            for (let i = 0; i < 256; i++) {
                const x = (i / 255) * w;
                const norm = Math.min(1, (bins[i] || 0) / maxVal);
                const y = height - norm * (height - 6);
                ctx.lineTo(x, y);
            }
            ctx.lineTo(w, height);
            ctx.closePath();
            ctx.fillStyle = fill;
            ctx.fill();
            ctx.strokeStyle = stroke;
            ctx.lineWidth = 1;
            ctx.stroke();
        };

        ctx.globalCompositeOperation = 'screen';
        drawChannel(h.r, 'rgba(232, 86, 74, 0.34)', 'rgba(232, 86, 74, 0.72)');
        drawChannel(h.g, 'rgba(88, 178, 118, 0.34)', 'rgba(88, 178, 118, 0.72)');
        drawChannel(h.b, 'rgba(82, 146, 238, 0.34)', 'rgba(82, 146, 238, 0.72)');
        ctx.globalCompositeOperation = 'source-over';
        drawChannel(h.l, 'rgba(243, 240, 234, 0.14)', 'rgba(243, 240, 234, 0.55)');
    }

    onMount(() => {
        if (histogram) drawHistogram(histogram);
    });
</script>

<div
    class="relative overflow-hidden rounded-2xl border p-2.5"
    style="background: var(--bg-base); border-color: var(--border-subtle);"
>
    <div class="mb-1.5 flex items-center justify-between font-mono-tech text-[10px]">
        <div class="flex items-center gap-1.5">
            <!-- Shadow Clipping Triangle Button (J) -->
            <button
                type="button"
                data-clip-shadows
                aria-label="Toggle shadow clipping warning"
                aria-pressed={showShadowClipping}
                title="Shadow Clipping Overlay (J)"
                class="flex h-4 w-4 items-center justify-center rounded transition-all"
                style="background: {showShadowClipping ? 'rgba(59, 130, 246, 0.25)' : 'transparent'}; box-shadow: {showShadowClipping ? 'inset 0 0 0 1px #3B82F6' : 'none'};"
                on:click={() => dispatch('toggleShadowClip')}
            >
                <svg width="8" height="8" viewBox="0 0 10 10" aria-hidden="true">
                    <polygon
                        points="5,1 9,9 1,9"
                        fill={showShadowClipping || hasShadowClip ? '#3B82F6' : 'rgba(148,163,184,0.45)'}
                    />
                </svg>
            </button>
            <span style="color: var(--text-tertiary);">RGB · LUMINANCE</span>
        </div>

        <div class="flex items-center gap-1.5">
            {#if hdrEnabled}
                <span style="color: var(--accent-text);">
                    HDR +{hdrMaxBoost.toFixed(1)} EV · {histogram?.hdrHeadroomPct ?? 0}%
                </span>
            {:else}
                <span style="color: var(--text-tertiary);">SDR sRGB</span>
            {/if}

            <!-- Highlight Clipping Triangle Button (J) -->
            <button
                type="button"
                data-clip-highlights
                aria-label="Toggle highlight clipping warning"
                aria-pressed={showHighlightClipping}
                title="Highlight Clipping Overlay (J)"
                class="flex h-4 w-4 items-center justify-center rounded transition-all"
                style="background: {showHighlightClipping ? 'rgba(239, 68, 68, 0.25)' : 'transparent'}; box-shadow: {showHighlightClipping ? 'inset 0 0 0 1px #EF4444' : 'none'};"
                on:click={() => dispatch('toggleHighlightClip')}
            >
                <svg width="8" height="8" viewBox="0 0 10 10" aria-hidden="true">
                    <polygon
                        points="5,1 9,9 1,9"
                        fill={showHighlightClipping || hasHighlightClip ? '#EF4444' : 'rgba(148,163,184,0.45)'}
                    />
                </svg>
            </button>
        </div>
    </div>
    <canvas bind:this={canvas} width={280} height={82} class="block h-[82px] w-full rounded" />
</div>
