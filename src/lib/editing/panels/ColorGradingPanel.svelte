<script lang="ts">
    import ColorWheel from '../ColorWheel.svelte';
    import SliderRow from '../SliderRow.svelte';
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, ColorWheelState } from '../adjustments';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{ change: Partial<AdjustmentState>; scrub: Partial<AdjustmentState> }>();

    function onWheelChange(key: 'cgShadows' | 'cgMidtones' | 'cgHighlights' | 'cgGlobal', e: CustomEvent<ColorWheelState>) {
        dispatch('change', { [key]: e.detail });
    }

    function resetPanel() {
        dispatch('change', {
            cgShadows: { hue: 0, saturation: 0, luminance: 0 },
            cgMidtones: { hue: 0, saturation: 0, luminance: 0 },
            cgHighlights: { hue: 0, saturation: 0, luminance: 0 },
            cgGlobal: { hue: 0, saturation: 0, luminance: 0 },
            cgBlending: 50,
            cgBalance: 0,
        });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between">
        <span class="text-[10.5px] font-medium uppercase tracking-wider" style="color: var(--text-tertiary);">
            3-Way &amp; Global Wheels
        </span>
        <button
            type="button"
            class="text-[11px] font-medium transition-opacity hover:opacity-100 opacity-70"
            style="color: var(--accent-text);"
            on:click={resetPanel}
        >
            Reset
        </button>
    </div>

    <div class="grid grid-cols-2 justify-items-center gap-3">
        <ColorWheel label="Shadows" value={adjustments.cgShadows} on:change={(e) => onWheelChange('cgShadows', e)} />
        <ColorWheel label="Midtones" value={adjustments.cgMidtones} on:change={(e) => onWheelChange('cgMidtones', e)} />
        <ColorWheel label="Highlights" value={adjustments.cgHighlights} on:change={(e) => onWheelChange('cgHighlights', e)} />
        <ColorWheel label="Global" value={adjustments.cgGlobal ?? { hue: 0, saturation: 0, luminance: 0 }} on:change={(e) => onWheelChange('cgGlobal', e)} />
    </div>

    <div class="space-y-0.5 border-t pt-2.5" style="border-color: var(--border-subtle);">
        <SliderRow label="Blending" value={adjustments.cgBlending} min={0} max={100} step={1} defaultValue={50} on:change={(e) => dispatch('change', { cgBlending: e.detail })} on:scrub={(e) => dispatch('scrub', { cgBlending: e.detail })} />
        <SliderRow label="Balance" value={adjustments.cgBalance} min={-100} max={100} step={1} defaultValue={0} on:change={(e) => dispatch('change', { cgBalance: e.detail })} on:scrub={(e) => dispatch('scrub', { cgBalance: e.detail })} />
    </div>
</div>
