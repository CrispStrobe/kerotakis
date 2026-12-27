import { describe, expect, it } from "vitest";
import { fillHeight, glassFor, KINDS } from "../glassware";
import type { Effect } from "../magnitudes";
import { mulberry32 } from "../random";
import { profileFor } from "./glassProfile";
import { DYE_CELL, LiquidMix, liquidOpacity, LUT_STEPS, palette, pathColour, VEIL, veilAt } from "./liquidMix";
import { LiquidMotion, type LiquidPicture } from "./liquidMotion";
import { areaAtHeight, below, downIn, outlineOf, polygonArea, shownHeight, surfaceDepth } from "./liquidShape";
import { cameFrom, cloudColour, liquidState, sameLiquid, type LiquidState, type Srgb } from "./liquidState";
import { CARRY_MS, drift, fallMs, landed, POUR_MS, poured, pourPlan, pourRoute, resting, stream, tilt } from "./pourMotion";
import { MAX_WAIT_MS, pourRunFor } from "./pourRun";
import { SurfaceWaves } from "./surfaceWaves";
import { EFFECT_WINDOW_MS } from "../magnitudes";

const BLUE: Srgb = [20, 40, 220];
const CLEAR: Srgb = [250, 252, 255];
const AMBER: Srgb = [210, 100, 20];
const wet = (volumeL: number, srgb: Srgb = CLEAR, cloudiness = 0): LiquidState =>
  ({ volumeL, cloudiness, cloud: [240, 242, 245], layers: [{ species: "water", volumeL, srgb }] });
const kinds = Object.keys(KINDS);

const transfer = (source: LiquidState, target: LiquidState, over: Partial<Effect> = {}): Effect => ({
  kind: "pour", at: 1000, magnitude: 0.5, acceptedTransferFraction: 0.5,
  source: 0, target: 1, operation: "pour", liquidBefore: { source, target }, ...over,
});
const beside = (id: number) => ({ kind: "beaker", x: id === 0 ? 0.2 : 0.6 });
const clock = { wall: 1000, frame: 0 };

/** Play to the end; every picture on the way, and the time it stopped. */
function play(motion: LiquidMotion, from = 0, limit = 9000): { pictures: [number, LiquidPicture][]; restAt: number } {
  const pictures: [number, LiquidPicture][] = [];
  for (let at = from; at < limit; at += 1000 / 60) {
    const picture = motion.frame(at);
    if (!picture) return { pictures, restAt: at };
    pictures.push([at, { ...picture, layers: picture.layers.map((layer) => ({ ...layer })) }]);
  }
  throw new Error("the liquid never came to rest");
}

describe("the tilted glass", () => {
  it.each(kinds)("%s holds the same liquid at every angle", (kind) => {
    const outline = outlineOf(KINDS[kind]!);
    const area = polygonArea(outline) * 0.35;
    for (const angle of [-1.4, -0.6, 0, 0.3, 0.9, 1.5]) {
      const down = downIn(angle);
      const body = below(outline, down, surfaceDepth(outline, down, area));
      expect(polygonArea(body)).toBeCloseTo(area, 0);
    }
  });

  it.each(kinds)("%s tips further the less is left, and never spills early", (kind) => {
    const geometry = KINDS[kind]!;
    const plan = pourPlan(geometry, geometry.fullAtL * 0.6, 1, 1);
    for (let i = 1; i < plan.tilts.length; i += 1) expect(plan.tilts[i]!).toBeGreaterThanOrEqual(plan.tilts[i - 1]! - 1e-6);
    expect(plan.tilts[0]!).toBeGreaterThan(0.1);
    const other = pourPlan(geometry, geometry.fullAtL * 0.6, 1, -1);
    expect(other.tilts[0]!).toBeCloseTo(-plan.tilts[0]!, 1);
  });
});

describe("one pour", () => {
  const plan = pourPlan(KINDS.beaker!, 0.2, 0.5, 1);

  it("moves exactly the engine's fraction, and arrives after it leaves", () => {
    expect(plan.movedL).toBeCloseTo(0.1, 9);
    expect(poured(plan, CARRY_MS)).toBe(0);
    expect(poured(plan, CARRY_MS + plan.runMs)).toBeCloseTo(1, 9);
    for (let ms = 0; ms < plan.totalMs + 600; ms += 40) expect(landed(plan, ms, 100)).toBeLessThanOrEqual(poured(plan, ms));
    expect(landed(plan, CARRY_MS + plan.runMs + fallMs(100), 100)).toBeCloseTo(1, 9);
  });

  it("starts and ends upright, inside the window the effect is given", () => {
    expect(tilt(plan, 0)).toBe(0);
    expect(tilt(plan, plan.totalMs)).toBeCloseTo(0, 6);
    expect(resting(plan, plan.totalMs)).toBe(true);
    expect(EFFECT_WINDOW_MS.pour).toBe(POUR_MS);
    for (const kind of kinds) expect(pourPlan(KINDS[kind]!, KINDS[kind]!.fullAtL, 1, 1).totalMs).toBeLessThanOrEqual(POUR_MS);
  });

  it("the stream narrows as it falls, reaches the surface and no further", () => {
    const points = stream(plan, CARRY_MS + plan.runMs / 2, 100);
    expect(points[0]!.y).toBeCloseTo(0, 6);
    expect(points[points.length - 1]!.y).toBeCloseTo(100, 3);
    expect(points[points.length - 1]!.half).toBeLessThan(points[0]!.half * 0.6);
    expect(stream(plan, CARRY_MS - 1, 100)).toEqual([]);
    expect(stream(plan, plan.totalMs + 2000, 100)).toEqual([]);
  });

  it("a bigger transfer is a wider, longer stream", () => {
    const small = pourPlan(KINDS.beaker!, 0.2, 0.1, 1);
    expect(plan.width).toBeGreaterThan(small.width * 1.4);
    expect(plan.runMs).toBeGreaterThan(small.runMs);
  });
});

describe("carrying the glass over a rim", () => {
  it("fits each edge of a drifting, pulsing jet through the whole receiving neck", () => {
    for (const kind of ["flask_12_45_60", "flask_12_10_10", "flask_18_35_50"]) {
      const target = glassFor(kind);
      const wall = profileFor(target);
      for (const from of [KINDS.flask!, glassFor("flask_12_45_60"), KINDS.beaker!]) {
        for (const scale of [.65, 1, 1.65]) for (const side of [-1, 1] as const) {
          for (const fraction of [.35, 1]) {
            const plan = pourPlan(from, .25, fraction, side);
            const { lipAt } = pourRoute(plan, target, [50 - side * 150, 8], scale, 126, -100);
            let clearance = Infinity;
            for (const t of [.2, .4, .6, .75, .895, 1, 1.12]) {
              const points = stream(plan, CARRY_MS + plan.runMs * t, 126 - lipAt.y);
              for (const p of points) {
                const y = lipAt.y + p.y, x = lipAt.x + p.x;
                if (y < wall.rimY) continue;
                clearance = Math.min(clearance, x - p.half - wall.left(y), wall.right(y) - x - p.half);
              }
            }
            expect(Number.isFinite(clearance)).toBe(true);
            expect(clearance).toBeGreaterThan(0);
          }
        }
      }
    }
  });

  it.each([
    ["beaker", "beaker", 0.6],
    ["beaker", "flask", 0.85],
    ["wide_flask", "tube", 0.98],
    ["flask", "tube", 1],
    ["flask", "wide_flask", 1],
    ["tube", "beaker", 0.4],
    ["crucible", "cylinder", 0.75],
  ] as const)("keeps the %s clear of the %s on both approaches", (source, target, fill) => {
    const from = KINDS[source]!, into = KINDS[target]!;
    const receiver = profileFor(into);
    const scale = from.svgW / into.svgW;
    for (const side of [1, -1] as const) {
      const plan = pourPlan(from, from.fullAtL * fill, 0.5, side);
      const start = 50 - side * 130;
      const route = pourRoute(plan, into, [start, 10], scale, into.by - 1, -85);
      for (const ms of [0, plan.totalMs]) {
        expect(route.frame(ms).x).toBeCloseTo(start, 6);
        expect(route.frame(ms).y).toBeCloseTo(10, 6);
      }
      // Check points along each wall, including the long, straight edges
      // whose endpoints can both miss the target even when the wall hits.
      const walls = outlineOf(from);
      const hits = (ms: number) => {
        const { x, y, angle } = route.frame(ms);
        const c = Math.cos(angle) * scale, s = Math.sin(angle) * scale;
        return walls.some(([ax, ay], i) => {
          const [bx, by] = walls[(i + 1) % walls.length]!;
          const count = Math.ceil(Math.hypot(ax - bx, ay - by) * scale);
          for (let k = 0; k < count; k += 1) {
            const u = ax + (bx - ax) * k / count - plan.lip[0];
            const v = ay + (by - ay) * k / count - plan.lip[1];
            const px = x + c * u - s * v, py = y + s * u + c * v;
            if (py >= receiver.rimY && py <= receiver.floorY && px >= receiver.left(py) && px <= receiver.right(py)) return true;
          }
          return false;
        });
      };
      for (let ms = 0; ms <= plan.totalMs; ms += 16) expect(hits(ms)).toBe(false);
      for (const ms of [CARRY_MS, CARRY_MS + plan.runMs / 2, CARRY_MS + plan.runMs]) {
        expect(route.frame(ms)).toMatchObject(route.lipAt);
      }
      const drop = into.by - 1 - route.lipAt.y;
      const landing = CARRY_MS + fallMs(drop);
      const head = stream(plan, landing, drop).at(-1)!;
      expect(head.x).toBeCloseTo(side * drift(drop), 6);
      expect(head.y + route.lipAt.y).toBeCloseTo(into.by - 1, 6);
      expect(landed(plan, landing - 1, drop)).toBe(0);
      expect(landed(plan, landing + 1, drop)).toBeGreaterThan(0);
      const points = stream(plan, CARRY_MS + plan.runMs * 0.9, drop);
      for (const point of points) {
        const y = route.lipAt.y + point.y, x = route.lipAt.x + point.x;
        if (y < receiver.rimY) continue;
        expect(x - point.half).toBeGreaterThan(receiver.left(y));
        expect(x + point.half).toBeLessThan(receiver.right(y));
      }
    }
  });

  it("uses the nearer part of the mouth if a central pour would clip the raised glass", () => {
    const g = KINDS.beaker!;
    const plan = pourPlan(g, g.fullAtL * 0.6, 0.5, 1);
    const tall = pourRoute(plan, g, [-80, 14], 1, g.by - 1, -200);
    const short = pourRoute(plan, g, [-80, 14], 1, g.by - 1, -85);
    expect(tall.lipAt.y).toBeLessThan(g.rimY - 25);
    expect(short.lipAt.y).toBeGreaterThan(tall.lipAt.y);
    expect(short.lipAt.x).toBeLessThan(tall.lipAt.x);
    expect(short.lipAt.x - plan.width / 2).toBeGreaterThan(g.rimInset);
  });

  it("slides a glass from the lower row alongside the one above before lifting", () => {
    const g = KINDS.beaker!;
    const plan = pourPlan(g, 0.2, 0.5, 1);
    const route = pourRoute(plan, g, [plan.lip[0], 160], 1, 100, -150);
    for (const ms of [50, plan.totalMs - 50]) {
      const pose = route.frame(ms);
      expect(pose.y).toBe(160);
      expect(pose.x).toBeLessThan(plan.lip[0]);
      expect(pose.angle).toBe(0);
    }
    for (let ms = 0; ms <= plan.totalMs; ms += 8) {
      const pose = route.frame(ms);
      if (pose.y < g.by && pose.y > g.rimY) expect(pose.x).toBeLessThan(g.rimInset);
    }
  });
});

describe("which transfers are acted out", () => {
  it("leaves by the rim that faces the target", () => {
    const run = pourRunFor(transfer(wet(0.2, BLUE), wet(0.1)), beside, [], clock)!;
    expect(run.plan.side).toBe(1);
    expect(run.colour).toEqual(BLUE);
    const back = pourRunFor(transfer(wet(0.2), wet(0.1), { source: 1, target: 0 }), beside, [], clock)!;
    expect(back.plan.side).toBe(-1);
  });

  it("two glasses over one mouth take a side each", () => {
    const place = (id: number) => ({ kind: "beaker", x: id * 0.2 });
    const first = pourRunFor(transfer(wet(0.1), wet(0), { source: 0, target: 2 }), place, [], clock)!;
    const second = pourRunFor(transfer(wet(0.1), wet(0), { source: 1, target: 2 }), place, [first], clock)!;
    expect([first.plan.side, second.plan.side]).toEqual([1, -1]);
  });

  it("nothing accepted, nothing there, or nothing recent is not a pour", () => {
    const dry: LiquidState = { volumeL: 0, cloudiness: 0, cloud: CLEAR, layers: [] };
    expect(pourRunFor(transfer(dry, wet(0.1)), beside, [], clock)).toBeNull();
    expect(pourRunFor(transfer(wet(0.1), wet(0.1), { acceptedTransferFraction: 0 }), beside, [], clock)).toBeNull();
    expect(pourRunFor(transfer(wet(0.1), wet(0.1), { target: 0 }), beside, [], clock)).toBeNull();
    expect(pourRunFor(transfer(wet(0.1), wet(0.1), { operation: "filter" }), beside, [], clock)).toBeNull();
    expect(pourRunFor(transfer(wet(0.1), wet(0.1)), () => null, [], clock)).toBeNull();
    expect(pourRunFor(transfer(wet(0.1), wet(0.1)), beside, [], { wall: 9000, frame: 0 })).toBeNull();
  });
});

describe("the liquid runs from the engine's old state to its new one", () => {
  const geometry = KINDS.beaker!;

  it("the vessel poured into waits, fills, and stops at the engine's level and colour", () => {
    const run = pourRunFor(transfer(wet(0.2, BLUE), wet(0.1)), beside, [], clock)!;
    const motion = new LiquidMotion(geometry, 1, wet(0.1));
    motion.pourIn([run]);
    motion.setState(wet(0.2, [90, 110, 235]), 0, [], false);
    const { pictures } = play(motion);
    const [, first] = pictures[0]!;
    expect(first.awaiting).toBe(true);
    expect(first.height).toBeCloseTo(fillHeight(geometry, 0.1), 6);
    expect(first.layers[0]!.colour).toEqual(CLEAR);
    for (let i = 1; i < pictures.length; i += 1) {
      expect(pictures[i]![1].height).toBeGreaterThanOrEqual(pictures[i - 1]![1].height - 1e-9);
    }
    const [, last] = pictures[pictures.length - 1]!;
    expect(last.height).toBeCloseTo(fillHeight(geometry, 0.2), 6);
    expect(last.layers[0]!.colour).toEqual([90, 110, 235]);
  });

  it("the vessel poured from empties while it is tilted and is set back upright", () => {
    const run = pourRunFor(transfer(wet(0.2, BLUE), wet(0.1), { acceptedTransferFraction: 1 }), beside, [], clock)!;
    run.travel = 60;
    const motion = new LiquidMotion(geometry, 1, wet(0.2, BLUE));
    motion.pourOut([run]);
    motion.setState({ volumeL: 0, cloudiness: 0, cloud: CLEAR, layers: [] }, 0, [], false);
    const { pictures } = play(motion);
    const aloft = pictures.filter(([, picture]) => picture.aloft);
    expect(Math.max(...aloft.map(([, picture]) => picture.tilt))).toBeGreaterThan(1.2);
    expect(aloft[0]![1].height).toBeCloseTo(fillHeight(geometry, 0.2), 6);
    expect(aloft[aloft.length - 1]![1].height).toBeCloseTo(0, 6);
    // The engine had already emptied it; the liquid in the air is still blue.
    expect(aloft.every(([, picture]) => picture.layers[0]?.colour === BLUE)).toBe(true);
  });

  it("uses only the supported head and reaches the retained film volume on return", () => {
    const source = liquidState({
      liquid: { volume_l: .2, srgb: [20, 40, 220], colour_word: "blue", cloudiness: 0, path_length_cm: 1 },
      solids: [], layers: [],
      foam: { volume_liters: .13, overflow_liters: .03, trapped_gas_liters: .11, height_cm: 5 },
    });
    expect(source.head?.volumeL).toBeCloseTo(.1);
    const run = pourRunFor(transfer(source, wet(.1)), beside, [], clock)!;
    const motion = new LiquidMotion(geometry, 1, source);
    motion.pourOut([run]);
    motion.setState({ ...wet(.1), head: { volumeL: .055, colour: CLEAR } }, 0, [], false);
    const moving = play(motion).pictures.filter(([, picture]) => picture.aloft);
    expect(moving.length).toBeGreaterThan(10);
    for (const [ms, picture] of moving) {
      expect(picture.head?.volumeL).toBeCloseTo(.1 - .045 * poured(run.plan, ms), 8);
    }
    expect(moving.at(-1)![1].head?.volumeL).toBeCloseTo(.055);
  });

  it("volume is conserved between the two at every moment", () => {
    const run = pourRunFor(transfer(wet(0.2, BLUE), wet(0.1)), beside, [], clock)!;
    for (let ms = 0; ms <= run.plan.totalMs + 500; ms += 50) {
      const inFlight = run.plan.movedL * (poured(run.plan, ms) - landed(run.plan, ms, 90));
      const left = 0.2 - run.plan.movedL * poured(run.plan, ms);
      const arrived = 0.1 + run.plan.movedL * landed(run.plan, ms, 90);
      expect(inFlight).toBeGreaterThanOrEqual(0);
      expect(left + inFlight + arrived).toBeCloseTo(0.3, 12);
    }
  });

  it("a second stream joining the first does not make the level jump", () => {
    const place = (id: number) => ({ kind: "beaker", x: id * 0.2 });
    const first = pourRunFor(transfer(wet(0.1, BLUE), wet(0.1), { source: 0, target: 2, acceptedTransferFraction: 1 }), place, [], clock)!;
    const second = pourRunFor(transfer(wet(0.05, AMBER), wet(0.2, BLUE), { source: 1, target: 2, at: 2200, acceptedTransferFraction: 1 }),
      place, [first], { wall: 2200, frame: 1200 })!;
    const motion = new LiquidMotion(geometry, 1, wet(0.1));
    motion.pourIn([first]);
    motion.setState(wet(0.2, BLUE), 0, [], false);
    let last = fillHeight(geometry, 0.1);
    for (let at = 0; at < 7000; at += 1000 / 60) {
      if (at >= 1200) {
        motion.pourIn([first, second]);
        motion.setState(wet(0.25, AMBER), at, [], false);
      }
      const picture = motion.frame(at);
      if (!picture) break;
      expect(picture.height).toBeGreaterThanOrEqual(last - 1e-6);
      expect(picture.height - last).toBeLessThan(1.2);
      last = picture.height;
    }
    expect(last).toBeCloseTo(fillHeight(geometry, 0.25), 1);
  });

  it("a state that did not change draws nothing", () => {
    const motion = new LiquidMotion(geometry, 1, wet(0.2, BLUE));
    motion.setState(wet(0.2, BLUE), 0, [], false);
    expect(motion.frame(0)).toBeNull();
  });

  it("a little falls as drops and a lot as a stream, once", () => {
    const add = (gainedL: number) => {
      const motion = new LiquidMotion(geometry, 1, wet(0.1));
      motion.setState(wet(0.1 + gainedL, BLUE), 0, [{ at: 5, phase: "liquid", colour: null, magnitude: 0.5 }], false);
      return play(motion).pictures;
    };
    expect(add(0.001).some(([, picture]) => picture.falling)).toBe(false);
    expect(add(0.001).some(([, picture]) => picture.drops.some((drop) => drop.r > 1.5) || picture.mix)).toBe(true);
    expect(add(0.05).some(([, picture]) => picture.falling)).toBe(true);
  });

  it("a solid falls as grains of its own colour; an unknown bottle shows nothing falling", () => {
    const drop = (phase: "solid" | "none") => {
      const motion = new LiquidMotion(geometry, 1, wet(0.1));
      motion.setState(wet(0.1), 0, [{ at: 5, phase, colour: AMBER, magnitude: 0.5 }], false);
      const picture = motion.frame(17);
      return picture ? { grains: picture.grains.length, colour: picture.grainColour } : null;
    };
    expect(drop("solid")!.grains).toBeGreaterThan(0);
    expect(drop("solid")!.colour).toEqual(AMBER);
    expect(drop("none")).toBeNull();
  });

  it("immiscible layers keep their order, their volumes and their own colours", () => {
    const both = (top: number): LiquidState => ({
      volumeL: 0.1 + top, cloudiness: 0, cloud: CLEAR,
      layers: [{ species: "water", volumeL: 0.1, srgb: BLUE }, { species: "hexane", volumeL: top, srgb: AMBER }],
    });
    const motion = new LiquidMotion(geometry, 1, both(0.05));
    motion.setState(both(0.1), 0, [{ at: 5, phase: "liquid", colour: null, magnitude: 0.5 }], false);
    const { pictures } = play(motion);
    for (const [, picture] of pictures) {
      expect(picture.layers.map((layer) => layer.colour.map(Math.round))).toEqual([BLUE, AMBER]);
      const water = picture.layers[0]!.share;
      expect(water).toBeGreaterThanOrEqual(0.5 - 1e-9);
      expect(water).toBeLessThanOrEqual(2 / 3 + 1e-9);
    }
    expect(pictures[pictures.length - 1]![1].layers[0]!.share).toBeCloseTo(0.5, 6);
  });

  it("the same change is drawn the same way twice", () => {
    const once = () => {
      const motion = new LiquidMotion(geometry, 4, wet(0.1));
      motion.setState(wet(0.15, BLUE), 0, [{ at: 5, phase: "liquid", colour: null, magnitude: 0.5 }], false);
      let sum = 0;
      for (let at = 0; at < 1500; at += 1000 / 60) for (const drop of motion.frame(at)?.drops ?? []) sum += drop.x + drop.y;
      return sum;
    };
    expect(once()).toBe(once());
    const [a, b] = [mulberry32(7), mulberry32(7)];
    for (let i = 0; i < 10; i += 1) expect(a()).toBe(b());
  });
});

describe("stirring", () => {
  const stirred = (rpm: number) => {
    const tipSpeedMS = (Math.PI * rpm * 0.025) / 60;
    const motion = new LiquidMotion(KINDS.beaker!, 1, wet(0.2, BLUE));
    motion.stir({ at: 1, start: 0, durationMs: 1500, rpm, barLengthM: 0.025, tipSpeedMS, magnitude: 0.5 });
    return play(motion).pictures;
  };

  it("the hollow follows the engine's tip speed and closes again", () => {
    const deepest = (rpm: number) => Math.max(...stirred(rpm).map(([, picture]) => picture.vortex?.depth ?? 0));
    expect(deepest(600)).toBeGreaterThan(deepest(200) * 5);
    // v²/2g for 0.785 m/s is 31 mm.
    expect(deepest(600)).toBeCloseTo(31, -1);
    const run = stirred(600);
    expect(run[run.length - 1]![1].vortex?.depth ?? 0).toBeLessThan(1);
  });

  it("changes neither the amount nor the colour", () => {
    for (const [, picture] of stirred(600)) {
      expect(picture.height).toBeCloseTo(fillHeight(KINDS.beaker!, 0.2), 6);
      expect(picture.layers[0]!.colour).toEqual(BLUE);
    }
  });
});

describe("the surface", () => {
  it("moves about the engine's level and never off it, and lies down again", () => {
    const waves = new SurfaceWaves();
    waves.poke(0.4, 300);
    for (let i = 0; i < 300; i += 1) {
      waves.step(1 / 60, 60, 5);
      if (i % 20 === 0) {
        let mean = 0;
        for (let k = 0; k < 48; k += 1) mean += waves.at((k + 0.5) / 48) / 48;
        expect(Math.abs(mean)).toBeLessThan(1e-3);
        for (let k = 0; k <= 10; k += 1) expect(Math.abs(waves.at(k / 10))).toBeLessThan(6);
      }
    }
    expect(waves.height).toBeLessThan(0.12);
  });

  it("starts and stops at the still picture's height, even for a trace", () => {
    for (const kind of kinds) {
      const geometry = KINDS[kind]!;
      for (const [from, to] of [[0, 1e-4], [1e-4, 0.4], [0.3, 0.1], [0.2, 0]]) {
        const [a, b] = [from! * geometry.fullAtL, to! * geometry.fullAtL];
        expect(shownHeight(geometry, a, b, 0)).toBeCloseTo(a > 0 ? fillHeight(geometry, a) : 0, 6);
        expect(shownHeight(geometry, a, b, 1)).toBeCloseTo(b > 0 ? fillHeight(geometry, b) : 0, 6);
      }
      expect(areaAtHeight(geometry, profileFor(geometry), 0)).toBe(0);
    }
  });
});

describe("a colour spreading", () => {
  const path = { from: CLEAR, to: BLUE };

  it("passes exactly through both of the engine's colours", () => {
    expect(pathColour(path, 0)).toEqual(CLEAR);
    expect(pathColour(path, 1)).toEqual(BLUE);
    const half = pathColour(path, 0.5);
    for (let k = 0; k < 3; k += 1) {
      expect(half[k]).toBeLessThanOrEqual(Math.max(CLEAR[k]!, BLUE[k]!));
      expect(half[k]).toBeGreaterThanOrEqual(Math.min(CLEAR[k]!, BLUE[k]!));
    }
    // Undiluted, a stream has the colour of the glass it came from.
    expect(pathColour({ ...path, pure: AMBER, pureAt: 3 }, 3).map(Math.round)).toEqual(AMBER);
  });

  it("the whole liquid has seen as much of the change as has arrived, then all of it", () => {
    const mix = new LiquidMix(profileFor(KINDS.beaker!), 3, false);
    mix.reset(0);
    const step = (target: number, settle: number) => mix.step(1 / 60, {
      surfaceY: 85, target, settle, jet: target < 1 ? { x: 50, y: 85, radius: 2, reach: 25, speed: 90 } : null,
    }, 4);
    for (let i = 0; i < 40; i += 1) step(i / 40, 0);
    expect(mix.mean()).toBeGreaterThan(0.3);
    expect(mix.mean()).toBeLessThan(1.05);
    expect(mix.unrest()).toBeGreaterThan(0.3);
    for (let i = 0; i < 120; i += 1) step(1, 6);
    expect(mix.unrest()).toBeLessThan(0.02);
  });

  it("paints the engine's colour and opacity once it has settled", () => {
    const mix = new LiquidMix(profileFor(KINDS.beaker!), 3, false);
    mix.reset(1);
    const out = new Uint8ClampedArray(mix.w * mix.h * 4);
    mix.paint(out, [{ top: 0, colours: palette(path) }]);
    const at = (Math.floor((100 - mix.y0) / DYE_CELL) * mix.w + Math.floor((50 - mix.x0) / DYE_CELL)) * 4;
    for (let k = 0; k < 3; k += 1) expect(Math.abs(out[at + k]! - BLUE[k]!)).toBeLessThanOrEqual(3);
    expect(Math.abs(out[at + 3]! - liquidOpacity(BLUE) * 255)).toBeLessThanOrEqual(3);
  });

  it("paints each layer in its own colour, lower one below", () => {
    const mix = new LiquidMix(profileFor(KINDS.beaker!), 3, true);
    mix.reset(1);
    const out = new Uint8ClampedArray(mix.w * mix.h * 4);
    mix.paint(out, [{ top: 100, colours: palette({ from: BLUE, to: BLUE }) }, { top: 80, colours: palette({ from: AMBER, to: AMBER }) }]);
    const pixel = (y: number) => {
      const i = (Math.floor((y - mix.y0) / DYE_CELL) * mix.w + Math.floor((50 - mix.x0) / DYE_CELL)) * 4;
      return [...out.slice(i, i + 3)];
    };
    expect(pixel(115)).toEqual([...BLUE]);
    expect(pixel(88)).toEqual([...AMBER]);
  });
});

describe("reading the scene", () => {
  const vessel = (volume: number, layers?: { species: string; volume_l: number; srgb: Srgb }[]) =>
    ({ liquid: { volume_l: volume, srgb: [20, 167, 64], cloudiness: 0 }, layers }) as unknown as Parameters<typeof liquidState>[0];

  it("uses the engine's colours, and an unlayered liquid is one layer", () => {
    expect(liquidState(vessel(0.1)).layers).toEqual([{ species: "solution", volumeL: 0.1, srgb: [20, 167, 64] }]);
    const two = liquidState(vessel(0.2, [{ species: "water", volume_l: 0.1, srgb: BLUE }, { species: "hexane", volume_l: 0.1, srgb: AMBER }]));
    expect(two.layers.map((layer) => layer.srgb)).toEqual([BLUE, AMBER]);
  });

  it("an empty or invalid liquid is no liquid", () => {
    for (const volume of [0, -1, NaN, Infinity]) expect(liquidState(vessel(volume)).layers).toEqual([]);
    expect(liquidState(undefined).volumeL).toBe(0);
  });

  it("follows a liquid through a change of name, and knows a new layer when it sees one", () => {
    const water = wet(0.1);
    const solution: LiquidState = { ...wet(0.1, BLUE), layers: [{ species: "solution", volumeL: 0.1, srgb: BLUE }] };
    expect(sameLiquid(water, solution)).toBe(false);
    expect(cameFrom(solution.layers[0]!, 0, solution, water)?.species).toBe("water");
    const topped: LiquidState = { volumeL: 0.2, cloudiness: 0, cloud: CLEAR, layers: [...water.layers, { species: "hexane", volumeL: 0.1, srgb: AMBER }] };
    expect(cameFrom(topped.layers[1]!, 1, topped, water)).toBeUndefined();
  });
});

describe("a slow screen", () => {
  it("moves the dye half as often and still ends on the engine's colour", () => {
    const steps = [false, true].map((economy) => {
      const motion = new LiquidMotion(KINDS.beaker!, 1, wet(0.1));
      motion.economy = economy;
      const run = pourRunFor(transfer(wet(0.2, BLUE), wet(0.1)), beside, [], clock)!;
      motion.pourIn([run]);
      motion.setState(wet(0.2, BLUE), 0, [], false);
      let [seen, before] = [0, -1];
      for (let at = 0; at < 9000; at += 1000 / 60) {
        const picture = motion.frame(at);
        if (!picture) return { seen, height: 0 };
        const sum = picture.mix ? picture.mix.c.reduce((a, b) => a + b, 0) : before;
        if (sum !== before) seen += 1;
        before = sum;
        if (picture.layers[0] && at > 8000) throw new Error("never rested");
      }
      throw new Error("never rested");
    });
    expect(steps[1]!.seen).toBeLessThan(steps[0]!.seen * 0.62);
    expect(steps[1]!.seen).toBeGreaterThan(20);
  });
});

describe("one pour after another", () => {
  const place = (id: number) => ({ kind: "beaker", x: 0.1 + id * 0.2 });
  const at = (wall: number) => ({ wall, frame: wall - 1000 });
  const go = (source: number, target: number, when: number, ahead: ReturnType<typeof pourRunFor>[], from = wet(0.2, BLUE), into = wet(0.1)) =>
    pourRunFor(transfer(from, into, { source, target, at: when }), place, ahead.map((run) => run!), at(when));
  const down = (run: NonNullable<ReturnType<typeof pourRunFor>>) => run.start + run.plan.totalMs;

  it("one glass is lifted once at a time", () => {
    const first = go(0, 1, 1000, [])!;
    expect(go(0, 2, 1200, [first])!.start).toBeGreaterThanOrEqual(down(first));
  });

  it("nothing is poured into a glass in the air, or lifted while it is being filled", () => {
    const first = go(0, 1, 1000, [])!;
    expect(go(2, 0, 1200, [first])!.start).toBeGreaterThanOrEqual(down(first));
    expect(go(1, 2, 1200, [first])!.start).toBeGreaterThan(first.start + CARRY_MS + first.plan.runMs);
  });

  it("two glasses share a mouth from two sides, or take turns on one", () => {
    const first = go(0, 2, 1000, [])!;
    expect(go(3, 2, 1200, [first])!.start).toBe(200);
    expect(go(1, 2, 1200, [first])!.start).toBeGreaterThan(first.start + CARRY_MS + first.plan.runMs);
  });

  it("a pour with nothing to do with the others does not wait, and none waits for ever", () => {
    const first = go(0, 1, 1000, [])!;
    expect(go(2, 3, 1200, [first])!.start).toBe(200);
    const line = [first];
    for (let i = 0; i < 6; i += 1) {
      const next = go(0, 1, 1200 + i, line);
      if (!next) { expect(line.length).toBeGreaterThan(1); return; }
      expect(next.start - 200).toBeLessThanOrEqual(MAX_WAIT_MS + 10);
      line.push(next);
    }
    throw new Error("the line has no end");
  });

  it("a glass waiting its turn shows what is still in it, then empties without a jump", () => {
    const states = [wet(0.2, BLUE), wet(0.1, BLUE), wet(0.05, BLUE)];
    const first = go(0, 1, 1000, [], states[0])!;
    const second = go(0, 2, 1200, [first], states[1])!;
    const motion = new LiquidMotion(KINDS.beaker!, 1, states[0]!);
    motion.pourOut([first]);
    motion.setState(states[1]!, 0, [], false);
    let last = fillHeight(KINDS.beaker!, 0.2);
    for (let t = 0; ; t += 1000 / 60) {
      if (t >= 200) { motion.pourOut([first, second]); motion.setState(states[2]!, t, [], false); }
      const picture = motion.frame(t);
      if (!picture) break;
      expect(picture.height).toBeLessThanOrEqual(last + 1e-6);
      expect(last - picture.height).toBeLessThan(1.5);
      last = picture.height;
      if (t > 12000) throw new Error("never set down");
    }
    expect(last).toBeCloseTo(fillHeight(KINDS.beaker!, 0.05), 1);
  });

  it("filled, then poured on: the glass shows both, in order", () => {
    const first = go(0, 1, 1000, [], wet(0.1, BLUE), wet(0.1))!;
    const second = go(1, 2, 1200, [first], wet(0.15), wet(0))!;
    const motion = new LiquidMotion(KINDS.beaker!, 1, wet(0.1));
    motion.pourIn([first]);
    motion.setState(wet(0.15), 0, [], false);
    let [last, most] = [fillHeight(KINDS.beaker!, 0.1), 0];
    for (let t = 0; ; t += 1000 / 60) {
      if (t >= 200) { motion.pourOut([second]); motion.pourIn([first]); motion.setState(wet(0.075), t, [], false); }
      const picture = motion.frame(t);
      if (!picture) break;
      expect(Math.abs(last - picture.height)).toBeLessThan(1.5);
      last = picture.height;
      most = Math.max(most, last);
      if (t > 12000) throw new Error("never set down");
    }
    expect(most).toBeCloseTo(fillHeight(KINDS.beaker!, 0.15), 1);
    expect(last).toBeCloseTo(fillHeight(KINDS.beaker!, 0.075), 1);
  });
});

describe("a cloud has the colour of what is in it", () => {
  const solid = (srgb: [number, number, number], moles: number, over = {}) => ({
    species: "X", name: "x", moles, srgb, colour_word: "", metallic: false, settled_fraction: 1, ...over,
  });
  const vessel = (srgb: [number, number, number], cloudiness: number, solids: ReturnType<typeof solid>[]) =>
    ({ liquid: { volume_l: 0.1, srgb, cloudiness }, layers: [], solids }) as unknown as Parameters<typeof cloudColour>[0];

  it("is the solids' colour where they make the cloud", () => {
    expect(cloudColour(vessel([255, 255, 255], 1, [solid([245, 208, 0], 0.01)]))).toEqual([245, 208, 0]);
    expect(cloudColour(vessel([255, 255, 255], 1, [solid([200, 0, 0], 0.01), solid([0, 100, 0], 0.01)]))).toEqual([100, 50, 0]);
  });

  it("is no brighter than the liquid the grains are seen through", () => {
    expect(cloudColour(vessel([15, 20, 48], 1, [solid([250, 250, 245], 0.01)]))).toEqual([15, 20, 48]);
  });

  it("is the liquid's own where they do not: milk, paint, a plated metal", () => {
    expect(cloudColour(vessel([240, 235, 220], 0.9, []))).toEqual([240, 235, 220]);
    expect(cloudColour(vessel([240, 235, 220], 0.9, [solid([184, 115, 51], 1, { metallic: true })]))).toEqual([240, 235, 220]);
    expect(cloudColour(vessel([240, 235, 220], 0, [solid([1, 2, 3], 1)]))).toEqual([255, 255, 255]);
  });

  it("spreads with the change and ends as the still picture's two coats", () => {
    const veil = { from: 0, to: 1, fromColour: CLEAR, toColour: [245, 208, 0] as Srgb };
    expect(veilAt(veil, 0).alpha).toBe(0);
    expect(veilAt(veil, 1)).toEqual({ alpha: VEIL, colour: [245, 208, 0] });
    const path = { from: CLEAR, to: AMBER };
    const { rgba, ceiling } = palette(path, veil);
    const i = Math.round(LUT_STEPS / ceiling) * 4;
    const under = liquidOpacity(AMBER);
    const whole = VEIL + under * (1 - VEIL);
    [245, 208, 0].forEach((v, k) => {
      expect(Math.abs(rgba[i + k]! - (v * VEIL + AMBER[k]! * under * (1 - VEIL)) / whole)).toBeLessThan(4);
    });
  });
});
