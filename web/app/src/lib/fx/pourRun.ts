/** Turning an accepted transfer into the one run its three pictures share. */
import { glassFor } from "../glassware";
import type { Effect } from "../magnitudes";
import type { PourRun } from "./liquidMotion";
import { CARRY_MS, pourPlan, RETURN_MS } from "./pourMotion";

/** Seen later than this, a pour is history and is not acted out. */
const FRESH_MS = 900;
/** A pour that would have to wait longer than this is shown as done instead. */
export const MAX_WAIT_MS = 6000;
/** From the last of the stream leaving the lip to a surface that can be moved. */
const LAND_MS = 700;

/**
 * When a pour may begin. One glass is in one hand; a glass that is being
 * filled stays put, and one that is in the air cannot be poured into; and two
 * glasses cannot hang over the same mouth from the same side.
 */
export function pourStart(
  wish: number,
  pour: { source: number; target: number; side: 1 | -1 },
  others: readonly PourRun[],
): number {
  let start = wish;
  for (const other of others) {
    const emptied = other.start + CARRY_MS + other.plan.runMs;
    const down = other.start + other.plan.totalMs;
    if (other.source === pour.source || other.source === pour.target) start = Math.max(start, down);
    if (other.target === pour.source) start = Math.max(start, emptied + LAND_MS);
    if (other.target === pour.target && other.plan.side === pour.side) start = Math.max(start, emptied + RETURN_MS * 0.5);
  }
  return start;
}

export interface PourPlace { kind: string; x: number }

export const pourId = (effect: Effect): string => `${effect.at}:${effect.source}:${effect.target}`;

export function pourRunFor(
  effect: Effect,
  place: (vessel: number) => PourPlace | null,
  alongside: readonly PourRun[],
  clock: { wall: number; frame: number },
): PourRun | null {
  const { source, target, liquidBefore, acceptedTransferFraction: fraction } = effect;
  if (effect.operation !== "pour" || source === undefined || target === undefined || source === target) return null;
  if (!liquidBefore || !(liquidBefore.source.volumeL > 0) || !fraction || !(fraction > 0)) return null;
  const age = clock.wall - effect.at;
  if (age > FRESH_MS) return null;
  const [from, into] = [place(source), place(target)];
  if (!from || !into) return null;
  // The glass comes in from its own side, so it leaves by the rim facing the
  // other one; two hands over one mouth take one side each.
  let side: 1 | -1 = from.x <= into.x ? 1 : -1;
  const other = alongside.find((run) => run.target === target && run.id.startsWith(`${effect.at}:`));
  if (other?.plan.side === side) side = side === 1 ? -1 : 1;
  const plan = pourPlan(glassFor(from.kind), liquidBefore.source.volumeL, fraction, side, liquidBefore.source.material);
  // The jet is drawn in receiver units. Leave room for drift along a tall neck.
  const receiver = glassFor(into.kind);
  if (into.kind.startsWith("flask_")) {
    const bore = 100 - 2 * receiver.rimInset;
    plan.width = Math.min(plan.width, (bore - 1) / Math.sqrt(1 + (plan.pulses?.strength ?? 0)));
  }
  const wish = clock.frame - Math.max(0, age);
  const start = pourStart(wish, { source, target, side }, alongside);
  if (start - wish > MAX_WAIT_MS) return null;
  const top = liquidBefore.source.layers[liquidBefore.source.layers.length - 1]!;
  return {
    id: pourId(effect),
    at: effect.at,
    source,
    target,
    start,
    plan,
    colour: top.srgb,
    before: liquidBefore,
    lipAt: { x: 50, y: -4 },
    travel: 0,
    surfaceY: receiver.by - 1,
  };
}
