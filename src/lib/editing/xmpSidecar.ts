// ── Standard Adobe XMP / CRS Sidecar Serializer & Parser ──
// Round-trips Lightroom / Capture One / Darktable compatible `.xmp` metadata & develop parameters.

import type { AdjustmentState } from './adjustments';

export interface XmpSidecarMetadata {
    rating?: number; // 0-5
    flag?: 'pick' | 'reject' | 'none';
    label?: string;
    keywords?: string[];
    creatorTool?: string;
}

export interface ParsedXmpSidecar {
    adjustments: Partial<AdjustmentState>;
    metadata: XmpSidecarMetadata;
}

function escapeXml(value: string): string {
    return value
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&apos;');
}

function unescapeXml(value: string): string {
    return value
        .replace(/&apos;/g, "'")
        .replace(/&quot;/g, '"')
        .replace(/&gt;/g, '>')
        .replace(/&lt;/g, '<')
        .replace(/&amp;/g, '&');
}

function fmtSigned(n: number, decimals = 0): string {
    const fixed = decimals > 0 ? n.toFixed(decimals) : String(Math.round(n));
    return n > 0 ? `+${fixed}` : fixed;
}

/**
 * Serialize Galleria AdjustmentState + culling metadata to a standard Adobe XMP sidecar XML document.
 */
export function serializeXmpSidecar(
    adj: Partial<AdjustmentState>,
    meta: XmpSidecarMetadata = {}
): string {
    const rating = Math.max(0, Math.min(5, Math.round(meta.rating ?? 0)));
    const pick = meta.flag === 'pick' ? 1 : meta.flag === 'reject' ? -1 : 0;
    const creator = escapeXml(meta.creatorTool ?? 'Galleria Expressive');
    const keywords = (meta.keywords ?? []).map((k) => k.trim()).filter(Boolean);

    const cropX = adj.cropX ?? 0;
    const cropY = adj.cropY ?? 0;
    const cropW = adj.cropWidth ?? 1;
    const cropH = adj.cropHeight ?? 1;
    const hasCrop = cropX > 0.001 || cropY > 0.001 || cropW < 0.999 || cropH < 0.999 || Math.abs(adj.cropRotation ?? 0) > 0.01;

    const attrs: string[] = [
        `xmp:Rating="${rating}"`,
        `xmp:CreatorTool="${creator}"`,
        `crs:Version="15.0"`,
        `crs:ProcessVersion="11.0"`,
        `crs:HasSettings="True"`,
        `crs:Treatment="${adj.treatment === 'bw' ? 'Black &amp; White' : 'Color'}"`,
        `crs:Temperature="${Math.round(adj.temperature ?? 6500)}"`,
        `crs:Tint="${fmtSigned(adj.tint ?? 0)}"`,
        `crs:Exposure2012="${fmtSigned(adj.exposure ?? 0, 2)}"`,
        `crs:Contrast2012="${fmtSigned(adj.contrast ?? 0)}"`,
        `crs:Highlights2012="${fmtSigned(adj.highlights ?? 0)}"`,
        `crs:Shadows2012="${fmtSigned(adj.shadows ?? 0)}"`,
        `crs:Whites2012="${fmtSigned(adj.whites ?? 0)}"`,
        `crs:Blacks2012="${fmtSigned(adj.blacks ?? 0)}"`,
        `crs:Texture="${fmtSigned(adj.texture ?? 0)}"`,
        `crs:Clarity2012="${fmtSigned(adj.clarity ?? 0)}"`,
        `crs:Dehaze="${fmtSigned(adj.dehaze ?? 0)}"`,
        `crs:Vibrance="${fmtSigned(adj.vibrance ?? 0)}"`,
        `crs:Saturation="${fmtSigned(adj.saturation ?? 0)}"`,
        `crs:Sharpness="${Math.round(adj.sharpenAmount ?? 0)}"`,
        `crs:LuminanceSmoothing="${Math.round(adj.nrLuminance ?? 0)}"`,
        `crs:ColorNoiseReduction="${Math.round(adj.nrColor ?? 0)}"`,
        `crs:PostCropVignetteAmount="${fmtSigned(adj.vignetteAmount ?? 0)}"`,
        `crs:GrainAmount="${Math.round(adj.grainAmount ?? 0)}"`,
        `crs:HasCrop="${hasCrop ? 'True' : 'False'}"`,
        `crs:CropLeft="${cropX.toFixed(6)}"`,
        `crs:CropTop="${cropY.toFixed(6)}"`,
        `crs:CropRight="${Math.min(1, cropX + cropW).toFixed(6)}"`,
        `crs:CropBottom="${Math.min(1, cropY + cropH).toFixed(6)}"`,
        `crs:CropAngle="${(adj.cropRotation ?? 0).toFixed(2)}"`,
        `galleria:Pick="${pick}"`,
    ];

    if (adj.lutId) {
        attrs.push(`galleria:LutId="${escapeXml(adj.lutId)}"`);
        attrs.push(`galleria:LutStrength="${Math.round(adj.lutStrength ?? 100)}"`);
    }

    if (meta.label) {
        attrs.push(`xmp:Label="${escapeXml(meta.label)}"`);
    }

    const keywordsBlock =
        keywords.length > 0
            ? `\n      <dc:subject>\n        <rdf:Bag>\n${keywords
                  .map((k) => `          <rdf:li>${escapeXml(k)}</rdf:li>`)
                  .join('\n')}\n        </rdf:Bag>\n      </dc:subject>`
            : '';

    return `<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Galleria Expressive XMP Core">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about=""
      xmlns:xmp="http://ns.adobe.com/xap/1.0/"
      xmlns:dc="http://purl.org/dc/elements/1.1/"
      xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
      xmlns:galleria="https://galleria.app/ns/1.0/"
      ${attrs.join('\n      ')}>${keywordsBlock}
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
`;
}

function readAttr(xml: string, attr: string): string | null {
    const escaped = attr.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const re = new RegExp(`${escaped}\\s*=\\s*"([^"]*)"`, 'i');
    const m = xml.match(re);
    return m ? unescapeXml(m[1]) : null;
}

function readNum(xml: string, attr: string): number | undefined {
    const raw = readAttr(xml, attr);
    if (raw === null) return undefined;
    const n = Number.parseFloat(raw);
    return Number.isFinite(n) ? n : undefined;
}

/**
 * Parse a standard Adobe `.xmp` sidecar XML document back into Galleria adjustments & metadata.
 */
export function parseXmpSidecar(xml: string): ParsedXmpSidecar {
    const adjustments: Partial<AdjustmentState> = {};
    const metadata: XmpSidecarMetadata = {};

    const rating = readNum(xml, 'xmp:Rating');
    if (rating !== undefined) metadata.rating = Math.max(0, Math.min(5, Math.round(rating)));

    const label = readAttr(xml, 'xmp:Label');
    if (label) metadata.label = label;

    const pick = readNum(xml, 'galleria:Pick') ?? readNum(xml, 'xmpDM:good');
    if (pick !== undefined) {
        metadata.flag = pick > 0 ? 'pick' : pick < 0 ? 'reject' : 'none';
    }

    const subjectMatch = xml.match(/<dc:subject>[\s\S]*?<\/dc:subject>/i);
    if (subjectMatch) {
        const liMatches = Array.from(subjectMatch[0].matchAll(/<rdf:li>([\s\S]*?)<\/rdf:li>/gi));
        metadata.keywords = liMatches.map((m) => unescapeXml(m[1].trim())).filter(Boolean);
    }

    const treatment = readAttr(xml, 'crs:Treatment');
    if (treatment) {
        adjustments.treatment = treatment.toLowerCase().includes('black') ? 'bw' : 'color';
    }

    const mapNum = (attr: string, key: keyof AdjustmentState) => {
        const v = readNum(xml, attr);
        if (v !== undefined) {
            (adjustments as Record<string, unknown>)[key] = v;
        }
    };

    mapNum('crs:Temperature', 'temperature');
    mapNum('crs:Tint', 'tint');
    mapNum('crs:Exposure2012', 'exposure');
    mapNum('crs:Contrast2012', 'contrast');
    mapNum('crs:Highlights2012', 'highlights');
    mapNum('crs:Shadows2012', 'shadows');
    mapNum('crs:Whites2012', 'whites');
    mapNum('crs:Blacks2012', 'blacks');
    mapNum('crs:Texture', 'texture');
    mapNum('crs:Clarity2012', 'clarity');
    mapNum('crs:Dehaze', 'dehaze');
    mapNum('crs:Vibrance', 'vibrance');
    mapNum('crs:Saturation', 'saturation');
    mapNum('crs:Sharpness', 'sharpenAmount');
    mapNum('crs:LuminanceSmoothing', 'nrLuminance');
    mapNum('crs:ColorNoiseReduction', 'nrColor');
    mapNum('crs:PostCropVignetteAmount', 'vignetteAmount');
    mapNum('crs:GrainAmount', 'grainAmount');
    mapNum('crs:CropAngle', 'cropRotation');

    const lutId = readAttr(xml, 'galleria:LutId');
    if (lutId) {
        adjustments.lutId = lutId;
    }
    const lutStrength = readNum(xml, 'galleria:LutStrength');
    if (lutStrength !== undefined) {
        adjustments.lutStrength = Math.max(0, Math.min(100, lutStrength));
    }

    const left = readNum(xml, 'crs:CropLeft');
    const top = readNum(xml, 'crs:CropTop');
    const right = readNum(xml, 'crs:CropRight');
    const bottom = readNum(xml, 'crs:CropBottom');
    if (left !== undefined && top !== undefined && right !== undefined && bottom !== undefined) {
        adjustments.cropX = Math.max(0, Math.min(1, left));
        adjustments.cropY = Math.max(0, Math.min(1, top));
        adjustments.cropWidth = Math.max(0.05, Math.min(1 - adjustments.cropX, right - left));
        adjustments.cropHeight = Math.max(0.05, Math.min(1 - adjustments.cropY, bottom - top));
    }

    return { adjustments, metadata };
}
