import { normalizeCatalogText } from "./catalogSearch";

export type KidsStatus = "computed" | "partial" | "boundary" | "declined" | "unreachable";
export type KidsSafety = "home" | "school";
/** Authored learning progress, independent of age and supervision. */
export type KidsProgress = "starter" | "intermediate" | "advanced";
export type KidsRecipeLine = { ingredient: string; quantity: string; preparation?: string };

export interface KidsExperiment {
  id: string;
  title: string;
  phenomenon: string;
  title_de?: string;
  phenomenon_de?: string;
  status: KidsStatus;
  progress: KidsProgress;
  topics: string[];
  ingredients: string[];
  apparatus: string[];
  recipe?: KidsRecipeLine[];
  recipe_de?: KidsRecipeLine[];
  procedure?: string[];
  procedure_de?: string[];
  observations?: string[];
  observations_de?: string[];
  kits?: string[];
  lesson?: string;
  quest?: string;
  /** Reviewed exact cross-references. These are identifiers, never search terms. */
  capabilities?: string[];
  codex?: string[];
  safety: KidsSafety;
  safety_rationale?: string;
  safety_rationale_de?: string;
  safety_guidance?: string;
  safety_guidance_de?: string;
  boundary?: string;
  boundary_de?: string;
}

export function parseKidsCatalog(raw: unknown): KidsExperiment[] {
  if (!raw || typeof raw !== "object") return [];
  const document = raw as { schema?: unknown; experiments?: unknown };
  if (document.schema !== 1) return [];
  const rows = document.experiments;
  if (!Array.isArray(rows)) return [];
  return rows.filter((row): row is KidsExperiment => {
    if (!row || typeof row !== "object") return false;
    const value = row as Partial<KidsExperiment>;
    return /^K\d{2}$/.test(value.id ?? "")
      && typeof value.title === "string"
      && typeof value.phenomenon === "string"
      && typeof value.title_de === "string"
      && typeof value.phenomenon_de === "string"
      && (!value.boundary || typeof value.boundary_de === "string")
      && ["computed", "partial", "boundary", "declined", "unreachable"].includes(value.status ?? "")
      && ["starter", "intermediate", "advanced"].includes(value.progress ?? "")
      && (value.safety === "home" || value.safety === "school")
      && [value.safety_rationale, value.safety_guidance].every((text) => text === undefined || (typeof text === "string" && text.trim().length > 0))
      && [value.safety_rationale_de, value.safety_guidance_de].every((text) => text === undefined || (typeof text === "string" && text.trim().length > 0))
      && [value.topics, value.ingredients, value.apparatus]
        .every((list) => Array.isArray(list) && list.every((item) => typeof item === "string"))
      && [value.procedure, value.procedure_de, value.observations, value.observations_de, value.kits]
        .every((list) => list === undefined || (Array.isArray(list) && list.length > 0 && list.every((item) => typeof item === "string" && item.trim().length > 0)))
      && [value.recipe, value.recipe_de].every((recipe) => recipe === undefined || (
        Array.isArray(recipe) && recipe.length > 0 && recipe.every((line) => line && typeof line === "object"
          && typeof line.ingredient === "string" && typeof line.quantity === "string"
          && (line.preparation === undefined || typeof line.preparation === "string"))
      ))
      && [value.capabilities, value.codex].every((list) => list === undefined || (
        Array.isArray(list) && list.length > 0 && list.every((item) => typeof item === "string" && item.length > 0)
      ));
  });
}

export function kidsList(item: KidsExperiment, field: "procedure" | "observations", locale: string): string[] {
  if (locale !== "en") {
    const localized = (item as unknown as Record<string, unknown>)[`${field}_${locale}`];
    if (Array.isArray(localized) && localized.length > 0 && localized.every((s) => typeof s === "string")) {
      return localized;
    }
  }
  return item[field] ?? [];
}

export function kidsRecipe(item: KidsExperiment, locale: string): KidsRecipeLine[] {
  if (locale !== "en") {
    const localized = (item as unknown as Record<string, unknown>)[`recipe_${locale}`];
    if (Array.isArray(localized) && localized.length > 0) {
      return localized as KidsRecipeLine[];
    }
  }
  return item.recipe ?? [];
}

export interface KidsConnections {
  capabilities: string[];
  codex: string[];
  lessonCompleted: boolean;
  codexCompleted: string[];
  progress: "none" | "some" | "all";
  completedLearning: number;
  linkedLearning: number;
}

export function guidedLearningLabel(completed: boolean): "continue guided lesson" | "replay guided lesson" {
  return completed ? "replay guided lesson" : "continue guided lesson";
}

export function codexLearningLabel(completed: boolean): "continue Codex investigation" | "replay Codex investigation" {
  return completed ? "replay Codex investigation" : "continue Codex investigation";
}

/** Resolve only exported identifiers. Broken references disappear safely. */
export function kidsConnections(
  entry: KidsExperiment,
  capabilityIds: ReadonlySet<string>,
  codexIds: ReadonlySet<string>,
  completedMissions: ReadonlySet<string>,
  completedExperiments: ReadonlySet<string>,
): KidsConnections {
  const capabilities = (entry.capabilities ?? []).filter((id) => capabilityIds.has(id));
  const codex = (entry.codex ?? []).filter((id) => codexIds.has(id));
  const lessonId = entry.lesson?.replace(/\.lab$/, "") ?? null;
  const lessonCompleted = lessonId !== null && completedMissions.has(lessonId);
  const codexCompleted = codex.filter((id) => completedExperiments.has(id));
  // Quests are intentionally absent: their completion is session-only and
  // cannot honestly be presented as saved learning progress.
  const linkedLearning = (lessonId === null ? 0 : 1) + codex.length;
  const completedLearning = (lessonCompleted ? 1 : 0) + codexCompleted.length;
  return {
    capabilities,
    codex,
    lessonCompleted,
    codexCompleted,
    linkedLearning,
    completedLearning,
    progress: completedLearning === 0 ? "none" : completedLearning === linkedLearning ? "all" : "some",
  };
}

export function kidsText(item: KidsExperiment, field: "title" | "phenomenon" | "boundary" | "safety_rationale" | "safety_guidance", locale: string): string {
  if (locale !== "en") {
    const localized = (item as unknown as Record<string, unknown>)[`${field}_${locale}`];
    if (typeof localized === "string" && localized.length > 0) return localized;
  }
  return item[field] ?? "";
}

export function kidsExperimentMatches(item: KidsExperiment, query: string, locale = "en"): boolean {
  const needle = normalizeCatalogText(query.trim().replaceAll("_", " ").replaceAll("-", " "));
  if (!needle) return true;
  return [item.id, kidsText(item, "title", locale), kidsText(item, "phenomenon", locale), kidsText(item, "boundary", locale),
    item.title, item.phenomenon, item.boundary ?? "", ...item.topics, ...item.ingredients, ...item.apparatus,
    ...(item.capabilities ?? []), ...(item.codex ?? [])]
    .some((value) => normalizeCatalogText(value.replaceAll("_", " ").replaceAll("-", " ")).includes(needle));
}
