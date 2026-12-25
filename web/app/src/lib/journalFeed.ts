import type { FeedEntry } from "./session.svelte";
import { buildProvenance, carryRouting, type ProvenanceStep } from "./provenance";
import { t } from "./i18n.svelte";

/**
 * What the journal shows, as a function rather than as markup.
 *
 * This lived inside `Feed.svelte` until a header rebuild emptied the log
 * without any test noticing: the header had started rendering the session's
 * STATUS notes as icons and, to avoid saying the same thing twice, the
 * filter dropped every entry carrying a `status`. On a freshly loaded or
 * restored bench those two notes are the ONLY entries there are, so the
 * logbook opened completely blank — four grey glyphs and nothing under
 * them. Nothing in the suite could see it, because the rule that decided
 * it was a `$derived` inside a component no test could render.
 *
 * So it is here, where a test can ask it directly, in every toggle state,
 * with a realistic feed.
 */

/**
 * Render only the tail of a very long session: the exports keep every entry,
 * the DOM does not have to (low-end budget). 400 entries is far beyond what
 * a screen shows and well within what a Chromebook lays out.
 */
export const JOURNAL_WINDOW = 400;

/**
 * The session notes that are STATUS rather than observation: whether the
 * solver is attached, and whether a save came back.
 *
 * They keep an icon so they read as the session's own bookkeeping rather
 * than as chemistry — but they stay IN the log, because they are the first
 * two lines of the record and, for a bench that has not run a command yet,
 * the only ones. The notebook export writes them out for the same reason.
 */
export const STATUS_ICONS: Record<string, string> = {
  "bench-live": "◉",
  "bench-shipped": "◌",
  restored: "⟳",
  "restore-failed": "⚠",
  // The supply cabinet: asked to exhaustion and silent, or answering
  // again after having been. Bookkeeping in exactly the same sense as a
  // save that would not come back — a fact about this session rather
  // than about chemistry, and the only record of why a shelf reads
  // "unknown" in a deployment nobody is standing in front of.
  "cabinet-silent": "⚠",
  "cabinet-answered": "⟳",
};

export const statusIcon = (entry: FeedEntry): string | undefined =>
  entry.status ? STATUS_ICONS[entry.status] : undefined;

/** The vessel an entry is about, where its text names one. */
export function entryVessel(entry: FeedEntry): number | null {
  if (!["command", "line", "error", "refusal"].includes(entry.kind)) return null;
  const match = entry.text.match(entry.kind === "command" ? /\bv(\d+)\b/i : /^\s*v(\d+)\s*:/i);
  return match ? Number(match[1]) - 1 : null;
}

/** The chip carries the vessel, so the line does not repeat it. */
export function displayText(entry: FeedEntry): string {
  return entry.kind === "line" ? entry.text.replace(/^\s*v\d+\s*:\s*/i, "") : entry.text;
}

/** Keep sources and coverage limits next to their step's result for that vessel. */
export function resultFeedEntries(step: ProvenanceStep & {
  rendered: string[];
  events: unknown[];
  model_limit_lines?: number[];
  assumptions?: Record<number, string>;
}, sourceLabel: string): FeedEntry[] {
  const limitLines = new Set(step.model_limit_lines);
  const limits = new Map<number, Set<string>>();
  if (limitLines.size > 0) {
    for (const raw of step.events) {
      const event = raw as { event?: string; vessel?: unknown; what?: unknown } | null;
      if (event?.event !== "not_yet_modeled" || typeof event.vessel !== "number"
        || !Number.isInteger(event.vessel) || event.vessel < 0 || typeof event.what !== "string"
        || !event.what.trim()) continue;
      const explanations = limits.get(event.vessel) ?? new Set<string>();
      explanations.add(event.what.trim());
      limits.set(event.vessel, explanations);
    }
    // Keep the transcript if an older host supplied indices without reasons.
    if (limits.size === 0) limitLines.clear();
  }
  const warnings = new Map<number | null, Set<string>>();
  const warningLines = new Set<number>();
  for (const raw of step.events) {
    const event = raw as {
      event?: string; hazard?: unknown; real_world?: unknown; vessel?: unknown; severity?: unknown;
    } | null;
    if (event?.event !== "hazard_warning" && event?.event !== "spill_hazard") continue;
    const hazard = typeof event.hazard === "string" ? event.hazard.trim() : "";
    const advice = typeof event.real_world === "string" ? event.real_world.trim() : "";
    if (!hazard && !advice) continue;
    const vessel = typeof event.vessel === "number" && Number.isInteger(event.vessel) && event.vessel >= 0
      ? event.vessel : null;
    const reasons = warnings.get(vessel) ?? new Set<string>();
    let found = false;
    // Both strings come from the localized event. Retain the renderer's
    // severity and context (for example the spill destination) verbatim.
    for (const [index, line] of step.rendered.entries()) {
      if ((!hazard || line.includes(hazard)) && (!advice || line.includes(advice))) {
        reasons.add(line);
        warningLines.add(index);
        found = true;
      }
    }
    if (!found) {
      const severity = typeof event.severity === "string" && event.severity ? t(event.severity) : t("hazard");
      reasons.add([severity, hazard, advice].filter(Boolean).join(" — "));
    }
    warnings.set(vessel, reasons);
  }
  const entries = step.rendered.flatMap((text, index): FeedEntry[] =>
    limitLines.has(index) || warningLines.has(index) ? [] : [{
      kind: "line", text,
      ...(step.assumptions?.[index] ? { assumption: step.assumptions[index] } : {}),
    }],
  );
  const changes = carryRouting({}, {
    events: step.events.filter((event) => (event as { event?: string } | null)?.event === "solution_routed"),
  });
  const matched = new Map<number, FeedEntry>();
  for (const entry of entries) {
    const vessel = entryVessel(entry);
    if (vessel !== null) {
      matched.set(vessel, entry);
    } else if (limitLines.size > 0 || warnings.size > 0) {
      // At lv1 the vessel can be inside prose such as "You add water to v1."
      const mentioned = new Set([...entry.text.matchAll(/\bv(\d+)\b/gi)].map((match) => Number(match[1]) - 1));
      for (const id of mentioned) {
        if (mentioned.size === 1) matched.set(id, entry);
      }
    }
  }
  for (const id of Object.keys(changes)) {
    const vessel = Number(id);
    let entry = matched.get(vessel);
    if (!entry) {
      entry = { kind: "line", text: `v${vessel + 1}: ${sourceLabel}` };
      entries.push(entry);
      matched.set(vessel, entry);
    }
    entry.solverProvenance = buildProvenance(step, { vessel });
  }
  for (const [vessel, explanations] of limits) {
    const row: FeedEntry = matched.get(vessel) ?? { kind: "line", text: `v${vessel + 1}:` };
    row.modelLimits = [...explanations];
    if (!matched.has(vessel)) {
      entries.push(row);
      matched.set(vessel, row);
    }
  }
  for (const [vessel, reasons] of warnings) {
    const row = (vessel === null ? entries.at(-1) : matched.get(vessel))
      ?? { kind: "line", text: vessel === null ? "" : `v${vessel + 1}:` };
    row.warnings = [...new Set([...(row.warnings ?? []), ...reasons])];
    if (!entries.includes(row)) entries.push(row);
  }
  return entries;
}

/**
 * The entries the journal draws.
 *
 * ONE rule, and it is the view toggle's: the typed commands are the trace,
 * and "observations" hides them. Nothing else is ever dropped — no scope,
 * no status, no kind. A journal that hides entries by any rule the reader
 * did not ask for is a journal they cannot trust.
 */
export function journalEntries(
  entries: readonly FeedEntry[],
  options: { showTrace: boolean },
): FeedEntry[] {
  return entries.filter((entry) => options.showTrace || entry.kind !== "command");
}
