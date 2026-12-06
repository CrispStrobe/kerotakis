import { describe, expect, it } from "vitest";
import { EMPTY_BENCH_LAYOUT } from "./benchLayout";
import { emptyLabWork, readLabWork, reportMarkdown, studyChart, studyCsv, type LabWork } from "./labWork";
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

  it("rejects detached study references and samples whose history does not match their recorded position", () => {
    const work = workSample();
    work.report.studyId = "missing";
    expect(() => readLabWork(work)).toThrow("Invalid report or saved study.");
    work.report.studyId = "study-1";
    work.studies[0]!.source = [];
    expect(() => readLabWork(work)).toThrow("Invalid report or saved study.");
  });
});
