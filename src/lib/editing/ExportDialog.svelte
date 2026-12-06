<script lang="ts">
    import { createEventDispatcher } from 'svelte';
    import type { ExportImageOptions } from './imageProcessor';
    import { COLOR_SPACE_LABELS, type ExportColorSpace } from './exportFormats';
    import { isTauriEnvironment } from '../tauriMock';
    import { X, Download, Frame, FileCode2, SplitSquareHorizontal, Film, Layers } from 'lucide-svelte';

    export let photoFilename = 'photograph.jpg';
    export let exporting = false;
    export let hdrEnabled = false;
    export let recordingWipe = false;

    const dispatch = createEventDispatcher<{
        close: void;
        export: ExportImageOptions;
        queueExport: ExportImageOptions;
        exportXmp: void;
        sendToAtelier: void;
        exportBeforeAfterCard: void;
        exportBeforeAfterWipe: void;
    }>();

    let format: ExportImageOptions['format'] = 'jpeg';
    let quality = 94;
    let maxLongEdge = 0; // 0 = original resolution
    let bitDepth: 8 | 16 = 8;
    let hdr = hdrEnabled;
    let colorSpace: ExportColorSpace = 'display-p3';
    let writeXmp = false;

    const FORMATS: Array<{ id: ExportImageOptions['format']; label: string; desc: string }> = [
        { id: 'jpeg', label: 'JPEG', desc: 'Universal web & print' },
        { id: 'png', label: 'PNG', desc: 'Lossless 8-bit' },
        { id: 'webp', label: 'WebP', desc: 'Compact high fidelity' },
        { id: 'tiff', label: 'TIFF', desc: 'Archival 16-bit master' },
        { id: 'avif', label: 'AVIF', desc: 'Next-gen HDR color' },
    ];

    const COLOR_SPACES: ExportColorSpace[] = ['srgb', 'display-p3', 'adobe-rgb'];

    $: if (format !== 'tiff' && bitDepth !== 8) {
        bitDepth = 8;
    }

    function buildOptions(): ExportImageOptions {
        return {
            format,
            quality,
            maxLongEdge,
            bitDepth: format === 'tiff' ? bitDepth : 8,
            hdr,
            colorSpace,
            writeXmp,
        };
    }

    function handleExport() {
        dispatch('export', buildOptions());
    }

    function handleQueueExport() {
        dispatch('queueExport', buildOptions());
    }
</script>

<div
    class="fixed inset-0 z-[1100] flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Export Photograph"
>
    <div
        class="w-full max-w-md overflow-hidden rounded-[28px] border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
        <header
            class="flex items-center justify-between border-b px-5 py-4"
            style="border-color: var(--border-subtle);"
        >
            <div>
                <h2 class="font-display text-base font-medium" style="color: var(--text-primary);">
                    Export Master
                </h2>
                <p class="font-mono-tech truncate text-[11px]" style="color: var(--text-tertiary);">
                    {photoFilename} · Color-Managed Pipeline
                </p>
            </div>
            <button
                type="button"
                class="rounded-full p-1.5 opacity-75 hover:opacity-100"
                style="background: var(--bg-surface); color: var(--text-secondary);"
                aria-label="Close Export Dialog"
                on:click={() => dispatch('close')}
            >
                <X size={15} />
            </button>
        </header>

        <div class="space-y-3.5 p-5 max-h-[72vh] overflow-y-auto">
            <!-- Format Selector -->
            <div>
                <span class="font-mono-tech mb-2 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                    Output Format
                </span>
                <div class="grid grid-cols-5 gap-1.5">
                    {#each FORMATS as f (f.id)}
                        <button
                            type="button"
                            data-export-format={f.id}
                            class="rounded-xl border py-2 text-center font-mono-tech text-[11px] font-semibold transition-colors"
                            style="background: {format === f.id ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {format === f.id ? 'var(--accent)' : 'var(--border-subtle)'}; color: {format === f.id ? 'var(--accent-text)' : 'var(--text-secondary)'};"
                            on:click={() => {
                                format = f.id;
                                bitDepth = f.id === 'tiff' ? 16 : 8;
                            }}
                        >
                            {f.label}
                        </button>
                    {/each}
                </div>
            </div>

            <!-- Color Space Selector -->
            <div>
                <span class="font-mono-tech mb-1.5 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                    Color Space Profile
                </span>
                <div class="grid grid-cols-3 gap-1.5">
                    {#each COLOR_SPACES as cs (cs)}
                        <button
                            type="button"
                            class="rounded-xl border px-2 py-1.5 text-left transition-colors"
                            style="background: {colorSpace === cs ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {colorSpace === cs ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                            on:click={() => (colorSpace = cs)}
                        >
                            <div class="font-mono-tech text-[11px] font-semibold">
                                {cs === 'srgb' ? 'sRGB' : cs === 'display-p3' ? 'Display P3' : 'Adobe RGB'}
                            </div>
                            <div class="truncate text-[9.5px]" style="color: var(--text-tertiary);">
                                {COLOR_SPACE_LABELS[cs].gamut}
                            </div>
                        </button>
                    {/each}
                </div>
            </div>

            {#if format === 'jpeg' || format === 'avif' || (format === 'webp' && !isTauriEnvironment())}
                <div>
                    <div class="mb-1 flex items-center justify-between text-xs">
                        <span style="color: var(--text-secondary);">Compression Quality</span>
                        <span class="font-mono-tech tabular-nums" style="color: var(--text-primary);">{quality}%</span>
                    </div>
                    <input type="range" min="60" max="100" bind:value={quality} class="studio-range" />
                </div>
            {:else if format === 'webp' && isTauriEnvironment()}
                <div class="rounded-xl border px-3 py-2 text-[11px]" style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);">
                    Desktop WebP exports use lossless compression to preserve full tonal fidelity.
                </div>
            {/if}

            <!-- Bit Depth & Resolution -->
            <div class="grid grid-cols-2 gap-3">
                <div>
                    <span class="font-mono-tech mb-1.5 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                        Bit Depth
                    </span>
                    <div class="grid grid-cols-2 gap-1">
                        <button
                            type="button"
                            data-bit-depth="8"
                            aria-pressed={bitDepth === 8}
                            class="rounded-xl border py-1.5 font-mono-tech text-xs"
                            style="background: {bitDepth === 8 ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {bitDepth === 8 ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                            on:click={() => (bitDepth = 8)}
                        >
                            8-bit
                        </button>
                        <button
                            type="button"
                            data-bit-depth="16"
                            aria-pressed={bitDepth === 16}
                            disabled={format !== 'tiff'}
                            title={format === 'tiff' ? '16-bit uncompressed archival RGB TIFF' : '16-bit depth is available for archival TIFF exports'}
                            class="rounded-xl border py-1.5 font-mono-tech text-xs disabled:opacity-40"
                            style="background: {bitDepth === 16 && format === 'tiff' ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {bitDepth === 16 && format === 'tiff' ? 'var(--accent)' : 'var(--border-subtle)'}; color: var(--text-primary);"
                            on:click={() => {
                                if (format === 'tiff') bitDepth = 16;
                            }}
                        >
                            16-bit
                        </button>
                    </div>
                </div>

                <div>
                    <span class="font-mono-tech mb-1.5 block text-[10px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">
                        Resolution
                    </span>
                    <select
                        bind:value={maxLongEdge}
                        class="w-full rounded-xl border px-2.5 py-1.5 text-xs outline-none"
                        style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                    >
                        <option value={0}>Original Full Res</option>
                        <option value={3840}>4K (3840px)</option>
                        <option value={2048}>Portfolio (2048px)</option>
                        <option value={1280}>Web (1280px)</option>
                    </select>
                </div>
            </div>

            <div class="grid grid-cols-2 gap-2">
                <button
                    type="button"
                    class="flex items-center justify-between rounded-2xl border px-3 py-2 text-left"
                    style="background: var(--bg-surface); border-color: {hdr ? 'var(--accent)' : 'var(--border-subtle)'};"
                    on:click={() => (hdr = !hdr)}
                >
                    <span class="text-xs font-medium" style="color: var(--text-primary);">HDR Gain Map</span>
                    <span class="font-mono-tech text-[10px] font-semibold" style="color: {hdr ? 'var(--accent-text)' : 'var(--text-tertiary)'};">
                        {hdr ? 'ON' : 'SDR'}
                    </span>
                </button>
                <button
                    type="button"
                    class="flex items-center justify-between rounded-2xl border px-3 py-2 text-left"
                    style="background: var(--bg-surface); border-color: {writeXmp ? 'var(--accent)' : 'var(--border-subtle)'};"
                    on:click={() => (writeXmp = !writeXmp)}
                >
                    <span class="text-xs font-medium" style="color: var(--text-primary);">Write .xmp</span>
                    <span class="font-mono-tech text-[10px] font-semibold" style="color: {writeXmp ? 'var(--accent-text)' : 'var(--text-tertiary)'};">
                        {writeXmp ? 'ON' : 'OFF'}
                    </span>
                </button>
            </div>

            <!-- Signature Feature: One-Click Before / After Showcase Exports -->
            <div class="rounded-2xl border p-3.5 space-y-2.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                <div>
                    <div class="text-xs font-semibold" style="color: var(--text-primary);">Before / After Showcase</div>
                    <div class="text-[10.5px]" style="color: var(--text-tertiary);">Share your color grade transformation in one click</div>
                </div>
                <div class="grid grid-cols-2 gap-2">
                    <button
                        type="button"
                        data-export-before-after-card
                        class="flex items-center justify-center gap-1.5 rounded-xl border py-2 text-xs font-medium transition-colors hover:opacity-90"
                        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                        on:click={() => dispatch('exportBeforeAfterCard')}
                    >
                        <SplitSquareHorizontal size={13} style="color: var(--accent);" />
                        Split Card PNG
                    </button>
                    <button
                        type="button"
                        data-export-before-after-wipe
                        disabled={recordingWipe}
                        class="flex items-center justify-center gap-1.5 rounded-xl border py-2 text-xs font-medium transition-colors hover:opacity-90 disabled:opacity-50"
                        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                        on:click={() => dispatch('exportBeforeAfterWipe')}
                    >
                        <Film size={13} style="color: var(--accent);" />
                        {recordingWipe ? 'Recording…' : 'Wipe Reveal'}
                    </button>
                </div>
            </div>
        </div>

        <footer
            class="flex flex-wrap items-center justify-between gap-2 border-t px-5 py-3.5"
            style="border-color: var(--border-subtle);"
        >
            <div class="flex items-center gap-1.5">
                <button
                    type="button"
                    class="flex items-center gap-1 rounded-full border px-2.5 py-1.5 text-xs whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-secondary);"
                    title="Export non-destructive XMP sidecar"
                    on:click={() => dispatch('exportXmp')}
                >
                    <FileCode2 size={13} />
                    XMP
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1 rounded-full border px-2.5 py-1.5 text-xs whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-primary);"
                    on:click={() => dispatch('sendToAtelier')}
                >
                    <Frame size={13} />
                    Frame
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1 rounded-full border px-2.5 py-1.5 text-xs whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-primary);"
                    title="Enqueue in background batch exporter"
                    on:click={handleQueueExport}
                >
                    <Layers size={13} />
                    Queue
                </button>
            </div>

            <button
                type="button"
                disabled={exporting}
                class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold whitespace-nowrap transition-opacity hover:opacity-90 disabled:opacity-50"
                style="background: var(--accent); color: var(--accent-on);"
                on:click={handleExport}
            >
                <Download size={13} />
                {exporting ? 'Exporting…' : `Export ${format === 'tiff' ? '16-bit TIFF' : format.toUpperCase()}`}
            </button>
        </footer>
    </div>
</div>
