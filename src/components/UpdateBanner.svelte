<script lang="ts">
    import {
        updateState,
        downloadAvailableUpdate,
        installDownloadedUpdate,
        dismissUpdateBanner,
        formatBytes,
    } from '../lib/updater/appUpdater';
    import { Download, RefreshCw, Sparkles, X, ChevronDown, ChevronUp } from 'lucide-svelte';

    let showNotes = false;
</script>

{#if $updateState.bannerVisible && $updateState.info?.available}
    {@const info = $updateState.info}
    <div
        role="status"
        aria-live="polite"
        data-update-banner
        class="fixed left-1/2 top-[68px] z-[1250] w-[min(92vw,540px)] -translate-x-1/2 rounded-2xl border shadow-2xl backdrop-blur-2xl"
        style="background: var(--bg-glass-strong); border-color: var(--border-default); color: var(--text-primary);"
    >
        <div class="flex items-center gap-3 px-3.5 py-2.5">
            <div
                class="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl"
                style="background: var(--accent-subtle); color: var(--accent-text);"
            >
                <Sparkles size={15} />
            </div>

            <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                    <span class="truncate text-xs font-semibold">
                        Galleria v{info.latestVersion} available
                    </span>
                    <span
                        class="font-mono-tech shrink-0 rounded-md px-1.5 py-0.5 text-[10px]"
                        style="background: var(--bg-surface); color: var(--text-secondary);"
                    >
                        {info.platformLabel}
                    </span>
                </div>
                <div class="mt-0.5 truncate text-[11px]" style="color: var(--text-secondary);">
                    {#if $updateState.status === 'downloading'}
                        Downloading {formatBytes($updateState.downloadedBytes)} / {formatBytes($updateState.totalBytes)} ({$updateState.progress}%)
                    {:else if $updateState.status === 'ready'}
                        Verified &amp; ready — click Install to apply v{info.latestVersion}
                    {:else if $updateState.status === 'installing'}
                        Launching installer…
                    {:else if $updateState.status === 'error' && $updateState.error}
                        {$updateState.error}
                    {:else}
                        You're on v{info.currentVersion} · {info.assetSize > 0 ? formatBytes(info.assetSize) : 'GitHub Release'}
                    {/if}
                </div>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
                {#if info.releaseNotes}
                    <button
                        type="button"
                        aria-label="Toggle release notes"
                        class="flex h-7 w-7 items-center justify-center rounded-lg transition-opacity hover:opacity-80"
                        style="background: var(--bg-surface); color: var(--text-secondary);"
                        on:click={() => (showNotes = !showNotes)}
                    >
                        {#if showNotes}
                            <ChevronUp size={13} />
                        {:else}
                            <ChevronDown size={13} />
                        {/if}
                    </button>
                {/if}

                {#if $updateState.status === 'ready'}
                    <button
                        type="button"
                        data-update-install-btn
                        class="flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-[11px] font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                        style="background: var(--accent); color: var(--accent-on);"
                        on:click={installDownloadedUpdate}
                    >
                        <RefreshCw size={12} />
                        Install &amp; Restart
                    </button>
                {:else if $updateState.status === 'downloading' || $updateState.status === 'installing'}
                    <span
                        class="font-mono-tech rounded-xl px-2.5 py-1 text-[11px] font-semibold tabular-nums"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                    >
                        {$updateState.status === 'installing' ? 'Starting…' : `${$updateState.progress}%`}
                    </span>
                {:else}
                    <button
                        type="button"
                        data-update-download-btn
                        class="flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-[11px] font-semibold whitespace-nowrap transition-opacity hover:opacity-90"
                        style="background: var(--accent); color: var(--accent-on);"
                        on:click={downloadAvailableUpdate}
                    >
                        <Download size={12} />
                        Update
                    </button>
                {/if}

                <button
                    type="button"
                    aria-label="Dismiss update banner"
                    data-update-dismiss-btn
                    class="flex h-7 w-7 items-center justify-center rounded-lg transition-opacity hover:opacity-80"
                    style="color: var(--text-tertiary);"
                    on:click={dismissUpdateBanner}
                >
                    <X size={14} />
                </button>
            </div>
        </div>

        {#if $updateState.status === 'downloading'}
            <div class="h-1 w-full overflow-hidden rounded-b-2xl" style="background: var(--bg-surface);">
                <div
                    class="h-full transition-[width] duration-150"
                    style="width: {$updateState.progress}%; background: var(--accent);"
                ></div>
            </div>
        {/if}

        {#if showNotes && info.releaseNotes}
            <div
                class="max-h-40 overflow-y-auto border-t px-3.5 py-2.5 text-[11px] leading-relaxed whitespace-pre-wrap"
                style="border-color: var(--border-subtle); color: var(--text-secondary);"
            >
                {info.releaseNotes}
            </div>
        {/if}
    </div>
{/if}
