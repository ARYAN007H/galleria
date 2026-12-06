<script lang="ts">
    import {
        exportQueue,
        togglePauseExportQueue,
        cancelExportJob,
        clearFinishedExportJobs,
    } from '../lib/stores/exportQueue';

    let collapsed = false;

    $: jobs = $exportQueue.jobs;
    $: visible = jobs.length > 0;
    $: doneCount = jobs.filter((j) => j.status === 'done').length;
    $: activeCount = jobs.filter((j) => j.status === 'queued' || j.status === 'running').length;
    $: overallPct =
        jobs.length > 0
            ? Math.round((jobs.reduce((acc, j) => acc + (j.status === 'done' ? 100 : j.progress), 0) / (jobs.length * 100)) * 100)
            : 0;
</script>

{#if visible}
    <aside
        class="fixed bottom-20 right-5 z-[68] w-80 max-w-[calc(100vw-2rem)] rounded-2xl border shadow-2xl overflow-hidden transition-all"
        style="background: var(--bg-elevated); border-color: var(--border); color: var(--text-primary);"
        aria-label="Batch export queue"
    >
        <div
            class="px-3.5 py-2.5 flex items-center justify-between gap-2 border-b"
            style="border-color: var(--border);"
        >
            <button
                type="button"
                class="flex items-center gap-2 text-left min-w-0 flex-1"
                on:click={() => (collapsed = !collapsed)}
                aria-expanded={!collapsed}
            >
                <span class="text-xs font-semibold truncate">
                    {activeCount > 0
                        ? $exportQueue.paused
                            ? `Export Paused (${doneCount}/${jobs.length})`
                            : `Exporting ${doneCount}/${jobs.length}`
                        : `Exported ${doneCount} of ${jobs.length}`}
                </span>
                <span class="text-[11px] font-mono tabular-nums" style="color: var(--text-muted);">
                    {overallPct}%
                </span>
            </button>

            <div class="flex items-center gap-1 shrink-0">
                {#if activeCount > 0}
                    <button
                        type="button"
                        class="px-2 py-1 rounded-lg text-[11px] font-medium transition-colors"
                        style="background: var(--bg-surface); color: var(--text-primary);"
                        on:click={togglePauseExportQueue}
                        aria-label={$exportQueue.paused ? 'Resume export queue' : 'Pause export queue'}
                    >
                        {$exportQueue.paused ? 'Resume' : 'Pause'}
                    </button>
                {/if}
                <button
                    type="button"
                    class="px-2 py-1 rounded-lg text-[11px] font-medium transition-colors"
                    style="color: var(--text-muted);"
                    on:click={clearFinishedExportJobs}
                    aria-label="Clear finished exports"
                >
                    Clear
                </button>
            </div>
        </div>

        <div class="h-1 w-full" style="background: var(--bg-surface);">
            <div
                class="h-full transition-all duration-200"
                style="width: {overallPct}%; background: var(--accent);"
            ></div>
        </div>

        {#if !collapsed}
            <div class="max-h-48 overflow-y-auto divide-y" style="border-color: var(--border);">
                {#each jobs as job (job.id)}
                    <div class="px-3.5 py-2 flex items-center justify-between gap-2 text-xs">
                        <div class="min-w-0 flex-1">
                            <div class="truncate font-medium">{job.filename}</div>
                            <div class="text-[10px] font-mono uppercase tracking-wide" style="color: var(--text-muted);">
                                {job.format} · {job.colorSpace}{job.writeXmp ? ' · +XMP' : ''}
                            </div>
                        </div>
                        <div class="flex items-center gap-2 shrink-0">
                            {#if job.status === 'done'}
                                <span class="text-[11px] font-medium" style="color: var(--accent);">Done</span>
                            {:else if job.status === 'error'}
                                <span class="text-[11px] text-red-400" title={job.error}>Failed</span>
                            {:else if job.status === 'cancelled'}
                                <span class="text-[11px]" style="color: var(--text-muted);">Cancelled</span>
                            {:else}
                                <span class="text-[11px] font-mono tabular-nums" style="color: var(--text-muted);">
                                    {job.status === 'running' ? `${job.progress}%` : 'Queued'}
                                </span>
                                <button
                                    type="button"
                                    class="text-[11px] px-1.5 py-0.5 rounded hover:opacity-80"
                                    style="color: var(--text-muted);"
                                    on:click={() => cancelExportJob(job.id)}
                                    aria-label={`Cancel export for ${job.filename}`}
                                >
                                    ×
                                </button>
                            {/if}
                        </div>
                    </div>
                {/each}
            </div>
        {/if}
    </aside>
{/if}
