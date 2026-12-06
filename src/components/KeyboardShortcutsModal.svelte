<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import { X, Keyboard } from 'lucide-svelte';

    export let open = false;

    const dispatch = createEventDispatcher<{ close: void }>();

    const GROUPS: Array<{
        title: string;
        items: Array<{ keys: string[]; desc: string }>;
    }> = [
        {
            title: 'Workspaces & Navigation',
            items: [
                { keys: ['G'], desc: 'Open Gallery' },
                { keys: ['D'], desc: 'Open Darkroom Editor' },
                { keys: ['F'], desc: 'Open Frame Atelier' },
                { keys: ['B'], desc: 'Open Storyboards' },
                { keys: ['E'], desc: 'Open Exhibition Mode' },
                { keys: ['⌘ / Ctrl', 'K'], desc: 'Spotlight Command Palette' },
                { keys: [','], desc: 'Open Settings' },
                { keys: ['?'], desc: 'Show Keyboard Shortcuts' },
            ],
        },
        {
            title: 'Culling & Triage',
            items: [
                { keys: ['P'], desc: 'Pick (Flag Keeper)' },
                { keys: ['X'], desc: 'Reject Flag' },
                { keys: ['1 – 5'], desc: 'Set Star Rating (0 clears)' },
                { keys: ['S'], desc: 'Survey Side-by-Side Compare' },
                { keys: ['← / →'], desc: 'Previous / Next Photograph' },
                { keys: ['I'], desc: 'Toggle EXIF Inspector' },
            ],
        },
        {
            title: 'Darkroom & Gestures',
            items: [
                { keys: ['\\'], desc: 'Toggle Original Before / After' },
                { keys: ['Y'], desc: 'Toggle Split-Curtain Compare' },
                { keys: ['J'], desc: 'Toggle Shadow / Highlight Clipping' },
                { keys: ['Z'], desc: 'Toggle 200% Loupe Zoom (or Pinch)' },
                { keys: ['Space + Drag'], desc: 'Pan Zoomed Canvas' },
                { keys: ['Hold Canvas'], desc: 'Instant Press-and-Hold Original' },
                { keys: ['Ctrl + Z'], desc: 'Undo / Ctrl+Shift+Z Redo' },
                { keys: ['O'], desc: 'Toggle Mask Rubylith Overlay' },
            ],
        },
    ];

    function handleKeydown(e: KeyboardEvent) {
        if (!open) return;
        if (e.key === 'Escape' || e.key === '?') {
            e.preventDefault();
            dispatch('close');
        }
    }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if open}
    <div
        class="fixed inset-0 z-[1180] flex items-center justify-center p-4"
        data-shortcuts-modal
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard Shortcuts & Gestures"
    >
        <button
            type="button"
            tabindex="-1"
            aria-label="Close keyboard shortcuts overlay"
            class="fixed inset-0 bg-black/55 backdrop-blur-sm"
            on:click={() => dispatch('close')}
        ></button>
        <div
            class="relative z-10 flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-3xl border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <div class="flex items-center justify-between border-b px-6 py-4" style="border-color: var(--border-subtle);">
                <div class="flex items-center gap-2.5">
                    <Keyboard size={17} style="color: var(--accent);" />
                    <div>
                        <h2 class="font-display text-base font-semibold" style="color: var(--text-primary);">
                            Keyboard Shortcuts &amp; Gestures
                        </h2>
                        <p class="text-[11px]" style="color: var(--text-tertiary);">
                            Press ? anywhere to toggle this cheat sheet
                        </p>
                    </div>
                </div>
                <button
                    type="button"
                    class="flex h-8 w-8 items-center justify-center rounded-full transition-colors hover:opacity-80"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Close shortcuts"
                    on:click={() => dispatch('close')}
                >
                    <X size={15} />
                </button>
            </div>

            <div class="grid gap-4 overflow-y-auto p-6 md:grid-cols-3">
                {#each GROUPS as group (group.title)}
                    <div class="space-y-2.5">
                        <h3 class="font-mono-tech text-[10px] font-semibold uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                            {group.title}
                        </h3>
                        <div class="space-y-1.5">
                            {#each group.items as item (item.desc)}
                                <div class="flex items-center justify-between gap-2 rounded-xl px-2.5 py-1.5 text-xs" style="background: var(--bg-surface);">
                                    <span class="leading-tight" style="color: var(--text-secondary);">{item.desc}</span>
                                    <div class="flex shrink-0 items-center gap-1">
                                        {#each item.keys as k}
                                            <kbd
                                                class="rounded-md border px-1.5 py-0.5 font-mono-tech text-[10px] font-semibold"
                                                style="background: var(--bg-elevated); border-color: var(--border-default); color: var(--text-primary);"
                                            >
                                                {k}
                                            </kbd>
                                        {/each}
                                    </div>
                                </div>
                            {/each}
                        </div>
                    </div>
                {/each}
            </div>
        </div>
    </div>
{/if}
