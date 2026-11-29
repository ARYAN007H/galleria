<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, MaskLayer, MaskType } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import {
        Plus,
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
    } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let selectedMaskId: string | null = null;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
        selectMask: string | null;
    }>();

    $: activeMask = adjustments.masks.find((m) => m.id === selectedMaskId) ?? null;

    const MASK_CREATORS: Array<{ type: MaskType; label: string; icon: typeof Sparkles }> = [
        { type: 'ai_subject', label: 'AI Subject', icon: Sparkles },
        { type: 'ai_sky', label: 'AI Sky', icon: Sparkles },
        { type: 'ai_background', label: 'AI Background', icon: Sparkles },
        { type: 'brush', label: 'Brush', icon: Paintbrush },
        { type: 'linear_gradient', label: 'Linear', icon: Minus },
        { type: 'radial_gradient', label: 'Radial', icon: Circle },
        { type: 'luminance_range', label: 'Lum Range', icon: SunMedium },
        { type: 'color_range', label: 'Color Range', icon: Palette },
    ];

    function addMask(type: MaskType) {
        const meta = MASK_CREATORS.find((m) => m.type === type);
        const mask: MaskLayer = {
            id: `mask-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
            name: `${meta?.label ?? 'Mask'} ${adjustments.masks.length + 1}`,
            type,
            active: true,
            inverted: false,
            x1: type === 'linear_gradient' ? 0.5 : 0.5,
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
    <!-- Add Mask Grid -->
    <div>
        <span class="mb-2 block text-[11px] font-semibold uppercase tracking-wider" style="color: var(--text-tertiary);">
            Add Mask
        </span>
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

            {#each adjustments.masks as mask (mask.id)}
                {@const isSel = mask.id === selectedMaskId}
                <div
                    class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs transition-colors"
                    style="background: {isSel ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {isSel ? 'var(--accent)' : 'var(--border-subtle)'};"
                >
                    <button
                        type="button"
                        class="min-w-0 flex-1 truncate text-left font-medium"
                        style="color: var(--text-primary);"
                        on:click={() => dispatch('selectMask', mask.id)}
                    >
                        {mask.name}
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

    <!-- Selected Mask Local Adjustments -->
    {#if activeMask}
        <div class="space-y-1 border-t pt-3" style="border-color: var(--border-subtle);">
            <div class="mb-1 flex items-center justify-between gap-2">
                <span class="text-[11px] font-semibold uppercase tracking-wider" style="color: var(--accent-text);">
                    {activeMask.name}
                </span>
                {#if activeMask.type === 'brush'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Paint on photo</span>
                {:else if activeMask.type === 'radial_gradient'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Drag dots to resize</span>
                {:else if activeMask.type === 'linear_gradient'}
                    <span class="text-[10px]" style="color: var(--text-tertiary);">Drag endpoints</span>
                {/if}
            </div>

            {#if activeMask.type === 'luminance_range'}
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
            Choose an AI, Brush, Gradient, or Range mask above to sculpt local tone and color.
        </p>
    {/if}
</div>
