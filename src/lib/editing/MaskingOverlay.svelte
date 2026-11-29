<script lang="ts">
    import { createEventDispatcher, onMount, onDestroy } from 'svelte';
    import type { MaskLayer } from './adjustments';

    export let masks: MaskLayer[] = [];
    export let activeMaskId: string | null = null;
    export let previewWidth = 0;
    export let previewHeight = 0;
    export let activeNewType: string | null = null;

    const dispatch = createEventDispatcher<{
        select: string;
        scrub: MaskLayer[];
        change: MaskLayer[];
        changeEnd: MaskLayer[];
        addMask: MaskLayer;
    }>();

    type DragAction = 'center' | 'p1' | 'p2' | 'radius' | 'feather';

    let containerEl: HTMLDivElement;
    let width = previewWidth || 1;
    let height = previewHeight || 1;
    let ro: ResizeObserver | null = null;

    let dragAction: DragAction | null = null;
    let dragMaskId: string | null = null;
    let activePointerId: number | null = null;
    let hoveredHandle: string | null = null;

    $: if (previewWidth > 0 && !ro) width = previewWidth;
    $: if (previewHeight > 0 && !ro) height = previewHeight;
    $: maxEdge = Math.max(1, width, height);

    function syncBounds() {
        if (!containerEl) return;
        const rect = containerEl.getBoundingClientRect();
        if (rect.width > 1 && rect.height > 1) {
            width = rect.width;
            height = rect.height;
        }
    }

    onMount(() => {
        syncBounds();
        if (typeof ResizeObserver !== 'undefined' && containerEl) {
            ro = new ResizeObserver(syncBounds);
            ro.observe(containerEl);
        }
    });

    onDestroy(() => {
        ro?.disconnect();
        ro = null;
    });

    function toNorm(e: PointerEvent): { nx: number; ny: number; w: number; h: number } | null {
        if (!containerEl) return null;
        const rect = containerEl.getBoundingClientRect();
        if (rect.width <= 1 || rect.height <= 1) return null;
        width = rect.width;
        height = rect.height;
        return {
            nx: Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)),
            ny: Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height)),
            w: rect.width,
            h: rect.height,
        };
    }

    function startDrag(action: DragAction, maskId: string, e: PointerEvent) {
        e.preventDefault();
        e.stopPropagation();

        dragAction = action;
        dragMaskId = maskId;
        activePointerId = e.pointerId;

        if (activeMaskId !== maskId) {
            dispatch('select', maskId);
        }

        // Capture pointer on the overlay container so fast movement never loses the handle
        try {
            containerEl?.setPointerCapture(e.pointerId);
        } catch {
            // Fallback to window listeners below
        }
    }

    function handlePointerMove(e: PointerEvent) {
        if (!dragAction || !dragMaskId) return;
        e.preventDefault();

        const coords = toNorm(e);
        if (!coords) return;
        const { nx, ny, w, h } = coords;
        const edge = Math.max(1, w, h);

        const mi = masks.findIndex((m) => m.id === dragMaskId);
        if (mi < 0) return;

        const next = masks.map((m, idx) => {
            if (idx !== mi) return m;
            const copy = { ...m };

            if (dragAction === 'p1') {
                copy.x1 = nx;
                copy.y1 = ny;
            } else if (dragAction === 'p2') {
                copy.x2 = nx;
                copy.y2 = ny;
            } else if (dragAction === 'center') {
                if (copy.type === 'linear_gradient') {
                    const cx = (copy.x1 + copy.x2) / 2;
                    const cy = (copy.y1 + copy.y2) / 2;
                    const dx = nx - cx;
                    const dy = ny - cy;
                    copy.x1 = Math.max(0, Math.min(1, copy.x1 + dx));
                    copy.y1 = Math.max(0, Math.min(1, copy.y1 + dy));
                    copy.x2 = Math.max(0, Math.min(1, copy.x2 + dx));
                    copy.y2 = Math.max(0, Math.min(1, copy.y2 + dy));
                } else {
                    copy.x1 = nx;
                    copy.y1 = ny;
                }
            } else if (dragAction === 'radius') {
                const dx = (nx - copy.x1) * w;
                const dy = (ny - copy.y1) * h;
                const dist = Math.hypot(dx, dy) / edge;
                const nextRad = Math.max(0.03, Math.min(0.95, dist));
                const featherRatio = copy.radius > 0.001 ? copy.feather / copy.radius : 0.4;
                copy.radius = nextRad;
                copy.feather = Math.max(0.005, Math.min(nextRad * 0.95, nextRad * featherRatio));
            } else if (dragAction === 'feather') {
                const dx = (nx - copy.x1) * w;
                const dy = (ny - copy.y1) * h;
                const dist = Math.hypot(dx, dy) / edge;
                copy.feather = Math.max(0.005, Math.min(copy.radius * 0.96, copy.radius - dist));
            }

            return copy;
        });

        masks = next;
        dispatch('scrub', next);
    }

    function endDrag(e?: PointerEvent) {
        if (!dragAction) return;
        if (activePointerId !== null) {
            try {
                containerEl?.releasePointerCapture(activePointerId);
            } catch {
                // Ignore if already released
            }
        }
        dragAction = null;
        dragMaskId = null;
        activePointerId = null;
        if (e) e.stopPropagation();
        dispatch('changeEnd', masks);
    }

    function onContainerPointerDown(e: PointerEvent) {
        if (dragAction || !activeNewType) return;
        e.preventDefault();
        const coords = toNorm(e);
        if (!coords) return;

        const newId = `mask_${Date.now()}`;
        const newMask: MaskLayer = {
            id: newId,
            name: `${activeNewType === 'linear_gradient' ? 'Linear' : 'Radial'} ${masks.length + 1}`,
            type: activeNewType as MaskLayer['type'],
            active: true,
            inverted: false,
            x1: coords.nx,
            y1: coords.ny,
            x2: Math.min(0.98, coords.nx + 0.02),
            y2: Math.min(0.98, coords.ny + 0.02),
            radius: 0.12,
            feather: 0.05,
            adjustments: {},
        };

        dispatch('addMask', newMask);
        dragMaskId = newId;
        dragAction = activeNewType === 'linear_gradient' ? 'p2' : 'radius';
        activePointerId = e.pointerId;
        try {
            containerEl?.setPointerCapture(e.pointerId);
        } catch {
            // Ignore
        }
    }

    const DIAG = Math.SQRT1_2; // 45-degree feather handle offset so it never collides with E/W/N/S radius handles
</script>

<div
    bind:this={containerEl}
    class="masking-overlay-container"
    class:creating={!!activeNewType}
    class:dragging={!!dragAction}
    on:pointerdown={onContainerPointerDown}
    on:pointermove={handlePointerMove}
    on:pointerup={endDrag}
    on:pointercancel={endDrag}
>
    <svg width="100%" height="100%" viewBox="0 0 {width} {height}" class="block overflow-visible" pointer-events="none">
        {#each masks as m (m.id)}
            {#if m.active && (m.id === activeMaskId || activeMaskId === null)}
                {#if m.type === 'linear_gradient'}
                    {@const x1 = m.x1 * width}
                    {@const y1 = m.y1 * height}
                    {@const x2 = m.x2 * width}
                    {@const y2 = m.y2 * height}
                    {@const mx = (x1 + x2) / 2}
                    {@const my = (y1 + y2) / 2}

                    <!-- Linear Gradient Spine -->
                    <line
                        x1={x1}
                        y1={y1}
                        x2={x2}
                        y2={y2}
                        stroke="rgba(255,255,255,0.88)"
                        stroke-width="1.5"
                        stroke-dasharray="5 4"
                    />

                    <!-- Start Point Handle -->
                    <circle
                        cx={x1}
                        cy={y1}
                        r={hoveredHandle === `${m.id}-p1` ? 7 : 5.5}
                        fill="#FFFFFF"
                        stroke="#111318"
                        stroke-width="2"
                        pointer-events="none"
                    />
                    <circle
                        cx={x1}
                        cy={y1}
                        r="16"
                        fill="transparent"
                        class="handle-hit cursor-grab"
                        pointer-events="auto"
                        on:pointerenter={() => (hoveredHandle = `${m.id}-p1`)}
                        on:pointerleave={() => (hoveredHandle = null)}
                        on:pointerdown={(e) => startDrag('p1', m.id, e)}
                    />

                    <!-- Midpoint Move Handle -->
                    <circle
                        cx={mx}
                        cy={my}
                        r={hoveredHandle === `${m.id}-center` ? 8 : 6.5}
                        fill="#7EB2FF"
                        stroke="#111318"
                        stroke-width="2"
                        pointer-events="none"
                    />
                    <circle
                        cx={mx}
                        cy={my}
                        r="16"
                        fill="transparent"
                        class="handle-hit cursor-move"
                        pointer-events="auto"
                        on:pointerenter={() => (hoveredHandle = `${m.id}-center`)}
                        on:pointerleave={() => (hoveredHandle = null)}
                        on:pointerdown={(e) => startDrag('center', m.id, e)}
                    />

                    <!-- End Point Handle -->
                    <circle
                        cx={x2}
                        cy={y2}
                        r={hoveredHandle === `${m.id}-p2` ? 7 : 5.5}
                        fill="#FFFFFF"
                        stroke="#111318"
                        stroke-width="2"
                        pointer-events="none"
                    />
                    <circle
                        cx={x2}
                        cy={y2}
                        r="16"
                        fill="transparent"
                        class="handle-hit cursor-grab"
                        pointer-events="auto"
                        on:pointerenter={() => (hoveredHandle = `${m.id}-p2`)}
                        on:pointerleave={() => (hoveredHandle = null)}
                        on:pointerdown={(e) => startDrag('p2', m.id, e)}
                    />

                {:else if m.type === 'radial_gradient'}
                    {@const cx = m.x1 * width}
                    {@const cy = m.y1 * height}
                    {@const outerR = Math.max(8, m.radius * maxEdge)}
                    {@const innerR = Math.max(2, (m.radius - m.feather) * maxEdge)}
                    {@const fX = cx + innerR * DIAG}
                    {@const fY = cy - innerR * DIAG}

                    <!-- Soft translucent tint while dragging so radial reach is immediately visible -->
                    {#if dragMaskId === m.id}
                        <circle
                            cx={cx}
                            cy={cy}
                            r={outerR}
                            fill="rgba(126, 178, 255, 0.14)"
                            stroke="none"
                        />
                    {/if}

                    <!-- Outer Radius Ring -->
                    <circle
                        cx={cx}
                        cy={cy}
                        r={outerR}
                        fill="none"
                        stroke="rgba(17, 19, 24, 0.65)"
                        stroke-width="3"
                    />
                    <circle
                        cx={cx}
                        cy={cy}
                        r={outerR}
                        fill="none"
                        stroke="rgba(255, 255, 255, 0.92)"
                        stroke-width="1.5"
                    />

                    <!-- Inner Feather Ring -->
                    <circle
                        cx={cx}
                        cy={cy}
                        r={innerR}
                        fill="none"
                        stroke="rgba(255, 255, 255, 0.55)"
                        stroke-width="1.25"
                        stroke-dasharray="4 4"
                    />

                    <!-- 4 Cardinal Outer-Radius Resize Handles (N / E / S / W) — zero SVG transform jump! -->
                    {#each [
                        { id: 'e', hx: cx + outerR, hy: cy, cur: 'ew-resize' },
                        { id: 'w', hx: cx - outerR, hy: cy, cur: 'ew-resize' },
                        { id: 'n', hx: cx, hy: cy - outerR, cur: 'ns-resize' },
                        { id: 's', hx: cx, hy: cy + outerR, cur: 'ns-resize' },
                    ] as pt (pt.id)}
                        {@const isHov = hoveredHandle === `${m.id}-rad-${pt.id}` || (dragMaskId === m.id && dragAction === 'radius')}
                        <circle
                            cx={pt.hx}
                            cy={pt.hy}
                            r={isHov ? 7.5 : 5.5}
                            fill="#FFFFFF"
                            stroke="#111318"
                            stroke-width="2"
                            pointer-events="none"
                        />
                        <circle
                            cx={pt.hx}
                            cy={pt.hy}
                            r="16"
                            fill="transparent"
                            style="cursor: {pt.cur};"
                            pointer-events="auto"
                            on:pointerenter={() => (hoveredHandle = `${m.id}-rad-${pt.id}`)}
                            on:pointerleave={() => (hoveredHandle = null)}
                            on:pointerdown={(e) => startDrag('radius', m.id, e)}
                        />
                    {/each}

                    <!-- Distinct 45° Feather Handle (never collides with cardinal radius dots!) -->
                    <circle
                        cx={fX}
                        cy={fY}
                        r={hoveredHandle === `${m.id}-feather` || (dragMaskId === m.id && dragAction === 'feather') ? 7.5 : 5.5}
                        fill="#7EB2FF"
                        stroke="#111318"
                        stroke-width="2"
                        pointer-events="none"
                    />
                    <circle
                        cx={fX}
                        cy={fY}
                        r="16"
                        fill="transparent"
                        style="cursor: nesw-resize;"
                        pointer-events="auto"
                        on:pointerenter={() => (hoveredHandle = `${m.id}-feather`)}
                        on:pointerleave={() => (hoveredHandle = null)}
                        on:pointerdown={(e) => startDrag('feather', m.id, e)}
                    />

                    <!-- Center Pan Handle -->
                    <circle
                        cx={cx}
                        cy={cy}
                        r={hoveredHandle === `${m.id}-center` || (dragMaskId === m.id && dragAction === 'center') ? 8.5 : 6.5}
                        fill="#FFFFFF"
                        stroke="#0A66FF"
                        stroke-width="2.5"
                        pointer-events="none"
                    />
                    <circle
                        cx={cx}
                        cy={cy}
                        r="18"
                        fill="transparent"
                        style="cursor: move;"
                        pointer-events="auto"
                        on:pointerenter={() => (hoveredHandle = `${m.id}-center`)}
                        on:pointerleave={() => (hoveredHandle = null)}
                        on:pointerdown={(e) => startDrag('center', m.id, e)}
                    />
                {/if}
            {/if}
        {/each}
    </svg>
</div>

<style>
    .masking-overlay-container {
        position: absolute;
        inset: 0;
        z-index: 50;
        pointer-events: none;
        touch-action: none;
    }

    .masking-overlay-container.creating {
        pointer-events: auto;
        cursor: crosshair;
    }

    .masking-overlay-container.dragging {
        pointer-events: auto;
    }

    .handle-hit {
        outline: none;
    }
</style>
