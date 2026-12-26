// Run from web/app with node tools/bench-fx.mjs. No browser, GPU or DOM:
// this measures CPU work for the same six seconds of seeded animation.
import { createServer } from "vite";
import assert from "node:assert/strict";

const vite = await createServer({
  configFile: false, server: { middlewareMode: true, hmr: false, watch: null },
  optimizeDeps: { noDiscovery: true },
});
try {
  const { FxClock } = await vite.ssrLoadModule("/src/lib/fx/fxClock.ts");
  const { FoamSim } = await vite.ssrLoadModule("/src/lib/fx/foamSim.ts");
  const { glassProfile } = await vite.ssrLoadModule("/src/lib/fx/glassProfile.ts");
  const glass = glassProfile({ inner: "M 43 8 L 43 32 L 26 48 L 26 110 L 74 110 L 74 48 L 57 32 L 57 8 Z" });

  function simulate(fps, count) {
    const vessels = Array.from({ length: count }, (_, i) => {
      const foam = new FoamSim(glass, 118, 5 + i);
      foam.setTarget({
        surfaceY: 50, insideArea: glass.areaBetween(8, 50), spillArea: 930,
        exitSpeed: 105, age: 0, riseSeconds: 0.6,
      });
      return { foam, clock: new FxClock() };
    });
    const samples = [];
    for (let frame = 0; frame <= 6 * fps; frame++) {
      const start = performance.now();
      for (const { foam, clock } of vessels) {
        // Fix work across devices. The live clock can drop ticks after a stall.
        clock.advance(1000 * frame / fps, () => foam.step(), () => 0);
      }
      samples.push(performance.now() - start);
    }
    const state = vessels.map(({ foam }) => [foam.count, foam.headTop(), foam.spilledArea(), foam.time]);
    samples.sort((a, b) => a - b);
    return { state, median_ms: samples[Math.floor(samples.length / 2)],
      p95_ms: samples[Math.floor(samples.length * .95)],
      over_budget: samples.filter(cost => cost > 1000 / fps).length, frames: samples.length };
  }

  simulate(60, 1);
  for (const count of [1, 4]) {
    let reference;
    for (const fps of [60, 24, 10]) {
      const { state, ...measurements } = simulate(fps, count);
      reference ??= state;
      assert.deepEqual(state, reference);
      console.log(JSON.stringify({ vessels: count, fps, ...measurements }));
    }
  }
} finally {
  await vite.close();
}
