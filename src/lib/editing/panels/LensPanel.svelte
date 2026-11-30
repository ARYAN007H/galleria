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
            lensDistortion: 0, lensVignetting: 0, lensCaRed: 0, lensCaBlue: 0,
            removeCA: false, lensProfileEnabled: false, profileDistortion: 100,
            profileVignetting: 100, defringePurple: 0, defringeGreen: 0,
        });
    }

    function toggleFlag(key: 'removeCA' | 'lensProfileEnabled') {
        dispatch('change', { [key]: !adjustments[key] });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between">
        <label class="flex cursor-pointer items-center gap-2 text-xs font-medium" style="color: var(--text-primary);">
            <input type="checkbox" checked={adjustments.lensProfileEnabled} on:change={() => toggleFlag('lensProfileEnabled')} />
            <span>Profile Corrections</span>
        </label>
        <button type="button" class="text-[11px] font-medium opacity-70 hover:opacity-100" style="color: var(--accent-text);" on:click={resetPanel}>Reset</button>
    </div>

    {#if adjustments.lensProfileEnabled}
        <div class="space-y-0.5">
            <SliderRow label="Distortion" value={adjustments.profileDistortion} min={0} max={100} step={1} defaultValue={100} on:change={(e) => update('profileDistortion', e)} on:scrub={(e) => scrub('profileDistortion', e)} />
            <SliderRow label="Vignetting" value={adjustments.profileVignetting} min={0} max={100} step={1} defaultValue={100} on:change={(e) => update('profileVignetting', e)} on:scrub={(e) => scrub('profileVignetting', e)} />
        </div>
    {/if}

    <div class="border-t pt-2.5" style="border-color: var(--border-subtle);">
        <span class="mb-1 block text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">Manual Optics</span>
        <SliderRow label="Distortion" value={adjustments.lensDistortion} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('lensDistortion', e)} on:scrub={(e) => scrub('lensDistortion', e)} />
        <SliderRow label="Vignetting" value={adjustments.lensVignetting} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('lensVignetting', e)} on:scrub={(e) => scrub('lensVignetting', e)} />
    </div>

    <div class="border-t pt-2.5" style="border-color: var(--border-subtle);">
        <label class="mb-1.5 flex cursor-pointer items-center gap-2 text-xs font-medium" style="color: var(--text-primary);">
            <input type="checkbox" checked={adjustments.removeCA} on:change={() => toggleFlag('removeCA')} />
            <span>Remove Chromatic Aberration</span>
        </label>
        <SliderRow label="Red / Cyan" value={adjustments.lensCaRed} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('lensCaRed', e)} on:scrub={(e) => scrub('lensCaRed', e)} />
        <SliderRow label="Blue / Yellow" value={adjustments.lensCaBlue} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => update('lensCaBlue', e)} on:scrub={(e) => scrub('lensCaBlue', e)} />
        <SliderRow label="Defringe Purple" value={adjustments.defringePurple} min={0} max={100} step={1} defaultValue={0} on:change={(e) => update('defringePurple', e)} on:scrub={(e) => scrub('defringePurple', e)} />
        <SliderRow label="Defringe Green" value={adjustments.defringeGreen} min={0} max={100} step={1} defaultValue={0} on:change={(e) => update('defringeGreen', e)} on:scrub={(e) => scrub('defringeGreen', e)} />
    </div>
</div>
