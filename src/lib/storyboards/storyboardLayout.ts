// ── Editorial Storyboard & Wall Layout Engine ──
// Pure slot layout geometry & HiDPI Canvas compositor for Diptychs, Triptychs,
// Editorial Zine Spreads, and Analog Contact Sheets.

export type StoryboardTemplateId =
    | 'diptych-h'
    | 'diptych-v'
    | 'triptych-classic'
    | 'triptych-hero'
    | 'zine-spread'
    | 'carousel-4x5'
    | 'contact-sheet-4x3';

export interface StoryboardSlot {
    index: number;
    x: number;
    y: number;
    width: number;
    height: number;
    frameLabel?: string;
}

export interface SlotTransform {
    /** Normalized horizontal crop pan (-1..1, 0 = centered) */
    panX: number;
    /** Normalized vertical crop pan (-1..1, 0 = centered) */
    panY: number;
    /** Zoom factor (1..2.5) */
    zoom: number;
}

export const defaultSlotTransform: SlotTransform = { panX: 0, panY: 0, zoom: 1 };

export interface StoryboardConfig {
    template: StoryboardTemplateId;
    title: string;
    subtitle: string;
    paperColor: string;
    inkColor: string;
    gapPct: number;     // 0..8
    marginPct: number;  // 2..14
    cornerRadius?: number; // 0..32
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
        id: 'carousel-4x5',
        name: '3-Slide 4:5 Carousel',
        slotCount: 3,
        aspectRatio: (4 * 3) / 5,
        description: 'Seamless 3-slide Instagram 4:5 panoramic spread with slide export',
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
    cornerRadius: 0,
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
        case 'carousel-4x5': {
            // 3 seamless 4:5 panels spanning 12:5 total canvas (panoramic hero across slide 1-2 + accent plate 3)
            const slideW = Math.floor(canvasW / 3);
            const innerMargin = Math.round(Math.min(slideW, canvasH) * (config.marginPct / 100));
            const topY = innerMargin + headerHeight;
            const availH = Math.max(80, canvasH - topY - innerMargin);
            const w0 = Math.round(slideW * 1.42 - innerMargin - gap / 2);
            const w1 = Math.round(slideW * 0.76 - gap);
            const w2 = canvasW - innerMargin * 2 - w0 - w1 - gap * 2;
            slots.push({ index: 0, x: innerMargin, y: topY, width: w0, height: availH, frameLabel: 'SLIDE 1-2' });
            slots.push({ index: 1, x: innerMargin + w0 + gap, y: topY + Math.round(availH * 0.08), width: w1, height: Math.round(availH * 0.84), frameLabel: 'SLIDE 2' });
            slots.push({ index: 2, x: innerMargin + w0 + w1 + gap * 2, y: topY, width: Math.max(80, w2), height: availH, frameLabel: 'SLIDE 3' });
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

/** Pure source crop rectangle calculation with per-slot pan & zoom focal framing. */
export function computeSlotCropRect(
    iw: number,
    ih: number,
    slotW: number,
    slotH: number,
    transform: SlotTransform = defaultSlotTransform,
): { sx: number; sy: number; sw: number; sh: number } {
    const slotRatio = slotW / Math.max(1, slotH);
    const imgRatio = iw / Math.max(1, ih);
    const zoom = Math.max(1, Math.min(2.5, transform.zoom || 1));

    let baseSw = iw;
    let baseSh = ih;
    if (imgRatio > slotRatio) {
        baseSw = ih * slotRatio;
    } else {
        baseSh = iw / slotRatio;
    }

    const sw = baseSw / zoom;
    const sh = baseSh / zoom;
    const maxOffsetX = Math.max(0, (iw - sw) / 2);
    const maxOffsetY = Math.max(0, (ih - sh) / 2);
    const panX = Math.max(-1, Math.min(1, transform.panX || 0));
    const panY = Math.max(-1, Math.min(1, transform.panY || 0));

    const sx = (iw - sw) / 2 - panX * maxOffsetX;
    const sy = (ih - sh) / 2 - panY * maxOffsetY;
    return { sx, sy, sw, sh };
}

/** Draw an image into a slot using object-fit: cover math + focal pan/zoom. */
function drawCoverImage(
    ctx: CanvasRenderingContext2D,
    img: HTMLImageElement | HTMLCanvasElement,
    x: number,
    y: number,
    w: number,
    h: number,
    transform?: SlotTransform,
) {
    const iw = img instanceof HTMLImageElement ? img.naturalWidth : img.width;
    const ih = img instanceof HTMLImageElement ? img.naturalHeight : img.height;
    if (!iw || !ih) return;
    const { sx, sy, sw, sh } = computeSlotCropRect(iw, ih, w, h, transform);
    ctx.drawImage(img, sx, sy, sw, sh, x, y, w, h);
}

export function renderStoryboardCanvas(
    canvas: HTMLCanvasElement,
    config: StoryboardConfig,
    slotImages: Array<HTMLImageElement | HTMLCanvasElement | null>,
    canvasW = 1920,
    slotTransforms?: Record<number, SlotTransform>,
    showCarouselGuides = false,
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
    const cornerR = Math.max(0, Math.min(32, config.cornerRadius ?? 0)) * scale;
    for (const slot of layout.slots) {
        const img = slotImages[slot.index] ?? null;
        if (img) {
            if (cornerR > 0) {
                ctx.save();
                ctx.beginPath();
                ctx.roundRect(slot.x, slot.y, slot.width, slot.height, cornerR);
                ctx.clip();
                drawCoverImage(ctx, img, slot.x, slot.y, slot.width, slot.height, slotTransforms?.[slot.index]);
                ctx.restore();
            } else {
                drawCoverImage(ctx, img, slot.x, slot.y, slot.width, slot.height, slotTransforms?.[slot.index]);
            }
        } else {
            ctx.save();
            ctx.fillStyle = isContact ? '#1C1D22' : 'rgba(0,0,0,0.06)';
            if (cornerR > 0) {
                ctx.beginPath();
                ctx.roundRect(slot.x, slot.y, slot.width, slot.height, cornerR);
                ctx.fill();
            } else {
                ctx.fillRect(slot.x, slot.y, slot.width, slot.height);
            }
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
        if (cornerR > 0) {
            ctx.beginPath();
            ctx.roundRect(slot.x, slot.y, slot.width, slot.height, cornerR);
            ctx.stroke();
        } else {
            ctx.strokeRect(slot.x, slot.y, slot.width, slot.height);
        }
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

    // Subtle preview-only 4:5 slide cut lines for the 3-Slide Carousel
    if (showCarouselGuides && config.template === 'carousel-4x5') {
        ctx.save();
        ctx.strokeStyle = 'rgba(10, 102, 255, 0.55)';
        ctx.lineWidth = Math.max(1.5, 2 * scale);
        ctx.setLineDash([8 * scale, 6 * scale]);
        for (let s = 1; s <= 2; s++) {
            const cutX = Math.round((layout.canvasW * s) / 3);
            ctx.beginPath();
            ctx.moveTo(cutX, 0);
            ctx.lineTo(cutX, layout.canvasH);
            ctx.stroke();
        }
        ctx.restore();
    }

    return { canvasW: layout.canvasW, canvasH: layout.canvasH, slots: layout.slots };
}

/**
 * Slices a rendered 3-Slide 4:5 Carousel master canvas into 3 exact 4:5 slide canvases.
 */
export function sliceCarouselSlides(masterCanvas: HTMLCanvasElement, slideCount = 3): HTMLCanvasElement[] {
    const slideW = Math.floor(masterCanvas.width / slideCount);
    const slideH = masterCanvas.height;
    const slides: HTMLCanvasElement[] = [];
    for (let i = 0; i < slideCount; i++) {
        const c = document.createElement('canvas');
        c.width = slideW;
        c.height = slideH;
        const ctx = c.getContext('2d');
        ctx?.drawImage(masterCanvas, i * slideW, 0, slideW, slideH, 0, 0, slideW, slideH);
        slides.push(c);
    }
    return slides;
}

