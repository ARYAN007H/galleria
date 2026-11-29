<script lang="ts">
    import ToneCurve from '../ToneCurve.svelte';
    import SliderRow from '../SliderRow.svelte';
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, ToneCurvePoint } from '../adjustments';
    import type { HistogramData } from '../imageProcessor';

    export let adjustments: AdjustmentState;
    export let histogramData: HistogramData | null = null;

    const dispatch = createEventDispatcher<{ change: Partial<AdjustmentState>; scrub: Partial<AdjustmentState> }>();

    $: activeChannel = adjustments.toneCurveChannel;

    const channels: { id: 'rgb' | 'r' | 'g' | 'b'; label: string; color: string }[] = [
        { id: 'rgb', label: 'RGB', color: '#F3F4F6' },
        { id: 'r', label: 'R', color: '#EF4444' },
        { id: 'g', label: 'G', color: '#22C55E' },
        { id: 'b', label: 'B', color: '#3B82F6' },
    ];

    function getPoints(ch: string): ToneCurvePoint[] {
        switch (ch) {
            case 'r': return adjustments.toneCurveR;
            case 'g': return adjustments.toneCurveG;
            case 'b': return adjustments.toneCurveB;
            default: return adjustments.toneCurveRgb;
        }
    }

    function setChannel(ch: 'rgb' | 'r' | 'g' | 'b') {
        dispatch('change', { toneCurveChannel: ch });
    }

    function onCurveChange(e: CustomEvent<ToneCurvePoint[]>) {
        const key = activeChannel === 'rgb' ? 'toneCurveRgb'
            : activeChannel === 'r' ? 'toneCurveR'
            : activeChannel === 'g' ? 'toneCurveG'
            : 'toneCurveB';
        dispatch('change', { [key]: e.detail });
    }

    function applyPreset(preset: string) {
        const key = activeChannel === 'rgb' ? 'toneCurveRgb'
            : activeChannel === 'r' ? 'toneCurveR'
            : activeChannel === 'g' ? 'toneCurveG'
            : 'toneCurveB';

        let pts: ToneCurvePoint[];
        switch (preset) {
            case 'linear':
                pts = [{ x: 0, y: 0 }, { x: 255, y: 255 }];
                break;
            case 'medium':
                pts = [{ x: 0, y: 0 }, { x: 60, y: 45 }, { x: 195, y: 210 }, { x: 255, y: 255 }];
                break;
            case 'strong':
                pts = [{ x: 0, y: 0 }, { x: 50, y: 25 }, { x: 205, y: 230 }, { x: 255, y: 255 }];
                break;
            case 'faded':
                pts = [{ x: 0, y: 30 }, { x: 50, y: 55 }, { x: 205, y: 215 }, { x: 255, y: 240 }];
                break;
            default:
                return;
        }
        dispatch('change', { [key]: pts });
    }

    function resetPanel() {
        dispatch('change', {
            toneCurveRgb: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
            toneCurveR: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
            toneCurveG: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
            toneCurveB: [{ x: 0, y: 0 }, { x: 255, y: 255 }],
            tcParametricHighlights: 0,
            tcParametricLights: 0,
            tcParametricDarks: 0,
            tcParametricShadows: 0,
        });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between gap-2">
        <div class="grid flex-1 grid-cols-4 gap-1">
            {#each channels as ch}
                <button
                    type="button"
                    class="rounded-lg border py-1 font-mono-tech text-[11px] font-semibold transition-all"
                    style="border-color: {activeChannel === ch.id ? ch.color : 'var(--border-subtle)'}; color: {ch.color}; opacity: {activeChannel === ch.id ? 1 : 0.55}; background: {activeChannel === ch.id ? 'var(--bg-elevated)' : 'transparent'};"
                    on:click={() => setChannel(ch.id)}
                >
                    {ch.label}
                </button>
            {/each}
        </div>
        <button
            type="button"
            class="shrink-0 text-[11px] font-medium opacity-70 hover:opacity-100"
            style="color: var(--accent-text);"
            on:click={resetPanel}
        >
            Reset
        </button>
    </div>

    <ToneCurve
        points={getPoints(activeChannel)}
        channel={activeChannel}
        {histogramData}
        on:change={onCurveChange}
    />

    <div class="grid grid-cols-4 gap-1.5">
        <button type="button" class="rounded-lg py-1.5 text-[11px] font-medium transition-opacity hover:opacity-90" style="background: var(--bg-elevated); color: var(--text-secondary);" on:click={() => applyPreset('linear')}>Linear</button>
        <button type="button" class="rounded-lg py-1.5 text-[11px] font-medium transition-opacity hover:opacity-90" style="background: var(--bg-elevated); color: var(--text-secondary);" on:click={() => applyPreset('medium')}>Medium</button>
        <button type="button" class="rounded-lg py-1.5 text-[11px] font-medium transition-opacity hover:opacity-90" style="background: var(--bg-elevated); color: var(--text-secondary);" on:click={() => applyPreset('strong')}>Strong</button>
        <button type="button" class="rounded-lg py-1.5 text-[11px] font-medium transition-opacity hover:opacity-90" style="background: var(--bg-elevated); color: var(--text-secondary);" on:click={() => applyPreset('faded')}>Faded</button>
    </div>

    {#if activeChannel === 'rgb'}
        <div class="space-y-0.5 border-t pt-2.5" style="border-color: var(--border-subtle);">
            <SliderRow label="Highlights" value={adjustments.tcParametricHighlights} min={-100} max={100} defaultValue={0} on:change={(e) => dispatch('change', { tcParametricHighlights: e.detail })} on:scrub={(e) => dispatch('scrub', { tcParametricHighlights: e.detail })} />
            <SliderRow label="Lights" value={adjustments.tcParametricLights} min={-100} max={100} defaultValue={0} on:change={(e) => dispatch('change', { tcParametricLights: e.detail })} on:scrub={(e) => dispatch('scrub', { tcParametricLights: e.detail })} />
            <SliderRow label="Darks" value={adjustments.tcParametricDarks} min={-100} max={100} defaultValue={0} on:change={(e) => dispatch('change', { tcParametricDarks: e.detail })} on:scrub={(e) => dispatch('scrub', { tcParametricDarks: e.detail })} />
            <SliderRow label="Shadows" value={adjustments.tcParametricShadows} min={-100} max={100} defaultValue={0} on:change={(e) => dispatch('change', { tcParametricShadows: e.detail })} on:scrub={(e) => dispatch('scrub', { tcParametricShadows: e.detail })} />
        </div>
    {/if}
</div>
