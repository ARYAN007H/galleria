<script lang="ts">
    export let month: string = '';
    export let year: string = '';
</script>

<div class="date-break">
    <span class="date-break-month">{month}</span>
    <span class="date-break-year">{year}</span>
</div>

<style>
    .date-break {
        display: flex;
        justify-content: space-between;
        align-items: baseline;
        padding: 32px 6px 14px 6px;
        pointer-events: none;
        width: 100%;
        box-sizing: border-box;
    }

    .date-break-month {
        font-family: var(--font-display, 'Instrument Sans', system-ui, sans-serif);
        font-size: 2rem;
        font-weight: 600;
        color: var(--text-primary);
        letter-spacing: -0.03em;
        opacity: 0.92;
        line-height: 1.1;
    }

    .date-break-year {
        font-family: var(--font-mono, 'JetBrains Mono', monospace);
        font-size: 0.9rem;
        font-weight: 500;
        color: var(--text-tertiary);
        letter-spacing: 0.04em;
    }
</style>
