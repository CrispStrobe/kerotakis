import { describe, expect, it } from "vitest";
import { KINDS, type Glassware } from "../glassware";
import { profileFor } from "./glassProfile";
import { downIn, tiltedShare } from "./liquidShape";
import { drawLiquid, MixImage, type LiquidLook } from "./liquidDraw";
import { liquidOpacity } from "./liquidMix";
import type { LiquidPicture } from "./liquidMotion";
import { SurfaceWaves } from "./surfaceWaves";

const look: LiquidLook = {
  edge: "#222222", shine: "#ffffff", line: "#111111", specular: "#ffffff",
  depth: "#000000", wall: "#222222", core: "#eeeeee", surface: "#ffffff",
};

interface Mark { y: number; rx: number; ry: number; lineWidth: number; alpha: number }

/** Record ellipse strokes on either side of the liquid colour pass. */
function stirred(geometry: Glassware, height: number, strength = 1) {
  const colour = [20, 0, 231] as const;
  const depth = Math.min(8, height * 0.72) * strength;
  const picture: LiquidPicture = {
    height, surfaceY: geometry.by - height, tilt: 0, lag: 0, cloudiness: 0, cloud: colour,
    layers: [{ share: 1, colour, opacity: liquidOpacity(colour) }], mix: null, palettes: [],
    waves: new SurfaceWaves(), vortex: { depth, radius: 3, turn: 1, strength }, bar: null,
    falling: null, drops: [], dropColour: colour, grains: [], grainColour: colour,
    awaiting: false, landed: [], aloft: false,
  };
  const submerged: Mark[] = [], surface: Mark[] = [];
  let marks = submerged;
  let arc: Pick<Mark, "y" | "rx" | "ry"> | undefined;
  const ctx = {
    globalAlpha: 1, lineWidth: 1,
    save() {}, restore() {}, moveTo() {}, lineTo() {}, closePath() {}, clip() {}, fill() {},
    createLinearGradient: () => ({ addColorStop() {} }),
    fillRect() { marks = surface; },
    beginPath() { arc = undefined; },
    ellipse(_x: number, y: number, rx: number, ry: number) {
      if (!(rx > 0 && ry > 0)) throw new RangeError("Invalid stir ellipse");
      arc = { y, rx, ry };
    },
    stroke() {
      if (arc) marks.push({ ...arc, lineWidth: this.lineWidth, alpha: this.globalAlpha });
    },
  };
  drawLiquid(ctx as unknown as CanvasRenderingContext2D, geometry, picture, look, new MixImage());
  return { submerged, surface, hollow: picture.surfaceY + depth };
}

describe("stirring in a changing fill", () => {
  it("lets a trace drain to a rounded point without trying to paint through the floor", () => {
    const tube = KINDS.tube!;
    expect(stirred(tube, 0.2).submerged).toHaveLength(0);
    expect(stirred(tube, 6).submerged.length).toBeGreaterThan(0);
  });

  it.each(Object.keys(KINDS))("fits the submerged strokes inside the liquid in a %s", (kind) => {
    const geometry = KINDS[kind]!;
    const glass = profileFor(geometry);
    for (const height of [0.1, 0.7, 2, 4, 6, 12, geometry.fh]) {
      const { submerged, hollow } = stirred(geometry, height);
      for (const { y, rx, ry, lineWidth } of submerged) {
        expect(y - ry - lineWidth / 2).toBeGreaterThanOrEqual(hollow - 1e-8);
        expect(y + ry + lineWidth / 2).toBeLessThanOrEqual(geometry.by + 1e-8);
        expect(2 * rx + lineWidth).toBeLessThan(glass.right(y) - glass.left(y));
      }
    }
  });

  it("puts the dye over the submerged lines and under the reflections as the spin fades", () => {
    const strong = stirred(KINDS.beaker!, 60);
    const weak = stirred(KINDS.beaker!, 60, 0.5);
    for (const layer of ["submerged", "surface"] as const) {
      expect(strong[layer].length).toBeGreaterThan(0);
      expect(weak[layer].length).toBe(strong[layer].length);
      strong[layer].forEach(({ y, alpha }, i) => {
        expect(y > strong.hollow).toBe(layer === "submerged");
        expect(alpha).toBeGreaterThan(0);
        expect(weak[layer][i]!.alpha).toBeCloseTo(alpha / 2);
      });
    }
  });
});

it("draws the two layer boundaries at their cumulative volumes in a tilted flask", () => {
  const g = KINDS.flask!;
  const colour = [20, 0, 231] as const;
  const height = g.fh * g.volumeToHeight(.55);
  const picture: LiquidPicture = {
    height, surfaceY: g.by - height, tilt: 1.24, lag: 0, cloudiness: 0, cloud: colour,
    layers: [{ share: .6, colour, opacity: .8 }, { share: .4, colour: [249, 192, 40], opacity: .9 }],
    mix: null, palettes: [], waves: new SurfaceWaves(), vortex: null, bar: null,
    falling: null, drops: [], dropColour: colour, grains: [], grainColour: colour,
    awaiting: false, landed: [], aloft: true,
  };
  const down = downIn(picture.tilt);
  const depth = (x: number, y: number) => x * down[0] + y * down[1];
  const tops: number[] = [];
  let top = Infinity;
  const ctx = {
    globalAlpha: 1, fillStyle: "",
    save() {}, restore() {}, closePath() {}, clip() {}, stroke() {},
    createLinearGradient: () => ({ addColorStop() {} }),
    beginPath() { top = Infinity; },
    moveTo(x: number, y: number) { top = depth(x, y); },
    lineTo(x: number, y: number) { top = Math.min(top, depth(x, y)); },
    fill() {
      if (typeof this.fillStyle === "string" && this.fillStyle.startsWith("rgba(")) tops.push(top);
    },
  };
  drawLiquid(ctx as unknown as CanvasRenderingContext2D, g, picture, look, new MixImage());
  expect(tops.length).toBe(2);
  expect(tiltedShare(g, down, tops[0]!)).toBeCloseTo(.33, 5);
  expect(tiltedShare(g, down, tops[1]!)).toBeCloseTo(.55, 5);
});
