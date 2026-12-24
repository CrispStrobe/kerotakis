import { describe, expect, it } from "vitest";
import type { SceneLayer, SceneVessel } from "./host/EngineHost";
import { emulsionPlayback, emulsionProgress } from "./emulsionMotion";

const oil: SceneLayer = {
  species: "vegetable_oil", name: "vegetable oil", volume_l: .05,
  srgb: [245, 204, 100], colour_word: "yellow",
};

function scene(dispersed: number, elapsed_s: number): SceneVessel {
  const layers: SceneLayer[] = [{
    species: "solution", name: "solution", volume_l: .10 + dispersed,
    srgb: [230, 235, 244], colour_word: "colourless",
  }];
  if (.05 - dispersed > 0) layers.push({ ...oil, volume_l: .05 - dispersed });
  return {
    layers, elapsed_s, liquid: { volume_l: .15, cloudiness: dispersed / .05 },
    emulsion: dispersed > 0 ? {
      material: oil.name, dispersed_volume_l: dispersed,
      dispersed_fraction: dispersed / .05, half_life_seconds: 300,
    } : null,
  } as SceneVessel;
}

describe("emulsion playback", () => {
  it("uses the modeled decay shape between the conserved layer endpoints", () => {
    const motion = emulsionPlayback(scene(.03, 0), scene(.015, 300), oil.name)!;
    expect(motion).toMatchObject({ beforeL: .03, afterL: .015, elapsedSeconds: 300 });
    expect(emulsionProgress(0, motion, 300)).toBeCloseTo(0);
    expect(emulsionProgress(.5, motion, 300)).toBeCloseTo((1 - Math.sqrt(.5)) / .5);
    expect(emulsionProgress(1, motion, 300)).toBe(1);
  });

  it("can reconstruct a completely dispersed layer and skips unrelated volume changes", () => {
    const fullyDispersed = emulsionPlayback(scene(.05, 0), scene(.025, 300), oil.name);
    expect(fullyDispersed?.oil.species).toBe(oil.species);
    const after = scene(.015, 300);
    after.layers![0]!.volume_l += .02;
    expect(emulsionPlayback(scene(.03, 0), after, oil.name)).toBeUndefined();
  });
});
