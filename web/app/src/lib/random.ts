/** Deterministic PRNG (mulberry32) — replayable decoration. */
export function mulberry32(seed: number) {
  let a = seed >>> 0;
  const next = () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  // State before the next draw, for resuming a particle system mid-stream.
  return Object.assign(next, { state: () => a >>> 0 });
}
