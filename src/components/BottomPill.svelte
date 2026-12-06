<script lang="ts">
    import { createEventDispatcher, onMount, tick } from 'svelte';
    import { activeWorkspace, selectedPhoto, type StudioWorkspace } from '../lib/store';
    import { computePillIndicatorRect, type SlidingIndicatorRect } from '../lib/motion/motionEngine';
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

    let trackEl: HTMLDivElement | null = null;
    let btnRefs: Record<string, HTMLButtonElement | null> = {};
    let indicator: SlidingIndicatorRect = { x: 0, width: 0, visible: false };
    let readyToAnimate = false;

    $: shouldHide = hidden || $activeWorkspace === 'darkroom' || $selectedPhoto !== null;

    function syncIndicator() {
        if (!trackEl) return;
        const activeBtn = btnRefs[$activeWorkspace];
        if (!activeBtn) {
            indicator = { x: 0, width: 0, visible: false };
            return;
        }
        indicator = computePillIndicatorRect(activeBtn.offsetLeft, activeBtn.offsetWidth, 0);
        if (!readyToAnimate && indicator.visible) {
            requestAnimationFrame(() => {
                readyToAnimate = true;
            });
        }
    }

    $: if (!shouldHide && $activeWorkspace) {
        tick().then(syncIndicator);
    }

    onMount(() => {
        tick().then(syncIndicator);
        const ro =
            typeof ResizeObserver !== 'undefined'
                ? new ResizeObserver(() => syncIndicator())
                : null;
        if (ro && trackEl) ro.observe(trackEl);
        return () => ro?.disconnect();
    });
</script>

{#if !shouldHide}
    <nav
        aria-label="Primary Navigation"
        class="fixed bottom-4 left-1/2 z-[120] max-w-[calc(100vw-1rem)] -translate-x-1/2 sm:bottom-5"
    >
        <div
            bind:this={trackEl}
            class="relative flex items-center gap-0.5 rounded-full border p-1 sm:gap-1 sm:p-1.5"
            style="background: var(--bg-glass-strong); border-color: var(--border-subtle); box-shadow: var(--m3-pill-shadow); backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px);"
        >
            <!-- Compositor-Only Sliding Active Capsule (Apple Photos / iOS Tab Bar feel) -->
            {#if indicator.visible}
                <div
                    aria-hidden="true"
                    data-pill-indicator
                    class="pointer-events-none absolute bottom-1 left-0 top-1 rounded-full sm:bottom-1.5 sm:top-1.5"
                    style="width: {indicator.width}px; transform: translate3d({indicator.x}px, 0, 0); background: var(--m3-pill-active); transition: {readyToAnimate ? 'transform 260ms var(--ease-spring), width 260ms var(--ease-spring), opacity 160ms ease' : 'none'};"
                />
            {/if}

            {#each PILL_ITEMS as item (item.id)}
                {@const active = $activeWorkspace === item.id}
                <button
                    bind:this={btnRefs[item.id]}
                    type="button"
                    data-workspace={item.id}
                    aria-current={active ? 'page' : undefined}
                    class="press-tactile relative z-10 flex items-center gap-1.5 rounded-full px-3 py-2 text-[12px] font-medium whitespace-nowrap sm:gap-2 sm:px-4 sm:text-[13px]"
                    style="color: {active ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                    on:click={() => dispatch('switchWorkspace', item.id)}
                >
                    <svelte:component
                        this={item.icon}
                        size={15}
                        strokeWidth={active ? 2.15 : 1.75}
                    />
                    <span>{item.label}</span>
                </button>
            {/each}
        </div>
    </nav>
{/if}
