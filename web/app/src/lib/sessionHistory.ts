import type { EngineHost } from "./host/EngineHost";
import { t } from "./i18n.svelte";
import { parseLesson } from "./lesson";
import { outcomeComplete, outcomeMissionContract } from "./outcomeMission";

export type SavedLesson = {
  name: string;
  source: string;
  cursor: number;
  baseline: number;
  secured: string[];
  evidence: string[];
};

/** A snapshot belongs to exactly one command prefix. A new branch
 * invalidates every later prefix, even when the log grows back. */
export class SnapshotHistory {
  private entries = new Map<number, string>();

  get(position: number) { return this.entries.get(position); }
  clear() { this.entries.clear(); }

  set(position: number, snapshot: string) {
    this.entries.set(position, snapshot);
    if (this.entries.size > 40) this.entries.delete(this.entries.keys().next().value!);
  }

  truncate(position: number) {
    for (const key of this.entries.keys()) if (key > position) this.entries.delete(key);
  }
}

/** Preflight the entire history, including commands beyond the current cursor.
 * Recipe names and revisions belong to the engine, never a client alias table. */
export async function migrateSavedLog(host: EngineHost, log: unknown[]): Promise<string[]> {
  if (log.length === 0) return [];
  const parseLegacy = host.parseLegacy;
  if (typeof parseLegacy !== "function") {
    throw new Error(t("the engine cannot safely migrate saved commands"));
  }
  const canonical: string[] = [];
  for (const line of log) {
    if (typeof line !== "string" || !line.trim() || /[\r\n\0]/.test(line)) {
      throw new Error(t("the saved history contains an invalid command"));
    }
    const parsed = await parseLegacy.call(host, line);
    if (!parsed || parsed.ok !== true || typeof parsed.canonical !== "string"
      || !parsed.canonical.trim() || /[\r\n\0]/.test(parsed.canonical)) {
      throw new Error(parsed?.error || t("the engine could not migrate a saved command"));
    }
    canonical.push(parsed.canonical);
  }
  return canonical;
}

export function resumeLesson(saved: SavedLesson | undefined, historyLength: number) {
  if (!saved || typeof saved.name !== "string" || !saved.name || typeof saved.source !== "string"
    || !Number.isInteger(saved.cursor) || saved.cursor < 0
    || !Number.isInteger(saved.baseline) || saved.baseline < 0 || saved.baseline > historyLength) return null;
  const lesson = parseLesson(saved.name, saved.source);
  if (lesson.steps[saved.cursor]?.kind !== "command") return null;
  const contract = outcomeMissionContract(saved.name);
  const criteria = new Set(contract?.routes.flatMap((route) => route.criteria.map(({ id }) => id)));
  const secured = Array.isArray(saved.secured)
    ? [...new Set(saved.secured.filter((id) => criteria.has(id)))]
    : [];
  if (contract && outcomeComplete(contract, secured)) return null;
  const evidence = Array.isArray(saved.evidence)
    ? saved.evidence.filter((entry) => typeof entry === "string").slice(-6)
    : [];
  return { lesson, contract, secured, evidence, source: saved.source, cursor: saved.cursor, baseline: saved.baseline };
}
