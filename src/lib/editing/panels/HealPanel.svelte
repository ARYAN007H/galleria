<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { AdjustmentState } from '../adjustments';
    import SliderRow from '../SliderRow.svelte';
    import { Trash2, Bandage, Copy } from 'lucide-svelte';

    export let adjustments: AdjustmentState;
    export let active = false;
    export let healMode: 'heal' | 'clone' = 'heal';
    export let brushSize = 3; // percent of short edge
    export let brushFeather = 55;
    export let brushOpacity = 100;

    const dispatch = createEventDispatcher<{
        change: { key: keyof AdjustmentState; value: unknown };
        activateHealTool: void;
    }>();

    function removeSpot(id: string) {
        dispatch('change', {
            key: 'spots',
            value: adjustments.spots.filter((s) => s.id !== id),
        });
    }

    function clearSpots() {
        dispatch('change', { key: 'spots', value: [] });
    }
</script>

<div class="space-y-3.5">
    <div class="flex items-center justify-between">
        <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
            Heal &amp; Spot Removal
        </span>
        <button
            type="button"
            aria-pressed={active}
            class="rounded-full border px-2.5 py-0.5 text-[10.5px] font-semibold transition-colors"
            style="background: {active ? 'var(--accent)' : 'transparent'}; border-color: var(--accent); color: {active ? 'var(--accent-on)' : 'var(--accent-text)'};"
            on:click={() => dispatch('activateHealTool')}
        >
            {active ? 'Tool Active' : 'Activate Tool'}
        </button>
    </div>

    <div class="grid grid-cols-2 gap-1.5">
        <button
            type="button"
            class="flex items-center justify-center gap-1.5 rounded border py-1.5 text-[11px] font-medium"
            style="background: {healMode === 'heal' ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {healMode === 'heal' ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
            on:click={() => (healMode = 'heal')}
        >
            <Bandage size={12} /> Heal
        </button>
        <button
            type="button"
            class="flex items-center justify-center gap-1.5 rounded border py-1.5 text-[11px] font-medium"
            style="background: {healMode === 'clone' ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {healMode === 'clone' ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
            on:click={() => (healMode = 'clone')}
        >
            <Copy size={12} /> Clone
        </button>
    </div>

    <div class="space-y-0.5">
        <SliderRow label="Spot Size" bind:value={brushSize} min={1} max={12} step={0.5} defaultValue={3} />
        <SliderRow label="Feather" bind:value={brushFeather} min={0} max={100} step={1} defaultValue={55} />
        <SliderRow label="Opacity" bind:value={brushOpacity} min={10} max={100} step={1} defaultValue={100} />
    </div>

    <!-- Hot Pixel Auto-Removal (v0.21) -->
    <div class="flex items-center justify-between border-t pt-3" style="border-color: var(--border-subtle);">
        <span class="text-xs" style="color: var(--text-secondary);">Auto Remove Hot Pixels</span>
        <button
            type="button"
            class="rounded-full border px-3 py-1 font-mono-tech text-[10px] font-semibold"
            style="background: {adjustments.removeHotPixels ? 'var(--accent)' : 'var(--bg-surface)'}; border-color: {adjustments.removeHotPixels ? 'var(--accent)' : 'var(--border-subtle)'}; color: {adjustments.removeHotPixels ? 'var(--accent-on)' : 'var(--text-tertiary)'};"
            on:click={() => dispatch('change', { key: 'removeHotPixels', value: !adjustments.removeHotPixels })}
        >
            {adjustments.removeHotPixels ? 'ON' : 'OFF'}
        </button>
    </div>

    {#if adjustments.spots.length > 0}
        <div class="space-y-1.5 border-t pt-3" style="border-color: var(--border-subtle);">
            <div class="flex items-center justify-between">
                <span class="font-mono-tech text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                    Retouch Patches ({adjustments.spots.length})
                </span>
                <button type="button" class="text-[10px] hover:underline" style="color: var(--danger);" on:click={clearSpots}>
                    Clear All
                </button>
            </div>
            {#each adjustments.spots as sp, i (sp.id)}
                <div
                    class="flex items-center justify-between rounded border px-2.5 py-1 text-[11px]"
                    style="background: var(--bg-surface); border-color: var(--border-subtle);"
                >
                    <span class="font-mono-tech" style="color: var(--text-secondary);">
                        #{i + 1} · {sp.mode.toUpperCase()} ({Math.round(sp.x * 100)}%, {Math.round(sp.y * 100)}%)
                    </span>
                    <button type="button" style="color: var(--danger);" on:click={() => removeSpot(sp.id)}>
                        <Trash2 size={12} />
                    </button>
                </div>
            {/each}
        </div>
    {:else}
        <p class="text-[11px]" style="color: var(--text-tertiary);">
            Activate the Heal tool and click any dust spot or blemish on the photograph to remove it non-destructively.
        </p>
    {/if}
</div>
