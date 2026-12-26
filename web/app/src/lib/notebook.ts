/**
 * GUI-022: the feed as a Markdown lab notebook. Everything a learner made
 * leaves the app (ROADMAP-GUI.md interaction principle 6): commands as
 * code, observations as text, hazards as called-out quotes, charts as
 * their data tables.
 */

import { seriesPoints } from "./chart";
import type { FeedEntry } from "./session.svelte";
import { t } from "./i18n.svelte";
import { reportMarkdown, type LabWork } from "./labWork";
import { engineText } from "./engineText";

export function notebookMarkdown(
  entries: FeedEntry[],
  meta: { title?: string; date?: string; register?: string; engine?: string | null; packs?: string[]; labWork?: LabWork } = {},
): string {
  const out: string[] = [];
  out.push(`# ${meta.title ?? t("Kerotakis lab notebook")}`);
  const line2: string[] = [];
  if (meta.date) line2.push(meta.date);
  if (meta.register) line2.push(`${t("register")} ${meta.register}`);
  if (meta.engine) line2.push(t("engine {identity}", { identity: meta.engine }));
  if (line2.length > 0) out.push("", line2.join(" · "));
  out.push("");

  if (meta.packs?.length) {
    out.push(`<details><summary>${t("Model pack versions")}</summary>`, "",
      ...meta.packs.map((pack) => "- " + pack), "", "</details>", "");
  }
  if (meta.labWork) out.push(...reportMarkdown(meta.labWork));

  for (const entry of entries) {
    switch (entry.kind) {
      case "command":
        out.push("```", `kero> ${entry.text}`, "```");
        break;
      case "line":
        if (entry.text && !/^v\d+:$/i.test(entry.text)) out.push(engineText(entry.text), "");
        for (const warning of entry.warnings ?? []) {
          out.push(`> ${engineText(warning)}`, "");
        }
        if (entry.assumption || entry.modelLimits?.length) {
          out.push(`<details><summary>ⓘ ${t(entry.assumption ? "model assumptions" : "model limits")}</summary>`, "");
          if (entry.assumption) out.push(engineText(entry.assumption), "");
          for (const limit of entry.modelLimits ?? []) out.push(engineText(limit), "");
          out.push("</details>", "");
        }
        if (entry.solverProvenance && !entry.solverProvenance.empty) {
          out.push(`<details><summary>ⓘ ${t("solver sources")}</summary>`, "");
          for (const source of entry.solverProvenance.sources) {
            const details = [source.engine, source.dataset, source.model, source.routing]
              .filter(Boolean).map(engineText).join(" · ");
            if (details) out.push(details, "");
            out.push(...source.datasetSources.map((citation) => `- ${citation}`), "");
          }
          for (const route of entry.solverProvenance.routes) {
            if (route.outcome === "declined" && !route.reason) continue;
            const label = [route.solver, t(route.kind), t(route.outcome)];
            if (route.reason) label.push(engineText(route.reason));
            out.push("- " + label.join(" · "));
          }
          for (const { note } of entry.solverProvenance.validity) out.push("> " + engineText(note));
          for (const { what } of entry.solverProvenance.gaps) out.push("> " + engineText(what));
          out.push("");
          out.push("</details>", "");
        }
        break;
      case "note":
        out.push(`*${engineText(entry.text)}*`, "");
        break;
      case "user-note":
        out.push(`> **${t("my note")}${entry.createdAt ? ` · ${entry.createdAt}` : ""}**`, `> ${entry.text}`, "");
        break;
      case "hazard":
        out.push(
          `> **${t(entry.severity || "hazard")}** — ${entry.hazardText && entry.realWorld
            ? `${engineText(entry.hazardText)} — ${engineText(entry.realWorld)}`
            : engineText(entry.text)}`,
          "",
        );
        break;
      case "refusal":
      case "error":
        out.push(`> ${engineText(entry.text)}`, "");
        break;
      case "chart": {
        if (!entry.chart) break;
        const c = entry.chart;
        out.push(`### ${engineText(c.title)}`, "");
        const axis = (a: { label: string; unit?: string }) =>
          a.unit ? `${engineText(a.label)} (${engineText(a.unit)})` : engineText(a.label);
        for (const s of c.series) {
          out.push(
            `| ${axis(c.x)} | ${axis(c.y)} |`,
            "|---:|---:|",
            ...seriesPoints(s).map(([x, y]) => `| ${x} | ${y} |`),
            "",
          );
        }
        if (c.provenance) out.push(`*${engineText(c.provenance)}*`, "");
        break;
      }
    }
  }
  return out.join("\n").replace(/\n{3,}/g, "\n\n") + "\n";
}
