/**
 * The free surface as a line of springs: what a stream does to it on
 * landing, and what is left when a carried glass is set down. It moves the
 * surface about the engine's level and never the level itself — the mean of
 * the line is zero after every step.
 */

const N = 48;

export class SurfaceWaves {
  private readonly h = new Float32Array(N);
  private readonly v = new Float32Array(N);

  /** Push down at `s` (0 left wall, 1 right), units per second. */
  poke(s: number, speed: number, width = 0.05): void {
    for (let i = 0; i < N; i += 1) {
      const d = ((i + 0.5) / N - s) / width;
      this.v[i] = this.v[i]! + speed * Math.exp(-d * d);
    }
  }

  /** Leave the surface standing at a slope, as a glass put down does. */
  lean(rise: number): void {
    for (let i = 0; i < N; i += 1) this.h[i] = this.h[i]! + rise * ((i + 0.5) / N - 0.5) * 2;
  }

  /** `width` is the drawn distance between the walls, `room` the most the
   *  surface may leave its level by. */
  step(dt: number, width: number, room: number): void {
    const dx = Math.max(0.2, width / N);
    // Two sub-steps keep a real wave speed stable in a wide glass.
    const c = Math.min(120, (0.8 * dx) / (dt / 2));
    const k = (c * c) / (dx * dx);
    const damp = Math.exp((-2.4 * dt) / 2);
    const { h, v } = this;
    for (let pass = 0; pass < 2; pass += 1) {
      for (let i = 0; i < N; i += 1) {
        const l = h[Math.max(0, i - 1)]!;
        const r = h[Math.min(N - 1, i + 1)]!;
        v[i] = (v[i]! + k * (l + r - 2 * h[i]!) * (dt / 2)) * damp;
      }
      let mean = 0;
      for (let i = 0; i < N; i += 1) {
        h[i] = Math.max(-room, Math.min(room, h[i]! + v[i]! * (dt / 2)));
        mean += h[i]! / N;
      }
      for (let i = 0; i < N; i += 1) h[i] = h[i]! - mean;
    }
  }

  /** Displacement at `s`, positive downwards like the drawing's y. */
  at(s: number): number {
    const x = Math.max(0, Math.min(N - 1.001, s * N - 0.5));
    const i = Math.floor(x);
    return this.h[i]! * (1 - (x - i)) + this.h[i + 1]! * (x - i);
  }

  get height(): number {
    let most = 0;
    for (let i = 0; i < N; i += 1) most = Math.max(most, Math.abs(this.h[i]!), Math.abs(this.v[i]!) * 0.02);
    return most;
  }

  still(): void { this.h.fill(0); this.v.fill(0); }
}
