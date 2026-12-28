<script lang="ts">
  import { onMount, tick } from "svelte";
  import { Session } from "./lib/session.svelte";
  import { WorkerHost, resolvePayloadBase } from "./lib/host/WorkerHost";
  import { TauriHost, isTauri } from "./lib/host/TauriHost";
  import Bench from "./lib/components/Bench.svelte";
  import Feed from "./lib/components/Feed.svelte";
  import JournalSections from "./lib/components/JournalSections.svelte";
  import JournalHeader from "./lib/components/JournalHeader.svelte";
  import CommandBar from "./lib/components/CommandBar.svelte";
  import RegisterDial from "./lib/components/RegisterDial.svelte";
  import Shelf from "./lib/components/Shelf.svelte";
  import Inspector from "./lib/components/Inspector.svelte";
  import LatestResultCard from "./lib/components/LatestResultCard.svelte";
  import ProvenanceDrawer from "./lib/components/ProvenanceDrawer.svelte";
  import type { ProvenanceReport } from "./lib/provenance";
  import LabReport from "./lib/components/LabReport.svelte";
  import LabReportPrint from "./lib/components/LabReportPrint.svelte";
  import { emptyLabWork, hasLabWork, LAB_WORK_KEY, readLabWork, type LabWork } from "./lib/labWork";
  import TitrationComparison from "./lib/components/TitrationComparison.svelte";
  import SaveAsDialog from "./lib/components/SaveAsDialog.svelte";
  import { exportPortableLab, readPortableLab } from "./lib/portableLab";
  import { copyDocumentText, exportName, pickNativeBenchDocument, printDocument, saveDocument, saveNativeLabAs, savePicker, shareDocument, writeDocument } from "./lib/documentExport";
  import Timeline from "./lib/components/Timeline.svelte";
  import LessonBar from "./lib/components/LessonBar.svelte";
  import Burette from "./lib/components/Burette.svelte";
  import TransportBuilder from "./lib/components/TransportBuilder.svelte";
  import ApparatusForm from "./lib/components/ApparatusForm.svelte";
  import { APPARATUS } from "./lib/apparatus";
  import { caseAwardedTools } from "./lib/storyChapter";
  import { reagentDoseCommand } from "./lib/amounts";
  import { glassFor } from "./lib/glassware";
  import { notebookMarkdown } from "./lib/notebook";
  import HelpDialog from "./lib/components/HelpDialog.svelte";
  import AboutDialog from "./lib/components/AboutDialog.svelte";
  import PeriodicTable from "./lib/components/PeriodicTable.svelte";
  import Catalog from "./lib/components/Catalog.svelte";
  import ReadingInset from "./lib/components/ReadingInset.svelte";
  import FoamComparison from "./lib/components/FoamComparison.svelte";
  import FoamReadings from "./lib/components/FoamReadings.svelte";
  import Toolbox from "./lib/components/Toolbox.svelte";
  import CompleteIonicLine from "./lib/components/CompleteIonicLine.svelte";
  import BalanceDrill from "./lib/components/BalanceDrill.svelte";
  import ConceptMap from "./lib/components/ConceptMap.svelte";
  import InstrumentCupboard from "./lib/components/InstrumentCupboard.svelte";
  import SafetyBoard from "./lib/components/SafetyBoard.svelte";
  import LocaleSwitcher from "./lib/components/LocaleSwitcher.svelte";
  import VesselActionDock from "./lib/components/VesselActionDock.svelte";
  import WorldHome from "./lib/components/WorldHome.svelte";
  import MissionDebrief from "./lib/components/MissionDebrief.svelte";
  import RoomPicker, { type RoomStyle } from "./lib/components/RoomPicker.svelte";
  import UtilityStation from "./lib/components/UtilityStation.svelte";
  import RemoveVesselDialog from "./lib/components/RemoveVesselDialog.svelte";
  import BenchGateDialog from "./lib/components/BenchGateDialog.svelte";
  import QuestBar from "./lib/components/QuestBar.svelte";
  import { availableLocales, formatLocale, i18n, t } from "./lib/i18n.svelte";
  import { wasteStationAction } from "./lib/wasteStation";
  import { registerText } from "./lib/registerText";
  import { instrumentSurface } from "./lib/instrumentSurface.svelte";
  import { parseCodexDocument, type CodexEntry, type CodexModel } from "./lib/codex";
  import { parseCapabilityIndex, type CapabilityPrompt } from "./lib/capabilities";
  import { parseKidsCatalog, type KidsExperiment } from "./lib/kidsCatalog";
  import { NO_STEP_PROSE, parseStepProse, type StepProseIndex } from "./lib/stepProse";
  import { briefFor, kidsEquipmentVerbs, kidsShelfKeys, storePendingKidsSandbox, takePendingKidsSandbox, type KidsSandboxBrief } from "./lib/kidsSandbox";
  import { startersFor, starterDoses, starterKinds, type Starter, type StarterGlass } from "./lib/starters";
  import type { Suggestion } from "./lib/host/EngineHost";
  import { commandCount, completedCommandCount } from "./lib/lesson";
  import { loadLessonProse } from "./lib/lessonProse";
  import { missionTitle, type MissionSummary } from "./lib/storyProgress";
  import { pwa } from "./lib/pwa.svelte";
  import { mixLine, twoVesselLine, type TwoVesselAction } from "./lib/directActions";
  import { missionEquipment, type CatalogScope } from "./lib/catalogScope";
  import { apparatusRunsCommand } from "./lib/apparatusRun";
  import { stockLevels } from "./lib/shelfStock";
  import { buretteTargetAfterChoice, deploymentAfterChoice } from "./lib/apparatusTarget";
  import { loadApparatusInstallation, saveApparatusInstallation } from "./lib/apparatusInstallation";
  import { dismissesUtilityDrawer, type DrawerNode } from "./lib/overflowMenu";
  import {
    EMPTY_BENCH_LAYOUT,
    benchLayoutFromLab,
    labWithBenchLayout,
    parseBenchLayout,
    placeNewVessel,
    positionVessel,
    type BenchLayout,
  } from "./lib/benchLayout";
  import {
    HOME_SEEN_KEY,
    CONTAMINATED_SAMPLE_BRIEFED_KEY,
    PENDING_MISSION_KEY,
    loadLabProfile,
    readConsoleVisible,
    readLabMode,
    readLessonGuidePosition,
    storeResearchRun,
    takeResearchRun,
    writeConsoleVisible,
    writeLabMode,
    writeLessonGuidePosition,
    type KeyValueStorage,
    type LabMode,
    type LabProfile,
    type LessonGuidePosition,
    type ResearchRun,
  } from "./lib/worldState";
  import {
    AppSaveModeStorage,
    MODE_APPARATUS_KEY,
    MODE_CABINET_PANEL_KEY,
    MODE_JOURNAL_PANEL_KEY,
    MODE_LAYOUT_KEY,
    MODE_ROOM_KEY,
    bootstrapAppSave,
    cloneStoryBenchToSandbox,
    createAppSaveRepository,
    readSharedProfile,
    readSharedSetting,
    saveSharedProfile,
    saveSharedSetting,
  } from "./lib/appSaveRepository";

  // In the Tauri shell the engine is native and in-process; on the web it
  // lives in the module worker. The session cannot tell the difference.
  function availableStorage(): KeyValueStorage | null {
    try {
      return typeof localStorage === "undefined" ? null : localStorage;
    } catch {
      return null;
    }
  }
  const appStorage = availableStorage();
  const appSaveBootstrap = appStorage ? bootstrapAppSave(appStorage) : null;
  const appSaveRepository = appSaveBootstrap?.status === "ready" ? appSaveBootstrap.repository : null;
  const initialPersistenceNotice = appStorage === null
    ? "Save storage is unavailable. This visit will continue without persistence."
    : appSaveBootstrap?.status === "corrupt"
      ? "Save data is corrupt. This visit will not overwrite the stored evidence."
    : appSaveBootstrap?.status === "unavailable"
      ? "Save storage is unavailable. This visit will continue without persistence."
      : appSaveBootstrap?.status === "ready" && appSaveBootstrap.source === "recovered"
        ? "A recovery copy was loaded read-only. Stored evidence will not be overwritten."
        : null;
  let persistenceNotice = $state<string | null>(initialPersistenceNotice);
  const savedLocale = appSaveRepository ? readSharedSetting(appSaveRepository, "locale") : undefined;
  if (typeof savedLocale === "string" && availableLocales().some((l) => l.code === savedLocale) && savedLocale !== i18n.locale) {
    i18n.setLocale(savedLocale);
  }
  onMount(() => appSaveRepository
    ? i18n.onChange((locale) => {
        if (saveSharedSetting(appSaveRepository, "locale", locale).status !== "saved") {
          persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten.";
        }
      })
    : undefined);
  /**
   * The deployment enters the bench.
   *
   * The world map used to be a gate: a first visit met a Story/Sandbox
   * chooser before it ever met a beaker, and the reader had to answer a
   * question about save architecture to see the product. `readLabMode`
   * already remembers the laboratory last stood in and answers Sandbox
   * when there is nothing to remember, so entry needs no question at all.
   * The map keeps every route it had — the brand mark, the mode pill and
   * the utilities menu — it just no longer opens itself.
   */
  const labMode = readLabMode(appStorage);
  const modeStorage = appSaveRepository
    ? new AppSaveModeStorage(appSaveRepository, labMode, () => {
        persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten.";
      })
    : null;
  const sandboxStorage = appSaveRepository ? new AppSaveModeStorage(appSaveRepository, "sandbox") : null;
  const sandboxHasBench = sandboxStorage?.getItem("kero.session.v1") !== null
    || sandboxStorage?.getItem(MODE_LAYOUT_KEY) !== null
    || sandboxStorage?.getItem(MODE_APPARATUS_KEY) !== null;
  /**
   * The `kero>` line, off until asked for.
   *
   * Every command it can carry has a control on the bench, so a text
   * console at the bottom of a first visit reads as the real interface
   * and the glassware above it as decoration. It is a power tool now:
   * named in the utilities menu, remembered across visits, and still the
   * thing ⌘K opens.
   */
  let consoleOpen = $state(readConsoleVisible(appStorage));
  function setConsoleOpen(next: boolean) {
    consoleOpen = next;
    writeConsoleVisible(appStorage, next);
  }
  let guidePosition = $state(readLessonGuidePosition(appStorage));
  let guideCompact = $state(false);
  function setGuidePosition(position: LessonGuidePosition) {
    guidePosition = position;
    writeLessonGuidePosition(appStorage, position);
  }
  let cabinetCollapsed = $state(modeStorage?.getItem(MODE_CABINET_PANEL_KEY) === "yes");
  let journalCollapsed = $state(modeStorage?.getItem(MODE_JOURNAL_PANEL_KEY) === "yes");
  /**
   * GUI-107: the journal's two view states live in the shell.
   *
   * They belong to the log, and `Feed.svelte` still owns what they MEAN —
   * which entries are drawn, where the composer form goes. But the buttons
   * that set them are in the pane heading now, one component up, and two
   * siblings can only share a value through the parent that holds both.
   * Deliberately not persisted: the journal opens on the observations,
   * every session, exactly as it did when the toggle lived inside it.
   */
  let journalTrace = $state(false);
  let journalComposing = $state(false);
  let journalSectionsCollapsed = $state<Partial<Record<"details" | "result" | "report" | "entries", boolean>>>({});
  let resultBodyOpen = $state(true);
  $effect(() => {
    if (journalComposing) journalSectionsCollapsed.entries = false;
  });

  const session = new Session(
    isTauri() ? new TauriHost() : WorkerHost.create(),
    modeStorage,
    labMode,
  );
  /** The badge on the trace view: how many lines it would add. */
  const journalCommands = $derived(session.feed.filter((entry) => entry.kind === "command").length);
  type Theme = "light" | "dark" | "contrast";
  const savedTheme = appSaveRepository ? readSharedSetting(appSaveRepository, "theme") : undefined;
  let theme = $state<Theme>(savedTheme === "dark" || savedTheme === "contrast" ? savedTheme : "light");
  let benchLayout = $state<BenchLayout>(EMPTY_BENCH_LAYOUT);
  function appSaveProfile(): LabProfile {
    const profile = appSaveRepository ? readSharedProfile(appSaveRepository) : null;
    if (profile?.version === 1 && typeof profile.name === "string" && typeof profile.createdAt === "string") {
      return { version: 1, name: profile.name, createdAt: profile.createdAt };
    }
    const created = loadLabProfile(null);
    if (appSaveRepository && saveSharedProfile(appSaveRepository, { ...created }).status !== "saved") {
      persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten.";
    }
    return created;
  }
  let labProfile = $state<LabProfile>(appSaveProfile());
  let homeOpen = $state(false);
  let missionJournalOpen = $state(false);
  let roomOpen = $state(false);
  let roomStyle = $state<RoomStyle>((() => {
    const saved = modeStorage?.getItem(MODE_ROOM_KEY);
    return saved === "research" || saved === "orbital" ? saved : "discovery";
  })());
  let contaminatedSampleBriefed = $state(modeStorage?.getItem(CONTAMINATED_SAMPLE_BRIEFED_KEY) === "yes");
  function saveBenchLayout(next: BenchLayout) {
    benchLayout = next;
    try {
      modeStorage?.setItem(MODE_LAYOUT_KEY, JSON.stringify(next));
    } catch {
      // Placement still works for this visit when storage is unavailable.
    }
  }

  async function addVessel(kind: string) {
    const before = session.scene?.vessels.map((vessel) => vessel.id) ?? [];
    const accepted = await session.submit(kind === "beaker" ? "new" : `new ${kind}`);
    if (!accepted) return;
    const created = session.scene?.vessels.find((vessel) => !before.includes(vessel.id));
    if (!created) return;
    saveBenchLayout(placeNewVessel(
      benchLayout,
      created.id,
      session.scene?.vessels.map((vessel) => vessel.id) ?? [created.id],
      Object.values(benchLayout.apparatus),
    ));
    session.selected = created.id;
    pane = "bench";
    return created.id;
  }
  $effect(() => {
    if (typeof document !== "undefined") document.documentElement.dataset.theme = theme;
  });

  function setTheme(next: Theme) {
    theme = next;
    if (appSaveRepository && saveSharedSetting(appSaveRepository, "theme", next).status !== "saved") {
      persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten.";
    }
  }

  function setRoom(next: RoomStyle) {
    roomStyle = next;
    try {
      modeStorage?.setItem(MODE_ROOM_KEY, next);
    } catch {
      // The room still changes for this visit when storage is unavailable.
    }
  }

  function setPanelCollapsed(panel: "cabinet" | "journal", collapsed: boolean) {
    if (panel === "cabinet") cabinetCollapsed = collapsed;
    else journalCollapsed = collapsed;
    try {
      modeStorage?.setItem(panel === "cabinet" ? MODE_CABINET_PANEL_KEY : MODE_JOURNAL_PANEL_KEY, collapsed ? "yes" : "no");
    } catch {
      // The focus choice still works for this visit.
    }
    // The control that was pressed is the control that just went away, so
    // a keyboard reader would be dropped back to the top of the document.
    // Hand focus to the control that now stands in its place: the rail
    // when collapsing, the heading's chevron when pinning back open.
    void tick().then(() => {
      if (typeof document === "undefined") return;
      const pane = panel === "cabinet" ? "nav.shelf-pane" : "main > aside";
      const control = collapsed ? "button.pane-rail" : ".pane-heading button.panel-collapse";
      document.querySelector<HTMLElement>(`${pane} ${control}`)?.focus();
    });
  }

  /**
   * Confirming a dose puts the selected vessel back in view.
   */
  function addReagent(line: string) {
    void dispense(line);
    pane = "bench";
  }

  /** Growth a second of foam has to show before the clock runs on for it. */
  const VISIBLE_FOAM_LITERS = 1e-4;

  /**
   * A shelf click or drop represents a physical pour, not zero-duration state
   * editing. Advance one explicit second, then keep ticking only while the
   * computed scene is bubbling or its foam is growing. Every tick remains a
   * normal command, so elapsed time is replayable and visible in the notebook.
   */
  async function dispense(dose: string | readonly string[]) {
    const benchGeneration = journalGeneration;
    for (const line of typeof dose === "string" ? [dose] : dose) {
      if (journalGeneration !== benchGeneration || !(await session.submit(line))) return false;
    }
    const previousFoam = new Map((session.scene?.vessels ?? []).map(
      vessel => [vessel.id, vessel.foam?.volume_liters ?? 0],
    ));
    for (let second = 0; second < 10; second += 1) {
      if (journalGeneration !== benchGeneration) return false;
      if (!(await session.submit("wait 1s", { clock: true }))) return false;
      await tick();
      const vessels = session.scene?.vessels ?? [];
      // A draining head in a second vessel cannot cancel the rise in this one.
      let reacting = false;
      for (const vessel of vessels) {
        const volume = vessel.foam?.volume_liters ?? 0;
        reacting ||= vessel.bubbling || volume > (previousFoam.get(vessel.id) ?? 0) + VISIBLE_FOAM_LITERS;
        previousFoam.set(vessel.id, volume);
      }
      if (!reacting) break;
      // Pace computed state changes so a child sees a rise rather than a
      // teleport. This does not enter engine time or alter reduced-motion state.
      const position = session.position;
      await new Promise((resolve) => setTimeout(resolve, 90));
      // Yield to an intervening operation or undo. A fresh clock command
      // here would silently replace the rest of the learner's history.
      if (session.position !== position || session.busy) return false;
    }
    return journalGeneration === benchGeneration;
  }

  /** A starter plays bottle by bottle, and gives way to the learner: any
   * other change to the bench ends it. */
  let starting = $state(false);
  async function runStarter(starter: Starter, choice: StarterGlass) {
    if (starting || session.commandLog.length || session.busy) return;
    starting = true;
    const generation = journalGeneration;
    try {
      const targets: number[] = [];
      if (choice === "beaker") targets.push(0);
      else {
        for (const kind of starterKinds(choice)) {
          const id = await addVessel(kind);
          if (id === undefined || journalGeneration !== generation) return;
          targets.push(id);
        }
        // Only the pristine, empty default beaker is retired. The engine
        // rejects removal of a nonempty vessel and preserves all other ids.
        if (!(await session.submit("remove v1")) || journalGeneration !== generation) return;
        // Keep both mouths and their runoff clear of each other and the
        // centre of the bench. Ordinary additions retain free placement.
        if (targets.length === 2) {
          const left = positionVessel(benchLayout, targets[0]!, .26, .63);
          saveBenchLayout(positionVessel(left, targets[1]!, .74, .63));
        }
        session.selected = targets[0]!;
      }
      for (const [index, dose] of starterDoses(starter, targets).entries()) {
        const before = session.position;
        if (index > 0) {
          await new Promise((resolve) => setTimeout(resolve, STARTER_PAUSE_MS));
          if (session.position !== before || session.busy) return;
        }
        if (generation !== journalGeneration || !(await dispense(dose))) return;
        if (session.position === before) return;
      }
    } finally {
      starting = false;
    }
  }

  const ideasFor = $derived.by(() => {
    const vessel = session.scene?.vessels.find((v) => v.id === session.selected);
    const holds = vessel && (vessel.liquid || vessel.solids.length > 0);
    if (!holds || !session.canSuggest || session.labMode === "story" || session.lesson || transfer) return null;
    return {
      vessel: vessel.id,
      revision: String(session.position),
      busy: session.busy || starting,
      shelf: session.shelf,
      ask: (id: number, index: number) => session.suggest(id, index),
      onpick: (idea: Suggestion) => void dispense(idea.line).then(async () => {
        if (idea.slow) await session.submit("wait 1min");
      }),
    };
  });

  let lessons = $state<MissionSummary[]>([]);
  /** Engine-evaluated free-form quests, shipped beside the lesson index. */
  let quests = $state<Record<string, unknown>[]>([]);

  // CI self-test hook (?selftest=...): report readiness to the harness once
  // the scene has arrived — a worker-driven app cannot be probed by
  // dumping the DOM at a fixed instant, so it phones home instead.
  const selftestMode =
    typeof location !== "undefined"
      ? new URLSearchParams(location.search).get("selftest")
      : null;
  const selftest = selftestMode !== null;
  let selftestReported = false;
  const WORLD_SELFTEST_PHASE = "kero.selftest.world002.phase";
  const GUI003_LESSONS = [
    "cabbage-rainbow.lab",
    "boiling-curve.lab",
    "water-filter.lab",
    "slime.lab",
    "rusting.lab",
  ] as const;

  /** Stable semantic evidence from the rendered bench, not brittle HTML. */
  function gui003DomFrame(file: string) {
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

  async function gui003Selftest() {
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

  async function worldIsolationSelftest(): Promise<Record<string, boolean> | null> {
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
  async function reportSelftest(ready: boolean, failed?: { text: string }) {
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
      const result = await worldIsolationSelftest();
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
        gui003Dom = await gui003Selftest();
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
  $effect(() => {
    if (!selftest || selftestReported) return;
    const ready = session.engineReady && session.scene !== null;
    const failed = session.feed.find((f) => f.kind === "error");
    if (!ready && !failed) return;
    selftestReported = true;
    void reportSelftest(ready, failed);
  });

  onMount(() => {
    try {
      const savedLayout = modeStorage?.getItem(MODE_LAYOUT_KEY) ?? null;
      benchLayout = parseBenchLayout(savedLayout);
    } catch {
      // Bright mode is the intentional first-run default.
    }
    // Held, not fired and forgotten: the pending-mission start below has to
    // wait for it. `connect()` RESTORES the saved bench, and a mission that
    // started while that was still in flight would be handed its vessels
    // full a moment later — the same contamination as playing two lessons
    // in sequence, reached through the mode switch instead.
    const connected = session.connect();
    const stopNativeDocuments = listenForNativeDocuments(connected);
    const stopDesktopMenu = listenForDesktopMenu();
    // Offline-first and installable: the bench registers the payload-root
    // service worker itself rather than inheriting one from a visit to the
    // console page, which is the only reason /app/ ever worked offline.
    pwa.register();
    // Lessons ship beside the engine payload; their absence is quiet —
    // the sandbox is complete without them.
    // The codex export ships beside the payload once `kero codex export`
    // lands; until then the catalog button simply stays hidden.
    const codexReady = fetch(new URL("codex/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => {
        const codex = parseCodexDocument(raw);
        codexEntries = codex.reactions;
        codexModels = codex.models;
      })
      .catch(() => {});
    const questionsReady = fetch(new URL("capabilities/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => (capabilityPrompts = parseCapabilityIndex(raw)))
      .catch(() => {});
    void fetch(new URL("kids/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => (kidsExperiments = parseKidsCatalog(raw)))
      .catch(() => {});
    // Per-step prose paces a run; a payload without it runs exactly as it
    // did before the file existed, so its absence is as quiet as the rest.
    const proseReady = fetch(new URL("steps/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => (stepProse = parseStepProse(raw)))
      .catch(() => {});
    if (labMode === "sandbox") {
      try {
        const run = takeResearchRun(window.sessionStorage);
        if (run) {
          void Promise.all([connected, codexReady, questionsReady, proseReady]).then(() => {
            openResearchLibrary();
            catalogRunOnArrival = run;
          }).catch(() => {});
        }
      } catch {
        // A tab without storage cannot carry a run across a reload.
      }
    }
    void fetch(new URL("quests/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => (quests = ((raw as { quests?: Record<string, unknown>[] })?.quests) ?? []))
      .catch(() => {});
    // Lesson prose, keyed by the labels the `.lab` files carry (I18N-9).
    // Fetched like the rest of the payload and absent without complaint:
    // a build without it renders the English each lesson carries inline.
    void fetch(new URL("lessons/prose.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => loadLessonProse(raw))
      .catch(() => {});
    void fetch(new URL("lessons/index.json", resolvePayloadBase()).href)
      .then((r) => (r.ok ? r.json() : []))
      .then((list) => {
        lessons = list;
        let pending: string | null = null;
        try {
          pending = appStorage?.getItem(PENDING_MISSION_KEY) ?? null;
        } catch {
          // A blocked store has no cross-reload pending mission.
        }
        if (labMode === "story" && pending && list.some((lesson: { file: string }) => lesson.file === pending)) {
          try {
            appStorage?.removeItem(PENDING_MISSION_KEY);
          } catch {
            // Starting the fetched mission matters more than clearing the hint.
          }
          void connected.then(() => startLesson(pending));
        }
      })
      .catch(() => {});
    return () => { stopNativeDocuments?.(); stopDesktopMenu?.(); };
  });

  async function startLesson(file: string) {
    if (!file) return;
    if (session.lesson?.lesson.name === file.replace(/\.lab$/, "")) {
      closeCatalog();
      return;
    }
    if (labMode !== "story") {
      try {
        appStorage?.setItem(PENDING_MISSION_KEY, file);
      } catch {
        // Mode switching still follows the best available storage path.
      }
      closeCatalog();
      enterLab("story");
      return;
    }
    const res = await fetch(new URL(`lessons/${file}`, resolvePayloadBase()).href);
    if (res.ok) {
      // `requestLesson`, not `startLesson`: a lesson names its glassware
      // absolutely and needs the bench the engine hands over. On a bench
      // that is not that, it asks instead of taking (BenchGateDialog).
      session.requestLesson(file.replace(/\.lab$/, ""), await res.text());
      closeCatalog();
    }
  }

  function enterLab(next: LabMode) {
    try {
      appStorage?.setItem(HOME_SEEN_KEY, "yes");
    } catch {
      // The door still works for this visit.
    }
    if (next === labMode) {
      homeOpen = false;
      return;
    }
    writeLabMode(appStorage, next);
    // Arriving in the story on a bare bench is the thing being fixed, and
    // the reload means the choice has to survive it. Consumed on read, so
    // it guides on entry rather than nagging on every load.
    if (next === "story") {
      try {
        appStorage?.setItem(STORY_ENTRY_KEY, "yes");
      } catch {
        // The bench still works; the reader just arrives unguided, which
        // is exactly what it was before.
      }
    }
    location.reload();
  }

  function runResearchInSandbox(run: ResearchRun): boolean {
    try {
      if (!appStorage) return false;
      storeResearchRun(window.sessionStorage, run);
      writeLabMode(appStorage, "sandbox");
      if (readLabMode(appStorage) !== "sandbox") {
        takeResearchRun(window.sessionStorage);
        return false;
      }
      enterLab("sandbox");
      return true;
    } catch {
      return false;
    }
  }

  function renameLab(name: string) {
    labProfile = { ...labProfile, name };
    if (appSaveRepository && saveSharedProfile(appSaveRepository, { ...labProfile }).status !== "saved") {
      persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten.";
    }
  }

  function copyStoryBenchToSandbox() {
    if (!appSaveRepository) {
      persistenceNotice = "The Story bench could not be copied because save storage is unavailable.";
      return;
    }
    const result = cloneStoryBenchToSandbox(appSaveRepository);
    persistenceNotice = result.status === "saved"
      ? "Story bench copied to Sandbox. Story progress and supplies were not copied."
      : result.status === "recovery-read-only"
        ? "The recovery copy is read-only, so the Sandbox bench was not changed."
        : result.status === "invalid-session"
          ? "The Story bench payload is not recognized, so nothing was copied."
          : "The Story bench could not be copied. Existing saves were not changed.";
  }

  let helpOpen = $state(false);
  let aboutOpen = $state(false);
  /** Set when the reader chose the story; read once, on arrival. */
  /** Long enough to watch one bottle go in before the next. */
  const STARTER_PAUSE_MS = 1600;
  const STORY_ENTRY_KEY = "kerotakis.story.just-entered.v1";
  const enteredStory = (() => {
    if (labMode !== "story") return false;
    try {
      if (appStorage?.getItem(STORY_ENTRY_KEY) !== "yes") return false;
      appStorage.removeItem(STORY_ENTRY_KEY);
      return true;
    } catch {
      return false;
    }
  })();
  let tableOpen = $state(false);
  let safetyOpen = $state(false);
  /** GUI-052: the provenance drawer over the latest step's routing. */
  let provenanceOpen = $state(false);
  let journalProvenance = $state<ProvenanceReport | null>(null);
  let utilityStationOpen = $state(false);
  let removeRequest = $state<number | null>(null);
  const removeVessel = $derived(
    removeRequest === null
      ? null
      : session.scene?.vessels.find((vessel) => vessel.id === removeRequest) ?? null,
  );
  let toolboxOpen = $state(false);
  let drillOpen = $state(false);
  let mapOpen = $state(false);
  /** An entry handed from the map straight to the experiment page. */
  let catalogInitial = $state<CodexEntry | null>(null);
  let catalogOpen = $state(enteredStory);
  let catalogRunning = $state(false);
  let catalogRunOnArrival = $state<ResearchRun | null>(null);
  let catalogGuided = $state(enteredStory);
  let capabilityInitial = $state<string | null>(null);
  /** A kids task handed over from the concept map, opened on its own card. */
  let kidsInitial = $state<string | null>(null);

  function openResearchLibrary(guided = false) {
    if (catalogRunning) return;
    fileOpen = false;
    homeOpen = false;
    mapOpen = false;
    closeCatalog();
    catalogGuided = guided;
    catalogOpen = true;
  }

  function closeCatalog() {
    if (catalogRunning) return;
    catalogOpen = false;
    catalogGuided = false;
    catalogInitial = null;
    kidsInitial = null;
    capabilityInitial = null;
    catalogRunOnArrival = null;
  }
  let readingsVessel = $state<number | null>(null);
  const readingsScene = $derived(readingsVessel === null || session.register === "lv1"
    ? undefined : session.scene?.vessels.find(({ id }) => id === readingsVessel));
  let codexEntries = $state<CodexEntry[]>([]);
  let codexModels = $state<CodexModel[]>([]);
  let capabilityPrompts = $state<CapabilityPrompt[]>([]);
  let kidsExperiments = $state<KidsExperiment[]>([]);
  let stepProse = $state<StepProseIndex>(NO_STEP_PROSE);
  const capabilityIds = $derived(new Set(capabilityPrompts.map((prompt) => prompt.id)));
  const codexIds = $derived(new Set(codexEntries.map((entry) => entry.id)));
  /** The burette: clamped over the selected vessel when out (GUI-033). */
  let buretteOut = $state(false);
  let buretteTarget = $state<number | null>(null);
  /** Which parameter-form apparatus is out, by verb (GUI-033). */
  const savedApparatus = loadApparatusInstallation(modeStorage, MODE_APPARATUS_KEY);
  const restoredApparatus = savedApparatus?.tool === "react" ? null : savedApparatus;
  let apparatusOut = $state<string | null>(restoredApparatus?.tool ?? null);
  /** Physical installation target. Selection may change without teleporting it. */
  let apparatusTarget = $state<number | null>(restoredApparatus?.target ?? null);
  let apparatusPreview = $state<Record<string, number | string>>(restoredApparatus?.values ?? {});
  const apparatusSpec = $derived(APPARATUS.find((s) => s.verb === apparatusOut) ?? null);

  /**
   * GUI-112 — what the command bar may suggest, assembled from what the
   * bench already knows and nothing that was written down here.
   *
   * The grammar rows are the engine's verb inventory (`Lab::grammar()`),
   * the vessels are the live scene's, and the shelf is the registry as
   * the cabinet already has it. `completions.ts` reads the context out of
   * the grammar's own example lines; this only hands it the inventories
   * and the app's `t()`, so a German reader is offered German words for
   * chemicals a German data pack named.
   */
  const commandCompletions = $derived({
    grammar: session.grammarRows,
    vessels: (session.scene?.vessels ?? []).map((vessel) => ({ id: vessel.id, label: vessel.label })),
    shelf: session.shelf.map((item) => ({ key: item.key, name: item.name, formula: item.formula })),
    translate: t,
  });
  const selectedSceneVessel = $derived(session.scene?.vessels.find((v) => v.id === session.selected));
  /**
   * What the disposal station's press means — see `wasteStation.ts`.
   *
   * The station's press used to mean one thing only, clear the whole bench,
   * because the engine had no verb for one vessel's contents. `discard vN`
   * is that verb, so the press means the selected vessel whenever the
   * selected vessel is holding anything.
   */
  const wasteAction = $derived(wasteStationAction(selectedSceneVessel));
  const wasteDisposable = $derived(wasteAction.kind === "discard");
  /** The station's receipt for the discard the reader just confirmed. */
  const wasteReceipt = $derived.by(() => {
    const taken = session.lastDiscard;
    if (!taken) return null;
    const numberLocale = formatLocale();
    const count = taken.species.length + taken.materials.length;
    return t("The waste container took {grams} g from v{vessel} — {moles} mol across {count} substance(s).", {
      grams: taken.gramsTotal.toLocaleString(numberLocale, { maximumFractionDigits: 2 }),
      vessel: taken.vessel + 1,
      moles: taken.molesTotal.toLocaleString(numberLocale, { maximumFractionDigits: 3 }),
      count,
    });
  });
  const apparatusSceneVessel = $derived(session.scene?.vessels.find((v) => v.id === apparatusTarget));
  const apparatusInitialValues = $derived(
    apparatusSpec?.verb === "centrifuge"
      ? {
          counterbalance: Number((apparatusSceneVessel?.mass_g ?? 0).toFixed(2)),
          sampleMass: apparatusSceneVessel?.mass_g ?? 0,
          ...apparatusPreview,
        }
      : apparatusPreview,
  );
  function closeApparatus() {
    apparatusOut = null;
    apparatusTarget = null;
    apparatusPreview = {};
  }
  function deployApparatus(verb: string, preset: Record<string, string | number> = {}) {
    const changedTool = apparatusOut !== verb;
    apparatusOut = verb;
    apparatusTarget = session.selected;
    // A preset seeds a FRESH deployment only. Reopening the panel the
    // learner has already dialled in must not silently re-dial it.
    if (changedTool) apparatusPreview = { ...preset };
    pane = "bench";
  }
  function toggleApparatus(verb: string, preset?: Record<string, string | number>) {
    const next = deploymentAfterChoice(apparatusOut, apparatusTarget, verb, session.selected);
    if (!next.tool) closeApparatus();
    else deployApparatus(next.tool, preset);
  }
  function toggleBurette() {
    const nextTarget = buretteTargetAfterChoice(buretteTarget, session.selected);
    if (nextTarget === null) {
      buretteOut = false;
      buretteTarget = null;
    } else {
      buretteOut = true;
      buretteTarget = nextTarget;
    }
    pane = "bench";
  }
  // Clearing the bench used to reset the engine and leave the burner
  // standing on the stage: apparatus placement is the shell's state, not the
  // session's, so the session could not reach it. It does not have to know
  // what a burette is — only that this is part of the bench.
  session.registerBenchExtra({
    active: () => apparatusOut !== null || buretteOut,
    reset: () => {
      closeApparatus();
      buretteOut = false;
      buretteTarget = null;
    },
  });
  /** Clearing is destructive and now sits in the toolbar, so it asks once. */
  let clearArmed = $state(false);
  let clearTimer: ReturnType<typeof setTimeout> | null = null;
  function armClear() {
    clearArmed = true;
    if (clearTimer) clearTimeout(clearTimer);
    // Disarms itself: an armed button left on screen becomes a trap.
    clearTimer = setTimeout(() => (clearArmed = false), 8000);
  }
  function disarmClear() {
    clearArmed = false;
    if (clearTimer) clearTimeout(clearTimer);
    clearTimer = null;
  }
  function clearBench() {
    disarmClear();
    void session.clear({ journalNotice: false });
  }
  /** One decision for the whole overflow drawer (see `overflowMenu.ts`). */
  function utilityDrawerClick(event: MouseEvent) {
    const path: DrawerNode[] = [];
    let node = event.target instanceof Element ? event.target : null;
    while (node && !node.classList.contains("utility-drawer")) {
      path.push({ tag: node.tagName, keepsDrawer: node.hasAttribute("data-keeps-drawer") });
      node = node.parentElement;
    }
    if (dismissesUtilityDrawer(path)) fileOpen = false;
  }
  $effect(() => {
    saveApparatusInstallation(
      modeStorage,
      MODE_APPARATUS_KEY,
      apparatusOut !== null && apparatusTarget !== null
        ? { tool: apparatusOut, target: apparatusTarget, values: apparatusPreview }
        : null,
    );
  });
  $effect(() => {
    if (!session.scene) return;
    const ids = new Set(session.scene?.vessels.map((vessel) => vessel.id) ?? []);
    if (apparatusTarget !== null && !ids.has(apparatusTarget)) closeApparatus();
    if (buretteTarget !== null && !ids.has(buretteTarget)) {
      buretteOut = false;
      buretteTarget = null;
    }
  });
  /** The transfer tool: filter/decant/drain share click-source-then-
   * target; decant carries its fraction. */
  let transfer = $state<{ verb: TwoVesselAction; fraction: number; from: number | null } | null>(null);
  /** The mixer consumes two source selections and a distinct receiver. */
  let mix = $state<{ fraction: number; a: number | null; b: number | null } | null>(null);
  function vesselTapped(id: number) {
    if (mix) {
      if (mix.a === null) {
        mix = { ...mix, a: id };
        return;
      }
      if (mix.a === id) return;
      if (mix.b === null) {
        mix = { ...mix, b: id };
        return;
      }
      if (mix.b === id) return;
      const line = mixLine(mix.a, mix.b, id, mix.fraction, mix.fraction);
      if (!line) return;
      mix = null;
      void session.submit(line);
      return;
    }
    if (!transfer) {
      readingsVessel = null;
      void session.inspect(id);
      return;
    }
    if (transfer.from === null) {
      transfer = { ...transfer, from: id };
      return;
    }
    if (transfer.from === id) return; // same vessel: keep waiting
    const { verb, fraction, from } = transfer;
    const line = twoVesselLine(verb, from, id, fraction);
    if (!line) return;
    transfer = null;
    void session.submit(line);
  }
  let titrating = $state(false);
  async function startTitration(line: string) {
    titrating = true;
    try {
      await session.submit(line);
    } finally {
      titrating = false;
    }
  }
  /** Narrow screens show one pane at a time; wide screens show all three. */
  let pane = $state<"bench" | "shelf" | "notes">("bench");
  async function replayBenchAnimation() {
    if (!session.canReplayAnimation) return;
    pane = "bench";
    await tick();
    const vessel = session.replayLatestAnimation();
    if (vessel === null) return;
    document.querySelector(`.work-surface [data-vessel-id="${vessel}"]`)?.closest(".vessel-position")
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  /** File/research actions live in one utility drawer instead of competing
   * with the bench in the permanent top rail. */

  let titrationComparisonOpen = $state<"compare" | "sweep" | null>(null);
  /** The supply room keeps chemicals and reusable equipment distinct. */
  const initialKidsSandboxBrief = labMode === "sandbox" ? takePendingKidsSandbox(appStorage) : null;
  let kidsSandboxBrief = $state<KidsSandboxBrief | null>(initialKidsSandboxBrief);
  let catalogScope = $state<CatalogScope>(initialKidsSandboxBrief ? "mission" : labMode === "sandbox" ? "all" : "unlocked");
  let shelfFocusRequest = $state<{ key: string; nonce: number } | null>(null);
  function chooseShelfReagent(key: string) {
    if (cabinetCollapsed) setPanelCollapsed("cabinet", false);
    catalogScope = labMode === "story" ? "all" : catalogScope;
    shelfFocusRequest = { key, nonce: (shelfFocusRequest?.nonce ?? 0) + 1 };
    pane = "shelf";
  }
  /** BRD-002: the engine's finite bottles, refreshed with every scene —
   * so the shelf card tracks the ledger through undo and scrub without a
   * second source of truth to keep in step. */
  const shelfBottles = $derived(stockLevels(session.scene?.stock));
  let scopedMission = $state<string | null>(null);
  // A route the script never walks still needs its apparatus on the wall:
  // the contract's extra tools join the verbs the script itself uses.
  const missionEquipmentVerbs = $derived([...new Set([
    ...missionEquipment(session.lesson?.lesson.steps.flatMap((step) => step.kind === "command" ? [step.line] : []) ?? []),
    ...(session.missionOutcome?.contract.extraTools ?? []),
    ...kidsEquipmentVerbs(kidsSandboxBrief?.apparatus ?? []),
  ])]);
  $effect(() => {
    const mission = session.lesson?.lesson.name ?? null;
    if (mission !== scopedMission) {
      scopedMission = mission;
      catalogScope = mission ? "mission" : "unlocked";
    }
  });
  const selectedVessel = $derived(
    session.scene?.vessels.find((v) => v.id === session.selected) ?? null,
  );
  /**
   * GUI-052: what the engine recorded about how the latest step was
   * computed, for the vessel the bench is looking at.
   */
  const provenance = $derived(session.latestProvenance);

  let labWork = $state<LabWork>((() => {
    try {
      const saved = modeStorage?.getItem(LAB_WORK_KEY);
      return readLabWork(saved ? JSON.parse(saved) : undefined);
    } catch { return emptyLabWork(); }
  })());
  let labReportOpen = $state(false);
  let replacingLab = false;
  const pinnedStep = $derived(session.position > 0 && session.commandLog[session.position - 1] ? {
    position: session.position,
    command: session.commandLog[session.position - 1]!,
    observation: session.latestResult?.observation ?? "",
  } : null);
  const notebookHasContents = $derived(session.feed.length > 0 || hasLabWork(labWork));

  function saveLabWork(next: LabWork) {
    labWork = next;
    try { modeStorage?.setItem(LAB_WORK_KEY, JSON.stringify(next)); }
    catch { persistenceNotice = "Changes could not be saved. Existing save evidence was not overwritten."; }
  }

  let fileOpen = $state(false);
  let saveAsOpen = $state<"lab" | "session" | null>(null);
  let documentError = $state("");
  let labName = $state("session.lab");
  let writeSavedLab: ((file: File) => Promise<void>) | undefined;
  let labFileInput: HTMLInputElement | undefined = $state();
  let appendLabInput: HTMLInputElement | undefined = $state();
  let portableName = $state("session.kerolab");
  let replaceDialog: HTMLDialogElement | undefined = $state();
  let journalGeneration = $state(0);

  session.registerBenchExtra({
    active: () => hasLabWork(labWork) || journalComposing
      || Object.keys(benchLayout.placements).length > 0 || Object.keys(benchLayout.apparatus).length > 0,
    reset: () => {
      writeSavedLab = undefined;
      journalGeneration += 1;
      journalComposing = false;
      journalTrace = false;
      labReportOpen = false;
      missionJournalOpen = false;
      transfer = null;
      mix = null;
      if (!replacingLab) {
        saveLabWork(emptyLabWork());
        saveBenchLayout(EMPTY_BENCH_LAYOUT);
      }
    },
  });

  function confirmOpen(): Promise<boolean> {
    const dialog = replaceDialog;
    if (!dialog || dialog.open) return Promise.resolve(false);
    return new Promise((resolve) => {
      dialog.returnValue = "";
      dialog.addEventListener("close", () => resolve(dialog.returnValue === "open"), { once: true });
      dialog.showModal();
    });
  }

  function portableDocument(name = portableName) {
    return new File([exportPortableLab(session, benchLayout, labWork)], exportName(name, "kerolab"),
      { type: "application/json" });
  }

  function labDocument(name = labName) {
    return new File([labWithBenchLayout(session.exportLab(), benchLayout)], name, { type: "text/plain" });
  }

  function journalText() {
    return notebookMarkdown(session.feed, {
      date: new Date().toISOString().slice(0, 10),
      register: session.register,
      engine: session.engineIdentity,
      packs: session.packVersions,
      labWork,
    });
  }

  function notebookDocument() {
    return new File([journalText()], "notebook.md", { type: "text/markdown" });
  }

  async function documentAction(action: () => Promise<void>) {
    documentError = "";
    try {
      await action();
      fileOpen = false;
    } catch (error) {
      if (error instanceof DOMException && error.name === "AbortError") return;
      documentError = error instanceof Error ? error.message : String(error);
      openFileMenu();
    }
  }

  async function saveLabAs(name: string) {
    const file = labDocument(exportName(name, "lab"));
    const native = saveNativeLabAs(file);
    const picker = savePicker();
    if (native) {
      const saved = await native;
      writeSavedLab = saved.write;
      labName = saved.name;
    } else if (picker) {
      const handle = await picker({ suggestedName: file.name });
      await writeDocument(handle, file);
      writeSavedLab = (updated) => writeDocument(handle, updated);
      labName = handle.name;
    } else {
      await saveDocument(file);
      labName = file.name;
    }
    fileOpen = false;
  }

  async function savePortableAs(name: string) {
    const file = portableDocument(name);
    const picker = savePicker();
    if (picker) {
      const handle = await picker({ suggestedName: file.name });
      await writeDocument(handle, file);
      portableName = handle.name;
    } else {
      await saveDocument(file);
      portableName = file.name;
    }
    fileOpen = false;
  }

  async function openDocument(name: string, text: string) {
    const saved = name.toLowerCase().endsWith(".kerolab") ? readPortableLab(text) : null;
    const occupied = session.commandLog.length > 0 || session.lesson
      || session.feed.some(({ kind }) => kind === "user-note")
      || hasLabWork(labWork)
      || Object.keys(benchLayout.placements).length > 0 || Object.keys(benchLayout.apparatus).length > 0;
    if (occupied && !await confirmOpen()) return;
    replacingLab = true;
    try {
      await session.openLab(name, saved?.script ?? text, saved ?? undefined);
      saveLabWork(saved?.labWork ?? emptyLabWork());
    } finally {
      replacingLab = false;
    }
    saveBenchLayout(saved?.layout ?? benchLayoutFromLab(text) ?? EMPTY_BENCH_LAYOUT);
    writeSavedLab = undefined;
    const stem = name.replace(/\.(lab|kerolab)$/i, "");
    labName = exportName(stem, "lab");
    portableName = exportName(stem, "kerolab");
  }

  async function openLabFile(event: Event, append = false) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    await documentAction(async () => {
      const text = await file.text();
      if (append) await session.importLab(file.name, text);
      else await openDocument(file.name, text);
    });
  }

  function listenForNativeDocuments(connected: Promise<void>): (() => void) | undefined {
    const shell = (window as Window & { __TAURI__?: {
      core: { invoke<T>(command: string): Promise<T> };
      event: { listen(event: string, handler: () => void): Promise<() => void> };
    } }).__TAURI__;
    if (!shell || !/Mac|iPad|iPhone|iPod/.test(navigator.platform)) return;
    let active = true;
    let queue = connected;
    const consume = () => {
      queue = queue.then(async () => {
        if (!active) return;
        const recent = await shell.core.invoke<({ Ok: { name: string; text: string } } | { Err: string })[]>(
          "take_opened_documents",
        );
        for (const result of recent) {
          openFileMenu();
          await documentAction(async () => {
            if ("Err" in result) throw new Error(result.Err);
            await openDocument(result.Ok.name, result.Ok.text);
          });
        }
      }).catch((error: unknown) => {
        documentError = error instanceof Error ? error.message : String(error);
        openFileMenu();
      });
    };
    const listening = shell.event.listen("lab-documents-opened", consume);
    void listening.then(consume, consume);
    return () => {
      active = false;
      void listening.then((stop) => stop(), () => undefined);
    };
  }

  function openFileMenu() {
    fileOpen = true;
  }

  function dismissFileMenu(event: PointerEvent) {
    if (fileOpen && !saveAsOpen && !replaceDialog?.open && event.target instanceof Element
      && !event.target.closest(".file-toggle, .file-drawer")) fileOpen = false;
  }

  function openLabReport() {
    fileOpen = false;
    if (journalCollapsed) setPanelCollapsed("journal", false);
    pane = "notes";
    journalSectionsCollapsed.report = false;
    labReportOpen = true;
  }

  function openAbout() {
    fileOpen = false;
    aboutOpen = true;
  }

  function printNotebook() {
    fileOpen = false;
    void tick().then(() => documentAction(printDocument));
  }

  function chooseBenchDocument(append: boolean) {
    if (session.busy) return;
    const picked = pickNativeBenchDocument();
    if (!picked) {
      (append ? appendLabInput : labFileInput)?.click();
      return;
    }
    void documentAction(async () => {
      const document = await picked;
      if (!document) return;
      if (append) {
        if (!/\.lab$/i.test(document.name)) throw new Error(t("Choose a lab script to append."));
        await session.importLab(document.name, document.text);
      } else {
        await openDocument(document.name, document.text);
      }
    });
  }

  function runBenchMenu(command: string) {
    switch (command) {
      case "about": openAbout(); break;
      case "help": fileOpen = false; helpOpen = true; break;
      case "open": chooseBenchDocument(false); break;
      case "append": chooseBenchDocument(true); break;
      case "save":
        if (!session.busy && session.commandLog.length) void documentAction(() => writeSavedLab
          ? writeSavedLab(labDocument()) : saveLabAs(labName));
        break;
      case "save-as": if (!session.busy && session.commandLog.length) saveAsOpen = "lab"; break;
      case "save-session": if (!session.busy) saveAsOpen = "session"; break;
      case "share-lab": if (!session.busy && session.commandLog.length) void documentAction(() => shareDocument(labDocument())); break;
      case "share-session": if (!session.busy) void documentAction(() => shareDocument(portableDocument())); break;
      case "share-notebook": if (notebookHasContents) void documentAction(() => shareDocument(notebookDocument())); break;
      case "save-notebook": if (notebookHasContents) void documentAction(() => saveDocument(notebookDocument())); break;
      case "print": if (notebookHasContents) printNotebook(); break;
      case "bench-undo": void session.undo(); break;
      case "bench-redo": void session.redo(); break;
      case "bench": fileOpen = false; pane = "bench"; break;
      case "cabinet": fileOpen = false; if (cabinetCollapsed) setPanelCollapsed("cabinet", false); pane = "shelf"; break;
      case "journal": fileOpen = false; if (journalCollapsed) setPanelCollapsed("journal", false); pane = "notes"; break;
      case "lessons": openResearchLibrary(true); break;
      case "experiments": openResearchLibrary(); break;
      case "elements": fileOpen = false; tableOpen = true; break;
      case "studies": if ((session.position || labWork.studies.length) && !session.busy) { fileOpen = false; titrationComparisonOpen = "sweep"; } break;
      case "report": openLabReport(); break;
      case "console":
        fileOpen = false;
        if (!consoleOpen) setConsoleOpen(true);
        void tick().then(() => document.querySelector<HTMLInputElement>(".bar input")?.focus());
        break;
    }
  }

  function listenForDesktopMenu() {
    const shell = (window as Window & { __TAURI__?: {
      event: { listen(name: string, handler: (event: { payload: string }) => void): Promise<() => void> };
      core: { invoke(name: string, arguments_: { locale: string }): Promise<unknown> };
    } }).__TAURI__;
    if (!shell) return undefined;
    const listening = shell.event.listen("bench-menu-command", ({ payload }) => {
      if (!replaceDialog?.open && !saveAsOpen) runBenchMenu(payload);
    });
    void listening.catch(() => {});
    const mobile = /iPhone|iPad|iPod|Android/.test(navigator.userAgent)
      || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
    const syncLocale = (locale: string) => {
      if (!mobile) void shell.core.invoke("set_desktop_menu_locale", { locale }).catch(() => {});
    };
    syncLocale(i18n.locale);
    const stopLocale = i18n.onChange(syncLocale);
    return () => { stopLocale(); void listening.then((stop) => stop(), () => undefined); };
  }

  function onkeydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    const typing =
      e.target instanceof HTMLElement && ["INPUT", "TEXTAREA"].includes(e.target.tagName);
    if (mod && !e.altKey && ["o", "s", "p"].includes(e.key.toLowerCase())) {
      e.preventDefault();
      const key = e.key.toLowerCase();
      runBenchMenu(key === "o" ? "open" : key === "p" ? "print" : e.shiftKey ? "save-as" : "save");
    } else if (mod && !typing && e.key.toLowerCase() === "z") {
      e.preventDefault();
      runBenchMenu(e.shiftKey ? "bench-redo" : "bench-undo");
    } else if (mod && e.key.toLowerCase() === "k") {
      e.preventDefault();
      runBenchMenu("console");
    } else if (e.key === "?" && !typing) {
      helpOpen = true;
    } else if (e.key === "Escape") {
      if (clearArmed) disarmClear();
      else if (readingsScene) readingsVessel = null;
      // Escape answers the bench question the safe way: cancel touches
      // nothing and starts nothing. Adjacent to the remove-vessel dialog
      // because they paint at the same depth (86), so the keyboard's
      // order and the reader's agree (see `overlayStacking.test.ts`).
      else if (session.lessonGate) void session.resolveLessonGate(null);
      else if (removeRequest !== null) removeRequest = null;
      else if (homeOpen) homeOpen = false;
      else if (journalProvenance) journalProvenance = null;
      else if (catalogOpen) closeCatalog();
      else if (mapOpen) mapOpen = false;
      else if (roomOpen) roomOpen = false;
      else if (utilityStationOpen) utilityStationOpen = false;
      else if (provenanceOpen) provenanceOpen = false;
      else if (safetyOpen) safetyOpen = false;
      else if (drillOpen) drillOpen = false;
      else if (toolboxOpen) toolboxOpen = false;
      else if (aboutOpen) aboutOpen = false;
      else if (helpOpen) helpOpen = false;
      else if (fileOpen) fileOpen = false;
      else session.closeInspector();
    }
  }
</script>

<svelte:window {onkeydown} onpointerdown={dismissFileMenu} />

<header class="topbar">
  <button class="brand" aria-label={t("open world map")} title={t("a chemistry bench that computes")} onclick={() => (homeOpen = true)}>
    <span class="brand-mark" aria-hidden="true">
      <svg viewBox="0 0 40 40">
        <path d="M14 5h12M17 5v10L8 31c-1 2 1 4 3 4h18c2 0 4-2 3-4l-9-16V5" />
        <path class="brand-liquid" d="M11 28c5-3 12 3 18-1l3 6H8z" />
        <circle cx="16" cy="24" r="1.7" />
        <circle cx="23" cy="20" r="1.3" />
      </svg>
    </span>
    <span class="brand-copy">
      <strong>Kerotakis</strong>
      <small>{t("a chemistry bench that computes")}</small>
    </span>
  </button>

  <button
    class="mode-pill"
    class:mission-active={labMode === "story"}
    aria-label={t("open world map")}
    onclick={() => (homeOpen = true)}
  >
    <span class="mode-signal" aria-hidden="true">{labMode === "story" ? "◆" : "∞"}</span>
    <span class="mode-copy">{#if labMode === "story" || session.lesson}<small>{labMode === "story" ? t("Story laboratory") : t("Sandbox")}</small>{/if}<strong>{session.lesson ? t(missionTitle(session.lesson.lesson.name)) : labMode === "story" ? t("Story") : t("Sandbox")}</strong></span>
    <span class="mode-arrow" aria-hidden="true">⌄</span>
  </button>

  <div class="top-controls">
    <RegisterDial
      value={session.register}
      disabled={session.busy}
      onchange={(lv) => void session.setRegister(lv)}
    />
    <span
      class="status"
      class:live={session.canSolve}
      title={session.engineIdentity ? t("engine {identity}", { identity: session.engineIdentity }) : undefined}
    >
      <span class="status-dot" aria-hidden="true"></span>
      {session.engineReady ? (session.canSolve ? t("live") : t("shipped results")) : t("starting…")}
    </span>
    <LocaleSwitcher />
    <!-- Clearing was two taps deep inside the "•••" drawer, which is where
         a bench you want emptied is hardest to empty. It is a toolbar
         control now, and it asks once before it fires: Story and Sandbox
         are separate laboratories, so this can only ever empty the one you
         are standing in. -->
    {#if clearArmed}
      <span class="clear-confirm" role="group" aria-label={t("Clear bench and journal?")}>
        <button class="clear-yes" onclick={clearBench} disabled={session.busy}>{t("Clear bench and journal")}</button>
        <button class="clear-no" onclick={disarmClear}>{t("keep it")}</button>
      </span>
    {:else}
      <button
        class="clear-toggle"
        aria-label={t("clear the bench")}
        onclick={armClear}
        disabled={session.busy || !session.clearable}
        title={t("empty this bench — the other laboratory is untouched")}
      >
        <span aria-hidden="true">⌫</span>
        <span class="clear-label">{t("clear")}</span>
      </button>
    {/if}
    <button class="utility-toggle file-toggle"
      aria-expanded={fileOpen} aria-controls="lab-file-actions" aria-label={t("Bench menu")}
      onclick={() => (fileOpen = !fileOpen)}>
      <span aria-hidden="true">•••</span><span>{t("Menu")}</span>
    </button>
  </div>
</header>

{#if titrationComparisonOpen}
  <TitrationComparison {session} sweep={titrationComparisonOpen === "sweep"} savedStudies={labWork.studies}
    onSaveStudy={(study) => {
      if (!labWork.studies.some(({ id }) => id === study.id)) {
        saveLabWork({ ...labWork, studies: [...labWork.studies, study] });
      }
    }} onclose={() => (titrationComparisonOpen = null)} />
{/if}

<input bind:this={labFileInput} type="file" accept=".lab,.kerolab,text/plain,application/json" onchange={(event) => openLabFile(event)} hidden />
<input bind:this={appendLabInput} type="file" accept=".lab,text/plain" onchange={(event) => openLabFile(event, true)} hidden />
<dialog class="replace-document" bind:this={replaceDialog} aria-labelledby="replace-document-title"
  onkeydown={(event) => event.stopPropagation()}>
  <form method="dialog">
    <h2 id="replace-document-title">{t("Replace the current bench with this file?")}</h2>
    <footer>
      <button class="tool" value="cancel">{t("cancel")}</button>
      <button class="tool" value="open">{t("Open…")}</button>
    </footer>
  </form>
</dialog>

{#if fileOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section id="lab-file-actions" class="utility-drawer file-drawer" aria-label={t("Bench menu")} onclick={utilityDrawerClick}>
    <button class="tool menu-about" onclick={openAbout}>{t("About Kerotakis")}</button>
    <div class="utility-group">
      <strong>{t("Lab file")}</strong>
      <button class="tool" data-keeps-drawer onclick={() => runBenchMenu("open")} disabled={session.busy}>{t("Open…")}</button>
      <button class="tool" data-keeps-drawer onclick={() => runBenchMenu("append")} disabled={session.busy}>{t("Append to Current Bench…")}</button>
      <button class="tool" disabled={session.busy || session.commandLog.length === 0}
        onclick={() => runBenchMenu("save")}>{t("Save")}</button>
      <button class="tool" disabled={session.busy || session.commandLog.length === 0}
        onclick={() => runBenchMenu("save-as")}>{t("Save As…")}</button>
      <button class="tool" onclick={() => runBenchMenu("save-session")} disabled={session.busy}>{t("Save Session…")}</button>
      <button class="tool" disabled={session.busy || session.commandLog.length === 0}
        onclick={() => runBenchMenu("share-lab")}>{t("Share Lab File…")}</button>
      <button class="tool" onclick={() => runBenchMenu("share-session")}
        disabled={session.busy}>{t("Share Session…")}</button>
    </div>
    <div class="utility-group">
      <strong>{t("journal")}</strong>
      <button class="tool" onclick={openLabReport}>{t("Lab report")}</button>
      <button class="tool" disabled={!notebookHasContents}
        onclick={() => runBenchMenu("save-notebook")}>{t("save notes")}</button>
      <button class="tool" disabled={!notebookHasContents}
        onclick={() => runBenchMenu("share-notebook")}>{t("Share Notebook…")}</button>
      <button class="tool" onclick={printNotebook} disabled={!notebookHasContents}
        title={t("print the notebook — or save it as PDF from the print dialog")}>{t("print")}</button>
    </div>
    {#if documentError}<p class="document-error" role="alert">{documentError}</p>{/if}
    <div class="utility-group">
      <strong>{t("time and history")}</strong>
      <button class="tool" onclick={() => runBenchMenu("bench-undo")} disabled={!session.position || session.busy}>{t("Undo Bench Step")}</button>
      <button class="tool" onclick={() => runBenchMenu("bench-redo")} disabled={session.position >= session.commandLog.length || session.busy}>{t("Redo Bench Step")}</button>
      <button class="tool" onclick={() => void session.submit("wait 30s")} disabled={session.busy} title={t("let 30 seconds of bench time pass")}>{t("wait 30 s")}</button>
      <!-- A toggle reports its own state, so the drawer stays open to show
           it flip rather than reporting the change by disappearing. -->
      <button
        class="tool console-toggle"
        class:active={consoleOpen}
        data-keeps-drawer
        aria-pressed={consoleOpen}
        title={t("type commands at a kero> prompt — everything it does has a control on the bench too")}
        onclick={() => setConsoleOpen(!consoleOpen)}
      >{t("command line")}</button>
      <button class="tool danger-tool" onclick={armClear} disabled={session.busy || !session.clearable}>{t("clear")}</button>
      <!-- Scrubbing time is an adjustment, not a destination: the drawer stays. -->
      <div class="timeline-slot" data-keeps-drawer>
        <Timeline position={session.position} total={session.commandLog.length} busy={session.busy} onjump={(to) => void session.jumpTo(to)} />
      </div>
      <button class="tool" data-keeps-drawer disabled={!session.position || session.busy}
        onclick={() => (titrationComparisonOpen = "compare")}>{t("Compare titrations here")}</button>
    </div>
    <div class="utility-group">
      <strong>{t("explore and study")}</strong>
      <button class="tool" disabled={(!session.position && !labWork.studies.length) || session.busy}
        onclick={() => runBenchMenu("studies")}>{t("Studies")}</button>
      <button class="tool" onclick={() => (tableOpen = true)}>{t("elements")}</button>
      <button class="tool" onclick={() => (toolboxOpen = true)}>{t("toolbox")}</button>
      <button class="tool" onclick={() => (provenanceOpen = true)}>{t("provenance")}</button>
      <button class="tool" onclick={() => (drillOpen = true)}>{t("balance it")}</button>
      <button class="tool" onclick={() => { fileOpen = false; roomOpen = true; }}>{t("lab rooms")}</button>
      <button class="tool mission-tool" onclick={() => runBenchMenu("experiments")}>{t("Research Library")}</button>
      {#if codexEntries.length > 0}
        <button class="tool" onclick={() => (mapOpen = true)}>{t("map")}</button>
      {/if}
      {#if quests.length > 0 && !session.quest}
        <label class="quest-picker" data-keeps-drawer>
          <span>{t("quests")}</span>
          <select
            aria-label={t("start a quest")}
            onchange={(event) => {
              const quest = quests.find((item) => item.id === event.currentTarget.value);
              event.currentTarget.value = "";
              if (quest) void session.startQuest(quest as Parameters<typeof session.startQuest>[0]);
            }}
          >
            <option value="">{t("choose a quest…")}</option>
            {#each quests as quest (quest.id)}
              <option value={quest.id as string}>
                {registerText(
                  quest.title as Record<string, string>,
                  session.register,
                  i18n.locale,
                  quest.id as string,
                )}
              </option>
            {/each}
          </select>
        </label>
      {/if}
      {#if pwa.installable}<button class="tool" onclick={() => void pwa.install()}>{t("install")}</button>{/if}
      {#if !isTauri()}<a class="console-link" href="../">{t("console")}</a>{/if}
      <div class="utility-locale" data-keeps-drawer><span>{t("Language")}</span><LocaleSwitcher /></div>
      <div class="theme-choice" role="radiogroup" aria-label={t("appearance")} data-keeps-drawer>
        <span>{t("appearance")}</span>
        {#each [["light", "light"], ["dark", "dark"], ["contrast", "high contrast"]] as const as [value, label] (value)}
          <button class="theme-button" role="radio" aria-checked={theme === value} class:active={theme === value} onclick={() => setTheme(value as Theme)}>{t(label)}</button>
        {/each}
      </div>
    </div>
  </section>
{/if}

{#if saveAsOpen}
  <SaveAsDialog suggestedName={saveAsOpen === "session" ? portableName : labName}
    onsave={saveAsOpen === "session" ? savePortableAs : saveLabAs} onclose={() => (saveAsOpen = null)} />
{/if}

{#if pwa.updateReady}
  <div class="update-banner" role="status">
    {t("A newer bench is downloaded and ready.")}
    <button onclick={() => void pwa.applyUpdate()}>{t("reload into it")}</button>
    <button class="cancel" onclick={() => (pwa.updateReady = false)}>{t("later")}</button>
  </div>
{/if}

{#if mix}
  <div class="transfer-banner mix-banner" role="status">
    <strong>{t("mixer")}</strong>
    — {t("use from each source")}
    {#each [0.25, 0.5, 0.75, 1.0] as f (f)}
      <button class:on={mix.fraction === f} onclick={() => (mix = { ...mix!, fraction: f })}>
        {f * 100}%
      </button>
    {/each}
    {mix.a === null
      ? ` · ${t("tap the first source vessel")}`
      : mix.b === null
        ? ` · ${t("v{vessel} selected — tap the second source", { vessel: mix.a + 1 })}`
        : ` · ${t("v{first} + v{second} — tap an empty receiver", { first: mix.a + 1, second: mix.b + 1 })}`}
    <button class="cancel" onclick={() => (mix = null)}>{t("cancel")}</button>
  </div>
{/if}

<QuestBar {session} />

<div class="work-area" data-guide={catalogRunning || session.lesson ? guidePosition : undefined}>
{#if session.lesson && !catalogRunning}
  <LessonBar
    name={session.lesson.lesson.name}
    next={session.lessonNextCommand}
    outcome={session.missionOutcome}
    busy={session.busy}
    deviation={session.lessonDeviation}
    kit={session.shelf.filter(s => session.lesson!.kit.includes(s.key))}
    register={session.register}
    target={session.selected}
    cursor={session.missionProgress?.done ?? completedCommandCount(session.lesson.lesson, session.lesson.cursor)}
    total={session.missionProgress?.total ?? commandCount(session.lesson.lesson)}
    evidence={session.lessonEvidence}
    position={guidePosition}
    onposition={setGuidePosition}
    bind:compact={guideCompact}
    bind:journalOpen={missionJournalOpen}
    onreport={session.lesson.lesson.name === "titration" || session.lesson.lesson.name === "titration-manual"
      ? openLabReport : undefined}
    onnext={() => void session.lessonNext()}
    onreturn={() => void session.lessonReturn()}
    onexit={() => {
      missionJournalOpen = false;
      session.exitLesson();
    }}
    onadd={(line) => void session.submit(line)}
  />
{/if}

{#if catalogOpen}
  <Catalog
    initialSource={null}
    initialQuestion={capabilityInitial}
    entries={codexEntries}
    models={codexModels}
    kidsEntries={kidsExperiments}
    prompts={capabilityPrompts}
    {stepProse}
    {session}
    kidsInitial={kidsInitial}
    {capabilityIds}
    {codexIds}
    initial={catalogInitial}
    bind:guidedOpen={catalogGuided}
    bind:running={catalogRunning}
    runPosition={guidePosition}
    onrunposition={setGuidePosition}
    bind:compact={guideCompact}
    onrunstart={() => (pane = "bench")}
    initialRun={catalogRunOnArrival}
    onruninsandbox={labMode === "story" ? runResearchInSandbox : undefined}
    onshowjournal={() => {
      setPanelCollapsed("journal", false);
      pane = "notes";
      journalSectionsCollapsed.entries = false;
    }}
    missions={lessons}
    caseBriefed={contaminatedSampleBriefed}
    oncasebriefed={() => {
      contaminatedSampleBriefed = true;
      try {
        modeStorage?.setItem(CONTAMINATED_SAMPLE_BRIEFED_KEY, "yes");
      } catch {
        // The briefing still opens for this visit when storage is blocked.
      }
    }}
    onabandonlesson={() => {
      session.exitLesson();
      missionJournalOpen = false;
    }}
    onlesson={(file) => void startLesson(file)}
    onquest={(id) => {
      const quest = quests.find((item) => item.id === id);
      if (!quest) return;
      closeCatalog();
      void session.startQuest(quest as Parameters<typeof session.startQuest>[0]);
    }}
    onsandbox={(entry) => {
      const brief = briefFor(entry);
      closeCatalog();
      if (labMode === "sandbox") {
        kidsSandboxBrief = brief;
        catalogScope = "mission";
        pane = "shelf";
        homeOpen = false;
      } else {
        try { storePendingKidsSandbox(appStorage, brief); } catch { /* sandbox still opens without persisted guidance */ }
        enterLab("sandbox");
      }
    }}
    onclose={closeCatalog}
  />
{/if}

<main data-pane={pane}>
  <!-- Collapsed, a side panel is gone: not a column, not an overlay, not a
       hover peek. All that is left at the screen edge is one small floating
       chevron, and the bench takes every pixel the panel gave up. Pressing
       the chevron brings the panel back as a normal column that pushes the
       stage aside, exactly as it was before. Each chevron points the way
       its panel is about to travel: the heading's sends the lane out to
       its edge (`‹` on the shelf, `›` on the journal), and the floating
       one that replaces it points back inwards (`›` on the left edge, `‹`
       on the right), so the two read as one lane sliding away and back.
       A panel that reappeared under the pointer was the bug — it hovered over the experiment and there
       was no way to keep it away. Below the phone breakpoint the tabs still
       give each pane the whole screen, so the collapsed state is ignored
       there and the chevron never shows. -->
  <nav class="shelf-pane" class:collapsed={cabinetCollapsed}>
    {#if cabinetCollapsed}
      <button
        class="pane-rail"
        aria-expanded={false}
        aria-label={t("open supply cabinet")}
        title={t("open supply cabinet")}
        onclick={() => setPanelCollapsed("cabinet", false)}
      ><span aria-hidden="true">›</span></button>
    {/if}
    <div class="pane-body">
      <div class="pane-heading">
        <span class="pane-icon" aria-hidden="true">▦</span>
        <span><strong>{t("supply cabinet")}</strong></span>
        <button
          class="panel-collapse"
          aria-expanded={!cabinetCollapsed}
          aria-label={cabinetCollapsed ? t("open supply cabinet") : t("collapse supply cabinet")}
          title={cabinetCollapsed ? t("open supply cabinet") : t("collapse supply cabinet")}
          onclick={() => setPanelCollapsed("cabinet", !cabinetCollapsed)}
        >{cabinetCollapsed ? "›" : "‹"}</button>
      </div>
      {#if kidsSandboxBrief}
        <section class="kids-bench-brief" aria-label={t("experiment bench guide")}>
          <span>{kidsSandboxBrief.id}</span><strong>{t(kidsSandboxBrief.title)}</strong>
          <small>{t("ingredients")}: {kidsSandboxBrief.ingredients.map((value) => t(value.replaceAll("_", " "))).join(" · ")}</small>
          <small>{t("apparatus")}: {kidsSandboxBrief.apparatus.map((value) => t(value.replaceAll("_", " "))).join(" · ")}</small>
          {#if kidsSandboxBrief.boundary}<p>{t(kidsSandboxBrief.boundary)}</p>{/if}
          <div>
            <button onclick={() => { catalogScope = catalogScope === "mission" ? "all" : "mission"; }}>{catalogScope === "mission" ? t("show entire cabinet") : t("show experiment kit")}</button>
            <button onclick={() => { kidsSandboxBrief = null; catalogScope = "all"; }}>{t("dismiss guide")}</button>
          </div>
        </section>
      {/if}
      <Shelf
        catalog={session.catalog}
        cabinet={session.cabinet}
        items={session.shelf}
        register={session.register}
        target={session.selected}
        targetCapacityMl={glassFor(selectedVessel?.label ?? "beaker").capacity_ml}
        kit={session.lesson?.kit ?? (kidsSandboxBrief ? kidsShelfKeys(kidsSandboxBrief.ingredients) : null)}
        scope={catalogScope}
        mode={labMode}
        completed={session.completedMissions.size}
        stockUsed={session.storyStockUsed}
        bottles={shelfBottles}
        focusRequest={shelfFocusRequest}
        onadd={addReagent}
      >
        {#snippet cabinetActions()}
          <div class="cabinet-tabs" role="group" aria-label={t("supply cabinet")}>
            <button type="button" class="active" aria-current="true" onclick={() => setPanelCollapsed("cabinet", false)}>{t("reagents")}</button>
            <button type="button" onclick={() => (instrumentSurface.open = true)}>{t("equipment")}</button>
          </div>
        {/snippet}
        {#snippet cabinetFilter()}
          <label>
            {t("cabinet contents")}
            <select bind:value={catalogScope}>
              <option value="mission" disabled={!session.lesson}>{t("mission set")}</option>
              <option value="unlocked">{t("unlocked")}</option>
              <option value="all">{t("catalog all")}</option>
            </select>
          </label>
        {/snippet}
      </Shelf>
    </div>
  </nav>
  <div class="bench-pane">
    {#if apparatusOut === "transport"}
      <TransportBuilder
        vessels={session.scene?.vessels ?? []}
        busy={session.busy}
        onrun={(line) => void session.submit(line)}
        onclose={closeApparatus}
      />
    {/if}
    {#if session.register !== "lv1" && (session.lastEquation || session.lastIonic)}
      <!-- The molecular equation says which bottles were opened; the ionic
           one (GUI-092) says what happened. Both, stacked, because the
           lesson is the difference between them — and the second appears
           only when the engine derived one from the solved speciation. -->
      <p class="equation" aria-label={t("latest reaction equation")}>
        {#if session.lastEquation}
          <span class="molecular">
            <span class="molecular-tag">{t("reaction")}</span>
            {session.lastEquation}
          </span>
        {/if}
        {#if session.lastIonic}
          <span class="ionic">
            <span class="ionic-tag">{t("net ionic")}</span>
            {session.lastIonic.equation}
            {#if session.register === "lv3" && session.lastSpectators}
              <span class="spectators"
                >{t("spectator ions")}: {session.lastSpectators}</span
              >
            {/if}
          </span>
          <!-- GUI-092, second slice: the same reaction written out with the
               spectators on both sides and a line through them, so the
               cancellation is watched rather than asserted. It appears only
               where the engine solved and VERIFIED those coefficients —
               absent is a correct answer, and the net line above is then
               the whole of the honest claim. -->
          {#if session.register === "lv3" && session.lastComplete}
            <CompleteIonicLine
              complete={session.lastComplete}
              label={t("complete ionic")}
            />
          {/if}
        {/if}
      </p>
    {/if}
    <Bench
      scene={session.scene}
      room={roomStyle}
      register={session.register}
      selected={session.selected}
      onselect={(id) => vesselTapped(id)}
      starters={startersFor(session.shelf)}
      starterBusy={session.busy || !session.engineReady}
      onstarter={session.labMode === "story" ? undefined : (starter, choice) => void runStarter(starter, choice)}
      onlessons={() => (catalogOpen = true)}
      nextIdeas={ideasFor}
      pristine={session.commandLog.length === 0 && !session.lesson && !apparatusOut && !buretteOut}
      onmicroscope={transfer || mix ? undefined : (id, species) => {
        if (session.busy) return;
        readingsVessel = null;
        if (journalCollapsed) setPanelCollapsed("journal", false);
        pane = "notes";
        journalSectionsCollapsed.details = false;
        void session.inspect(id, species);
      }}

      effects={session.vesselEffects}
      titrationPlayback={session.titrationPlayback}
      {readingsVessel}
      onreadings={(vessel) => {
        readingsVessel = readingsVessel === vessel ? null : vessel;
        if (readingsVessel === null) return;
        session.closeInspector();
        journalSectionsCollapsed.details = false;
        setPanelCollapsed("journal", false);
        pane = "notes";
      }}
      transferFrom={transfer?.from ?? null}
      transferDraft={transfer}
      ontransferfraction={(fraction) => (transfer = transfer && { ...transfer, fraction })}
      ontransfercancel={() => (transfer = null)}
      deployedTool={buretteOut ? "burette" : apparatusSpec?.verb ?? null}
      deployedTarget={buretteOut ? buretteTarget : apparatusSpec ? apparatusTarget : null}
      apparatusWorking={apparatusRunsCommand(
        session.activeCommand,
        buretteOut ? "burette" : apparatusSpec?.verb,
        buretteOut ? buretteTarget : apparatusSpec ? apparatusTarget : null,
      )}
      apparatusValues={apparatusPreview}
      layout={benchLayout}
      onopenperiodic={() => (tableOpen = true)}
      onopensafety={() => (safetyOpen = true)}
      onopenutilities={() => (utilityStationOpen = true)}
      missionName={session.lesson ? t(missionTitle(session.lesson.lesson.name)) : null}
      missionDone={session.lesson
        ? (session.missionProgress?.done ?? completedCommandCount(session.lesson.lesson, session.lesson.cursor))
        : 0}
      missionTotal={session.lesson
        ? (session.missionProgress?.total ?? commandCount(session.lesson.lesson))
        : 0}
      missionEvidence={Boolean(session.missionOutcome)}
      onopenmission={session.lesson ? () => { missionJournalOpen = true; guideCompact = false; } : undefined}
      onopencabinet={() => (instrumentSurface.open = true)}
      onremove={(vessel) => (removeRequest = vessel)}
      onmove={saveBenchLayout}
      ondropspecies={(id, payload) => {
        const item = session.shelf.find((entry) => entry.key === payload.key) ?? payload;
        const vessel = session.scene?.vessels.find((entry) => entry.id === id);
        const capacityMl = glassFor(vessel?.label ?? "beaker").capacity_ml;
        void dispense(reagentDoseCommand(id, item, capacityMl, session.register));
      }}
    />
    {#if session.scene}
      <FoamComparison vessels={session.scene.vessels} />
      {#key journalGeneration}
        <FoamReadings vessels={session.scene.vessels} commands={session.commandLog} position={session.position} />
      {/key}
    {/if}
    {#if apparatusSpec}
      {#key `${apparatusSpec.verb}:${apparatusTarget}`}
        <ApparatusForm
          spec={apparatusSpec}
          vessel={apparatusTarget ?? session.selected}
          selectedVessel={session.selected}
          shelf={session.shelf}
          busy={session.busy}
          initialValues={apparatusInitialValues}
          onrun={(line) => void session.submit(line)}
          onpreview={(values) => (apparatusPreview = values)}
          onretarget={() => {
            apparatusTarget = session.selected;
          }}
          onclose={closeApparatus}
        />
      {/key}
    {/if}
    {#if buretteOut}
      <Burette
        vessel={buretteTarget ?? session.selected}
        selectedVessel={session.selected}
        shelf={session.shelf}
        busy={session.busy}
        running={titrating}
        onstart={(line) => void startTitration(line)}
        onretarget={() => (buretteTarget = session.selected)}
        onclose={() => {
          buretteOut = false;
          buretteTarget = null;
        }}
      />
    {/if}
    {#if selectedVessel && !apparatusOut && !buretteOut}
      <VesselActionDock
        vessel={selectedVessel.id}
        label={selectedVessel.label}
        boundary={selectedVessel.boundary}
        contents={[
          ...(selectedVessel.layers?.map((layer) => layer.name) ?? []),
          ...selectedVessel.solids.map((solid) => solid.name),
        ]}
        volumeMl={(selectedVessel.liquid?.volume_l ?? 0) * 1000}
        temperatureC={selectedVessel.temperature_k - 273.15}
        busy={session.busy}
        onaction={(line) => void session.submit(line)}
        onconfigure={(verb) => {
          deployApparatus(verb);
        }}
        onpour={() => (transfer = { verb: "decant", fraction: 0.5, from: selectedVessel!.id })}
        ondetails={() => {
          readingsVessel = null;
          journalSectionsCollapsed.details = false;
          void session.inspect(selectedVessel!.id);
          setPanelCollapsed("journal", false);
          pane = "notes";
        }}
        onmore={() => (instrumentSurface.open = true)}
      />
    {/if}
  </div>
  <aside class:collapsed={journalCollapsed}>
    {#if journalCollapsed}
      <button
        class="pane-rail"
        aria-expanded={false}
        aria-label={t("open lab journal")}
        title={t("open lab journal")}
        onclick={() => setPanelCollapsed("journal", false)}
      ><span aria-hidden="true">‹</span></button>
    {/if}
    <div class="pane-body">
      <!-- GUI-107: one row of chrome over the journal, not two. The pane
           heading carries the journal's own controls now — the view toggle
           and the note chevron used to sit in a second row inside the feed
           below it. -->
      {#key journalGeneration}
      <JournalHeader
        entryCount={session.feed.length}
        hiddenCommands={journalCommands}
        collapsed={journalCollapsed}
        canCompose={true}
        canExport={notebookHasContents}
        onreport={openLabReport}
        oncopy={() => copyDocumentText(journalText())}
        onsave={() => runBenchMenu("save-notebook")}
        onshare={() => runBenchMenu("share-notebook")}
        onprint={() => runBenchMenu("print")}
        bind:showTrace={journalTrace}
        bind:composing={journalComposing}
        oncollapse={() => setPanelCollapsed("journal", !journalCollapsed)}
      />
      {/key}
      {#snippet detailsSection()}
        {#if readingsScene && !session.inspector}
          <ReadingInset vessel={readingsScene} onclose={() => (readingsVessel = null)} />
        {:else if session.inspector}
          {@const detail = session.inspector}
          <Inspector
            vessel={session.inspector.vessel}
            wall={session.scene?.vessels.find(v => v.id === session.inspector?.vessel)}
            thermalHistory={session.thermalHistory}
            onsample={(...args) => session.sampleWait(...args)}
            lines={session.inspector.lines}
            particles={session.inspector.particles}
            particleLines={session.inspector.particleLines}
            microscope={detail.microscope}
            microscopeName={session.scene?.vessels.find((vessel) => vessel.id === detail.vessel)
              ?.solids.find((solid) => solid.species === detail.microscope)?.name}
            reaction={session.microscopeReaction}
            position={session.position}
            total={session.commandLog.length}
            onjump={(position) => void session.jumpTo(position)}
            boundary={session.scene?.vessels.find((v) => v.id === session.inspector?.vessel)
              ?.boundary ?? "open"}
            busy={session.busy}
            onparticles={() => void session.particles()}
            onclose={() => session.closeInspector()}
            onaction={(line) => void session.submit(line)}
          />
        {/if}
      {/snippet}
      {#snippet resultSection()}
        {#if session.latestResult}
          {@const report = session.latestResultProvenance}
          <LatestResultCard
            result={session.latestResult}
            onexpanded={(open) => (resultBodyOpen = open)}
            onclose={() => { session.latestResult = null; session.latestResultProvenance = null; }}
            onprovenance={report && !report.empty ? () => (journalProvenance = report) : undefined}
            onreplay={session.canReplayAnimation ? replayBenchAnimation : undefined}
          />
        {/if}
      {/snippet}
      {#snippet reportSection()}
        {#if labReportOpen}
          <LabReport work={labWork} observation={pinnedStep} onchange={(report) => saveLabWork({ ...labWork, report })}
            onclose={() => (labReportOpen = false)} />
        {/if}
      {/snippet}
      {#snippet entriesSection()}
        {#key journalGeneration}
        <Feed
          entries={session.feed}
          selectedVessel={session.selected}
          bind:showTrace={journalTrace}
          bind:composing={journalComposing}
          onaddnote={(text) => session.addUserNote(text)}
          oneditnote={(createdAt, text) => session.editUserNote(createdAt, text)}
          onremovenote={(createdAt) => session.removeUserNote(createdAt)}
          onprovenance={(report) => (journalProvenance = report)}
        />
        {/key}
      {/snippet}
      <div class="print-versions">
        {#if session.engineIdentity}<p>{t("engine {identity}", { identity: session.engineIdentity })}</p>{/if}
        {#if session.packVersions.length}<p>{t("Model pack versions")} · {session.packVersions.join(" / ")}</p>{/if}
      </div>
      <LabReportPrint work={labWork} />
      <JournalSections storage={appStorage} bind:collapsed={journalSectionsCollapsed} resultOpen={resultBodyOpen}
        details={session.inspector || readingsScene ? detailsSection : undefined}
        result={session.latestResult ? resultSection : undefined}
        report={labReportOpen ? reportSection : undefined}
        entries={entriesSection} />
    </div>
  </aside>
</main>
</div>

{#if consoleOpen}
  <CommandBar
    onsubmit={(line) => void session.submit(line)}
    busy={session.busy}
    onvalidate={(line) => session.parse(line)}
    completionSources={commandCompletions}
    onclose={() => setConsoleOpen(false)}
  />
{/if}

<nav class="tabs" aria-label={t("panes")}>
  {#each [["bench", "workspace"], ["shelf", "cabinet"], ["notes", "journal"]] as const as [key, label] (key)}
    <button
      aria-pressed={pane === key}
      class:active={pane === key}
      onclick={() => (pane = key as typeof pane)}
    >
      {t(label)}
    </button>
  {/each}
</nav>

{#if homeOpen}
  <WorldHome
    mode={labMode}
    profile={labProfile}
    missions={lessons.length}
    experiments={codexEntries.length + kidsExperiments.length}
    questions={capabilityPrompts.length}
    {persistenceNotice}
    canclone={labMode === "story" && appSaveRepository !== null}
    {sandboxHasBench}
    onclone={copyStoryBenchToSandbox}
    onenter={enterLab}
    onresearch={() => openResearchLibrary()}
    onrename={renameLab}
    onclose={() => (homeOpen = false)}
  />
{/if}

{#if session.missionDebrief}
  <MissionDebrief
    debrief={session.missionDebrief}
    unsaved={session.progressUnsaved}
    onretry={() => session.retryPendingWrite()}
    onclose={() => session.closeMissionDebrief()}
    onplace={(verb) => {
      session.closeMissionDebrief();
      pane = "bench";
      if (verb === "distil") transfer = { verb: "distil", fraction: 0.5, from: null };
      else {
        deployApparatus(verb);
      }
    }}
    onmap={() => {
      session.closeMissionDebrief();
      openResearchLibrary(true);
    }}
  />
{/if}

{#if helpOpen}
  <HelpDialog onclose={() => (helpOpen = false)} />
{/if}

{#if aboutOpen}
  <AboutDialog onclose={() => (aboutOpen = false)} />
{/if}

{#if toolboxOpen}
  <Toolbox {session} onclose={() => (toolboxOpen = false)} />
{/if}

<!-- GUI-101: the one cupboard. Every selection is handed to the handler the
     shelf pane's equipment tab already used, so this adds a way in, not a
     second way to reach the engine. -->
{#if instrumentSurface.open}
  <InstrumentCupboard
    target={session.selected}
    targetLabel={selectedVessel?.label ?? "beaker"}
    catalog={session.catalog}
    mode={labMode}
    scope={catalogScope}
    missionVerbs={missionEquipmentVerbs}
    {apparatusOut}
    {buretteOut}
    transferVerb={transfer?.verb ?? null}
    mixActive={mix !== null}
    busy={session.busy}
    onvessel={(kind) => void addVessel(kind)}
    onmeasure={(line) => {
      void session.submit(line);
      pane = "bench";
    }}
    onapparatus={toggleApparatus}
    ontransfer={(verb) => {
      transfer = transfer?.verb === verb ? null : { verb, fraction: 0.5, from: null };
      mix = null;
      pane = "bench";
    }}
    onmix={() => {
      mix = mix ? null : { fraction: 0.5, a: null, b: null };
      transfer = null;
      pane = "bench";
    }}
    onburette={toggleBurette}
    onclose={() => (instrumentSurface.open = false)}
  />
{/if}

<!-- GUI-095: practice generated from the catalogue's balanced equations and
     the session's own reactions, marked by the engine's null-space balance. -->
{#if drillOpen}
  <BalanceDrill {session} entries={codexEntries} onclose={() => (drillOpen = false)} />
{/if}


{#if mapOpen}
  <ConceptMap
    entries={codexEntries}
    {session}
    mode={labMode}
    kids={kidsExperiments}
    missions={lessons}
    onopenentry={(e) => {
      mapOpen = false;
      catalogInitial = e;
      catalogOpen = true;
    }}
    onopenkids={(id) => {
      mapOpen = false;
      kidsInitial = id;
      catalogOpen = true;
    }}
    onopenmission={(file) => {
      mapOpen = false;
      void startLesson(file);
    }}
    onclose={() => (mapOpen = false)}
  />
{/if}

{#if tableOpen}
  <PeriodicTable
    shelf={session.shelf}
    register={session.register}
    coverage={session.elementCoverage}
    {lessons}
    experiments={codexEntries}
    onchoose={(item) => {
      tableOpen = false;
      chooseShelfReagent(item.key);
    }}
    onlesson={(file) => {
      tableOpen = false;
      void startLesson(file);
    }}
    onexperiment={(id) => {
      // Closing first, before the lookup can fail: an id that missed used
      // to leave the table open and nothing else changed, so the press
      // looked ignored rather than unsuccessful.
      tableOpen = false;
      const entry = codexEntries.find((candidate) => candidate.id === id);
      if (!entry) return;
      catalogInitial = entry;
      catalogOpen = true;
    }}
    onclose={() => (tableOpen = false)}
  />
{/if}

{#if safetyOpen}
  <SafetyBoard onclose={() => (safetyOpen = false)} />
{/if}

<!-- GUI-052: which solver answered, on what data, within what bounds, and
     what it declined. Opened from the result card's header and from the
     overflow menu, so it is reachable whether or not a card is showing. -->
{#if provenanceOpen || journalProvenance}
  <ProvenanceDrawer
    report={journalProvenance ?? provenance}
    register={session.register}
    showFullDetails={journalProvenance !== null}
    onclose={() => { provenanceOpen = false; journalProvenance = null; }}
  />
{/if}

{#if roomOpen}
  <RoomPicker value={roomStyle} onchange={setRoom} onclose={() => (roomOpen = false)} />
{/if}

{#if utilityStationOpen}
  <UtilityStation
    vessel={session.selected}
    onwater={() => {
      const water = session.shelf.find((item) => item.formula === "H2O" && item.phase === "liquid");
      utilityStationOpen = false;
      if (water) chooseShelfReagent(water.key);
    }}
    onequipment={() => {
      utilityStationOpen = false;
      instrumentSurface.open = true;
    }}
    clearable={session.clearable && !session.busy}
    disposable={wasteDisposable && !session.busy}
    receipt={wasteReceipt}
    onwaste={() => {
      // The station has already asked, so this is the confirmed press.
      //
      // With something in the selected vessel it is the engine's own
      // `discard vN`: the condensed portions go to the bench's shared
      // waste container, weighed, logged, replayable and undoable like
      // every other command. The station stays open afterwards so the
      // container can say what it just took.
      //
      // With nothing in it the press keeps its older meaning — empty the
      // laboratory you are standing in, and no other.
      if (wasteAction.kind === "discard") {
        void session.submit(wasteAction.command);
        return;
      }
      utilityStationOpen = false;
      clearBench();
    }}
    onclose={() => (utilityStationOpen = false)}
  />
{/if}

{#if session.lessonGate}
  {@const gated = session.lessonGate}
  <BenchGateDialog
    title={t(missionTitle(gated.name))}
    occupied={gated.occupied}
    onclear={() => void session.resolveLessonGate("clear")}
    onkeep={() => void session.resolveLessonGate("keep")}
    oncancel={() => void session.resolveLessonGate(null)}
  />
{/if}

{#if removeVessel}
  {@const vessel = removeVessel}
  <!-- Every callback below takes the vessel id as an ARGUMENT, and none of
       them reads `vessel` after its first line. `vessel` is an `{@const}`,
       which in Svelte 5 is a DERIVED over `removeRequest`: clearing
       `removeRequest` and then reading `vessel.id` re-evaluates the derived
       against the state just cleared and reads `.id` off null. All three of
       these did exactly that, so removing a vessel, pouring it out and
       opening the waste station each died mid-handler — after the line that
       had already dismissed the dialog, which is why the reader saw a
       button that did nothing. -->
  <RemoveVesselDialog
    {vessel}
    vesselCount={session.scene?.vessels.length ?? 0}
    onconfirm={(vesselId) => {
      removeRequest = null;
      void session.submit(`remove v${vesselId + 1}`);
    }}
    ontransfer={(session.scene?.vessels.length ?? 0) > 1 && vessel.liquid
      ? (vesselId) => {
          removeRequest = null;
          transfer = { verb: "decant", fraction: 1, from: vesselId };
        }
      : undefined}
    onopenwaste={(vesselId) => {
      // The signpost has to arrive at the station pointed at THIS vessel:
      // the station acts on the selection, and sending a reader there with
      // some other vessel selected would offer to empty the wrong one.
      removeRequest = null;
      session.selected = vesselId;
      utilityStationOpen = true;
    }}
    onclose={() => (removeRequest = null)}
  />
{/if}

<style>
  .tool {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
    font: inherit;
    font-size: 0.8rem;
    padding: 0.3rem 0.7rem;
    cursor: pointer;
    min-height: 36px;
  }
  .tool:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .transfer-banner,
  .update-banner {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    padding: 0.4rem 1rem;
    border-bottom: 1px solid var(--warn);
    background: var(--panel);
    font-size: 0.85rem;
  }
  .transfer-banner button,
  .update-banner button {
    background: var(--panel-raised);
    border: 1px solid var(--edge);
    border-radius: 999px;
    color: var(--ink);
    font: inherit;
    font-size: 0.76rem;
    padding: 0.15rem 0.55rem;
    cursor: pointer;
    min-height: 30px;
  }
  .transfer-banner button.on {
    border-color: var(--hot);
  }
  .transfer-banner .cancel,
  .update-banner .cancel {
    margin-left: auto;
    color: var(--dim);
  }
  .status {
    margin-left: auto;
    font-size: 0.8rem;
    color: var(--warn);
  }
  .status.live {
    color: var(--good);
  }
  .console-link {
    color: var(--cool);
    font-size: 0.8rem;
    text-decoration: none;
  }
  .console-link:hover {
    text-decoration: underline;
  }
  .work-area {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    min-height: 0;
    reading-flow: flex-visual;
  }
  .work-area[data-guide="left"],
  .work-area[data-guide="right"] { flex-direction: row; }
  .work-area[data-guide="bottom"] > main,
  .work-area[data-guide="right"] > main { order: -1; }
  .print-versions { display: none; }
  @media print {
    .print-versions { display: block; overflow-wrap: anywhere; font-size: 9pt; }
    .work-area { display: block; }
  }
  main {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
  .shelf-pane {
    width: min(17rem, 26vw);
    border-right: 1px solid var(--edge);
    background: var(--panel);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .pane-body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .pane-body > :global(.shelf) {
    flex: 1;
  }
  aside {
    width: min(24rem, 34vw);
    border-left: 1px solid var(--edge);
    background: var(--panel);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .bench-pane {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .equation {
    margin: 0;
    padding: 0.45rem 1rem;
    border-bottom: 1px solid var(--edge);
    font-size: 0.95rem;
    text-align: center;
    color: var(--ink);
    background: var(--panel);
    overflow-x: auto;
    white-space: nowrap;
  }
  .equation .molecular,
  .equation .ionic {
    display: block;
  }
  /* Quieter than the molecular line above it: it is the same reaction,
     said more precisely, not a second reaction. */
  .equation .ionic {
    margin-top: 0.2rem;
    font-size: 0.85em;
    color: var(--ink-muted);
  }
  /* The molecular line is a claim about a named thing too, and read
     without a label beside the tagged ionic line under it, its leading
     punctuation looked like a title that had gone missing. */
  .equation .molecular-tag,
  .equation .ionic-tag {
    margin-right: 0.45rem;
    font-size: 0.78em;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    opacity: 0.75;
  }
  .equation .molecular-tag {
    color: var(--ink-muted);
  }
  .equation .spectators {
    margin-left: 0.7rem;
    font-size: 0.92em;
    opacity: 0.8;
  }
  .bench-pane > :global(.bench) {
    flex: 1;
  }
  /* GUI-122, the other half of the ruling: the stage is the LAST thing to
     scroll out of view, not the first.

     Three rules, and together they are arithmetic rather than hope.

     One: the ORDER. The two pieces of chrome sit at the two ends of this
     column with the stage between them, so a reader scrolling down loses
     the equation block and gains the dock, and passes over the stage
     either way.

     Two: `flex: none` on both ends — GUI-121's `.tally` lesson said
     again, that the ends of a column must not be the items that give way.
     What gives way is the stage, down to its own 384 px floor, and after
     that the pane scrolls.

     Three: neither end may fill the pane. Capped at two thirds of the
     pane and scrolling inside that cap, so at either end of the scroll
     the stage keeps at least a third of the pane on screen. The cap is
     deliberately generous: measured at 200% text zoom the dock is 207 px
     of a 371 px pane, well under it, so this changes nothing a reader can
     see today and exists to stop a pathologically tall equation or dock
     from ever becoming the thing that pins the stage out of view.

     It is a percentage of the PANE and not of the viewport, because the
     pane is what a reader is scrolling; and it is not in rem, because it
     is a layout budget — how much counter may be covered by chrome — and
     must not double when the type does. */
  .bench-pane > .equation,
  .bench-pane > :global(.dock) {
    flex: none;
    max-height: 66%;
    overflow-y: auto;
  }
  /* The tab bar exists only on narrow screens. */
  .tabs {
    display: none;
  }
  /* GUI-070/071: bench-first shell. Kept after the legacy declarations so
     the migration remains reviewable while every child component retains its
     semantic token aliases. */
  .topbar {
    --toolbar-control-height: 40px;
    /* Every row of chrome is a row the bench does not get. The tagline
       moved to the brand's title, which took the header from two lines of
       type to one and 68 px to 52. */
    min-height: 52px;
    display: flex;
    /* At 200% text size the rail may need a second line. Keeping this rigid
       forced the utility controls beyond the viewport even though the bench
       below already knows how to shrink. At ordinary sizes it still fits on
       one line; wrapping is only the pressure-release path. */
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
    padding: 0.4rem 0.85rem;
    border-bottom: 1px solid color-mix(in srgb, var(--edge) 82%, transparent);
    background: color-mix(in srgb, var(--surface) 94%, transparent);
    box-shadow: 0 8px 26px var(--shadow);
    z-index: 20;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
    padding: 0;
    border: 0;
    color: var(--ink);
    background: transparent;
    font: inherit;
    cursor: pointer;
    text-align: left;
  }
  .brand:hover .brand-mark { transform: translateY(-1px); box-shadow: 0 7px 16px var(--shadow); }
  .brand-mark {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    flex: none;
    color: var(--primary);
    border-radius: 13px;
    background: color-mix(in srgb, var(--primary) 12%, var(--surface));
  }
  .brand-mark svg {
    width: 27px;
    height: 27px;
  }
  .brand-mark path,
  .brand-mark circle {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .brand-mark .brand-liquid {
    fill: color-mix(in srgb, var(--instrument) 32%, transparent);
    stroke: var(--instrument);
  }
  .brand-copy {
    display: flex;
    flex-direction: column;
    line-height: 1.15;
  }
  .brand-copy strong {
    font-size: 1rem;
    letter-spacing: 0.01em;
  }
  /* The tagline is the brand's own second line — a label-only row in the
     one strip that has to stay short. It survives as the button's title
     and on the world map, where there is room to read it. */
  .brand-copy small {
    display: none;
  }
  .mode-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    min-height: var(--toolbar-control-height);
    padding: 0.35rem 0.45rem 0.35rem 0.55rem;
    border: 1px solid color-mix(in srgb, var(--discovery) 38%, var(--edge));
    border-radius: 999px;
    color: var(--discovery);
    background: color-mix(in srgb, var(--discovery) 9%, var(--surface));
    font-size: 0.75rem;
    font-weight: 700;
    cursor: pointer;
    text-align: left;
  }
  .mode-pill:hover {
    border-color: var(--discovery);
    transform: translateY(-1px);
    box-shadow: 0 7px 18px color-mix(in srgb, var(--discovery) 18%, transparent);
  }
  .mode-pill.mission-active {
    color: var(--surface);
    border-color: var(--discovery);
    background: linear-gradient(135deg, var(--discovery), color-mix(in srgb, var(--discovery) 65%, var(--primary)));
  }
  .mode-signal {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: color-mix(in srgb, currentColor 12%, transparent);
    font-size: 0.95rem;
  }
  .mode-copy {
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.08;
  }
  .mode-copy small {
    opacity: 0.74;
    font-size: 0.56rem;
    font-weight: 750;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .mode-copy strong {
    max-width: 12rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.73rem;
  }
  .mode-arrow {
    margin-left: 0.15rem;
    opacity: 0.72;
  }
  .top-controls {
    margin-left: auto;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 0.45rem;
    min-width: 0;
    font-size: 0.78rem;
  }
  .top-controls > :global(.dial),
  .top-controls > :global(.locale) {
    position: relative;
    display: inline-flex;
  }
  .top-controls :global(.dial select),
  .top-controls :global(.locale select) {
    appearance: none;
    block-size: var(--toolbar-control-height);
    padding-inline: 0.55rem 1.5rem;
    border-radius: var(--radius-sm);
  }
  .top-controls > :global(.dial)::after,
  .top-controls > :global(.locale)::after {
    content: "";
    position: absolute;
    inset-inline-end: 0.6rem;
    top: 50%;
    width: 0.35rem;
    height: 0.35rem;
    border: solid var(--dim);
    border-width: 0 1.5px 1.5px 0;
    transform: translateY(-70%) rotate(45deg);
    pointer-events: none;
  }
  .tool {
    background: var(--surface-raised);
    border-radius: var(--radius-sm);
    min-height: 40px;
    padding: 0.45rem 0.7rem;
  }
  .tool:hover:not(:disabled) {
    border-color: var(--primary);
    background: color-mix(in srgb, var(--primary) 8%, var(--surface-raised));
  }
  .danger-tool:hover:not(:disabled) {
    color: var(--danger);
    border-color: var(--danger);
  }
  .console-toggle.active {
    color: var(--primary);
    border-color: var(--primary);
    background: color-mix(in srgb, var(--primary) 10%, var(--surface-raised));
  }
  .mission-tool {
    color: var(--discovery);
    border-color: color-mix(in srgb, var(--discovery) 35%, var(--edge));
  }
  .clear-toggle,
  .clear-confirm button {
    min-height: var(--toolbar-control-height);
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.4rem 0.7rem;
    border: 1px solid var(--edge);
    border-radius: var(--radius-sm);
    color: var(--ink);
    background: var(--surface-raised);
    font: inherit;
    font-weight: 650;
    cursor: pointer;
  }
  .clear-toggle:hover:not(:disabled) {
    color: var(--danger);
    border-color: var(--danger);
  }
  .clear-toggle:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .clear-confirm {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }
  .clear-confirm .clear-yes {
    color: var(--on-accent);
    border-color: var(--danger);
    background: var(--danger);
  }
  .utility-toggle {
    min-height: var(--toolbar-control-height);
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.4rem 0.7rem;
    border: 1px solid var(--edge);
    border-radius: var(--radius-sm);
    color: var(--ink);
    background: var(--surface-raised);
    cursor: pointer;
    font: inherit;
    font-weight: 650;
  }
  .utility-toggle.file-toggle { min-width: max-content; padding-inline: 0.55rem; }
  .document-error { grid-column: 1 / -1; margin: 0; color: var(--danger); }
  .replace-document { max-width: min(24rem, 90vw); color: var(--ink); background: var(--panel); border: 1px solid var(--edge); border-radius: .6rem; }
  .replace-document::backdrop { background: rgb(10 18 26 / 60%); }
  .replace-document h2 { font-size: 1.1rem; margin: 0 0 1rem; }
  .replace-document footer { display: flex; justify-content: flex-end; gap: .5rem; }
  .utility-toggle:hover,
  .utility-toggle[aria-expanded="true"] {
    border-color: var(--primary);
    color: var(--primary);
  }
  .utility-drawer {
    position: fixed;
    top: calc(env(safe-area-inset-top) + 58px);
    right: calc(env(safe-area-inset-right) + 1rem);
    width: min(44rem, calc(100vw - 2rem));
    max-height: calc(100dvh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 72px);
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.75rem;
    padding: 0.85rem;
    z-index: 40;
    border: 1px solid var(--edge);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--surface) 97%, transparent);
    box-shadow: 0 18px 55px var(--shadow-strong);
  }
  .menu-about {
    grid-column: 1 / -1;
    justify-self: end;
  }
  .utility-group {
    display: flex;
    align-content: flex-start;
    flex-wrap: wrap;
    gap: 0.4rem;
    padding: 0.75rem;
    border-radius: var(--radius-md);
    background: var(--surface-raised);
  }
  .utility-group > strong {
    flex-basis: 100%;
    margin-bottom: 0.15rem;
    color: var(--dim);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .utility-group > .timeline-slot {
    flex-basis: 100%;
  }
  /* Was a label on its own row above three buttons; the label now sits
     in the row it names. It is laid out exactly like `.utility-locale`
     beside it — same caption size and colour, same top spacing, no
     divider of its own — so the two settings read as one block. */
  .theme-choice {
    flex-basis: 100%;
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding-top: 0.5rem;
    color: var(--dim);
    font-size: 0.7rem;
  }
  /* The quest picker had no rules of its own at all. It inherited `font:
     inherit` from app.css and nothing else, so it drew as a raw OS control
     on a themed panel — light grey on dark, a head shorter than every
     button beside it. Worse, a `<select>` is as wide as its widest option
     and `lv3` quest titles run past a hundred characters: as a flex item
     with the default `min-width: auto` it refused to shrink, escaped its
     `minmax(0, 1fr)` drawer track, and spilled over the drawer's own
     rounded edge. Its own row, and a width it cannot exceed. */
  .quest-picker {
    flex-basis: 100%;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-top: 0.15rem;
  }
  .quest-picker > span {
    flex: none;
    color: var(--dim);
    font-size: 0.68rem;
  }
  .quest-picker select {
    min-width: 0;
    /* `flex: 1` alone would still be floored by the intrinsic width of the
       longest option; `min-width: 0` is what lets the track win. A native
       select truncates its own display text once it cannot grow, so no
       `text-overflow` is needed — and no `appearance: none` either, since
       there is no house chevron to put back in place of the OS one. */
    flex: 1;
    min-height: 40px;
    padding: 0.25rem 0.4rem;
    border: 1px solid var(--edge);
    border-radius: var(--radius-sm);
    color: var(--ink);
    background: var(--surface-raised);
    font: inherit;
    font-size: 0.78rem;
    font-weight: 650;
    cursor: pointer;
  }
  .quest-picker select:hover { border-color: var(--primary); }
  .utility-locale {
    flex-basis: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding-top: 0.5rem;
    color: var(--dim);
    font-size: 0.7rem;
  }
  .theme-choice > span {
    flex: none;
    margin-right: auto;
  }
  /* Same height, radius and type as the drawer's other controls
     (`.tool`, the locale and quest selects): 40px, --radius-sm. */
  .theme-button {
    min-width: 4.5rem;
    min-height: 40px;
    padding: 0.25rem 0.6rem;
    border: 1px solid var(--edge);
    border-radius: var(--radius-sm);
    color: var(--dim);
    background: var(--surface-raised);
    cursor: pointer;
    font: inherit;
    font-size: 0.78rem;
  }
  .theme-button:hover:not(.active) {
    border-color: var(--primary);
  }
  .theme-button.active {
    border-color: var(--primary);
    color: var(--primary);
    box-shadow: inset 0 -2px 0 var(--primary);
  }
  .status {
    margin-left: 0;
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    white-space: nowrap;
  }
  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    box-shadow: 0 0 0 3px color-mix(in srgb, currentColor 14%, transparent);
  }
  .console-link {
    align-self: center;
    color: var(--primary);
    padding: 0.4rem;
  }
  main {
    position: relative;
    gap: 0.75rem;
    padding: 0.75rem;
  }
  /* GUI-122's third instance, and the same answer. The cabinet already
     has a scroller, but it is on the LIST, and `p.tally` is the list's
     sibling: at 200% text zoom the rails and the search field above it
     are taller than the pane on their own, so the count was pushed under
     this `overflow: hidden` with nothing to scroll to reach it. The pane
     itself becomes the fallback scroller — it engages only when the
     cabinet's fixed chrome alone no longer fits, which at 100% it never
     does. Sideways stays clipped, as the rails scroll themselves. */
  .shelf-pane {
    width: min(15rem, 20vw);
    border: 1px solid var(--edge);
    border-radius: var(--radius-lg);
    background: var(--surface);
    overflow: hidden auto;
    overscroll-behavior-y: contain;
    box-shadow: 0 8px 28px var(--shadow);
  }
  aside {
    width: min(18rem, 23vw);
    border: 1px solid var(--edge);
    border-radius: var(--radius-lg);
    background: var(--surface);
    overflow: hidden;
    box-shadow: 0 8px 28px var(--shadow);
  }
  /* GUI-122 — the pane scrolls. At 200% text zoom this pane's column of
     children is about 120 px taller than the pane itself, and with
     `overflow: hidden` that 120 px sat under no scroller at all: the
     selected vessel's name, its volume and temperature, and the
     "measurement tools" and "equipment cabinet" buttons were not below a
     fold, they were gone. A scroller is one gesture; a clip is nothing.

     The cost, accepted by the ruling: a scrollbar this pane does not have
     at 100%, and a stage no longer GUARANTEED wholly on screen. What is
     not accepted is losing the beaker while the chrome stays put, so the
     stage is made the last thing to leave rather than the first — see
     `.equation` and `.dock` below. `hidden auto`: sideways is still
     clipped, because the work surface has its own horizontal scroller and
     a second one around it would be two answers to one gesture.

     `overscroll-behavior-y: contain` because `.bench` scrolls inside
     this: reaching the end of the stage must not start scrolling the
     pane out from under the hand that is dragging a vessel. */
  .bench-pane {
    overflow: hidden auto;
    overscroll-behavior-y: contain;
    border: 1px solid var(--edge);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 10px 32px var(--shadow);
  }
  /* One line. The second was a restatement — "choose what goes on the
     bench" under a cabinet full of bottles, and "observations and
     evidence" under a journal of observations — and it cost 18 px of
     stage on both sides of every session. */
  .pane-heading {
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.4rem 0.6rem;
    border-bottom: 1px solid var(--edge);
  }
  .pane-heading > span:nth-child(2) {
    min-width: 0;
    display: flex;
    flex: 1;
    flex-direction: column;
    line-height: 1.2;
  }
  .pane-heading strong {
    font-size: 0.86rem;
  }
  .pane-icon {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 10px;
    color: var(--primary);
    background: color-mix(in srgb, var(--primary) 11%, var(--surface-raised));
    font-size: 0.95rem;
    font-weight: 800;
  }
  .panel-collapse {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    flex: none;
    padding: 0;
    border: 1px solid var(--edge);
    border-radius: 9px;
    color: var(--dim);
    background: var(--surface-raised);
    font: inherit;
    font-size: 1rem;
    cursor: pointer;
  }
  .panel-collapse:hover { color: var(--primary); border-color: var(--primary); }
  .cabinet-tabs {
    display: flex;
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--surface);
  }
  .cabinet-tabs button {
    min-height: 34px;
    padding: 0.18rem 0.42rem;
    border: 0;
    color: var(--dim);
    background: transparent;
    font: inherit;
    font-size: 0.74rem;
    font-weight: 700;
    line-height: 1.15;
    cursor: pointer;
  }
  .cabinet-tabs button { flex: 0 1 auto; min-width: 0; overflow-wrap: anywhere; white-space: normal; }
  .cabinet-tabs button.active {
    color: var(--primary);
    background: color-mix(in srgb, var(--primary) 10%, var(--surface-raised));
  }
  .kids-bench-brief {
    display: grid;
    gap: .35rem;
    margin: .65rem;
    padding: .7rem;
    border: 1px solid color-mix(in srgb, var(--primary) 35%, var(--border));
    border-radius: .65rem;
    background: color-mix(in srgb, var(--primary) 7%, var(--surface-raised));
  }
  .kids-bench-brief > span { color: var(--primary); font: 700 .7rem/1 var(--mono); }
  .kids-bench-brief small { line-height: 1.35; }
  .kids-bench-brief p { margin: .15rem 0; font-size: .78rem; line-height: 1.4; }
  .kids-bench-brief div { display: flex; flex-wrap: wrap; gap: .35rem; }
  .kids-bench-brief button { padding: .35rem .55rem; }
  .equation {
    background: var(--surface);
  }

  /* The chevron exists only where a panel can be collapsed out of the
     layout; the phone gives each pane the whole screen by tab instead. */
  .pane-rail {
    display: none;
  }

  @media (min-width: 981px) {
    .shelf-pane,
    aside { transition: width 180ms ease, box-shadow 180ms ease; }
    /* Collapsed, the lane is nothing but a lane-width strip holding one
       floating chevron: no frame, no fill, no shadow, so the button reads
       as sitting on the stage rather than as a panel squeezed thin. */
    .shelf-pane.collapsed,
    aside.collapsed {
      width: 28px;
      align-items: center;
      justify-content: center;
      overflow: visible;
      border: 0;
      box-shadow: none;
      background: none;
    }
    /* The panel is not hidden behind a hover — it is out of the layout
       entirely. `display: none` is deliberate over `visibility` so that
       nothing inside it is focusable, measurable, or read aloud while the
       lane is closed; the only way back is the chevron. */
    .shelf-pane.collapsed .pane-body,
    aside.collapsed .pane-body {
      display: none;
    }
    .pane-rail {
      display: grid;
      place-items: center;
      width: 28px;
      height: 44px;
      flex: none;
      padding: 0;
      border: 1px solid var(--edge);
      border-radius: 9px;
      color: var(--dim);
      background: var(--surface-raised);
      box-shadow: 0 6px 18px var(--shadow);
      font: inherit;
      font-size: 1rem;
      cursor: pointer;
    }
    .pane-rail:hover { color: var(--primary); border-color: var(--primary); }
    .pane-rail:focus-visible {
      color: var(--primary);
      outline: 2px solid var(--primary);
      outline-offset: 2px;
    }
  }

  @media (max-width: 980px) {
    main[data-pane="bench"] .shelf-pane,
    main[data-pane="bench"] aside,
    main[data-pane="shelf"] .bench-pane,
    main[data-pane="shelf"] aside,
    main[data-pane="notes"] .bench-pane,
    main[data-pane="notes"] .shelf-pane {
      display: none;
    }
    main {
      padding: 0.5rem;
    }
    .shelf-pane,
    aside {
      width: auto;
      flex: 1;
      border: 1px solid var(--edge);
      border-radius: var(--radius-md);
    }
    /* A tab already gives each pane the whole screen here, so the rail and
       the collapse chevron are both controls that cannot do anything —
       and the collapsed state a desktop left behind is simply ignored. */
    .panel-collapse {
      display: none;
    }
    .tabs {
      display: flex;
      border-top: 1px solid var(--edge);
      background: var(--surface);
    }
    .tabs button {
      flex: 1;
      min-height: 48px;
      border: 0;
      color: var(--dim);
      background: transparent;
      cursor: pointer;
      font-size: 0.82rem;
      font-weight: 650;
    }
    .tabs button.active {
      color: var(--primary);
      box-shadow: inset 0 3px 0 var(--primary);
      background: color-mix(in srgb, var(--primary) 7%, transparent);
    }
  }
  @media (max-width: 760px) {
    .topbar {
      min-height: 48px;
      gap: 0.35rem;
      padding: 0.3rem 0.5rem;
    }
    .brand {
      min-width: 0;
    }
    .brand-mark {
      width: 32px;
      height: 32px;
      border-radius: 10px;
    }
    .mode-pill {
      display: none;
    }
    .top-controls {
      gap: 0.35rem;
    }
    .status {
      display: none;
    }
    .top-controls > :global(.locale) {
      display: none;
    }
    .utility-toggle {
      width: 40px;
      justify-content: center;
      padding: 0;
    }
    /* Same rule the ••• follows: the icon survives, the word does not. */
    .clear-label {
      display: none;
    }
    .clear-toggle {
      width: 40px;
      justify-content: center;
      padding: 0;
    }
    .utility-drawer {
      top: calc(env(safe-area-inset-top) + 54px);
      left: calc(env(safe-area-inset-left) + 0.5rem);
      right: calc(env(safe-area-inset-right) + 0.5rem);
      width: auto;
      max-height: calc(100dvh - 8rem);
      grid-template-columns: 1fr;
      overflow-y: auto;
      border-radius: var(--radius-md);
    }
    .top-controls :global(.dial select) {
      max-width: 6.5rem;
    }
  }
  @media (max-width: 430px) {
    .brand-copy {
      display: none;
    }
    .top-controls {
      margin-left: 0;
      flex: 1;
    }
    .top-controls :global(.locale) {
      margin-left: auto;
    }
  }
</style>
