import { describe, expect, it } from "vitest";
import { moreOn } from "./scrollCue";

describe("a row that scrolls says so", () => {
  it("fades only the side that has more on it", () => {
    expect(moreOn(0, 300, 300)).toBe("");
    expect(moreOn(0, 300, 500)).toBe("end");
    expect(moreOn(90, 300, 500)).toBe("both");
    expect(moreOn(200, 300, 500)).toBe("start");
  });
  it("does not fade over a rounding error, or past the end of a bounce", () => {
    expect(moreOn(0, 300, 302)).toBe("");
    expect(moreOn(-20, 300, 500)).toBe("end");
    expect(moreOn(215, 300, 500)).toBe("start");
  });
});
