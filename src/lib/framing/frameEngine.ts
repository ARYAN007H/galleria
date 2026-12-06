// ── Print & Frame Atelier Engine ──
// Pure layout math, EXIF metadata formatting, watermark snap geometry, and
// HiDPI Canvas rendering for camera frames & multi-layer custom watermarks.

export type FrameTemplateId =
    | 'none'
    | 'leica-minimal'
    | 'fuji-recipe'
    | 'hasselblad-pro'
    | 'polaroid-sx70'
    | 'museum-mat'
    | 'film-strip-35mm'
    | 'gallery-shadow';

export type FrameAspectPreset = 'original' | '4:5' | '1:1' | '3:2' | '16:9';

export interface FrameExifMeta {
    camera: string;
    lens: string;
    focalLength: string;
    aperture: string;
    shutter: string;
    iso: string;
    dateTaken: string;
    location: string;
    title: string;
    filmStock?: string;
}

export interface WatermarkLayer {
    id: string;
    kind: 'text' | 'signature' | 'logo';
    text: string;
    logoDataUrl?: string;
    x: number; // normalized 0..1
    y: number; // normalized 0..1
    scale: number; // 0.3..3.0
    opacity: number; // 0..1
    rotation: number; // -45..45 deg
    color: string;
    fontFamily: 'serif' | 'sans' | 'mono' | 'script';
    blendMode: GlobalCompositeOperation;
    visible: boolean;
}

export interface FrameRecipe {
    id: string;
    name: string;
    template: FrameTemplateId;
    aspect: FrameAspectPreset;
    paperColor: string;
    inkColor: string;
    accentColor: string;
    borderWidth: number;      // 0..100
    bottomChinExtra: number;  // 0..100
    photoCornerRadius?: number; // 0..40
    innerBorderWidth?: number;  // 0..10
    shadowStrength: number;   // 0..100
    paperGrain: number;       // 0..100
    showExif: boolean;
    showLogoMark: boolean;
    showDate: boolean;
    showCamera?: boolean;
    showLens?: boolean;
    showExposure?: boolean;
    showFilmStock?: boolean;
    showLocation?: boolean;
    customCaption: string;
    watermarks: WatermarkLayer[];
}

export interface FrameTemplateDescriptor {
    id: FrameTemplateId;
    name: string;
    subtitle: string;
    defaultPaper: string;
    defaultInk: string;
    defaultAccent: string;
    defaultBorder: number;
    defaultChin: number;
}

export const FRAME_TEMPLATES: FrameTemplateDescriptor[] = [
    {
        id: 'leica-minimal',
        name: 'Leica M Minimal',
        subtitle: 'Clean archival border · red dot emblem · EXIF bar',
        defaultPaper: '#FBF9F5',
        defaultInk: '#17171A',
        defaultAccent: '#C4382A',
        defaultBorder: 36,
        defaultChin: 52,
    },
    {
        id: 'fuji-recipe',
        name: 'Fujifilm Recipe',
        subtitle: 'Film simulation tag · exposure telemetry strip',
        defaultPaper: '#141519',
        defaultInk: '#F3EFE6',
        defaultAccent: '#C9A25B',
        defaultBorder: 30,
        defaultChin: 58,
    },
    {
        id: 'hasselblad-pro',
        name: 'Hasselblad 6×6',
        subtitle: 'Medium-format fine rule · studio typography',
        defaultPaper: '#F6F3EC',
        defaultInk: '#121214',
        defaultAccent: '#C87E36',
        defaultBorder: 44,
        defaultChin: 60,
    },
    {
        id: 'polaroid-sx70',
        name: 'Polaroid SX-70',
        subtitle: 'Classic instant chin · handwritten editorial caption',
        defaultPaper: '#F4F1EA',
        defaultInk: '#1E1D1B',
        defaultAccent: '#8C7A5B',
        defaultBorder: 34,
        defaultChin: 92,
    },
    {
        id: 'museum-mat',
        name: 'Archival Museum Mat',
        subtitle: 'Double-bevel gallery mat · curator placard',
        defaultPaper: '#EFECE5',
        defaultInk: '#1F1E1C',
        defaultAccent: '#8D8475',
        defaultBorder: 68,
        defaultChin: 44,
    },
    {
        id: 'film-strip-35mm',
        name: '35mm Film Strip',
        subtitle: 'Sprocket borders · edge frame numbers & stock code',
        defaultPaper: '#111113',
        defaultInk: '#E3B05C',
        defaultAccent: '#D97B34',
        defaultBorder: 48,
        defaultChin: 24,
    },
    {
        id: 'gallery-shadow',
        name: 'Gallery Floating Shadow',
        subtitle: 'Soft drop shadow over warm exhibition wall',
        defaultPaper: '#E9E4DB',
        defaultInk: '#262421',
        defaultAccent: '#B5894F',
        defaultBorder: 56,
        defaultChin: 36,
    },
    {
        id: 'none',
        name: 'Borderless Print',
        subtitle: 'Full-bleed image with optional custom watermarks',
        defaultPaper: '#141519',
        defaultInk: '#F3EFE6',
        defaultAccent: '#C9A25B',
        defaultBorder: 0,
        defaultChin: 0,
    },
];

export const defaultFrameRecipe: FrameRecipe = {
    id: 'default-leica',
    name: 'Leica Archival',
    template: 'leica-minimal',
    aspect: 'original',
    paperColor: '#FBF9F5',
    inkColor: '#17171A',
    accentColor: '#C4382A',
    borderWidth: 36,
    bottomChinExtra: 52,
    photoCornerRadius: 0,
    innerBorderWidth: 0,
    shadowStrength: 28,
    paperGrain: 14,
    showExif: true,
    showLogoMark: true,
    showDate: true,
    showCamera: true,
    showLens: true,
    showExposure: true,
    showFilmStock: true,
    showLocation: true,
    customCaption: '',
    watermarks: [],
};

export interface FrameLayoutBox {
    canvasW: number;
    canvasH: number;
    photoX: number;
    photoY: number;
    photoW: number;
    photoH: number;
    chinTop: number;
    chinHeight: number;
}

/**
 * Compute deterministic output canvas & inner photo placement rectangle
 * for a given source photo aspect ratio, aspect lock, and border settings.
 */
export function computeFrameLayout(
    srcW: number,
    srcH: number,
    recipe: FrameRecipe,
    targetLongEdge = 1600,
    customAspectRatio?: number,
): FrameLayoutBox {
    const safeW = Math.max(1, srcW);
    const safeH = Math.max(1, srcH);
    const srcRatio = safeW / safeH;
    const hasCustomRatio =
        typeof customAspectRatio === 'number' && Number.isFinite(customAspectRatio) && customAspectRatio > 0.1;

    if (recipe.template === 'none' && recipe.aspect === 'original' && !hasCustomRatio) {
        const scale = targetLongEdge / Math.max(safeW, safeH);
        const canvasW = Math.round(safeW * scale);
        const canvasH = Math.round(safeH * scale);
        return {
            canvasW,
            canvasH,
            photoX: 0,
            photoY: 0,
            photoW: canvasW,
            photoH: canvasH,
            chinTop: canvasH,
            chinHeight: 0,
        };
    }

    const borderFrac = (recipe.borderWidth / 100) * 0.14;
    const chinFrac = (recipe.bottomChinExtra / 100) * 0.16;

    // Determine target canvas aspect ratio
    const aspectMap: Record<Exclude<FrameAspectPreset, 'original'>, number> = {
        '4:5': 4 / 5,
        '1:1': 1,
        '3:2': 3 / 2,
        '16:9': 16 / 9,
    };

    let canvasW: number;
    let canvasH: number;

    if (recipe.aspect === 'original' && !hasCustomRatio) {
        // Wrap around the photo's natural aspect ratio
        const innerW = srcRatio >= 1 ? targetLongEdge * (1 - borderFrac * 2) : targetLongEdge * (1 - borderFrac * 2 - chinFrac) * srcRatio;
        const innerH = innerW / srcRatio;
        const pad = Math.round(Math.max(innerW, innerH) * borderFrac);
        const chin = Math.round(Math.max(innerW, innerH) * chinFrac);
        canvasW = Math.round(innerW + pad * 2);
        canvasH = Math.round(innerH + pad * 2 + chin);
        return {
            canvasW,
            canvasH,
            photoX: pad,
            photoY: pad,
            photoW: Math.round(innerW),
            photoH: Math.round(innerH),
            chinTop: pad + Math.round(innerH),
            chinHeight: pad + chin,
        };
    }

    const targetRatio = hasCustomRatio
        ? (customAspectRatio as number)
        : aspectMap[recipe.aspect as Exclude<FrameAspectPreset, 'original'>];
    if (targetRatio >= 1) {
        canvasW = targetLongEdge;
        canvasH = Math.round(targetLongEdge / targetRatio);
    } else {
        canvasH = targetLongEdge;
        canvasW = Math.round(targetLongEdge * targetRatio);
    }

    const pad = Math.round(Math.min(canvasW, canvasH) * borderFrac);
    const chin = Math.round(canvasH * chinFrac);
    const availW = Math.max(40, canvasW - pad * 2);
    const availH = Math.max(40, canvasH - pad * 2 - chin);

    let photoW = availW;
    let photoH = availW / srcRatio;
    if (photoH > availH) {
        photoH = availH;
        photoW = availH * srcRatio;
    }

    const photoX = Math.round((canvasW - photoW) / 2);
    const photoY = Math.round(pad + (availH - photoH) / 2);

    return {
        canvasW,
        canvasH,
        photoX,
        photoY,
        photoW: Math.round(photoW),
        photoH: Math.round(photoH),
        chinTop: photoY + Math.round(photoH),
        chinHeight: canvasH - (photoY + Math.round(photoH)),
    };
}

/** Formats technical camera telemetry in clean, unboxed museum/EXIF typography. */
export function formatExifTelemetryLine(meta: FrameExifMeta): string {
    const parts = [
        meta.focalLength,
        meta.aperture,
        meta.shutter,
        meta.iso ? `ISO ${meta.iso.replace(/^ISO\s*/i, '')}` : '',
    ].filter((s) => s && s.trim().length > 0);
    return parts.join('  ·  ');
}

/** Snaps watermark normalized coordinates to center or rule-of-thirds guides within tolerance. */
export function snapWatermarkPosition(
    x: number,
    y: number,
    tolerance = 0.025,
): { x: number; y: number; snappedX: boolean; snappedY: boolean } {
    const anchors = [0.08, 0.5, 0.92];
    let sx = Math.max(0.03, Math.min(0.97, x));
    let sy = Math.max(0.03, Math.min(0.97, y));
    let snappedX = false;
    let snappedY = false;

    for (const a of anchors) {
        if (Math.abs(sx - a) <= tolerance) {
            sx = a;
            snappedX = true;
            break;
        }
    }
    for (const a of anchors) {
        if (Math.abs(sy - a) <= tolerance) {
            sy = a;
            snappedY = true;
            break;
        }
    }
    return { x: sx, y: sy, snappedX, snappedY };
}

function resolveWatermarkFont(family: WatermarkLayer['fontFamily'], px: number): string {
    switch (family) {
        case 'serif':
            return `400 ${px}px "Fraunces", Georgia, serif`;
        case 'mono':
            return `500 ${px}px "JetBrains Mono", ui-monospace, monospace`;
        case 'script':
            return `italic 400 ${px}px "Fraunces", Georgia, serif`;
        case 'sans':
        default:
            return `600 ${px}px "Plus Jakarta Sans", Inter, sans-serif`;
    }
}

/**
 * Renders the complete framed artwork + EXIF typography + watermark layers to a Canvas.
 */
export function renderFramedCanvas(
    canvas: HTMLCanvasElement,
    source: HTMLImageElement | HTMLCanvasElement,
    recipe: FrameRecipe,
    exif: FrameExifMeta,
    targetLongEdge = 1600,
    loadedLogos?: Record<string, HTMLImageElement>,
    customAspectRatio?: number,
): FrameLayoutBox {
    const srcW = source instanceof HTMLImageElement ? source.naturalWidth : source.width;
    const srcH = source instanceof HTMLImageElement ? source.naturalHeight : source.height;
    const box = computeFrameLayout(srcW, srcH, recipe, targetLongEdge, customAspectRatio);

    canvas.width = box.canvasW;
    canvas.height = box.canvasH;
    const ctx = canvas.getContext('2d');
    if (!ctx) return box;

    // 1. Archival Paper Background
    ctx.fillStyle = recipe.paperColor;
    ctx.fillRect(0, 0, box.canvasW, box.canvasH);

    // Subtle paper fiber grain texture
    if (recipe.paperGrain > 0 && recipe.template !== 'none') {
        const count = Math.round((box.canvasW * box.canvasH) / 550);
        const alpha = (recipe.paperGrain / 100) * 0.045;
        ctx.fillStyle = recipe.inkColor;
        ctx.globalAlpha = alpha;
        let seed = 918273;
        for (let i = 0; i < count; i++) {
            seed = (seed * 1664525 + 1013904223) >>> 0;
            const gx = seed % box.canvasW;
            seed = (seed * 1664525 + 1013904223) >>> 0;
            const gy = seed % box.canvasH;
            ctx.fillRect(gx, gy, 1.5, 1.5);
        }
        ctx.globalAlpha = 1;
    }

    // 2. Template-specific decorative chrome BEFORE photo
    if (recipe.template === 'film-strip-35mm') {
        const holeW = Math.max(12, Math.round(box.canvasW * 0.022));
        const holeH = Math.max(18, Math.round(holeW * 1.45));
        const pitch = Math.round(holeH * 1.9);
        const leftX = Math.round(box.photoX * 0.34);
        const rightX = Math.round(box.canvasW - box.photoX * 0.34 - holeW);
        ctx.fillStyle = '#070709';
        for (let y = Math.round(pitch * 0.4); y < box.canvasH - holeH; y += pitch) {
            ctx.beginPath();
            ctx.roundRect(leftX, y, holeW, holeH, 3);
            ctx.roundRect(rightX, y, holeW, holeH, 3);
            ctx.fill();
        }
        // Subtle sprocket film stock edge markings
        ctx.save();
        ctx.fillStyle = recipe.inkColor;
        ctx.globalAlpha = 0.72;
        ctx.font = `600 ${Math.max(10, Math.round(box.canvasW * 0.011))}px "JetBrains Mono", monospace`;
        ctx.fillText(exif.filmStock || 'GALLERIA 400 · 36A', box.photoX, Math.max(18, box.photoY * 0.62));
        ctx.textAlign = 'right';
        ctx.fillText('▶ 24A', box.photoX + box.photoW, Math.max(18, box.photoY * 0.62));
        ctx.restore();
    }

    if (recipe.template === 'museum-mat') {
        // Outer subtle architectural rule
        const inset = Math.round(Math.min(box.photoX, box.photoY) * 0.45);
        ctx.save();
        ctx.strokeStyle = recipe.inkColor;
        ctx.globalAlpha = 0.14;
        ctx.lineWidth = Math.max(1, box.canvasW * 0.0012);
        ctx.strokeRect(inset, inset, box.canvasW - inset * 2, box.canvasH - inset * 2);
        ctx.restore();
    }

    // 3. Drop shadow + rounded corner clipping for photo
    const cornerR = Math.max(0, Math.min(40, recipe.photoCornerRadius ?? 0)) * (box.canvasW / 1200);
    const hasShadow = recipe.shadowStrength > 0 && recipe.template !== 'none';

    ctx.save();
    if (hasShadow) {
        const s = recipe.shadowStrength / 100;
        ctx.shadowColor = `rgba(0, 0, 0, ${(0.28 * s).toFixed(3)})`;
        ctx.shadowBlur = Math.round(box.canvasW * 0.025 * s);
        ctx.shadowOffsetY = Math.round(box.canvasW * 0.01 * s);
    }

    // Museum mat inner bevel cutout
    if (recipe.template === 'museum-mat') {
        const bevel = Math.max(4, Math.round(box.canvasW * 0.005));
        ctx.fillStyle = '#FFFFFF';
        if (cornerR > 0) {
            ctx.beginPath();
            ctx.roundRect(
                box.photoX - bevel,
                box.photoY - bevel,
                box.photoW + bevel * 2,
                box.photoH + bevel * 2,
                cornerR + bevel * 0.4,
            );
            ctx.fill();
        } else {
            ctx.fillRect(box.photoX - bevel, box.photoY - bevel, box.photoW + bevel * 2, box.photoH + bevel * 2);
        }
    }

    if (cornerR > 0) {
        if (hasShadow) {
            ctx.fillStyle = recipe.paperColor;
            ctx.beginPath();
            ctx.roundRect(box.photoX, box.photoY, box.photoW, box.photoH, cornerR);
            ctx.fill();
        }
        ctx.restore();

        ctx.save();
        ctx.beginPath();
        ctx.roundRect(box.photoX, box.photoY, box.photoW, box.photoH, cornerR);
        ctx.clip();
        ctx.drawImage(source, box.photoX, box.photoY, box.photoW, box.photoH);
        ctx.restore();
    } else {
        ctx.drawImage(source, box.photoX, box.photoY, box.photoW, box.photoH);
        ctx.restore();
    }

    // Subtle hairline or custom archival inner keyline around photograph
    const extraKeyline = Math.max(0, Math.min(10, recipe.innerBorderWidth ?? 0));
    if (recipe.template !== 'none' || extraKeyline > 0) {
        ctx.save();
        ctx.strokeStyle = recipe.inkColor;
        ctx.globalAlpha = extraKeyline > 0 ? 0.72 : (recipe.template === 'film-strip-35mm' ? 0.25 : 0.12);
        ctx.lineWidth = extraKeyline > 0
            ? Math.max(1.5, extraKeyline * (box.canvasW / 800))
            : Math.max(1, box.canvasW * 0.0009);
        if (cornerR > 0) {
            ctx.beginPath();
            ctx.roundRect(box.photoX, box.photoY, box.photoW, box.photoH, cornerR);
            ctx.stroke();
        } else {
            ctx.strokeRect(box.photoX, box.photoY, box.photoW, box.photoH);
        }
        ctx.restore();
    }

    // 4. Template-specific EXIF & Editorial Typography in the Chin
    if (recipe.template !== 'none' && box.chinHeight > 24 && (recipe.showExif || recipe.customCaption)) {
        const midY = box.chinTop + box.chinHeight * 0.52;
        const baseScale = (box.canvasW / 1200) * 1.18;
        const showCam = recipe.showCamera !== false;
        const showLens = recipe.showLens !== false;
        const showExp = recipe.showExposure !== false;
        const showStock = recipe.showFilmStock !== false;
        const showLoc = recipe.showLocation !== false;
        const telemetry = showExp ? formatExifTelemetryLine(exif) : '';
        const locDate = [showLoc ? exif.location : '', recipe.showDate ? exif.dateTaken : '']
            .filter(Boolean)
            .join(' · ');

        ctx.save();
        ctx.fillStyle = recipe.inkColor;
        ctx.textBaseline = 'middle';

        if (recipe.template === 'leica-minimal') {
            const leftX = box.photoX;
            const rightX = box.photoX + box.photoW;
            ctx.textAlign = 'left';
            const leicaHeadline = (showCam && exif.camera) || exif.title || '';
            if (leicaHeadline) {
                ctx.font = `600 ${Math.round(21 * baseScale)}px "Plus Jakarta Sans", sans-serif`;
                ctx.fillText(leicaHeadline, leftX, midY - 11 * baseScale);
            }
            const subLeft = recipe.customCaption || (showLens ? exif.lens : '') || (showStock ? exif.filmStock || '' : '');
            if (subLeft) {
                ctx.globalAlpha = 0.68;
                ctx.font = `400 ${Math.round(13.5 * baseScale)}px "JetBrains Mono", monospace`;
                ctx.fillText(subLeft, leftX, midY + 13 * baseScale);
            }

            ctx.globalAlpha = 1;
            ctx.textAlign = 'right';
            if (telemetry) {
                ctx.font = `500 ${Math.round(14.5 * baseScale)}px "JetBrains Mono", monospace`;
                ctx.fillText(telemetry, rightX, midY - 9 * baseScale);
            }
            if (locDate) {
                ctx.globalAlpha = 0.58;
                ctx.font = `400 ${Math.round(12.5 * baseScale)}px "JetBrains Mono", monospace`;
                ctx.fillText(locDate, rightX, midY + 13 * baseScale);
            }

            if (recipe.showLogoMark) {
                ctx.globalAlpha = 1;
                ctx.fillStyle = recipe.accentColor;
                const dotR = Math.max(6, Math.round(9 * baseScale));
                ctx.beginPath();
                ctx.arc(box.canvasW / 2, midY, dotR, 0, Math.PI * 2);
                ctx.fill();
            }
        } else if (recipe.template === 'fuji-recipe') {
            const leftX = box.photoX;
            const rightX = box.photoX + box.photoW;
            ctx.textAlign = 'left';
            if (showStock && exif.filmStock) {
                ctx.fillStyle = recipe.accentColor;
                ctx.font = `600 ${Math.round(13 * baseScale)}px "JetBrains Mono", monospace`;
                ctx.fillText(exif.filmStock.toUpperCase(), leftX, midY - 13 * baseScale);
            }
            const fujiHeadline = (showCam && exif.camera) || exif.title || '';
            if (fujiHeadline) {
                ctx.fillStyle = recipe.inkColor;
                ctx.font = `600 ${Math.round(19 * baseScale)}px "Plus Jakarta Sans", sans-serif`;
                ctx.fillText(fujiHeadline, leftX, midY + (showStock && exif.filmStock ? 11 : 0) * baseScale);
            }

            ctx.textAlign = 'right';
            ctx.fillStyle = recipe.inkColor;
            if (telemetry) {
                ctx.font = `500 ${Math.round(14.5 * baseScale)}px "JetBrains Mono", monospace`;
                ctx.fillText(telemetry, rightX, midY - 8 * baseScale);
            }
            const rightSub = recipe.customCaption || (showLens ? exif.lens : '') || locDate;
            if (rightSub) {
                ctx.globalAlpha = 0.68;
                ctx.font = `400 ${Math.round(13 * baseScale)}px "Plus Jakarta Sans", sans-serif`;
                ctx.fillText(rightSub, rightX, midY + 14 * baseScale);
            }
        } else if (recipe.template === 'polaroid-sx70') {
            ctx.textAlign = 'center';
            ctx.font = `italic 400 ${Math.round(30 * baseScale)}px "Fraunces", Georgia, serif`;
            const caption = recipe.customCaption || exif.title || (showLoc ? exif.location : '') || 'Untitled Study';
            ctx.fillText(caption, box.canvasW / 2, midY - 9 * baseScale);
            if (recipe.showExif) {
                const subLine = [showCam ? exif.camera : '', telemetry, showStock ? exif.filmStock : '']
                    .filter(Boolean)
                    .join(' · ');
                if (subLine) {
                    ctx.globalAlpha = 0.62;
                    ctx.font = `400 ${Math.round(13 * baseScale)}px "JetBrains Mono", monospace`;
                    ctx.fillText(subLine, box.canvasW / 2, midY + 23 * baseScale);
                }
            }
        } else if (recipe.template === 'hasselblad-pro' || recipe.template === 'museum-mat' || recipe.template === 'gallery-shadow') {
            ctx.textAlign = 'center';
            ctx.font = `500 ${Math.round(20 * baseScale)}px "Fraunces", Georgia, serif`;
            const headline = recipe.customCaption || exif.title || (showCam ? exif.camera : '');
            ctx.fillText(headline, box.canvasW / 2, midY - 11 * baseScale);

            if (recipe.showExif) {
                ctx.globalAlpha = 0.56;
                ctx.font = `400 ${Math.round(12 * baseScale)}px "JetBrains Mono", monospace`;
                const sub = [showCam ? exif.camera : '', showLens ? exif.lens : '', telemetry, locDate]
                    .filter(Boolean)
                    .join('  /  ');
                if (sub) ctx.fillText(sub, box.canvasW / 2, midY + 13 * baseScale);
            }
        } else if (recipe.template === 'film-strip-35mm') {
            ctx.textAlign = 'left';
            ctx.fillStyle = recipe.inkColor;
            ctx.globalAlpha = 0.8;
            ctx.font = `500 ${Math.round(12 * baseScale)}px "JetBrains Mono", monospace`;
            const stripLine = [showCam ? exif.camera : '', telemetry, showStock ? exif.filmStock : '']
                .filter(Boolean)
                .join(' · ');
            if (stripLine) ctx.fillText(stripLine, box.photoX, midY);
        }
        ctx.restore();
    }

    // 5. Custom Watermark Layers (Text, Signature, Uploaded PNG Logo)
    for (const wm of recipe.watermarks) {
        if (!wm.visible) continue;
        ctx.save();
        const wx = wm.x * box.canvasW;
        const wy = wm.y * box.canvasH;
        ctx.translate(wx, wy);
        ctx.rotate((wm.rotation * Math.PI) / 180);
        ctx.globalAlpha = Math.max(0, Math.min(1, wm.opacity));
        ctx.globalCompositeOperation = wm.blendMode || 'source-over';

        if (wm.kind === 'logo' && wm.logoDataUrl && loadedLogos?.[wm.id]) {
            const img = loadedLogos[wm.id];
            const targetW = Math.round(box.canvasW * 0.14 * wm.scale);
            const targetH = Math.round(targetW * (img.naturalHeight / Math.max(1, img.naturalWidth)));
            ctx.drawImage(img, -targetW / 2, -targetH / 2, targetW, targetH);
        } else {
            const fontPx = Math.max(12, Math.round(box.canvasW * 0.028 * wm.scale));
            ctx.font = resolveWatermarkFont(wm.fontFamily, fontPx);
            ctx.fillStyle = wm.color;
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.fillText(wm.text || '© Studio Galleria', 0, 0);
        }
        ctx.restore();
    }

    return box;
}
