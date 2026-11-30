<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, BokehShape } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { Crosshair, Sparkles } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let focusPickerActive = false;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown } | Partial<AdjustmentState>;
        scrub: { key: keyof AdjustmentState; value: unknown } | Partial<AdjustmentState>;
        activateFocusPicker: void;
    }>();

    const SHAPES: Array<{ id: BokehShape; label: string }> = [
        { id: 'circle', label: 'Circle' },
        { id: 'bubble', label: 'Bubble' },
        { id: 'pentagon', label: '5-Blade' },
        { id: 'ring', label: 'Reflect' },
        { id: 'catseye', label: 'Catseye' },
    ];

    function emit(key: keyof AdjustmentState, value: unknown) {
        dispatch('change', { key, value });
    }

    function emitPatch(patch: Partial<AdjustmentState>) {
        dispatch('change', patch);
    }

    function scrub(key: keyof AdjustmentState, value: unknown) {
        dispatch('scrub', { key, value });
    }

    function handleToggleEnabled() {
        const nextEnabled = !adjustments.lensBlurEnabled;
        emitPatch({
            lensBlurEnabled: nextEnabled,
            lensBlurAmount: nextEnabled && adjustments.lensBlurAmount <= 0 ? 35 : adjustments.lensBlurAmount,
        });
    }

    function handleAiSubjectFocus() {
        emitPatch({
            lensBlurEnabled: true,
            lensBlurAiFocus: true,
            lensBlurFocusX: 0.5,
            lensBlurFocusY: 0.45,
            lensBlurAmount: adjustments.lensBlurAmount > 0 ? adjustments.lensBlurAmount : 35,
        });
    }
</script>

<div class="space-y-3.5">
    <div class="flex items-center justify-between">
        <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
            Lens Blur · Bokeh Engine
        </span>
        <button
            type="button"
            data-lensblur-toggle
            class="rounded-full border px-3 py-1 text-[11px] font-semibold transition-colors"
            style="background: {adjustments.lensBlurEnabled ? 'var(--accent)' : 'var(--bg-surface)'}; border-color: {adjustments.lensBlurEnabled ? 'var(--accent)' : 'var(--border-default)'}; color: {adjustments.lensBlurEnabled ? 'var(--accent-on)' : 'var(--text-secondary)'};"
            on:click={handleToggleEnabled}
        >
            {adjustments.lensBlurEnabled ? 'Enabled' : 'Off'}
        </button>
    </div>

    <div class="space-y-1 transition-opacity {adjustments.lensBlurEnabled ? 'opacity-100' : 'opacity-50'}">
        <SliderRow label="Blur Amount" value={adjustments.lensBlurAmount} min={0} max={100} step={1} defaultValue={35} on:scrub={(e) => scrub('lensBlurAmount', e.detail)} on:change={(e) => emit('lensBlurAmount', e.detail)} />
        <SliderRow label="Focal Range" value={adjustments.lensBlurFocalRange} min={5} max={100} step={1} defaultValue={30} on:scrub={(e) => scrub('lensBlurFocalRange', e.detail)} on:change={(e) => emit('lensBlurFocalRange', e.detail)} />
        <SliderRow label="Bokeh Boost" value={adjustments.lensBlurBokehBoost} min={0} max={100} step={1} defaultValue={25} on:scrub={(e) => scrub('lensBlurBokehBoost', e.detail)} on:change={(e) => emit('lensBlurBokehBoost', e.detail)} />

        <div class="pt-2">
            <span class="font-mono-tech mb-1.5 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                Aperture Bokeh Shape
            </span>
            <div class="grid grid-cols-5 gap-1">
                {#each SHAPES as sh (sh.id)}
                    <button
                        type="button"
                        class="rounded border py-1.5 text-[10px] font-medium transition-colors"
                        style="background: {adjustments.lensBlurBokehShape === sh.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {adjustments.lensBlurBokehShape === sh.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: {adjustments.lensBlurBokehShape === sh.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                        on:click={() => emit('lensBlurBokehShape', sh.id)}
                    >
                        {sh.label}
                    </button>
                {/each}
            </div>
        </div>

        <div class="flex items-center gap-2 pt-2">
            <button
                type="button"
                data-ai-focus-btn
                class="flex flex-1 items-center justify-center gap-1.5 rounded-xl border py-1.5 text-[11px] font-medium transition-colors"
                style="background: {adjustments.lensBlurAiFocus && !focusPickerActive ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {adjustments.lensBlurAiFocus && !focusPickerActive ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                on:click={handleAiSubjectFocus}
            >
                <Sparkles size={12} style="color: var(--accent);" />
                AI Subject Focus
            </button>
            <button
                type="button"
                data-pick-focus-btn
                aria-pressed={focusPickerActive}
                class="flex flex-1 items-center justify-center gap-1.5 rounded-xl border py-1.5 text-[11px] font-semibold transition-colors"
                style="background: {focusPickerActive ? 'var(--accent)' : 'var(--bg-surface)'}; border-color: {focusPickerActive ? 'var(--accent)' : 'var(--border-subtle)'}; color: {focusPickerActive ? 'var(--accent-on)' : 'var(--text-primary)'};"
                on:click={() => dispatch('activateFocusPicker')}
            >
                <Crosshair size={12} />
                {focusPickerActive ? 'Picking Focus…' : 'Pick Focus Point'}
            </button>
        </div>

        <p class="font-mono-tech pt-1 text-[10px]" data-focus-readout style="color: var(--text-tertiary);">
            Focus Target: ({Math.round(adjustments.lensBlurFocusX * 100)}%, {Math.round(adjustments.lensBlurFocusY * 100)}%)
        </p>
    </div>
</div>
