import { expect, it } from "vitest";
import { glassFor } from "./glassware";
import { replayFoam, replaySecond, resistance, survive } from "./foamBalance";
import { oxygen, oxygenChecks, retention, soap, times } from "./oxygenCurve";
import fixtures from "./foamSurvival.json";

const opts = { glass:glassFor("flask"), liquidMl:249, kelvin:298.15, drainage:90, ...soap };
const ml = oxygen[1]!.ml;

it("matches Rust for instantaneous, near-zero, decaying and uniform sources", () => {
  for (const [initial,added,seconds,expected] of fixtures as number[][]) {
    for (const n of [1,60]) {
      let remaining = initial!;
      for(let i=0;i<n;i++) remaining=survive(remaining,added!/n,Math.LN2*seconds!/180/n);
      expect(remaining).toBeCloseTo(expected!,10);
    }
  }
});

it("conserves gas and liquid in each snapshot including collapse and deposits", () => {
  const frames = replayFoam(times,ml,opts)!;
  const retained = retention(times,ml,180,.85)!;
  expect(frames).toHaveLength(241);
  for (const f of frames) {
    for (const value of Object.values(f)) expect(value).toBeGreaterThanOrEqual(0);
    expect(f.film+f.bath+f.deposited+f.wall).toBeCloseTo(opts.liquidMl,9);
    expect(f.top).toBeLessThanOrEqual(opts.glass.heightCm*10);
  }
  times.forEach((s,i) => {
    const f = frames[s]!;
    expect(f.gas+f.outside+f.collapsed+f.bypass).toBeCloseTo(ml[i]!,10);
    expect(f.gas+f.outside).toBeCloseTo(retained[i]!.trapped,10);
  });
  const last = frames.at(-1)!;
  expect(last.deposited).toBeGreaterThan(0);
  expect(last.drained).toBeGreaterThan(0);
  expect(last.collapsed).toBeGreaterThan(0);
});

it("resolves neck restriction at fixed capacity, with no overflow below the rim", () => {
  const wide = glassFor("wide_flask");
  expect(resistance(glassFor("tube"))).toBe(1);
  expect(resistance(glassFor("beaker"))).toBeCloseTo(1,10);
  expect(resistance(opts.glass)).toBeGreaterThan(resistance(wide));
  const narrowTrace = replayFoam(times,ml,opts)!;
  expect(narrowTrace[15]!.excess).toBeGreaterThan(replayFoam(times,ml,{...opts,glass:wide})![15]!.excess);
  const roomy = replayFoam(times,ml,{...opts,liquidMl:100})!;
  expect(roomy.every(f => f.excess===0 && f.outside===0 && f.deposited===0)).toBe(true);
});

it("isolates thermal expansion and film drainage from oxygen production", () => {
  const at = (kelvin:number, drainage:number) =>
    replayFoam(times,ml,{...opts,liquidMl:100,kelvin,drainage})!.at(-1)!;
  const cool = at(298.15,90), warm = at(318.15,90);
  expect(warm.gas).toEqual(cool.gas);
  expect(warm.foam/cool.foam).toBeCloseTo(318.15/298.15,9);
  expect(at(298.15,20).film).toBeLessThan(cool.film);
  expect(replayFoam(times,ml,{...opts,capture:0})!.at(-1)!.foam).toBe(0);
  for (const override of [{drainage:0},{liquidMl:251},{kelvin:400},{capture:NaN}])
    expect(replayFoam(times,ml,{...opts,...override})).toBeNull();
});

it("holds out both whole doses and records the deletion sensitivity", () => {
  expect(oxygenChecks(0).scaled).toBeCloseTo(.3875584,5);
  expect(oxygenChecks(1).scaled).toBeCloseTo(.5023199,5);
  for(const i of [0,1]) {
    const r=oxygenChecks(i);
    expect(r.unchanged).toBeGreaterThan(3);
    expect(r.low).toBeLessThan(r.high);
  }
});

it("never addresses a negative frame on startup and clamps a late callback", () => {
  expect(replaySecond(0,100,92,240)).toBe(0);
  expect(replaySecond(50,100,149,240)).toBe(50);
  expect(replaySecond(50,100,150,240)).toBe(51);
  expect(replaySecond(50,100,20000,240)).toBe(240);
});
