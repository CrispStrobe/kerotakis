import { parseBenchLayout, type BenchLayout } from "./benchLayout";
import { t } from "./i18n.svelte";
import { emptyLabWork, hasLabWork, readLabWork, type LabWork } from "./labWork";
import type { Session } from "./session.svelte";

interface PortableLab {
  format: "kerotakis-session";
  version: 1;
  script: string;
  position: number;
  register: string;
  notes: { text: string; createdAt: string }[];
  layout: BenchLayout;
  labWork?: LabWork;
}

export function exportPortableLab(session: Session, layout: BenchLayout, labWork = emptyLabWork()): string {
  const file: PortableLab = {
    format: "kerotakis-session",
    version: 1,
    script: session.exportLab(),
    position: session.position,
    register: session.register,
    notes: session.feed
      .filter((entry) => entry.kind === "user-note")
      .map(({ text, createdAt }) => ({ text, createdAt: createdAt ?? new Date().toISOString() })),
    layout,
    ...(hasLabWork(labWork) ? { labWork } : {}),
  };
  return JSON.stringify(file, null, 2) + "\n";
}

export function readPortableLab(text: string): PortableLab {
  let file: Partial<PortableLab> | null;
  try {
    file = JSON.parse(text);
  } catch {
    file = null;
  }
  if (
    file?.format !== "kerotakis-session" || file.version !== 1 ||
    typeof file.script !== "string" || !Number.isInteger(file.position) || file.position! < 0 ||
    typeof file.register !== "string" || !/^(?:level|lv|l)?0*([1-9]\d{0,2})$/i.test(file.register.trim()) ||
    Number(file.register.match(/\d+/)?.[0]) > 255 ||
    !Array.isArray(file.notes) ||
    !file.notes.every((note) => typeof note?.text === "string" && typeof note?.createdAt === "string") ||
    !file.layout || file.layout.version !== 2 ||
    !file.layout.placements || typeof file.layout.placements !== "object"
  ) throw new Error(t("Invalid session file."));
  return {
    ...file as PortableLab,
    notes: file.notes.map(({ text, createdAt }) => ({ text, createdAt })),
    layout: parseBenchLayout(JSON.stringify(file.layout)),
    labWork: readLabWork(file.labWork),
  };
}
