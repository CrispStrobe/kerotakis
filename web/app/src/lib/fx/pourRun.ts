/** Turning an accepted transfer into the one run its three pictures share. */
import { KINDS } from "../glassware";
import type { Effect } from "../magnitudes";
import type { PourRun } from "./liquidMotion";
import { pourPlan } from "./pourMotion";

/** Seen later than this, a pour is history and is not acted out. */
const FRESH_MS = 900;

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
  const plan = pourPlan(KINDS[from.kind] ?? KINDS.beaker!, liquidBefore.source.volumeL, fraction, side);
  const top = liquidBefore.source.layers[liquidBefore.source.layers.length - 1]!;
  return {
    id: pourId(effect),
    source,
    target,
    start: clock.frame - Math.max(0, age),
    plan,
    colour: top.srgb,
    before: liquidBefore,
    lipAt: { x: 50, y: -4 },
    travel: 0,
    surfaceY: (KINDS[into.kind] ?? KINDS.beaker!).by - 1,
  };
}
