import { FOAM_STEP_S } from "./foamSim";

const TICK_MS = FOAM_STEP_S * 1000;
const MAX_TICKS = 6;
const MAX_RELIEF = 4;

/** One vessel's presentation clock. Skipping a costly paint must not skip
 * the physics of a short-lived burst, nor disable the vessel's next run. */
export class FxClock {
  /** Each step trades a fifth of the backing resolution for time. */
  relief = 0;
  private last?: number;
  private debt = 0;
  private late = false;
  private slow = 0;
  private quick = 0;
  private nextPaint = 0;

  /** No debt from time spent settled, off screen or in reduced motion. */
  reset(): void {
    this.last = undefined;
    this.debt = this.slow = this.quick = this.nextPaint = this.relief = 0;
    this.late = false;
  }

  /** Fixed ticks, including on 120 Hz screens. At 10 fps a cheap simulation
   * can still keep time. Limit both catch-up after a stall and CPU work when
   * the solver itself is slow. Always allow one complete step when due. */
  advance(at: number, step: () => void, time = () => performance.now()): number {
    const gap = this.last === undefined ? TICK_MS : Math.max(0, at - this.last);
    this.last = at;
    this.late = gap > 30 && gap < 250;
    this.debt += gap;
    // Drop whole ticks only. At e.g. 11 fps the sixth tick often comes
    // with a fraction of the next one: dropping that would slow the run.
    const due = Math.floor((this.debt + 1e-6) / TICK_MS);
    if (due > MAX_TICKS) this.debt -= (due - MAX_TICKS) * TICK_MS;
    const start = time();
    let ticks = 0;
    while (this.debt + 1e-6 >= TICK_MS) {
      this.debt = Math.max(0, this.debt - TICK_MS);
      step();
      ticks += 1;
      if (time() - start >= 12) break;
    }
    return ticks;
  }

  paintDue(now: number): boolean {
    return now >= this.nextPaint;
  }

  /** Late callbacks may come from elsewhere on the page. Only measured
   * drawing cost can throttle painting, and only at minimum resolution.
   * A fast stretch restores detail one level at a time. */
  painted(start: number, end: number): void {
    const cost = end - start;
    const heavy = cost > 22;
    this.slow = heavy || this.late ? this.slow + 1 : Math.max(0, this.slow - 0.25);
    this.quick = !this.late && cost < 12 ? this.quick + 1 : 0;
    if (this.slow > 8) {
      this.slow = 0;
      if (this.relief < MAX_RELIEF) this.relief += 1;
    } else if (this.quick >= 60) {
      this.slow = this.quick = 0;
      if (this.relief > 0) this.relief -= 1;
    }
    this.nextPaint = heavy && this.relief === MAX_RELIEF ? end + Math.min(cost, 120) : end;
  }
}
