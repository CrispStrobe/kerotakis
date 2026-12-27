/** The common clock for a falling pour and a dispensed liquid. Distances
 * are in the receiving glass's drawing, and time is slowed for playback. */
const GRAVITY = 1500;
const LIP_SPEED = 46;
const LIP_DRIFT = 15;

export interface Flow {
  runMs: number;
  /** Reference diameter before acceleration and air admission. */
  width: number;
  pulses?: AirAdmission;
}

export interface FlowMaterial {
  /** Temperature-dependent water reference, not a measured mixture viscosity. */
  viscosityCp?: number;
  /** Newtons per metre, including any modelled surfactant reduction. */
  tensionNm?: number;
}

export interface AirAdmission {
  cycles: number;
  strength: number;
}

/** A bounded playback model. Alternating air entry requires both a
 * restricted shoulder and a neck long enough for a liquid plug. Compare
 * bore with capillary length. A straight tube has no contracting shoulder.
 * Keep visual pacing separate from the engine's accepted transfer. */
export function discharge(boreMm: number, neckMm: number, bodyRatio: number, litres: number, material?: FlowMaterial) {
  const relative = (x: number | undefined, reference: number) =>
    x && x > 0 && Number.isFinite(x) ? Math.min(4, Math.max(.2, x / reference)) : 1;
  const viscosity = relative(material?.viscosityCp, 1);
  const tension = relative(material?.tensionNm, .072);
  const restrict = Math.max(0, Math.min(1, (bodyRatio - 1) / 1.5));
  const aspect = Math.min(4, neckMm / boreMm) * restrict;
  const capillaryMm = 1000 * Math.sqrt(.072 * tension / (1000 * 9.81));
  const occlusion = Math.min(1, Math.max(0, (12 * capillaryMm - boreMm) / 18));
  const plugMl = Math.PI * boreMm ** 2 * neckMm / 4000;
  const plugs = litres * 1000 / Math.max(1, plugMl);
  const strength = Math.min(.95, occlusion * Math.min(1, aspect / 1.6) *
    Math.min(1, plugs / 3) / Math.sqrt(viscosity));
  // Smoothly approach free drainage as the neck widens or shortens.
  const resistance = Math.pow(viscosity, .16 + .09 * aspect) *
    (1 + aspect * (.09 + .08 * Math.sqrt(tension)) + .24 * strength);
  const cycles = Math.min(8, Math.max(2, Math.round(Math.sqrt(plugs) + 1)));
  return { resistance, pulses: strength > .001 ? { cycles, strength } : undefined };
}

export interface StreamPoint { x: number; y: number; half: number }

/** An open mouth limits discharge. The hand also limits how fast a very
 * wide vessel pours. Compress the resulting time to the animation window.
 * The reference opening (10 cm²) and dose (100 mL) set the visual pace. */
export function pourDuration(litres: number, mouthAreaCm2: number, shortest: number, longest: number, resistance = 1): number {
  const load = Math.sqrt(Math.max(0, litres) / .1) * 10 * resistance / Math.max(.01, Math.min(14, mouthAreaCm2));
  return shortest + (longest - shortest) * load / (1 + load);
}

/** At a common launch speed, diameter goes as the square root of flux.
 * Limit extreme sizes for legibility and clearance through a small neck. */
export function streamWidth(litres: number, runMs: number): number {
  return Math.min(9, Math.max(1, 20 * Math.sqrt(Math.max(0, litres) * 1000 / runMs)));
}

// A periodic change of clock with strictly positive derivative. An
// integer number of cycles makes both endpoints exact even at low fps.
function phase(flow: Flow, t: number): number {
  const p = flow.pulses;
  if (!p || t <= 0 || t >= 1) return t;
  const omega = 2 * Math.PI * p.cycles;
  return t - p.strength * Math.sin(omega * t) / omega;
}

/** Cumulative share past the lip. The same integral sets the source
 * volume and, delayed by the flight time, the receiving volume. */
export function released(flow: Flow, elapsedMs: number): number {
  const t = phase(flow, Math.max(0, Math.min(1, elapsedMs / flow.runMs)));
  return .6 * t * t * (3 - 2 * t) + .4 * t;
}

/** Derivative of released, scaled to the peak of steady discharge. */
export function flux(flow: Flow, elapsedMs: number): number {
  const time = elapsedMs / flow.runMs;
  if (time < 0 || time > 1) return 0;
  const t = phase(flow, time);
  const p = flow.pulses;
  const rate = p ? 1 - p.strength * Math.cos(2 * Math.PI * p.cycles * time) : 1;
  return rate * (.4 + 3.6 * t * (1 - t)) / 1.3;
}

export function fallMs(distance: number): number {
  return 1000 * (Math.sqrt(LIP_SPEED ** 2 + 2 * GRAVITY * Math.max(0, distance)) - LIP_SPEED) / GRAVITY;
}

export function drift(distance: number): number {
  return LIP_DRIFT * fallMs(distance) / 1000;
}

export function flight(seconds: number) {
  return { y: LIP_SPEED * seconds + GRAVITY * seconds ** 2 / 2, speed: LIP_SPEED + GRAVITY * seconds };
}

/** Bound the whole pulse cycle using the same acceleration as section(). */
export function peakDiameter(flow: Flow, distance: number): number {
  const speed = flight(fallMs(distance) / 1000).speed;
  return flow.width * Math.sqrt((1 + (flow.pulses?.strength ?? 0)) * LIP_SPEED / speed);
}

/** A cross-section belongs to the parcel that left this many milliseconds
 * ago. As its velocity rises, the section shrinks to preserve Q = A v. */
function section(flow: Flow, elapsedMs: number, flightMs: number) {
  const { y, speed } = flight(flightMs / 1000);
  const rate = flux(flow, Math.min(flow.runMs, Math.max(0, elapsedMs - flightMs)));
  const diameter = flow.width * Math.sqrt(rate * LIP_SPEED / speed);
  return { y, speed, rate, diameter };
}

/** Bounded transfer of vertical momentum to waves, spray and the mixing
 * jet. A detached tail continues driving the surface until it lands. */
export function impact(flow: Flow, elapsedMs: number, distance: number) {
  const delay = fallMs(distance);
  if (elapsedMs <= delay || elapsedMs >= delay + flow.runMs) return null;
  const { speed, diameter, rate } = section(flow, elapsedMs, delay);
  const momentum = (flow.width / 6) ** 2 * rate * speed / 500;
  return { diameter, speed, strength: Math.min(1.7, Math.sqrt(momentum)) };
}

export function jetPath(flow: Flow, elapsedMs: number, distance: number, side: -1 | 0 | 1, contactDip = 0): StreamPoint[] {
  const delay = fallMs(distance);
  const head = Math.min(elapsedMs, delay);
  const tail = Math.max(0, elapsedMs - flow.runMs);
  if (tail >= head) return [];
  const steps = flow.pulses ? Math.max(18, Math.ceil(16 * flow.pulses.cycles * (head - tail) / flow.runMs)) : 18;
  return Array.from({ length: steps + 1 }, (_, i) => {
    const age = tail + (head - tail) * i / steps;
    const { y, diameter } = section(flow, elapsedMs, age);
    // At impact the jet depresses the surface locally. Continue into that
    // hollow without adding the wave displacement to the volume of liquid.
    const dip = i === steps && head === delay ? Math.max(0, contactDip) : 0;
    return { x: side * LIP_DRIFT * age / 1000, y: y + dip, half: diameter / 2 };
  });
}

/** Rising liquid shortens the flight, which changes how much has arrived.
 * Solve against this frame's surface, without borrowing the previous frame
 * or prematurely counting the liquid still in the air. */
export function arrivalShare(surfaceAt: (share: number) => number, deliveredAt: (y: number) => number): number {
  const first = deliveredAt(surfaceAt(0));
  if (first === 0) return 0;
  // Iterate up from the initial level. For a rapidly narrowing neck this
  // picks the first reachable intersection even when several are possible.
  let share = first;
  for (let i = 0; i < 12; i++) {
    const next = deliveredAt(surfaceAt(share));
    if (Math.abs(next - share) < 1e-10) return next;
    if (next < share) break;
    share = next;
  }
  // Near a vertical tangent (or a shrinking receiver), bound the work.
  let lo = 0, hi = 1;
  for (let i = 0; i < 30; i++) {
    const mid = (lo + hi) / 2;
    if (deliveredAt(surfaceAt(mid)) > mid) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}
