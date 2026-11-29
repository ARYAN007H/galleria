<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { Sparkles, RotateCcw } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let autoEnhancing = false;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
        autoEnhance: void;
        resetSection: void;
    }>();

    const WB_MODES: Array<{ id: AdjustmentState['wbMode']; label: string; temp?: number; tint?: number }> = [
        { id: 'asShot', label: 'As Shot', temp: 6500, tint: 0 },
        { id: 'daylight', label: 'Daylight', temp: 5500, tint: 4 },
        { id: 'cloudy', label: 'Cloudy', temp: 6500, tint: 8 },
        { id: 'shade', label: 'Shade', temp: 7500, tint: 10 },
        { id: 'tungsten', label: 'Tungsten', temp: 3400, tint: -4 },
        { id: 'fluorescent', label: 'Fluorescent', temp: 4200, tint: 18 },
        { id: 'custom', label: 'Custom' },
    ];

    function emit(key: keyof AdjustmentState, value: unknown) {
        dispatch('change', { key, value });
    }

    function scrub(key: keyof AdjustmentState, value: unknown) {
        dispatch('scrub', { key, value });
    }

    function handleWbSelect(e: Event) {
        const mode = (e.target as HTMLSelectElement).value as AdjustmentState['wbMode'];
        const preset = WB_MODES.find((w) => w.id === mode);
        emit('wbMode', mode);
        if (preset?.temp !== undefined) emit('temperature', preset.temp);
        if (preset?.tint !== undefined) emit('tint', preset.tint);
    }
</script>

<div class="space-y-4">
    <!-- Treatment (Color / B&W) + HDR Mode + Auto Tone -->
    <div class="flex items-center justify-between gap-2">
        <div
            class="flex flex-1 rounded-md border p-0.5"
            style="border-color: var(--border-subtle); background: var(--bg-base);"
            role="group"
            aria-label="Color Treatment"
        >
            <button
                type="button"
                class="flex-1 rounded py-1 text-[11px] font-medium transition-colors"
                style="background: {adjustments.treatment === 'color' ? 'var(--bg-surface-active)' : 'transparent'}; color: {adjustments.treatment === 'color' ? 'var(--text-primary)' : 'var(--text-tertiary)'};"
                on:click={() => emit('treatment', 'color')}
            >
                Color
            </button>
            <button
                type="button"
                class="flex-1 rounded py-1 text-[11px] font-medium transition-colors"
                style="background: {adjustments.treatment === 'bw' ? 'var(--bg-surface-active)' : 'transparent'}; color: {adjustments.treatment === 'bw' ? 'var(--text-primary)' : 'var(--text-tertiary)'};"
                on:click={() => emit('treatment', 'bw')}
            >
                B&amp;W
            </button>
        </div>

        <button
            type="button"
            class="rounded-full border px-3 py-1.5 font-mono-tech text-[11px] font-semibold transition-colors"
            style="background: {adjustments.hdrEnabled ? 'var(--accent)' : 'var(--bg-base)'}; border-color: {adjustments.hdrEnabled ? 'var(--accent)' : 'var(--border-default)'}; color: {adjustments.hdrEnabled ? 'var(--accent-on)' : 'var(--text-secondary)'};"
            title="High Dynamic Range Mode"
            on:click={() => emit('hdrEnabled', !adjustments.hdrEnabled)}
        >
            HDR
        </button>

        <button
            type="button"
            disabled={autoEnhancing}
            class="flex items-center gap-1 rounded-md border px-2.5 py-1.5 text-[11px] font-medium whitespace-nowrap transition-colors"
            style="border-color: var(--border-default); background: var(--bg-surface); color: var(--text-primary);"
            on:click={() => dispatch('autoEnhance')}
        >
            <Sparkles size={12} style="color: var(--accent);" />
            {autoEnhancing ? '…' : 'Auto'}
        </button>
    </div>

    {#if adjustments.hdrEnabled}
        <div
            class="rounded-md border p-2.5"
            style="background: var(--accent-subtle); border-color: var(--accent);"
        >
            <div class="mb-1 flex items-center justify-between font-mono-tech text-[10px]" style="color: var(--accent-text);">
                <span>HDR HEADROOM (V0.21)</span>
                <span>+{adjustments.hdrMaxBoost.toFixed(1)} STOPS</span>
            </div>
            <SliderRow
                label="HDR Boost"
                value={adjustments.hdrMaxBoost}
                min={1.0}
                max={4.0}
                step={0.1}
                defaultValue={2.0}
                on:scrub={(e) => scrub('hdrMaxBoost', e.detail)}
                on:change={(e) => emit('hdrMaxBoost', e.detail)}
            />
        </div>
    {/if}

    <!-- White Balance -->
    <div class="space-y-1">
        <div class="flex items-center justify-between">
            <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                White Balance
            </span>
            <select
                value={adjustments.wbMode}
                aria-label="White balance preset"
                class="rounded border px-2 py-0.5 text-[11px] outline-none"
                style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                on:change={handleWbSelect}
            >
                {#each WB_MODES as wb}
                    <option value={wb.id}>{wb.label}</option>
                {/each}
            </select>
        </div>

        <SliderRow
            label="Temp"
            value={adjustments.temperature}
            min={2000}
            max={12000}
            step={50}
            defaultValue={6500}
            on:scrub={(e) => scrub('temperature', e.detail)}
            on:change={(e) => {
                emit('wbMode', 'custom');
                emit('temperature', e.detail);
            }}
        />
        <SliderRow
            label="Tint"
            value={adjustments.tint}
            min={-150}
            max={150}
            step={1}
            defaultValue={0}
            on:scrub={(e) => scrub('tint', e.detail)}
            on:change={(e) => {
                emit('wbMode', 'custom');
                emit('tint', e.detail);
            }}
        />
    </div>

    <!-- Tone -->
    <div class="space-y-0.5 border-t pt-3" style="border-color: var(--border-subtle);">
        <div class="mb-1 flex items-center justify-between">
            <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                Tone
            </span>
            <button
                type="button"
                class="flex items-center gap-1 text-[10px] hover:underline"
                style="color: var(--text-tertiary);"
                on:click={() => dispatch('resetSection')}
            >
                <RotateCcw size={10} /> Reset
            </button>
        </div>

        <SliderRow label="Exposure" value={adjustments.exposure} min={-4} max={4} step={0.05} defaultValue={0} on:scrub={(e) => scrub('exposure', e.detail)} on:change={(e) => emit('exposure', e.detail)} />
        <SliderRow label="Contrast" value={adjustments.contrast} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('contrast', e.detail)} on:change={(e) => emit('contrast', e.detail)} />
        <SliderRow label="Highlights" value={adjustments.highlights} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('highlights', e.detail)} on:change={(e) => emit('highlights', e.detail)} />
        <SliderRow label="Shadows" value={adjustments.shadows} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('shadows', e.detail)} on:change={(e) => emit('shadows', e.detail)} />
        <SliderRow label="Whites" value={adjustments.whites} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('whites', e.detail)} on:change={(e) => emit('whites', e.detail)} />
        <SliderRow label="Blacks" value={adjustments.blacks} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('blacks', e.detail)} on:change={(e) => emit('blacks', e.detail)} />
    </div>

    <!-- Presence -->
    <div class="space-y-0.5 border-t pt-3" style="border-color: var(--border-subtle);">
        <span class="font-mono-tech mb-1 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
            Presence
        </span>
        <SliderRow label="Texture" value={adjustments.texture} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('texture', e.detail)} on:change={(e) => emit('texture', e.detail)} />
        <SliderRow label="Clarity" value={adjustments.clarity} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('clarity', e.detail)} on:change={(e) => emit('clarity', e.detail)} />
        <SliderRow label="Dehaze" value={adjustments.dehaze} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('dehaze', e.detail)} on:change={(e) => emit('dehaze', e.detail)} />
        {#if adjustments.treatment === 'color'}
            <SliderRow label="Vibrance" value={adjustments.vibrance} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('vibrance', e.detail)} on:change={(e) => emit('vibrance', e.detail)} />
            <SliderRow label="Saturation" value={adjustments.saturation} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => scrub('saturation', e.detail)} on:change={(e) => emit('saturation', e.detail)} />
        {/if}
    </div>
</div>
