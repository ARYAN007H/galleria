<script lang="ts">
    import { createEventDispatcher, onMount } from 'svelte';
    import type { AdjustmentState } from './adjustments';
    import {
        encodeRecipeQrUri,
        decodeRecipeQrUri,
        serializeRecipeJson,
        parseRecipeJson,
        renderRecipeCardToCanvas,
    } from './recipeCard';
    import { pushToast } from '../store';
    import { X, Download, Copy, Upload, QrCode, FileJson } from 'lucide-svelte';

    export let recipeName = 'Custom Film Look';
    export let subtitle = 'Galleria Darkroom';
    export let adjustments: AdjustmentState;
    export let previewCanvas: HTMLCanvasElement | null = null;

    const dispatch = createEventDispatcher<{
        close: void;
        importRecipe: { name: string; adjustments: Partial<AdjustmentState>; lutId?: string | null };
    }>();

    let nameInput = recipeName;
    let cardCanvas: HTMLCanvasElement;
    let importUriText = '';
    let fileInputEl: HTMLInputElement;

    $: qrUri = encodeRecipeQrUri(nameInput || 'Galleria Look', adjustments, adjustments.lutId ?? null);

    function redrawCard() {
        if (!cardCanvas) return;
        renderRecipeCardToCanvas(cardCanvas, {
            name: nameInput || 'Galleria Look',
            subtitle,
            adj: adjustments,
            lutId: adjustments.lutId ?? null,
            previewImage: previewCanvas,
        });
    }

    onMount(() => {
        redrawCard();
    });

    $: if (cardCanvas && nameInput !== undefined && adjustments) {
        redrawCard();
    }

    function downloadPngCard() {
        if (!cardCanvas) return;
        const a = document.createElement('a');
        a.href = cardCanvas.toDataURL('image/png');
        const stem = (nameInput || 'galleria_recipe').toLowerCase().replace(/[^a-z0-9]+/g, '_');
        a.download = `${stem}_qr_recipe_card.png`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        pushToast('Downloaded QR Recipe Card PNG', 'success');
    }

    function downloadRecipeJson() {
        const json = serializeRecipeJson({
            version: 1,
            name: nameInput || 'Galleria Look',
            createdAt: new Date().toISOString(),
            lutId: adjustments.lutId ?? null,
            lutStrength: adjustments.lutStrength ?? 100,
            adjustments,
        });
        const blob = new Blob([json], { type: 'application/json' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        const stem = (nameInput || 'galleria_recipe').toLowerCase().replace(/[^a-z0-9]+/g, '_');
        a.download = `${stem}.galleria-recipe.json`;
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 2500);
        pushToast('Exported .galleria-recipe.json', 'success');
    }

    async function copyQrUri() {
        try {
            await navigator.clipboard.writeText(qrUri);
            pushToast('Copied recipe URI to clipboard', 'success');
        } catch {
            pushToast('Could not access clipboard', 'error');
        }
    }

    function handleImportUri() {
        const decoded = decodeRecipeQrUri(importUriText);
        if (!decoded) {
            pushToast('Paste a valid galleria://recipe/v1?... URI', 'error');
            return;
        }
        dispatch('importRecipe', decoded);
        pushToast(`Imported recipe “${decoded.name}”`, 'success');
        dispatch('close');
    }

    async function handleFileSelect(e: Event) {
        const file = (e.currentTarget as HTMLInputElement).files?.[0];
        if (!file) return;
        try {
            const text = await file.text();
            const parsed = parseRecipeJson(text);
            if (!parsed) {
                pushToast('Invalid .galleria-recipe.json file', 'error');
                return;
            }
            dispatch('importRecipe', {
                name: parsed.name,
                adjustments: parsed.adjustments,
                lutId: parsed.lutId ?? null,
            });
            pushToast(`Applied “${parsed.name}”`, 'success');
            dispatch('close');
        } catch {
            pushToast('Could not read recipe file', 'error');
        }
    }
</script>

<svelte:window on:keydown={(e) => e.key === 'Escape' && dispatch('close')} />

<div
    class="fixed inset-0 z-[1150] flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Shareable QR Recipe Card"
>
    <div
        class="w-full max-w-2xl overflow-hidden rounded-[26px] border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
    >
        <header
            class="flex items-center justify-between border-b px-5 py-4"
            style="border-color: var(--border-subtle);"
        >
            <div class="flex items-center gap-2.5">
                <QrCode size={17} style="color: var(--accent);" />
                <div>
                    <h2 class="font-display text-base font-medium leading-tight">Shareable QR Recipe Card</h2>
                    <p class="text-[11px]" style="color: var(--text-tertiary);">
                        Scan across Desktop & Android · Non-destructive film look portability
                    </p>
                </div>
            </div>
            <button
                type="button"
                class="rounded-full p-1.5 opacity-75 hover:opacity-100"
                style="background: var(--bg-surface); color: var(--text-secondary);"
                aria-label="Close QR Recipe Card"
                on:click={() => dispatch('close')}
            >
                <X size={15} />
            </button>
        </header>

        <div class="space-y-4 p-5">
            <div class="flex flex-col sm:flex-row sm:items-center gap-2.5">
                <label class="text-xs font-medium shrink-0" style="color: var(--text-secondary);" for="recipe-card-name">
                    Recipe Title
                </label>
                <input
                    id="recipe-card-name"
                    type="text"
                    bind:value={nameInput}
                    maxlength="32"
                    class="flex-1 rounded-xl border px-3 py-1.5 text-xs outline-none"
                    style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-primary);"
                    placeholder="e.g. Kyoto Warm Night"
                />
            </div>

            <div class="overflow-hidden rounded-2xl border" style="border-color: var(--border-subtle); background: #141416;">
                <canvas
                    bind:this={cardCanvas}
                    data-testid="qr-recipe-card-canvas"
                    class="block w-full h-auto"
                ></canvas>
            </div>

            <div class="flex flex-wrap items-center gap-2">
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full px-4 py-2 text-xs font-semibold whitespace-nowrap"
                    style="background: var(--accent); color: var(--accent-on);"
                    on:click={downloadPngCard}
                >
                    <Download size={13} />
                    Download Card PNG
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full border px-3.5 py-2 text-xs font-medium whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-primary);"
                    on:click={downloadRecipeJson}
                >
                    <FileJson size={13} />
                    Export .galleria-recipe.json
                </button>
                <button
                    type="button"
                    class="flex items-center gap-1.5 rounded-full border px-3.5 py-2 text-xs font-medium whitespace-nowrap"
                    style="border-color: var(--border-default); color: var(--text-secondary);"
                    on:click={copyQrUri}
                >
                    <Copy size={13} />
                    Copy QR URI
                </button>
            </div>

            <!-- Import Recipe via URI or JSON -->
            <div
                class="rounded-2xl border p-3.5 space-y-2"
                style="background: var(--bg-surface); border-color: var(--border-subtle);"
            >
                <div class="flex items-center justify-between gap-2">
                    <span class="text-xs font-semibold">Import a Recipe</span>
                    <button
                        type="button"
                        class="flex items-center gap-1 text-[11px] font-medium hover:underline"
                        style="color: var(--accent-text);"
                        on:click={() => fileInputEl?.click()}
                    >
                        <Upload size={12} />
                        Load .json file
                    </button>
                    <input
                        bind:this={fileInputEl}
                        type="file"
                        accept=".json,.galleria-recipe.json"
                        class="hidden"
                        on:change={handleFileSelect}
                    />
                </div>
                <div class="flex gap-2">
                    <input
                        type="text"
                        bind:value={importUriText}
                        placeholder="Paste galleria://recipe/v1?... URI"
                        class="flex-1 rounded-xl border px-3 py-1.5 font-mono text-[11px] outline-none"
                        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                    />
                    <button
                        type="button"
                        class="rounded-xl px-3.5 py-1.5 text-xs font-medium whitespace-nowrap"
                        style="background: var(--accent-subtle); color: var(--accent-text);"
                        on:click={handleImportUri}
                    >
                        Apply URI
                    </button>
                </div>
            </div>
        </div>
    </div>
</div>
