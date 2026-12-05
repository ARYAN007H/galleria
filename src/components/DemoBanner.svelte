<script lang="ts">
    /**
     * Rendered only in the browser demo build (`VITE_GALLERIA_DEMO=1`), never in
     * the Tauri/Android shells. Sits as the first flex row of App.svelte so the
     * layout below simply gives up its height instead of being overlaid.
     *
     * Styled from the portfolio's print palette (mustard spot ink, hard black
     * offset shadows, mono caps) rather than the M3 surfaces — it is a notice
     * pasted over the app, not a part of it.
     */
    export let href = 'https://humon.is-a.dev/projects/galleria#download';
</script>

<aside class="demo-banner" role="note">
    <span class="flag">Demo</span>
    <p class="copy">
        <span class="long">This runs in your browser with twelve sample photographs. The real app opens your own archive.</span>
        <span class="short">Browser demo · 12 photos.</span>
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
        gap: 14px;
        min-height: 46px;
        padding: 8px 16px;
        background: var(--demo-banner-bg);
        color: var(--demo-banner-ink);
        border-bottom: 2px solid var(--demo-banner-ink);
        font-family: ui-monospace, "Space Mono", "Courier New", monospace;
        font-size: 11.5px;
        line-height: 1.35;
        letter-spacing: 0.03em;
        -webkit-font-smoothing: antialiased;
    }

    .flag {
        flex: none;
        padding: 3px 8px;
        border: 2px solid var(--demo-banner-ink);
        border-radius: 3px;
        background: var(--demo-banner-paper);
        color: var(--demo-banner-ink);
        font-size: 10px;
        font-weight: 700;
        letter-spacing: 0.18em;
        text-transform: uppercase;
        transform: rotate(-3deg);
    }

    .copy {
        min-width: 0;
        flex: 1 1 auto;
        margin: 0;
    }

    .short {
        display: none;
    }

    .cta {
        flex: none;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        padding: 7px 13px;
        border: 2px solid var(--demo-banner-ink);
        border-radius: 4px;
        background: var(--demo-banner-ink);
        color: var(--demo-banner-bg);
        font-size: 10.5px;
        font-weight: 700;
        letter-spacing: 0.12em;
        text-transform: uppercase;
        text-decoration: none;
        white-space: nowrap;
        box-shadow: 3px 3px 0 var(--demo-banner-ink);
        transition: transform 140ms cubic-bezier(0.22, 1, 0.36, 1),
            box-shadow 140ms cubic-bezier(0.22, 1, 0.36, 1);
    }

    .cta:hover {
        transform: translate(-1px, -1px);
        box-shadow: 4px 4px 0 var(--demo-banner-ink);
    }

    .cta:active {
        transform: translate(2px, 2px);
        box-shadow: 0 0 0 var(--demo-banner-ink);
    }

    .cta:focus-visible {
        outline: 2px solid var(--demo-banner-ink);
        outline-offset: 3px;
    }

    @media (max-width: 640px) {
        .demo-banner {
            min-height: 42px;
            padding: 6px 12px;
            gap: 8px;
            font-size: 11px;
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
            padding: 6px 10px;
            font-size: 10px;
            letter-spacing: 0.08em;
            box-shadow: 2px 2px 0 var(--demo-banner-ink);
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .cta {
            transition: none;
        }
    }
</style>
