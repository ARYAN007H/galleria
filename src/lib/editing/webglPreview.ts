// ── WebGL2 Real-Time Preview Shader Pipeline ──
// Provides 120fps GPU-accelerated live scrubbing for core tone, white balance,
// color, B&W treatment, vignette, and clipping overlays. Automatically detects
// software-rendered WebGL (SwiftShader) and yields cleanly to CPU renderBrowserDevelop
// when complex multi-pass effects (Lens Blur, Curves, Masks, Spots) are active.

import type { AdjustmentState } from './adjustments';

const VERT_SRC = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = vec2(a_pos.x * 0.5 + 0.5, 0.5 - a_pos.y * 0.5);
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision highp float;
in vec2 v_uv;
uniform sampler2D u_tex;
uniform float u_exposure;
uniform float u_contrast;
uniform vec3 u_wb;
uniform float u_highlights;
uniform float u_shadows;
uniform float u_whites;
uniform float u_blacks;
uniform float u_clarity;
uniform float u_dehaze;
uniform float u_vibrance;
uniform float u_saturation;
uniform float u_isBw;
uniform float u_vignette;
uniform float u_vigMid;
uniform float u_vigFeather;
uniform float u_clipShadows;
uniform float u_clipHighlights;
out vec4 outColor;

void main() {
  vec4 tex = texture(u_tex, v_uv);
  vec3 c = tex.rgb * u_wb * u_exposure;

  if (u_dehaze != 0.0) {
    c = (c - vec3(0.08 * u_dehaze)) / max(0.2, 1.0 - 0.08 * u_dehaze);
  }

  float lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
  float hiMask = lum * lum;
  float shMask = (1.0 - lum) * (1.0 - lum);
  float midMask = 4.0 * lum * (1.0 - lum);
  float clum = clamp(lum, 0.0, 1.0);

  float toneShift =
    u_highlights * hiMask * 0.35 +
    u_shadows * shMask * 0.38 +
    u_whites * (clum * clum * clum) * 0.26 +
    u_blacks * ((1.0 - clum) * (1.0 - clum) * (1.0 - clum)) * 0.24;
  c += vec3(toneShift);

  c = (c - 0.5) * u_contrast + 0.5;
  if (u_clarity != 0.0) {
    float cBoost = 1.0 + u_clarity * midMask;
    c = (c - 0.5) * cBoost + 0.5;
  }

  if (u_isBw > 0.5) {
    float bw = clamp(dot(c, vec3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    c = vec3(bw);
  } else {
    float maxC = max(max(c.r, c.g), c.b);
    float minC = min(min(c.r, c.g), c.b);
    float curSat = maxC - minC;
    float avg = (c.r + c.g + c.b) / 3.0;
    float totalSat = u_saturation * (1.0 + u_vibrance * (1.0 - curSat));
    c = vec3(avg) + (c - vec3(avg)) * totalSat;
  }

  if (u_vignette != 0.0) {
    vec2 d = (v_uv - 0.5) * 2.0;
    float dist = length(d) / 1.41421356;
    float vigW = clamp((dist - u_vigMid * 0.85) / max(0.08, u_vigFeather), 0.0, 1.0);
    float vigAmt = u_vignette * vigW * vigW;
    if (vigAmt < 0.0) {
      c *= max(0.08, 1.0 + vigAmt * 0.9);
    } else {
      c += vec3(vigAmt * 0.55);
    }
  }

  c = clamp(c, 0.0, 1.0);

  if (u_clipShadows > 0.5 && c.r <= 0.008 && c.g <= 0.008 && c.b <= 0.008) {
    c = vec3(0.145, 0.388, 0.922);
  } else if (u_clipHighlights > 0.5 && c.r >= 0.992 && c.g >= 0.992 && c.b >= 0.992) {
    c = vec3(0.937, 0.267, 0.267);
  }

  outColor = vec4(c, 1.0);
}`;

/**
 * Checks whether an AdjustmentState can be rendered cleanly on the fast WebGL2 shader path.
 */
export function canUseWebGLFastPath(adj: AdjustmentState): boolean {
    if (adj.lensBlurEnabled && adj.lensBlurAmount > 0) return false;
    if (adj.masks.some((m) => m.active)) return false;
    if (adj.spots.length > 0) return false;
    if (adj.grainAmount > 0) return false;
    if (adj.hdrEnabled) return false;
    if (adj.hsl.some((h) => h.hue !== 0 || h.saturation !== 0 || h.luminance !== 0)) return false;
    if (adj.pointColors.some((p) => p.enabled)) return false;
    if (
        adj.cgShadows.saturation > 0 ||
        adj.cgShadows.luminance !== 0 ||
        adj.cgMidtones.saturation > 0 ||
        adj.cgMidtones.luminance !== 0 ||
        adj.cgHighlights.saturation > 0 ||
        adj.cgHighlights.luminance !== 0 ||
        adj.cgGlobal.saturation > 0 ||
        adj.cgGlobal.luminance !== 0
    ) {
        return false;
    }
    if (
        adj.cropX !== 0 ||
        adj.cropY !== 0 ||
        adj.cropWidth !== 1 ||
        adj.cropHeight !== 1 ||
        adj.cropRotation !== 0 ||
        adj.flipH ||
        adj.flipV ||
        adj.geomVertical !== 0 ||
        adj.geomHorizontal !== 0 ||
        adj.geomRotate !== 0 ||
        adj.geomScale !== 100
    ) {
        return false;
    }
    if (
        adj.toneCurveRgb.length > 2 ||
        adj.toneCurveR.length > 2 ||
        adj.toneCurveG.length > 2 ||
        adj.toneCurveB.length > 2
    ) {
        return false;
    }
    return true;
}

export class WebGLDevelopRenderer {
    private canvas: HTMLCanvasElement;
    private gl: WebGL2RenderingContext | null = null;
    private program: WebGLProgram | null = null;
    private texture: WebGLTexture | null = null;
    private isSoftware = false;
    private sourceWidth = 0;
    private sourceHeight = 0;
    private ready = false;

    constructor() {
        this.canvas = document.createElement('canvas');
        this.init();
    }

    private init() {
        try {
            const gl = this.canvas.getContext('webgl2', {
                alpha: false,
                antialias: false,
                preserveDrawingBuffer: true,
                powerPreference: 'high-performance',
            });
            if (!gl) return;

            const dbg = gl.getExtension('WEBGL_debug_renderer_info');
            const renderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '') : '';
            this.isSoftware = /swiftshader|llvmpipe|software/i.test(renderer);
            if (this.isSoftware) {
                // Skip WebGL2 on CPU software-GL so headless/low-power environments never lag
                return;
            }

            const vs = this.compile(gl, gl.VERTEX_SHADER, VERT_SRC);
            const fs = this.compile(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
            if (!vs || !fs) return;

            const prog = gl.createProgram();
            if (!prog) return;
            gl.attachShader(prog, vs);
            gl.attachShader(prog, fs);
            gl.linkProgram(prog);
            if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;

            const buf = gl.createBuffer();
            gl.bindBuffer(gl.ARRAY_BUFFER, buf);
            gl.bufferData(
                gl.ARRAY_BUFFER,
                new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
                gl.STATIC_DRAW,
            );
            const loc = gl.getAttribLocation(prog, 'a_pos');
            gl.enableVertexAttribArray(loc);
            gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

            const tex = gl.createTexture();
            gl.bindTexture(gl.TEXTURE_2D, tex);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

            this.gl = gl;
            this.program = prog;
            this.texture = tex;
            this.ready = true;
        } catch {
            this.ready = false;
        }
    }

    private compile(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader | null {
        const shader = gl.createShader(type);
        if (!shader) return null;
        gl.shaderSource(shader, src);
        gl.compileShader(shader);
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
            gl.deleteShader(shader);
            return null;
        }
        return shader;
    }

    get isAvailable(): boolean {
        return this.ready && !this.isSoftware && this.sourceWidth > 0;
    }

    uploadSource(source: HTMLCanvasElement | HTMLImageElement): boolean {
        if (!this.ready || !this.gl || !this.texture) return false;
        const w = source instanceof HTMLImageElement ? source.naturalWidth : source.width;
        const h = source instanceof HTMLImageElement ? source.naturalHeight : source.height;
        if (w <= 0 || h <= 0) return false;

        this.sourceWidth = w;
        this.sourceHeight = h;
        this.canvas.width = w;
        this.canvas.height = h;
        this.gl.viewport(0, 0, w, h);
        this.gl.bindTexture(this.gl.TEXTURE_2D, this.texture);
        this.gl.texImage2D(this.gl.TEXTURE_2D, 0, this.gl.RGBA, this.gl.RGBA, this.gl.UNSIGNED_BYTE, source);
        return true;
    }

    renderToCanvas(
        target: HTMLCanvasElement,
        adj: AdjustmentState,
        clipShadows: boolean,
        clipHighlights: boolean,
    ): boolean {
        if (!this.isAvailable || !this.gl || !this.program || !this.texture) return false;
        const gl = this.gl;
        gl.useProgram(this.program);

        const tempDelta = (adj.temperature - 6500) / 12000;
        const tintDelta = adj.tint / 250;
        const wbR = 1 + tempDelta * 0.45 + tintDelta * 0.12;
        const wbG = 1 - tintDelta * 0.22;
        const wbB = 1 - tempDelta * 0.45 + tintDelta * 0.12;

        const set1f = (name: string, val: number) => {
            const loc = gl.getUniformLocation(this.program!, name);
            if (loc) gl.uniform1f(loc, val);
        };
        const wbLoc = gl.getUniformLocation(this.program, 'u_wb');
        if (wbLoc) gl.uniform3f(wbLoc, wbR, wbG, wbB);

        set1f('u_exposure', Math.pow(2, adj.exposure));
        set1f('u_contrast', 1 + adj.contrast / 100);
        set1f('u_highlights', adj.highlights / 100);
        set1f('u_shadows', adj.shadows / 100);
        set1f('u_whites', adj.whites / 100);
        set1f('u_blacks', adj.blacks / 100);
        set1f('u_clarity', (adj.clarity + adj.texture * 0.5) / 180);
        set1f('u_dehaze', adj.dehaze / 120);
        set1f('u_vibrance', adj.vibrance / 100);
        set1f('u_saturation', 1 + adj.saturation / 100);
        set1f('u_isBw', adj.treatment === 'bw' ? 1.0 : 0.0);
        set1f('u_vignette', adj.vignetteAmount / 100);
        set1f('u_vigMid', (adj.vignetteMidpoint ?? 50) / 100);
        set1f('u_vigFeather', (adj.vignetteFeather ?? 50) / 100);
        set1f('u_clipShadows', clipShadows ? 1.0 : 0.0);
        set1f('u_clipHighlights', clipHighlights ? 1.0 : 0.0);

        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

        if (target.width !== this.sourceWidth || target.height !== this.sourceHeight) {
            target.width = this.sourceWidth;
            target.height = this.sourceHeight;
        }
        const ctx = target.getContext('2d');
        if (!ctx) return false;
        ctx.drawImage(this.canvas, 0, 0);
        return true;
    }

    dispose() {
        if (this.gl) {
            if (this.texture) this.gl.deleteTexture(this.texture);
            if (this.program) this.gl.deleteProgram(this.program);
        }
        this.gl = null;
        this.program = null;
        this.texture = null;
        this.ready = false;
    }
}
