<script lang="ts">
    import { onMount } from 'svelte';
    import WindowControls from './WindowControls.svelte';
    import {
        initWindowChrome,
        startDragAppWindow,
        windowControlsVisible,
    } from '../lib/windowChrome';

    /** Optional surface tone passed through to WindowControls */
    export let tone: 'auto' | 'dark' = 'auto';
    /** Optional horizontal padding classes so top-left controls align flush with the view's left margin */
    export let paddingClass: string = 'px-3.5 sm:px-5';
    /** Optional explicit background CSS value; defaults to transparent so it blends seamlessly with the host surface */
    export let bg: string = 'transparent';

    onMount(() => {
        initWindowChrome();
    });
</script>

{#if $windowControlsVisible}
    <!-- Seamless, borderless top horizontal drag strip using the existing upper breathing space -->
    <!-- svelte-ignore a11y-no-static-element-interactions -->
    <div
        data-tauri-drag-region
        data-frameless-drag-bar
        on:mousedown={startDragAppWindow}
        class="flex h-[26px] w-full shrink-0 select-none items-center pt-1 {paddingClass}"
        style="background: {bg};"
    >
        <WindowControls {tone} showDivider={false} />
        <div
            data-tauri-drag-region
            class="h-full flex-1"
            aria-hidden="true"
        />
    </div>
{/if}
