import { describe, expect, it } from "vitest";
import { EMPTY_BENCH_LAYOUT } from "./benchLayout";
import { emptyLabWork, hasLabWork, reflectionPrompt, readLabWork, reportMarkdown, studyOverlay, savedStudyComparison, studyChart, studyCsv, type LabWork } from "./labWork";
import { exportPortableLab, readPortableLab } from "./portableLab";
import type { Session } from "./session.svelte";

const session = { exportLab: () => "add v1 water 20mL", position: 1, register: "lv1", feed: [] } as unknown as Session;

function workSample(): LabWork {
  return {
    report: { prediction: "A larger dose may overshoot.", explanation: "The endpoint is interval-limited.", studyId: "study-1",
      observations: [{ position: 1, command: "add v1 water 20mL", observation: "Clear solution" }] },
    studies: [{ id: "study-1", variable: "incrementMl", position: 1, source: ["add v1 water 20mL"],
      setup: { vessel: 0, titrant: "NaOH", molarity: 0.1, incrementMl: 0.5, maxSteps: 100, targetPh: 7 },
      rows: [{ value: 0.5, endpointMl: 8, reached: true }, { value: 1, endpointMl: null, reached: false }] }],
  };
}

describe("portable lab evidence", () => {
  it("round-trips the report, study settings, sample history, and reached and unreached endpoints", () => {
    const work = workSample();
    const restored = readPortableLab(exportPortableLab(session, EMPTY_BENCH_LAYOUT, work));
    expect(restored.labWork).toEqual(work);
    expect(studyChart(restored.labWork!.studies[0]!)?.series[0]).toMatchObject({ points: [[0.5, 8]] });
    expect(studyCsv(restored.labWork!.studies[0]!)).toContain("NaOH,0.1,,not_reached,v1,7,1,100,1,dose_size");
    expect(reportMarkdown(restored.labWork!).join("\n")).toContain("Clear solution");
  });

  it("continues to read earlier sessions without report or study data", () => {
    const old = exportPortableLab(session, EMPTY_BENCH_LAYOUT);
    expect(JSON.parse(old)).not.toHaveProperty("labWork");
    expect(readPortableLab(old).labWork).toEqual(emptyLabWork());
  });

  it("uses a common axis for compatible studies and leaves missing endpoints unplotted", () => {
    const first = workSample().studies[0]!;
    const second = { ...first, id: "study-2",
      rows: [{ value: 0.5, endpointMl: null, reached: null }, { value: 1, endpointMl: 9, reached: true }] };
    const labels = ["Study 1", "Study 3"] as const;
    expect(savedStudyComparison(first, second, labels)).toMatchObject({
      x: { unit: "mL" },
      series: [{ name: "Study 1", points: [[0.5, 8]] }, { name: "Study 3", points: [[1, 9]] }],
    });
    expect(savedStudyComparison(first, { ...second, variable: "molarity" }, labels)).toBeNull();
    expect(savedStudyComparison(first, first, labels)).toBeNull();
  });

  it("rejects detached study references and samples whose history does not match their recorded position", () => {
    const work = workSample();
    work.report.studyId = "missing";
    expect(() => readLabWork(work)).toThrow("Invalid report or saved study.");
    work.report.studyId = "study-1";
    work.studies[0]!.source = [];
    expect(() => readLabWork(work)).toThrow("Invalid report or saved study.");
  });
});

it("overlays three distinct, compatible samples without inventing endpoints", () => {
  const first = workSample().studies[0]!;
  const studies = [first, { ...first, id: "two" }, { ...first, id: "three" }];
  const labels = ["A", "B", "C"];
  expect(studyOverlay(studies, labels)?.series).toEqual(labels.map(name =>
    ({ name, kind: "scatter", points: [[0.5, 8]] })));
  expect(studyOverlay(studies, ["A", "B", "A"])).toBeNull();
  expect(studyOverlay([first, studies[1]!, first], labels)).toBeNull();
  expect(studyOverlay([first, studies[1]!, { ...studies[2]!, variable: "molarity" }], labels)).toBeNull();
});

describe("prediction and evidence", () => {
  it("preserves comparisons without requiring them in older reports", () => {
    const work = emptyLabWork();
    work.report.comparison = "A smaller dose reached the target.";
    expect(hasLabWork(work)).toBe(true);
    const saved = readPortableLab(exportPortableLab(session, EMPTY_BENCH_LAYOUT, work)).labWork!;
    expect(reportMarkdown(saved)).toContain(work.report.comparison);
    expect(readLabWork(workSample()).report.comparison).toBeUndefined();
    expect(() => readLabWork({ ...work, report: { ...work.report, comparison: 42 } })).toThrow();
  });

  it("distinguishes missing endpoints from targets outside the dose range", () => {
    const work = workSample();
    work.report.observations = [];
    expect(reflectionPrompt(work)).toContain("Compare a trial");
    const row = work.studies[0]!.rows[0]!;
    row.endpointMl = null;
    row.reached = null;
    expect(reflectionPrompt(work)).toContain("missing");
    row.reached = false;
    expect(reflectionPrompt(work)).toContain("last dose");
    work.report.studyId = null;
    work.report.observations = [{ command: "inspect v1", position: 1, observation: "  " }];
    expect(reflectionPrompt(work)).toContain("Pin a step");
    work.report.observations[0]!.observation = "Clear";
    expect(reflectionPrompt(work)).toContain("supports or challenges");
    work.report.comparison = "The change was smaller.";
    expect(reflectionPrompt(work)).toContain("assumption");
    work.report.prediction = " ";
    expect(reflectionPrompt(work)).toContain("expect to observe");
  });
});
