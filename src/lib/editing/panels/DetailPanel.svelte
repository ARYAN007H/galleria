<script lang="ts">
    import SliderRow from '../SliderRow.svelte';
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState } from '../adjustments';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{ change: Partial<AdjustmentState>; scrub: Partial<AdjustmentState> }>();

    function update(key: keyof AdjustmentState, e: CustomEvent<number>) {
        dispatch('change', { [key]: e.detail });
    }

    function scrub(key: keyof AdjustmentState, e: CustomEvent<number>) {
        dispatch('scrub', { [key]: e.detail });
    }

    function resetPanel() {
        dispatch('change', {
            sharpenAmount: 0, sharpenRadius: 1.0, sharpenDetail: 25, sharpenMasking: 0,
            nrLuminance: 0, nrLumDetail: 50, nrLumContrast: 50,
            nrColor: 0, nrColorDetail: 50, nrColorSmooth: 50,
        });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between">
        <span class="text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Sharpening</span>
        <button type="button" class="text-[11px] font-medium opacity-70 hover:opacity-100" style="color: var(--accent-text);" on:click={resetPanel}>Reset</button>
    </div>
    <div class="space-y-0.5">
        <SliderRow label="Amount" value={adjustments.sharpenAmount} min={0} max={150} step={1} defaultValue={0} on:change={(e) => update('sharpenAmount', e)} on:scrub={(e) => scrub('sharpenAmount', e)} />
        <SliderRow label="Radius" value={adjustments.sharpenRadius} min={0.5} max={3.0} step={0.1} defaultValue={1.0} on:change={(e) => update('sharpenRadius', e)} on:scrub={(e) => scrub('sharpenRadius', e)} />
        <SliderRow label="Detail" value={adjustments.sharpenDetail} min={0} max={100} step={1} defaultValue={25} on:change={(e) => update('sharpenDetail', e)} on:scrub={(e) => scrub('sharpenDetail', e)} />
        <SliderRow label="Masking" value={adjustments.sharpenMasking} min={0} max={100} step={1} defaultValue={0} on:change={(e) => update('sharpenMasking', e)} on:scrub={(e) => scrub('sharpenMasking', e)} />
    </div>

    <div class="border-t pt-2.5" style="border-color: var(--border-subtle);">
        <span class="mb-1 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Luminance Noise</span>
        <SliderRow label="Amount" value={adjustments.nrLuminance} min={0} max={100} step={1} defaultValue={0} on:change={(e) => update('nrLuminance', e)} on:scrub={(e) => scrub('nrLuminance', e)} />
        <SliderRow label="Detail" value={adjustments.nrLumDetail} min={0} max={100} step={1} defaultValue={50} on:change={(e) => update('nrLumDetail', e)} on:scrub={(e) => scrub('nrLumDetail', e)} />
        <SliderRow label="Contrast" value={adjustments.nrLumContrast} min={0} max={100} step={1} defaultValue={50} on:change={(e) => update('nrLumContrast', e)} on:scrub={(e) => scrub('nrLumContrast', e)} />
    </div>

    <div class="border-t pt-2.5" style="border-color: var(--border-subtle);">
        <span class="mb-1 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Color Noise</span>
        <SliderRow label="Amount" value={adjustments.nrColor} min={0} max={100} step={1} defaultValue={0} on:change={(e) => update('nrColor', e)} on:scrub={(e) => scrub('nrColor', e)} />
        <SliderRow label="Detail" value={adjustments.nrColorDetail} min={0} max={100} step={1} defaultValue={50} on:change={(e) => update('nrColorDetail', e)} on:scrub={(e) => scrub('nrColorDetail', e)} />
        <SliderRow label="Smoothness" value={adjustments.nrColorSmooth} min={0} max={100} step={1} defaultValue={50} on:change={(e) => update('nrColorSmooth', e)} on:scrub={(e) => scrub('nrColorSmooth', e)} />
    </div>
</div>
