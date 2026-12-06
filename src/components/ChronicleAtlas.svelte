<script lang="ts">
    import { onMount } from 'svelte';
    import {
        invokeCommand,
        filters,
        showChronicleAtlas,
        selectedPhoto,
        photos,
        editedPreviewCache,
        photoRatings,
        photoFlags,
        convertFileSource,
        pushToast,
    } from '../lib/store';
    import {
        DEFAULT_SMART_ALBUMS,
        customSmartAlbums,
        addCustomSmartAlbum,
        deleteCustomSmartAlbum,
        evaluateSmartAlbum,
        computeGearAnalytics,
        clusterGeoLocations,
        type SmartAlbumRule,
    } from '../lib/albums/smartAlbums';
    import { X, MapPin, Calendar, BarChart3, Sparkles, Plus, Trash2, Globe } from 'lucide-svelte';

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

    type AtlasTab = 'map' | 'gear' | 'smart';
    let activeTab: AtlasTab = 'map';
    let density: TimelineBucket[] = [];
    let locations: PhotoPin[] = [];
    let chartCanvas: HTMLCanvasElement;

    // Custom Smart Album Builder state
    let newAlbumName = '';
    let newMinRating = 4;
    let newOrientation: SmartAlbumRule['orientation'] = 'all';
    let newEditedOnly = false;
    let newCameraFilter = '';

    $: editedSet = new Set(Object.keys($editedPreviewCache).map(Number));
    $: analytics = computeGearAnalytics($photos, editedSet);
    $: geoClusters = clusterGeoLocations($photos);
    $: allSmartAlbums = [...DEFAULT_SMART_ALBUMS, ...$customSmartAlbums];
    $: evalMetaMap = Object.fromEntries(
        $photos.map((p) => [
            p.id,
            {
                rating: $photoRatings[p.id] ?? 0,
                flag: $photoFlags[p.id] ?? 'none',
                hasEdits: editedSet.has(p.id),
            },
        ])
    );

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
        const cssH = chartCanvas.clientHeight || 140;
        chartCanvas.width = Math.round(cssW * dpr);
        chartCanvas.height = Math.round(cssH * dpr);
        ctx.scale(dpr, dpr);
        ctx.clearRect(0, 0, cssW, cssH);

        const accent = resolveCssVar('--accent', '#C9A25B');
        const muted = resolveCssVar('--text-tertiary', '#6E6C66');
        const border = resolveCssVar('--border-subtle', 'rgba(255,255,255,0.08)');

        const maxVal = Math.max(1, ...density.map((d) => d.count));
        const padX = 20;
        const padTop = 18;
        const padBottom = 26;
        const chartH = cssH - padTop - padBottom;
        const barSlot = (cssW - padX * 2) / density.length;
        const barW = Math.min(44, Math.max(14, barSlot * 0.56));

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
            ctx.fillText(bucket.month_key, cx, cssH - 8);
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

    function openPhotoById(id: number) {
        const match = $photos.find((p) => p.id === id);
        if (match) {
            selectedPhoto.set(match);
            showChronicleAtlas.set(false);
        }
    }

    function filterByMonth(mk: string) {
        const [y, m] = mk.split('-').map(Number);
        filters.update((f) => ({
            ...f,
            selectedYear: Number.isFinite(y) ? y : null,
            selectedMonth: Number.isFinite(m) && m >= 1 && m <= 12 ? m - 1 : null,
        }));
        showChronicleAtlas.set(false);
    }

    function handleCreateSmartAlbum() {
        if (!newAlbumName.trim()) {
            pushToast('Enter a name for your Smart Album', 'info');
            return;
        }
        addCustomSmartAlbum(
            newAlbumName.trim(),
            {
                minRating: newMinRating > 0 ? newMinRating : undefined,
                orientation: newOrientation,
                editedOnly: newEditedOnly || undefined,
                cameraContains: newCameraFilter.trim() || undefined,
            },
            'Custom live rule',
        );
        pushToast(`Created Smart Album “${newAlbumName.trim()}”`, 'success');
        newAlbumName = '';
        newCameraFilter = '';
    }

    let hoveredClusterId: string | null = null;
    $: hoveredCluster = geoClusters.find((c) => c.id === hoveredClusterId) ?? null;

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === 'Escape') showChronicleAtlas.set(false);
    }

    $: if (activeTab === 'map' && density.length > 0 && chartCanvas) {
        requestAnimationFrame(drawTimelineChart);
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
    aria-label="Chronicle Atlas & Archive Analytics"
>
    <div
        class="flex max-h-[88vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border shadow-2xl"
        style="background: var(--bg-elevated); border-color: var(--border-default); color: var(--text-primary);"
    >
        <header
            class="flex flex-wrap items-center justify-between gap-3 border-b px-6 py-4"
            style="border-color: var(--border-subtle);"
        >
            <div>
                <h2 class="font-display text-lg font-medium">Chronicle Atlas & Archive Insights</h2>
                <p class="font-mono-tech text-[11px] tabular-nums" style="color: var(--text-tertiary);">
                    {analytics.totalPhotos} Works · {geoClusters.length} Mapped Regions · {analytics.totalMegabytes} MB
                </p>
            </div>

            <div class="flex items-center gap-2">
                <div
                    class="flex items-center rounded-full p-1"
                    style="background: var(--bg-surface);"
                    role="tablist"
                    aria-label="Atlas sections"
                >
                    <button
                        type="button"
                        role="tab"
                        aria-selected={activeTab === 'map'}
                        class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap transition-colors"
                        style="background: {activeTab === 'map' ? 'var(--accent)' : 'transparent'}; color: {activeTab === 'map' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                        on:click={() => (activeTab = 'map')}
                    >
                        <Globe size={13} /> World Map
                    </button>
                    <button
                        type="button"
                        role="tab"
                        aria-selected={activeTab === 'gear'}
                        class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap transition-colors"
                        style="background: {activeTab === 'gear' ? 'var(--accent)' : 'transparent'}; color: {activeTab === 'gear' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                        on:click={() => (activeTab = 'gear')}
                    >
                        <BarChart3 size={13} /> Gear Analytics
                    </button>
                    <button
                        type="button"
                        role="tab"
                        aria-selected={activeTab === 'smart'}
                        class="flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium whitespace-nowrap transition-colors"
                        style="background: {activeTab === 'smart' ? 'var(--accent)' : 'transparent'}; color: {activeTab === 'smart' ? 'var(--accent-on)' : 'var(--text-secondary)'};"
                        on:click={() => (activeTab = 'smart')}
                    >
                        <Sparkles size={13} /> Smart Albums
                    </button>
                </div>

                <button
                    type="button"
                    class="rounded-full p-1.5 opacity-75 hover:opacity-100"
                    style="background: var(--bg-surface); color: var(--text-secondary);"
                    aria-label="Close Atlas"
                    on:click={() => showChronicleAtlas.set(false)}
                >
                    <X size={16} />
                </button>
            </div>
        </header>

        <div class="flex-1 space-y-6 overflow-y-auto p-6">
            {#if activeTab === 'map'}
                <!-- Offline Vector World Map with Photo Clusters -->
                <section>
                    <div class="mb-2.5 flex items-center justify-between">
                        <span class="flex items-center gap-1.5 font-mono-tech text-[11px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                            <Globe size={12} /> Offline Vector Geo Atlas
                        </span>
                        <span class="font-mono-tech text-[11px] tabular-nums" style="color: {hoveredCluster ? 'var(--accent-text)' : 'var(--text-tertiary)'};">
                            {#if hoveredCluster}
                                {hoveredCluster.label} · {hoveredCluster.photoIds.length} work{hoveredCluster.photoIds.length === 1 ? '' : 's'}
                            {:else}
                                {geoClusters.length} active locations · Click any pin to open
                            {/if}
                        </span>
                    </div>

                    <div
                        class="relative overflow-hidden rounded-xl border"
                        style="background: var(--bg-surface); border-color: var(--border-subtle);"
                    >
                        <svg viewBox="0 0 1000 460" class="block h-56 w-full sm:h-64" role="img" aria-label="World photo map">
                            <!-- Graticule grid -->
                            {#each [90, 180, 270, 360] as y}
                                <line x1="0" y1={y} x2="1000" y2={y} stroke="var(--border-subtle)" stroke-dasharray="3 4" />
                            {/each}
                            {#each [166, 333, 500, 666, 833] as x}
                                <line x1={x} y1="0" x2={x} y2="460" stroke="var(--border-subtle)" stroke-dasharray="3 4" />
                            {/each}

                            <!-- Stylized offline vector landmass silhouettes -->
                            <g fill="var(--border-default)" opacity="0.55">
                                <!-- North America -->
                                <path d="M90,85 L175,62 L268,78 L295,126 L248,178 L215,212 L174,195 L138,162 L104,132 Z" />
                                <!-- South America -->
                                <path d="M235,232 L286,245 L322,300 L294,390 L256,418 L242,340 L224,274 Z" />
                                <!-- Europe -->
                                <path d="M446,74 L530,66 L562,102 L538,142 L478,148 L442,120 Z" />
                                <!-- Africa -->
                                <path d="M452,164 L548,162 L584,228 L556,348 L508,378 L472,302 L440,224 Z" />
                                <!-- Asia -->
                                <path d="M558,72 L746,64 L858,104 L832,188 L758,228 L664,218 L592,172 L560,126 Z" />
                                <!-- Australia -->
                                <path d="M776,304 L868,298 L888,358 L830,382 L772,352 Z" />
                            </g>

                            <!-- Clustered Photo Pins (zero overlapping text; hover reveals region details) -->
                            {#each geoClusters as c (c.id)}
                                {@const active = hoveredClusterId === c.id}
                                <g
                                    class="cursor-pointer"
                                    role="button"
                                    tabindex="0"
                                    aria-label={`Open ${c.label} (${c.photoIds.length} photos)`}
                                    on:mouseenter={() => (hoveredClusterId = c.id)}
                                    on:mouseleave={() => (hoveredClusterId = null)}
                                    on:focus={() => (hoveredClusterId = c.id)}
                                    on:blur={() => (hoveredClusterId = null)}
                                    on:click={() => openPhotoById(c.coverPhoto.id)}
                                    on:keydown={(e) => e.key === 'Enter' && openPhotoById(c.coverPhoto.id)}
                                >
                                    <title>{c.label} ({c.photoIds.length})</title>
                                    <circle cx={c.x} cy={c.y * 0.92} r={active ? 18 : 13} fill="var(--accent)" opacity={active ? 0.3 : 0.18} />
                                    <circle cx={c.x} cy={c.y * 0.92} r={active ? 9 : 7.5} fill="var(--accent)" stroke="var(--bg-elevated)" stroke-width="2" />
                                    {#if c.photoIds.length > 1 || active}
                                        <text
                                            x={c.x}
                                            y={c.y * 0.92 + 3.2}
                                            text-anchor="middle"
                                            fill="var(--accent-on)"
                                            font-size="9"
                                            font-family="JetBrains Mono, monospace"
                                            font-weight="700"
                                        >
                                            {c.photoIds.length}
                                        </text>
                                    {/if}
                                </g>
                            {/each}
                        </svg>
                    </div>
                </section>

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
                                    class="font-mono-tech text-[11px] hover:underline tabular-nums"
                                    style="color: var(--accent-text);"
                                    on:click={() => filterByMonth(d.month_key)}
                                >
                                    {d.month_key} ({d.count})
                                </button>
                            {/each}
                        </div>
                    </div>
                    <div
                        class="rounded-xl border p-3"
                        style="background: var(--bg-surface); border-color: var(--border-subtle);"
                    >
                        <canvas bind:this={chartCanvas} class="h-36 w-full" />
                    </div>
                </section>

                <!-- Field Locations Grid -->
                {#if locations.length > 0}
                    <section>
                        <div class="mb-3 flex items-center gap-1.5 font-mono-tech text-[11px] uppercase tracking-[0.14em]" style="color: var(--text-tertiary);">
                            <MapPin size={12} /> Field Coordinates
                        </div>
                        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                            {#each locations as pin (pin.id)}
                                <button
                                    type="button"
                                    class="flex items-center gap-3 rounded-xl border p-2.5 text-left transition-colors hover:opacity-90"
                                    style="background: var(--bg-surface); border-color: var(--border-subtle);"
                                    on:click={() => openPhotoById(pin.id)}
                                >
                                    <img src={convertFileSource(pin.path)} alt={pin.title || pin.filename} class="h-11 w-14 shrink-0 rounded-lg object-cover" />
                                    <div class="min-w-0">
                                        <p class="truncate text-xs font-medium">{pin.title || pin.filename}</p>
                                        <p class="truncate text-[11px]" style="color: var(--text-secondary);">
                                            {pin.location || 'Field Location'}
                                        </p>
                                        <p class="font-mono-tech text-[10px] tabular-nums" style="color: var(--text-tertiary);">
                                            {pin.lat.toFixed(2)}°, {pin.lon.toFixed(2)}°
                                        </p>
                                    </div>
                                </button>
                            {/each}
                        </div>
                    </section>
                {/if}

            {:else if activeTab === 'gear'}
                <!-- Personal Gear & Archive Analytics -->
                <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                    <div class="rounded-xl border p-3.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <div class="font-mono-tech text-[10px] uppercase tracking-wider" style="color: var(--text-tertiary);">Total Frames</div>
                        <div class="mt-1 font-display text-2xl font-medium tabular-nums">{analytics.totalPhotos}</div>
                    </div>
                    <div class="rounded-xl border p-3.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <div class="font-mono-tech text-[10px] uppercase tracking-wider" style="color: var(--text-tertiary);">Developed</div>
                        <div class="mt-1 font-display text-2xl font-medium tabular-nums">{analytics.editedCount}</div>
                    </div>
                    <div class="rounded-xl border p-3.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <div class="font-mono-tech text-[10px] uppercase tracking-wider" style="color: var(--text-tertiary);">Mapped Regions</div>
                        <div class="mt-1 font-display text-2xl font-medium tabular-nums">{geoClusters.length}</div>
                    </div>
                    <div class="rounded-xl border p-3.5" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <div class="font-mono-tech text-[10px] uppercase tracking-wider" style="color: var(--text-tertiary);">Archive Size</div>
                        <div class="mt-1 font-display text-2xl font-medium tabular-nums">{analytics.totalMegabytes} MB</div>
                    </div>
                </div>

                <div class="grid grid-cols-1 gap-4 md:grid-cols-3">
                    <!-- Camera Bodies -->
                    <section class="rounded-xl border p-4 space-y-3" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <h3 class="font-mono-tech text-[11px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">Camera Bodies</h3>
                        {#each analytics.cameras as item (item.label)}
                            <div class="space-y-1">
                                <div class="flex items-center justify-between text-xs">
                                    <span class="truncate font-medium">{item.label}</span>
                                    <span class="font-mono-tech text-[11px] tabular-nums" style="color: var(--text-secondary);">{item.count} ({item.share}%)</span>
                                </div>
                                <div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-elevated);">
                                    <div class="h-full rounded-full" style="width: {item.share}%; background: var(--accent);"></div>
                                </div>
                            </div>
                        {/each}
                    </section>

                    <!-- Focal Length Distribution -->
                    <section class="rounded-xl border p-4 space-y-3" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <h3 class="font-mono-tech text-[11px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">Focal Lengths</h3>
                        {#each analytics.focalBuckets as item (item.label)}
                            <div class="space-y-1">
                                <div class="flex items-center justify-between text-xs">
                                    <span class="truncate font-medium">{item.label}</span>
                                    <span class="font-mono-tech text-[11px] tabular-nums" style="color: var(--text-secondary);">{item.count} ({item.share}%)</span>
                                </div>
                                <div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-elevated);">
                                    <div class="h-full rounded-full" style="width: {item.share}%; background: var(--accent);"></div>
                                </div>
                            </div>
                        {/each}
                    </section>

                    <!-- Apertures -->
                    <section class="rounded-xl border p-4 space-y-3" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                        <h3 class="font-mono-tech text-[11px] uppercase tracking-[0.12em]" style="color: var(--text-tertiary);">Apertures</h3>
                        {#each analytics.apertures as item (item.label)}
                            <div class="space-y-1">
                                <div class="flex items-center justify-between text-xs">
                                    <span class="truncate font-medium">{item.label}</span>
                                    <span class="font-mono-tech text-[11px] tabular-nums" style="color: var(--text-secondary);">{item.count} ({item.share}%)</span>
                                </div>
                                <div class="h-1.5 overflow-hidden rounded-full" style="background: var(--bg-elevated);">
                                    <div class="h-full rounded-full" style="width: {item.share}%; background: var(--accent);"></div>
                                </div>
                            </div>
                        {/each}
                    </section>
                </div>

            {:else}
                <!-- Smart Albums Live Rule Manager -->
                <section class="rounded-xl border p-4 space-y-3" style="background: var(--bg-surface); border-color: var(--border-subtle);">
                    <h3 class="text-xs font-semibold">Create Live Smart Album</h3>
                    <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-4">
                        <input
                            type="text"
                            bind:value={newAlbumName}
                            placeholder="Album name (e.g. 5★ Leica Prints)"
                            class="rounded-xl border px-3 py-2 text-xs outline-none sm:col-span-2"
                            style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                        />
                        <select
                            bind:value={newMinRating}
                            class="rounded-xl border px-2.5 py-2 text-xs outline-none"
                            style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                        >
                            <option value={0}>Any Rating</option>
                            <option value={3}>3★ and above</option>
                            <option value={4}>4★ and above</option>
                            <option value={5}>5★ Only</option>
                        </select>
                        <select
                            bind:value={newOrientation}
                            class="rounded-xl border px-2.5 py-2 text-xs outline-none"
                            style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                        >
                            <option value="all">All Orientations</option>
                            <option value="landscape">Landscape</option>
                            <option value="portrait">Portrait</option>
                        </select>
                    </div>
                    <div class="flex flex-wrap items-center justify-between gap-2">
                        <div class="flex flex-wrap items-center gap-3">
                            <input
                                type="text"
                                bind:value={newCameraFilter}
                                placeholder="Camera contains (optional)"
                                class="rounded-xl border px-3 py-1.5 text-xs outline-none"
                                style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-primary);"
                            />
                            <label class="flex items-center gap-1.5 text-xs cursor-pointer" style="color: var(--text-secondary);">
                                <input type="checkbox" bind:checked={newEditedOnly} />
                                Developed Only
                            </label>
                        </div>
                        <button
                            type="button"
                            class="flex items-center gap-1 rounded-full px-4 py-1.5 text-xs font-semibold"
                            style="background: var(--accent); color: var(--accent-on);"
                            on:click={handleCreateSmartAlbum}
                        >
                            <Plus size={13} /> Save Smart Album
                        </button>
                    </div>
                </section>

                <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                    {#each allSmartAlbums as sa (sa.id)}
                        {@const matches = evaluateSmartAlbum($photos, sa, evalMetaMap)}
                        <div
                            class="flex items-center justify-between gap-3 rounded-xl border p-3.5"
                            style="background: var(--bg-surface); border-color: var(--border-subtle);"
                        >
                            <div class="min-w-0">
                                <div class="text-sm font-medium truncate">{sa.name}</div>
                                <div class="text-xs truncate" style="color: var(--text-secondary);">{sa.description}</div>
                            </div>
                            <div class="flex items-center gap-2 shrink-0">
                                <span class="font-mono-tech text-xs tabular-nums" style="color: var(--accent-text);">
                                    {matches.length} frames
                                </span>
                                {#if !sa.builtIn}
                                    <button
                                        type="button"
                                        class="rounded-md p-1 opacity-60 hover:opacity-100"
                                        style="color: var(--text-tertiary);"
                                        aria-label={`Delete smart album ${sa.name}`}
                                        on:click={() => deleteCustomSmartAlbum(sa.id)}
                                    >
                                        <Trash2 size={13} />
                                    </button>
                                {/if}
                            </div>
                        </div>
                    {/each}
                </div>
            {/if}
        </div>
    </div>
</div>
