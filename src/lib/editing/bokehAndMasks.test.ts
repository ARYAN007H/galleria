import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
  applyShapeBokeh,
  buildBokehKernel,
  computeSkyMap,
  computeSubjectSaliencyMap,
  sampleMaskGrid,
  type BokehShapeKind,
} from './bokehAndMasks';
import { LRUCache } from '../lruCache';
import { getCachedThumb } from '../thumbLoader';
import { formatExifTelemetryLine, type FrameExifMeta } from '../framing/frameEngine';

function createSpecularScene(w: number, h: number): Uint8ClampedArray {
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      rgba[i] = 16;
      rgba[i + 1] = 18;
      rgba[i + 2] = 24;
      rgba[i + 3] = 255;
    }
  }
  const lights = [
    [Math.round(w * 0.72), Math.round(h * 0.72)],
    [Math.round(w * 0.78), Math.round(h * 0.35)],
    [Math.round(w * 0.35), Math.round(h * 0.78)],
  ];
  for (const [lx, ly] of lights) {
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        const px = lx + dx;
        const py = ly + dy;
        if (px >= 0 && px < w && py >= 0 && py < h) {
          const i = (py * w + px) * 4;
          rgba[i] = 255;
          rgba[i + 1] = 248;
          rgba[i + 2] = 235;
          rgba[i + 3] = 255;
        }
      }
    }
  }
  return rgba;
}

function bufferMeanAbsDiff(a: Uint8ClampedArray, b: Uint8ClampedArray): number {
  let sum = 0;
  let count = 0;
  for (let i = 0; i < a.length; i += 4) {
    sum += Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]);
    count += 3;
  }
  return sum / Math.max(1, count);
}

describe('Optical 5-shape aperture bokeh (Issue #17)', () => {
  const shapes: BokehShapeKind[] = ['circle', 'bubble', 'pentagon', 'ring', 'catseye'];

  it('builds non-empty distinct kernels for all 5 aperture shapes', () => {
    const kernels = shapes.map((s) => buildBokehKernel(s));
    for (const k of kernels) {
      assert.ok(k.length >= 12, 'kernel should have meaningful tap density');
    }
    const ringTaps = buildBokehKernel('ring');
    const centerRingTaps = ringTaps.filter((t) => Math.hypot(t.dx, t.dy) < 0.45);
    assert.equal(centerRingTaps.length, 0, 'ring bokeh must have a hollow center');

    const bubbleTaps = buildBokehKernel('bubble');
    const centerW = bubbleTaps.find((t) => t.dx === 0 && t.dy === 0)?.weight ?? 0;
    const rimW = Math.max(...bubbleTaps.filter((t) => Math.hypot(t.dx, t.dy) > 0.85).map((t) => t.weight));
    assert.ok(rimW > centerW * 3, 'soap-bubble bokeh must emphasize outer rim over center');
  });

  it('renders measurably distinct outputs for every pair of the 5 bokeh shapes', () => {
    const w = 128;
    const h = 128;
    const base = createSpecularScene(w, h);
    const renders = new Map<BokehShapeKind, Uint8ClampedArray>();

    for (const shape of shapes) {
      const buf = new Uint8ClampedArray(base);
      applyShapeBokeh(buf, w, h, {
        amount: 85,
        bokehBoost: 70,
        bokehShape: shape,
        focusX: 0.12,
        focusY: 0.12,
        focalRange: 18,
        autoSubjectFocus: false,
      });
      renders.set(shape, buf);
    }

    for (let i = 0; i < shapes.length; i++) {
      for (let j = i + 1; j < shapes.length; j++) {
        const sA = shapes[i];
        const sB = shapes[j];
        const diff = bufferMeanAbsDiff(renders.get(sA)!, renders.get(sB)!);
        assert.ok(
          diff > 0.25,
          `Expected bokeh shapes "${sA}" and "${sB}" to differ visibly, got MAD=${diff.toFixed(4)}`,
        );
      }
    }
  });

  it('increases highlight bloom energy when bokehBoost is raised', () => {
    const w = 96;
    const h = 96;
    const base = createSpecularScene(w, h);
    const lowBoost = new Uint8ClampedArray(base);
    const highBoost = new Uint8ClampedArray(base);

    applyShapeBokeh(lowBoost, w, h, {
      amount: 75,
      bokehBoost: 0,
      bokehShape: 'circle',
      focusX: 0.1,
      focusY: 0.1,
      focalRange: 15,
      autoSubjectFocus: false,
    });
    applyShapeBokeh(highBoost, w, h, {
      amount: 75,
      bokehBoost: 100,
      bokehShape: 'circle',
      focusX: 0.1,
      focusY: 0.1,
      focalRange: 15,
      autoSubjectFocus: false,
    });

    const sumLuma = (buf: Uint8ClampedArray) => {
      let s = 0;
      for (let i = 0; i < buf.length; i += 4) s += buf[i] + buf[i + 1] + buf[i + 2];
      return s;
    };
    assert.ok(sumLuma(highBoost) > sumLuma(lowBoost) * 1.1, 'bokehBoost=100 should bloom highlights noticeably brighter');
  });

  it('moves the sharp focal region when focusX/focusY changes', () => {
    const w = 96;
    const h = 96;
    const base = new Uint8ClampedArray(w * h * 4);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const v = ((x >> 1) + (y >> 1)) % 2 === 0 ? 230 : 25;
        const i = (y * w + x) * 4;
        base[i] = v;
        base[i + 1] = v;
        base[i + 2] = v;
        base[i + 3] = 255;
      }
    }

    const leftFocus = new Uint8ClampedArray(base);
    applyShapeBokeh(leftFocus, w, h, {
      amount: 90,
      bokehBoost: 0,
      bokehShape: 'circle',
      focusX: 0.15,
      focusY: 0.5,
      focalRange: 15,
      autoSubjectFocus: false,
    });

    const regionContrast = (buf: Uint8ClampedArray, x0: number, x1: number) => {
      let diff = 0;
      for (let y = 32; y < 64; y++) {
        for (let x = x0; x < x1 - 1; x++) {
          const i = (y * w + x) * 4;
          const j = (y * w + x + 1) * 4;
          diff += Math.abs(buf[i] - buf[j]);
        }
      }
      return diff;
    };

    const sharpLeft = regionContrast(leftFocus, 4, 24);
    const blurredRight = regionContrast(leftFocus, 72, 92);
    assert.ok(sharpLeft > blurredRight * 2.5, `Focused left (${sharpLeft}) should be much sharper than defocused right (${blurredRight})`);
  });
});

describe('Content-aware Subject & Sky masks (Issue #18)', () => {
  it('tracks an off-center textured subject rather than locking to a static center oval', () => {
    const w = 128;
    const h = 96;
    const rgba = new Uint8ClampedArray(w * h * 4);
    for (let i = 0; i < w * h; i++) {
      rgba[i * 4] = 95;
      rgba[i * 4 + 1] = 108;
      rgba[i * 4 + 2] = 120;
      rgba[i * 4 + 3] = 255;
    }
    for (let y = Math.round(h * 0.3); y < Math.round(h * 0.72); y++) {
      for (let x = Math.round(w * 0.72); x < Math.round(w * 0.9); x++) {
        const stripe = ((x + y) % 4 < 2) ? 35 : -25;
        const i = (y * w + x) * 4;
        rgba[i] = Math.min(255, Math.max(0, 225 + stripe));
        rgba[i + 1] = Math.min(255, Math.max(0, 90 + stripe));
        rgba[i + 2] = 45;
        rgba[i + 3] = 255;
      }
    }

    const subjMap = computeSubjectSaliencyMap(rgba, w, h);
    const onSubject = sampleMaskGrid(subjMap, 0.81, 0.51);
    const emptyCenter = sampleMaskGrid(subjMap, 0.5, 0.5);
    const emptyLeft = sampleMaskGrid(subjMap, 0.2, 0.5);

    assert.ok(
      onSubject > 0.7,
      `Expected high saliency on off-center subject, got ${onSubject.toFixed(3)}`,
    );
    assert.ok(
      onSubject > emptyCenter + 0.35,
      `Expected off-center subject (${onSubject.toFixed(3)}) to beat empty center (${emptyCenter.toFixed(3)})`,
    );
    assert.ok(
      onSubject > emptyLeft + 0.4,
      `Expected off-center subject (${onSubject.toFixed(3)}) to beat empty left (${emptyLeft.toFixed(3)})`,
    );
  });

  it('segments bright top sky and stops cleanly at a dark horizon edge', () => {
    const w = 128;
    const h = 96;
    const rgba = new Uint8ClampedArray(w * h * 4);
    const horizonY = Math.round(h * 0.42);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = (y * w + x) * 4;
        if (y < horizonY) {
          const t = y / horizonY;
          rgba[i] = Math.round(135 + t * 45);
          rgba[i + 1] = Math.round(182 + t * 35);
          rgba[i + 2] = Math.round(238 + t * 10);
        } else {
          rgba[i] = 36;
          rgba[i + 1] = 48;
          rgba[i + 2] = 32;
        }
        rgba[i + 3] = 255;
      }
    }

    const skyMap = computeSkyMap(rgba, w, h);
    const upperSky = sampleMaskGrid(skyMap, 0.5, 0.18);
    const lowerGround = sampleMaskGrid(skyMap, 0.5, 0.72);
    assert.ok(upperSky > 0.75, `Expected high sky weight in upper sky, got ${upperSky.toFixed(3)}`);
    assert.ok(lowerGround < 0.15, `Expected near-zero sky weight below horizon, got ${lowerGround.toFixed(3)}`);
  });
});

describe('Bounded caches, instant thumb fallback, and truthful EXIF formatting', () => {
  it('enforces bounded LRU eviction to keep decoded image caches under RAM cap', () => {
    const cache = new LRUCache<number, string>(20);
    for (let i = 1; i <= 28; i++) {
      cache.set(i, `frame_${i}`);
    }
    assert.equal(cache.size, 20);
    assert.equal(cache.get(1), undefined, 'oldest entry should be evicted');
    assert.equal(cache.get(28), 'frame_28');
  });

  it('returns direct browser/gallery URLs synchronously from getCachedThumb', () => {
    assert.equal(getCachedThumb('/gallery/p-coast.webp'), '/gallery/p-coast.webp');
    assert.equal(getCachedThumb(''), '');
    assert.equal(getCachedThumb('/Users/photographer/uncached.jpg'), '');
  });

  it('formats empty EXIF honestly without fabricated camera strings', () => {
    const emptyMeta: FrameExifMeta = {
      camera: '',
      lens: '',
      focalLength: '',
      aperture: '',
      shutter: '',
      iso: '',
      dateTaken: '',
      location: '',
      title: 'Sunset',
    };
    assert.equal(formatExifTelemetryLine(emptyMeta), '');
  });
});
