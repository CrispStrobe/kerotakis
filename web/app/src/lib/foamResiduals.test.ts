import { describe, expect, it } from "vitest";
import { compareFoam, readRecording, type Recording } from "./foamResiduals";

const label = "flask_18_30_45";
const model = { id: 0, label, points: [
  { seconds: 0, heightCm: 2, outsideMl: 0 },
  { seconds: 2, heightCm: 10, outsideMl: 60 },
  { seconds: 6, heightCm: 2, outsideMl: 0 },
] };
const meta = "# source=synthetic fixture\n# conditions=linear segments\n# vessel=" + label + "\n";
const header = "time_s,height_cm,outside_ml\n";
const read = (rows: string) => readRecording(meta + header + rows, label, 12.5);

describe("illustrative traces are regression data only", () => {
  it("uses the recording clock, brackets overflow and preserves missing measurements", () => {
    const clip = readRecording(meta + "# fps=25\nframe,height_cm,outside_ml\n0,2,0\n25,5,\n50,9,55\n150,1,0\n175,0,0", label, 12.5);
    expect(clip.value?.points[1]).toEqual({ seconds: 1, heightCm: 5, outsideMl: null });
    const report = compareFoam(model, clip.value!)!;
    expect(report.excluded).toBe(1);
    expect(report.rows).toHaveLength(4);
    expect(report.rows[1]!.outsideErrorMl).toBeNull();
    expect(report.measured.rimIntervalS).toEqual([0, 2]);
    expect(report.predicted.rimIntervalS).toEqual([0, 2]);
    expect(report.heightRmseCm).toBeCloseTo(Math.sqrt(.75));
    expect(report.outsideRmseMl).toBeCloseTo(5 / Math.sqrt(3));
    expect(report.peakErrorCm).toBe(1);
    expect(report.halfHeightErrorS).toBeCloseTo(.25);
  });

  it("does not invent overflow times or a half height from censored traces", () => {
    const partial = read("1,6,30\n2,10,60\n3,9,")!;
    const report = compareFoam(model, partial.value!)!;
    expect(report.predicted.rimIntervalS).toBeNull();
    expect(report.measured.rimIntervalS).toBeNull();
    expect(report.halfHeightErrorS).toBeNull();
    const heights = read("0,2,\n2,10,\n6,2,").value!;
    expect(compareFoam(model, heights)?.outsideRmseMl).toBeNull();
    expect(compareFoam(model, heights)?.heightRmseCm).toBe(0);
  });

  it("rejects a mismatched vessel and excludes times outside the model", () => {
    const late: Recording = read("6,2,\n7,1,").value!;
    expect(compareFoam(model, late)).toBeNull();
    expect(readRecording(meta + header + "0,0,\n2,8,", "beaker", 12.5).issue).toBe("shape");
    expect(readRecording(header + "0,0,\n2,8,", label, 12.5).issue).toBe("metadata");
  });

  it.each(["1,2,0", "1,2,0\n1,4,0", "2,2,\n0,0,", "0,13,\n1,1,", "0,-1,\n2,1,",
    "0,NaN,0\n1,1,", "0,1,-1\n1,2,", "0,1,0,4\n1,2,3"])("rejects ambiguous observations %s", rows => {
    expect(read(rows).issue).toBe("rows");
  });
});
