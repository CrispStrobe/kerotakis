import type { CentrifugePopulation } from "./magnitudes";

// The engine's tube path is 4 cm. The cutaway draws that same path left to right.
export const ROTOR_TUBE_PATH_M = .04;
export const TUBE_OUTER_X = 20;
export const TUBE_INNER_X = 90;

export function rotorPeriodSeconds(rpm: number): number {
  return rpm > 0 ? Math.max(.22, Math.min(3, 60 * 28 / rpm)) : 3;
}

/** Project the reported constant-speed travel along the radial tube. */
export function centrifugeTracks(population: CentrifugePopulation, playbackSeconds: number) {
  const suspended = population.suspendedFraction ?? 1;
  const count = Math.ceil(12 * Math.max(0, Math.min(1, suspended)));
  const span = TUBE_INNER_X - TUBE_OUTER_X;
  const distance = Number.isFinite(population.distanceM)
    ? Math.max(0, population.distanceM) / ROTOR_TUBE_PATH_M * span : 0;
  const sign = population.direction === "outward" ? -1 : population.direction === "inward" ? 1 : 0;
  return Array.from({ length: count }, (_, i) => {
    const x = TUBE_OUTER_X + span * (i + .5) / count;
    const end = Math.max(TUBE_OUTER_X, Math.min(TUBE_INNER_X, x + sign * distance));
    const travel = end - x;
    const duration = distance > 0
      ? Math.min(playbackSeconds, Math.max(.16, playbackSeconds * Math.abs(travel) / distance))
      : playbackSeconds;
    return { x, travel, duration };
  });
}
