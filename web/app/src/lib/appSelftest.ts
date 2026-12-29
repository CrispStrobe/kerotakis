/**
 * CI self-test harness (?selftest=...) extracted from App.svelte.
 *
 * A worker-driven app cannot be probed by dumping the DOM at a fixed instant,
 * so each self-test mode drives the session, waits for Svelte to flush, and
 * posts its structured evidence to `/selftest`.
 */
import { tick } from "svelte";
import { resolvePayloadBase } from "./host/WorkerHost";
import type { Session } from "./session.svelte";
import { writeLabMode, type KeyValueStorage, type LabMode } from "./worldState";
import {
  AppSaveModeStorage,
  MODE_APPARATUS_KEY,
  MODE_LAYOUT_KEY,
  bootstrapAppSave,
  cloneStoryBenchToSandbox,
  createAppSaveRepository,
  readSharedSetting,
  saveSharedSetting,
  type AppSaveRepository,
} from "./appSaveRepository";

export const WORLD_SELFTEST_PHASE = "kero.selftest.world002.phase";

export const GUI003_LESSONS = [
  "cabbage-rainbow.lab",
  "boiling-curve.lab",
  "water-filter.lab",
  "slime.lab",
  "rusting.lab",
] as const;

export interface AppSelftestContext {
  selftestMode: string | null;
  session: Session;
  appStorage: KeyValueStorage | null;
  appSaveRepository: AppSaveRepository | null;
  labMode: LabMode;
  dispense: (dose: string | readonly string[]) => Promise<unknown>;
}

/** Stable semantic evidence from the rendered bench, not brittle HTML. */
export function gui003DomFrame(file: string) {
  const attributes = (element: Element) => Object.fromEntries(
    [...element.attributes]
      .filter(({ name }) => name.startsWith("data-"))
      .map(({ name, value }): [string, string] => [name.slice(5), value])
      .sort(([left], [right]) => left < right ? -1 : left > right ? 1 : 0),
  );
  return {
    lesson: file.replace(/\.lab$/, ""),
    vessels: [...document.querySelectorAll<HTMLElement>(".vessel")].map((vessel) => ({
      ...attributes(vessel),
      label: vessel.querySelector(".glassbtn")?.getAttribute("aria-label") ?? "",
      liquids: [...vessel.querySelectorAll(".scene-liquid-layer")].map(attributes),
      solids: [...vessel.querySelectorAll(".scene-solid")].map(attributes),
      facts: [...vessel.querySelectorAll(".gel-status, .corrosion-readout")].map((fact) => ({
        kind: [...fact.classList]
          .filter((name) => !name.startsWith("svelte-"))
          .sort()
          .join(" "),
        text: fact.textContent?.replace(/\s+/g, " ").trim() ?? "",
        ...attributes(fact),
      })),
    })),
  };
}

export async function gui003Selftest(session: Session) {
  const frames: ReturnType<typeof gui003DomFrame>[] = [];
  for (const file of GUI003_LESSONS) {
    await session.clear();
    const response = await fetch(new URL(`lessons/${file}`, resolvePayloadBase()).href);
    if (!response.ok) throw new Error(`${file}: HTTP ${response.status}`);
    await session.runExperiment(await response.text());
    await tick();
    frames.push(gui003DomFrame(file));
  }
  return frames;
}

export async function worldIsolationSelftest(
  ctx: Pick<AppSelftestContext, "appStorage" | "appSaveRepository" | "labMode" | "session">,
): Promise<Record<string, boolean> | null> {
  const { appStorage, appSaveRepository, labMode, session } = ctx;
  if (!appStorage || !appSaveRepository) return { world_storage_ready: false };
  const phase = appStorage.getItem(WORLD_SELFTEST_PHASE);
  const story = new AppSaveModeStorage(appSaveRepository, "story");
  const sandbox = new AppSaveModeStorage(appSaveRepository, "sandbox");
  const storySession = JSON.stringify({ log: ["add v1 water 100mL"], position: 1, register: "lv1" });
  if (phase === null) {
    story.setItem("kero.session.v1", storySession);
    story.setItem(MODE_LAYOUT_KEY, "story-layout");
    sandbox.setItem("kero.session.v1", JSON.stringify({ log: ["add v1 NaCl 1g"], position: 1, register: "lv1" }));
    sandbox.setItem(MODE_APPARATUS_KEY, "stale-apparatus");
    saveSharedSetting(appSaveRepository, "theme", "contrast");
    saveSharedSetting(appSaveRepository, "locale", "de");
    cloneStoryBenchToSandbox(appSaveRepository);
    appStorage.setItem(WORLD_SELFTEST_PHASE, "story");
    writeLabMode(appStorage, "story");
    location.reload();
    return null;
  }
  if (phase === "story") {
    const storyReloaded = labMode === "story" && session.commandLog.join("\n") === "add v1 water 100mL";
    appStorage.setItem("kero.selftest.world002.story-reloaded", storyReloaded ? "yes" : "no");
    // Restore may legitimately migrate and persist the Story save. Freeze
    // that completed restore before checking that Sandbox cannot change it.
    const restoredStory = story.getItem("kero.session.v1");
    if (restoredStory === null) throw new Error("Story save missing after restore");
    appStorage.setItem("kero.selftest.world002.story-baseline", restoredStory);
    sandbox.setItem("kero.session.v1", JSON.stringify({ log: ["add v1 AgNO3 1g"], position: 1, register: "lv1" }));
    appStorage.setItem(WORLD_SELFTEST_PHASE, "sandbox");
    writeLabMode(appStorage, "sandbox");
    location.reload();
    return null;
  }

  const sandboxReloaded = labMode === "sandbox" && session.commandLog.join("\n") === "add v1 AgNO3 1g";
  const storyBaseline = appStorage.getItem("kero.selftest.world002.story-baseline");
  const storyUnchanged = storyBaseline !== null
    && story.getItem("kero.session.v1") === storyBaseline;
  const sharedSettings = readSharedSetting(appSaveRepository, "theme") === "contrast"
    && readSharedSetting(appSaveRepository, "locale") === "de";
  const cloneDeletedAbsent = sandbox.getItem(MODE_APPARATUS_KEY) === null;
  const storyReloaded = appStorage.getItem("kero.selftest.world002.story-reloaded") === "yes";

  const slots = ["current", "last-known-good", "staging"] as const;
  const originals = Object.fromEntries(
    slots.map((slot) => [slot, appStorage.getItem(appSaveRepository.key(slot))]),
  ) as Record<(typeof slots)[number], string | null>;
  const restoreEvidence = () => {
    for (const slot of slots) {
      const raw = originals[slot];
      if (raw === null) appStorage.removeItem(appSaveRepository.key(slot));
      else appStorage.setItem(appSaveRepository.key(slot), raw);
    }
  };
  const current = originals.current;
  let recoveryReadOnly = false;
  let corruptPreserved = false;
  let quotaTyped = false;
  if (current !== null) {
    appStorage.setItem(appSaveRepository.key("last-known-good"), current);
    appStorage.setItem(appSaveRepository.key("current"), "{recovery evidence");
    const recovered = bootstrapAppSave(appStorage);
    if (recovered.status === "ready") {
      try {
        new AppSaveModeStorage(recovered.repository, "story").setItem("kero.session.v1", "must-not-write");
      } catch {
        recoveryReadOnly = recovered.source === "recovered"
          && appStorage.getItem(appSaveRepository.key("current")) === "{recovery evidence";
      }
    }
    restoreEvidence();
    appStorage.setItem(appSaveRepository.key("current"), "{corrupt evidence");
    appStorage.removeItem(appSaveRepository.key("last-known-good"));
    appStorage.removeItem(appSaveRepository.key("staging"));
    const corrupt = bootstrapAppSave(appStorage);
    corruptPreserved = corrupt.status === "corrupt"
      && appStorage.getItem(appSaveRepository.key("current")) === "{corrupt evidence";
    restoreEvidence();
    const quotaRepository = createAppSaveRepository({
      getItem: (key) => appStorage.getItem(key),
      setItem: () => { throw new DOMException("quota", "QuotaExceededError"); },
      removeItem: () => { throw new DOMException("quota", "QuotaExceededError"); },
    });
    const loaded = quotaRepository.load();
    if (loaded.status === "loaded") {
      const quotaResult = quotaRepository.save(loaded.value);
      quotaTyped = quotaResult.status === "unavailable" && quotaResult.operation === "write-staging";
    }
  }
  appStorage.removeItem(WORLD_SELFTEST_PHASE);
  appStorage.removeItem("kero.selftest.world002.story-reloaded");
  appStorage.removeItem("kero.selftest.world002.story-baseline");
  return {
    world_storage_ready: true,
    world_story_reloaded: storyReloaded,
    world_sandbox_reloaded: sandboxReloaded,
    world_story_unchanged: storyUnchanged,
    world_shared_settings: sharedSettings,
    world_clone_deleted_absent: cloneDeletedAbsent,
    world_recovery_read_only: recoveryReadOnly,
    world_corrupt_preserved: corruptPreserved,
    world_quota_typed: quotaTyped,
  };
}

export async function reportSelftest(
  ctx: AppSelftestContext,
  ready: boolean,
  failed?: { text: string },
): Promise<void> {
  const { selftestMode, session, dispense } = ctx;
  let foamVessels = 0;
  let overflowVessels = 0;
  let renderedFoam = 0;
  let renderedOverflow = 0;
  let doseOrdered = false;
  let foamReadback: { volume_liters: number; overflow_liters: number }[] = [];
  let unsupportedKiWarning = false;
  let scenarioError: string | null = null;
  let worldReport: Record<string, boolean> = {};
  let gui003Dom: unknown[] = [];
  if (ready && selftestMode === "world-isolation") {
    const result = await worldIsolationSelftest(ctx);
    if (result === null) return;
    worldReport = result;
  }
  if (ready && selftestMode === "foam") {
    try {
      await session.runExperiment([
        "register lv1",
        "add v1 Wasserstoffperoxid_3% 100mL",
        "add v1 Spülmittel 10mL",
        "new beaker",
        "add v2 Wasserstoffperoxid_3% 100mL",
        "add v2 Spülmittel 10mL",
      ].join("\n"));
      // Exercise the actual shelf/drop path and its short contact interval.
      await dispense("add v1 KI 0.25g");
      await dispense("add v2 KI 1g");
      // The measured iodide/peroxide k0 is 0.0115 L/mol/s: household
      // peroxide foams over minutes, not the dispense's ten-second cap.
      // Give both vessels an additional explicit, notebook-visible 300s.
      // The first dose has also seen the second dispense's contact interval;
      // retain the overflow checks against the resulting scene and DOM.
      if (!(await session.submit("wait 300s"))) {
        throw new Error("foam observation interval was refused");
      }
      await tick();
      const vessels = session.scene?.vessels ?? [];
      foamReadback = vessels.map((vessel) => ({
        volume_liters: vessel.foam?.volume_liters ?? 0,
        overflow_liters: vessel.foam?.overflow_liters ?? 0,
      }));
      foamVessels = vessels.filter(
        (vessel) => (vessel.foam?.volume_liters ?? 0) > 0,
      ).length;
      overflowVessels = vessels.filter(
        (vessel) => (vessel.foam?.overflow_liters ?? 0) > 0,
      ).length;
      doseOrdered =
        (vessels[1]?.foam?.volume_liters ?? 0) >
        (vessels[0]?.foam?.volume_liters ?? 0);
      renderedFoam = document.querySelectorAll(".foam-state").length;
      renderedOverflow = document.querySelectorAll(".foam-overflow").length;
      unsupportedKiWarning = session.feed.some((entry) =>
        /potassium iodide.*no wired solv|no wired solv.*potassium iodide/i.test(entry.text),
      );
    } catch (error) {
      scenarioError = error instanceof Error ? error.message : String(error);
    }
  }
  if (ready && selftestMode === "gui003") {
    try {
      gui003Dom = await gui003Selftest(session);
    } catch (error) {
      scenarioError = error instanceof Error ? error.message : String(error);
    }
  }
  void fetch("/selftest", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      ready,
      can_solve: session.canSolve,
      vessels: session.scene?.vessels.length ?? 0,
      error: failed?.text ?? null,
      foam_vessels: foamVessels,
      overflow_vessels: overflowVessels,
      rendered_foam: renderedFoam,
      rendered_overflow: renderedOverflow,
      dose_ordered: doseOrdered,
      foam_readback: foamReadback,
      unsupported_ki_warning: unsupportedKiWarning,
      scenario_error: scenarioError,
      gui003_dom: gui003Dom,
      ...worldReport,
    }),
  });
}
