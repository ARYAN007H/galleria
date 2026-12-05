<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, MaskLayer, MaskType } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import {
        Eye,
        EyeOff,
        Trash2,
        FlipHorizontal2,
        Sparkles,
        Paintbrush,
        Circle,
        Minus,
        SunMedium,
        Palette,
        Layers,
    } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let selectedMaskId: string | null = null;
    export let showMaskOverlay = false;
    export let brushSize = 7.5; // percentage of image width (1..25)
    export let brushFeather = 50;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
        selectMask: string | null;
        toggleMaskOverlay: void;
    }>();

    $: activeMask = adjustments.masks.find((m) => m.id === selectedMaskId) ?? null;
    $: activeMaskIndex = adjustments.masks.findIndex((m) => m.id === selectedMaskId);

    const MASK_CREATORS: Array<{ type: MaskType; label: string; icon: typeof Sparkles }> = [
        { type: 'ai_subject', label: 'Auto Subject', icon: Sparkles },
        { type: 'ai_sky', label: 'Auto Sky', icon: Sparkles },
        { type: 'ai_background', label: 'Background', icon: Sparkles },
        { type: 'brush', label: 'Brush', icon: Paintbrush },
        { type: 'linear_gradient', label: 'Linear', icon: Minus },
        { type: 'radial_gradient', label: 'Radial', icon: Circle },
        { type: 'luminance_range', label: 'Lum Range', icon: SunMedium },
        { type: 'color_range', label: 'Color Range', icon: Palette },
    ];

    const BLEND_OPS: Array<{ id: NonNullable<MaskLayer['blendOp']>; label: string }> = [
        { id: 'add', label: 'Add' },
        { id: 'subtract', label: 'Subtract' },
        { id: 'intersect', label: 'Intersect' },
    ];

    function addMask(type: MaskType) {
        const meta = MASK_CREATORS.find((m) => m.type === type);
        const mask: MaskLayer = {
            id: `mask-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
            name: `${meta?.label ?? 'Mask'} ${adjustments.masks.length + 1}`,
            type,
            active: true,
            inverted: false,
            blendOp: 'add',
            x1: 0.5,
            y1: type === 'linear_gradient' ? 0.15 : 0.45,
            x2: 0.5,
            y2: 0.65,
            radius: 0.28,
            feather: 0.12,
            strokes: type === 'brush' ? [] : undefined,
            rangeMin: 25,
            rangeMax: 85,
            rangeHue: 210,
            rangeTolerance: 35,
            adjustments: {
                exposure: type === 'ai_sky' ? -0.45 : type === 'ai_subject' ? 0.25 : 0,
                contrast: 0,
                saturation: 0,
                temperature: 6500,
            },
        };
        const updated = [...adjustments.masks, mask];
        dispatch('change', { key: 'masks', value: updated });
        dispatch('selectMask', mask.id);
    }

    function updateMask(id: string, patch: Partial<MaskLayer>, isScrub = false) {
        const updated = adjustments.masks.map((m) => (m.id === id ? { ...m, ...patch } : m));
        dispatch(isScrub ? 'scrub' : 'change', { key: 'masks', value: updated });
    }

    function updateLocalAdj(id: string, key: keyof AdjustmentState, value: number, isScrub = false) {
        const updated = adjustments.masks.map((m) =>
            m.id === id ? { ...m, adjustments: { ...m.adjustments, [key]: value } } : m,
        );
        dispatch(isScrub ? 'scrub' : 'change', { key: 'masks', value: updated });
    }

    function deleteMask(id: string) {
        const updated = adjustments.masks.filter((m) => m.id !== id);
        dispatch('change', { key: 'masks', value: updated });
        if (selectedMaskId === id) dispatch('selectMask', updated[0]?.id ?? null);
    }
</script>

<div class="space-y-4">
    <!-- Add Mask Grid + Rubylith Overlay Toggle (O) -->
    <div>
        <div class="mb-2 flex items-center justify-between">
            <span class="text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                Add Mask
            </span>
            <button
                type="button"
                data-rubylith-toggle
                aria-pressed={showMaskOverlay}
                title="Show Rubylith Mask Overlay (O)"
                class="flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[10.5px] font-semibold transition-colors"
                style="background: {showMaskOverlay ? 'rgba(239, 68, 68, 0.2)' : 'var(--bg-surface)'}; color: {showMaskOverlay ? '#EF4444' : 'var(--text-secondary)'};"
                on:click={() => dispatch('toggleMaskOverlay')}
            >
                <Layers size={11} />
                Overlay (O)
            </button>
        </div>
        <div class="grid grid-cols-2 gap-1.5">
            {#each MASK_CREATORS as mc (mc.type)}
                <button
                    type="button"
                    data-mask-create={mc.type}
                    class="flex items-center gap-2 rounded-xl border px-2.5 py-2 text-[11.5px] font-medium transition-all hover:opacity-95"
                    style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                    on:click={() => addMask(mc.type)}
                >
                    <svelte:component this={mc.icon} size={13} style="color: var(--accent);" />
                    <span class="truncate">{mc.label}</span>
                </button>
            {/each}
        </div>
    </div>

    <!-- Active Masks Stack -->
    {#if adjustments.masks.length > 0}
        <div class="space-y-1.5 border-t pt-3" style="border-color: var(--border-subtle);">
            <span class="block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
                Layers ({adjustments.masks.length})
            </span>

            {#each adjustments.masks as mask, idx (mask.id)}
                {@const isSel = mask.id === selectedMaskId}
                <div
                    class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs transition-colors"
                    style="background: {isSel ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {isSel ? 'var(--accent)' : 'var(--border-subtle)'};"
                >
                    <button
                        type="button"
                        class="flex min-w-0 flex-1 items-center gap-1.5 text-left font-medium"
                        style="color: var(--text-primary);"
                        on:click={() => dispatch('selectMask', mask.id)}
                    >
                        {#if idx > 0 && mask.blendOp && mask.blendOp !== 'add'}
                            <span
                                class="rounded px-1 py-0.5 font-mono-tech text-[9px] uppercase"
                                style="background: var(--bg-base); color: var(--accent-text);"
                            >
                                {mask.blendOp === 'subtract' ? '−' : '∩'}
                            </span>
                        {/if}
                        <span class="truncate">{mask.name}</span>
                    </button>
                    <div class="flex shrink-0 items-center gap-1">
                        <button
                            type="button"
                            class="p-1 opacity-70 hover:opacity-100"
                            style="color: {mask.inverted ? 'var(--accent)' : 'var(--text-secondary)'};"
                            title="Invert Mask"
                            on:click={() => updateMask(mask.id, { inverted: !mask.inverted })}
                        >
                            <FlipHorizontal2 size={12} />
                        </button>
                        <button
                            type="button"
                            class="p-1 opacity-70 hover:opacity-100"
                            style="color: var(--text-secondary);"
                            title={mask.active ? 'Hide Mask' : 'Show Mask'}
                            on:click={() => updateMask(mask.id, { active: !mask.active })}
                        >
                            {#if mask.active}<Eye size={12} />{:else}<EyeOff size={12} />{/if}
                        </button>
                        <button
                            type="button"
                            class="p-1 opacity-70 hover:opacity-100"
                            style="color: var(--danger);"
                            title="Delete Mask"
                            on:click={() => deleteMask(mask.id)}
                        >
                            <Trash2 size={12} />
                        </button>
                    </div>
                </div>
            {/each}
        </div>
    {/if}

    <!-- Selected Mask Local Adjustments & Compositing -->
    {#if activeMask}
        <div class="space-y-2 border-t pt-3" style="border-color: var(--border-subtle);">
            <div class="flex items-center justify-between gap-2">
                <span class="text-[11px] font-semibold uppercase tracking-wider" style="color: var(--accent-text);">
                    {activeMask.name}
                </span>
                {#if activeMask.type === 'brush'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Scroll wheel resizes</span>
                {:else if activeMask.type === 'radial_gradient'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Drag dots to resize</span>
                {:else if activeMask.type === 'linear_gradient'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Drag endpoints</span>
                {/if}
            </div>

            <!-- Sub-Mask Compositing (Add / Subtract / Intersect) + Invert -->
            <div class="flex items-center gap-1">
                {#if activeMaskIndex > 0}
                    {#each BLEND_OPS as op (op.id)}
                        {@const curOp = activeMask.blendOp ?? 'add'}
                        <button
                            type="button"
                            data-mask-op={op.id}
                            aria-pressed={curOp === op.id}
                            class="flex-1 rounded-lg py-1 text-[10.5px] font-medium transition-colors"
                            style="background: {curOp === op.id ? 'var(--accent)' : 'var(--bg-surface)'}; color: {curOp === op.id ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                            on:click={() => updateMask(activeMask.id, { blendOp: op.id })}
                        >
                            {op.label}
                        </button>
                    {/each}
                {:else}
                    <span class="flex-1 text-[10px]" style="color: var(--text-tertiary);">
                        Add a 2nd mask to Subtract or Intersect
                    </span>
                {/if}
                <button
                    type="button"
                    aria-pressed={activeMask.inverted}
                    class="rounded-lg px-2.5 py-1 text-[10.5px] font-medium transition-colors"
                    style="background: {activeMask.inverted ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; color: {activeMask.inverted ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                    on:click={() => updateMask(activeMask.id, { inverted: !activeMask.inverted })}
                >
                    {activeMask.inverted ? 'Inverted' : 'Invert'}
                </button>
            </div>

            {#if activeMask.type === 'brush'}
                <div class="rounded-xl p-2.5 space-y-1" style="background: var(--bg-surface);">
                    <SliderRow
                        label="Brush Size"
                        value={brushSize}
                        min={1.5}
                        max={22}
                        step={0.5}
                        defaultValue={7.5}
                        unit="%"
                        on:scrub={(e) => (brushSize = e.detail)}
                        on:change={(e) => (brushSize = e.detail)}
                    />
                    <SliderRow
                        label="Feather"
                        value={brushFeather}
                        min={0}
                        max={100}
                        step={1}
                        defaultValue={50}
                        unit="%"
                        on:scrub={(e) => (brushFeather = e.detail)}
                        on:change={(e) => (brushFeather = e.detail)}
                    />
                    <p class="text-[10px]" style="color: var(--text-tertiary);">
                        Hold Alt while painting to erase · Use mouse wheel or [ / ] to resize
                    </p>
                </div>
            {:else if activeMask.type === 'luminance_range'}
                <SliderRow label="Lum Min" value={activeMask.rangeMin ?? 25} min={0} max={100} step={1} defaultValue={25} on:scrub={(e) => updateMask(activeMask.id, { rangeMin: e.detail }, true)} on:change={(e) => updateMask(activeMask.id, { rangeMin: e.detail })} />
                <SliderRow label="Lum Max" value={activeMask.rangeMax ?? 85} min={0} max={100} step={1} defaultValue={85} on:scrub={(e) => updateMask(activeMask.id, { rangeMax: e.detail }, true)} on:change={(e) => updateMask(activeMask.id, { rangeMax: e.detail })} />
            {:else if activeMask.type === 'color_range'}
                <SliderRow label="Target Hue" value={activeMask.rangeHue ?? 210} min={0} max={360} step={1} defaultValue={210} on:scrub={(e) => updateMask(activeMask.id, { rangeHue: e.detail }, true)} on:change={(e) => updateMask(activeMask.id, { rangeHue: e.detail })} />
                <SliderRow label="Tolerance" value={activeMask.rangeTolerance ?? 35} min={5} max={100} step={1} defaultValue={35} on:scrub={(e) => updateMask(activeMask.id, { rangeTolerance: e.detail }, true)} on:change={(e) => updateMask(activeMask.id, { rangeTolerance: e.detail })} />
            {/if}

            <SliderRow label="Exposure" value={activeMask.adjustments.exposure ?? 0} min={-4} max={4} step={0.05} defaultValue={0} on:scrub={(e) => updateLocalAdj(activeMask.id, 'exposure', e.detail, true)} on:change={(e) => updateLocalAdj(activeMask.id, 'exposure', e.detail)} />
            <SliderRow label="Contrast" value={activeMask.adjustments.contrast ?? 0} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => updateLocalAdj(activeMask.id, 'contrast', e.detail, true)} on:change={(e) => updateLocalAdj(activeMask.id, 'contrast', e.detail)} />
            <SliderRow label="Temp" value={activeMask.adjustments.temperature ?? 6500} min={3000} max={10000} step={50} defaultValue={6500} on:scrub={(e) => updateLocalAdj(activeMask.id, 'temperature', e.detail, true)} on:change={(e) => updateLocalAdj(activeMask.id, 'temperature', e.detail)} />
            <SliderRow label="Saturation" value={activeMask.adjustments.saturation ?? 0} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => updateLocalAdj(activeMask.id, 'saturation', e.detail, true)} on:change={(e) => updateLocalAdj(activeMask.id, 'saturation', e.detail)} />
        </div>
    {:else}
        <p class="py-3 text-center text-[11px]" style="color: var(--text-tertiary);">
            Choose a Smart, Brush, Gradient, or Range mask above to sculpt local tone and color.
        </p>
    {/if}
</div>
