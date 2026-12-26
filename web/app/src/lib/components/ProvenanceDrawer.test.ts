import { render } from "svelte/server";
import { expect, it } from "vitest";
import type { ProvenanceReport } from "../provenance";
import ProvenanceDrawer from "./ProvenanceDrawer.svelte";

const report: ProvenanceReport = {
  routes: [
    { solver: "a", kind: "computed", outcome: "answered", eventCount: 1, chemistry: true },
    { solver: "b", kind: "curated", outcome: "declined", eventCount: 0, chemistry: true },
    { solver: "c", kind: "qualitative", outcome: "answered", eventCount: 0, chemistry: false },
  ],
  sources: [], gaps: [], headline: null, empty: false,
  validity: [{ instrument: "ph", note: "Valid at room temperature" }],
};

it("shows bounds before expansion and attributes only contributing routes", () => {
  const view = (register: string) => render(ProvenanceDrawer, {
    props: { register, report, onclose() {} },
  }).body;
  const simple = view("lv1");
  expect(simple).toContain("Valid at room temperature");
  expect(simple).toContain("Basis of the result · computed");
  expect(simple).not.toContain("curated");
  expect(simple).not.toContain("qualitative");
  expect(simple).toContain('aria-expanded="false"');
  expect(view("lv2")).toContain("curated");
});
