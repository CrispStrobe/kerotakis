import type { ChartSpec } from "./chart";
import { t } from "./i18n.svelte";
import type { TitrationSetup } from "./titration";

export type StudyVariable = "molarity" | "incrementMl";
export type StudyRow = { value: number; endpointMl: number | null; reached: boolean | null };
export type TitrationStudy = {
  id: string;
  variable: StudyVariable;
  setup: Required<TitrationSetup>;
  position: number;
  source: string[];
  rows: StudyRow[];
};
export type PinnedObservation = { position: number; command: string; observation: string };
export type LabReport = { prediction: string; comparison?: string; explanation: string; observations: PinnedObservation[]; studyId: string | null };
export type LabWork = { report: LabReport; studies: TitrationStudy[] };
export const LAB_WORK_KEY = "kerotakis.lab-work.v1";

export function emptyLabWork(): LabWork {
  return { report: { prediction: "", explanation: "", observations: [], studyId: null }, studies: [] };
}

export function hasLabWork({ report, studies }: LabWork): boolean {
  return Boolean(report.prediction || report.comparison || report.explanation || report.observations.length || report.studyId || studies.length);
}

function record(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : null;
}

function inRange(value: unknown, min: number, max: number): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= min && value <= max;
}

export function studyRange(variable: StudyVariable): [number, number] {
  return variable === "molarity" ? [0.001, 10] : [0.01, 100];
}

function validStudy(value: unknown): value is TitrationStudy {
  const study = record(value);
  const setup = record(study?.setup);
  if (!study || !setup || typeof study.id !== "string" || !study.id
    || (study.variable !== "molarity" && study.variable !== "incrementMl")
    || !inRange(study.position, 0, Number.MAX_SAFE_INTEGER) || !Number.isInteger(study.position)
    || !Array.isArray(study.source) || study.source.length !== study.position
    || !study.source.every((line) => typeof line === "string")
    || !inRange(setup.vessel, 0, Number.MAX_SAFE_INTEGER) || !Number.isInteger(setup.vessel)
    || (setup.titrant !== "NaOH" && setup.titrant !== "HCl")
    || !inRange(setup.molarity, ...studyRange("molarity")) || !inRange(setup.incrementMl, ...studyRange("incrementMl"))
    || !inRange(setup.targetPh, 0, 14) || !inRange(setup.maxSteps, 1, 100) || !Number.isInteger(setup.maxSteps)
    || !Array.isArray(study.rows) || study.rows.length < 2 || study.rows.length > 20) return false;
  const bounds = studyRange(study.variable);
  let previous = -Infinity;
  for (const value of study.rows) {
    const row = record(value);
    if (!row || !inRange(row.value, ...bounds) || row.value <= previous
      || (row.reached !== null && typeof row.reached !== "boolean")
      || (row.endpointMl !== null && (!inRange(row.endpointMl, 0, 10000) || row.reached !== true))) return false;
    previous = row.value;
  }
  return true;
}

export function readLabWork(value: unknown): LabWork {
  if (value === undefined) return emptyLabWork();
  const work = record(value);
  const report = record(work?.report);
  if (!work || !report || typeof report.prediction !== "string" || typeof report.explanation !== "string"
    || (report.comparison !== undefined && typeof report.comparison !== "string")
    || !Array.isArray(report.observations)
    || !report.observations.every((item) => {
      const observation = record(item);
      return observation && inRange(observation.position, 1, Number.MAX_SAFE_INTEGER)
        && Number.isInteger(observation.position) && typeof observation.command === "string"
        && typeof observation.observation === "string";
    }) || !Array.isArray(work.studies)
    || !work.studies.every(validStudy)) throw new Error(t("Invalid report or saved study."));
  const ids = new Set(work.studies.map((study) => study.id));
  if (ids.size !== work.studies.length || (report.studyId !== null && !ids.has(report.studyId as string))) {
    throw new Error(t("Invalid report or saved study."));
  }
  return work as LabWork;
}

export function studyTitle(variable: StudyVariable): string {
  return variable === "molarity" ? t("Titrant concentration study") : t("Dose size study");
}

export function studyAxis(variable: StudyVariable): { label: string; unit: string } {
  return variable === "molarity" ? { label: t("Titrant concentration"), unit: "mol/L" }
    : { label: t("Dose size"), unit: "mL" };
}

export function studyChart(study: TitrationStudy): ChartSpec | null {
  const points = studyPoints(study);
  return points.length ? {
    title: studyTitle(study.variable), x: studyAxis(study.variable),
    y: { label: t("Endpoint volume"), unit: "mL" },
    provenance: t("Computed from the sample at timeline step {step}.", { step: study.position }),
    series: [{ kind: "scatter", name: t("Endpoint volume"), points }],
  } : null;
}

function studyPoints(study: TitrationStudy): [number, number][] {
  return study.rows.flatMap(({ value, endpointMl }) => endpointMl === null ? [] : [[value, endpointMl]]);
}

export function savedStudyComparison(
  first: TitrationStudy,
  second: TitrationStudy,
  labels: readonly [string, string],
): ChartSpec | null {
  return studyOverlay([first, second], labels);
}

/** Keep trials that miss the endpoint in their study tables only. */
export function studyOverlay(studies: readonly TitrationStudy[], labels: readonly string[]): ChartSpec | null {
  const first = studies[0];
  if (!first || studies.length < 2 || studies.length > 3 || labels.length !== studies.length
    || new Set(labels).size !== labels.length || new Set(studies.map(({ id }) => id)).size !== studies.length
    || studies.some(({ variable }) => variable !== first.variable)) return null;
  const series = studies.map((study, index) => ({
    kind: "scatter" as const, name: labels[index]!, points: studyPoints(study),
  }));
  if (series.every(({ points }) => points.length === 0)) return null;
  return {
    title: t("Saved study comparison"),
    x: studyAxis(first.variable),
    y: { label: t("Endpoint volume"), unit: "mL" },
    series,
    provenance: studies.map((study, i) =>
      labels[i] + " · " + t("Step {step}", { step: study.position })).join(" / "),
  };
}

export function studyCsv(study: TitrationStudy): string {
  const { setup } = study;
  const rows = ["titrant,concentration_mol_per_l,endpoint_volume_ml,endpoint_status,sample_vessel,target_ph,dose_ml,max_doses,timeline_step,swept_variable"];
  for (const row of study.rows) {
    const status = row.endpointMl !== null ? "reached" : row.reached === false ? "not_reached" : "unavailable";
    rows.push([setup.titrant, study.variable === "molarity" ? row.value : setup.molarity,
      row.endpointMl ?? "", status, `v${setup.vessel + 1}`, setup.targetPh,
      study.variable === "incrementMl" ? row.value : setup.incrementMl, setup.maxSteps, study.position,
      study.variable === "molarity" ? "concentration" : "dose_size"].join(","));
  }
  return rows.join("\r\n") + "\r\n";
}

export function endpointText(row: StudyRow, maxSteps: number): string {
  return row.endpointMl !== null ? row.endpointMl.toPrecision(5)
    : row.reached === false ? t("Target not reached within {count} doses", { count: maxSteps }) : t("Endpoint status unavailable");
}

/** Guide a comparison without grading a student's text or filling in missing data. */
export function reflectionPrompt({ report, studies }: LabWork): string {
  if (!report.prediction.trim()) return t("Write what you expect to observe and why.");
  const study = studies.find(({ id }) => id === report.studyId);
  if (!study && !report.observations.some(({ observation }) => observation.trim())) {
    return t("Pin a step with an observation or attach a study.");
  }
  if (study?.rows.some((row) => row.reached === null || (row.reached && row.endpointMl === null))) {
    return t("Some endpoint measurements are missing. What can you conclude from the available evidence?");
  }
  if (study?.rows.some((row) => row.reached === false)) {
    if (study.rows.some((row) => row.reached)) {
      return t("Compare a trial that reached the endpoint with one that did not. What differed?");
    }
    return t("The trials ended before reaching the endpoint. What did you observe by the last dose?");
  }
  if (!report.comparison?.trim()) return t("Which observation supports or challenges your prediction?");
  if (!report.explanation.trim()) return t("Use a measurement or an observation to explain the result.");
  return t("Which assumption in the simulation could affect your conclusion?");
}

export function reportMarkdown(work: LabWork): string[] {
  const { report } = work;
  if (!report.prediction && !report.comparison && !report.explanation && !report.observations.length && !report.studyId) return [];
  const out = [`## ${t("Lab report")}`, ""];
  if (report.prediction) out.push(`### ${t("Prediction")}`, "", report.prediction, "");
  if (report.observations.length || report.studyId) out.push(`### ${t("Evidence")}`, "");
  for (const item of report.observations) {
    out.push(`- ${t("Step {step}", { step: item.position })} · ${item.command}${item.observation ? ` · ${item.observation}` : ""}`);
  }
  if (report.observations.length) out.push("");
  const study = work.studies.find(({ id }) => id === report.studyId);
  if (study) {
    const axis = studyAxis(study.variable);
    out.push(`#### ${studyTitle(study.variable)}`, "", t("Computed from the sample at timeline step {step}.", { step: study.position }), "",
      `| ${axis.label} (${axis.unit}) | ${t("Endpoint volume")} (mL) |`, "|---:|---|",
      ...study.rows.map((row) => `| ${row.value.toPrecision(5)} | ${endpointText(row, study.setup.maxSteps)} |`), "");
  }
  if (report.comparison) out.push(`### ${t("Prediction and result")}`, "", report.comparison, "");
  if (report.explanation) out.push(`### ${t("Explanation")}`, "", report.explanation, "");
  return out;
}
