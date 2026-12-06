// ── Zero-Copy WebGL2 GPU Viewport Presenter (with Seamless Canvas2D Fallback) ──
// Uploads RGBA preview pixels directly to a reusable GPU texture for tear-free 120fps presentation.

export interface ViewportBackendStatus {
    backend: 'webgl2' | 'canvas2d';
    maxTextureSize: number;
}

const VERT_SRC = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
    v_uv = vec2(a_pos.x * 0.5 + 0.5, 0.5 - a_pos.y * 0.5);
    gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision mediump float;
uniform sampler2D u_tex;
in vec2 v_uv;
out vec4 outColor;
void main() {
    outColor = texture(u_tex, v_uv);
}`;

export class GpuViewportPresenter {
    private canvas: HTMLCanvasElement;
    private gl: WebGL2RenderingContext | null = null;
    private program: WebGLProgram | null = null;
    private texture: WebGLTexture | null = null;
    private vao: WebGLVertexArrayObject | null = null;
    private texW = 0;
    private texH = 0;
    public readonly status: ViewportBackendStatus;

    constructor(canvas: HTMLCanvasElement) {
        this.canvas = canvas;
        const gl = canvas.getContext('webgl2', {
            alpha: false,
            antialias: false,
            depth: false,
            stencil: false,
            premultipliedAlpha: false,
            preserveDrawingBuffer: true,
        });

        if (gl && this.initGl(gl)) {
            this.gl = gl;
            this.status = {
                backend: 'webgl2',
                maxTextureSize: gl.getParameter(gl.MAX_TEXTURE_SIZE) as number,
            };
        } else {
            this.status = {
                backend: 'canvas2d',
                maxTextureSize: 8192,
            };
        }
    }

    private initGl(gl: WebGL2RenderingContext): boolean {
        const vs = gl.createShader(gl.VERTEX_SHADER);
        const fs = gl.createShader(gl.FRAGMENT_SHADER);
        if (!vs || !fs) return false;

        gl.shaderSource(vs, VERT_SRC);
        gl.compileShader(vs);
        if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) return false;

        gl.shaderSource(fs, FRAG_SRC);
        gl.compileShader(fs);
        if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) return false;

        const prog = gl.createProgram();
        if (!prog) return false;
        gl.attachShader(prog, vs);
        gl.attachShader(prog, fs);
        gl.linkProgram(prog);
        if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return false;

        const vao = gl.createVertexArray();
        const buf = gl.createBuffer();
        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, buf);
        gl.bufferData(
            gl.ARRAY_BUFFER,
            new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
            gl.STATIC_DRAW
        );
        const loc = gl.getAttribLocation(prog, 'a_pos');
        gl.enableVertexAttribArray(loc);
        gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

        const tex = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

        this.program = prog;
        this.vao = vao;
        this.texture = tex;
        return true;
    }

    /**
     * Present an RGBA frame (or source ImageData) to the viewport canvas with zero intermediate DOM copies.
     */
    presentRgba(rgba: Uint8ClampedArray, width: number, height: number): void {
        if (this.canvas.width !== width || this.canvas.height !== height) {
            this.canvas.width = width;
            this.canvas.height = height;
        }

        if (this.gl && this.program && this.texture && this.vao) {
            const gl = this.gl;
            gl.viewport(0, 0, width, height);
            gl.bindTexture(gl.TEXTURE_2D, this.texture);
            const u8 = new Uint8Array(rgba.buffer, rgba.byteOffset, rgba.byteLength);
            if (this.texW !== width || this.texH !== height) {
                gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, u8);
                this.texW = width;
                this.texH = height;
            } else {
                gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, u8);
            }
            gl.useProgram(this.program);
            gl.bindVertexArray(this.vao);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
            return;
        }

        const ctx = this.canvas.getContext('2d');
        if (ctx) {
            const imgData = new ImageData(new Uint8ClampedArray(rgba), width, height);
            ctx.putImageData(imgData, 0, 0);
        }
    }

    dispose(): void {
        if (this.gl) {
            if (this.texture) this.gl.deleteTexture(this.texture);
            if (this.program) this.gl.deleteProgram(this.program);
            if (this.vao) this.gl.deleteVertexArray(this.vao);
        }
        this.gl = null;
        this.texture = null;
        this.program = null;
        this.vao = null;
    }
}
