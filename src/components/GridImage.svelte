<script lang="ts">
    import { onDestroy, tick } from 'svelte';
    import { convertFileSource } from '../lib/stores/ipc';
    import { isDirectBrowserUrl, requestThumbnail, type ThumbHandle } from '../lib/thumbLoader';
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

    function checkAlreadyComplete() {
        if (imgEl && resolvedSrc && imgEl.complete && imgEl.naturalWidth > 0) {
            loaded = true;
            failed = false;
        }
    }

    function setResolvedSrc(nextSrc: string) {
        resolvedSrc = nextSrc;
        tick().then(checkAlreadyComplete);
    }

    function syncSource(srcPath: string, override: string | null) {
        const key = `${override || ''}::${srcPath || ''}`;
        if (key === lastKey) return;
        lastKey = key;

        cancelPending();
        failed = false;
        triedOriginal = false;

        if (override) {
            loaded = true;
            setResolvedSrc(override);
            return;
        }

        if (!srcPath) {
            resolvedSrc = '';
            loaded = false;
            failed = true;
            return;
        }

        if (isDirectBrowserUrl(srcPath)) {
            loaded = false;
            setResolvedSrc(srcPath);
            return;
        }

        const cached = getCachedThumb(srcPath);
        if (cached) {
            loaded = false;
            setResolvedSrc(cached);
            return;
        }

        // Queue bounded-concurrency thumbnail fetch (cancels automatically if scrolled offscreen)
        resolvedSrc = '';
        loaded = false;
        const handle = requestThumbnail(srcPath);
        activeHandle = handle;
        handle.promise.then((url) => {
            if (activeHandle !== handle) return;
            activeHandle = null;
            if (url) {
                setResolvedSrc(url);
            } else {
                triedOriginal = true;
                setResolvedSrc(convertFileSource(srcPath));
            }
        });
    }

    $: syncSource(path, overrideSrc);
    $: if (imgEl && resolvedSrc && imgEl.complete && imgEl.naturalWidth > 0) {
        loaded = true;
        failed = false;
    }

    function handleLoad() {
        loaded = true;
        failed = false;
    }

    function handleError() {
        if (!triedOriginal && path && !overrideSrc && !isDirectBrowserUrl(path)) {
            triedOriginal = true;
            const orig = convertFileSource(path);
            if (orig && orig !== resolvedSrc) {
                setResolvedSrc(orig);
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
            class="{imgClass} transition-opacity duration-200 {loaded ? 'opacity-100' : 'opacity-0'}"
        />
    {/if}
</div>
