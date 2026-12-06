// ── Global Background Batch Export Queue ──
// Manages pausable, resumable, cancelable multi-photo exports (JPEG / PNG / 16-bit TIFF / XMP).

import { writable, get } from 'svelte/store';
import type { ExportColorSpace, ExportFileFormat } from '../editing/exportFormats';

export type ExportJobStatus = 'queued' | 'running' | 'done' | 'cancelled' | 'error';

export interface ExportQueueJob {
    id: string;
    photoId: number;
    filename: string;
    format: ExportFileFormat;
    colorSpace: ExportColorSpace;
    writeXmp: boolean;
    status: ExportJobStatus;
    progress: number; // 0..100
    error?: string;
    execute: () => Promise<void>;
}

export interface ExportQueueState {
    jobs: ExportQueueJob[];
    paused: boolean;
    activeJobId: string | null;
}

export const exportQueue = writable<ExportQueueState>({
    jobs: [],
    paused: false,
    activeJobId: null,
});

let workerRunning = false;

async function drainQueue(): Promise<void> {
    if (workerRunning) return;
    workerRunning = true;

    try {
        while (true) {
            const state = get(exportQueue);
            if (state.paused) break;

            const next = state.jobs.find((j) => j.status === 'queued');
            if (!next) break;

            exportQueue.update((s) => ({
                ...s,
                activeJobId: next.id,
                jobs: s.jobs.map((j) =>
                    j.id === next.id ? { ...j, status: 'running', progress: 20 } : j
                ),
            }));

            try {
                // Re-check status in case cancelled between ticks
                const latest = get(exportQueue).jobs.find((j) => j.id === next.id);
                if (!latest || latest.status === 'cancelled') continue;
                await next.execute();
                exportQueue.update((s) => ({
                    ...s,
                    activeJobId: null,
                    jobs: s.jobs.map((j) =>
                        j.id === next.id && j.status !== 'cancelled'
                            ? { ...j, status: 'done', progress: 100 }
                            : j
                    ),
                }));
            } catch (err) {
                exportQueue.update((s) => ({
                    ...s,
                    activeJobId: null,
                    jobs: s.jobs.map((j) =>
                        j.id === next.id && j.status !== 'cancelled'
                            ? {
                                  ...j,
                                  status: 'error',
                                  error: err instanceof Error ? err.message : 'Export failed',
                              }
                            : j
                    ),
                }));
            }

            // Yield briefly so the UI stays locked at 120fps between batch items
            await new Promise((r) => setTimeout(r, 40));
        }
    } finally {
        workerRunning = false;
    }
}

export function enqueueExportJobs(
    items: Array<Omit<ExportQueueJob, 'id' | 'status' | 'progress'>>
): void {
    const now = Date.now().toString(36);
    const created: ExportQueueJob[] = items.map((item, idx) => ({
        ...item,
        id: `exp-${now}-${idx}-${item.photoId}`,
        status: 'queued',
        progress: 0,
    }));

    exportQueue.update((s) => ({
        ...s,
        jobs: [...s.jobs, ...created],
    }));

    void drainQueue();
}

export function togglePauseExportQueue(): void {
    let shouldResume = false;
    exportQueue.update((s) => {
        shouldResume = s.paused;
        return { ...s, paused: !s.paused };
    });
    if (shouldResume) {
        void drainQueue();
    }
}

export function cancelExportJob(id: string): void {
    exportQueue.update((s) => ({
        ...s,
        jobs: s.jobs.map((j) =>
            j.id === id && (j.status === 'queued' || j.status === 'running')
                ? { ...j, status: 'cancelled' }
                : j
        ),
    }));
}

export function clearFinishedExportJobs(): void {
    exportQueue.update((s) => ({
        ...s,
        jobs: s.jobs.filter((j) => j.status === 'queued' || j.status === 'running'),
    }));
}
