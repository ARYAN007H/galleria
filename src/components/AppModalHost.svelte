<script lang="ts">
    import { activeModal, resolveActiveModal, toasts, dismissToast } from '../lib/stores/studio';
    import { X, CheckCircle2, AlertTriangle, Info } from 'lucide-svelte';

    let promptValue = '';
    let lastModalRef: unknown = null;

    $: if ($activeModal !== lastModalRef) {
        lastModalRef = $activeModal;
        promptValue = $activeModal?.defaultValue ?? '';
    }

    function focusOnMount(node: HTMLInputElement) {
        requestAnimationFrame(() => node.focus());
    }

    function handleKeydown(e: KeyboardEvent) {
        if (!$activeModal) return;
        if (e.key === 'Escape') {
            e.preventDefault();
            resolveActiveModal($activeModal.mode === 'confirm' ? false : null);
        } else if (e.key === 'Enter' && $activeModal.mode === 'prompt') {
            e.preventDefault();
            resolveActiveModal(promptValue.trim() || null);
        }
    }
</script>

<svelte:window on:keydown={handleKeydown} />

{#if $activeModal}
    <div
        class="backdrop-enter fixed inset-0 z-[1200] flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
        role="dialog"
        aria-modal="true"
        aria-labelledby="studio-modal-title"
    >
        <div
            class="modal-spring w-full max-w-md rounded-[28px] border p-6 shadow-2xl"
            style="background: var(--bg-elevated); border-color: var(--border-subtle);"
        >
            <h2
                id="studio-modal-title"
                class="font-display text-lg font-semibold tracking-tight"
                style="color: var(--text-primary);"
            >
                {$activeModal.title}
            </h2>
            <p class="mt-2 text-sm leading-relaxed" style="color: var(--text-secondary);">
                {$activeModal.message}
            </p>

            {#if $activeModal.mode === 'prompt'}
                <input
                    type="text"
                    bind:value={promptValue}
                    placeholder={$activeModal.placeholder}
                    use:focusOnMount
                    class="mt-4 w-full rounded-2xl border px-3.5 py-2.5 text-sm outline-none transition-colors"
                    style="background: var(--bg-surface); border-color: var(--border-default); color: var(--text-primary);"
                />
            {/if}

            <div class="mt-6 flex items-center justify-end gap-2">
                <button
                    type="button"
                    class="press-tactile rounded-full px-4 py-2 text-xs font-medium whitespace-nowrap hover:opacity-85"
                    style="color: var(--text-secondary); background: var(--bg-surface);"
                    on:click={() => resolveActiveModal($activeModal?.mode === 'confirm' ? false : null)}
                >
                    {$activeModal.cancelLabel ?? 'Cancel'}
                </button>
                <button
                    type="button"
                    class="press-tactile rounded-full px-5 py-2 text-xs font-semibold whitespace-nowrap hover:opacity-90"
                    style="background: {$activeModal.danger ? 'var(--danger)' : 'var(--accent)'}; color: {$activeModal.danger ? '#fff' : 'var(--accent-on)'};"
                    on:click={() =>
                        resolveActiveModal(
                            $activeModal?.mode === 'confirm' ? true : promptValue.trim() || null,
                        )
                    }
                >
                    {$activeModal.confirmLabel ?? 'Confirm'}
                </button>
            </div>
        </div>
    </div>
{/if}

{#if $toasts.length > 0}
    <div
        class="pointer-events-none fixed bottom-5 right-5 z-[1150] flex max-w-sm flex-col gap-2"
        aria-live="polite"
    >
        {#each $toasts as toast (toast.id)}
            <div
                role={toast.tone === 'error' ? 'alert' : 'status'}
                data-toast-tone={toast.tone}
                class="toast-spring pointer-events-auto flex items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-xs shadow-2xl backdrop-blur-md"
                style="background: var(--bg-glass-strong); border-color: {toast.tone === 'error' ? 'var(--danger)' : toast.tone === 'warning' ? 'rgba(245,158,11,0.55)' : 'var(--border-default)'}; color: var(--text-primary);"
            >
                <div class="mt-0.5 shrink-0">
                    {#if toast.tone === 'success'}
                        <CheckCircle2 size={14} style="color: var(--success);" />
                    {:else if toast.tone === 'warning' || toast.tone === 'error'}
                        <AlertTriangle size={14} style="color: var(--danger);" />
                    {:else}
                        <Info size={14} style="color: var(--accent);" />
                    {/if}
                </div>
                <div class="min-w-0 flex-1 leading-snug">
                    <p class="font-medium" style="color: var(--text-primary);">{toast.message}</p>
                    {#if toast.detail}
                        <p class="mt-0.5 text-[11px] leading-snug break-words" style="color: var(--text-secondary);">
                            {toast.detail}
                        </p>
                    {/if}
                </div>
                <button
                    type="button"
                    class="ml-1 shrink-0 opacity-60 hover:opacity-100"
                    aria-label="Dismiss notification"
                    on:click={() => dismissToast(toast.id)}
                >
                    <X size={13} />
                </button>
            </div>
        {/each}
    </div>
{/if}
