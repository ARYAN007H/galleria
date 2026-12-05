<script lang="ts">
    /**
     * Rendered only in the browser demo build (`VITE_GALLERIA_DEMO=1`), never in
     * the Tauri/Android shells. Sits as the first flex row of App.svelte so the
     * layout below simply gives up its height instead of being overlaid.
     */
    export let href = 'https://humon.is-a.dev/projects/galleria#downloads';
</script>

<aside class="demo-banner" role="note">
    <span class="flag">Demo</span>
    <p class="copy">
        <span class="long">This runs in your browser with six sample photographs. The real app opens your own archive.</span>
        <span class="short">Browser demo · six sample photographs.</span>
    </p>
    <a class="cta" {href} target="_blank" rel="noopener">
        Download the app <span aria-hidden="true">↗</span>
    </a>
</aside>

<style>
    .demo-banner {
        flex: none;
        display: flex;
        align-items: center;
        gap: 12px;
        min-height: 46px;
        padding: 8px 16px;
        background: var(--accent);
        color: var(--accent-on);
        font-size: 12.5px;
        line-height: 1.35;
        -webkit-font-smoothing: antialiased;
    }

    .flag {
        flex: none;
        padding: 2px 8px;
        border: 1px solid currentColor;
        border-radius: 999px;
        font-size: 10px;
        font-weight: 700;
        letter-spacing: 0.12em;
        text-transform: uppercase;
        opacity: 0.9;
    }

    .copy {
        min-width: 0;
        flex: 1 1 auto;
        margin: 0;
        opacity: 0.92;
    }

    .short {
        display: none;
    }

    .cta {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 14px;
        border-radius: 999px;
        background: var(--accent-on);
        color: var(--accent);
        font-size: 12px;
        font-weight: 650;
        letter-spacing: 0.01em;
        text-decoration: none;
        white-space: nowrap;
        transition: transform 140ms ease, opacity 140ms ease;
    }

    .cta:hover {
        opacity: 0.88;
        transform: translateY(-1px);
    }

    .cta:focus-visible {
        outline: 2px solid var(--accent-on);
        outline-offset: 2px;
    }

    @media (max-width: 640px) {
        .demo-banner {
            min-height: 42px;
            padding: 6px 12px;
            gap: 8px;
        }

        .long {
            display: none;
        }

        .short {
            display: inline;
        }

        .flag {
            display: none;
        }

        .cta {
            padding: 6px 11px;
            font-size: 11.5px;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .cta {
            transition: none;
        }
    }
</style>
