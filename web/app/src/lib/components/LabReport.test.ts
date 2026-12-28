import { afterEach, describe, expect, it } from "vitest";
import { render } from "svelte/server";
import { i18n } from "../i18n.svelte";
import { emptyLabWork, reportMarkdown } from "../labWork";
import LabReport from "./LabReport.svelte";
import LabReportPrint from "./LabReportPrint.svelte";

afterEach(() => i18n.setLocale("en"));

describe("comparing a prediction with the observed endpoints", () => {
  for (const [locale, title, missing, unresolved] of [
    ["en", "Prediction and result", "Endpoint status unavailable", "Target not reached within 10 doses"],
    ["de", "Vorhersage und Ergebnis", "Endpunktstatus nicht verfügbar", "Ziel nach 10 Zugaben nicht erreicht"],
    ["fr", "Prédiction et résultat", "État du point final indisponible", "Cible non atteinte après 10 ajouts"],
  ] as const) {
    it(`keeps both kinds of missing evidence in the editor, printout and notebook in ${locale}`, () => {
      i18n.setLocale(locale);
      const work = emptyLabWork();
      work.report = { ...work.report, prediction: "8 mL", comparison: "One match", studyId: "trial" };
      work.studies.push({
        id: "trial", position: 1, source: ["add v1 water 20mL"], variable: "incrementMl",
        setup: { vessel: 0, titrant: "NaOH", molarity: 0.1, incrementMl: 0.5, maxSteps: 10, targetPh: 7 },
        rows: [
          { value: 0.25, reached: null, endpointMl: null },
          { value: 0.5, reached: false, endpointMl: null },
          { value: 1, reached: true, endpointMl: 8 },
        ],
      });
      const editor = render(LabReport, {
        props: { work, observation: null, onchange: () => {}, onclose: () => {} },
      }).body;
      expect(editor).toContain('role="status"');
      for (const output of [editor, render(LabReportPrint, { props: { work } }).body, reportMarkdown(work).join("\n")]) {
        for (const text of [title, "One match", missing, unresolved, "8.0000"]) expect(output).toContain(text);
      }
    });
  }
});
