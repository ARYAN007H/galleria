<script lang="ts">
    import SliderRow from '../SliderRow.svelte';
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState } from '../adjustments';
    import { HSL_COLORS, HSL_COLOR_HEX } from '../adjustments';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{ change: Partial<AdjustmentState>; scrub: Partial<AdjustmentState> }>();

    let viewMode: 'hue' | 'saturation' | 'luminance' = 'hue';

    function updateHSL(colorIdx: number, prop: 'hue' | 'saturation' | 'luminance', value: number) {
        const updated = adjustments.hsl.map((h, i) =>
            i === colorIdx ? { ...h, [prop]: value } : { ...h },
        );
        dispatch('change', { hsl: updated });
    }

    function scrubHSL(colorIdx: number, prop: 'hue' | 'saturation' | 'luminance', value: number) {
        const updated = adjustments.hsl.map((h, i) =>
            i === colorIdx ? { ...h, [prop]: value } : { ...h },
        );
        dispatch('scrub', { hsl: updated });
    }

    function resetPanel() {
        dispatch('change', { hsl: Array.from({ length: 8 }, () => ({ hue: 0, saturation: 0, luminance: 0 })) });
    }

    function updateBwMix(idx: number, value: number) {
        const updated = [...(adjustments.bwMix ?? Array.from({ length: 8 }, () => 0))];
        updated[idx] = value;
        dispatch('change', { bwMix: updated });
    }

    function scrubBwMix(idx: number, value: number) {
        const updated = [...(adjustments.bwMix ?? Array.from({ length: 8 }, () => 0))];
        updated[idx] = value;
        dispatch('scrub', { bwMix: updated });
    }

    const propConfig = {
        hue: { min: -180, max: 180, label: 'Hue' },
        saturation: { min: -100, max: 100, label: 'Saturation' },
        luminance: { min: -100, max: 100, label: 'Luminance' },
    };
</script>

<div class="space-y-2.5">
    {#if adjustments.treatment === 'bw'}
        <div class="flex items-center justify-between">
            <span class="text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">B&amp;W Channel Mix</span>
            <button type="button" class="text-[11px] font-medium opacity-70 hover:opacity-100" style="color: var(--accent-text);" on:click={() => dispatch('change', { bwMix: Array.from({ length: 8 }, () => 0) })}>Reset</button>
        </div>
        {#each HSL_COLORS as color, idx}
            <div class="flex items-center gap-2">
                <span class="h-2.5 w-2.5 shrink-0 rounded-full" style="background: {HSL_COLOR_HEX[color]}; filter: grayscale(1);" />
                <div class="min-w-0 flex-1">
                    <SliderRow label={color} value={adjustments.bwMix?.[idx] ?? 0} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => updateBwMix(idx, e.detail)} on:scrub={(e) => scrubBwMix(idx, e.detail)} />
                </div>
            </div>
        {/each}
    {:else}
        <div class="flex items-center justify-between gap-2">
            <div class="grid flex-1 grid-cols-3 gap-1 rounded-xl p-0.5" style="background: var(--bg-elevated);">
                <button type="button" class="rounded-lg py-1 text-[11px] font-medium transition-colors" style="background: {viewMode === 'hue' ? 'var(--accent-subtle)' : 'transparent'}; color: {viewMode === 'hue' ? 'var(--accent-text)' : 'var(--text-tertiary)'};" on:click={() => (viewMode = 'hue')}>Hue</button>
                <button type="button" class="rounded-lg py-1 text-[11px] font-medium transition-colors" style="background: {viewMode === 'saturation' ? 'var(--accent-subtle)' : 'transparent'}; color: {viewMode === 'saturation' ? 'var(--accent-text)' : 'var(--text-tertiary)'};" on:click={() => (viewMode = 'saturation')}>Sat</button>
                <button type="button" class="rounded-lg py-1 text-[11px] font-medium transition-colors" style="background: {viewMode === 'luminance' ? 'var(--accent-subtle)' : 'transparent'}; color: {viewMode === 'luminance' ? 'var(--accent-text)' : 'var(--text-tertiary)'};" on:click={() => (viewMode = 'luminance')}>Lum</button>
            </div>
            <button type="button" class="shrink-0 text-[11px] font-medium opacity-70 hover:opacity-100" style="color: var(--accent-text);" on:click={resetPanel}>Reset</button>
        </div>

        {#each HSL_COLORS as color, idx}
            <div class="flex items-center gap-2">
                <span class="h-2.5 w-2.5 shrink-0 rounded-full" style="background: {HSL_COLOR_HEX[color]};" />
                <div class="min-w-0 flex-1">
                    <SliderRow label={color} value={adjustments.hsl[idx][viewMode]} min={propConfig[viewMode].min} max={propConfig[viewMode].max} step={1} defaultValue={0} on:change={(e) => updateHSL(idx, viewMode, e.detail)} on:scrub={(e) => scrubHSL(idx, viewMode, e.detail)} />
                </div>
            </div>
        {/each}
    {/if}
</div>
