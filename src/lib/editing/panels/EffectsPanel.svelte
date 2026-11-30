<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { Dices } from 'lucide-svelte';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
    }>();

    function emit(key: keyof AdjustmentState, value: unknown) {
        dispatch('change', { key, value });
    }

    function scrub(key: keyof AdjustmentState, value: unknown) {
        dispatch('scrub', { key, value });
    }

    function randomizeSeed() {
        emit('grainSeed', Math.floor(Math.random() * 99999));
    }

    function handleVignetteStyle(e: Event) {
        emit('vignetteStyle', (e.currentTarget as HTMLSelectElement).value);
    }
</script>

<div class="space-y-4">
    <!-- Post-Crop Vignette -->
    <div class="space-y-0.5">
        <div class="mb-1 flex items-center justify-between">
            <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                Post-Crop Vignette
            </span>
            <select
                value={adjustments.vignetteStyle}
                aria-label="Vignette style"
                class="rounded border px-2 py-0.5 text-[10.5px] outline-none"
                style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                on:change={handleVignetteStyle}
            >
                <option value="highlightPriority">Highlight Priority</option>
                <option value="colorPriority">Color Priority</option>
                <option value="paintOverlay">Paint Overlay</option>
            </select>
        </div>

        <SliderRow label="Amount" value={adjustments.vignetteAmount} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('vignetteAmount', e.detail)} on:change={(e) => emit('vignetteAmount', e.detail)} />
        <SliderRow label="Midpoint" value={adjustments.vignetteMidpoint} min={0} max={100} step={1} defaultValue={50} on:scrub={(e) => scrub('vignetteMidpoint', e.detail)} on:change={(e) => emit('vignetteMidpoint', e.detail)} />
        <SliderRow label="Roundness" value={adjustments.vignetteRoundness} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('vignetteRoundness', e.detail)} on:change={(e) => emit('vignetteRoundness', e.detail)} />
        <SliderRow label="Feather" value={adjustments.vignetteFeather} min={0} max={100} step={1} defaultValue={50} on:scrub={(e) => scrub('vignetteFeather', e.detail)} on:change={(e) => emit('vignetteFeather', e.detail)} />
        <SliderRow label="Highlights" value={adjustments.vignetteHighlights} min={0} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('vignetteHighlights', e.detail)} on:change={(e) => emit('vignetteHighlights', e.detail)} />
    </div>

    <!-- Process V4 Resolution-Independent Film Grain (LightCraft v0.21) -->
    <div class="space-y-1 border-t pt-3" style="border-color: var(--border-subtle);">
        <div class="mb-1 flex items-center justify-between">
            <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                Film Grain · Process V{adjustments.grainVersion}
            </span>
            <div class="flex items-center gap-1.5">
                <button
                    type="button"
                    class="rounded border px-1.5 py-0.5 font-mono-tech text-[10px]"
                    style="border-color: var(--border-subtle); background: {adjustments.grainVersion === 4 ? 'var(--accent-subtle)' : 'transparent'}; color: {adjustments.grainVersion === 4 ? 'var(--accent-text)' : 'var(--text-tertiary)'};"
                    on:click={() => emit('grainVersion', adjustments.grainVersion === 4 ? 3 : 4)}
                >
                    V{adjustments.grainVersion}
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px]"
                    style="border-color: var(--border-subtle); color: var(--text-secondary);"
                    title="Randomize organic grain seed"
                    on:click={randomizeSeed}
                >
                    <Dices size={11} />
                    Seed
                </button>
            </div>
        </div>

        <SliderRow label="Amount" value={adjustments.grainAmount} min={0} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('grainAmount', e.detail)} on:change={(e) => emit('grainAmount', e.detail)} />
        <SliderRow label="Size" value={adjustments.grainSize} min={1} max={100} step={1} defaultValue={25} on:scrub={(e) => scrub('grainSize', e.detail)} on:change={(e) => emit('grainSize', e.detail)} />
        <SliderRow label="Roughness" value={adjustments.grainRoughness} min={0} max={100} step={1} defaultValue={50} on:scrub={(e) => scrub('grainRoughness', e.detail)} on:change={(e) => emit('grainRoughness', e.detail)} />
    </div>
</div>
