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
            calShadowTint: 0, calRedHue: 0, calRedSat: 0,
            calGreenHue: 0, calGreenSat: 0, calBlueHue: 0, calBlueSat: 0,
        });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between">
        <span class="text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Shadows &amp; Primaries</span>
        <button type="button" class="text-[11px] font-medium opacity-70 hover:opacity-100" style="color: var(--accent-text);" on:click={resetPanel}>Reset</button>
    </div>

    <SliderRow label="Shadow Tint" value={adjustments.calShadowTint} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calShadowTint', e)} on:scrub={(e) => scrub('calShadowTint', e)} />

    <div class="border-t pt-2" style="border-color: var(--border-subtle);">
        <span class="mb-0.5 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Red Primary</span>
        <SliderRow label="Hue" value={adjustments.calRedHue} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calRedHue', e)} on:scrub={(e) => scrub('calRedHue', e)} />
        <SliderRow label="Saturation" value={adjustments.calRedSat} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calRedSat', e)} on:scrub={(e) => scrub('calRedSat', e)} />
    </div>

    <div class="border-t pt-2" style="border-color: var(--border-subtle);">
        <span class="mb-0.5 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Green Primary</span>
        <SliderRow label="Hue" value={adjustments.calGreenHue} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calGreenHue', e)} on:scrub={(e) => scrub('calGreenHue', e)} />
        <SliderRow label="Saturation" value={adjustments.calGreenSat} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calGreenSat', e)} on:scrub={(e) => scrub('calGreenSat', e)} />
    </div>

    <div class="border-t pt-2" style="border-color: var(--border-subtle);">
        <span class="mb-0.5 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Blue Primary</span>
        <SliderRow label="Hue" value={adjustments.calBlueHue} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calBlueHue', e)} on:scrub={(e) => scrub('calBlueHue', e)} />
        <SliderRow label="Saturation" value={adjustments.calBlueSat} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('calBlueSat', e)} on:scrub={(e) => scrub('calBlueSat', e)} />
    </div>
</div>
