<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState, PointColorSwatch } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { Plus, Trash2, Eye, EyeOff } from 'lucide-svelte';

    export let adjustments: AdjustmentState;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        scrub: { key: keyof AdjustmentState; value: unknown };
    }>();

    let selectedId: string | null = adjustments.pointColors[0]?.id ?? null;

    const QUICK_SWATCHES = [
        { name: 'Skin Amber', hue: 26, sat: 58, lum: 62 },
        { name: 'Foliage', hue: 118, sat: 52, lum: 46 },
        { name: 'Sky Cobalt', hue: 212, sat: 68, lum: 54 },
        { name: 'Lantern Red', hue: 6, sat: 82, lum: 50 },
        { name: 'Twilight', hue: 256, sat: 50, lum: 40 },
    ];

    $: activeSwatch = adjustments.pointColors.find((p) => p.id === selectedId) ?? adjustments.pointColors[0] ?? null;

    function addSwatch(preset?: { name: string; hue: number; sat: number; lum: number }) {
        const sw: PointColorSwatch = {
            id: `pc-${Date.now()}`,
            name: preset?.name ?? `Swatch ${adjustments.pointColors.length + 1}`,
            enabled: true,
            srcHue: preset?.hue ?? 30,
            srcSat: preset?.sat ?? 65,
            srcLum: preset?.lum ?? 52,
            hueShift: 0,
            satShift: 0,
            lumShift: 0,
            range: 42,
        };
        const next = [...adjustments.pointColors, sw];
        selectedId = sw.id;
        dispatch('change', { key: 'pointColors', value: next });
    }

    function updateSwatch(id: string, patch: Partial<PointColorSwatch>, isScrub = false) {
        const next = adjustments.pointColors.map((p) => (p.id === id ? { ...p, ...patch } : p));
        dispatch(isScrub ? 'scrub' : 'change', { key: 'pointColors', value: next });
    }

    function removeSwatch(id: string) {
        const next = adjustments.pointColors.filter((p) => p.id !== id);
        if (selectedId === id) selectedId = next[0]?.id ?? null;
        dispatch('change', { key: 'pointColors', value: next });
    }
</script>

<div class="space-y-3">
    <div class="flex items-center justify-between">
        <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
            Point Color · 3D Targeting
        </span>
        <button
            type="button"
            class="flex items-center gap-1 rounded border px-2 py-0.5 text-[10.5px] font-medium"
            style="border-color: var(--border-default); color: var(--text-primary);"
            on:click={() => addSwatch()}
        >
            <Plus size={11} /> Add
        </button>
    </div>

    <!-- Quick Sample Swatches -->
    <div class="flex flex-wrap gap-1.5">
        {#each QUICK_SWATCHES as qs}
            <button
                type="button"
                class="flex items-center gap-1.5 rounded border px-2 py-1 text-[10.5px] transition-colors hover:opacity-90"
                style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);"
                on:click={() => addSwatch(qs)}
            >
                <span
                    class="h-2.5 w-2.5 rounded-full"
                    style="background: hsl({qs.hue} {qs.sat}% {qs.lum}%);"
                />
                {qs.name}
            </button>
        {/each}
    </div>

    {#if adjustments.pointColors.length > 0}
        <div class="flex flex-wrap gap-1.5 border-t pt-2.5" style="border-color: var(--border-subtle);">
            {#each adjustments.pointColors as sw (sw.id)}
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded border px-2 py-1 text-[11px]"
                    style="background: {activeSwatch?.id === sw.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {activeSwatch?.id === sw.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                    on:click={() => (selectedId = sw.id)}
                >
                    <span
                        class="h-3 w-3 rounded-full border border-white/25"
                        style="background: hsl({sw.srcHue} {sw.srcSat}% {sw.srcLum}%);"
                    />
                    <span>{sw.name}</span>
                </button>
            {/each}
        </div>
    {/if}

    {#if activeSwatch}
        <div class="space-y-1 border-t pt-2.5" style="border-color: var(--border-subtle);">
            <div class="mb-1 flex items-center justify-between">
                <div class="flex items-center gap-2">
                    <span
                        class="h-3.5 w-3.5 rounded-full"
                        style="background: hsl({activeSwatch.srcHue} {activeSwatch.srcSat}% {activeSwatch.srcLum}%);"
                    />
                    <span class="text-xs font-medium" style="color: var(--text-primary);">{activeSwatch.name}</span>
                </div>
                <div class="flex items-center gap-1.5">
                    <button
                        type="button"
                        class="p-1 opacity-75 hover:opacity-100"
                        style="color: var(--text-secondary);"
                        on:click={() => updateSwatch(activeSwatch.id, { enabled: !activeSwatch.enabled })}
                    >
                        {#if activeSwatch.enabled}<Eye size={12} />{:else}<EyeOff size={12} />{/if}
                    </button>
                    <button
                        type="button"
                        class="p-1 opacity-75 hover:opacity-100"
                        style="color: var(--danger);"
                        on:click={() => removeSwatch(activeSwatch.id)}
                    >
                        <Trash2 size={12} />
                    </button>
                </div>
            </div>

            <SliderRow label="Target Hue" value={activeSwatch.srcHue} min={0} max={360} step={1} defaultValue={30} on:scrub={(e) => updateSwatch(activeSwatch.id, { srcHue: e.detail }, true)} on:change={(e) => updateSwatch(activeSwatch.id, { srcHue: e.detail })} />
            <SliderRow label="Hue Shift" value={activeSwatch.hueShift} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => updateSwatch(activeSwatch.id, { hueShift: e.detail }, true)} on:change={(e) => updateSwatch(activeSwatch.id, { hueShift: e.detail })} />
            <SliderRow label="Sat Shift" value={activeSwatch.satShift} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => updateSwatch(activeSwatch.id, { satShift: e.detail }, true)} on:change={(e) => updateSwatch(activeSwatch.id, { satShift: e.detail })} />
            <SliderRow label="Lum Shift" value={activeSwatch.lumShift} min={-100} max={100} step={1} defaultValue={0} on:scrub={(e) => updateSwatch(activeSwatch.id, { lumShift: e.detail }, true)} on:change={(e) => updateSwatch(activeSwatch.id, { lumShift: e.detail })} />
            <SliderRow label="Range" value={activeSwatch.range} min={10} max={100} step={1} defaultValue={42} on:scrub={(e) => updateSwatch(activeSwatch.id, { range: e.detail }, true)} on:change={(e) => updateSwatch(activeSwatch.id, { range: e.detail })} />
        </div>
    {:else}
        <p class="py-2 text-[11px]" style="color: var(--text-tertiary);">
            Pick a target swatch above to isolate and shift a single color range without spilling into neighboring tones.
        </p>
    {/if}
</div>
