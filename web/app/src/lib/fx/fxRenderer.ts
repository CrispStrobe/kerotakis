/**
 * One WebGL2 context for every vessel on the bench.
 *
 * Browsers cap live WebGL contexts at around sixteen, and a bench can hold
 * more glassware than that. So there is a single off-screen canvas, each
 * vessel renders its frame into it, and copies the result into its own 2-D
 * canvases. No simulation state lives here and nothing is ever read back.
 */

import {
  FILM_INDEX,
  FOAM_CELL_FRAGMENT,
  FOAM_DENSITY_FRAGMENT,
  FOAM_SHADE_FRAGMENT,
  FOAM_VERTEX,
  SCREEN_VERTEX,
  SPRITE_FRAGMENT,
  SPRITE_VERTEX,
} from "./fxShaders";
import type { FoamSim } from "./foamSim";
import { SPRITE_FLOATS, type SpriteBatch } from "./spriteBatch";

export interface FxView {
  /** Rectangle rendered, in viewBox units. */
  x: number;
  y: number;
  width: number;
  height: number;
  /** Pixels per unit. */
  scale: number;
}

export interface FoamLook {
  /** The scene's foam colour, 0-1. */
  tint: readonly [number, number, number];
  /** 0 fresh and wet … 1 old and drained. */
  age: number;
  benchY: number;
}

export type Rgb = readonly [number, number, number];

/** Normal-incidence phase (radians) for a round trip through a wet
 * film. The optical thickness scale is illustrative. Reuse the foam's
 * drainage age so pausing and replaying never changes its colours. */
export function foamFilmPhase(age: number): Rgb {
  const drained = Number.isFinite(age) ? Math.min(1, Math.max(0, age)) : 0;
  const thicknessNm = 480 / (1 + 3 * drained);
  const phaseNm = 4 * Math.PI * FILM_INDEX * thicknessNm;
  return [phaseNm / 650, phaseNm / 530, phaseNm / 460];
}

/** Vapour is lit against the room, so its two tones follow the theme. */
export interface VapourLook {
  lit: Rgb;
  dim: Rgb;
}

type Program = { program: WebGLProgram; at: (name: string) => WebGLUniformLocation | null };

const DENSITY_DIVISOR = 3;
const MAX_INSTANCES = 4096;
const FOAM_FLOATS = 5; // x, y, radius, tag, billow

/** Separate the exact viewport from the reusable storage behind it. A jet
 * rises a pixel or two per frame. Rounding storage up in tiles avoids
 * rebuilding every texture, framebuffer and canvas for each of those pixels.
 * The viewport and blit must still agree exactly, even at fractional DPR. */
export function frameSize(view: FxView) {
  const width = Math.max(1, Math.round(view.width * view.scale));
  const height = Math.max(1, Math.round(view.height * view.scale));
  const tile = 64;
  return {
    width, height,
    storageWidth: Math.ceil(width / tile) * tile,
    storageHeight: Math.ceil(height / tile) * tile,
  };
}

export class FxRenderer {
  readonly canvas: HTMLCanvasElement | OffscreenCanvas;
  lost = false;
  private readonly gl: WebGL2RenderingContext;
  private readonly cell: Program;
  private readonly density: Program;
  private readonly shade: Program;
  private readonly sprite: Program;
  private readonly foamArray: WebGLVertexArrayObject;
  private readonly spriteArray: WebGLVertexArrayObject;
  private readonly screenArray: WebGLVertexArrayObject;
  private readonly foamBuffer: WebGLBuffer;
  private readonly spriteBuffer: WebGLBuffer;
  private readonly foamData = new Float32Array(MAX_INSTANCES * FOAM_FLOATS);
  private targets: {
    width: number;
    height: number;
    cells: WebGLFramebuffer;
    density: WebGLFramebuffer;
    textures: WebGLTexture[];
    depth: WebGLRenderbuffer;
  } | null = null;

  constructor(canvas: HTMLCanvasElement | OffscreenCanvas) {
    this.canvas = canvas;
    const gl = canvas.getContext("webgl2", {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: "low-power",
    }) as WebGL2RenderingContext | null;
    if (!gl) throw new Error("webgl2 unavailable");
    // Centre offsets need more than eight bits; without a float target the
    // cell pass cannot exist and the SVG layer stays in charge.
    if (!gl.getExtension("EXT_color_buffer_float") && !gl.getExtension("EXT_color_buffer_half_float")) {
      throw new Error("float render targets unavailable");
    }
    this.gl = gl;
    canvas.addEventListener("webglcontextlost", (event) => {
      event.preventDefault();
      this.lost = true;
    });
    this.cell = this.link(FOAM_VERTEX, FOAM_CELL_FRAGMENT);
    this.density = this.link(FOAM_VERTEX, FOAM_DENSITY_FRAGMENT);
    this.shade = this.link(SCREEN_VERTEX, FOAM_SHADE_FRAGMENT);
    this.sprite = this.link(SPRITE_VERTEX, SPRITE_FRAGMENT);

    const corners = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const array = (buffer: WebGLBuffer | null, stride: number, sizes: number[]): WebGLVertexArrayObject => {
      const vao = gl.createVertexArray()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, corners);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      let offset = 0;
      sizes.forEach((size, index) => {
        gl.enableVertexAttribArray(index + 1);
        gl.vertexAttribPointer(index + 1, size, gl.FLOAT, false, stride * 4, offset * 4);
        gl.vertexAttribDivisor(index + 1, 1);
        offset += size;
      });
      return vao;
    };
    this.foamBuffer = gl.createBuffer()!;
    this.spriteBuffer = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.foamBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, this.foamData.byteLength, gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.spriteBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, MAX_INSTANCES * SPRITE_FLOATS * 4, gl.DYNAMIC_DRAW);
    this.foamArray = array(this.foamBuffer, FOAM_FLOATS, [4, 1]);
    this.spriteArray = array(this.spriteBuffer, SPRITE_FLOATS, [4, 4, 4]);
    this.screenArray = array(null, 0, []);
  }

  private link(vertex: string, fragment: string): Program {
    const { gl } = this;
    const compile = (type: number, source: string): WebGLShader => {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        throw new Error(`fx shader: ${gl.getShaderInfoLog(shader) ?? "context lost"}`);
      }
      return shader;
    };
    const program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, vertex));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fragment));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(`fx program: ${gl.getProgramInfoLog(program) ?? "context lost"}`);
    }
    const locations = new Map<string, WebGLUniformLocation | null>();
    return {
      program,
      at: (name) => {
        if (!locations.has(name)) locations.set(name, gl.getUniformLocation(program, name));
        return locations.get(name) ?? null;
      },
    };
  }

  /** Render targets only ever grow; frames use the corner they need. */
  private ensureTargets(width: number, height: number): NonNullable<FxRenderer["targets"]> {
    const { gl } = this;
    if (this.targets && this.targets.width >= width && this.targets.height >= height) return this.targets;
    const w = Math.max(width, this.targets?.width ?? 0);
    const h = Math.max(height, this.targets?.height ?? 0);
    if (this.targets) {
      this.targets.textures.forEach((texture) => gl.deleteTexture(texture));
      gl.deleteFramebuffer(this.targets.cells);
      gl.deleteFramebuffer(this.targets.density);
      gl.deleteRenderbuffer(this.targets.depth);
    }
    const texture = (tw: number, th: number, filter: number): WebGLTexture => {
      const t = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA16F, tw, th);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return t;
    };
    const cellTexture = texture(w, h, gl.NEAREST);
    const densityTexture = texture(Math.ceil(w / DENSITY_DIVISOR), Math.ceil(h / DENSITY_DIVISOR), gl.LINEAR);
    const depth = gl.createRenderbuffer()!;
    gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
    const cells = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, cells);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, cellTexture, 0);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
    const complete = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    const density = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, density);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, densityTexture, 0);
    if (!complete || gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      throw new Error("fx render targets incomplete");
    }
    this.targets = { width: w, height: h, cells, density, textures: [cellTexture, densityTexture], depth };
    return this.targets;
  }

  /** Pixel size of a view, and a canvas at least that large. */
  private frame(view: FxView) {
    const size = frameSize(view);
    if (this.canvas.width < size.width) this.canvas.width = size.storageWidth;
    if (this.canvas.height < size.height) this.canvas.height = size.storageHeight;
    return size;
  }

  /**
   * Draw the foam into the shared canvas. The frame occupies the canvas's
   * bottom-left corner, GL's origin; `blit` knows that.
   */
  drawFoam(sim: FoamSim, view: FxView, look: FoamLook, shade: Rgb): void {
    const { gl, foamData } = this;
    const { width, height, storageWidth, storageHeight } = this.frame(view);
    const targets = this.ensureTargets(storageWidth, storageHeight);
    const count = Math.min(sim.count, MAX_INSTANCES);
    for (let i = 0; i < count; i += 1) {
      const offset = i * FOAM_FLOATS;
      foamData[offset] = sim.x[i]!;
      foamData[offset + 1] = sim.y[i]!;
      foamData[offset + 2] = sim.r[i]!;
      foamData[offset + 3] = sim.tag[i]!;
      foamData[offset + 4] = sim.lump[i]!;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.foamBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, foamData, 0, count * FOAM_FLOATS);
    gl.bindVertexArray(this.foamArray);

    gl.bindFramebuffer(gl.FRAMEBUFFER, targets.cells);
    gl.viewport(0, 0, width, height);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LESS);
    gl.clearColor(0, 0, 0, 0);
    gl.clearDepth(1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.cell.program);
    gl.uniform4f(this.cell.at("uView"), view.x, view.y, view.width, view.height);
    gl.uniform1f(this.cell.at("uGrow"), 1.72);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);

    const dw = Math.ceil(width / DENSITY_DIVISOR);
    const dh = Math.ceil(height / DENSITY_DIVISOR);
    gl.bindFramebuffer(gl.FRAMEBUFFER, targets.density);
    gl.viewport(0, 0, dw, dh);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(this.density.program);
    gl.uniform4f(this.density.at("uView"), view.x, view.y, view.width, view.height);
    gl.uniform1f(this.density.at("uGrow"), 4.4);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.disable(gl.BLEND);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(this.shade.program);
    targets.textures.forEach((texture, unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
    });
    const u = this.shade.at;
    gl.uniform1i(u("uCell"), 0);
    gl.uniform1i(u("uDensity"), 1);
    gl.uniform4f(u("uView"), view.x, view.y, view.width, view.height);
    gl.uniform2f(u("uSize"), width, height);
    gl.uniform2f(
      u("uTexScale"),
      dw / Math.ceil(targets.width / DENSITY_DIVISOR),
      dh / Math.ceil(targets.height / DENSITY_DIVISOR),
    );
    gl.uniform1f(u("uPx"), view.scale);
    gl.uniform3f(u("uTint"), look.tint[0], look.tint[1], look.tint[2]);
    gl.uniform1f(u("uAge"), look.age);
    gl.uniform3f(u("uFilmPhase"), ...foamFilmPhase(look.age));
    gl.uniform3f(u("uShade"), shade[0], shade[1], shade[2]);
    gl.uniform1f(u("uBench"), look.benchY);
    gl.bindVertexArray(this.screenArray);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindVertexArray(null);
  }

  drawSprites(batch: SpriteBatch, view: FxView, time: number, vapour: VapourLook): void {
    const { gl } = this;
    const { width, height } = this.frame(view);
    const count = Math.min(batch.count, MAX_INSTANCES);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.disable(gl.DEPTH_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    if (count === 0) return;
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.spriteBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, batch.data, 0, count * SPRITE_FLOATS);
    gl.useProgram(this.sprite.program);
    const u = this.sprite.at;
    gl.uniform4f(u("uView"), view.x, view.y, view.width, view.height);
    gl.uniform1f(u("uPx"), view.scale);
    gl.uniform1f(u("uTime"), time);
    gl.uniform3f(u("uVapourLit"), vapour.lit[0], vapour.lit[1], vapour.lit[2]);
    gl.uniform3f(u("uVapourDim"), vapour.dim[0], vapour.dim[1], vapour.dim[2]);
    gl.bindVertexArray(this.spriteArray);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
    gl.bindVertexArray(null);
  }

  /** Copy the last frame drawn for `view` to its place in a vessel canvas. */
  blit(context: CanvasRenderingContext2D, view: FxView, originX: number, originY: number): void {
    const { width, height } = frameSize(view);
    context.drawImage(
      this.canvas as CanvasImageSource,
      0, this.canvas.height - height, width, height,
      Math.round((view.x - originX) * view.scale), Math.round((view.y - originY) * view.scale), width, height,
    );
  }
}

let shared: FxRenderer | null = null;
let refused = false;

/**
 * The bench's renderer, or null where WebGL2 cannot carry it. A refusal is
 * remembered: retrying on every vessel would cost a context each time. A
 * LOST context is not a refusal — the next caller gets a fresh one.
 */
export function sharedFxRenderer(): FxRenderer | null {
  if (shared && !shared.lost) return shared;
  if (refused || typeof document === "undefined") return null;
  try {
    shared = new FxRenderer(document.createElement("canvas"));
    return shared;
  } catch {
    shared = null;
    refused = true;
    return null;
  }
}
