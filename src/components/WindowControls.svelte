<script lang="ts">
    import { onMount } from 'svelte';
    import { appSettings } from '../lib/stores/settings';
    import {
        windowChromeInfo,
        windowIsMaximized,
        shouldShowWindowControls,
        initWindowChrome,
        minimizeAppWindow,
        toggleMaximizeAppWindow,
        closeAppWindow,
    } from '../lib/windowChrome';
    import { pushToast } from '../lib/store';

    /** Optional surface tone: 'auto' uses theme variables; 'dark' forces high-contrast controls on dark media backdrops */
    export let tone: 'auto' | 'dark' = 'auto';
    /** Compact horizontal divider after the 3 buttons */
    export let showDivider: boolean = true;

    let groupHover = false;

    onMount(() => {
        initWindowChrome();
    });

    $: visible = shouldShowWindowControls($appSettings.windowControlsMode, $windowChromeInfo);
    $: isDesktopTauri = $windowChromeInfo.isTauri;

    async function handleClose() {
        if (!isDesktopTauri) {
            pushToast('Window Close (active in Desktop app)', 'info');
            return;
        }
        await closeAppWindow();
    }

    async function handleMinimize() {
        if (!isDesktopTauri) {
            pushToast('Window Minimize (active in Desktop app)', 'info');
            return;
        }
        await minimizeAppWindow();
    }

    async function handleToggleMaximize() {
        if (!isDesktopTauri) {
            pushToast('Window Maximize / Restore (active in Desktop app)', 'info');
            return;
        }
        await toggleMaximizeAppWindow();
    }
</script>

{#if visible}
    <div
        class="window-controls-cluster flex items-center gap-2 shrink-0 select-none"
        class:mr-1.5={showDivider}
        role="group"
        aria-label="Window controls"
        on:mouseenter={() => (groupHover = true)}
        on:mouseleave={() => (groupHover = false)}
    >
        <button
            type="button"
            class="wc-dot wc-close"
            class:wc-active={groupHover}
            class:wc-dark={tone === 'dark'}
            on:click|stopPropagation={handleClose}
            aria-label="Close window"
            title="Close window"
        >
            <svg viewBox="0 0 10 10" class="w-2 h-2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                <path d="M2.5 2.5L7.5 7.5M7.5 2.5L2.5 7.5" />
            </svg>
        </button>

        <button
            type="button"
            class="wc-dot wc-min"
            class:wc-active={groupHover}
            class:wc-dark={tone === 'dark'}
            on:click|stopPropagation={handleMinimize}
            aria-label="Minimize window"
            title="Minimize window"
        >
            <svg viewBox="0 0 10 10" class="w-2 h-2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
                <path d="M2 5h6" />
            </svg>
        </button>

        <button
            type="button"
            class="wc-dot wc-max"
            class:wc-active={groupHover}
            class:wc-dark={tone === 'dark'}
            on:click|stopPropagation={handleToggleMaximize}
            aria-label={$windowIsMaximized ? 'Restore window' : 'Maximize window'}
            title={$windowIsMaximized ? 'Restore window' : 'Maximize window'}
        >
            {#if $windowIsMaximized}
                <svg viewBox="0 0 10 10" class="w-2 h-2" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M3.2 6.8L6.8 3.2M4.3 3.2h2.5v2.5M5.7 6.8H3.2V4.3" />
                </svg>
            {:else}
                <svg viewBox="0 0 10 10" class="w-2 h-2" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M2.6 5.4V2.6h2.8M7.4 4.6v2.8H4.6" />
                </svg>
            {/if}
        </button>

        {#if showDivider}
            <span
                class="w-px h-4 ml-1 shrink-0"
                style="background: {tone === 'dark' ? 'rgba(255,255,255,0.18)' : 'var(--border-subtle)'};"
                aria-hidden="true"
            ></span>
        {/if}
    </div>
{/if}

<style>
    .wc-dot {
        width: 12px;
        height: 12px;
        border-radius: 9999px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        color: transparent;
        transition: background-color 140ms ease, border-color 140ms ease, color 120ms ease, transform 120ms ease, opacity 140ms ease;
        cursor: pointer;
        padding: 0;
        flex-shrink: 0;
    }

    .wc-close {
        background: rgba(255, 95, 87, 0.82);
        border: 1px solid rgba(190, 42, 34, 0.42);
    }

    .wc-min {
        background: rgba(254, 188, 46, 0.84);
        border: 1px solid rgba(186, 128, 12, 0.42);
    }

    .wc-max {
        background: rgba(40, 200, 64, 0.82);
        border: 1px solid rgba(20, 140, 38, 0.42);
    }

    .wc-dot.wc-dark {
        opacity: 0.92;
    }

    .wc-dot:active {
        transform: scale(0.9);
    }

    .wc-close.wc-active,
    .wc-close:focus-visible {
        background: #ff5f57;
        border-color: rgba(190, 42, 34, 0.55);
        color: rgba(65, 10, 8, 0.92);
        opacity: 1;
    }

    .wc-min.wc-active,
    .wc-min:focus-visible {
        background: #febc2e;
        border-color: rgba(186, 128, 12, 0.55);
        color: rgba(74, 48, 4, 0.92);
        opacity: 1;
    }

    .wc-max.wc-active,
    .wc-max:focus-visible {
        background: #28c840;
        border-color: rgba(20, 140, 38, 0.55);
        color: rgba(8, 56, 16, 0.92);
        opacity: 1;
    }
</style>
