import type { Glassware } from "./glassware";

/** Same exact constant-source update as foam::advance_sources. Quantities
 * are expressed in one consistent volume unit at the same T and pressure. */
export function survive(previous: number, addition: number, x: number) {
  return previous * Math.exp(-x) + addition * (x ? -Math.expm1(-x) / x : 1);
}

// Geometric resistance index, normalised to a cylinder of the same volume
// and height. Integrate 1/r^4 exactly on each linearly tapered section.
// It controls illustrative residence time only, not a measured foam viscosity.
export function resistance(g: Glassware) {
  const diameter = 2 * Math.sqrt(g.capacity_ml / (Math.PI * g.heightCm));
  const mouth = g.sections.at(-1)!.b;
  const scale = diameter * mouth / (g.mouthMm / 10);
  // Only constrictions above the widest station impede exit. A rounded
  // floor can taper to radius zero and is never part of the outlet path.
  const start = g.sections.findIndex(s => s.a === g.iw);
  if (start < 0) return 1;
  return g.sections.slice(start).reduce((sum,{a,b,height}) => {
    const ratio = (scale/a)**2 * (scale/b)**2 * (a/b + 1 + b/a)/3;
    return sum + height/g.fh * Math.max(0,ratio-1);
  },1);
}

export type Scenario = {
  glass: Glassware; liquidMl: number; capture: number; halfLife: number;
  drainage: number; kelvin: number; gasFraction: number;
};

/** Replay measured increments on a fixed one-second clock, independent of
 * render cadence. Gas uses reference mL at 298.15 K throughout the ledger.
 * Water in films is borrowed from the bath and never created or counted twice.
 * The worksheet gives no temperature: thermal expansion is a what-if only. */
export function replayFoam(times: readonly number[], volumes: readonly number[], opts: Scenario) {
  const { glass: g, liquidMl, capture, halfLife, drainage, kelvin, gasFraction } = opts;
  if (!times.length || times.length !== volumes.length ||
      times.some((s,i) => !Number.isInteger(s) || s <= (times[i-1] ?? 0) || s > 3600 ||
        !Number.isFinite(volumes[i]) || volumes[i]! < (volumes[i-1] ?? 0)) ||
      ![liquidMl,capture,halfLife,drainage,kelvin,gasFraction].every(Number.isFinite) ||
      liquidMl <= 0 || liquidMl > g.capacity_ml || capture < 0 || capture > 1 ||
      halfLife <= 0 || drainage <= 0 || kelvin < 273.15 || kelvin > 373.15 ||
      gasFraction <= 0 || gasFraction >= 1) return null;
  const expansion = kelvin/298.15, loss = Math.LN2/halfLife;
  const wetLoss = loss + Math.LN2/drainage;
  const neck = resistance(g);
  // One-second reference crossing time, with a bounded geometry correction.
  const exitShare = -Math.expm1(-1/Math.max(.25, Math.min(60, Math.sqrt(neck))));
  let gas = 0, film = 0, outside = 0, wall = 0, deposited = 0;
  let collapsed = 0, bypass = 0, drained = 0, bath = liquidMl;
  const height = (ml: number) => 10*g.heightCm*g.volumeToHeight(Math.min(1,ml/g.capacity_ml));
  function snapshot(seconds: number) {
    const foam = gas*expansion + film;
    const excess = Math.max(0, bath + foam - g.capacity_ml);
    return { seconds, gas, outside, collapsed, bypass, bath, film, wall, deposited,
      drained, foam, excess, surface: height(bath), top: height(bath + foam),
      wetness: foam > 0 ? film/foam : 0 };
  }
  const frames = [snapshot(0)];
  for (const [i,end] of times.entries()) {
    const start = times[i-1] ?? 0;
    const made = (volumes[i]! - (volumes[i-1] ?? 0))/(end-start);
    for (let second=start+1; second<=end; second++) {
      const captured = bath > 0 ? made*capture : 0;
      const entrained = Math.min(bath, captured*expansion*(1-gasFraction)/gasFraction);
      bypass += made-captured;
      const before = gas+outside+captured;
      gas = survive(gas,captured,loss);
      outside *= Math.exp(-loss);
      collapsed += Math.max(0,before-(gas+outside));
      const prior = film+entrained;
      film = survive(film,entrained,wetLoss);
      const returned = Math.max(0,prior-film);
      drained += returned*(1-loss/wetLoss);
      bath = bath-entrained+returned;
      // Wall films drain onto the bench rather than back into the bath.
      const shed = wall * -Math.expm1(-wetLoss);
      wall -= shed;
      deposited += shed;
      const foam = gas*expansion+film;
      const fraction = foam > 0 ? exitShare*Math.min(1,Math.max(0,bath+foam-g.capacity_ml)/foam) : 0;
      outside += gas*fraction;
      wall += film*fraction;
      gas *= 1-fraction;
      film *= 1-fraction;
      frames.push(snapshot(second));
    }
  }
  return frames;
}

/** One model second per 50 ms. The first animation timestamp can precede
 * the click that scheduled it. Use the same clock for both endpoints. */
export function replaySecond(start: number, epoch: number, now: number, end: number) {
  return Math.min(end,start+Math.floor(Math.max(0,now-epoch)/50));
}
