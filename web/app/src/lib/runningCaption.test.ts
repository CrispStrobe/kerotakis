import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const catalog = readFileSync(new URL("components/Catalog.svelte", import.meta.url), "utf8");
const toolbar = readFileSync(new URL("components/GuidePositionSelect.svelte", import.meta.url), "utf8");
const app = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");

describe("the running guide", () => {
  it("uses space in the work area on the selected edge", () => {
    expect(app.indexOf("bind:running={catalogRunning}")).toBeGreaterThan(app.indexOf('<div class="work-area"'));
    expect(app.indexOf("bind:running={catalogRunning}")).toBeLessThan(app.indexOf("<main data-pane={pane}>"));
    expect(app).toContain("catalogRunning || session.lesson ? guidePosition");
    expect(catalog).toMatch(/\.scrim\.running\s*\{[^}]*position:\s*static/);
    expect(catalog).toMatch(/\.scrim\.running\s*\{[^}]*max-height:\s*\d+dvh/);
    expect(catalog).toMatch(/\.scrim\.running\.side\s*\{[^}]*flex-basis:/);
  });

  it("compacts the details while keeping the current command and run controls", () => {
    const details = /<div id="run-guide-details" hidden=\{compact\}>([\s\S]*?)<\/div>/.exec(catalog)?.[1];
    expect(details).toContain("onshowjournal");
    expect(details).not.toContain("step?.line");
    expect(details).not.toContain("dock-controls");
    expect(catalog).toContain('controls="run-guide-details"');
    expect(toolbar).toContain('aria-expanded={!compact} aria-controls={controls}');
    expect(catalog).toMatch(/\.dock-controls\s*\{[^}]*flex:\s*none/);
  });

  it("keeps the bottom of the glass in view and prevents implicit closure of a paused run", () => {
    expect(catalog).toMatch(/scrollIntoView\(\{\s*block:\s*"end"/);
    expect(catalog).toContain("!running && onclose()");
    expect(app).toMatch(/function closeCatalog\(\) \{\n\s*if \(catalogRunning\) return;/);
  });
});
