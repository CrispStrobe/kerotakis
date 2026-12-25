import { describe, expect, it } from "vitest";
import { KINDS } from "../glassware";
import { formatLocale, speechLocale } from "../i18n.svelte";
import {
  buildRim,
  buildSheenPaths,
  buildSurfaceLip,
  computeFoamHeight,
  computePaintedLayers,
  computeStackedLayers,
  liquidOpacity,
  rgb,
  scatter,
  selectNewestInstrumentReadout,
  surfaceColourX,
  surfaceParticleX,
  unitRgb,
  wavelengthColour,
  wavelengthFromUnit,
} from "./vesselHelpers";

describe("locale formatting helpers", () => {
  it("maps shipped and future locales cleanly for Intl and SpeechRecognition", () => {
    expect(formatLocale("en")).toBe("en-GB");
    expect(formatLocale("de")).toBe("de-DE");
    expect(formatLocale("fr")).toBe("fr-FR");
    expect(formatLocale("es")).toBe("es");

    expect(speechLocale("en")).toBe("en-US");
    expect(speechLocale("de")).toBe("de-DE");
    expect(speechLocale("fr")).toBe("fr-FR");
    expect(speechLocale("es")).toBe("es");
  });
});

describe("vesselHelpers", () => {
  it("picks the newest valid instrument readout and skips undefined values", () => {
    const picked = selectNewestInstrumentReadout([
      { effect: { kind: "thermometer", at: 100, magnitude: 1 }, kind: "thermometer", glyph: "🌡", digits: 1, unit: "°C", value: 22.5 },
      { effect: { kind: "ph_probe", at: 200, magnitude: 1 }, kind: "ph_probe", glyph: "pH", digits: 2, unit: "", value: undefined },
      { effect: { kind: "balance", at: 150, magnitude: 1 }, kind: "balance", glyph: "⚖", digits: 2, unit: "g", value: 50.0 },
    ]);
    expect(picked?.kind).toBe("balance");
    expect(picked?.value).toBe(50.0);
  });

  it("scatters deterministically within [0, 1) without diagonal correlation", () => {
    const xs = Array.from({ length: 12 }, (_, i) => scatter(i, 0));
    const ys = Array.from({ length: 12 }, (_, i) => scatter(i, 1));
    for (let i = 0; i < 12; i++) {
      expect(xs[i]).toBeGreaterThanOrEqual(0);
      expect(xs[i]).toBeLessThan(1);
      expect(ys[i]).toBeGreaterThanOrEqual(0);
      expect(ys[i]).toBeLessThan(1);
      expect(xs[i]).not.toBeCloseTo(ys[i]!, 6);
    }
  });

  it("splits surface particles outward as clearing increases", () => {
    const uniform = surfaceParticleX(10, 80, 0, 4, 0);
    const clearedLeft = surfaceParticleX(10, 80, 0, 4, 0.8);
    const clearedRight = surfaceParticleX(10, 80, 1, 4, 0.8);
    expect(uniform).toBeCloseTo(20, 6);
    expect(clearedLeft).toBeLessThan(20);
    expect(clearedRight).toBeGreaterThan(80);
    expect(surfaceColourX(0, 4, 0.5)).toBeLessThan(50);
    expect(surfaceColourX(1, 4, 0.5)).toBeGreaterThan(50);
  });

  it("computes foam height bounded by rim height and stacks liquid layers bottom-up", () => {
    const beaker = KINDS.beaker!;
    expect(computeFoamHeight(beaker, 40, 0.1, undefined)).toBe(0);
    const overflowing = computeFoamHeight(beaker, 40, 0.1, {
      volume_liters: 0.2,
      trapped_gas_liters: 0.18,
      height_cm: 6,
      overflow_liters: 0.05,
      srgb: [245, 245, 245],
    });
    expect(overflowing).toBeCloseTo(beaker.by - 40 - beaker.rimY, 6);

    const layers = computeStackedLayers(
      { volume_l: 0.2, srgb: [220, 230, 240], colour_word: "colourless", cloudiness: 0, path_length_cm: 6 },
      [
        { species: "water", name: "water", volume_l: 0.15, srgb: [220, 230, 240], colour_word: "colourless" },
        { species: "oil", name: "oil", volume_l: 0.05, srgb: [240, 220, 120], colour_word: "yellow" },
      ],
      80,
      beaker.by,
      "solution",
    );
    expect(layers).toHaveLength(2);
    expect(layers[0]!.h).toBeCloseTo(60, 6);
    expect(layers[1]!.h).toBeCloseTo(20, 6);
    expect(layers[1]!.y).toBeCloseTo(beaker.by - 80, 6);

    const painted = computePaintedLayers(layers, {
      oil: { species: "oil", name: "oil", srgb: [240, 220, 120], colour_word: "yellow" },
      oilAfterL: 0.05,
      beforeL: 0.12,
      afterL: 0.15,
      progress: 0.5,
    });
    expect(painted[0]!.h).toBeLessThan(layers[0]!.h);
    expect(painted[1]!.h).toBeGreaterThan(layers[1]!.h);
  });

  it("formats optical colours, wavelengths, and glass geometry paths", () => {
    expect(rgb([10, 20, 30])).toBe("rgb(10,20,30)");
    expect(unitRgb([255, 0, 127.5])).toEqual([1, 0, 0.5]);
    expect(liquidOpacity([255, 255, 255])).toBeCloseTo(0.16, 6);
    expect(liquidOpacity([0, 0, 0])).toBeCloseTo(0.94, 6);
    expect(wavelengthFromUnit("525 nm")).toBe(525);
    expect(wavelengthFromUnit("AU")).toBeNull();
    expect(wavelengthColour(null)).toBe("var(--instrument)");
    expect(wavelengthColour(525)).toMatch(/^hsl\(/);

    const beaker = KINDS.beaker!;
    const sheen = buildSheenPaths(beaker, beaker.by);
    expect(sheen.left.startsWith("M ")).toBe(true);
    expect(sheen.right.startsWith("M ")).toBe(true);
    const rim = buildRim(beaker);
    expect(rim.rx).toBeGreaterThan(0);
    const lip = buildSurfaceLip(beaker, beaker.by - 30, 30);
    expect(lip.near.startsWith("M ")).toBe(true);
    expect(lip.lens.endsWith("Z")).toBe(true);
  });
});
