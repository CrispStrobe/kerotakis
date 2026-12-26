import { describe, expect, it, vi } from "vitest";
import { frameSize, FxRenderer } from "./fxRenderer";

describe("the shared effects canvas", () => {
  it("can draw a rising head without reallocating its render targets every frame", () => {
    const sizes = new Set<number>();
    for (let height = 1; height <= 180; height++) {
      const frame = frameSize({ x: 0, y: 120 - height, width: 52.3, height, scale: 1.5 });
      expect(frame.width).toBe(78);
      expect(frame.height).toBe(Math.round(height * 1.5));
      expect(frame.storageWidth).toBeGreaterThanOrEqual(frame.width);
      expect(frame.storageHeight).toBeGreaterThanOrEqual(frame.height);
      expect(frame.storageHeight - frame.height).toBeLessThan(64);
      sizes.add(frame.storageHeight);
    }
    expect(sizes.size).toBeLessThanOrEqual(5);
  });

  it("copies only the active view from a previously enlarged canvas, registered to the glass", () => {
    const canvas = { width: 512, height: 448 };
    const drawImage = vi.fn();
    const view = { x: -8, y: -3, width: 52.3, height: 107.5, scale: 1.5 };
    FxRenderer.prototype.blit.call(
      { canvas } as FxRenderer,
      { drawImage } as unknown as CanvasRenderingContext2D,
      view, -50, -62,
    );
    expect(drawImage).toHaveBeenCalledWith(canvas, 0, 448 - 161, 78, 161, 63, 89, 78, 161);
  });
});
