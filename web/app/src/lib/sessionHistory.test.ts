import { expect, it } from "vitest";
import { SnapshotHistory } from "./sessionHistory";

it("evicts old snapshots and discards abandoned branches", () => {
  const history = new SnapshotHistory();
  for (let i = 0; i <= 40; ++i) history.set(i, String(i));
  expect(history.get(0)).toBeUndefined();
  expect(history.get(1)).toBe("1");
  history.truncate(20);
  expect(history.get(20)).toBe("20");
  expect(history.get(21)).toBeUndefined();
  history.set(21, "replacement");
  expect(history.get(21)).toBe("replacement");
  expect(history.get(40)).toBeUndefined();
});
