import { tracePath, type FoamTrace, type FoamPoint } from "./foamTrace";

/** A missing exterior volume is unobserved, never zero. Video frames can
 * usually resolve standing height well before runoff can be quantified. */
export type Reading = Pick<FoamPoint, "seconds" | "heightCm"> & {
  outsideMl: number | null;
  overflow?: boolean;
};
export interface Recording {
  vessel: string;
  source: string;
  conditions: string;
  fps: number | null;
  points: Reading[];
}

type Issue = "metadata" | "shape" | "rows" | "overlap";
type Result<T> = { value: T; issue?: never } | { issue: Issue; value?: never };

function positiveNumber(field: string): number {
  const x = /^\d+(?:\.\d+)?$/.test(field) ? Number(field) : NaN;
  return Number.isFinite(x) && x <= 1e9 ? x : NaN;
}

/** Strict, small interchange format. No URL fetches or formula evaluation.
 * Seconds refer to the vessel clock, and frame 0 to its agreed origin. */
export function readRecording(csv: string, label: string, heightCm: number): Result<Recording> {
  if (csv.length > 100000) return { issue: "rows" };
  const lines = csv.trim().split(/\r?\n/).map(line => line.trim());
  const metadata = new Map<string, string>();
  let row = 0;
  while (lines[row]?.startsWith("#")) {
    const m = /^#\s*(source|conditions|vessel|fps)\s*=\s*(.+)$/.exec(lines[row++]!);
    if (!m || metadata.has(m[1]!)) return { issue: "metadata" };
    metadata.set(m[1]!, m[2]!.trim());
  }
  const source = metadata.get("source"), conditions = metadata.get("conditions");
  if (!source || !conditions || !metadata.get("vessel")) return { issue: "metadata" };
  if (metadata.get("vessel") !== label) return { issue: "shape" };
  const header = lines[row++];
  const visibility = header?.endsWith(",overflow");
  const fields = visibility ? header!.slice(0, -",overflow".length) : header;
  const frames = fields === "frame,height_cm,outside_ml";
  const fps = frames ? positiveNumber(metadata.get("fps") ?? "") : null;
  if (frames ? !fps : fields !== "time_s,height_cm,outside_ml" || metadata.has("fps")) return { issue: "rows" };
  const points: Reading[] = [];
  for (; row < lines.length; row++) {
    const columns = lines[row]!.split(",").map(f => f.trim());
    if (columns.length !== (visibility ? 4 : 3) || points.length >= 1000) return { issue: "rows" };
    const time = positiveNumber(columns[0]!);
    const height = positiveNumber(columns[1]!);
    const outsideMl = columns[2] === "" ? null : positiveNumber(columns[2]!);
    const seconds = time / (fps ?? 1);
    if ((frames && !Number.isInteger(time)) || !Number.isFinite(seconds) ||
      !(seconds > (points.at(-1)?.seconds ?? -1)) || !(height <= heightCm) ||
      (outsideMl !== null && !Number.isFinite(outsideMl))) return { issue: "rows" };
    const point: Reading = { seconds, heightCm: height, outsideMl };
    const flag = columns[3];
    if (flag) {
      if (flag !== "yes" && flag !== "no") return { issue: "rows" };
      point.overflow = flag === "yes";
      if (outsideMl !== null && point.overflow !== (outsideMl > 0)) return { issue: "rows" };
    }
    points.push(point);
  }
  if (points.length < 2) return { issue: "rows" };
  return { value: { source, conditions, vessel: label, fps, points } };
}

/** Search the original timeline before clipping to the shared window.
 * Interpolating a volume does not establish when the rim was crossed.
 * A later burst cannot replace a censored first one. */
function firstOverflow(points: readonly Reading[], start: number, end: number): [number, number] | null {
  let dry: number | null = null;
  for (const p of points) {
    const wet = p.overflow ?? (p.outsideMl === null ? null : p.outsideMl > 0);
    if (wet === null) continue;
    if (wet) return dry !== null && dry >= start && p.seconds <= end ? [dry, p.seconds] : null;
    dry = p.seconds;
  }
  return null;
}

function landmarks(points: readonly Reading[], rimIntervalS: [number, number] | null, path?: readonly Reading[]) {
  let peak = 0;
  for (const [i, p] of points.entries()) {
    if (p.heightCm > points[peak]!.heightCm) peak = i;
  }
  const high = points[peak]!;
  // Follow the original path down from the matched peak. A dose or
  // withdrawal is a step, even between widely spaced observations.
  const end = points.at(-1)!;
  const descent = path ? [high, ...path.filter(p => p.seconds > high.seconds && p.seconds <= end.seconds), end]
    : points.slice(peak);
  let halfHeightS: number | null = null;
  for (let i = 1; i < descent.length; i++) {
    const a = descent[i - 1]!, b = descent[i]!;
    if (high.heightCm > 0 && b.heightCm <= high.heightCm / 2) {
      halfHeightS = a.seconds - high.seconds +
        (b.seconds - a.seconds) * (a.heightCm - high.heightCm / 2) / (a.heightCm - b.heightCm);
      break;
    }
  }
  return { peakCm: high.heightCm, peakAtS: high.seconds, halfHeightS, rimIntervalS };
}

/** Sample the model only where observations exist, without rescaling its
 * clock or extrapolating. Both summaries use the same observation times. */
export function compareFoam(model: FoamTrace, observed: Recording) {
  if (model.label !== observed.vessel) return null;
  const samples = model.points;
  if (samples.length < 2) return null;
  const rows = [];
  let i = 1;
  for (const actual of observed.points) {
    const t = actual.seconds;
    if (t < samples[0]!.seconds || t > samples.at(-1)!.seconds) continue;
    while (samples[i]!.seconds < t) i++;
    const a = samples[i - 1]!, next = samples[i]!;
    const b = t < next.seconds && next.before ? next.before : next;
    const u = (t - a.seconds) / (next.seconds - a.seconds);
    const heightCm = a.heightCm + (b.heightCm - a.heightCm) * u;
    const outsideMl = actual.outsideMl === null ? null : a.outsideMl + (b.outsideMl - a.outsideMl) * u;
    rows.push({
      actual, predicted: { seconds: t, heightCm, outsideMl },
      heightErrorCm: heightCm - actual.heightCm,
      outsideErrorMl: outsideMl === null ? null : outsideMl - actual.outsideMl!,
    });
  }
  if (rows.length < 2) return null;
  const start = rows[0]!.actual.seconds, end = rows.at(-1)!.actual.seconds;
  const measured = landmarks(rows.map(row => row.actual), firstOverflow(observed.points, start, end));
  const path = tracePath(samples);
  const predicted = landmarks(rows.map(row => row.predicted),
    model.truncated ? null : firstOverflow(path, start, end), path);
  const outside = rows.flatMap(row => row.outsideErrorMl === null ? [] : [row.outsideErrorMl]);
  const rms = (values: number[]) => Math.sqrt(values.reduce((sum, x) => sum + x * x, 0) / values.length);
  return {
    measured, predicted, rows, excluded: observed.points.length - rows.length,
    heightRmseCm: rms(rows.map(row => row.heightErrorCm)),
    outsideRmseMl: outside.length ? rms(outside) : null,
    peakErrorCm: predicted.peakCm - measured.peakCm,
    halfHeightErrorS: predicted.halfHeightS === null || measured.halfHeightS === null
      ? null : predicted.halfHeightS - measured.halfHeightS,
  };
}
