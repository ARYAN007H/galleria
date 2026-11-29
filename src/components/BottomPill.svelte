<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import { activeWorkspace, selectedPhoto, type StudioWorkspace } from '../lib/store';
    import { Images, Frame, LayoutGrid, GalleryHorizontalEnd } from 'lucide-svelte';

    const dispatch = createEventDispatcher<{
        switchWorkspace: StudioWorkspace;
    }>();

    export let hidden = false;

    const PILL_ITEMS: Array<{ id: StudioWorkspace; label: string; icon: typeof Images }> = [
        { id: 'gallery', label: 'Photos', icon: Images },
        { id: 'atelier', label: 'Frame', icon: Frame },
        { id: 'storyboards', label: 'Boards', icon: LayoutGrid },
        { id: 'exhibition', label: 'Exhibit', icon: GalleryHorizontalEnd },
    ];

    $: shouldHide = hidden || $activeWorkspace === 'darkroom' || $selectedPhoto !== null;
</script>

{#if !shouldHide}
    <nav
        aria-label="Primary Navigation"
        class="fixed bottom-5 left-1/2 z-[120] -translate-x-1/2 transition-all duration-300 ease-out"
    >
        <div
            class="flex items-center gap-1 rounded-full border p-1.5 backdrop-blur-2xl"
            style="background: var(--m3-pill-bg); border-color: var(--border-subtle); box-shadow: var(--m3-pill-shadow);"
        >
            {#each PILL_ITEMS as item (item.id)}
                {@const active = $activeWorkspace === item.id}
                <button
                    type="button"
                    data-workspace={item.id}
                    aria-current={active ? 'page' : undefined}
                    class="flex items-center gap-2 rounded-full px-4 py-2 text-[13px] font-medium whitespace-nowrap transition-all duration-200"
                    style="background: {active ? 'var(--m3-pill-active)' : 'transparent'}; color: {active ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                    on:click={() => dispatch('switchWorkspace', item.id)}
                >
                    <svelte:component
                        this={item.icon}
                        size={16}
                        strokeWidth={active ? 2.1 : 1.75}
                    />
                    <span>{item.label}</span>
                </button>
            {/each}
        </div>
    </nav>
{/if}
