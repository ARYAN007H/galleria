<script lang="ts">
    import { onMount } from 'svelte';
    import { invokeCommand, filters, showChronicleAtlas, selectedPhoto, photos } from '../lib/store';
    import { X, MapPin, Calendar } from 'lucide-svelte';

    interface TimelineBucket {
        month_key: string;
        count: number;
    }

    interface PhotoPin {
        id: number;
        filename: string;
        title?: string;
        location?: string;
        lat: number;
        lon: number;
        path: string;
    }

    let density: TimelineBucket[] = [];
    let locations: PhotoPin[] = [];
    let chartCanvas: HTMLCanvasElement;

    function resolveCssVar(name: string, fallback: string): string {
        if (typeof window === 'undefined') return fallback;
        const val = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
        return val || fallback;
    }

    function drawTimelineChart() {
        if (!chartCanvas || density.length === 0) return;
        const ctx = chartCanvas.getContext('2d');
        if (!ctx) return;

        const dpr = window.devicePixelRatio || 1;
        const cssW = chartCanvas.clientWidth || 640;
        const cssH = chartCanvas.clientHeight || 150;
        chartCanvas.width = Math.round(cssW * dpr);
        chartCanvas.height = Math.round(cssH * dpr);
        ctx.scale(dpr, dpr);

        ctx.clearRect(0, 0, cssW, cssH);

        // Resolve actual computed colors (fixes Canvas2D invalid `var(--...)` bug!)
        const accent = resolveCssVar('--accent', '#C9A25B');
        const muted = resolveCssVar('--text-tertiary', '#6E6C66');
        const border = resolveCssVar('--border-subtle', 'rgba(255,255,255,0.08)');

        const maxVal = Math.max(1, ...density.map((d) => d.count));
        const padX = 20;
        const padTop = 18;
        const padBottom = 28;
        const chartH = cssH - padTop - padBottom;
        const barSlot = (cssW - padX * 2) / density.length;
        const barW = Math.min(44, Math.max(14, barSlot * 0.56));

        // Baseline rule
        ctx.strokeStyle = border;
        ctx.beginPath();
        ctx.moveTo(padX, cssH - padBottom);
        ctx.lineTo(cssW - padX, cssH - padBottom);
        ctx.stroke();

        density.forEach((bucket, i) => {
            const cx = padX + barSlot * i + barSlot / 2;
            const h = Math.max(6, (bucket.count / maxVal) * chartH);
            const y = cssH - padBottom - h;

            ctx.fillStyle = accent;
            ctx.beginPath();
            ctx.roundRect(cx - barW / 2, y, barW, h, [4, 4, 0, 0]);
            ctx.fill();

            ctx.fillStyle = muted;
            ctx.font = '500 10px "JetBrains Mono", monospace';
            ctx.textAlign = 'center';
            ctx.fillText(bucket.month_key, cx, cssH - 10);
            ctx.fillText(String(bucket.count), cx, y - 5);
        });
    }

    async function loadAtlasData() {
        try {
            density = (await invokeCommand<TimelineBucket[]>('get_timeline_density')) ?? [];
            locations = (await invokeCommand<PhotoPin[]>('get_photo_locations')) ?? [];
        } catch (err) {
            console.error('Atlas load failed:', err);
        }
        requestAnimationFrame(drawTimelineChart);
    }

    function openPin(pin: PhotoPin) {
        const match = $photos.find((p) => p.id === pin.id);
        if (match) {
            selectedPhoto.set(match);
            showChronicleAtlas.set(false);
        }
    }

    function filterByMonth(mk: string) {
        const [y, m] = mk.split('-').map(Number);
        filters.update((f) => ({ ...f, selectedYear: y || null, selectedMonth: m || null }));
        showChronicleAtlas.set(false);
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === 'Escape') showChronicleAtlas.set(false);
    }

    onMount(() => {
        loadAtlasData();
    });
</script>

<svelte:window on:keydown={handleKeydown} />

<div
    class="fixed inset-0 z-[960] flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
    role="dialog"
    aria-modal="true"
    aria-label="Chronicle Atlas"
>
    <div
        class="flex max-h-[86vh] w-full max-w-4xl flex-col overflow-hidden rounded-xl border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-default);"
    >
        <header
            class="flex items-center justify-between border-b px-6 py-4"
            style="border-color: var(--border-subtle);"
        >
            <div>
                <h2 class="font-display text-lg font-medium" style="color: var(--text-primary);">
                    Chronicle Atlas
                </h2>
                <p class="font-mono-tech text-[11px]" style="color: var(--text-tertiary);">
                    Temporal Cadence & Geographic Field Notes · {locations.length} Mapped Works
                </p>
            </div>
            <button
                type="button"
                class="rounded-md p-1.5 opacity-75 hover:opacity-100"
                style="color: var(--text-secondary);"
                aria-label="Close Atlas"
                on:click={() => showChronicleAtlas.set(false)}
            >
                <X size={16} />
            </button>
        </header>

        <div class="flex-1 space-y-6 overflow-y-auto p-6">
            <!-- Timeline Cadence -->
            <section>
                <div class="mb-3 flex items-center justify-between">
                    <span class="flex items-center gap-1.5 font-mono-tech text-[11px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                        <Calendar size={12} /> Capture Timeline
                    </span>
                    <div class="flex flex-wrap gap-2">
                        {#each density as d (d.month_key)}
                            <button
                                type="button"
                                class="font-mono-tech text-[11px] hover:underline"
                                style="color: var(--accent-text);"
                                on:click={() => filterByMonth(d.month_key)}
                            >
                                {d.month_key} ({d.count})
                            </button>
                        {/each}
                    </div>
                </div>
                <div
                    class="rounded-lg border p-3"
                    style="background: var(--bg-surface); border-color: var(--border-subtle);"
                >
                    <canvas bind:this={chartCanvas} class="h-40 w-full" />
                </div>
            </section>

            <!-- Field Locations -->
            <section>
                <div class="mb-3 flex items-center gap-1.5 font-mono-tech text-[11px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                    <MapPin size={12} /> Geographic Coordinates
                </div>
                <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                    {#each locations as pin (pin.id)}
                        <button
                            type="button"
                            class="flex items-center gap-3 rounded-lg border p-2.5 text-left transition-colors hover:opacity-90"
                            style="background: var(--bg-surface); border-color: var(--border-subtle);"
                            on:click={() => openPin(pin)}
                        >
                            <img src={pin.path} alt={pin.title || pin.filename} class="h-11 w-14 shrink-0 rounded object-cover" />
                            <div class="min-w-0">
                                <p class="truncate text-xs font-medium" style="color: var(--text-primary);">
                                    {pin.title || pin.filename}
                                </p>
                                <p class="truncate text-[11px]" style="color: var(--text-secondary);">
                                    {pin.location || 'Field Location'}
                                </p>
                                <p class="font-mono-tech text-[10px]" style="color: var(--text-tertiary);">
                                    {pin.lat.toFixed(2)}°, {pin.lon.toFixed(2)}°
                                </p>
                            </div>
                        </button>
                    {/each}
                </div>
            </section>
        </div>
    </div>
</div>
