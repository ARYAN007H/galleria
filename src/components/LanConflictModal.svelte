<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { LanSyncConflict, ConflictResolutionChoice } from '../lib/sync/lanSync';
    import { X, GitCompare, Monitor, Smartphone, Copy } from 'lucide-svelte';

    export let open = false;
    export let deviceName = 'Galleria Android';
    export let conflicts: LanSyncConflict[] = [];

    const dispatch = createEventDispatcher<{
        close: void;
        resolve: Record<string, ConflictResolutionChoice>;
    }>();

    let choices: Record<string, ConflictResolutionChoice> = {};

    $: if (open && conflicts.length > 0) {
        const next: Record<string, ConflictResolutionChoice> = {};
        for (const c of conflicts) {
            next[c.key] = choices[c.key] ?? (c.remote.updatedAt > c.local.updatedAt ? 'phone' : 'desktop');
        }
        choices = next;
    }

    function setAll(choice: ConflictResolutionChoice) {
        const next: Record<string, ConflictResolutionChoice> = {};
        for (const c of conflicts) next[c.key] = choice;
        choices = next;
    }
</script>

{#if open && conflicts.length > 0}
    <div
        class="fixed inset-0 z-[1210] flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
        data-lan-conflict-modal
        role="dialog"
        aria-modal="true"
        aria-label="Resolve LAN Sync Conflicts"
    >
        <div
            class="flex max-h-[84vh] w-full max-w-xl flex-col overflow-hidden rounded-3xl border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <div class="flex items-center justify-between border-b px-5 py-4" style="border-color: var(--border-subtle);">
                <div class="flex items-center gap-2.5">
                    <GitCompare size={17} style="color: var(--accent);" />
                    <div>
                        <h2 class="font-display text-base font-semibold" style="color: var(--text-primary);">
                            Sync Conflicts ({conflicts.length})
                        </h2>
                        <p class="text-[11px]" style="color: var(--text-tertiary);">
                            Modified on both Desktop and {deviceName}. Choose which edits to keep.
                        </p>
                    </div>
                </div>
                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Cancel conflict merge"
                    on:click={() => dispatch('close')}
                >
                    <X size={15} />
                </button>
            </div>

            <div class="flex items-center justify-between gap-2 border-b px-5 py-2.5 text-[11px]" style="border-color: var(--border-subtle); background: var(--bg-surface);">
                <span style="color: var(--text-tertiary);">Quick apply to all:</span>
                <div class="flex items-center gap-1.5">
                    <button
                        type="button"
                        class="rounded-full px-2.5 py-1 font-medium"
                        style="background: var(--bg-elevated); color: var(--text-primary);"
                        on:click={() => setAll('desktop')}
                    >
                        Keep Desktop
                    </button>
                    <button
                        type="button"
                        class="rounded-full px-2.5 py-1 font-medium"
                        style="background: var(--bg-elevated); color: var(--text-primary);"
                        on:click={() => setAll('phone')}
                    >
                        Keep Phone
                    </button>
                    <button
                        type="button"
                        class="rounded-full px-2.5 py-1 font-medium"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                        on:click={() => setAll('both')}
                    >
                        Keep Both
                    </button>
                </div>
            </div>

            <div class="flex-1 space-y-2.5 overflow-y-auto p-5">
                {#each conflicts as c (c.key)}
                    {@const picked = choices[c.key] ?? 'desktop'}
                    <div class="space-y-2 rounded-2xl border p-3.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <div class="flex items-center justify-between gap-2">
                            <span class="truncate text-xs font-semibold" style="color: var(--text-primary);">
                                {c.filename}
                            </span>
                            <span class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">
                                {c.diffSummary.join(' · ')}
                            </span>
                        </div>
                        <div class="grid grid-cols-3 gap-1.5">
                            <button
                                type="button"
                                class="flex items-center justify-center gap-1.5 rounded-xl border py-1.5 text-[11px] font-medium transition-colors"
                                style="background: {picked === 'desktop' ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {picked === 'desktop' ? 'var(--accent)' : 'transparent'}; color: {picked === 'desktop' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                on:click={() => (choices = { ...choices, [c.key]: 'desktop' })}
                            >
                                <Monitor size={12} />
                                Desktop ({c.local.rating}★)
                            </button>
                            <button
                                type="button"
                                class="flex items-center justify-center gap-1.5 rounded-xl border py-1.5 text-[11px] font-medium transition-colors"
                                style="background: {picked === 'phone' ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {picked === 'phone' ? 'var(--accent)' : 'transparent'}; color: {picked === 'phone' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                on:click={() => (choices = { ...choices, [c.key]: 'phone' })}
                            >
                                <Smartphone size={12} />
                                Phone ({c.remote.rating}★)
                            </button>
                            <button
                                type="button"
                                class="flex items-center justify-center gap-1.5 rounded-xl border py-1.5 text-[11px] font-medium transition-colors"
                                style="background: {picked === 'both' ? 'var(--accent-subtle)' : 'var(--bg-elevated)'}; border-color: {picked === 'both' ? 'var(--accent)' : 'transparent'}; color: {picked === 'both' ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                                on:click={() => (choices = { ...choices, [c.key]: 'both' })}
                            >
                                <Copy size={12} />
                                Keep Both
                            </button>
                        </div>
                    </div>
                {/each}
            </div>

            <div class="flex items-center justify-end gap-2 border-t px-5 py-3.5" style="border-color: var(--border-subtle);">
                <button
                    type="button"
                    class="rounded-full px-4 py-2 text-xs font-medium"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    on:click={() => dispatch('close')}
                >
                    Cancel
                </button>
                <button
                    type="button"
                    data-resolve-conflicts-btn
                    class="rounded-full px-5 py-2 text-xs font-semibold"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={() => dispatch('resolve', choices)}
                >
                    Apply Resolutions
                </button>
            </div>
        </div>
    </div>
{/if}
