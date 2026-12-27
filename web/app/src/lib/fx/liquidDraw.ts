/**
 * Paint a `LiquidPicture` the way the still SVG paints the same liquid: the
 * engine's colour in the body, a neutral depth ramp over it, the silhouette
 * dark at its edge and a lens for the surface. The two pictures have to
 * agree, because one hands over to the other.
 */

import { layerHeight, type Glassware } from "../glassware";
import { profileFor } from "./glassProfile";
import { glassLight } from "./glassLight";
import { DYE_CELL, VEIL } from "./liquidMix";
import type { LiquidPicture } from "./liquidMotion";
import { below, downIn, liquidDepth, outlineOf, surfaceEnds, type Point } from "./liquidShape";
import type { Srgb } from "./liquidState";

export interface LiquidLook {
  edge: string;
  shine: string;
  line: string;
  specular: string;
  depth: string;
  wall: string;
  core: string;
  surface: string;
}

type Ctx = CanvasRenderingContext2D;

const css = (c: Srgb, alpha = 1): string => `rgba(${c[0].toFixed(0)},${c[1].toFixed(0)},${c[2].toFixed(0)},${alpha.toFixed(3)})`;

function trace(ctx: Ctx, points: readonly Point[]): void {
  points.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
}

function closed(ctx: Ctx, points: readonly Point[]): void {
  ctx.beginPath();
  trace(ctx, points);
  ctx.closePath();
}

/** The mixing field, scaled up smoothly; one scratch canvas per vessel. */
export class MixImage {
  private canvas: HTMLCanvasElement | null = null;
  private image: ImageData | null = null;

  render(picture: LiquidPicture, tops: readonly number[]): HTMLCanvasElement | null {
    const { mix, palettes } = picture;
    if (!mix || palettes.length === 0) return null;
    this.canvas ??= document.createElement("canvas");
    if (this.canvas.width !== mix.w || this.canvas.height !== mix.h || !this.image) {
      this.canvas.width = mix.w;
      this.canvas.height = mix.h;
      this.image = new ImageData(mix.w, mix.h);
    }
    mix.paint(this.image.data, palettes.map((colours, i) => ({ colours, top: tops[i] ?? 0 })));
    this.canvas.getContext("2d")?.putImageData(this.image, 0, 0);
    return this.canvas;
  }
}

/** Fraction of `token` that shows, for a stroke or fill made of a theme colour. */
function withAlpha(ctx: Ctx, alpha: number, paint: () => void): void {
  const before = ctx.globalAlpha;
  ctx.globalAlpha = before * alpha;
  paint();
  ctx.globalAlpha = before;
}

/** The still picture's `vdepth` ramp, along whichever way is down. */
function shade(ctx: Ctx, look: LiquidLook, from: Point, to: Point): void {
  const ramp = (colour: string, stops: readonly [number, number][]): void => {
    // A stop can carry its own alpha only as part of a colour, so each ramp
    // is laid as strips would be: one gradient per token, masked by alpha.
    const gradient = ctx.createLinearGradient(from[0], from[1], to[0], to[1]);
    for (const [at, alpha] of stops) gradient.addColorStop(at, fade(colour, alpha));
    ctx.fillStyle = gradient;
    ctx.fill();
  };
  ramp(look.specular, [[0, 0.18], [0.08, 0.07], [0.3, 0], [1, 0]]);
  ramp(look.depth, [[0, 0], [0.3, 0], [0.68, 0.07], [1, 0.2]]);
}

/** `#rrggbb` or `rgb()` with an alpha; what a 2D context reports back. */
export function fade(colour: string, alpha: number): string {
  const hex = /^#([0-9a-f]{6})/i.exec(colour)?.[1];
  if (hex) return `rgba(${parseInt(hex.slice(0, 2), 16)},${parseInt(hex.slice(2, 4), 16)},${parseInt(hex.slice(4, 6), 16)},${alpha})`;
  const parts = colour.match(/[\d.]+/g)?.slice(0, 3);
  return parts?.length === 3 ? `rgba(${parts.join(",")},${alpha})` : `rgba(255,255,255,${alpha})`;
}

function outlineEdge(ctx: Ctx, look: LiquidLook, outline: readonly Point[]): void {
  ctx.strokeStyle = look.edge;
  closed(ctx, outline);
  ctx.lineWidth = 11;
  withAlpha(ctx, 0.1, () => ctx.stroke());
  ctx.lineWidth = 4.2;
  withAlpha(ctx, 0.2, () => ctx.stroke());
}

/** Called inside the same wet clip as the edge, including the instantaneous
 * wave and the plane in a tilted source. */
function refraction(ctx: Ctx, g: Glassware, look: LiquidLook, cloudiness: number): void {
  const light = glassLight(g);
  ctx.fillStyle = look.specular;
  const clarity = 1 - .85 * cloudiness;
  closed(ctx, light.inner.points);
  withAlpha(ctx, .145 * clarity, () => ctx.fill());
  closed(ctx, light.outer.points);
  withAlpha(ctx, .285 * clarity, () => ctx.fill());
}

function lens(ctx: Ctx, look: LiquidLook, near: readonly Point[], far: readonly Point[]): void {
  ctx.beginPath();
  trace(ctx, near);
  for (let i = far.length - 1; i >= 0; i -= 1) ctx.lineTo(far[i]![0], far[i]![1]);
  ctx.closePath();
  ctx.fillStyle = look.shine;
  withAlpha(ctx, 0.46, () => ctx.fill());
  ctx.strokeStyle = look.shine;
  ctx.lineWidth = 0.6;
  withAlpha(ctx, 0.8, () => ctx.stroke());
  ctx.beginPath();
  trace(ctx, near);
  ctx.strokeStyle = look.edge;
  ctx.lineWidth = 0.9;
  withAlpha(ctx, 0.55, () => ctx.stroke());
}

const RIBS = 40;

/** The still picture's `vglass` stops: what is seen THROUGH the liquid. */
export const GLASS_TINT: readonly (readonly ["wall" | "specular" | "core", number, number])[] = [
  ["wall", 0, 0.3], ["wall", 0.05, 0.19], ["wall", 0.11, 0.09],
  ["specular", 0.17, 0.3], ["specular", 0.23, 0.08],
  ["core", 0.34, 0.03], ["core", 0.62, 0.04],
  ["wall", 0.79, 0.1], ["wall", 0.9, 0.18], ["wall", 1, 0.3],
];

/** The empty glass, under the liquid as the still picture has it. */
function drawGlass(ctx: Ctx, look: LiquidLook, outline: readonly Point[]): void {
  const xs = outline.map(([x]) => x);
  const gradient = ctx.createLinearGradient(Math.min(...xs), 0, Math.max(...xs), 0);
  for (const [token, at, alpha] of GLASS_TINT) gradient.addColorStop(at, fade(look[token], alpha));
  closed(ctx, outline);
  ctx.fillStyle = gradient;
  ctx.fill();
}

export function drawLiquid(ctx: Ctx, geometry: Glassware, picture: LiquidPicture, look: LiquidLook, image: MixImage): void {
  const outline = outlineOf(geometry);
  const tilted = Math.abs(picture.tilt) > 0.004 || Math.abs(picture.lag) > 0.004;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  drawGlass(ctx, look, outline);
  if (picture.height > (tilted ? 0 : .05)) {
    if (tilted) drawTilted(ctx, geometry, picture, look, outline);
    else drawUpright(ctx, geometry, picture, look, outline, image);
  }
  if (picture.head && picture.head.volumeL > 0 && picture.height > 0) {
    drawMovingHead(ctx, geometry, picture, look, outline, picture.head);
  }
  if (picture.falling) drawFalling(ctx, picture, look);
  const colour = picture.dropColour;
  for (const drop of picture.drops) {
    const stretch = Math.min(1.7, 1 + Math.abs(drop.vy) / 900);
    ctx.beginPath();
    ctx.ellipse(drop.x, drop.y, drop.r / Math.sqrt(stretch), drop.r * stretch, 0, 0, Math.PI * 2);
    ctx.fillStyle = css(colour, 0.92);
    ctx.fill();
    ctx.strokeStyle = look.edge;
    ctx.lineWidth = 0.35;
    withAlpha(ctx, 0.45, () => ctx.stroke());
  }
  for (const grain of picture.grains) {
    ctx.save();
    ctx.translate(grain.x, grain.y);
    ctx.rotate(grain.turn);
    ctx.fillStyle = css(picture.grainColour, Math.max(0, grain.fade));
    ctx.strokeStyle = fade(look.edge, 0.35 * Math.max(0, grain.fade));
    ctx.lineWidth = 0.22;
    ctx.beginPath();
    ctx.rect(-grain.r, -grain.r * 0.7, grain.r * 2, grain.r * 1.4);
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }
}

/** The two interfaces displace actual volumes in the turned solid of
 * revolution. Keep the cells clipped at the walls and the liquid, including
 * at angles beyond horizontal. A fixed sequence keeps them stable on replay. */
function drawMovingHead(ctx: Ctx, g: Glassware, picture: LiquidPicture, look: LiquidLook,
  outline: readonly Point[], head: NonNullable<LiquidPicture["head"]>): void {
  const d = downIn(picture.tilt + picture.lag);
  const fill = g.heightToVolume(picture.height / g.fh);
  const bottom = liquidDepth(g, d, fill);
  const top = liquidDepth(g, d, fill + head.volumeL / g.fullAtL);
  const band = below(below(outline, d, top), [-d[0], -d[1]], -bottom);
  if (band.length < 3 || bottom - top < .02) return;
  ctx.save();
  closed(ctx, band);
  ctx.fillStyle = css(head.colour, .82);
  ctx.fill();
  ctx.clip();
  const axis = band.map(([x, y]) => x * d[1] - y * d[0]);
  const start = Math.min(...axis);
  const span = Math.max(...axis) - start;
  const count = Math.min(196, Math.ceil(span * (bottom - top) / 13));
  ctx.strokeStyle = look.specular;
  ctx.lineWidth = .37;
  for (let i = 1; i <= count; i++) {
    const s = start + span * ((i * .618034) % 1);
    const u = (i * .414214) % 1;
    const depth = top + u * (bottom - top);
    const x = s * d[1] + depth * d[0], y = depth * d[1] - s * d[0];
    const radius = .6 + ((i * .732051) % 1) * (2.1 - u);
    ctx.beginPath();
    ctx.ellipse(x, y, radius, radius, 0, 0, 2 * Math.PI);
    ctx.fillStyle = fade(look.edge, .12);
    ctx.fill();
    ctx.beginPath();
    ctx.ellipse(x, y, radius, radius, -picture.tilt, 3.45, 4.85);
    ctx.stroke();
  }
  outlineEdge(ctx, look, outline);
  ctx.restore();
}

function drawTilted(ctx: Ctx, geometry: Glassware, picture: LiquidPicture, look: LiquidLook, outline: readonly Point[]): void {
  const down = downIn(picture.tilt + picture.lag);
  const fill = geometry.heightToVolume(picture.height / geometry.fh);
  let held = 0;
  let floor: number | null = null;
  let top = 0;
  const surfaces: number[] = [];
  for (const layer of picture.layers) {
    held += layer.share;
    top = liquidDepth(geometry, down, fill * held);
    let body = below(outline, down, top);
    if (floor !== null) body = below(body, [-down[0], -down[1]], -floor);
    if (body.length >= 3) {
      closed(ctx, body);
      ctx.fillStyle = css(layer.colour, layer.opacity);
      ctx.fill();
    }
    floor = top;
    surfaces.push(top);
  }
  const body = below(outline, down, top);
  if (body.length < 3) return;
  const deepest = Math.max(...body.map(([x, y]) => x * down[0] + y * down[1]));
  const middle: Point = [50 * down[1] * down[1] - 64 * down[0] * down[1], 64 * down[0] * down[0] - 50 * down[0] * down[1]];
  const along = (depth: number): Point => [middle[0] + down[0] * depth, middle[1] + down[1] * depth];
  ctx.save();
  closed(ctx, body);
  if (picture.cloudiness > 0.01) {
    ctx.fillStyle = css(picture.cloud, VEIL * picture.cloudiness);
    ctx.fill();
  }
  shade(ctx, look, along(top), along(deepest));
  ctx.clip();
  outlineEdge(ctx, look, outline);
  refraction(ctx, geometry, look, picture.cloudiness);
  ctx.restore();
  for (const depth of surfaces) {
    const ends = surfaceEnds(outline, down, depth);
    if (!ends) continue;
    const [a, b] = ends;
    const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const dip = Math.min(2.6, (deepest - depth) * 0.45, length * 0.09);
    const rib = (share: number, sag: number): Point => {
      const bow = 4 * share * (1 - share) * sag;
      return [a[0] + (b[0] - a[0]) * share + down[0] * bow, a[1] + (b[1] - a[1]) * share + down[1] * bow];
    };
    const line = (sag: number): Point[] => Array.from({ length: 17 }, (_, i) => rib(i / 16, sag));
    ctx.save();
    closed(ctx, outline);
    ctx.clip();
    lens(ctx, look, line(dip), line(-dip * 0.6));
    ctx.restore();
  }
}

function drawUpright(ctx: Ctx, geometry: Glassware, picture: LiquidPicture, look: LiquidLook, outline: readonly Point[], image: MixImage): void {
  const glass = profileFor(geometry);
  const { vortex, waves } = picture;
  // Liquid drawn down the middle stands higher at the walls.
  const raise = vortex ? Math.min(Math.max(0, picture.surfaceY - glass.rimY), vortex.depth * 0.12) : 0;
  const tops: number[] = [];
  let held = 0;
  for (const layer of picture.layers) {
    held += layer.share;
    tops.push(geometry.by - layerHeight(geometry, picture.height, held));
  }
  const ribbon = (at: number, sag: number, damp: number, lift: number): Point[] => {
    const l = glass.left(at + 0.5);
    const r = glass.right(at + 0.5);
    return Array.from({ length: RIBS + 1 }, (_, i) => {
      const s = i / RIBS;
      return [l + (r - l) * s, at - lift + 4 * s * (1 - s) * sag + waves.at(s) * damp] as Point;
    });
  };
  const wetTop = ribbon(picture.surfaceY, 0, 1, raise);
  const bodyBelow = (top: readonly Point[]): void => {
    ctx.beginPath();
    trace(ctx, top);
    ctx.lineTo(112, geometry.by + 2);
    ctx.lineTo(-12, geometry.by + 2);
    ctx.closePath();
  };
  ctx.save();
  closed(ctx, outline);
  ctx.clip();
  const spread = image.render(picture, tops);
  ctx.save();
  bodyBelow(wetTop);
  ctx.clip();
  // Submerged streaks are seen through the dye and cloud, even while the
  // colour is spreading. Reflections on the hollow are painted above them.
  if (vortex) drawStreaks(ctx, geometry, picture, look);
  if (spread && picture.mix) {
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(spread, picture.mix.x0, picture.mix.y0, picture.mix.w * DYE_CELL, picture.mix.h * DYE_CELL);
  } else {
    let floor = geometry.by + 2;
    picture.layers.forEach((layer, i) => {
      const last = i === picture.layers.length - 1;
      const top = last ? glass.rimY : tops[i]!;
      ctx.fillStyle = css(layer.colour, layer.opacity);
      ctx.fillRect(-12, top, 124, floor - top);
      floor = top;
    });
  }
  ctx.restore();
  bodyBelow(wetTop);
  // While the change spreads, the cloud is part of what spreads.
  if (!spread && picture.cloudiness > 0.01) {
    ctx.fillStyle = css(picture.cloud, VEIL * picture.cloudiness);
    ctx.fill();
  }
  shade(ctx, look, [50, picture.surfaceY - raise], [50, geometry.by]);
  ctx.save();
  ctx.clip();
  outlineEdge(ctx, look, outline);
  refraction(ctx, geometry, look, picture.cloudiness);
  ctx.restore();
  picture.layers.forEach((layer, i) => {
    const top = i === picture.layers.length - 1;
    // An interface that is being stirred through has no surface to draw; its
    // lens comes back as it settles, so nothing appears at the hand-over.
    const calm = top ? 1 : Math.max(0, 1 - (picture.mix?.stirred ?? 0) / 3);
    if (calm <= 0) return;
    ctx.save();
    ctx.globalAlpha *= calm;
    const dip = Math.min(2.6, picture.height * layer.share * 0.45, (glass.right(tops[i]!) - glass.left(tops[i]!)) * 0.09);
    lens(ctx, look,
      ribbon(tops[i]!, dip, top ? 1 : 0.4, top ? raise : 0),
      ribbon(tops[i]!, -dip * 0.6, top ? 0.55 : 0.2, top ? raise : 0));
    ctx.restore();
  });
  if (vortex) drawVortex(ctx, geometry, picture, look, raise);
  ctx.restore();
  if (picture.bar) drawBar(ctx, geometry, picture.bar, look);
}

/** Lines carried around below the deepest part of the hollow. */
function drawStreaks(ctx: Ctx, geometry: Glassware, picture: LiquidPicture, look: LiquidLook): void {
  const vortex = picture.vortex!;
  const glass = profileFor(geometry);
  const top = picture.surfaceY + vortex.depth;
  const turn = vortex.turn * 0.35;
  ctx.lineWidth = 0.75;
  for (let i = 0; i < 4; i += 1) {
    const y = top + (geometry.by - top) * (0.14 + 0.2 * i);
    // At a rounded floor the bore can close to a point. Leave room for
    // the stroke and fade it as either dimension runs out.
    const width = (glass.right(y) - glass.left(y)) / 2 - 3;
    const room = Math.min(y - top, geometry.by - y) - ctx.lineWidth / 2;
    if (width <= 0 || room <= 0) continue;
    const radius = width * (0.92 - 0.16 * ((i * 2) % 3));
    const arc = (rx: number, phase: number, span: number, alpha: number): void => {
      const ry = Math.min(room, Math.max(0.5, rx * 0.15));
      ctx.beginPath();
      ctx.ellipse(50, y, rx, ry, 0, phase, phase + span);
      withAlpha(ctx, alpha * vortex.strength * Math.min(1, rx, ry / 0.5), () => ctx.stroke());
    };
    ctx.strokeStyle = i % 2 ? look.edge : look.shine;
    arc(radius, turn * (0.8 - 0.1 * i) + i * 1.7, 1.25, i % 2 ? 0.2 : 0.4);
    arc(radius * 0.72, turn + i * 2.9 + 3, 0.9, i % 2 ? 0.16 : 0.32);
  }
}

/** The hollow and its surface reflections. */
function drawVortex(ctx: Ctx, geometry: Glassware, picture: LiquidPicture, look: LiquidLook, raise: number): void {
  const vortex = picture.vortex!;
  const glass = profileFor(geometry);
  const top = picture.surfaceY - raise;
  const half = (glass.right(top + 0.5) - glass.left(top + 0.5)) / 2;
  const reach = vortex.depth + raise;
  if (half <= 0 || reach <= 1.2) return;
  const edge = 1 / (1 + (half / vortex.radius) ** 2);
  const drop = (x: number): number => (reach * (1 / (1 + (x / vortex.radius) ** 2) - edge)) / (1 - edge);
  ctx.beginPath();
  for (let i = 0; i <= RIBS; i += 1) {
    const x = -half + (2 * half * i) / RIBS;
    if (i === 0) ctx.moveTo(50 + x, top + drop(x));
    else ctx.lineTo(50 + x, top + drop(x));
  }
  ctx.closePath();
  // Less liquid stands behind the hollow, so less colour is seen there.
  ctx.save();
  ctx.globalCompositeOperation = "destination-out";
  withAlpha(ctx, 0.5, () => { ctx.fillStyle = "#000"; ctx.fill(); });
  ctx.restore();
  ctx.fillStyle = look.shine;
  withAlpha(ctx, 0.13, () => ctx.fill());
  ctx.strokeStyle = look.edge;
  ctx.lineWidth = 0.8;
  withAlpha(ctx, 0.5, () => ctx.stroke());

  const turn = vortex.turn * 0.35;
  ctx.strokeStyle = look.shine;
  ctx.lineWidth = 0.75;
  for (let i = 0; i < 5; i += 1) {
    const share = (i + 0.5) / 5;
    const rx = Math.min(half * 0.96, vortex.radius * Math.sqrt(Math.max(0, 1 / (share * (1 - edge) + edge) - 1)));
    const phase = turn * (1 + share) + i * 2.1;
    ctx.beginPath();
    ctx.ellipse(50, top + reach * share, rx, Math.max(0.5, rx * 0.15), 0, phase, phase + 1.9);
    withAlpha(ctx, 0.62 * vortex.strength, () => ctx.stroke());
  }
}

/** A stirrer bar seen from the side: its length comes and goes as it turns. */
function drawBar(ctx: Ctx, geometry: Glassware, bar: NonNullable<LiquidPicture["bar"]>, look: LiquidLook): void {
  const y = geometry.by - 3;
  const ghosts = Math.max(1, Math.min(5, Math.round(bar.sweep / 0.12)));
  for (let i = 0; i < ghosts; i += 1) {
    const half = Math.abs(Math.cos(bar.turn - (bar.sweep * i) / ghosts)) * bar.half + 1.8;
    ctx.beginPath();
    ctx.roundRect(50 - half, y - 1.8, half * 2, 3.6, 1.8);
    ctx.fillStyle = look.surface;
    ctx.strokeStyle = look.line;
    ctx.lineWidth = 0.7;
    withAlpha(ctx, ghosts === 1 ? 1 : 0.55 / Math.sqrt(ghosts) + 0.12, () => { ctx.fill(); ctx.stroke(); });
  }
}

function drawFalling(ctx: Ctx, picture: LiquidPicture, look: LiquidLook): void {
  const { x, top, colour, points } = picture.falling!;
  const side = (sign: number): Point[] => points.map(p => [x + p.x + sign * p.half, top + p.y]);
  const right = side(1);
  closed(ctx, [...side(-1), ...right.reverse()]);
  const gradient = ctx.createLinearGradient(0, top, 0, top + 18);
  gradient.addColorStop(0, css(colour, 0));
  gradient.addColorStop(1, css(colour, 0.86));
  ctx.fillStyle = gradient;
  ctx.fill();
  const rim = ctx.createLinearGradient(0, top, 0, top + 18);
  rim.addColorStop(0, fade(look.edge, 0));
  rim.addColorStop(1, fade(look.edge, 0.42));
  ctx.strokeStyle = rim;
  ctx.lineWidth = 0.45;
  ctx.stroke();
}
