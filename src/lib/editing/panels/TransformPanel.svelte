<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, UprightMode } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { FlipHorizontal, FlipVertical, RotateCcw } from 'lucide-svelte';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
    }>();

    const MODES: Array<{ id: UprightMode; label: string }> = [
        { id: 'off', label: 'Off' },
        { id: 'auto', label: 'Auto' },
        { id: 'level', label: 'Level' },
        { id: 'vertical', label: 'Vertical' },
        { id: 'full', label: 'Full' },
    ];

    function emit(key: keyof AdjustmentState, value: unknown) {
        dispatch('change', { key, value });
    }

    function scrub(key: keyof AdjustmentState, value: unknown) {
        dispatch('scrub', { key, value });
    }

    function selectUpright(mode: UprightMode) {
        emit('uprightMode', mode);
        if (mode === 'off') {
            emit('geomVertical', 0);
            emit('geomHorizontal', 0);
            emit('geomRotate', 0);
        } else if (mode === 'level') {
            emit('geomRotate', -1.2);
        } else if (mode === 'vertical') {
            emit('geomVertical', -8);
        } else if (mode === 'auto' || mode === 'full') {
            emit('geomVertical', -6);
            emit('geomHorizontal', 3);
            emit('geomRotate', -0.8);
        }
    }

    function resetTransform() {
        emit('uprightMode', 'off');
        emit('geomVertical', 0);
        emit('geomHorizontal', 0);
        emit('geomRotate', 0);
        emit('geomAspect', 0);
        emit('geomScale', 100);
        emit('geomOffsetX', 0);
        emit('geomOffsetY', 0);
        emit('flipH', false);
        emit('flipV', false);
    }
</script>

<div class="space-y-3.5">
    <div class="flex items-center justify-between">
        <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
            Upright Geometry
        </span>
        <button
            type="button"
            class="flex items-center gap-1 text-[10px] hover:underline"
            style="color: var(--text-tertiary);"
            on:click={resetTransform}
        >
            <RotateCcw size={10} /> Reset
        </button>
    </div>

    <div class="grid grid-cols-5 gap-1">
        {#each MODES as m (m.id)}
            <button
                type="button"
                class="rounded border py-1 text-[10.5px] font-medium transition-colors"
                style="background: {adjustments.uprightMode === m.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {adjustments.uprightMode === m.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: {adjustments.uprightMode === m.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                on:click={() => selectUpright(m.id)}
            >
                {m.label}
            </button>
        {/each}
    </div>

    <div class="flex items-center gap-2">
        <button
            type="button"
            class="flex flex-1 items-center justify-center gap-1.5 rounded border py-1.5 text-[11px] font-medium"
            style="background: {adjustments.flipH ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {adjustments.flipH ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
            on:click={() => emit('flipH', !adjustments.flipH)}
        >
            <FlipHorizontal size={12} /> Flip H
        </button>
        <button
            type="button"
            class="flex flex-1 items-center justify-center gap-1.5 rounded border py-1.5 text-[11px] font-medium"
            style="background: {adjustments.flipV ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {adjustments.flipV ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
            on:click={() => emit('flipV', !adjustments.flipV)}
        >
            <FlipVertical size={12} /> Flip V
        </button>
    </div>

    <div class="space-y-0.5 border-t pt-2.5" style="border-color: var(--border-subtle);">
        <SliderRow label="Vertical" value={adjustments.geomVertical} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('geomVertical', e.detail)} on:change={(e) => emit('geomVertical', e.detail)} />
        <SliderRow label="Horizontal" value={adjustments.geomHorizontal} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('geomHorizontal', e.detail)} on:change={(e) => emit('geomHorizontal', e.detail)} />
        <SliderRow label="Rotate" value={adjustments.geomRotate} min={-10} max={10} step={0.1} defaultValue={0} on:scrub={(e) => scrub('geomRotate', e.detail)} on:change={(e) => emit('geomRotate', e.detail)} />
        <SliderRow label="Aspect" value={adjustments.geomAspect} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('geomAspect', e.detail)} on:change={(e) => emit('geomAspect', e.detail)} />
        <SliderRow label="Scale" value={adjustments.geomScale} min={50} max={150} step={1} defaultValue={100} on:scrub={(e) => scrub('geomScale', e.detail)} on:change={(e) => emit('geomScale', e.detail)} />
        <SliderRow label="X Offset" value={adjustments.geomOffsetX} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('geomOffsetX', e.detail)} on:change={(e) => emit('geomOffsetX', e.detail)} />
        <SliderRow label="Y Offset" value={adjustments.geomOffsetY} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('geomOffsetY', e.detail)} on:change={(e) => emit('geomOffsetY', e.detail)} />
    </div>
</div>
