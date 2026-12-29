import { afterEach, describe, expect, it } from "vitest";
import { render } from "svelte/server";
import CatalogModels from "./CatalogModels.svelte";
import { parseCodexDocument } from "../codex";
import { i18n } from "../i18n.svelte";
import codexExportJson from "../../../../../crates/kerotakis-codex/tests/golden/codex-export.json?raw";

const { models } = parseCodexDocument(JSON.parse(codexExportJson));

function text(html: string): string {
  return html.replace(/<!--[\s\S]*?-->/g, "").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
}

afterEach(() => i18n.setLocale("en"));

describe("CatalogModels localization", () => {
  it("renders all exported codex models with failure boundaries in English, German, and French", () => {
    expect(models.length).toBeGreaterThanOrEqual(28);
    const sample = models.find((m) => m.name_fr && m.fails_at_fr?.length === m.fails_at.length);
    expect(sample).toBeDefined();

    i18n.setLocale("en");
    const en = text(render(CatalogModels, { props: { models } }).body);
    expect(en).toContain(sample!.name);
    expect(en).toContain(sample!.fails_at[0]!);

    i18n.setLocale("de");
    const de = text(render(CatalogModels, { props: { models } }).body);
    expect(de).toContain(sample!.name_de!);
    expect(de).toContain(sample!.fails_at_de![0]!);

    i18n.setLocale("fr");
    const fr = text(render(CatalogModels, { props: { models } }).body);
    expect(fr).toContain(sample!.name_fr!);
    expect(fr).toContain(sample!.fails_at_fr![0]!);
    expect(fr).not.toContain(sample!.fails_at[0]!);
  });
});
