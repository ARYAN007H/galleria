<script lang="ts">
    import { createEventDispatcher } from 'svelte';

    export let label = '';
    export let value = 0;
    export let min = -100;
    export let max = 100;
    export let step = 1;
    export let defaultValue = 0;
    export let icon = '';
    export let unit = '';

    const dispatch = createEventDispatcher<{ change: number; scrub: number }>();

    let isDragging = false;
    let inputValue = String(value);

    $: inputValue = String(Math.round(value * 100) / 100);
    $: progress = Math.max(0, Math.min(100, ((value - min) / Math.max(0.0001, max - min)) * 100));
    $: isModified = Math.abs(value - defaultValue) > 0.001;

    function handleInput(e: Event) {
        const v = parseFloat((e.target as HTMLInputElement).value);
        if (!Number.isNaN(v)) {
            value = Math.max(min, Math.min(max, v));
            if (isDragging) {
                dispatch('scrub', value);
            } else {
                dispatch('change', value);
            }
        }
    }

    function handlePointerDown() {
        isDragging = true;
    }

    function handlePointerUp() {
        if (!isDragging) return;
        isDragging = false;
        dispatch('change', value);
    }

    function handleDblClick() {
        value = defaultValue;
        dispatch('change', value);
    }

    function handleNumberInput(e: Event) {
        inputValue = (e.target as HTMLInputElement).value;
    }

    function handleNumberBlur() {
        const v = parseFloat(inputValue);
        if (!Number.isNaN(v)) {
            value = Math.max(min, Math.min(max, v));
            dispatch('change', value);
        }
        inputValue = String(Math.round(value * 100) / 100);
    }

    function handleNumberKeydown(e: KeyboardEvent) {
        if (e.key === 'Enter') {
            (e.target as HTMLInputElement).blur();
        }
    }
</script>

<div class="group flex items-center gap-2.5 py-1">
    <button
        type="button"
        class="w-[96px] shrink-0 truncate text-left text-[11.5px] transition-colors duration-150"
        style="color: {isDragging ? 'var(--accent-text)' : isModified ? 'var(--text-primary)' : 'var(--text-secondary)'}; font-weight: {isModified || isDragging ? '500' : '400'};"
        title="Double-click to reset {label}"
        on:dblclick={handleDblClick}
    >
        {#if icon}<span class="mr-1 opacity-60">{icon}</span>{/if}{label}
    </button>

    <div class="flex flex-1 items-center gap-2">
        <input
            type="range"
            {min}
            {max}
            {step}
            bind:value
            on:dblclick={handleDblClick}
            on:input={handleInput}
            on:pointerdown={handlePointerDown}
            on:pointerup={handlePointerUp}
            on:pointercancel={handlePointerUp}
            class="studio-range flex-1"
            style="background: linear-gradient(to right, var(--accent) 0%, var(--accent) {progress}%, var(--border-default) {progress}%, var(--border-default) 100%);"
        />

        <input
            type="text"
            aria-label={label}
            class="font-mono-tech w-12 shrink-0 rounded border px-1 py-0.5 text-center text-[10.5px] outline-none transition-[border-color,background-color,color,transform] duration-150"
            style="background: {isDragging ? 'var(--accent-subtle)' : 'var(--bg-surface)'}; border-color: {isModified || isDragging ? 'var(--accent)' : 'var(--border-subtle)'}; color: {isDragging ? 'var(--accent-text)' : isModified ? 'var(--text-primary)' : 'var(--text-secondary)'}; transform: {isDragging ? 'scale(1.04)' : 'scale(1)'};"
            value={unit ? `${inputValue}${unit}` : inputValue}
            on:input={handleNumberInput}
            on:blur={handleNumberBlur}
            on:keydown={handleNumberKeydown}
        />
    </div>
</div>
