/**
 * Pure pixel-level Optical Bokeh & Content-Aware Masking Engine.
 *
 * Zero DOM dependencies — runs identically in browser Web/Tauri fallback and Node unit tests.
 * Resolves GitHub Issue #17 (genuine 5-shape aperture bokeh kernels) and Issue #18
 * (content-aware saliency Subject & top-connected Sky masks replacing static center ovals).
 */

export type BokehShapeKind = 'circle' | 'bubble' | 'pentagon' | 'ring' | 'catseye';

export interface SpatialMaskGrid {
  width: number;
  height: number;
  /** Normalized 0..1 mask values of length width * height */
  data: Float32Array;
}

export interface ShapeBokehOptions {
  /** 0..100 blur intensity */
  amount: number;
  /** 0..100 specular highlight bloom */
  bokehBoost: number;
  bokehShape: BokehShapeKind | string;
  /** 0..1 normalized focal point */
  focusX: number;
  focusY: number;
  /** 0..100 depth-of-field width */
  focalRange: number;
  /** When true, anchor sharp focal plane onto the content-aware saliency subject map */
  autoSubjectFocus: boolean;
  /** Show translucent focal depth map overlay */
  visualizeDepth?: boolean;
  /** Optional precomputed subject saliency grid (reused if already computed) */
  subjectMap?: SpatialMaskGrid;
}

interface TapOffset {
  dx: number;
  dy: number;
  weight: number;
}

const MASK_GRID_MAX = 96;
const BOKEH_WORK_MAX = 360;

function clamp01(v: number): number {
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

function smoothstep(edge0: number, edge1: number, x: number): number {
  if (edge1 <= edge0) return x >= edge1 ? 1 : 0;
  const t = clamp01((x - edge0) / (edge1 - edge0));
  return t * t * (3 - 2 * t);
}

/**
 * Bilinearly sample a normalized [0..1] SpatialMaskGrid at normalized coordinates (nx, ny).
 */
export function sampleMaskGrid(grid: SpatialMaskGrid, nx: number, ny: number): number {
  const gx = clamp01(nx) * (grid.width - 1);
  const gy = clamp01(ny) * (grid.height - 1);
  const x0 = Math.floor(gx);
  const y0 = Math.floor(gy);
  const x1 = Math.min(grid.width - 1, x0 + 1);
  const y1 = Math.min(grid.height - 1, y0 + 1);
  const fx = gx - x0;
  const fy = gy - y0;

  const row0 = y0 * grid.width;
  const row1 = y1 * grid.width;
  const v00 = grid.data[row0 + x0];
  const v10 = grid.data[row0 + x1];
  const v01 = grid.data[row1 + x0];
  const v11 = grid.data[row1 + x1];

  const top = v00 + (v10 - v00) * fx;
  const bot = v01 + (v11 - v01) * fx;
  return top + (bot - top) * fy;
}

/**
 * Downsample an RGBA8 buffer to a compact RGB float grid (0..1) for fast analysis.
 */
function downsampleRgb(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
  maxDim: number,
): { gw: number; gh: number; r: Float32Array; g: Float32Array; b: Float32Array; luma: Float32Array } {
  const scale = Math.min(1, maxDim / Math.max(1, width, height));
  const gw = Math.max(8, Math.round(width * scale));
  const gh = Math.max(8, Math.round(height * scale));
  const n = gw * gh;
  const r = new Float32Array(n);
  const g = new Float32Array(n);
  const b = new Float32Array(n);
  const luma = new Float32Array(n);

  const sxStep = width / gw;
  const syStep = height / gh;

  for (let y = 0; y < gh; y++) {
    const sy = Math.min(height - 1, Math.floor((y + 0.5) * syStep));
    const srcRow = sy * width;
    const dstRow = y * gw;
    for (let x = 0; x < gw; x++) {
      const sx = Math.min(width - 1, Math.floor((x + 0.5) * sxStep));
      const si = (srcRow + sx) * 4;
      const rv = rgba[si] / 255;
      const gv = rgba[si + 1] / 255;
      const bv = rgba[si + 2] / 255;
      const di = dstRow + x;
      r[di] = rv;
      g[di] = gv;
      b[di] = bv;
      luma[di] = 0.2126 * rv + 0.7152 * gv + 0.0722 * bv;
    }
  }
  return { gw, gh, r, g, b, luma };
}

/**
 * Fast separable box blur on a 2D float grid (in-place via scratch buffer).
 */
function boxBlurGrid(src: Float32Array, w: number, h: number, radius: number): Float32Array {
  if (radius <= 0) return src;
  const tmp = new Float32Array(w * h);
  const out = new Float32Array(w * h);
  const win = radius * 2 + 1;

  // Horizontal pass
  for (let y = 0; y < h; y++) {
    const row = y * w;
    let acc = 0;
    for (let k = -radius; k <= radius; k++) {
      acc += src[row + Math.max(0, Math.min(w - 1, k))];
    }
    tmp[row] = acc / win;
    for (let x = 1; x < w; x++) {
      const removeX = Math.max(0, x - radius - 1);
      const addX = Math.min(w - 1, x + radius);
      acc += src[row + addX] - src[row + removeX];
      tmp[row + x] = acc / win;
    }
  }

  // Vertical pass
  for (let x = 0; x < w; x++) {
    let acc = 0;
    for (let k = -radius; k <= radius; k++) {
      acc += tmp[Math.max(0, Math.min(h - 1, k)) * w + x];
    }
    out[x] = acc / win;
    for (let y = 1; y < h; y++) {
      const removeY = Math.max(0, y - radius - 1);
      const addY = Math.min(h - 1, y + radius);
      acc += tmp[addY * w + x] - tmp[removeY * w + x];
      out[y * w + x] = acc / win;
    }
  }
  return out;
}

/**
 * Compute Sobel edge magnitude normalized to [0..1].
 */
function computeEdgeMap(luma: Float32Array, w: number, h: number): Float32Array {
  const edge = new Float32Array(w * h);
  for (let y = 1; y < h - 1; y++) {
    const rm1 = (y - 1) * w;
    const r0 = y * w;
    const rp1 = (y + 1) * w;
    for (let x = 1; x < w - 1; x++) {
      const gx =
        -luma[rm1 + x - 1] + luma[rm1 + x + 1]
        - 2 * luma[r0 + x - 1] + 2 * luma[r0 + x + 1]
        - luma[rp1 + x - 1] + luma[rp1 + x + 1];
      const gy =
        -luma[rm1 + x - 1] - 2 * luma[rm1 + x] - luma[rm1 + x + 1]
        + luma[rp1 + x - 1] + 2 * luma[rp1 + x] + luma[rp1 + x + 1];
      edge[r0 + x] = Math.min(1, Math.hypot(gx, gy) * 0.55);
    }
  }
  return edge;
}

/**
 * Content-aware Subject Saliency Map:
 * Combines color-contrast against image border background, local spatial detail (Sobel energy
 * smoothed over object scale), and a mild composition prior so off-center sharp subjects are
 * accurately segmented instead of a hardcoded center oval.
 */
export function computeSubjectSaliencyMap(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
): SpatialMaskGrid {
  const { gw, gh, r, g, b, luma } = downsampleRgb(rgba, width, height, MASK_GRID_MAX);
  const n = gw * gh;

  // 1. Estimate background color distribution from image perimeter (top + left + right edges)
  let bgR = 0;
  let bgG = 0;
  let bgB = 0;
  let bgL = 0;
  let bgCount = 0;
  const borderBand = Math.max(1, Math.floor(Math.min(gw, gh) * 0.06));
  for (let y = 0; y < gh; y++) {
    for (let x = 0; x < gw; x++) {
      if (y < borderBand || x < borderBand || x >= gw - borderBand) {
        const i = y * gw + x;
        bgR += r[i];
        bgG += g[i];
        bgB += b[i];
        bgL += luma[i];
        bgCount++;
      }
    }
  }
  if (bgCount > 0) {
    bgR /= bgCount;
    bgG /= bgCount;
    bgB /= bgCount;
    bgL /= bgCount;
  }

  // 2. Smooth color channels slightly for region-coherent contrast
  const rSmooth = boxBlurGrid(r, gw, gh, 2);
  const gSmooth = boxBlurGrid(g, gw, gh, 2);
  const bSmooth = boxBlurGrid(b, gw, gh, 2);

  // 3. Edge/texture energy smoothed over object scale
  const edges = computeEdgeMap(luma, gw, gh);
  const edgeRadius = Math.max(2, Math.round(Math.min(gw, gh) * 0.06));
  const edgeDensity = boxBlurGrid(boxBlurGrid(edges, gw, gh, edgeRadius), gw, gh, edgeRadius);

  let maxContrast = 0.001;
  let maxEdge = 0.001;
  const contrastMap = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const dr = rSmooth[i] - bgR;
    const dg = gSmooth[i] - bgG;
    const db = bSmooth[i] - bgB;
    const dl = luma[i] - bgL;
    const dist = Math.sqrt(dr * dr * 0.35 + dg * dg * 0.45 + db * db * 0.25 + dl * dl * 0.35);
    contrastMap[i] = dist;
    if (dist > maxContrast) maxContrast = dist;
    if (edgeDensity[i] > maxEdge) maxEdge = edgeDensity[i];
  }

  // 4. Fuse cues: strong color contrast + strong detail + gentle compositional prior
  const raw = new Float32Array(n);
  for (let y = 0; y < gh; y++) {
    const ny = (y + 0.5) / gh;
    // Slight preference away from extreme top/side edges without locking to center
    const wy = 1 - 0.18 * Math.pow((ny - 0.54) * 2, 2);
    for (let x = 0; x < gw; x++) {
      const nx = (x + 0.5) / gw;
      const wx = 1 - 0.14 * Math.pow((nx - 0.5) * 2, 2);
      const prior = clamp01(wx * wy);
      const i = y * gw + x;
      const cNorm = contrastMap[i] / maxContrast;
      const eNorm = edgeDensity[i] / maxEdge;
      raw[i] = (cNorm * 0.54 + eNorm * 0.36 + prior * 0.10) * (0.72 + 0.28 * prior);
    }
  }

  // 5. Two-pass smooth + adaptive percentile normalization
  const smoothR = Math.max(2, Math.round(Math.min(gw, gh) * 0.032));
  const smoothed = boxBlurGrid(boxBlurGrid(raw, gw, gh, smoothR), gw, gh, smoothR);

  const sorted = Float32Array.from(smoothed).sort();
  const lowP = sorted[Math.floor(n * 0.34)] ?? 0.2;
  const highP = sorted[Math.floor(n * 0.87)] ?? 0.8;
  const span = Math.max(0.06, highP - lowP);

  const normalized = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    normalized[i] = smoothstep(0, 1, (smoothed[i] - lowP) / span);
  }

  // 6. Edge-aware Joint Bilateral Refinement guided by image luminance so subject silhouettes
  // hug crisp foreground boundaries instead of bleeding halos across high-contrast edges.
  const out = refineMaskJointBilateral(normalized, luma, gw, gh, 2, 0.14);
  return { width: gw, height: gh, data: out };
}

/**
 * Joint bilateral filter guided by luminance: smooths the mask across uniform surfaces
 * while sharply preserving subject silhouettes at luminance/contrast boundaries.
 */
export function refineMaskJointBilateral(
  mask: Float32Array,
  guideLuma: Float32Array,
  w: number,
  h: number,
  radius: number,
  rangeSigma: number,
): Float32Array {
  const out = new Float32Array(w * h);
  const invTwoSigmaR2 = 1 / Math.max(1e-4, 2 * rangeSigma * rangeSigma);
  const invTwoSigmaS2 = 1 / Math.max(1e-4, 2 * radius * radius);

  for (let y = 0; y < h; y++) {
    const rowOff = y * w;
    for (let x = 0; x < w; x++) {
      const ci = rowOff + x;
      const centerL = guideLuma[ci];
      let sum = 0;
      let wSum = 0;

      const yMin = Math.max(0, y - radius);
      const yMax = Math.min(h - 1, y + radius);
      const xMin = Math.max(0, x - radius);
      const xMax = Math.min(w - 1, x + radius);

      for (let ny = yMin; ny <= yMax; ny++) {
        const dy = ny - y;
        const nRow = ny * w;
        for (let nx = xMin; nx <= xMax; nx++) {
          const dx = nx - x;
          const ni = nRow + nx;
          const dl = guideLuma[ni] - centerL;
          const wSpatial = Math.exp(-(dx * dx + dy * dy) * invTwoSigmaS2);
          const wRange = Math.exp(-(dl * dl) * invTwoSigmaR2);
          const wt = wSpatial * wRange;
          sum += mask[ni] * wt;
          wSum += wt;
        }
      }
      out[ci] = wSum > 1e-6 ? clamp01(sum / wSum) : mask[ci];
    }
  }
  return out;
}

/**
 * Content-aware Top-Connected Sky Map:
 * Seeds from low-gradient bright/cool pixels along the upper edge and performs a connected
 * region growth down to the horizon, stopping at sharp edges or high color divergence.
 */
export function computeSkyMap(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
): SpatialMaskGrid {
  const { gw, gh, r, g, b, luma } = downsampleRgb(rgba, width, height, MASK_GRID_MAX);
  const n = gw * gh;
  const edges = computeEdgeMap(luma, gw, gh);

  // Sample top 2 rows to estimate sky color prototype
  let seedR = 0;
  let seedG = 0;
  let seedB = 0;
  let seedL = 0;
  let seedW = 0;
  const topRows = Math.min(gh, 3);
  for (let y = 0; y < topRows; y++) {
    for (let x = 0; x < gw; x++) {
      const i = y * gw + x;
      // Weight bright, low-edge, neutral/cool pixels higher as sky seeds
      const skyHint = clamp01(luma[i] * 1.1 + (b[i] - r[i]) * 0.35 + (1 - edges[i]) * 0.4);
      const w = Math.max(0.05, skyHint * skyHint);
      seedR += r[i] * w;
      seedG += g[i] * w;
      seedB += b[i] * w;
      seedL += luma[i] * w;
      seedW += w;
    }
  }
  if (seedW > 0) {
    seedR /= seedW;
    seedG /= seedW;
    seedB /= seedW;
    seedL /= seedW;
  }

  // BFS flood-fill from top edge
  const visited = new Uint8Array(n);
  const raw = new Float32Array(n);
  const queue = new Int32Array(n);
  let head = 0;
  let tail = 0;

  const maxSkyY = Math.floor(gh * 0.78);

  const skyPixelScore = (idx: number, y: number): number => {
    const dr = r[idx] - seedR;
    const dg = g[idx] - seedG;
    const db = b[idx] - seedB;
    const colorDist = Math.sqrt(dr * dr + dg * dg + db * db);
    const lumaDiff = Math.abs(luma[idx] - seedL);
    const edgePen = edges[idx];
    // Allow slightly more vertical lightness gradient deeper in the sky
    const yFrac = y / Math.max(1, gh - 1);
    const colorScore = 1 - smoothstep(0.14, 0.42 + yFrac * 0.08, colorDist);
    const lumaScore = 1 - smoothstep(0.18, 0.48, lumaDiff);
    const edgeScore = 1 - smoothstep(0.14, 0.34, edgePen);
    const heightPrior = 1 - smoothstep(0.55, 0.82, yFrac);
    return colorScore * 0.55 + lumaScore * 0.2 + edgeScore * 0.25 * (0.5 + 0.5 * heightPrior);
  };

  for (let x = 0; x < gw; x++) {
    const score = skyPixelScore(x, 0);
    if (score >= 0.36) {
      visited[x] = 1;
      raw[x] = score;
      queue[tail++] = x;
    }
  }

  while (head < tail) {
    const cur = queue[head++];
    const cx = cur % gw;
    const cy = (cur - cx) / gw;
    if (cy >= maxSkyY) continue;

    // 4-connected neighbors
    const neighbors = [
      cx > 0 ? cur - 1 : -1,
      cx < gw - 1 ? cur + 1 : -1,
      cy > 0 ? cur - gw : -1,
      cy < maxSkyY ? cur + gw : -1,
    ];

    for (let k = 0; k < 4; k++) {
      const ni = neighbors[k];
      if (ni < 0 || visited[ni]) continue;
      visited[ni] = 1;
      const ny = Math.floor(ni / gw);
      // Local continuity check stops flood-fill across crisp horizon boundaries
      const stepDiff =
        Math.abs(r[ni] - r[cur]) + Math.abs(g[ni] - g[cur]) + Math.abs(b[ni] - b[cur]);
      if (stepDiff > 0.42 || edges[ni] > 0.38) continue;

      const score = skyPixelScore(ni, ny);
      if (score >= 0.34) {
        raw[ni] = score;
        queue[tail++] = ni;
      }
    }
  }

  // Smooth the horizon transition slightly
  const feather = Math.max(1, Math.round(Math.min(gw, gh) * 0.025));
  const smoothed = boxBlurGrid(raw, gw, gh, feather);
  const out = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    out[i] = smoothstep(0.18, 0.68, smoothed[i]);
  }
  return { width: gw, height: gh, data: out };
}

/**
 * Generate normalized unit-disk aperture sample offsets for each optical bokeh shape.
 * Tap coordinates lie in [-1, 1] and are scaled by blur radius at render time.
 */
export function buildBokehKernel(shape: BokehShapeKind | string): TapOffset[] {
  const taps: TapOffset[] = [];
  const kind = (shape || 'circle').toLowerCase();

  if (kind === 'ring') {
    // Mirror / catadioptric donut bokeh: hollow center, bright outer annulus
    const outerRings = [
      { r: 0.72, n: 14, w: 0.85 },
      { r: 0.90, n: 20, w: 1.35 },
      { r: 1.0, n: 16, w: 0.95 },
    ];
    for (const ring of outerRings) {
      for (let i = 0; i < ring.n; i++) {
        const a = (i / ring.n) * Math.PI * 2;
        taps.push({ dx: Math.cos(a) * ring.r, dy: Math.sin(a) * ring.r, weight: ring.w });
      }
    }
    return taps;
  }

  if (kind === 'bubble') {
    // Soap-bubble lens (Trioplan): soft translucent center + crisp glowing rim
    taps.push({ dx: 0, dy: 0, weight: 0.35 });
    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * Math.PI * 2;
      taps.push({ dx: Math.cos(a) * 0.45, dy: Math.sin(a) * 0.45, weight: 0.28 });
    }
    for (let i = 0; i < 24; i++) {
      const a = (i / 24) * Math.PI * 2;
      taps.push({ dx: Math.cos(a) * 0.96, dy: Math.sin(a) * 0.96, weight: 1.8 });
    }
    return taps;
  }

  if (kind === 'pentagon') {
    // 5-blade mechanical iris aperture polygon
    const cosPi5 = Math.cos(Math.PI / 5);
    const step = 0.28;
    for (let dy = -1; dy <= 1.001; dy += step) {
      for (let dx = -1; dx <= 1.001; dx += step) {
        const r = Math.hypot(dx, dy);
        if (r > 1.02) continue;
        // Rotate so flat edge sits at bottom (classic 5-blade upright pentagon)
        const theta = Math.atan2(dy, dx) + Math.PI / 2;
        const sector = (2 * Math.PI) / 5;
        const rel = (((theta % sector) + sector) % sector) - sector / 2;
        const maxR = cosPi5 / Math.cos(rel);
        if (r <= maxR) {
          // Slight blade-edge crispness
          const edgeBoost = r > maxR * 0.8 ? 1.15 : 1.0;
          taps.push({ dx, dy, weight: edgeBoost });
        }
      }
    }
    return taps;
  }

  if (kind === 'catseye') {
    // Mechanical vignetting cat's-eye aperture (intersection of two offset circles -> almond lens)
    const shift = 0.56;
    const step = 0.25;
    for (let dy = -1; dy <= 1.001; dy += step) {
      for (let dx = -1; dx <= 1.001; dx += step) {
        // Vertical almond shape (scaled wider along major axis so orientation is unmistakable)
        const sx = dx * 1.15;
        const sy = dy * 0.95;
        const d1 = Math.hypot(sx - shift, sy);
        const d2 = Math.hypot(sx + shift, sy);
        if (d1 <= 1.0 && d2 <= 1.0) {
          taps.push({ dx: dx * 0.72, dy: dy * 1.18, weight: 1.0 });
        }
      }
    }
    return taps;
  }

  // Default: classic smooth circular disk bokeh
  taps.push({ dx: 0, dy: 0, weight: 1.0 });
  const rings = [
    { r: 0.34, n: 8, w: 1.0 },
    { r: 0.67, n: 14, w: 1.0 },
    { r: 0.98, n: 20, w: 0.92 },
  ];
  for (const ring of rings) {
    for (let i = 0; i < ring.n; i++) {
      const a = (i / ring.n) * Math.PI * 2 + ring.r * 0.5;
      taps.push({ dx: Math.cos(a) * ring.r, dy: Math.sin(a) * ring.r, weight: ring.w });
    }
  }
  return taps;
}

const KERNEL_CACHE = new Map<string, TapOffset[]>();

function getCachedKernel(shape: string): TapOffset[] {
  const key = (shape || 'circle').toLowerCase();
  let k = KERNEL_CACHE.get(key);
  if (!k) {
    k = buildBokehKernel(key);
    KERNEL_CACHE.set(key, k);
  }
  return k;
}

/**
 * Apply genuine shape-aware optical lens blur in-place on an RGBA8 pixel buffer.
 *
 * Uses occlusion-weighted background-only bokeh convolution (sharp foreground taps are
 * suppressed when blurring background pixels to eliminate foreground color bleed halos),
 * joint-bilateral edge-refined subject depth masks, and two-tier CoC falloff.
 */
export function applyShapeBokeh(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
  options: ShapeBokehOptions,
): void {
  const amount = Math.max(0, Math.min(100, options.amount));
  if (amount < 0.5 && !options.visualizeDepth) return;

  const focusX = clamp01(options.focusX);
  const focusY = clamp01(options.focusY);
  const focalRange = Math.max(0, Math.min(100, options.focalRange));
  const bokehBoost = Math.max(0, Math.min(100, options.bokehBoost));
  const shapeKey = (options.bokehShape || 'circle').toLowerCase();

  // Compute edge-refined subject saliency map when autoSubjectFocus is active
  const subjectMap = options.autoSubjectFocus
    ? (options.subjectMap ?? computeSubjectSaliencyMap(rgba, width, height))
    : null;

  // Determine working resolution for fast 120fps-friendly aperture convolution
  const scale = Math.min(1, BOKEH_WORK_MAX / Math.max(1, width, height));
  const ww = Math.max(8, Math.round(width * scale));
  const wh = Math.max(8, Math.round(height * scale));
  const wn = ww * wh;

  const srcR = new Float32Array(wn);
  const srcG = new Float32Array(wn);
  const srcB = new Float32Array(wn);
  const srcSpec = new Float32Array(wn);
  const bgOcclusionWeight = new Float32Array(wn);

  const sxStep = width / ww;
  const syStep = height / wh;
  // Specular boost raises bright highlights so bokeh shapes pop vividly
  const boostGain = 0.65 + (bokehBoost / 100) * 7.5;
  const inv255 = 1 / 255;

  // Focal plane width parameters (computed before bokeh convolution for occlusion weighting)
  const innerR = 0.08 + (focalRange / 100) * 0.24;
  const outerR = innerR + 0.16 + (focalRange / 100) * 0.24;
  const invSpan = 1 / Math.max(0.05, outerR - innerR);
  const focusSubjectVal = subjectMap ? sampleMaskGrid(subjectMap, focusX, focusY) : 0;
  const aspect = width / Math.max(1, height);
  const aspectScale = Math.min(1.5, Math.max(0.67, aspect));
  const invWw = 1 / Math.max(1, ww - 1);
  const invWh = 1 / Math.max(1, wh - 1);

  const evalDefocus = (nx: number, ny: number): number => {
    const dx = (nx - focusX) * aspectScale;
    const dy = ny - focusY;
    const dist = Math.hypot(dx, dy);
    if (subjectMap) {
      const subj = sampleMaskGrid(subjectMap, nx, ny);
      const spatialDof = smoothstep(innerR * 0.85, outerR * 1.18, dist);
      // Keep pixels matching the focused foreground subject crisp; smoothly fall off into background
      const subjectKeep = focusSubjectVal > 0.24 ? subj : Math.max(subj * 0.72, 1 - spatialDof);
      const sharpThreshold = 0.56 - (focalRange / 100) * 0.24;
      const subjectDefocus = 1 - smoothstep(sharpThreshold, sharpThreshold + 0.34, subjectKeep);
      return clamp01(subjectDefocus * 0.82 + spatialDof * 0.18);
    }
    const t = clamp01((dist - innerR) * invSpan);
    return t * t * (3 - 2 * t);
  };

  for (let y = 0; y < wh; y++) {
    const sy = Math.min(height - 1, Math.floor((y + 0.5) * syStep));
    const sRow = sy * width;
    const dRow = y * ww;
    const ny = y * invWh;
    for (let x = 0; x < ww; x++) {
      const sx = Math.min(width - 1, Math.floor((x + 0.5) * sxStep));
      const si = (sRow + sx) * 4;
      const r = rgba[si] * inv255;
      const g = rgba[si + 1] * inv255;
      const b = rgba[si + 2] * inv255;
      const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const di = dRow + x;
      srcR[di] = r;
      srcG[di] = g;
      srcB[di] = b;
      // Smooth specular highlight emphasis
      const hi = smoothstep(0.52, 0.96, luma);
      srcSpec[di] = 1.0 + boostGain * hi * hi * hi;

      // Occlusion weight: sharp foreground pixels contribute near-zero weight into the
      // background bokeh buffer, preventing foreground color bleed halos around subject edges!
      const def = evalDefocus(x * invWw, ny);
      bgOcclusionWeight[di] = 0.04 + 0.96 * def;
    }
  }

  // Blur radius in working pixels (scaled proportionally to image size)
  const blurRadius = Math.max(1.5, (amount / 100) * Math.min(ww, wh) * 0.072);
  const taps = getCachedKernel(shapeKey);
  const tapCount = taps.length;
  const isCatseye = shapeKey === 'catseye';

  // Two-tier bokeh buffers: soft near-focus transition (0.45x radius) + deep background bokeh (1.0x radius)
  const outR = new Float32Array(wn);
  const outG = new Float32Array(wn);
  const outB = new Float32Array(wn);
  const nearR = new Float32Array(wn);
  const nearG = new Float32Array(wn);
  const nearB = new Float32Array(wn);

  if (amount >= 0.5) {
    const tapDx = new Float32Array(tapCount);
    const tapDy = new Float32Array(tapCount);
    const tapW = new Float32Array(tapCount);
    for (let k = 0; k < tapCount; k++) {
      tapDx[k] = taps[k].dx * blurRadius;
      tapDy[k] = taps[k].dy * blurRadius;
      tapW[k] = taps[k].weight;
    }

    const halfW = ww * 0.5;
    const halfH = wh * 0.5;
    const nearScale = 0.42;

    for (let y = 0; y < wh; y++) {
      const rowOff = y * ww;
      const cy = y - halfH;
      for (let x = 0; x < ww; x++) {
        let sumR = 0;
        let sumG = 0;
        let sumB = 0;
        let sumW = 0;
        let nSumR = 0;
        let nSumG = 0;
        let nSumB = 0;
        let nSumW = 0;

        if (isCatseye) {
          const cx = x - halfW;
          const dist = Math.hypot(cx, cy);
          const cosA = dist > 1e-3 ? -cy / dist : 1;
          const sinA = dist > 1e-3 ? cx / dist : 0;
          for (let k = 0; k < tapCount; k++) {
            const ox = tapDx[k] * cosA - tapDy[k] * sinA;
            const oy = tapDx[k] * sinA + tapDy[k] * cosA;
            const tx = Math.max(0, Math.min(ww - 1, Math.round(x + ox)));
            const ty = Math.max(0, Math.min(wh - 1, Math.round(y + oy)));
            const ti = ty * ww + tx;
            const w = tapW[k] * srcSpec[ti] * bgOcclusionWeight[ti];
            sumR += srcR[ti] * w;
            sumG += srcG[ti] * w;
            sumB += srcB[ti] * w;
            sumW += w;

            const ntx = Math.max(0, Math.min(ww - 1, Math.round(x + ox * nearScale)));
            const nty = Math.max(0, Math.min(wh - 1, Math.round(y + oy * nearScale)));
            const nti = nty * ww + ntx;
            const nw = tapW[k] * bgOcclusionWeight[nti];
            nSumR += srcR[nti] * nw;
            nSumG += srcG[nti] * nw;
            nSumB += srcB[nti] * nw;
            nSumW += nw;
          }
        } else {
          for (let k = 0; k < tapCount; k++) {
            const tx = Math.max(0, Math.min(ww - 1, Math.round(x + tapDx[k])));
            const ty = Math.max(0, Math.min(wh - 1, Math.round(y + tapDy[k])));
            const ti = ty * ww + tx;
            const w = tapW[k] * srcSpec[ti] * bgOcclusionWeight[ti];
            sumR += srcR[ti] * w;
            sumG += srcG[ti] * w;
            sumB += srcB[ti] * w;
            sumW += w;

            const ntx = Math.max(0, Math.min(ww - 1, Math.round(x + tapDx[k] * nearScale)));
            const nty = Math.max(0, Math.min(wh - 1, Math.round(y + tapDy[k] * nearScale)));
            const nti = nty * ww + ntx;
            const nw = tapW[k] * bgOcclusionWeight[nti];
            nSumR += srcR[nti] * nw;
            nSumG += srcG[nti] * nw;
            nSumB += srcB[nti] * nw;
            nSumW += nw;
          }
        }

        const oi = rowOff + x;
        const invW = sumW > 1e-6 ? 1 / sumW : 1;
        outR[oi] = Math.min(1, sumR * invW);
        outG[oi] = Math.min(1, sumG * invW);
        outB[oi] = Math.min(1, sumB * invW);

        const invNw = nSumW > 1e-6 ? 1 / nSumW : 1;
        nearR[oi] = Math.min(1, nSumR * invNw);
        nearG[oi] = Math.min(1, nSumG * invNw);
        nearB[oi] = Math.min(1, nSumB * invNw);
      }
    }
  }

  const blurMaxBlend = amount >= 0.5 ? Math.min(1, 0.28 + (amount / 100) * 0.72) : 0;
  const invWFull = 1 / Math.max(1, width - 1);
  const invHFull = 1 / Math.max(1, height - 1);

  for (let y = 0; y < height; y++) {
    const ny = y * invHFull;
    const wy = ny * (wh - 1);
    const wy0 = Math.floor(wy);
    const wy1 = Math.min(wh - 1, wy0 + 1);
    const fy = wy - wy0;
    const wRow0 = wy0 * ww;
    const wRow1 = wy1 * ww;
    const rowOff = y * width;

    for (let x = 0; x < width; x++) {
      const nx = x * invWFull;
      const defocus = evalDefocus(nx, ny);
      const idx = (rowOff + x) * 4;

      if (blurMaxBlend > 0 && defocus > 0.004) {
        const wx = nx * (ww - 1);
        const wx0 = Math.floor(wx);
        const wx1 = Math.min(ww - 1, wx0 + 1);
        const fx = wx - wx0;

        const i00 = wRow0 + wx0;
        const i10 = wRow0 + wx1;
        const i01 = wRow1 + wx0;
        const i11 = wRow1 + wx1;

        const farR =
          (outR[i00] + (outR[i10] - outR[i00]) * fx) * (1 - fy) +
          (outR[i01] + (outR[i11] - outR[i01]) * fx) * fy;
        const farG =
          (outG[i00] + (outG[i10] - outG[i00]) * fx) * (1 - fy) +
          (outG[i01] + (outG[i11] - outG[i01]) * fx) * fy;
        const farB =
          (outB[i00] + (outB[i10] - outB[i00]) * fx) * (1 - fy) +
          (outB[i01] + (outB[i11] - outB[i01]) * fx) * fy;

        const midR =
          (nearR[i00] + (nearR[i10] - nearR[i00]) * fx) * (1 - fy) +
          (nearR[i01] + (nearR[i11] - nearR[i01]) * fx) * fy;
        const midG =
          (nearG[i00] + (nearG[i10] - nearG[i00]) * fx) * (1 - fy) +
          (nearG[i01] + (nearG[i11] - nearG[i01]) * fx) * fy;
        const midB =
          (nearB[i00] + (nearB[i10] - nearB[i00]) * fx) * (1 - fy) +
          (nearB[i01] + (nearB[i11] - nearB[i01]) * fx) * fy;

        // Smooth optical CoC ramp: 0..0.45 transitions sharp -> near bokeh, 0.45..1.0 transitions near -> deep bokeh
        const scaledDefocus = defocus * blurMaxBlend;
        let outValR: number;
        let outValG: number;
        let outValB: number;
        if (scaledDefocus <= 0.45) {
          const t = scaledDefocus / 0.45;
          const invT = 1 - t;
          outValR = rgba[idx] * invT + midR * 255 * t;
          outValG = rgba[idx + 1] * invT + midG * 255 * t;
          outValB = rgba[idx + 2] * invT + midB * 255 * t;
        } else {
          const t = (scaledDefocus - 0.45) / 0.55;
          const invT = 1 - t;
          outValR = midR * 255 * invT + farR * 255 * t;
          outValG = midG * 255 * invT + farG * 255 * t;
          outValB = midB * 255 * invT + farB * 255 * t;
        }

        rgba[idx] = Math.round(outValR);
        rgba[idx + 1] = Math.round(outValG);
        rgba[idx + 2] = Math.round(outValB);
      }

      if (options.visualizeDepth) {
        // Warm amber = sharp focal plane, cool indigo/violet = out-of-focus background
        const warm = 1 - defocus;
        const overlayR = warm * 250 + defocus * 72;
        const overlayG = warm * 190 + defocus * 68;
        const overlayB = warm * 68 + defocus * 215;
        const alpha = 0.42;
        rgba[idx] = Math.round(rgba[idx] * (1 - alpha) + overlayR * alpha);
        rgba[idx + 1] = Math.round(rgba[idx + 1] * (1 - alpha) + overlayG * alpha);
        rgba[idx + 2] = Math.round(rgba[idx + 2] * (1 - alpha) + overlayB * alpha);
      }
    }
  }
}
