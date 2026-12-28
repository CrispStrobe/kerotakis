import { expect, it } from "vitest";
import { glassFor, knownGlass } from "./glassware";
import { parseProfile, profileInput, profileSpec } from "./vesselProfile";
import { decayEstimate } from "./foamDecay";
import { videoRecording } from "./foamVideo";

const label = "flask_p_pet_3_0x60_180x60";
it("reconstructs the measured bore and the volume of a cylinder", () => {
  const profile = parseProfile(label)!;
  expect(profileSpec(profile)?.token).toBe(label);
  expect(profileInput("pet", .3, "0 60\n180 60")?.token).toBe(label);
  const g = knownGlass(label)!;
  expect(g.mouthMm).toBeCloseTo(60, 10);
  expect(g.capacity_ml).toBeCloseTo(Math.PI * 9 * 18, 9);
  expect(g.volumeToHeight(.55)).toBeCloseTo(.55, 10);
});

it("rejects malformed, oversized and out-of-order profiles", () => {
  for (const bad of ["glass_0_0x60_180x60", "glass_3_0x60_0x60_180x60", "pet_3_1x60_180x60",
    "pet_03_0x60_180x60", "pet_3_0x12_180x12", "pet_3_0x60_180x60_", "pet_3_0x60_180x60_120x60",
    "steel_2_0x60_180x60", "pet_3_0x60_180x60x3", "pet_3_0x60_180x60\n"]) {
    expect(knownGlass("flask_p_" + bad)).toBeUndefined();
  }
});

it("recovers synthetic volume decay across a shoulder and keeps holdout errors out of the fit", () => {
  const key = "flask_p_glass_12_0x60_120x60_150x20_180x20";
  const g = glassFor(key);
  const scale = { height: 1900, width: 900, rimY: 10, baseY: 1810, insideCm: 18, offsetS: 0 };
  const y = (v: number) => Math.round(1810 - 1800 * g.volumeToHeight(v));
  const frames = Array.from({length: 9}, (_, i) => ({
    videoSeconds: i * 5, liquidY: y(.25), foamY: y(.25 + .73 * 2 ** (-i / 6)), overflow: false,
  }));
  const fit = () => decayEstimate(videoRecording(key, "synthetic", "test", scale, frames)!);
  const first = fit()!;
  expect(first.halfLifeSeconds).toBeCloseTo(30, 0);
  expect(first.rmseMl).toBeLessThan(1);
  frames[8]!.foamY += 100;
  expect(fit()?.halfLifeSeconds).toBe(first.halfLifeSeconds);
  expect(fit()!.rmseMl).toBeGreaterThan(5);
  frames[3]!.overflow = true;
  expect(fit()).toBeNull();
  frames[3]!.overflow = false;
  frames[3]!.foamY = scale.rimY;
  expect(fit()).toBeNull();
});
