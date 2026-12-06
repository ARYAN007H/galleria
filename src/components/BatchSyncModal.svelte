<script lang="ts">
    import {
        showBatchSyncModal,
        batchSyncTargetIds,
        developClipboard,
        pushToast,
        invokeCommand,
        photos,
        setPhotoAdjustments,
    } from '../lib/store';
    import {
        applyDevelopSettings,
        mergeDevelopCategories,
        toDevelopSettings,
        type SyncCategory,
    } from '../lib/editing/developSettings';
    import { cloneAdjustments, defaultAdjustments } from '../lib/editing/adjustments';
    import { Check, Layers, X } from 'lucide-svelte';

    const ALL_CATEGORIES: Array<{ id: SyncCategory; label: string; detail: string }> = [
        { id: 'basic', label: 'Basic Tone & HDR', detail: 'White balance, exposure, contrast, HDR boost' },
        { id: 'curve', label: 'Tone Curve', detail: 'Parametric zones and RGB point curves' },
        { id: 'color', label: 'Color Mixer & Point Color', detail: 'HSL bands, B&W mix, Point Color, Calibration' },
        { id: 'grading', label: 'Color Grading', detail: 'Shadow / Midtone / Highlight / Global wheels' },
        { id: 'detail', label: 'Detail & Noise', detail: 'Sharpening, luminance/color NR, hot pixels' },
        { id: 'effects', label: 'Effects & Process V4 Grain', detail: 'Vignette and resolution-independent grain' },
        { id: 'lensBlur', label: 'Lens Blur Bokeh', detail: 'Depth blur amount, bokeh shape, focal range' },
        { id: 'optics', label: 'Optics', detail: 'Lens profile, distortion, CA, defringe' },
        { id: 'transform', label: 'Upright Geometry', detail: 'Perspective, level, and vertical alignment' },
        { id: 'crop', label: 'Crop & Flip', detail: 'Framing box, straighten angle, mirror' },
        { id: 'masks', label: 'Masks & Heal Spots', detail: 'Local masks and retouch patches' },
    ];

    let selected: SyncCategory[] = ['basic', 'curve', 'color', 'grading', 'detail', 'effects'];
    let isSyncing = false;

    function toggleCategory(id: SyncCategory) {
        if (selected.includes(id)) {
            selected = selected.filter((c) => c !== id);
        } else {
            selected = [...selected, id];
        }
    }

    function selectAll() {
        selected = ALL_CATEGORIES.map((c) => c.id);
    }

    function selectNone() {
        selected = [];
    }

    async function runBatchSync() {
        const clip = $developClipboard;
        if (!clip || selected.length === 0) return;

        isSyncing = true;
        try {
            const ids =
                $batchSyncTargetIds.length > 0
                    ? $batchSyncTargetIds
                    : $photos.map((p) => p.id).filter((id) => id !== clip.sourcePhotoId);

            for (const photoId of ids) {
                const targetPhoto = $photos.find((p) => p.id === photoId);
                const photoPath = targetPhoto?.path ?? '';
                let targetState = cloneAdjustments(defaultAdjustments);
                try {
                    const existing = await invokeCommand<string | null>('load_edit_params', {
                        photoPath,
                        photoId,
                    });
                    if (existing) {
                        targetState = applyDevelopSettings(JSON.parse(existing));
                    }
                } catch {
                    // Start from clean defaults
                }
                const merged = mergeDevelopCategories(targetState, clip.settings, selected);
                await invokeCommand('save_edit_params', {
                    photoPath,
                    photoId,
                    paramsJson: JSON.stringify(toDevelopSettings(merged)),
                });
                setPhotoAdjustments(photoId, merged);
            }

            pushToast(
                `Synced ${selected.length} develop categories to ${ids.length} photograph${ids.length === 1 ? '' : 's'}`,
                'success',
            );
            showBatchSyncModal.set(false);
        } catch (err) {
            console.error(err);
            pushToast('Batch sync encountered an error', 'error');
        } finally {
            isSyncing = false;
        }
    }
</script>

{#if $showBatchSyncModal && $developClipboard}
    <div
        class="fixed inset-0 z-[1120] flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
        role="dialog"
        aria-modal="true"
        aria-label="Batch Sync Develop Settings"
    >
        <div
            class="flex max-h-[85vh] w-full max-w-lg flex-col overflow-hidden rounded-xl border shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-default);"
        >
            <header
                class="flex items-center justify-between border-b px-5 py-4"
                style="border-color: var(--border-subtle);"
            >
                <div class="flex items-center gap-2.5">
                    <Layers size={16} style="color: var(--accent);" />
                    <div>
                        <h2 class="font-display text-base font-medium" style="color: var(--text-primary);">
                            Batch Sync Develop Settings
                        </h2>
                        <p class="font-mono-tech text-[11px]" style="color: var(--text-tertiary);">
                            Source: {$developClipboard.sourceFilename}
                        </p>
                    </div>
                </div>
                <button
                    type="button"
                    class="rounded p-1 opacity-70 hover:opacity-100"
                    style="color: var(--text-secondary);"
                    on:click={() => showBatchSyncModal.set(false)}
                >
                    <X size={16} />
                </button>
            </header>

            <div class="flex items-center justify-between border-b px-5 py-2.5 text-xs" style="border-color: var(--border-subtle);">
                <span style="color: var(--text-secondary);">
                    Target: {$batchSyncTargetIds.length > 0 ? `${$batchSyncTargetIds.length} selected photos` : `All other photos in archive`}
                </span>
                <div class="flex items-center gap-3">
                    <button type="button" class="underline-offset-2 hover:underline" style="color: var(--accent-text);" on:click={selectAll}>
                        Select All
                    </button>
                    <button type="button" class="underline-offset-2 hover:underline" style="color: var(--text-tertiary);" on:click={selectNone}>
                        Clear
                    </button>
                </div>
            </div>

            <div class="grid grid-cols-1 gap-1.5 overflow-y-auto p-4 sm:grid-cols-2">
                {#each ALL_CATEGORIES as cat (cat.id)}
                    {@const checked = selected.includes(cat.id)}
                    <button
                        type="button"
                        class="flex items-start gap-2.5 rounded-lg border p-2.5 text-left transition-colors"
                        style="background: {checked ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {checked ? 'var(--accent)' : 'var(--border-subtle)'};"
                        on:click={() => toggleCategory(cat.id)}
                    >
                        <span
                            class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border"
                            style="background: {checked ? 'var(--accent)' : 'transparent'}; border-color: {checked ? 'var(--accent)' : 'var(--border-default)'}; color: var(--accent-on);"
                        >
                            {#if checked}<Check size={11} strokeWidth={3} />{/if}
                        </span>
                        <span class="min-w-0">
                            <span class="block text-xs font-medium" style="color: var(--text-primary);">{cat.label}</span>
                            <span class="block text-[11px] leading-snug" style="color: var(--text-tertiary);">{cat.detail}</span>
                        </span>
                    </button>
                {/each}
            </div>

            <footer
                class="flex items-center justify-end gap-2.5 border-t px-5 py-3.5"
                style="border-color: var(--border-subtle);"
            >
                <button
                    type="button"
                    class="rounded-lg border px-3.5 py-2 text-xs font-medium whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-secondary);"
                    on:click={() => showBatchSyncModal.set(false)}
                >
                    Cancel
                </button>
                <button
                    type="button"
                    disabled={isSyncing || selected.length === 0}
                    class="rounded-full px-4 py-2 text-xs font-semibold whitespace-nowrap transition-opacity disabled:opacity-40"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={runBatchSync}
                >
                    {isSyncing ? 'Syncing…' : `Sync ${selected.length} Categories`}
                </button>
            </footer>
        </div>
    </div>
{/if}
