<script lang="ts">
    import { onDestroy } from 'svelte';
    import { convertFileSource } from '../lib/stores/ipc';
    import {
        decodedThumbTracker,
        isDirectBrowserUrl,
        requestThumbnail,
        type ThumbHandle,
    } from '../lib/thumbLoader';
    import { getCachedThumb } from '../lib/thumbnailCache';
    import { ImageOff } from 'lucide-svelte';

    export let path: string;
    export let overrideSrc: string | null = null;
    export let alt = '';
    export let imgClass = 'block h-full w-full object-cover';
    export let fallbackLabel = '';

    let imgEl: HTMLImageElement | null = null;
    let resolvedSrc = '';
    let loaded = false;
    let animateFade = false;
    let failed = false;
    let triedOriginal = false;
    let activeHandle: ThumbHandle | null = null;
    let lastKey = '';

    function cancelPending() {
        if (activeHandle) {
            activeHandle.cancel();
            activeHandle = null;
        }
    }

    function syncSource(srcPath: string, override: string | null) {
        const key = `${override || ''}::${srcPath || ''}`;
        if (key === lastKey) return;
        lastKey = key;

        cancelPending();
        failed = false;
        triedOriginal = false;

        if (override) {
            animateFade = false;
            loaded = true;
            resolvedSrc = override;
            return;
        }

        if (!srcPath) {
            resolvedSrc = '';
            loaded = false;
            animateFade = false;
            failed = true;
            return;
        }

        if (isDirectBrowserUrl(srcPath)) {
            const alreadyDecoded = decodedThumbTracker.has(srcPath);
            animateFade = !alreadyDecoded;
            loaded = alreadyDecoded;
            resolvedSrc = srcPath;
            return;
        }

        const cached = getCachedThumb(srcPath);
        if (cached) {
            // Instant zero-transition display for warm-cache hits prevents Windows WebView2
            // from re-compositing opacity animations on every newly-mounted virtual tile.
            animateFade = false;
            loaded = true;
            resolvedSrc = cached;
            return;
        }

        // Queue bounded-concurrency batched thumbnail fetch (cancels automatically if scrolled offscreen)
        resolvedSrc = '';
        loaded = false;
        animateFade = true;
        const handle = requestThumbnail(srcPath);
        activeHandle = handle;
        handle.promise.then((url) => {
            if (activeHandle !== handle) return;
            activeHandle = null;
            if (url) {
                if (decodedThumbTracker.has(url)) {
                    animateFade = false;
                    loaded = true;
                }
                resolvedSrc = url;
            } else {
                triedOriginal = true;
                resolvedSrc = convertFileSource(srcPath);
            }
        });
    }

    $: syncSource(path, overrideSrc);
    $: if (imgEl && resolvedSrc && imgEl.complete && imgEl.naturalWidth > 0) {
        decodedThumbTracker.markDecoded(resolvedSrc);
        loaded = true;
        failed = false;
    }

    function handleLoad() {
        if (resolvedSrc) decodedThumbTracker.markDecoded(resolvedSrc);
        loaded = true;
        failed = false;
    }

    function handleError() {
        if (!triedOriginal && path && !overrideSrc && !isDirectBrowserUrl(path)) {
            triedOriginal = true;
            const orig = convertFileSource(path);
            if (orig && orig !== resolvedSrc) {
                resolvedSrc = orig;
                return;
            }
        }
        failed = true;
        loaded = true;
    }

    onDestroy(() => {
        cancelPending();
    });
</script>

<div class="relative h-full w-full overflow-hidden" style="background: var(--bg-surface);">
    {#if failed}
        <div
            class="flex h-full w-full flex-col items-center justify-center gap-1.5 px-3 text-center"
            style="color: var(--text-tertiary);"
        >
            <ImageOff size={18} strokeWidth={1.6} class="opacity-55" />
            {#if fallbackLabel || alt}
                <span class="max-w-full truncate text-[10.5px] opacity-75">{fallbackLabel || alt}</span>
            {/if}
        </div>
    {:else if resolvedSrc}
        <img
            bind:this={imgEl}
            src={resolvedSrc}
            {alt}
            loading="eager"
            decoding="async"
            draggable="false"
            on:load={handleLoad}
            on:error={handleError}
            class="{imgClass}{animateFade ? ` transition-opacity duration-150 ${loaded ? 'opacity-100' : 'opacity-0'}` : ''}"
        />
    {/if}
</div>
