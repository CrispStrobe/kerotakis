import { describe, expect, it } from "vitest";
import { measureFrame, videoRecording, type FrameMark } from "./foamVideo";
import { compareFoam } from "./foamResiduals";

const scale = { width: 320, height: 300, rimY: 25, baseY: 275, insideCm: 12.5, offsetS: -1 };
const start = { videoSeconds: 1, liquidY: 225, foamY: 185, overflow: false };
const end = { videoSeconds: 3, liquidY: 225, foamY: 25, overflow: true };
const record = (frames: FrameMark[]) => videoRecording("flask_18_30_45", "clip A", "fixed", scale, frames);

describe("fixed camera ruler", () => {
  it("measures a head from the moving liquid, even when the frame resolution changes", () => {
    expect(measureFrame(scale, start)).toEqual({ seconds: 0, heightCm: 2, outsideMl: null, overflow: false });
    expect(measureFrame(scale, { ...start, liquidY: 235, foamY: 195 })?.heightCm).toBe(2);
    expect(measureFrame({ ...scale, width: 640, height: 600, rimY: 50, baseY: 550 },
      { ...start, liquidY: 450, foamY: 370 })?.heightCm).toBe(2);
    expect(measureFrame(scale, { ...end, foamY: 225 })?.heightCm).toBe(0);
  });

  it("retains the original scale, marks and times, even when seeking backwards", () => {
    const input = [end, start];
    const clip = record(input)!;
    expect(clip.ruler.frames).toEqual([start, end]);
    expect(input).toEqual([end, start]);
    expect(clip.ruler.offsetS).toBe(-1);
    const report = compareFoam({ id: 0, label: clip.vessel, points: [
      { seconds: 0, heightCm: 2, outsideMl: 0 }, { seconds: 2, heightCm: 10, outsideMl: 20 },
    ] }, clip)!;
    expect(report.measured.rimIntervalS).toEqual([0, 2]);
    expect(report.heightRmseCm).toBe(0);
    expect(report.outsideRmseMl).toBeNull();
  });

  it("rejects impossible scales, airborne plumes, duplicate timestamps and pre-roll", () => {
    for (const change of [{ baseY: 25 }, { height: 260 }, { width: 0 }, { offsetS: NaN }, { rimY: -1 }]) {
      expect(measureFrame({ ...scale, ...change }, start)).toBeNull();
    }
    for (const change of [{ foamY: 24 }, { foamY: 226 }, { liquidY: 280 }, { videoSeconds: .5 }, { foamY: 2.5 }]) {
      expect(measureFrame(scale, { ...start, ...change })).toBeNull();
    }
    expect(record([start, start])).toBeNull();
    expect(record([start])).toBeNull();
    expect(videoRecording("beaker", " ", "fixed", scale, [start, end])).toBeNull();
  });
});
