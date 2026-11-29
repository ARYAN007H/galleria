// ── Editorial Storyboard & Wall Layout Engine ──
// Pure slot layout geometry & HiDPI Canvas compositor for Diptychs, Triptychs,
// Editorial Zine Spreads, and Analog Contact Sheets.

export type StoryboardTemplateId =
    | 'diptych-h'
    | 'diptych-v'
    | 'triptych-classic'
    | 'triptych-hero'
    | 'zine-spread'
    | 'contact-sheet-4x3';

export interface StoryboardSlot {
    index: number;
    x: number;
    y: number;
    width: number;
    height: number;
    frameLabel?: string;
}

export interface StoryboardConfig {
    template: StoryboardTemplateId;
    title: string;
    subtitle: string;
    paperColor: string;
    inkColor: string;
    gapPct: number;     // 0..8
    marginPct: number;  // 2..14
    showHeader: boolean;
    showFrameNumbers: boolean;
}

export interface StoryboardTemplateMeta {
    id: StoryboardTemplateId;
    name: string;
    slotCount: number;
    aspectRatio: number;
    description: string;
}

export const STORYBOARD_TEMPLATES: StoryboardTemplateMeta[] = [
    {
        id: 'diptych-h',
        name: 'Horizontal Diptych',
        slotCount: 2,
        aspectRatio: 16 / 10,
        description: 'Paired side-by-side conversation across two frames',
    },
    {
        id: 'diptych-v',
        name: 'Vertical Diptych',
        slotCount: 2,
        aspectRatio: 4 / 5,
        description: 'Stacked cinematic frames ideal for editorial stories',
    },
    {
        id: 'triptych-classic',
        name: 'Gallery Triptych',
        slotCount: 3,
        aspectRatio: 18 / 9,
        description: 'Three balanced archival panels on museum paper',
    },
    {
        id: 'triptych-hero',
        name: 'Asymmetric Hero Triptych',
        slotCount: 3,
        aspectRatio: 16 / 10,
        description: 'Commanding lead photograph paired with two detail studies',
    },
    {
        id: 'zine-spread',
        name: 'Editorial Zine Spread',
        slotCount: 3,
        aspectRatio: 16 / 10,
        description: 'Left-page typography colophon with right-page photo essay',
    },
    {
        id: 'contact-sheet-4x3',
        name: 'Analog Contact Sheet',
        slotCount: 12,
        aspectRatio: 4 / 3.3,
        description: 'Darkroom 12-frame proof sheet with numbered sprockets',
    },
];

export const defaultStoryboardConfig: StoryboardConfig = {
    template: 'triptych-hero',
    title: 'Autumn Monograph',
    subtitle: 'Series IV · Archival Pigment Prints',
    paperColor: '#F5F1E9',
    inkColor: '#18181B',
    gapPct: 2.2,
    marginPct: 6.5,
    showHeader: true,
    showFrameNumbers: true,
};

/**
 * Computes exact pixel slot rectangles for any storyboard template at any canvas size.
 */
export function computeStoryboardSlots(
    config: StoryboardConfig,
    canvasW = 1920,
): { canvasW: number; canvasH: number; headerHeight: number; slots: StoryboardSlot[] } {
    const meta = STORYBOARD_TEMPLATES.find((t) => t.id === config.template) ?? STORYBOARD_TEMPLATES[0];
    const canvasH = Math.round(canvasW / meta.aspectRatio);
    const margin = Math.round(Math.min(canvasW, canvasH) * (config.marginPct / 100));
    const gap = Math.round(Math.min(canvasW, canvasH) * (config.gapPct / 100));
    const headerHeight = config.showHeader && config.template !== 'zine-spread' ? Math.round(canvasH * 0.11) : 0;

    const areaX = margin;
    const areaY = margin + headerHeight;
    const areaW = Math.max(100, canvasW - margin * 2);
    const areaH = Math.max(100, canvasH - margin * 2 - headerHeight);

    const slots: StoryboardSlot[] = [];

    switch (config.template) {
        case 'diptych-h': {
            const w = Math.floor((areaW - gap) / 2);
            slots.push({ index: 0, x: areaX, y: areaY, width: w, height: areaH, frameLabel: '01' });
            slots.push({ index: 1, x: areaX + w + gap, y: areaY, width: areaW - w - gap, height: areaH, frameLabel: '02' });
            break;
        }
        case 'diptych-v': {
            const h = Math.floor((areaH - gap) / 2);
            slots.push({ index: 0, x: areaX, y: areaY, width: areaW, height: h, frameLabel: '01' });
            slots.push({ index: 1, x: areaX, y: areaY + h + gap, width: areaW, height: areaH - h - gap, frameLabel: '02' });
            break;
        }
        case 'triptych-classic': {
            const w = Math.floor((areaW - gap * 2) / 3);
            for (let i = 0; i < 3; i++) {
                slots.push({
                    index: i,
                    x: areaX + i * (w + gap),
                    y: areaY,
                    width: i === 2 ? areaW - 2 * (w + gap) : w,
                    height: areaH,
                    frameLabel: `0${i + 1}`,
                });
            }
            break;
        }
        case 'triptych-hero': {
            const heroW = Math.floor((areaW - gap) * 0.62);
            const sideW = areaW - heroW - gap;
            const sideH = Math.floor((areaH - gap) / 2);
            slots.push({ index: 0, x: areaX, y: areaY, width: heroW, height: areaH, frameLabel: '01' });
            slots.push({ index: 1, x: areaX + heroW + gap, y: areaY, width: sideW, height: sideH, frameLabel: '02' });
            slots.push({ index: 2, x: areaX + heroW + gap, y: areaY + sideH + gap, width: sideW, height: areaH - sideH - gap, frameLabel: '03' });
            break;
        }
        case 'zine-spread': {
            // Left half: editorial colophon + inset portrait; Right half: 2 stacked plates
            const halfW = Math.floor((areaW - gap * 2) / 2);
            const leftInsetY = Math.round(areaY + areaH * 0.36);
            const leftInsetH = areaH - Math.round(areaH * 0.36);
            slots.push({ index: 0, x: areaX, y: leftInsetY, width: halfW, height: leftInsetH, frameLabel: 'PLATE I' });

            const rightX = areaX + halfW + gap * 2;
            const topH = Math.floor((areaH - gap) * 0.58);
            slots.push({ index: 1, x: rightX, y: areaY, width: halfW, height: topH, frameLabel: 'PLATE II' });
            slots.push({ index: 2, x: rightX, y: areaY + topH + gap, width: halfW, height: areaH - topH - gap, frameLabel: 'PLATE III' });
            break;
        }
        case 'contact-sheet-4x3': {
            const cols = 4;
            const rows = 3;
            const cellW = Math.floor((areaW - gap * (cols - 1)) / cols);
            const cellH = Math.floor((areaH - gap * (rows - 1)) / rows);
            let idx = 0;
            for (let r = 0; r < rows; r++) {
                for (let c = 0; c < cols; c++) {
                    slots.push({
                        index: idx,
                        x: areaX + c * (cellW + gap),
                        y: areaY + r * (cellH + gap),
                        width: cellW,
                        height: cellH,
                        frameLabel: `${idx + 1}A`,
                    });
                    idx++;
                }
            }
            break;
        }
    }

    return { canvasW, canvasH, headerHeight, slots };
}

/** Draw an image into a slot using object-fit: cover math. */
function drawCoverImage(
    ctx: CanvasRenderingContext2D,
    img: HTMLImageElement | HTMLCanvasElement,
    x: number,
    y: number,
    w: number,
    h: number,
) {
    const iw = img instanceof HTMLImageElement ? img.naturalWidth : img.width;
    const ih = img instanceof HTMLImageElement ? img.naturalHeight : img.height;
    if (!iw || !ih) return;
    const slotRatio = w / h;
    const imgRatio = iw / ih;
    let sx = 0, sy = 0, sw = iw, sh = ih;
    if (imgRatio > slotRatio) {
        sw = ih * slotRatio;
        sx = (iw - sw) / 2;
    } else {
        sh = iw / slotRatio;
        sy = (ih - sh) / 2;
    }
    ctx.drawImage(img, sx, sy, sw, sh, x, y, w, h);
}

export function renderStoryboardCanvas(
    canvas: HTMLCanvasElement,
    config: StoryboardConfig,
    slotImages: Array<HTMLImageElement | HTMLCanvasElement | null>,
    canvasW = 1920,
): { canvasW: number; canvasH: number; slots: StoryboardSlot[] } {
    const layout = computeStoryboardSlots(config, canvasW);
    canvas.width = layout.canvasW;
    canvas.height = layout.canvasH;
    const ctx = canvas.getContext('2d');
    if (!ctx) return { canvasW: layout.canvasW, canvasH: layout.canvasH, slots: layout.slots };

    const isContact = config.template === 'contact-sheet-4x3';
    ctx.fillStyle = isContact ? '#111215' : config.paperColor;
    ctx.fillRect(0, 0, layout.canvasW, layout.canvasH);

    const ink = isContact ? '#E3B05C' : config.inkColor;
    const margin = Math.round(Math.min(layout.canvasW, layout.canvasH) * (config.marginPct / 100));
    const scale = layout.canvasW / 1920;

    // Header typography
    ctx.save();
    ctx.fillStyle = ink;
    if (config.template === 'zine-spread') {
        ctx.font = `400 ${Math.round(52 * scale)}px "Fraunces", Georgia, serif`;
        ctx.fillText(config.title || 'Editorial Monograph', margin, margin + Math.round(64 * scale));
        ctx.globalAlpha = 0.62;
        ctx.font = `400 ${Math.round(18 * scale)}px "JetBrains Mono", monospace`;
        ctx.fillText(config.subtitle || 'Curated Portfolio Spread', margin, margin + Math.round(108 * scale));
        // Subtle editorial center fold shadow
        const cx = layout.canvasW / 2;
        const grad = ctx.createLinearGradient(cx - 24 * scale, 0, cx + 24 * scale, 0);
        grad.addColorStop(0, 'rgba(0,0,0,0)');
        grad.addColorStop(0.5, 'rgba(0,0,0,0.08)');
        grad.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.globalAlpha = 1;
        ctx.fillStyle = grad;
        ctx.fillRect(cx - 24 * scale, 0, 48 * scale, layout.canvasH);
    } else if (config.showHeader) {
        ctx.font = `400 ${Math.round(42 * scale)}px "Fraunces", Georgia, serif`;
        ctx.fillText(config.title || 'Untitled Series', margin, margin + Math.round(42 * scale));
        ctx.globalAlpha = 0.58;
        ctx.font = `400 ${Math.round(16 * scale)}px "JetBrains Mono", monospace`;
        ctx.textAlign = 'right';
        ctx.fillText(config.subtitle || 'GALLERIA ARCHIVE', layout.canvasW - margin, margin + Math.round(38 * scale));
    }
    ctx.restore();

    // Render photo slots
    for (const slot of layout.slots) {
        const img = slotImages[slot.index] ?? null;
        if (img) {
            drawCoverImage(ctx, img, slot.x, slot.y, slot.width, slot.height);
        } else {
            ctx.save();
            ctx.fillStyle = isContact ? '#1C1D22' : 'rgba(0,0,0,0.06)';
            ctx.fillRect(slot.x, slot.y, slot.width, slot.height);
            ctx.fillStyle = ink;
            ctx.globalAlpha = 0.35;
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.font = `500 ${Math.round(18 * scale)}px "JetBrains Mono", monospace`;
            ctx.fillText(`SLOT ${slot.frameLabel ?? slot.index + 1}`, slot.x + slot.width / 2, slot.y + slot.height / 2);
            ctx.restore();
        }

        // Subtle archival border
        ctx.save();
        ctx.strokeStyle = ink;
        ctx.globalAlpha = isContact ? 0.25 : 0.12;
        ctx.lineWidth = Math.max(1, scale);
        ctx.strokeRect(slot.x, slot.y, slot.width, slot.height);
        ctx.restore();

        if (config.showFrameNumbers && slot.frameLabel) {
            ctx.save();
            ctx.fillStyle = ink;
            ctx.globalAlpha = isContact ? 0.78 : 0.45;
            ctx.font = `500 ${Math.round(13 * scale)}px "JetBrains Mono", monospace`;
            ctx.fillText(slot.frameLabel, slot.x + 2, slot.y + slot.height + Math.round(18 * scale));
            ctx.restore();
        }
    }

    return { canvasW: layout.canvasW, canvasH: layout.canvasH, slots: layout.slots };
}
