import { deriveShelfRoles } from "./reagentRoles";
import { describe, expect, it, vi } from "vitest";
import { EngineError, type EngineHost, type Scene, type ScriptResult } from "./host/EngineHost";
import { REGISTERS, Session, type StorageLike } from "./session.svelte";
import { EFFECT_WINDOW_MS, effectWindowMs } from "./magnitudes";

class FakeStorage implements StorageLike {
  map = new Map<string, string>();
  getItem(k: string) {
    return this.map.get(k) ?? null;
  }
  setItem(k: string, v: string) {
    this.map.set(k, v);
  }
  removeItem(k: string) {
    this.map.delete(k);
  }
}

/** An engine that records calls and plays a deterministic bench. */
class FakeHost implements EngineHost {
  calls: string[] = [];
  private sceneCounter = 0;

  private nextScene(): Scene {
    this.sceneCounter += 1;
    return { scene: 1, vessels: [] };
  }

  async hello() {
    this.calls.push("hello");
    return { protocol: 1, can_solve: true };
  }
  async step() {
    this.calls.push("step");
    return { events: [], rendered: [] };
  }
  async grammar(): Promise<{ verb: string; example: string; options?: string[] }[]> {
    this.calls.push("grammar");
    return [];
  }
  async relations() {
    return [];
  }
  /** Set to true to model an engine predating snapshots. */
  noSnapshots = false;
  async questStart(): Promise<void> {
    this.calls.push("quest_start");
  }
  async questStop(): Promise<void> {
    this.calls.push("quest_stop");
  }
  async questAnswer(): Promise<import("./host/EngineHost").QuestAnswerResult> {
    return { outputs: [] };
  }
  async loadPack() {
    return { added: 0, skipped: 0, loaded_total: 0 };
  }
  async snapshot(): Promise<string> {
    if (this.noSnapshots) throw new Error("no snapshot support");
    this.calls.push("snapshot");
    return `snap@${this.calls.filter((c) => c === "snapshot").length}`;
  }
  async restore(snapshot: string): Promise<void> {
    this.calls.push(`restore:${snapshot}`);
  }
  async calc() {
    return { ok: false as const, error: "not in the fake" };
  }
  async balanceExercise(equation: string) {
    this.calls.push(`balance_exercise:${equation}`);
    return { ok: false as const, error: "not in the fake" };
  }
  async balanceMark(equation: string, answer: number[]) {
    this.calls.push(`balance_mark:${equation}:${answer.join(",")}`);
    return { ok: false as const, error: "not in the fake" };
  }
  async balanceReveal(equation: string) {
    this.calls.push(`balance_reveal:${equation}`);
    return { ok: false as const, error: "not in the fake" };
  }
  async parse(line: string) {
    this.calls.push(`parse:${line}`);
    if (line.startsWith("boom")) return { ok: false, error: "no such verb" };
    const words = line.trim().split(/\s+/);
    // Match the engine's typed parse contract; aliases are resolved in core.
    const key = words[2] === "H2O" ? "water" : words[2];
    const operator = words[0] === "add" ? { op: "add", species: key }
      : words[0] === "titrate" ? { op: "titrate", titrant: key } : null;
    return { ok: true, operator };
  }
  async parseLegacy(line: string): Promise<{ ok: boolean; canonical?: string; operator?: unknown; error?: string }> {
    return { ok: true, canonical: line };
  }
  async runScript(script: string): Promise<ScriptResult> {
    this.calls.push(`run:${script}`);
    return {
      steps: script.split("\n").map((line) => ({
        operator: {},
        events: /^add\s/.test(line) ? [{ event: "added" }]
          : /^titrate\s/.test(line) ? [{ event: "titrated", vessel: 0,
            titrant: line.split(/\s+/)[2], concentration: 0.1, steps: 1,
            total_volume: 0.001, final_ph: 7, curve: [[1, 7]] }] : [],
        rendered: [`did: ${line}`],
      })),
      scene: this.nextScene(),
    };
  }
  async setRegister(level: string) {
    this.calls.push(`register:${level}`);
  }
  async setAnnounceRouting(on: boolean) {
    this.calls.push(`routing:${on}`);
  }
  async setLocale(code: string) {
    // Recorded, so a test can assert the session tells the ENGINE which
    // language to render in — separately from the interface's own locale,
    // because the engine composes prose the shell never sees.
    this.calls.push(`locale:${code}`);
  }
  async scene() {
    this.calls.push("scene");
    return this.nextScene();
  }
  async state() {
    return {};
  }
  async species() {
    this.calls.push("species");
    return [{ key: "NaCl", name: "sodium chloride", formula: "NaCl", phase: "solid" }];
  }
  async elementCoverage() {
    return { schema: 1, elements: Array.from({ length: 118 }, (_, index) => ({
      symbol: `E${index + 1}`,
      capability: "identity_only",
      examples: [],
      routes: [],
    })) };
  }
  async inspect(vessel: number) {
    this.calls.push(`inspect:${vessel}`);
    return { rendered: [`vessel ${vessel} detail`] };
  }
  async particles(vessel: number) {
    this.calls.push(`particles:${vessel}`);
    return { rendered: ["oOo"] };
  }
  /**
   * Stands in for `kerotakis_core::catalog`. It has to actually answer:
   * since WORLD-003 the ENGINE owns availability, so a fake that returns
   * nothing is a fake engine with no rules, and the client obeying it is
   * correct behaviour rather than a bypass. The rules themselves are tested
   * in Rust; what is tested here is that the client obeys them.
   */
  async catalog(request: {
    mode?: string;
    completed?: number;
    awarded?: string[];
    mission_kit?: string[];
  }) {
    const mode = (request.mode ?? "story") as "story" | "sandbox";
    const completed = request.completed ?? 0;
    const kit = request.mission_kit ?? [];
    const awarded = request.awarded ?? [];
    const tiers: Record<string, number> = { water: 0, NaCl: 0, HCl: 3, filter: 0, distil: 4, drain: 1 };
    const items = Object.entries(tiers).map(([id, minimum_completed]) => {
      const earned = completed >= minimum_completed;
      const isAwarded = awarded.includes(id);
      const loaned = mode === "story" && kit.includes(id);
      const reason = mode === "sandbox"
        ? { reason: "sandbox" as const }
        : earned
          ? { reason: "earned" as const, minimum_completed }
          : isAwarded
            ? { reason: "awarded" as const }
            : loaned
              ? { reason: "loaned" as const }
              : { reason: "locked" as const, minimum_completed };
      return {
        id,
        kind: "reagent" as const,
        minimum_completed,
        available: mode === "sandbox" || earned || isAwarded || loaned,
        reason,
      };
    });
    return { mode, completed, items, packs: [] };
  }
  async reset() {
    this.calls.push("reset");
  }
  dispose() {}
}

describe("Session", () => {
  it("persists learner-authored journal notes independently of chemistry commands", async () => {
    const storage = new FakeStorage();
    const first = new Session(new FakeHost(), storage);
    first.addUserNote("  A slow white precipitate.  ");

    const second = new Session(new FakeHost(), storage);
    await second.connect();
    expect(second.feed).toEqual(expect.arrayContaining([
      expect.objectContaining({ kind: "user-note", text: "A slow white precipitate." }),
    ]));
  });

  it("edits and removes learner notes without touching chemistry history", async () => {
    const storage = new FakeStorage();
    const session = new Session(new FakeHost(), storage);
    session.addUserNote("first wording");
    const createdAt = session.feed.find((entry) => entry.kind === "user-note")?.createdAt;
    expect(createdAt).toBeTruthy();

    session.editUserNote(createdAt!, "better wording");
    expect(session.feed).toContainEqual(expect.objectContaining({ kind: "user-note", text: "better wording", createdAt }));
    expect(session.commandLog).toEqual([]);

    session.removeUserNote(createdAt!);
    expect(session.feed.some((entry) => entry.kind === "user-note")).toBe(false);
    const restored = new Session(new FakeHost(), storage);
    await restored.connect();
    expect(restored.feed.some((entry) => entry.kind === "user-note")).toBe(false);
  });

  it("tells the engine the register the dial opens on, before anything is run", async () => {
    // The engine's own default is lv2. Without this a first visit reads lv2
    // prose under a header that says lv1.
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage());
    await s.connect();
    await s.submit("add v1 water 80mL");
    expect(s.register).toBe("lv1");
    const told = host.calls.indexOf("register:lv1");
    expect(told).toBeGreaterThanOrEqual(0);
    expect(told).toBeLessThan(host.calls.findIndex((call) => call.startsWith("run:")));
    // It is not the reader's doing, so the journal does not report it.
    expect(s.feed.some((entry) => entry.text.includes("speaking at"))).toBe(false);
  });

  it("keeps the first pour behind a delayed restore and preserves notes written during startup", async () => {
    const host = new FakeHost();
    const storage = new FakeStorage();
    const log = ["new flask", "add v2 water 180mL"];
    const saved = JSON.stringify({ log, position: 2, register: "lv1", snapshot: "full flask" });
    storage.setItem("kero.session.v1", saved);
    let resume!: () => void, started!: () => void;
    const gate = new Promise<void>(resolve => { resume = resolve; });
    const waiting = new Promise<void>(resolve => { started = resolve; });
    const restore = host.restore.bind(host);
    host.restore = async snapshot => {
      started();
      await gate;
      await restore(snapshot);
    };
    const session = new Session(host, storage);
    const connected = session.connect();
    session.addUserNote("Before the pour");
    expect(storage.getItem("kero.session.v1")).toBe(saved);
    await waiting;
    expect(session.busy).toBe(true);
    expect(session.engineReady).toBe(false);
    expect(await session.submit("decant v2 v1 0.6")).toBe(false);
    await session.clear();
    expect(storage.getItem("kero.session.v1")).toBe(saved);
    expect(host.calls.some(call => call.startsWith("run:"))).toBe(false);
    resume();
    await connected;
    expect(session.busy).toBe(false);
    expect(JSON.parse(storage.getItem("kero.session.v1")!)).toMatchObject({
      log, position: 2, notes: [{ text: "Before the pour" }],
    });
    expect(await session.submit("decant v2 v1 0.6")).toBe(true);
    expect(session.commandLog).toEqual([...log, "decant v2 v1 0.6"]);
    expect(host.calls.filter(call => call.startsWith("run:"))).toEqual(["run:decant v2 v1 0.6"]);
  });

  it("releases the bench after a failed connection without replacing an unread save", async () => {
    const host = new FakeHost();
    const storage = new FakeStorage();
    storage.setItem("kero.session.v1", "unread");
    host.hello = async () => { throw new Error("offline"); };
    const session = new Session(host, storage);
    const connected = session.connect();
    session.addUserNote("Waiting for the engine");
    await connected;
    expect(session.busy).toBe(false);
    expect(session.engineReady).toBe(false);
    expect(storage.getItem("kero.session.v1")).toBe("unread");
  });

  it("connects, loads the shelf, and reports the honesty state", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.connect();
    expect(s.engineReady).toBe(true);
    expect(s.canSolve).toBe(true);
    expect(s.shelf).toHaveLength(1);
    expect(s.shelf[0]!.key).toBe("NaCl");
  });

  it("keeps every fact the engine states about a bottle", async () => {
    const host = new FakeHost();
    const bottle = {
      key: "NaOH", name: "sodium hydroxide", formula: "NaOH", phase: "solid",
      reactive_groups: ["base_strong"], elements: { Na: 1, O: 1, H: 1 }, charge: 0,
      indicator: false, solvent: false, a_field_added_later: 7,
    };
    host.species = async () => [bottle] as never;
    const s = new Session(host);
    await s.connect();
    expect(s.shelf[0]).toMatchObject(bottle);
    // The roles the shelf is laid out by need those facts.
    expect(deriveShelfRoles(s.shelf).get("NaOH")).toContain("base");
  });

  it("logs successful chemistry commands, but not register switches", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.submit("add v1 water 100mL");
    await s.submit("register lv3");
    await s.submit("add v1 NaCl 1g");
    expect(s.commandLog).toEqual(["add v1 water 100mL", "add v1 NaCl 1g"]);
    expect(s.register).toBe("lv3");
    expect(s.exportLab()).toBe("add v1 water 100mL\nadd v1 NaCl 1g\n");
  });

  /** The register control emits `reg.level` verbatim — as three buttons
   * once did and as the header dropdown's <option> values do now. A level
   * in this list that the session does not accept is a choice that reads
   * as available and silently does nothing, and no type catches it. */
  it("accepts every level the register control offers", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    expect(REGISTERS.map((entry) => entry.level)).toEqual(["lv1", "lv2", "lv3"]);
    for (const entry of REGISTERS) {
      await s.setRegister(entry.level);
      expect(s.register).toBe(entry.level);
      expect(host.calls).toContain(`register:${entry.level}`);
      // The label is what the dropdown shows; an empty one is a blank row.
      expect(entry.label.trim()).not.toBe("");
    }
    // Switching detail is not chemistry, so it never joins the replay log.
    expect(s.commandLog).toEqual([]);
  });

  it("consumes finite Story stock transactionally while mission supplies prevent deadlocks", async () => {
    const host = new FakeHost();
    const storage = new FakeStorage();
    const s = new Session(host, storage, "story");
    await s.connect();
    for (let i = 0; i < 10; i += 1) expect(await s.submit("add v1 NaCl 1g")).toBe(true);
    expect(s.storyStockUsed.NaCl).toBe(10);
    expect(await s.submit("add v1 NaCl 1g")).toBe(false);
    expect(s.feed.at(-1)?.kind).toBe("refusal");

    // Bench undo is not a magical bottle refill, but an accepted mission
    // supplies its own kit and a first discovery replenishes the cabinet.
    await s.undo();
    expect(await s.submit("add v1 NaCl 1g")).toBe(false);
    s.startLesson("resupply", "add v1 NaCl 1g\nmeasure v1 balance");
    await s.lessonNext();
    expect(s.storyStockUsed.NaCl).toBe(10);
    await s.lessonNext();
    expect(s.completedMissions.has("resupply")).toBe(true);
    expect(s.storyStockUsed).toEqual({});
    expect(await s.submit("add v1 NaCl 1g")).toBe(true);

    const restored = new Session(new FakeHost(), storage, "story");
    expect(restored.storyStockUsed).toEqual({ NaCl: 1 });
  });

  it("charges aliases to the canonical Story bottle and refuses either spelling when empty", async () => {
    const host = new FakeHost();
    host.species = async () => [{ key: "water", name: "water", formula: "H2O", phase: "liquid" }];
    const storage = new FakeStorage();
    const s = new Session(host, storage, "story");
    await s.connect();
    for (let i = 0; i < 10; i += 1) {
      expect(await s.submit(`add v1 ${i % 2 ? "water" : "H2O"} 1mol`)).toBe(true);
    }
    expect(s.storyStockUsed).toEqual({ water: 10 });
    for (const key of ["H2O", "water"]) {
      const runs = host.calls.filter((call) => call.startsWith("run:")).length;
      expect(await s.submit(`add v1 ${key} 1mol`)).toBe(false);
      expect(host.calls.filter((call) => call.startsWith("run:"))).toHaveLength(runs);
    }
    const restored = new Session(new FakeHost(), storage, "story");
    expect(restored.storyStockUsed).toEqual({ water: 10 });
    // A mission spelling the same ingredient as an alias loans that one bottle.
    s.startLesson("water-kit", "add v1 H2O 1mol\nmeasure v1 balance");
    expect(await s.submit("add v1 water 1mol")).toBe(true);
    expect(s.lesson?.kit).toContain("water");
    expect(s.storyStockUsed).toEqual({ water: 10 });
  });

  describe.each([
    ["oxygen", "O2"],
    ["nitrogen", "N2"],
    ["carbon dioxide", "CO2"],
    ["sodium chloride", "NaCl"],
  ])("reviewed name %s", (name, key) => {
    function hostForName() {
      const host = new FakeHost();
      host.species = async () => [{ key, name, formula: key, phase: "solid" }];
      const catalog = host.catalog.bind(host);
      host.catalog = async (request) => {
        const result = await catalog(request);
        return { ...result, items: [...result.items.filter((item) => item.id !== key), {
          id: key, kind: "reagent" as const, minimum_completed: 0, available: true,
          reason: { reason: "earned" as const, minimum_completed: 0 },
        }] };
      };
      const parse = host.parse.bind(host);
      host.parse = async (line) => {
        // Fixture for the typed core parser contract; native tests establish
        // that the actual parser resolves these names and all unit forms.
        const named = /^(add|titrate|grind) v1 (.+?) (?:1mol|1g|50um)/.exec(line);
        if (named && [name, key].includes(named[2]!)) {
          host.calls.push(`parse:${line}`);
          const op = named[1]!;
          return { ok: true, operator: op === "titrate"
            ? { op, titrant: key } : { op, species: key } };
        }
        return parse(line);
      };
      return host;
    }

    it("shares Story use and exhaustion between canonical and named inputs", async () => {
      const host = hostForName();
      const storage = new FakeStorage();
      const s = new Session(host, storage, "story");
      await s.connect();
      for (let i = 0; i < 10; i += 1) {
        expect(await s.submit(`add v1 ${i % 2 ? name : key} 1mol`)).toBe(true);
      }
      expect(s.storyStockUsed).toEqual({ [key]: 10 });
      for (const spelling of [name, key]) {
        const runs = host.calls.filter((call) => call.startsWith("run:")).length;
        expect(await s.submit(`add v1 ${spelling} 1mol`)).toBe(false);
        expect(host.calls.filter((call) => call.startsWith("run:"))).toHaveLength(runs);
      }
      expect(new Session(hostForName(), storage, "story").storyStockUsed).toEqual({ [key]: 10 });
    });

    it("resolves the original multiword lesson command into a mission supply", async () => {
      for (const verb of ["add", "grind"]) {
        const host = hostForName();
        const s = new Session(host, new FakeStorage(), "story");
        await s.connect();
        s.storyStockUsed = { [key]: 10 };
        s.startLesson("named-kit", `${verb} v1 ${name} ${verb === "grind" ? "50um" : "1mol"}`);
        expect(await s.submit(`add v1 ${key} 1mol`)).toBe(true);
        expect(s.lesson?.kit).toContain(key);
        expect(s.storyStockUsed).toEqual({ [key]: 10 });
      }
    });

    it("applies availability before executing the name and never charges a veto", async () => {
      const host = hostForName();
      const catalog = host.catalog.bind(host);
      host.catalog = async (request) => {
        const result = await catalog(request);
        return { ...result, items: result.items.map((item) => item.id === key
          ? { ...item, available: false, reason: { reason: "locked" as const, minimum_completed: 3 } } : item) };
      };
      const s = new Session(host, new FakeStorage(), "story");
      await s.connect();
      expect(await s.submit(`add v1 ${name} 1mol`)).toBe(false);
      expect(host.calls).not.toContain(`run:add v1 ${name} 1mol`);
      expect(s.storyStockUsed).toEqual({});
      for (const event of ["safety_veto", "stock_exhausted"]) {
        const refusalHost = hostForName();
        const run = refusalHost.runScript.bind(refusalHost);
        refusalHost.runScript = async (line) => {
          const result = await run(line);
          return { ...result, steps: result.steps.map((step) => ({ ...step, events: [{ event }] })) };
        };
        const refusalSession = new Session(refusalHost, new FakeStorage(), "story");
        await refusalSession.connect();
        await refusalSession.submit(`add v1 ${name} 1mol`);
        expect(refusalHost.calls).toContain(`run:add v1 ${name} 1mol`);
        expect(refusalSession.storyStockUsed).toEqual({});
      }
    });
  });

  it("never loans a truncated kit word to a distinct optional-pack ingredient", async () => {
    const host = new FakeHost();
    host.species = async () => [
      { key: "CO2", name: "carbon dioxide", formula: "CO2", phase: "gas" },
      { key: "carbon", name: "distinct optional-pack ingredient", formula: "C", phase: "solid" },
    ];
    const parse = host.parse.bind(host);
    host.parse = async (line) => line.startsWith("add v1 carbon dioxide ")
      ? { ok: true, operator: { op: "add", species: "CO2" } } : parse(line);
    const requestedKits: string[][] = [];
    host.catalog = async (request) => {
      const kit = request.mission_kit ?? [];
      requestedKits.push([...kit]);
      return { mode: "story" as const, completed: 0, packs: [], items: ["CO2", "carbon"].map((id) => ({
        id, kind: "reagent" as const, minimum_completed: 3, available: kit.includes(id),
        reason: { reason: "locked" as const, minimum_completed: 3 },
      })) };
    };
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    s.startLesson("multiword-kit", "add v1 carbon dioxide 1mol");
    await s.refreshCatalog();
    expect(s.lesson?.kit).toEqual(["CO2"]);
    expect(requestedKits.every((kit) => !kit.includes("carbon"))).toBe(true);
    expect(await s.submit("add v1 carbon 1mol")).toBe(false);
    expect(host.calls).not.toContain("run:add v1 carbon 1mol");
    expect(await s.submit("add v1 CO2 1mol")).toBe(true);
    expect(s.storyStockUsed).toEqual({});
  });

  it("applies Story access gates before executing an aliased ingredient", async () => {
    const host = new FakeHost();
    host.species = async () => [{ key: "water", name: "water", formula: "H2O", phase: "liquid" }];
    const catalog = host.catalog.bind(host);
    host.catalog = async (request) => {
      const result = await catalog(request);
      return { ...result, items: result.items.map((item) => item.id === "water"
        ? { ...item, available: false, reason: { reason: "locked" as const, minimum_completed: 3 } } : item) };
    };
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    expect(await s.submit("add v1 H2O 1mol")).toBe(false);
    expect(host.calls).not.toContain("run:add v1 H2O 1mol");
    expect(s.storyStockUsed).toEqual({});
    s.startLesson("canonical-kit", "add v1 water 1mol\nmeasure v1 balance");
    expect(await s.submit("add v1 H2O 1mol")).toBe(true);
    expect(s.storyStockUsed).toEqual({});
  });

  it("does not charge Story stock for vetoed or exhausted alias requests", async () => {
    for (const event of ["safety_veto", "stock_exhausted"]) {
      const host = new FakeHost();
      host.species = async () => [{ key: "water", name: "water", formula: "H2O", phase: "liquid" }];
      const run = host.runScript.bind(host);
      host.runScript = async (line) => {
        const result = await run(line);
        return { ...result, steps: result.steps.map((step) => ({ ...step, events: [{ event }] })) };
      };
      const s = new Session(host, new FakeStorage(), "story");
      await s.connect();
      await s.submit("add v1 H2O 1mol");
      expect(s.storyStockUsed).toEqual({});
    }
  });

  it("charges Story titrant only when the engine reports a positive delivered volume", async () => {
    for (const total_volume of [0.003, 0]) {
      const host = new FakeHost();
      host.species = async () => [{ key: "water", name: "water", formula: "H2O", phase: "liquid" }];
      const run = host.runScript.bind(host);
      host.runScript = async (line) => {
        const result = await run(line);
        return { ...result, steps: result.steps.map((step) => ({ ...step, events: [{
          event: "titrated", vessel: 0, titrant: "water", concentration: 0.1,
          steps: total_volume > 0 ? 3 : 0, total_volume, final_ph: 7,
          curve: [[0, 7]], pe_curve: [], endpoint_reached: true,
        }] })) };
      };
      const s = new Session(host, new FakeStorage(), "story");
      await s.connect();
      expect(await s.submit("titrate v1 H2O 0.1M 1mL until ph 7")).toBe(true);
      expect(s.storyStockUsed).toEqual(total_volume > 0 ? { water: 1 } : {});
    }
  });

  it("does not charge Story titrant when no dose succeeds", async () => {
    for (const events of [[], [{ event: "safety_veto" }], [{ event: "stock_exhausted" }]]) {
      const host = new FakeHost();
      host.species = async () => [{ key: "water", name: "water", formula: "H2O", phase: "liquid" }];
      const run = host.runScript.bind(host);
      host.runScript = async (line) => {
        const result = await run(line);
        return { ...result, steps: result.steps.map((step) => ({ ...step, events })) };
      };
      const s = new Session(host, new FakeStorage(), "story");
      await s.connect();
      await s.submit("titrate v1 H2O 0.1M 1mL until ph 7");
      expect(s.storyStockUsed).toEqual({});
    }
  });

  it("does not execute a Story command that the parser rejected", async () => {
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    expect(await s.submit("boom v1")).toBe(false);
    expect(host.calls).not.toContain("run:boom v1");
    expect(s.storyStockUsed).toEqual({});
  });

  it("does not consume Story stock when the engine rejects a dispense", async () => {
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    host.runScript = async () => { throw new Error("rejected by model"); };
    expect(await s.submit("add v1 NaCl 1g")).toBe(false);
    expect(s.storyStockUsed).toEqual({});
  });

  it("does not let typed commands bypass Story access gates", async () => {
    const host = new FakeHost();
    host.species = async () => [{ key: "HCl", name: "hydrochloric acid", formula: "HCl", phase: "liquid", hazards: ["corrosive"], hazard_assessed: true }];
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    expect(await s.submit("add v1 HCl 10mL")).toBe(false);
    expect(host.calls).not.toContain("run:add v1 HCl 10mL");
    s.startLesson("acid-kit", "add v1 HCl 10mL\nmeasure v1 ph");
    await s.lessonNext();
    expect(s.commandLog).toContain("add v1 HCl 10mL");
    expect(s.storyStockUsed).toEqual({});
  });

  it("undo/redo/scrub restore snapshots in O(1), with replay as fallback", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.submit("add v1 water 100mL");
    await s.submit("add v1 NaCl 1g");
    host.calls.length = 0;

    // Each submit snapshotted its position, so the cursor RESTORES.
    await s.undo();
    expect(host.calls).toEqual(["restore:snap@1", "scene"]);
    // The log survives; only the cursor moved.
    expect(s.commandLog).toHaveLength(2);
    expect(s.position).toBe(1);

    await s.redo();
    expect(s.position).toBe(2);
    expect(host.calls.slice(2)).toEqual(["restore:snap@2", "scene"]);

    await s.jumpTo(0);
    expect(s.position).toBe(0);
    // No snapshot at position 0: reset then a plain scene fetch.
    expect(host.calls.slice(4)).toEqual(["reset", "scene"]);

    await s.jumpTo(0); // no-op at the same position
    expect(host.calls).toHaveLength(6);
  });

  it("keeps the shelf target and inspector on existing vessels across reload and history", async () => {
    const host = new FakeHost();
    const storage = new FakeStorage();
    storage.setItem("kero.session.v1", JSON.stringify({
      log: ["new flask", "new wide_flask", "remove v1"], position: 3, snapshot: "pair",
    }));
    const bench = (...ids: number[]) => ({ scene: 1, vessels: ids.map((id) => ({ id })) }) as Scene;
    vi.spyOn(host, "scene")
      .mockResolvedValueOnce(bench(1, 2)) // loaded pair
      .mockResolvedValueOnce(bench(0)) // initial state
      .mockResolvedValueOnce(bench(1, 2)); // restored snapshot
    vi.spyOn(host, "runScript")
      .mockResolvedValueOnce({ steps: [], scene: bench(0, 1, 2) })
      .mockResolvedValueOnce({ steps: [], scene: bench(0, 1) });

    const s = new Session(host, storage);
    await s.connect();
    expect(s.selected).toBe(1);
    await s.inspect(2);
    await s.jumpTo(0);
    expect(s.selected).toBe(0);
    expect(s.inspector).toBeNull();

    await s.jumpTo(3);
    expect(s.selected).toBe(1);
    await s.inspect(2);
    await s.undo(); // replay restores the default beaker, v3 still exists
    expect(s.selected).toBe(2);
    expect(s.inspector?.vessel).toBe(2);
    await s.undo(); // before v3 was created
    expect(s.selected).toBe(0);
    expect(s.inspector).toBeNull();
    expect(host.calls.filter((call) => call === "inspect:2")).toHaveLength(3);
  });

  it("an engine without snapshots keeps the replay path", async () => {
    const host = new FakeHost();
    host.noSnapshots = true;
    const s = new Session(host);
    await s.submit("add v1 water 100mL");
    await s.submit("add v1 NaCl 1g");
    host.calls.length = 0;

    await s.undo();
    expect(host.calls).toEqual(["reset", "run:add v1 water 100mL"]);
  });

  it("drops a prior precipitation observation if replay no longer produces it", async () => {
    const host = new FakeHost();
    host.noSnapshots = true;
    const scene = { scene: 1, vessels: [{ id: 0 }] } as Scene;
    let precipitates = true;
    host.runScript = async (script) => ({
      steps: [{
        operator: {},
        events: precipitates && script.startsWith("decant")
          ? [{ event: "precipitated", vessel: 0, species: "AgCl", moles: 0.01 }]
          : [],
        rendered: [],
      }],
      scene,
    });
    const s = new Session(host);
    await s.submit("decant v2 v1 1.0");
    await s.submit("wait 30s");
    await s.inspect(0, "AgCl");
    expect(s.microscopeReaction?.position).toBe(1);

    precipitates = false;
    await s.undo();
    expect(s.inspector?.microscope).toBe("AgCl");
    expect(s.position).toBe(1);
    expect(s.microscopeReaction).toBeNull();
  });

  it("releases the bench after a failed second titration preview", async () => {
    const host = new FakeHost();
    const previewTitration = vi.fn<NonNullable<EngineHost["previewTitration"]>>()
      .mockResolvedValueOnce({
        events: [{ event: "titrated", endpoint_reached: true }],
        charts: [{
          title: "Native curve",
          x: { label: "titrant added", unit: "mL" },
          y: { label: "pH" },
          series: [{ kind: "line", name: "pH", points: [[0, 3], [1, 7]] }],
          provenance: "equilibrated after each step",
        }],
      })
      .mockRejectedValueOnce(new Error("solver unavailable"));
    const s = new Session(Object.assign(host, { previewTitration }));
    await s.submit("add v1 water 100mL");
    await s.submit("add v1 HCl 0.01mol");
    await s.undo();
    const before = { log: [...s.commandLog], feed: [...s.feed], scene: s.scene };
    host.calls.length = 0;

    await expect(s.compareTitrations({
      vessel: 0, titrant: "NaOH", incrementMl: 1, targetPh: 7,
    }, [0.1, 0.2])).rejects.toThrow("solver unavailable");

    expect(previewTitration).toHaveBeenCalledTimes(2);
    expect(host.calls).toEqual([
      "parse:titrate v1 NaOH 0.1M 1mL until ph 7",
      "parse:titrate v1 NaOH 0.2M 1mL until ph 7",
    ]);
    expect(s.busy).toBe(false);
    expect(s.position).toBe(1);
    expect(s.commandLog).toEqual(before.log);
    expect(s.feed).toEqual(before.feed);
    expect(s.scene).toBe(before.scene);
  });

  it("a new command mid-history truncates the undone future", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.submit("add v1 water 100mL");
    await s.submit("add v1 NaCl 1g");
    await s.undo();
    await s.submit("add v1 KMnO4 1pinch");
    expect(s.commandLog).toEqual(["add v1 water 100mL", "add v1 KMnO4 1pinch"]);
    expect(s.position).toBe(2);
  });

  it("a lesson's kit is exactly the species its own commands use", async () => {
    const s = new Session(new FakeHost());
    s.startLesson(
      "titration",
      "# neutralise it\nadd v1 water 100mL\nadd v1 HCl 0.1mol\ntitrate v1 NaOH 1M 1mL until ph 7\n",
    );
    await s.refreshCatalog();
    expect([...s.lesson!.kit].sort()).toEqual(["HCl", "NaOH", "water"]);
  });

  it("walks a lesson: narration to the feed, commands one Next at a time", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    s.startLesson("salt", "# Salt in water\nadd v1 water 100mL\n# Now the salt\nadd v1 NaCl 1g\n");
    // Leading narration surfaced immediately, cursor sits on the command.
    expect(s.feed.some((f) => f.text === "Salt in water")).toBe(true);
    expect(s.lessonNextCommand).toBe("add v1 water 100mL");

    await s.lessonNext();
    expect(s.commandLog).toEqual(["add v1 water 100mL"]);
    expect(s.feed.some((f) => f.text === "Now the salt")).toBe(true);
    expect(s.lessonNextCommand).toBe("add v1 NaCl 1g");

    // Deviation: a free command does not move the lesson cursor.
    await s.submit("measure v1 ph");
    expect(s.lessonNextCommand).toBe("add v1 NaCl 1g");

    await s.lessonNext();
    // Lesson exhausted: closed, with a finishing note.
    expect(s.lesson).toBeNull();
    expect(s.feed.at(-1)!.text).toContain("lesson finished");
    expect(s.completedMissions.has("salt")).toBe(true);
    expect(s.missionDebrief).toMatchObject({ id: "salt", firstCompletion: true, completedTotal: 1 });
    expect(s.missionDebrief?.evidence).toContain("did: add v1 NaCl 1g");
  });

  it("completes the chloride lead from typed solver evidence rather than its script", async () => {
    const host = new FakeHost();
    host.runScript = async (line) => ({
      steps: [{
        operator: {},
        events: line.includes("AgNO3")
          ? [{ event: "precipitated", vessel: 0, species: "AgCl", moles: 0.0099 }]
          : line.includes("AgCl")
            ? [{ event: "added", vessel: 0, species: "AgCl", moles: 0.01 }]
            : [],
        rendered: [`did: ${line}`],
      }],
      scene: { scene: 1, vessels: [] },
    });
    const s = new Session(host, new FakeStorage(), "story");
    s.startLesson("silver-and-salt", "# Find chloride\nadd v1 water 100mL\nadd v1 NaCl 0.01mol\nadd v1 AgNO3 0.01mol\n");

    expect(s.lessonNextCommand).toBeNull();
    await s.refreshCatalog();
    expect(s.lesson?.kit).toEqual(expect.arrayContaining(["water", "NaCl", "AgNO3", "KCl"]));
    await s.submit("add v1 AgCl 0.01mol");
    expect(s.completedMissions.has("silver-and-salt")).toBe(false);
    await s.submit("add v1 KCl 0.01mol");
    expect(s.completedMissions.has("silver-and-salt")).toBe(false);
    await s.submit("add v1 AgNO3 0.01mol");

    expect(s.completedMissions.has("silver-and-salt")).toBe(true);
    expect(s.lesson).toBeNull();
    expect(s.missionOutcome).toBeNull();
    expect(s.missionDebrief).toMatchObject({ id: "silver-and-salt", firstCompletion: true });
  });

  it("abandons an outcome mission without banking its partial evidence", async () => {
    // Abandoning is how a learner gets to choose a different mission, so it
    // has to be genuinely free: nothing recorded, no debrief, no half-secured
    // contract left behind to complete the mission the moment it is restarted.
    const host = new FakeHost();
    host.runScript = async (line) => ({
      steps: [{
        operator: {},
        events: line.includes("AgNO3")
          ? [{ event: "precipitated", vessel: 0, species: "AgCl", moles: 0.0099 }]
          : [],
        rendered: [`did: ${line}`],
      }],
      scene: { scene: 1, vessels: [] },
    });
    const s = new Session(host, new FakeStorage(), "story");
    s.startLesson("one-thing-at-a-time", "# Separate it\nadd v1 water 100mL\n");
    await s.submit("add v1 water 100mL");
    expect(s.missionOutcome).not.toBeNull();

    s.exitLesson();
    expect(s.lesson).toBeNull();
    expect(s.missionOutcome).toBeNull();
    expect(s.missionDebrief).toBeNull();
    expect(s.completedMissions.size).toBe(0);
    // The bench is untouched — leaving a mission is not an undo.
    expect(s.commandLog).toContain("add v1 water 100mL");
    // And it is said out loud, so the notebook shows why the mission stopped.
    expect(s.feed.some((entry) => entry.text.includes("one thing at a time"))).toBe(true);

    // Restarting it starts it over rather than finishing it.
    s.startLesson("one-thing-at-a-time", "# Separate it\nadd v1 water 100mL\n");
    expect(s.missionOutcome?.secured).toEqual([]);
    expect(s.completedMissions.size).toBe(0);
  });

  it("persists mission completion but does not complete an exited lesson", async () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    };
    const first = new Session(new FakeHost(), storage);
    first.startLesson("left-early", "add v1 water 1mL");
    first.exitLesson();
    expect(first.completedMissions.size).toBe(0);

    first.startLesson("finished", "add v1 water 1mL");
    await first.lessonNext();
    const restored = new Session(new FakeHost(), storage);
    restored.restoreProgress();
    expect(restored.completedMissions.has("finished")).toBe(true);
    expect(restored.completedMissions.has("left-early")).toBe(false);
  });

  it("does not advance or award a mission when the engine rejects its step", async () => {
    const host = new FakeHost();
    host.runScript = async () => { throw new Error("rejected by model"); };
    const s = new Session(host);
    s.startLesson("must-work", "add v1 water 1mL");
    await s.lessonNext();
    expect(s.lessonNextCommand).toBe("add v1 water 1mL");
    expect(s.completedMissions.has("must-work")).toBe(false);
    expect(s.missionDebrief).toBeNull();
  });

  it("keeps only engine-backed mission evidence and dismisses the debrief independently", async () => {
    const s = new Session(new FakeHost());
    s.startLesson("evidence", "# narration\nadd v1 water 1mL\n");
    expect(s.lessonEvidence).toEqual([]);
    await s.lessonNext();
    expect(s.missionDebrief?.evidence).toEqual(["did: add v1 water 1mL"]);
    s.closeMissionDebrief();
    expect(s.missionDebrief).toBeNull();
    expect(s.commandLog).toEqual(["add v1 water 1mL"]);
  });

  it("restores mission progress even when the codex progress blob is corrupt", () => {
    const storage = new FakeStorage();
    storage.setItem("kero.codex.done.v1", "not-json");
    storage.setItem("kero.missions.done.v1", '["silver-and-salt"]');
    const s = new Session(new FakeHost(), storage);
    s.restoreProgress();
    expect(s.completedExperiments.size).toBe(0);
    expect(s.completedMissions.has("silver-and-salt")).toBe(true);
  });

  it("lesson deviation counts free commands; return rewinds them", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    s.startLesson("salt", "# Salt in water\nadd v1 water 100mL\nadd v1 NaCl 1g\n");
    await s.lessonNext();
    expect(s.lessonDeviation).toBe(0);

    await s.submit("measure v1 ph");
    await s.submit("wait 30s");
    expect(s.lessonDeviation).toBe(2);

    await s.lessonReturn();
    expect(s.lessonDeviation).toBe(0);
    // The bench rewound; the lesson cursor did not move.
    expect(s.position).toBe(1);
    expect(s.lessonNextCommand).toBe("add v1 NaCl 1g");
    // And the lesson continues cleanly from there.
    await s.lessonNext();
    expect(s.commandLog).toEqual(["add v1 water 100mL", "add v1 NaCl 1g"]);
  });

  it("typed events become transient vessel effects, and only typed events", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [
            { event: "precipitated", vessel: 0, species: "AgCl", moles: 0.01 },
            { event: "electrolysed", vessel: 1, species: "Cu", coulombs: 900 },
            { event: "gas_evolved", vessel: 0, species: "CO2", moles: 0.002 },
            // titrated no longer maps to an instant effect — the GUI-064
            // playback paces its drips (see its own test).
            { event: "mixed", vessel: 1 },
            { event: "solution_characterized", vessel: 0, ph: 7 },
          ],
          rendered: ["It went cloudy!"],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("add v1 AgNO3 1.7g");
    expect(s.vesselEffects[0]?.map((e) => e.kind)).toEqual(["precipitate", "vent"]);
    expect(s.vesselEffects[1]?.map((e) => e.kind)).toEqual(["electrolyse", "swirl"]);
  });

  it("a pour carries both liquids as they stood before it, and a mix is two pours", async () => {
    const holding = (id: number, volume_l: number, srgb: [number, number, number]) =>
      ({ id, liquid: { volume_l, srgb, cloudiness: 0 } });
    const before = { scene: 1, vessels: [holding(0, 0.1, [200, 20, 20]), holding(1, 0.2, [20, 20, 200]), { id: 2 }] } as unknown as Scene;
    const after = { scene: 1, vessels: [{ id: 0 }, holding(1, 0.1, [20, 20, 200]), holding(2, 0.2, [90, 20, 90])] } as unknown as Scene;
    const host = new FakeHost();
    host.runScript = async (line) => line === "mix"
      ? { steps: [{ operator: {}, events: [{ event: "mixed", a: 0, fraction_a: 1, b: 1, fraction_b: 0.5, into: 2 }], rendered: ["Mixed."] }], scene: after }
      : { steps: [], scene: before };
    const s = new Session(host);
    await s.submit("add v1 x");
    await s.submit("mix");
    const [red] = (s.vesselEffects[0] ?? []).filter((e) => e.operation === "pour");
    const [blue] = (s.vesselEffects[1] ?? []).filter((e) => e.operation === "pour");
    expect(red).toMatchObject({ source: 0, target: 2, acceptedTransferFraction: 1 });
    expect(red?.liquidBefore?.source).toMatchObject({ volumeL: 0.1, layers: [{ srgb: [200, 20, 20] }] });
    expect(red?.liquidBefore?.target.volumeL).toBe(0);
    expect(blue).toMatchObject({ source: 1, target: 2, acceptedTransferFraction: 0.5 });
    expect(blue?.liquidBefore?.source.volumeL).toBe(0.2);
  });

  it("surfaces spill hazards and preserves physical incident evidence", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{
        operator: {},
        events: [
          {
            event: "spill_created", source: 0, fraction: .25, replay_seed: 7,
            destination: { surface: "bench", zone: "react" },
          },
          {
            event: "spill_hazard", severity: "danger", hazard: "corrosive spill",
            real_world: "isolate and neutralise", destination: { surface: "bench", zone: "react" },
          },
        ],
        rendered: [],
      }],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("spill v1 25% onto bench react seed 7");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({ kind: "spill", acceptedTransferFraction: .25 });
    expect(s.feed).toContainEqual(expect.objectContaining({
      kind: "note", text: "Evidence: 25.0% of vessel v1 entered bench react.",
    }));
    expect(s.feed).toContainEqual({
      kind: "line", text: "", warnings: ["danger — corrosive spill — isolate and neutralise"],
    });
  });

  it("colours a transfer from the computed pre-transfer source liquid", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{
        operator: {},
        events: [{ event: "transferred", from: 0, to: 1, fraction: 0.5 }],
        rendered: [],
      }],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.scene = {
      scene: 1,
      vessels: [{
        id: 0,
        liquid: { volume_l: 0.1, srgb: [93, 42, 181], colour_word: "violet", cloudiness: 0, path_length_cm: 2 },
      } as unknown as Scene["vessels"][number]],
    };
    await s.submit("pour v1 into v2 50%");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "pour",
      fluidColour: "rgb(93 42 181)",
    });
  });

  it("replays the accepted filtrate volume and shows only suspended solids on the paper", async () => {
    const host = new FakeHost();
    const filtrate = { volume_l: .08, srgb: [225, 238, 248], colour_word: "pale blue", cloudiness: 0, path_length_cm: 2 };
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{ event: "filtered", from: 0, to: 1 }], rendered: [] }],
      scene: { scene: 2, vessels: [{ id: 0, liquid: null, solids: [] }, { id: 1, liquid: filtrate }] } as unknown as Scene,
    });
    const s = new Session(host);
    s.scene = {
      scene: 1,
      vessels: [{
        id: 0,
        liquid: { volume_l: 0.08, srgb: [210, 232, 248], colour_word: "pale blue", cloudiness: .3, path_length_cm: 2 },
        solids: [{ species: "CuO", name: "copper(II) oxide", moles: .025, srgb: [35, 31, 28], colour_word: "black", metallic: false, settled_fraction: .8 }],
      } as unknown as Scene["vessels"][number]],
    };
    await s.submit("filter v1 into v2");
    const visual = s.vesselEffects[0]?.[0];
    expect(visual).toMatchObject({
      operation: "filter",
      fluidColour: "rgb(225 238 248)",
      filtrateVolumeL: .08,
      filterResidue: [{ species: "CuO", name: "copper(II) oxide", colour: "rgb(35 31 28)" }],
    });
    expect(visual?.filterResidue?.[0]?.moles).toBeCloseTo(.005);
    expect(s.replayLatestAnimation()).toBe(0);
    await s.submit("filter v1 into v2");
    expect(s.canReplayAnimation).toBe(false);
  });

  it("drains the engine-selected lower layer with its own computed colour", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{ event: "drained", from: 0, to: 1, solvent: "water", moles: .2 }], rendered: [] }],
      scene: { scene: 2, vessels: [{ id: 0 }, { id: 1 }] } as Scene,
    });
    const s = new Session(host);
    s.scene = {
      scene: 1,
      vessels: [{
        id: 0,
        liquid: { volume_l: .1, srgb: [120, 100, 140], colour_word: "mixed", cloudiness: 0, path_length_cm: 2 },
        layers: [
          { species: "water", name: "water", volume_l: .06, srgb: [50, 110, 220], colour_word: "blue" },
          { species: "hexane", name: "hexane", volume_l: .04, srgb: [240, 210, 60], colour_word: "yellow" },
        ],
        solids: [],
      } as unknown as Scene["vessels"][number]],
    };
    await s.submit("drain v1 into v2");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      operation: "drain",
      fluidColour: "rgb(50 110 220)",
      drain: {
        solvent: "water",
        moles: .2,
        lowerVolumeL: .06,
        upperVolumeL: .04,
        lowerColour: "rgb(50 110 220)",
        upperColour: "rgb(240 210 60)",
      },
    });
    expect(s.replayLatestAnimation()).toBe(0);
    await s.submit("drain v1 into v2");
    expect(s.canReplayAnimation).toBe(false);
  });

  it("replays the engine's extraction shares and equal-budget comparison", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "extracted", from: 0, to: 1, solvent: "hexane", total_solvent: .5, stages: 4,
        solutes: [{ species: "I2", extracted: .008, remaining: .002, staged_efficiency: .8, single_stage_efficiency: .55 }],
        retained: [{ species: "Na+", moles: .05 }],
      }], rendered: [] }],
      scene: { scene: 2, vessels: [{ id: 0 }, { id: 1 }] } as Scene,
    });
    const session = new Session(host);
    await session.submit("extract v1 v2 hexane 0.5mol stages 4");
    const before = session.feed.length;
    expect(session.latestResult?.kind).toBe("phase separation");
    expect(session.replayLatestAnimation()).toBe(0);
    expect(session.feed).toHaveLength(before);
    expect(session.vesselEffects[0]?.[0]?.extraction).toMatchObject({
      solvent: "hexane", totalSolventMoles: .5, stages: 4,
      solutes: [{ species: "I2", extracted: .008, remaining: .002, singleStageEfficiency: .55 }],
      retained: [{ species: "Na+", moles: .05 }],
    });
  });

  it("animates only engine-classified magnetic solids with scene amounts and colours", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{ event: "magnet_separated", from: 0, to: 1, attracted: ["Fe"], remained: ["S"] }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.scene = {
      scene: 1,
      vessels: [{
        id: 0,
        liquid: null,
        solids: [
          { species: "Fe", name: "iron", moles: .04, srgb: [82, 86, 91], colour_word: "grey", metallic: true, settled_fraction: 1 },
          { species: "S", name: "sulfur", moles: .08, srgb: [240, 205, 40], colour_word: "yellow", metallic: false, settled_fraction: 1 },
        ],
      } as unknown as Scene["vessels"][number]],
    };
    await s.submit("magnet v1 v2");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      operation: "magnet",
      magnetic: {
        attractedSpecies: ["Fe"],
        remainedSpecies: ["S"],
        attracted: [{ species: "Fe", name: "iron", moles: .04, colour: "rgb(82 86 91)" }],
      },
    });
    expect(s.vesselEffects[0]?.[0]?.magnitude).toBeCloseTo(.4);
  });

  it("colours computed gravity-settling populations from the pre-wait scene", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "gravity_settled",
        vessel: 0,
        seconds: 5,
        separations: [{ species: "SiO2", particle_diameter_um: 70, terminal_speed_m_s: .004, distance_m: .02, separated_fraction: .5, direction: "settles" }],
      }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.scene = {
      scene: 1,
      vessels: [{
        id: 0,
        liquid: { volume_l: .1, srgb: [245, 245, 245], colour_word: "colourless", cloudiness: .5, path_length_cm: 2 },
        solids: [{ species: "SiO2", name: "silica", moles: .03, srgb: [226, 219, 194], colour_word: "sand", metallic: false, settled_fraction: .1 }],
      } as unknown as Scene["vessels"][number]],
    };
    await s.submit("wait 5s");
    expect(s.vesselEffects[0]?.[0]?.settling?.populations[0]).toMatchObject({
      species: "SiO2",
      colour: "rgb(226 219 194)",
      separatedFraction: .5,
    });
  });

  it("colours centrifuge separation results from the pre-run solid inventory", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "centrifuged", vessel: 0, rpm: 3000, seconds: 10, rotor_radius_m: .08,
        rcf: 805, sample_mass_g: 2, counterbalance_g: 2, imbalance_g: 0,
        fluid_density_kg_m3: 998, dynamic_viscosity_pa_s: .001, state_coupled: false,
        separations: [{ species: "CuO", particle_diameter_um: 40, particle_size_assumed: false, particle_density_kg_m3: 6310, terminal_speed_m_s: .01, distance_m: .03, separated_fraction: .75, direction: "outward" }],
      }], rendered: [] }],
      scene: { scene: 2, vessels: [{ id: 0 }] } as Scene,
    });
    const s = new Session(host);
    s.scene = { scene: 1, vessels: [{
      id: 0, liquid: null,
      solids: [{ species: "CuO", name: "copper(II) oxide", moles: .02, srgb: [38, 32, 28], colour_word: "black", metallic: false, settled_fraction: .1 }],
    } as unknown as Scene["vessels"][number]] };
    await s.submit("centrifuge v1 3000rpm 10s 8cm 2g");
    expect(s.vesselEffects[0]?.[0]?.centrifuge?.populations[0]).toMatchObject({
      species: "CuO", colour: "rgb(38 32 28)", separatedFraction: .75,
    });
    expect(s.vesselEffects[0]?.[0]?.centrifuge?.populations[0]?.suspendedFraction).toBeCloseTo(.9);
    vi.useFakeTimers();
    try {
      expect(s.replayLatestAnimation()).toBe(0);
      const replay = s.vesselEffects[0]?.[0];
      expect(replay?.centrifuge?.populations[0]?.distanceM).toBe(.03);
      vi.advanceTimersByTime((replay?.durationMs ?? 0) + 50);
      expect(s.vesselEffects[0]).toEqual([]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows computed stirring resuspension using the pre-stir non-metal solids", async () => {
    const host = new FakeHost();
    const silica = { species: "SiO2", name: "silica", moles: .02, srgb: [220, 210, 185] as [number, number, number], colour_word: "sand", metallic: false, settled_fraction: .8 };
    const after = { id: 0, solids: [{ ...silica, settled_fraction: .3 }] } as Scene["vessels"][number];
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "stirred", vessel: 0, rpm: 700, seconds: 8, bar_length_m: .025,
        tip_speed_m_s: .916, resuspended_fraction: .72, rate_coupled: false,
      }], rendered: [] }],
      scene: { scene: 2, vessels: [after] } as Scene,
    });
    const s = new Session(host);
    s.scene = { scene: 1, vessels: [{
      id: 0, liquid: null,
      solids: [
        silica,
        { species: "Fe", name: "iron", moles: .01, srgb: [80, 84, 88], colour_word: "grey", metallic: true, settled_fraction: .9 },
      ],
    } as unknown as Scene["vessels"][number]] };
    await s.submit("stir v1 700rpm 8s");
    expect(s.vesselEffects[0]?.[0]?.stir).toMatchObject({
      rpm: 700, tipSpeedMS: .916, resuspendedFraction: .72, rateCoupled: false,
      solids: [{ species: "SiO2", name: "silica", colour: "rgb(220 210 185)", liftedFraction: .5 }],
    });
    await s.submit("stir v1 700rpm 8s");
    const stirring = s.vesselEffects[0]?.filter((effect) => effect.stir);
    expect(stirring).toHaveLength(1);
    expect(stirring?.[0]?.stir?.solids).toEqual([]);
  });

  it("replays the observed solid bed through freezing and complete melting", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    const water = { id: 0, label: "beaker", solids: [] } as unknown as Scene["vessels"][number];
    const frozen = { ...water, solids: [{
      species: "water", name: "ice", moles: 1, settled_fraction: 1,
      volume_l: .0196, srgb: [202, 228, 244] as [number, number, number], colour_word: "white", metallic: false,
    }] };
    s.scene = { scene: 1, vessels: [water] };
    host.runScript = async (command) => {
      const freezing = command.startsWith("cool");
      return {
        steps: [{ operator: {}, events: [{
          event: "state_changed", vessel: 0, species: "water", moles: 1, at: 273.15,
          from: freezing ? "liquid" : "solid", to: freezing ? "solid" : "liquid",
        }], rendered: [] }],
        scene: { scene: 2, vessels: [freezing ? frozen : water] },
      };
    };
    await s.submit("cool v1 10kJ");
    const bed = s.vesselEffects[0]?.[0]?.phase?.bed;
    expect(bed?.before.h).toBe(0);
    expect(bed?.after.h).toBeGreaterThan(0);
    expect(bed?.colour).toBe("rgb(202 228 244)");
    expect(s.latestResult?.kind).toBe("freezing");
    expect(s.canReplayAnimation).toBe(true);

    await s.submit("heat v1 10kJ");
    expect(s.vesselEffects[0]).toHaveLength(1);
    const melt = s.vesselEffects[0]?.[0]?.phase?.bed;
    expect(melt?.before).toEqual(bed?.after);
    expect(melt?.after.h).toBe(0);
    expect(s.latestResult?.kind).toBe("melting");
    expect(s.replayLatestAnimation()).toBe(0);
    expect(s.vesselEffects[0]?.[0]?.phase?.bed).toEqual(melt);
  });

  it("replays the accepted distillate as one connected transfer", async () => {
    const host = new FakeHost();
    const session = new Session(host);
    const vessels = [{ id: 0 }, { id: 1 }] as Scene["vessels"];
    let water = 1.2;
    let components: [string, number][] = [];
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "distilled", from: 0, to: 1, water, ethanol: 0, components, at: 373.15, stages: 3,
      }], rendered: [] }],
      scene: { scene: 2, vessels } as Scene,
    });
    await session.submit("distil v1 v2 0.3 stages 3");
    const effect = session.vesselEffects[0]?.[0];
    expect(effect).toMatchObject({
      operation: "distil", source: 0, target: 1, distillation: { cutMoles: 1.2, waterMoles: 1.2, ethanolMoles: 0, stages: 3 },
    });
    expect(session.vesselEffects[1]).toBeUndefined();
    expect(session.replayLatestAnimation()).toBe(0);
    expect(session.vesselEffects[0]?.[0]?.distillation).toEqual(effect?.distillation);
    components = [["water", 1.2], ["methanol", .3]];
    await session.submit("distil v1 v2 0.3 stages 3");
    const mixed = session.vesselEffects[0]?.at(-1);
    expect(mixed?.distillation?.cutMoles).toBe(1.5);
    expect(mixed?.magnitude).toBeGreaterThan(effect?.magnitude ?? 0);
    water = 0;
    components = [];
    await session.submit("distil v1 v2 0.3 stages 3");
    expect(session.canReplayAnimation).toBe(false);
  });

  it("plays anode gas, cathode gas co-evolution and plated metal from the same electrolysis step", async () => {
    const host = new FakeHost();
    const session = new Session(host);
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [
        { event: "electrolysed", vessel: 0, species: "Cu", moles: .002, grams: .127,
          amps: .5, seconds: 1800, coulombs: 900, anode_species: "O2", anode_moles: .0023,
          cathode_species: "Cu", cathode_moles: .002 },
        { event: "gas_evolved", vessel: 0, species: "H2", moles: .0026 },
        { event: "gas_evolved", vessel: 0, species: "O2", moles: .0023 },
      ], rendered: [] }],
      scene: { scene: 2, vessels: [{
        id: 0, solids: [{ species: "Cu", name: "copper", metallic: true, srgb: [184, 110, 81] }],
      }] } as unknown as Scene,
    });
    await session.submit("electrolyse v1 0.5A 1800s");
    expect(session.vesselEffects[0]).toHaveLength(1);
    const run = session.vesselEffects[0]?.[0]?.electrolysis;
    expect(run).toMatchObject({
      anodeGas: { species: "O2", moles: .0023 },
      cathodeGas: { species: "H2", moles: .0026 },
      deposit: { name: "copper", moles: .002, colour: "rgb(184 110 81)" },
    });
    expect(session.replayLatestAnimation()).toBe(0);
    expect(session.vesselEffects[0]?.[0]?.electrolysis).toEqual(run);
  });

  it("surfaces an engine-confirmed gas test as a physical vessel effect", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "gas_tested", vessel: 0, test: "damp_litmus", positive: true,
        notes: "red litmus turns blue",
      }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("test v1 litmus");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "gas_test",
      gasTest: { test: "damp_litmus", positive: true, notes: "red litmus turns blue" },
    });
  });

  it("surfaces a safe waft result without presenting raw prose as the interaction", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "smelled", vessel: 0, notes: [["NH3", "sharp, pungent"]],
      }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("smell v1");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "waft",
      waft: { notes: [{ species: "NH3", description: "sharp, pungent" }] },
    });
  });

  it("surfaces the applied pressure-control state on the physical piston", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{
        event: "vessel_pressure_controlled", vessel: 0,
        pressure: 180_000, initial_volume: .5, trapped_gas: .021,
      }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("regulate v1 1.8bar 500mL");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "regulate",
      pressureControl: { pressurePa: 180_000, initialVolumeL: .5, trappedGasMoles: .021 },
    });
  });

  it("colours the freestanding evaporation dish from the pre-run liquid", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [{ event: "evaporated", vessel: 0, moles: .2 }], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.scene = { scene: 1, vessels: [{
      id: 0,
      liquid: { volume_l: .1, srgb: [90, 130, 210], colour_word: "blue", cloudiness: .1, path_length_cm: 2 },
      solids: [],
    } as unknown as Scene["vessels"][number]] };
    await s.submit("evaporate v1 .5");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "evaporate",
      fluidColour: "rgb(90 130 210)",
    });
  });

  it("surfaces the applied carrier-gas pressure while vent effects remain separate", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{ operator: {}, events: [
        { event: "vessel_swept", vessel: 0, pressure: 120_000 },
        { event: "gas_evolved", vessel: 0, species: "CO2", moles: .02 },
      ], rendered: [] }],
      scene: { scene: 2, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("sweep v1 1.2bar");
    expect(s.vesselEffects[0]?.map((effect) => effect.kind)).toEqual(["sweep", "vent"]);
    expect(s.vesselEffects[0]?.[0]?.sweep).toEqual({ pressurePa: 120_000 });
  });

  it("measured events surface as instrument effects (GUI-062)", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [
            { event: "measured", vessel: 0, instrument: "thermometer", value: 25.0, unit: "°C" },
            { event: "measured", vessel: 1, instrument: "ph_meter", value: 4.2, unit: "pH" },
            { event: "measured", vessel: 0, instrument: "balance", value: 12.3, unit: "g" },
            { event: "measured", vessel: 1, instrument: "pressure_gauge", value: 152.4, unit: "kPa" },
            { event: "measured", vessel: 0, instrument: "volume_meter", value: 480, unit: "mL" },
            { event: "measured", vessel: 1, instrument: "conductivity_meter", value: 12840, unit: "µS/cm" },
            { event: "measured", vessel: 0, instrument: "spectrophotometer", value: 0.742, unit: "absorbance at 525 nm" },
            { event: "measured", vessel: 1, instrument: "calorimeter", value: -2.81, unit: "kJ" },
            { event: "measured", vessel: 0, instrument: "geiger_counter", value: 250000, unit: "Bq" },
          ],
          rendered: [],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("measure v1 thermometer");
    expect(s.vesselEffects[0]?.map((e) => e.kind)).toEqual(["thermometer", "balance", "volume_meter", "uvvis", "geiger_counter"]);
    expect(s.vesselEffects[0]?.[0]).toMatchObject({ reading: 25, unit: "°C" });
    expect(s.vesselEffects[0]?.[1]).toMatchObject({ reading: 12.3, unit: "g" });
    expect(s.vesselEffects[0]?.[2]).toMatchObject({ reading: 480, unit: "mL" });
    expect(s.vesselEffects[0]?.[3]).toMatchObject({ reading: 0.742, unit: "absorbance at 525 nm" });
    expect(s.vesselEffects[0]?.[4]).toMatchObject({ reading: 250000, unit: "Bq" });
    expect(s.vesselEffects[0]?.[4]?.magnitude).toBeCloseTo(Math.log10(250000) / 8);
    expect(s.vesselEffects[1]?.map((e) => e.kind)).toEqual(["ph_probe", "pressure_gauge", "conductivity_meter", "calorimeter"]);
    expect(s.vesselEffects[1]?.[0]).toMatchObject({ reading: 4.2, unit: "pH" });
    expect(s.vesselEffects[1]?.[1]).toMatchObject({ reading: 152.4, unit: "kPa" });
    expect(s.vesselEffects[1]?.[2]).toMatchObject({ reading: 12840, unit: "µS/cm" });
    expect(s.vesselEffects[1]?.[3]).toMatchObject({ reading: -2.81, unit: "kJ" });
  });

  it("keeps computed chromatography peaks for physical playback", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{
        operator: {},
        events: [{
          event: "chromatographed",
          vessel: 0,
          plates: 1600,
          void_time_s: 42,
          peaks: [
            { species: "acetone", retention_time_s: 61, width_s: 6.1, relative_area: 0.4, partition_k: 0.2 },
            { species: "ethanol", retention_time_s: 118, width_s: 11.8, relative_area: 1, partition_k: 1.8 },
          ],
          outside_method: ["Na+"],
        }],
        rendered: [],
      }],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("chromatograph v1");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "chromatograph",
      voidTimeS: 42,
      plates: 1600,
      outsideMethod: ["Na+"],
      bands: [
        { species: "acetone", retentionTimeS: 61, widthS: 6.1, relativeArea: 0.4, partitionK: 0.2 },
        { species: "ethanol", retentionTimeS: 118, widthS: 11.8, relativeArea: 1, partitionK: 1.8 },
      ],
    });
  });

  it("keeps the computed appearance for magnified inspection", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{
        operator: {},
        events: [{
          event: "observed",
          vessel: 0,
          appearance: {
            liquid: { r: 122, g: 188, b: 241, strength: 0 },
            cloudiness: 0.42,
            deposit: ["AgCl", { r: 244, g: 244, b: 238, strength: 1 }],
            bubbling: true,
            words: "a cloudy blue liquid",
          },
        }],
        rendered: [],
      }],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("measure v1 eyes");
    expect(s.vesselEffects[0]?.[0]).toMatchObject({
      kind: "inspect",
      appearance: {
        liquidRgb: [122, 188, 241],
        cloudiness: 0.42,
        deposit: { species: "AgCl", rgb: [244, 244, 238] },
        bubbling: true,
      },
    });
  });

  it("a titrated event starts the paced playback (GUI-064)", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [
            {
              event: "titrated",
              vessel: 0,
              titrant: "NaOH",
              concentration: 0.1,
              steps: 3,
              total_volume: 0.003,
              final_ph: 7.1,
              curve: [
                [0, 2.9],
                [1, 3.4],
                [2, 5.0],
                [3, 7.1],
              ],
            },
          ],
          rendered: [],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("titrate v1 NaOH 0.1M 1mL until ph 7");
    expect(s.titrationPlayback).not.toBeNull();
    expect(s.titrationPlayback!.total).toBe(3);
    expect(s.titrationPlayback!.vessel).toBe(0);
  });

  it("the latest equation is pinned for the strip, off the event that carries it", async () => {
    const host = new FakeHost();
    host.runScript = async (script: string) => ({
      steps: [
        {
          operator: {},
          events: [{ event: "reaction_occurred", vessel: 0, equation: "Ag+ + Cl- → AgCl" }],
          rendered: [
            "The silver and the chloride find each other.",
            "v1: Ag+ + Cl- → AgCl",
          ],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.register = "lv2";
    await s.submit("add v1 AgNO3 1.7g");
    expect(s.lastEquation).toBe("Ag+ + Cl- → AgCl");
  });

  /**
   * GUI-125. The arrow is not the reaction's private punctuation: 41 of the
   * engine's rendered lines carry one, and scraping them pinned the routing
   * announcement and the temperature change onto the REAKTION rail — and
   * into the balancing drill's question pool.
   */
  it("pins nothing from a line that merely has an arrow in it", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [
            { event: "solution_routed", vessel: 0 },
            { event: "temperature_changed", vessel: 0 },
          ],
          rendered: [
            "v1: Route → Kerotakis analytic equilibrium evaluator · phreeqc.dat, wie vom USGS mitgeliefert",
            "v1: T 298,150 K → 299,356 K (ΔT = +1,206 K)",
          ],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.register = "lv3";
    await s.submit("add v1 NaOH 0.005mol");
    expect(s.lastEquation).toBeNull();
  });

  /**
   * lv1 renders "the mixture changes — something new is forming!" and no
   * equation. The rail follows the reader's register rather than overruling
   * it, which is why the pin is gated rather than unconditional.
   */
  it("leaves the rail empty at lv1, where the engine shows no equation", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [{ event: "reaction_occurred", vessel: 0, equation: "Ag+ + Cl- → AgCl" }],
          rendered: ["The mixture in v1 changes — something new is forming!"],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("add v1 AgNO3 1.7g");
    expect(s.register).toBe("lv1");
    expect(s.lastEquation).toBeNull();
  });

  it("the ionic equation is taken from the step's structured field, not the prose", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [{ event: "reaction_occurred", vessel: 0, equation: "AgNO3 + NaCl → AgCl + NaNO3" }],
          rendered: ["v1: AgNO3 + NaCl → AgCl + NaNO3"],
          ionic: [
            {
              vessel: 0,
              basis: "precipitation",
              reactants: [
                { species: "Ag+", label: "Ag⁺", coefficient: 1, charge: 1, phase: "aqueous" },
                { species: "Cl-", label: "Cl⁻", coefficient: 1, charge: -1, phase: "aqueous" },
              ],
              products: [
                { species: "AgCl", label: "AgCl", coefficient: 1, charge: 0, phase: "solid" },
              ],
              spectators: [
                { species: "Na+", label: "Na⁺", coefficient: 1, charge: 1, phase: "aqueous" },
                { species: "NO3-", label: "NO₃⁻", coefficient: 1, charge: -1, phase: "aqueous" },
              ],
              equation: "Ag⁺(aq) + Cl⁻(aq) → AgCl(s)",
              provenance: "PHREEQC (IPhreeqc) · wateq4f.dat",
            },
          ],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.register = "lv2";
    await s.submit("add v1 AgNO3 1.7g");
    expect(s.lastEquation).toBe("AgNO3 + NaCl → AgCl + NaNO3");
    expect(s.lastIonic?.equation).toBe("Ag⁺(aq) + Cl⁻(aq) → AgCl(s)");
    expect(s.lastSpectators).toBe("Na⁺, NO₃⁻");
  });

  /**
   * GUI-052. The drawer reads ONE step, not the concatenation of a
   * command's steps: routing belongs to a single equilibrium pass, and
   * three lines of a script routed together describe a solve that never
   * happened.
   */
  it("keeps the last step's routing, not the whole command's", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [],
          rendered: ["did: new"],
          routes: [],
        },
        {
          operator: {},
          events: [
            {
              event: "precipitated",
              vessel: 0,
              provenance: {
                engine: "PHREEQC (IPhreeqc)",
                dataset: "wateq4f.dat",
                model: "ion association",
                dataset_sources: [],
                routing: "an aqueous solution is characterised",
              },
            },
          ],
          rendered: ["did: add v1 AgNO3 1.7g"],
          routes: [
            {
              solver: "phreeqc-aqueous",
              kind: "computed",
              chemistry: true,
              outcome: { succeeded: { event_count: 1 } },
              vessel: 0,
            },
            {
              solver: "honesty",
              kind: "qualitative",
              chemistry: false,
              outcome: "not_applicable",
              vessel: 0,
              reason: "honesty does not apply to this vessel state",
            },
          ],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("add v1 AgNO3 1.7g");
    const report = s.latestProvenance;
    expect(report.empty).toBe(false);
    expect(report.headline).toEqual({
      solver: "phreeqc-aqueous",
      dataset: "wateq4f.dat",
      declined: 1,
    });
    expect(report.sources[0]?.engine).toBe("PHREEQC (IPhreeqc)");
  });

  /** A bench that has run nothing has nothing to show, and says so by
   * being empty rather than by inventing a routing record. */
  it("reports no provenance before anything has been run", async () => {
    const s = new Session(new FakeHost());
    expect(s.latestProvenance.empty).toBe(true);
    expect(s.latestProvenance.headline).toBeNull();
  });

  it("binds the result card to the step and vessel that produced it", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [
            { event: "precipitated", vessel: 0, moles: 0.01 },
            { event: "solution_routed", vessel: 0, provenance: { engine: "PHREEQC", dataset: "first.dat" } },
          ],
          rendered: ["v1: a precipitate formed"],
        },
        {
          operator: {},
          events: [
            { event: "not_yet_modeled", vessel: 0, cause: "model-boundary", what: "Later state exceeds range" },
            { event: "solution_routed", vessel: 0, provenance: { engine: "PHREEQC", dataset: "later.dat" } },
          ],
          rendered: ["v1: later warning"],
          model_limit_lines: [0],
        },
      ],
    });
    const s = new Session(host);
    await s.submit("add v1 NaCl 1g\nwait 1s");
    expect(s.latestResult).toMatchObject({
      vessel: 0,
      observation: "v1: a precipitate formed",
      quantities: [expect.objectContaining({ value: 0.01 })],
    });
    expect(s.latestResult?.modelLimits).toBeUndefined();
    expect(s.latestProvenance.sources.map((source) => source.dataset)).toEqual(["later.dat"]);
    s.selected = 1;
    expect(s.latestResultProvenance).toMatchObject({
      vessel: 0,
      sources: [expect.objectContaining({ dataset: "first.dat" })],
    });
  });

  it("shows the most recent substantive step of a batch submitted together", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        { operator: {}, events: [{ event: "precipitated", vessel: 0, moles: 0.01 }], rendered: ["v1: earlier precipitation"] },
        { operator: {}, events: [{ event: "mixed", vessel: 1 }], rendered: ["v2: later mixing"] },
      ],
    });
    const s = new Session(host);
    await s.submit("add v1 NaCl 1g\nstir v2 1s");
    expect(s.latestResult).toMatchObject({
      kind: "mixing",
      vessel: 1,
      observation: "v2: later mixing",
      quantities: [],
    });
    expect(s.canReplayAnimation).toBe(false);
  });

  it("keeps a burst and its replay through the final automatic drainage tick", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    const step = (overflow: number, producing: boolean) => {
      host.runScript = async () => ({
        steps: [{ operator: { op: "wait", seconds: 1 }, events: [
          ...(producing ? [
            { event: "gas_produced", vessel: 0, moles: .04, rate_moles_per_second: .04 },
            { event: "gas_evolved", vessel: 0, species: "O2", moles: .04 },
          ] : []),
          { event: "foam_changed", vessel: 0, height_cm: 8, half_life_seconds: 90, overflow_liters: overflow },
        ], rendered: ["v1: foam"] }],
        scene: { scene: 1, vessels: [{ id: 0, foam: {
          volume_liters: overflow + .14, overflow_liters: overflow,
        } }] } as Scene,
      });
    };
    const active = () => s.vesselEffects[0]?.find((e) => e.kind === "foam");
    step(.888, true);
    await s.submit("wait 1s");
    const burst = active();
    expect(burst?.foamPulse?.addedLiters).toBe(.888);
    step(.884, false);
    await s.submit("wait 1s", { clock: true });
    expect(s.scene?.vessels[0]?.foam?.overflow_liters).toBe(.884);
    expect(active()).toBe(burst);
    expect(s.replayLatestAnimation()).toBe(0);
    expect(active()?.foamReplay).toBeDefined();
    expect(active()?.foamPulse).toEqual(burst?.foamPulse);

    step(.880, false);
    await s.submit("wait 1s");
    expect(active()?.foamPulse?.addedLiters).toBe(0);
    expect(s.canReplayAnimation).toBe(false);
  });

  it("tracks overflow per vessel across a script and preserves the pulse on replay", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    const change = (vessel: number, overflow_liters: number) =>
      ({ event: "foam_changed", vessel, height_cm: 8, half_life_seconds: 90, overflow_liters });
    const report = (vessel: number, seconds: number) =>
      ({ event: "gas_produced", vessel, moles: .04, rate_moles_per_second: .04 / seconds });
    const scene = (litres: number) => ({ scene: 1, vessels: [
      { id: 0, foam: { height_cm: 8, volume_liters: 1, overflow_liters: litres } },
      { id: 1, foam: { volume_liters: 1, overflow_liters: .3 } },
    ] }) as Scene;
    const foam = (id: number) => s.vesselEffects[id]?.filter((effect) => effect.kind === "foam");
    host.runScript = async () => ({
      steps: [
        { operator: {}, events: [change(0, .6), change(1, .4)], rendered: [] },
        { operator: {}, events: [report(1, 60), change(0, .8), report(0, 3), change(1, .3)], rendered: [] },
      ], scene: scene(.8),
    });
    await s.submit("wait 1s\nwait 3s");
    expect(foam(0)).toHaveLength(1);
    expect(foam(0)?.[0]?.foamPulse?.addedLiters).toBeCloseTo(.2);
    expect(foam(0)?.[0]?.foamPulse?.productionSeconds).toBe(3);
    expect(foam(1)?.[0]?.foamPulse).toMatchObject({ addedLiters: 0, productionSeconds: 60 });

    host.runScript = async () => ({
      steps: [{ operator: { op: "wait", seconds: 5 }, events: [
        { event: "gas_evolved", vessel: 0, moles: .002, species: "O2" }, change(0, .85),
      ], rendered: ["v1: foam rose"] }],
      scene: scene(.85),
    });
    await s.submit("wait 5s");
    const pulse = foam(0)?.[0]?.foamPulse;
    expect(pulse?.addedLiters).toBeCloseTo(.05);
    expect(pulse?.startHeightCm).toBe(8);
    expect(pulse?.productionSeconds).toBe(5);
    expect(s.replayLatestAnimation()).toBe(0);
    expect(foam(0)?.[0]?.foamPulse).toEqual(pulse);

    host.runScript = async () => ({
      steps: [
        { operator: {}, events: [{ event: "foam_removed", vessel: 0, volume_liters: 1 }], rendered: [] },
        { operator: {}, events: [change(0, .4)], rendered: [] },
      ], scene: scene(.4),
    });
    await s.submit("skim v1\nstir v1");
    expect(foam(0)?.[0]?.foamPulse).toMatchObject({ addedLiters: .4, startHeightCm: 0, restart: expect.any(Number) });
  });

  it("marks each explicit foam replay once without advancing the experiment", async () => {
    const host = new FakeHost();
    const run = vi.spyOn(host, "runScript").mockResolvedValue({
      steps: [{ operator: {}, events: [
        { event: "mixed", vessel: 1 },
        { event: "foam_changed", vessel: 1, height_cm: 8, half_life_seconds: 90 },
      ], rendered: ["v2: foam rose"] }],
      scene: { scene: 1, vessels: [{ id: 1, foam: { volume_liters: .4, overflow_liters: .2 } }] } as Scene,
    });
    const s = new Session(host);
    const foam = () => s.vesselEffects[1]?.find((effect) => effect.kind === "foam");
    await s.submit("stir v2 1s");
    expect(foam()?.foamReplay).toBeUndefined();
    expect(s.replayLatestAnimation()).toBe(1);
    const replay = foam()?.foamReplay;
    expect(replay).toBeDefined();
    expect(s.replayLatestAnimation()).toBe(1);
    expect(foam()?.foamReplay).not.toBe(replay);
    expect(run).toHaveBeenCalledTimes(1);
    expect(s.position).toBe(1);
  });

  it("replays a result's recorded visuals without running another command", async () => {
    const host = new FakeHost();
    const run = vi.spyOn(host, "runScript").mockResolvedValueOnce({
      steps: [{ operator: {}, events: [{ event: "precipitated", vessel: 0, species: "AgCl", moles: 0.01 }],
        rendered: ["v1: a precipitate formed"] }],
      scene: { scene: 1, vessels: [{ id: 0, label: "beaker", solids: [] }] } as unknown as Scene,
    });
    const session = new Session(host);
    await session.submit("wait 1s");
    const original = session.vesselEffects[0]?.[0];
    const entries = session.feed.length;
    session.vesselEffects = {};

    expect(session.canReplayAnimation).toBe(true);
    expect(session.replayLatestAnimation()).toBe(0);
    expect(session.vesselEffects[0]).toEqual([{ ...original, at: expect.any(Number) }]);
    expect(run).toHaveBeenCalledTimes(1);
    expect(session.commandLog).toEqual(["wait 1s"]);
    expect(session.feed).toHaveLength(entries);

    await session.jumpTo(0);
    expect(session.canReplayAnimation).toBe(false);
    expect(session.replayLatestAnimation()).toBeNull();
    expect(session.vesselEffects).toEqual({});
  });

  it("a step with no derivable ionic form leaves the strip molecular", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [
        {
          operator: {},
          events: [{ event: "reaction_occurred", vessel: 0, equation: "2 Mg + O2 → 2 MgO" }],
          rendered: ["v1: 2 Mg + O2 → 2 MgO"],
          ionic: [],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    s.register = "lv2";
    await s.submit("ignite v1");
    expect(s.lastEquation).toBe("2 Mg + O2 → 2 MgO");
    expect(s.lastIonic).toBeNull();
    expect(s.lastSpectators).toBeNull();
  });

  it("a later reaction without an ionic form does not keep the previous one", async () => {
    const host = new FakeHost();
    let call = 0;
    host.runScript = async () => {
      call += 1;
      return {
        steps: [
          call === 1
            ? {
                operator: {},
                events: [{ event: "reaction_occurred", vessel: 0, equation: "AgNO3 + NaCl → AgCl + NaNO3" }],
                rendered: ["v1: AgNO3 + NaCl → AgCl + NaNO3"],
                ionic: [
                  {
                    vessel: 0,
                    basis: "precipitation",
                    reactants: [],
                    products: [],
                    spectators: [],
                    equation: "Ag⁺(aq) + Cl⁻(aq) → AgCl(s)",
                  },
                ],
              }
            : {
                operator: {},
                events: [{ event: "reaction_occurred", vessel: 1, equation: "2 Mg + O2 → 2 MgO" }],
                rendered: ["v2: 2 Mg + O2 → 2 MgO"],
              },
        ],
        scene: { scene: 1, vessels: [] } as Scene,
      };
    };
    const s = new Session(host);
    s.register = "lv2";
    await s.submit("add v1 AgNO3 1.7g");
    expect(s.lastIonic?.equation).toBe("Ag⁺(aq) + Cl⁻(aq) → AgCl(s)");
    await s.submit("ignite v2");
    expect(s.lastEquation).toBe("2 Mg + O2 → 2 MgO");
    expect(s.lastIonic).toBeNull();
  });

  describe("journal solver sources", () => {
    it("turns off inline routing prose before running chemistry at any level", async () => {
      const host = new FakeHost();
      const session = new Session(host);
      await session.connect();
      await session.setRegister("lv3");
      expect(host.calls.filter((call) => call.startsWith("routing:"))).toEqual(["routing:false"]);
    });

    it("still opens when an older engine lacks the narration control", async () => {
      class OldEngine extends FakeHost {
        async setAnnounceRouting(): Promise<void> {
          throw new Error("unknown command set_announce_routing");
        }
      }
      const session = new Session(new OldEngine());
      await session.connect();
      expect(session.engineReady).toBe(true);
    });
  });

  /**
   * GUI-128. The runner asks the BENCH how long to wait, because the bench
   * is what knows whether the line just submitted put anything on the
   * stage.
   */
  describe("how long the bench wants before the next line", () => {
    it("asks for nothing on a bench nothing has happened to", () => {
      expect(new Session(new FakeHost()).settleMs()).toBe(0);
    });

    it("asks for the remainder of THAT EFFECT's window", () => {
      const s = new Session(new FakeHost());
      s.vesselEffects = { 0: [{ kind: "burst", at: Date.now(), magnitude: 1 }] };
      const wanted = s.settleMs();
      expect(wanted).toBeGreaterThan(EFFECT_WINDOW_MS.burst! - 200);
      expect(wanted).toBeLessThanOrEqual(EFFECT_WINDOW_MS.burst!);
    });

    it("asks a different amount for a different kind — that is the point", () => {
      // GUI-132. One flat number for every kind was not a judgement, it
      // was the absence of one: the windows were literals in
      // `Vessel.svelte` with nowhere to look a kind's up.
      const at = Date.now();
      const ask = (kind: string) => {
        const s = new Session(new FakeHost());
        s.vesselEffects = { 0: [{ kind, at, magnitude: 1 }] };
        return s.settleMs();
      };
      expect(effectWindowMs("bubble-ride")).toBeGreaterThan(effectWindowMs("dissolve"));
      expect(ask("bubble-ride")).toBeGreaterThan(ask("dissolve"));
    });

    it("prefers the engine's own duration over the table", () => {
      // The table is a fallback for a kind, exactly as it is in the
      // drawing: a modelled lifetime beats a default every time.
      const s = new Session(new FakeHost());
      s.vesselEffects = { 0: [{ kind: "dissolve", at: Date.now(), durationMs: 6000, magnitude: 1 }] };
      expect(s.settleMs()).toBeGreaterThan(EFFECT_WINDOW_MS.dissolve! + 1000);
    });

    it("asks for nothing once the window has already passed", () => {
      // A step that only moved a number leaves the newest effect older
      // than the window, so the run stays brisk rather than honouring an
      // animation the previous line started.
      const s = new Session(new FakeHost());
      s.vesselEffects = {
        0: [{ kind: "foam", at: Date.now() - effectWindowMs("foam") - 500, magnitude: 1 }],
      };
      expect(s.settleMs()).toBe(0);
    });

    it("reads the newest effect on any vessel, not the first it finds", () => {
      const s = new Session(new FakeHost());
      s.vesselEffects = {
        0: [{ kind: "foam", at: Date.now() - effectWindowMs("foam") - 9000, magnitude: 1 }],
        1: [{ kind: "burst", at: Date.now(), magnitude: 1 }],
      };
      expect(s.settleMs()).toBeGreaterThan(0);
    });
  });

  it("hazard events attach to the observation; a veto reads as a refusal", async () => {
    const host = new FakeHost();
    host.runScript = async (script: string) => ({
      steps: [
        {
          operator: {},
          events: [
            {
              event: "hazard_warning",
              severity: "danger",
              hazard: "chloramine gas",
              real_world: "bleach and ammonia make a gas that hurts to breathe",
            },
            { event: "safety_veto", reason: "this the bench will not do" },
          ],
          rendered: [`did: ${script}`],
        },
      ],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host);
    await s.submit("add v1 NaOCl 10mL");
    const observation = s.feed.find((f) => f.text.startsWith("did:"));
    expect(observation?.warnings).toEqual(["danger — chloramine gas — bleach and ammonia make a gas that hurts to breathe"]);
    expect(s.feed.some((f) => f.kind === "refusal" && f.text.includes("will not do"))).toBe(
      true,
    );
  });

  it("a step carrying charts renders them into the feed", async () => {
    const host = new FakeHost();
    const base = host.runScript.bind(host);
    host.runScript = async (script: string) => {
      const result = await base(script);
      (result.steps[0] as Record<string, unknown>).charts = [
        {
          title: "titration",
          x: { label: "volume", unit: "mL" },
          y: { label: "pH" },
          series: [{ kind: "line", name: "pH", points: [[0, 1]] }],
          provenance: "PHREEQC",
        },
      ];
      return result;
    };
    const s = new Session(host);
    await s.submit("titrate v1 NaOH 0.1M");
    const chart = s.feed.find((f) => f.kind === "chart");
    expect(chart?.chart?.title).toBe("titration");
  });

  it("a failed command is not logged and cannot be undone into", async () => {
    const host = new FakeHost();
    host.runScript = async () => {
      throw new Error("no such species");
    };
    const s = new Session(host);
    await s.submit("add v1 unobtainium 1g");
    expect(s.commandLog).toEqual([]);
    expect(s.feed.at(-1)!.kind).toBe("error");
  });

  it("resumes a guided lesson on its saved bench without replaying its own steps", async () => {
    const storage = new FakeStorage();
    const first = new Session(new FakeHost(), storage);
    first.startLesson("resume-sample", "# Prepare the sample\nregister lv2\nadd v1 water 20mL\n# Observe it\nlook v1");

    const reopened = new Session(new FakeHost(), storage);
    await reopened.connect();
    expect(reopened.lessonNextCommand).toBe("register lv2");
    await reopened.lessonNext();
    expect(reopened.lessonNextCommand).toBe("add v1 water 20mL");
    await reopened.lessonNext();
    await reopened.submit("wait 1s");

    const host = new FakeHost();
    const resumed = new Session(host, storage);
    await resumed.connect();
    expect(resumed.commandLog).toEqual(["add v1 water 20mL", "wait 1s"]);
    expect(resumed.register).toBe("lv2");
    expect(resumed.lessonNextCommand).toBe("look v1");
    expect(resumed.lessonDeviation).toBe(1);
    expect(resumed.lessonEvidence).toContain("did: add v1 water 20mL");
    expect(host.calls.filter((call) => call.startsWith("run:"))).toEqual([]);
    await resumed.lessonNext();
    expect(resumed.lesson).toBeNull();
    expect(resumed.completedMissions.has("resume-sample")).toBe(true);

    const finished = new Session(new FakeHost(), storage);
    await finished.connect();
    expect(finished.lesson).toBeNull();
    expect(finished.completedMissions.has("resume-sample")).toBe(true);
  });

  it("does not revive an abandoned lesson", async () => {
    const storage = new FakeStorage();
    const before = new Session(new FakeHost(), storage);
    before.startLesson("abandon-sample", "add v1 water 20mL");
    before.exitLesson();
    const after = new Session(new FakeHost(), storage);
    await after.connect();
    expect(after.lesson).toBeNull();
    expect(after.completedMissions.has("abandon-sample")).toBe(false);
  });

  it("clears the journal and active lesson when the user clears the bench", async () => {
    const storage = new FakeStorage();
    const session = new Session(new FakeHost(), storage);
    session.startLesson("clear-sample", "add v1 water 20mL\nlook v1");
    await session.lessonNext();
    session.addUserNote("This note belongs to the old bench.");
    await session.clear({ journalNotice: false });
    expect(session.commandLog).toEqual([]);
    expect(session.feed).toEqual([]);
    expect(session.lesson).toBeNull();
    expect(session.clearable).toBe(false);
    expect(storage.getItem("kero.session.v1")).toBeNull();
  });

  it("autosaves, and a reloaded session replays back to the same bench", async () => {
    const storage = new FakeStorage();
    const host = new FakeHost();
    const s1 = new Session(host, storage);
    await s1.submit("add v1 water 100mL");
    await s1.submit("register lv2");
    await s1.submit("add v1 NaCl 1g");
    await s1.undo();

    // "Reload": a fresh session over the same storage.
    const host2 = new FakeHost();
    const s2 = new Session(host2, storage);
    await s2.connect();
    expect(s2.commandLog).toEqual(["add v1 water 100mL", "add v1 NaCl 1g"]);
    expect(s2.position).toBe(1);
    expect(s2.register).toBe("lv2");
    // v2 saves carry the engine snapshot: restored in ONE call, no replay.
    expect(host2.calls).toContain("register:lv2");
    expect(host2.calls.some((c) => c.startsWith("restore:snap@"))).toBe(true);
    expect(host2.calls.some((c) => c.startsWith("run:"))).toBe(false);
    expect(s2.feed.some((f) => f.text.includes("instantly"))).toBe(true);
  });

  it("a v1 save (no snapshot) still restores, by replay", async () => {
    const storage = new FakeStorage();
    storage.setItem(
      "kero.session.v1",
      JSON.stringify({ log: ["add v1 water 100mL"], position: 1, register: "lv1" }),
    );
    const host = new FakeHost();
    const s = new Session(host, storage);
    await s.connect();
    expect(host.calls).toContain("run:add v1 water 100mL");
    expect(s.position).toBe(1);
  });

  it("a stale snapshot token falls back to replay, not a broken bench", async () => {
    const storage = new FakeStorage();
    storage.setItem(
      "kero.session.v1",
      JSON.stringify({
        log: ["add v1 water 100mL"],
        position: 1,
        register: "lv1",
        snapshot: "snap@from-an-older-engine",
      }),
    );
    const host = new FakeHost();
    host.restore = async () => {
      throw new Error("the snapshot did not parse");
    };
    const s = new Session(host, storage);
    await s.connect();
    expect(host.calls).toContain("run:add v1 water 100mL");
    expect(s.position).toBe(1);
    expect(s.feed.some((f) => f.text.includes("replayed"))).toBe(true);
  });

  describe("engine-owned historical recipe migration", () => {
    const oldBlue = "add v1 watercolour_blue 100g";
    const pinnedBlue = "add v1 watercolour_blue@1 100g";
    const oldYellow = "add v1 legacy-yellow-alias 10g";
    const pinnedYellow = "add v1 watercolour_yellow@1 10g";

    function migrationHost() {
      const host = new FakeHost();
      host.parseLegacy = async (line) => {
        // Transport fixture only: native controls establish the archive's
        // actual names, historical defaults and unit conversions.
        host.calls.push(`legacy:${line}`);
        const canonical = line === oldBlue ? pinnedBlue : line === oldYellow ? pinnedYellow : line;
        return { ok: true, canonical };
      };
      return host;
    }

    function saved(storage: FakeStorage, log: string[], position = log.length, snapshot?: string) {
      const raw = JSON.stringify({ log, position, register: "lv1", snapshot });
      storage.setItem("kero.session.v1", raw);
      return raw;
    }

    it("migrates replay, export and undo without migrating newly typed commands", async () => {
      const storage = new FakeStorage();
      saved(storage, [oldBlue, "add v1 NaCl 1g", "add v1 H2O 10mL"]);
      const host = migrationHost();
      host.parse = async () => ({ ok: false, error: "the current default cannot parse this old input" });
      const session = new Session(host, storage);
      await session.connect();
      const expected = [pinnedBlue, "add v1 NaCl 1g", "add v1 H2O 10mL"];
      expect(session.commandLog).toEqual(expected);
      expect(session.exportLab()).toBe(expected.join("\n") + "\n");
      expect(host.calls).toContain(`run:${expected.join("\n")}`);
      expect(JSON.parse(storage.getItem("kero.session.v1")!).log).toEqual(expected);
      await session.undo();
      expect(host.calls).toContain(`run:${expected.slice(0, 2).join("\n")}`);
      await session.redo();
      const migrations = host.calls.filter((call) => call.startsWith("legacy:")).length;
      expect(await session.submit("add v1 watercolour_blue 1g")).toBe(true);
      expect(host.calls).toContain("run:add v1 watercolour_blue 1g");
      expect(host.calls.filter((call) => call.startsWith("legacy:"))).toHaveLength(migrations);
    });

    it("preflights and persists undone future commands before an instant snapshot restore", async () => {
      const storage = new FakeStorage();
      saved(storage, [oldBlue, oldYellow, pinnedYellow], 1, "historical-snapshot");
      const host = migrationHost();
      const session = new Session(host, storage);
      await session.connect();
      expect(session.commandLog).toEqual([pinnedBlue, pinnedYellow, pinnedYellow]);
      expect(session.position).toBe(1);
      expect(host.calls).toContain("restore:historical-snapshot");
      expect(host.calls.some((call) => call.startsWith("run:"))).toBe(false);
      expect(host.calls.indexOf(`legacy:${pinnedYellow}`)).toBeLessThan(host.calls.indexOf("restore:historical-snapshot"));
      expect(JSON.parse(storage.getItem("kero.session.v1")!).log).toEqual(session.commandLog);
      await session.redo();
      expect(host.calls).toContain(`run:${pinnedBlue}\n${pinnedYellow}`);
    });

    it("replays migrated commands when an old snapshot is incompatible", async () => {
      const storage = new FakeStorage();
      saved(storage, [oldBlue, oldYellow], 2, "stale-snapshot");
      const host = migrationHost();
      host.restore = async (snapshot) => {
        host.calls.push(`restore:${snapshot}`);
        throw new Error("old snapshot");
      };
      const session = new Session(host, storage);
      await session.connect();
      expect(host.calls).toContain(`run:${pinnedBlue}\n${pinnedYellow}`);
      expect(session.commandLog).toEqual([pinnedBlue, pinnedYellow]);
    });

    it("preserves the entire raw save when an undone future command refuses migration", async () => {
      const storage = new FakeStorage();
      const raw = saved(storage, [oldBlue, "unknown historical recipe"], 1, "valid-snapshot");
      const host = migrationHost();
      const parse = host.parseLegacy.bind(host);
      host.parseLegacy = async (line) => line.startsWith("unknown")
        ? { ok: false, error: "historical recipe unavailable" } : parse(line);
      const session = new Session(host, storage);
      await session.connect();
      expect(host.calls.some((call) => /^(run:|restore:|reset$)/.test(call))).toBe(false);
      expect(session.commandLog).toEqual([]);
      expect(session.position).toBe(0);
      expect(storage.getItem("kero.session.v1")).toBe(raw);
      session.addUserNote("new observations must not overwrite the original save");
      expect(storage.getItem("kero.session.v1")).toBe(raw);
      expect(session.feed.some((entry) => entry.status === "restore-failed")).toBe(true);
      await session.clear();
      session.addUserNote("a deliberately cleared bench can save again");
      expect(JSON.parse(storage.getItem("kero.session.v1")!).notes[0].text)
        .toBe("a deliberately cleared bench can save again");
    });

    it("fails closed on a host without historical parsing", async () => {
      const storage = new FakeStorage();
      const raw = saved(storage, [oldBlue], 1, "valid-snapshot");
      const host = new FakeHost();
      Object.defineProperty(host, "parseLegacy", { value: undefined });
      const session = new Session(host, storage);
      await session.connect();
      expect(host.calls.some((call) => /^(run:|restore:|reset$)/.test(call))).toBe(false);
      expect(session.commandLog).toEqual([]);
      expect(storage.getItem("kero.session.v1")).toBe(raw);
    });

    it.each([undefined, "", "\n", "add v1 water 1g\ninspect", "\0", 42])(
      "preserves the save when the engine returns invalid canonical history (%s)", async (canonical) => {
        const storage = new FakeStorage();
        const raw = saved(storage, [oldBlue]);
        const host = new FakeHost();
        // Simulate a malformed wire response despite the static host type.
        host.parseLegacy = async () => ({ ok: true, canonical: canonical as string });
        const session = new Session(host, storage);
        await session.connect();
        expect(host.calls.some((call) => /^(run:|restore:|reset$)/.test(call))).toBe(false);
        expect(storage.getItem("kero.session.v1")).toBe(raw);
      },
    );

    it.each([null, 42, "", "add v1 water 1g\ninspect"])(
      "preserves malformed historical command entries (%s)", async (entry) => {
        const storage = new FakeStorage();
        const raw = saved(storage, [entry as string], 1, "valid-snapshot");
        const host = new FakeHost();
        const session = new Session(host, storage);
        await session.connect();
        expect(host.calls.some((call) => /^(run:|restore:|reset$)/.test(call))).toBe(false);
        expect(storage.getItem("kero.session.v1")).toBe(raw);
      },
    );

    it("preserves the save when the historical parser throws", async () => {
      const storage = new FakeStorage();
      const raw = saved(storage, [oldBlue]);
      const host = new FakeHost();
      host.parseLegacy = async () => { throw new Error("legacy endpoint unavailable"); };
      const session = new Session(host, storage);
      await session.connect();
      expect(host.calls.some((call) => /^(run:|restore:|reset$)/.test(call))).toBe(false);
      expect(storage.getItem("kero.session.v1")).toBe(raw);
    });

    it("preserves a valid save and clears partial state when migrated replay refuses", async () => {
      const storage = new FakeStorage();
      const raw = saved(storage, [oldBlue]);
      const host = migrationHost();
      host.runScript = async (script) => {
        host.calls.push(`run:${script}`);
        throw new Error("historical equilibrium is unavailable");
      };
      const session = new Session(host, storage);
      await session.connect();
      expect(host.calls).toContain(`run:${pinnedBlue}`);
      expect(host.calls).toContain("reset");
      expect(session.commandLog).toEqual([]);
      expect(session.position).toBe(0);
      expect(storage.getItem("kero.session.v1")).toBe(raw);
      session.addUserNote("failure does not overwrite the original");
      expect(storage.getItem("kero.session.v1")).toBe(raw);
      expect(session.feed.some((entry) => entry.status === "restored")).toBe(false);
    });
  });

  it("a corrupt save is dropped, never wedging the bench", async () => {
    const storage = new FakeStorage();
    storage.setItem("kero.session.v1", "{not json");
    const s = new Session(new FakeHost(), storage);
    await s.connect();
    expect(s.commandLog).toEqual([]);
    expect(storage.getItem("kero.session.v1")).toBeNull();
  });

  it("clear empties the bench and the save; jumpTo(0) keeps the future", async () => {
    const storage = new FakeStorage();
    const host = new FakeHost();
    const s = new Session(host, storage);
    await s.submit("add v1 water 100mL");
    await s.jumpTo(0);
    expect(s.commandLog).toHaveLength(1); // redo still possible
    await s.clear();
    expect(s.commandLog).toEqual([]);
    expect(storage.getItem("kero.session.v1")).toBeNull();
    expect(host.calls.at(-2)).toBe("reset");
  });

  it("clear takes the last bench's effects with it", async () => {
    const s = new Session(new FakeHost());
    await s.submit("add v1 water 100mL");
    s.vesselEffects = { 0: [{ kind: "boil", at: Date.now(), phase: { atK: 376.7 } } as never] };
    await s.clear();
    expect(s.vesselEffects).toEqual({});
  });

  it("parse validates without executing; register lines are session grammar", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    expect(await s.parse("boom v9")).toEqual({ ok: false, error: "no such verb" });
    expect(await s.parse("register lv3")).toEqual({ ok: true });
    expect(await s.parse("   ")).toEqual({ ok: true });
    // Only the real command reached the engine.
    expect(host.calls).toEqual(["parse:boom v9"]);
  });

  it("keeps the active bench when Open encounters a safety veto", async () => {
    const host = new FakeHost();
    const prepareScript = vi.fn<NonNullable<EngineHost["prepareScript"]>>().mockResolvedValue({
      scene: { scene: 1, vessels: [] }, snapshot: "temporary", register: "lv1",
      steps: [
        { operator: {}, canonical: "add v1 water 20mL", events: [], rendered: [] },
        { operator: {}, source_line: 3, canonical: "add v1 NaCl 2g",
          events: [{ event: "safety_veto", reason: "refused" }], rendered: [] },
      ],
    });
    const s = new Session(Object.assign(host, { prepareScript }));
    await s.submit("add v1 water 100mL");
    s.addUserNote("Keep this note");
    const feed = [...s.feed];
    await expect(s.openLab("failed.lab", "add v1 water 20mL\n# note\nadd v1 NaCl 2g"))
      .rejects.toThrow("failed.lab:3 — refused");
    expect(host.calls.some((call) => call.startsWith("restore:"))).toBe(false);
    expect(s.commandLog).toEqual(["add v1 water 100mL"]);
    expect(s.position).toBe(1);
    expect(s.feed).toEqual(feed);
    expect(s.busy).toBe(false);
  });

  it("opens a portable cursor with its own notes and preserves the redo tail", async () => {
    const host = new FakeHost();
    const scene: Scene = { scene: 1, vessels: [] };
    const prepareScript = vi.fn<NonNullable<EngineHost["prepareScript"]>>(async (script) => ({
      scene, snapshot: script.includes("NaCl") ? "future" : "cursor", register: "lv2",
      steps: script.split("\n").filter((line) => line.startsWith("add")).map((canonical) => ({
        operator: {}, canonical, events: [], rendered: [canonical],
      })),
    }));
    const s = new Session(Object.assign(host, { prepareScript }));
    await s.submit("add v1 water 100mL");
    s.addUserNote("Old note");
    const note = { createdAt: "2026-12-06T10:00:00Z", text: "New note" };
    await s.openLab("test.kerolab", "add v1 water 20mL\nadd v1 NaCl 1g", {
      position: 1, register: "lv2", notes: [note],
    });
    expect(host.calls).toContain("restore:cursor");
    expect(host.calls).not.toContain("restore:future");
    expect(s.commandLog).toEqual(["add v1 water 20mL", "add v1 NaCl 1g"]);
    expect(s.position).toBe(1);
    expect(s.feed.filter(({ kind }) => kind === "user-note")).toEqual([{ kind: "user-note", ...note }]);
    await s.redo();
    expect(s.position).toBe(2);
  });

  it("uses only reported endpoints for the concentration sweep and holds the bench at its cursor", async () => {
    const host = new FakeHost();
    const previewTitration = vi.fn<NonNullable<EngineHost["previewTitration"]>>()
      .mockResolvedValueOnce({ events: [{ event: "titrated", endpoint_reached: true, total_volume: 0.008 }], charts: [] })
      .mockResolvedValueOnce({ events: [{ event: "titrated", endpoint_reached: false, total_volume: 0.1 }], charts: [] })
      .mockResolvedValueOnce({ events: [], charts: [] });
    const s = new Session(Object.assign(host, { previewTitration }));
    await s.submit("add v1 water 100mL");
    const feed = [...s.feed];
    const scene = s.scene;
    const study = await s.studyTitration({ vessel: 0, titrant: "NaOH", molarity: 0.25, incrementMl: 1, targetPh: 7, maxSteps: 100 }, "molarity", 0.25, 0.75, 3);
    expect(study).toEqual({ position: 1, source: ["add v1 water 100mL"], rows: [
      { value: 0.25, endpointMl: 8, reached: true },
      { value: 0.5, endpointMl: null, reached: false },
      { value: 0.75, endpointMl: null, reached: null },
    ] });
    expect(s.feed).toEqual(feed);
    expect(s.scene).toBe(scene);
    expect(s.busy).toBe(false);
  });

  it("varies the dose size with concentration held fixed on each preview", async () => {
    const host = new FakeHost();
    const previewTitration = vi.fn<NonNullable<EngineHost["previewTitration"]>>()
      .mockResolvedValue({ events: [], charts: [] });
    const parse = vi.spyOn(host, "parse");
    const s = new Session(Object.assign(host, { previewTitration }));
    await s.studyTitration({ vessel: 0, titrant: "NaOH", molarity: 0.1, incrementMl: 0.5, targetPh: 7, maxSteps: 100 }, "incrementMl", 0.5, 1, 2);
    expect(parse.mock.calls.map(([line]) => line)).toEqual([
      "titrate v1 NaOH 0.1M 0.5mL until ph 7 max 100",
      "titrate v1 NaOH 0.1M 1mL until ph 7 max 100",
    ]);
    expect(s.position).toBe(0);
  });

  it("importLab composes onto the bench, skips comments, stops at a bad line", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.importLab("demo.lab", "# a demo\nadd v1 water 100mL\n\nadd v1 NaCl 1g\n");
    expect(s.commandLog).toEqual(["add v1 water 100mL", "add v1 NaCl 1g"]);
    expect(s.feed.at(-1)!.text).toContain("demo.lab finished");

    // A rejected line stops the walk and names the line number.
    host.runScript = async () => {
      throw new Error("no");
    };
    await s.importLab("bad.lab", "# comment\nboom v9\nadd v1 water 1mL\n");
    expect(s.commandLog).toHaveLength(2);
    expect(s.feed.at(-1)!.text).toContain("bad.lab:2");
  });

  it("inspect opens register-dependent detail and refreshes after steps", async () => {
    const host = new FakeHost();
    const s = new Session(host);
    await s.inspect(0);
    expect(s.inspector).toEqual({ vessel: 0, lines: ["vessel 0 detail"] });
    host.calls.length = 0;
    await s.submit("add v1 NaCl 1g");
    expect(host.calls).toContain("inspect:0");
  });
});

describe("one outcome, one write (GUI-080 case transaction)", () => {
  /** Storage that can promote a batch, and counts how many saves it made. */
  class BatchStorage implements StorageLike {
    map = new Map<string, string>();
    saves = 0;
    getItem(k: string) { return this.map.get(k) ?? null; }
    setItem(k: string, v: string) { this.saves += 1; this.map.set(k, v); }
    removeItem(k: string) { this.saves += 1; this.map.delete(k); }
    setItems(changes: Readonly<Record<string, string>>) {
      this.saves += 1;
      for (const [k, v] of Object.entries(changes)) this.map.set(k, v);
    }
  }

  it("records the completion and replenishes the stockroom in a single save", () => {
    const storage = new BatchStorage();
    const session = new Session(new FakeHost(), storage, "story");
    storage.saves = 0;

    session.markMissionDone("first-warmth");

    // The point of the transaction: not two writes with a window between
    // them where the stockroom is spent and the mission is not recorded.
    expect(storage.saves).toBe(1);
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);
    expect(JSON.parse(storage.map.get("kero.story-stock.v1")!)).toEqual({});
  });

  it("still records both facts on storage that cannot batch", () => {
    const storage = new FakeStorage();
    const session = new Session(new FakeHost(), storage, "story");

    session.markMissionDone("first-warmth");

    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);
    expect(JSON.parse(storage.map.get("kero.story-stock.v1")!)).toEqual({});
  });

  it("keeps the session usable when the commit throws", () => {
    const storage = new BatchStorage();
    storage.setItems = () => { throw new Error("quota"); };
    const session = new Session(new FakeHost(), storage, "story");

    expect(() => session.markMissionDone("first-warmth")).not.toThrow();
    // In memory the mission is done for this visit; only the record is lost.
    expect(session.completedMissions.has("first-warmth")).toBe(true);
  });

  it("does not touch the Story stockroom from Sandbox", () => {
    const storage = new BatchStorage();
    const session = new Session(new FakeHost(), storage, "sandbox");
    storage.saves = 0;

    session.markMissionDone("first-warmth");

    expect(storage.map.has("kero.story-stock.v1")).toBe(false);
    expect(storage.saves).toBe(1);
  });

  it("hands the closing mission its case award, and every replay none", () => {
    const storage = new BatchStorage();
    const session = new Session(new FakeHost(), storage, "story");
    session.markMissionDone("first-warmth");
    session.markMissionDone("one-thing-at-a-time");

    // A narration-only lesson finishes the moment it starts, which is enough
    // to exercise the completion path without driving the engine.
    session.startLesson("silver-and-salt", "# the last lead closes the case\n");
    expect(session.missionDebrief?.caseAward).toBe("measure:uvvis");
    expect(session.missionDebrief?.firstCompletion).toBe(true);

    session.closeMissionDebrief();
    session.startLesson("silver-and-salt", "# walked again for the notebook\n");
    // The award was earned once. A replay is a replay.
    expect(session.missionDebrief?.caseAward).toBeNull();
    expect(session.missionDebrief?.firstCompletion).toBe(false);
  });

  it("gives no award while a core lead is still open", () => {
    const storage = new BatchStorage();
    const session = new Session(new FakeHost(), storage, "story");
    session.markMissionDone("first-warmth");
    session.markMissionDone("never-mix");

    session.startLesson("silver-and-salt", "# two core leads secured, not three\n");
    expect(session.missionDebrief?.caseAward).toBeNull();
  });
});

describe("transactional mission outcomes (WORLD-006)", () => {
  /** Storage that can be made to fail, and counts what it accepted. */
  class FlakyStorage implements StorageLike {
    map = new Map<string, string>();
    saves = 0;
    failing = false;
    getItem(k: string) { return this.map.get(k) ?? null; }
    setItem(k: string, v: string) {
      if (this.failing) throw new Error("quota");
      this.saves += 1;
      this.map.set(k, v);
    }
    removeItem(k: string) { this.map.delete(k); }
    setItems(changes: Readonly<Record<string, string>>) {
      if (this.failing) throw new Error("quota");
      this.saves += 1;
      for (const [k, v] of Object.entries(changes)) this.map.set(k, v);
    }
  }

  it("holds a failed commit and lands it with the next one", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");

    storage.failing = true;
    session.markMissionDone("first-warmth");
    // In memory the mission is done; on disk nothing is.
    expect(session.completedMissions.has("first-warmth")).toBe(true);
    expect(storage.map.has("kero.missions.done.v1")).toBe(false);
    expect(session.progressUnsaved).toBe(true);

    // Space frees up, and the next completion carries the lost one with it.
    storage.failing = false;
    session.markMissionDone("one-thing-at-a-time");
    expect(session.progressUnsaved).toBe(false);
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual([
      "first-warmth",
      "one-thing-at-a-time",
    ]);
  });

  it("retries on demand, and a redundant retry is harmless", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");

    storage.failing = true;
    session.markMissionDone("first-warmth");
    expect(session.retryPendingWrite()).toBe(false);

    storage.failing = false;
    expect(session.retryPendingWrite()).toBe(true);
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);

    // Absolute values, so writing again writes the same bytes. This is what
    // makes a retry safe without reasoning about what already landed.
    const after = storage.saves;
    expect(session.retryPendingWrite()).toBe(true);
    expect(storage.saves).toBe(after);
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);
  });

  it("keeps the stockroom and the completion together across the failure", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");

    storage.failing = true;
    session.markMissionDone("first-warmth");
    storage.failing = false;
    session.retryPendingWrite();

    // The two halves of one outcome arrive together or not at all — never a
    // spent stockroom beside a mission that was never recorded.
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);
    expect(JSON.parse(storage.map.get("kero.story-stock.v1")!)).toEqual({});
  });

  it("rejects a double claim: the same mission commits once", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");
    session.markMissionDone("first-warmth");
    const after = storage.saves;

    session.markMissionDone("first-warmth");
    session.markMissionDone("first-warmth");

    expect(storage.saves).toBe(after);
    expect(JSON.parse(storage.map.get("kero.missions.done.v1")!)).toEqual(["first-warmth"]);
  });

  it("commits only after the engine's evaluation, never on entering the mission", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");

    // A mission with an outcome contract and real work to do: starting it
    // must record nothing, because nothing has been evaluated.
    session.startLesson("silver-and-salt", "chromatograph v1\n");
    expect(storage.map.has("kero.missions.done.v1")).toBe(false);
    expect(session.completedMissions.size).toBe(0);
  });

  it("says progress is unsaved only while it actually is", () => {
    const storage = new FlakyStorage();
    const session = new Session(new FakeHost(), storage, "story");
    expect(session.progressUnsaved).toBe(false);
    storage.failing = true;
    session.markMissionDone("first-warmth");
    expect(session.progressUnsaved).toBe(true);
    storage.failing = false;
    session.retryPendingWrite();
    expect(session.progressUnsaved).toBe(false);
  });
});

describe("the catalog is asked, not computed (WORLD-003 client migration)", () => {
  class CountingHost extends FakeHost {
    catalogCalls = 0;
    failCatalog = false;
    /** Fail this many asks and then answer: a transient failure, which is
     * the one a retry is for. */
    failFirst = 0;
    async catalog(request: {
      mode?: string;
      completed?: number;
      awarded?: string[];
      mission_kit?: string[];
    }) {
      this.catalogCalls += 1;
      if (this.failFirst > 0) {
        this.failFirst -= 1;
        throw new Error("the engine worker is still booting");
      }
      if (this.failCatalog) throw new Error("engine busy");
      return super.catalog(request);
    }
  }

  it("has the engine's answer before the bench is usable", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    // Awaited during connect, so a learner never sees a moment of empty
    // cabinet that looks like everything being locked.
    expect(host.catalogCalls).toBeGreaterThan(0);
    expect(s.catalog.size).toBeGreaterThan(0);
    expect(s.catalogAccess("water")?.available).toBe(true);
    expect(s.catalogAccess("HCl")?.available).toBe(false);
  });

  it("asks again when a mission's kit changes what is loaned", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    const afterConnect = host.catalogCalls;

    s.startLesson("acid-kit", "add v1 HCl 10mL\n");
    // The automatic refresh waits for engine parsing of the mission kit.
    // Observe its completed answer rather than assuming one microtask is enough.
    await vi.waitFor(() => {
      expect(host.catalogCalls).toBeGreaterThan(afterConnect);
      expect(s.catalogAccess("HCl")?.available).toBe(true);
      expect(s.lesson?.kit).toEqual(["HCl"]);
    });
  });

  it("asks again when a completion changes what is earned", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    const afterConnect = host.catalogCalls;

    s.markMissionDone("first-warmth");
    expect(host.catalogCalls).toBeGreaterThan(afterConnect);
  });

  it("keeps the last answer when the engine cannot be reached", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    const known = s.catalog.size;
    expect(known).toBeGreaterThan(0);

    host.failCatalog = true;
    await s.refreshCatalog();

    // A dropped round trip is not the same as losing your equipment.
    expect(s.catalog.size).toBe(known);
    expect(s.catalogAccess("water")?.available).toBe(true);
  });

  /**
   * The follow-up #599 named and did not fix: the round trip failed, the
   * `catch {}` ate it, and a deployment in that state was broken in
   * silence. Both halves of the answer are pinned here — that it is asked
   * again, and that the asking STOPS and says something true.
   */
  it("asks again before it gives up, and stops at three", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    host.catalogCalls = 0;
    host.failCatalog = true;

    await s.refreshCatalog();

    // Three, not two and not forever. A retry with no last attempt never
    // has to say anything true: it can always claim to be about to work.
    expect(host.catalogCalls).toBe(3);
    expect(s.cabinet).toBe("unanswered");
  });

  it("heals a transient failure without telling the learner about it", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    const quiet = s.feed.length;
    host.failFirst = 2;

    await s.refreshCatalog();

    // A worker still booting its wasm is the transient failure this
    // actually has. It resolves on the third ask, and a learner who was
    // never shown a problem is not shown a recovery from one either.
    expect(s.cabinet).toBe("answered");
    expect(s.catalog.size).toBeGreaterThan(0);
    expect(s.feed.length).toBe(quiet);
  });

  it("writes the failure to the journal, once, with the reason", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    host.failCatalog = true;

    await s.refreshCatalog();
    await s.refreshCatalog();

    const said = s.feed.filter((entry) => entry.status === "cabinet-silent");
    // Once per episode, not once per caller: five call sites would
    // otherwise stack five identical notices down the journal.
    expect(said).toHaveLength(1);
    // The reason is the diagnostic. Without it the entry says a
    // deployment is broken without saying how, which is a prettier
    // version of the silence it replaces.
    expect(said[0]?.text).toContain("engine busy");
    expect(said[0]?.kind).toBe("error");
  });

  it("says so when the cabinet comes back", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    host.failCatalog = true;
    await s.refreshCatalog();
    expect(s.cabinet).toBe("unanswered");

    host.failCatalog = false;
    await s.refreshCatalog();

    expect(s.cabinet).toBe("answered");
    expect(s.feed.filter((entry) => entry.status === "cabinet-answered")).toHaveLength(1);
    // And the next failure is a new episode, so it is reported again.
    host.failCatalog = true;
    await s.refreshCatalog();
    expect(s.feed.filter((entry) => entry.status === "cabinet-silent")).toHaveLength(2);
  });

  it("lets a newer ask abandon an older one mid-retry", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    host.failCatalog = true;

    // Two asks in flight at once, which the sleeps between attempts make
    // possible for the first time. The older one carries the older mode
    // and the older completed count; its answer must not land on top of
    // the newer one, and its failure must not be announced either.
    const stale = s.refreshCatalog();
    host.failCatalog = false;
    await s.refreshCatalog();
    await stale;

    expect(s.cabinet).toBe("answered");
    expect(s.feed.filter((entry) => entry.status === "cabinet-silent")).toHaveLength(0);
  });

  it("returns null for an id the engine has not spoken about", async () => {
    const host = new CountingHost();
    const s = new Session(host, new FakeStorage(), "story");
    await s.connect();
    expect(s.catalogAccess("nothing-like-this")).toBeNull();
  });
});

describe("a wrong answer is spoken, not thrown (WORLD-007 host switch)", () => {
  class AnsweringHost extends FakeHost {
    refusal: import("./host/EngineHost").AnswerRefusal | undefined;
    async questAnswer() {
      return { outputs: [], refusal: this.refusal };
    }
  }

  it("renders the engine's refusal id rather than showing an error", async () => {
    const host = new AnsweringHost();
    host.refusal = { refused: "wrong_guess", alias: "unknown-a", guess: "KCl" };
    const s = new Session(host, new FakeStorage());

    await s.answerUnknown("unknown-a", "KCl");

    const entry = s.feed.at(-1)!;
    // A note, not an error: the engine's contract for a wrong guess is that
    // it is spoken guidance and never a block. Styling it as a failure said
    // the opposite of what the engine meant.
    expect(entry.kind).toBe("note");
    expect(entry.text).toContain("unknown-a");
    expect(entry.text).toContain("KCl");
  });

  it("renders an unknown alias from its own id", async () => {
    const host = new AnsweringHost();
    host.refusal = { refused: "unknown_alias", alias: "nothing-seals-this" };
    const s = new Session(host, new FakeStorage());

    await s.answerUnknown("nothing-seals-this", "NaCl");

    const entry = s.feed.at(-1)!;
    expect(entry.kind).toBe("note");
    expect(entry.text).toContain("nothing-seals-this");
  });

  it("still says something useful for a refusal id it does not know", async () => {
    const host = new AnsweringHost();
    // An engine newer than this client: a tag the client has no rendering
    // for must not produce an empty line.
    host.refusal = { refused: "not-a-shape-this-client-knows" } as never;
    const s = new Session(host, new FakeStorage());

    await s.answerUnknown("unknown-a", "CaCO3");

    expect(s.feed.at(-1)!.text).toContain("CaCO3");
    expect(s.feed.at(-1)!.text.length).toBeGreaterThan(0);
  });

  it("leaves a correct answer's outputs untouched", async () => {
    const host = new AnsweringHost();
    host.refusal = undefined;
    const s = new Session(host, new FakeStorage());

    await s.answerUnknown("unknown-a", "NaCl");

    // No refusal, no outputs: the existing "not it yet" nudge still stands.
    expect(s.feed.at(-1)!.kind).toBe("note");
  });
});

describe("clearing the bench clears the whole bench", () => {
  it("empties the journal, the log and the pinned equation, keeping one note", async () => {
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage());
    await s.submit("add v1 water 100mL");
    s.addUserNote("the solution went cloudy");
    s.lastEquation = "Ag⁺ + Cl⁻ → AgCl";
    expect(s.feed.length).toBeGreaterThan(1);

    await s.clear();

    // The feed was a record of a bench that no longer exists; leaving it
    // standing was the visible half of a clear that did not clear.
    expect(s.feed).toHaveLength(1);
    expect(s.feed[0]!.kind).toBe("note");
    expect(s.commandLog).toEqual([]);
    expect(s.lastEquation).toBeNull();
    expect(s.benchEquations).toEqual([]);
    expect(s.latestResult).toBeNull();
  });

  it("resets bench state the shell holds, like a deployed apparatus", async () => {
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage());
    // The burner stands on the stage; App.svelte, not the session, knows it.
    let burnerOut = true;
    s.registerBenchExtra({ active: () => burnerOut, reset: () => (burnerOut = false) });

    await s.clear();

    expect(burnerOut).toBe(false);
  });

  it("offers itself whenever there is anything to clear, and not after", async () => {
    const host = new FakeHost();
    const s = new Session(host, new FakeStorage());
    expect(s.clearable).toBe(false);

    // Deployed apparatus alone is something to clear — the command log is
    // still empty here, which is exactly the state the button used to
    // refuse to work in.
    let burnerOut = true;
    const unregister = s.registerBenchExtra({ active: () => burnerOut, reset: () => (burnerOut = false) });
    expect(s.clearable).toBe(true);
    await s.clear();
    expect(s.clearable).toBe(false);

    unregister();
    await s.submit("add v1 water 100mL");
    expect(s.clearable).toBe(true);
    await s.clear();
    expect(s.clearable).toBe(false);
  });

  it("pins the equation without the vessel prefix the engine renders around it", async () => {
    class ReactingHost extends FakeHost {
      async runScript(script: string) {
        this.calls.push(`run:${script}`);
        return {
          steps: [{
            operator: {},
            // The event carries the equation bare; the vessel belongs to the
            // PROSE the engine renders around it, and the rail never sees it.
            events: [{
              event: "reaction_occurred",
              vessel: 0,
              equation: "HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑",
            }],
            rendered: ["v1: HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑"],
          }],
          scene: { scene: 1, vessels: [] } as Scene,
        };
      }
    }
    const s = new Session(new ReactingHost(), new FakeStorage());
    s.register = "lv2";
    await s.submit("add v1 vinegar 10mL");
    expect(s.lastEquation).toBe("HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑");
    expect(s.benchEquations[0]).toBe("HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑");
  });

  /**
   * I18N: a command may be typed in the learner's own language, and what
   * the log keeps is the canonical English the engine reports back. A
   * German session must therefore export, save and replay the same script
   * an English one would — the localisation stops at the keyboard.
   */
  it("logs the canonical line the engine understood, not the one that was typed", async () => {
    class GermanHost extends FakeHost {
      async runScript(script: string) {
        this.calls.push(`run:${script}`);
        return {
          steps: [{
            operator: {},
            canonical: "add v1 water 100mL",
            events: [],
            rendered: ["did: add v1 water 100mL"],
          }],
          scene: { scene: 1, vessels: [] } as Scene,
        };
      }
    }
    const s = new Session(new GermanHost(), new FakeStorage());
    await s.submit("zugeben v1 Wasser 100mL");
    expect(s.commandLog).toEqual(["add v1 water 100mL"]);
    expect(s.exportLab()).toBe("add v1 water 100mL\n");
    // And the echo says what the bench heard, so the canonical form is
    // learnable rather than hidden.
    expect(s.feed.filter((f) => f.kind === "command").map((f) => f.text)).toEqual([
      "add v1 water 100mL",
    ]);
  });

  /**
   * I18N: the bench refuses in the learner's language, and the feed shows
   * exactly what it said.
   *
   * Reported from the live German deploy: "many warnings/errors/info
   * strings are NOT showing in German, like 'no vessel v2'". They were not
   * untranslated, they were untranslatable — `BenchError` composed a
   * finished English sentence and the hosts stringified it. The refusal now
   * carries a key and its holes and the host renders it in the session
   * locale; the shell's job is to print that and nothing else.
   *
   * The vessel NAME is the second half of the claim. `v2` identifies a
   * vessel the learner can see, so it survives translation untouched — a
   * refusal that says `kein Gefäß v2` is actionable and one that renamed it
   * would not be.
   */
  it("shows the engine's refusal verbatim, in German, with the vessel name intact", async () => {
    class RefusingHost extends FakeHost {
      async runScript(script: string): Promise<ScriptResult> {
        this.calls.push(`run:${script}`);
        throw new EngineError(
          "kein Gefäß v2 — lege es zuerst mit `new` an; das erzeugt das nächste freie Gefäß",
          "refused",
        );
      }
    }
    const s = new Session(new RefusingHost(), new FakeStorage());
    expect(await s.submit("filter v1 v2")).toBe(false);

    const refusal = s.feed.at(-1)!;
    expect(refusal.kind).toBe("refusal");
    expect(refusal.text).toContain("kein Gefäß");
    expect(refusal.text).toContain("v2");
    expect(refusal.text).not.toContain("no vessel");
    // A refused line is not chemistry that happened: it must not enter the
    // replayable script.
    expect(s.commandLog).toEqual([]);
  });

  /** An older host that reports no canonical line logs what was typed. */
  it("falls back to the typed line when the host does not report one", async () => {
    const s = new Session(new FakeHost(), new FakeStorage());
    await s.submit("add v1 water 100mL");
    expect(s.commandLog).toEqual(["add v1 water 100mL"]);
  });

  /**
   * `discard vN` (kerotakis-core::ops::Operator::Discard).
   *
   * The sentence is the ENGINE's — the German lives in the core catalog,
   * not here — so what the client owes it is a feed line carried through
   * unedited, and the totals kept in a form the disposal station can show
   * back without reading its own prose.
   */
  it("carries the engine's discard line to the feed in German, vessel name intact", async () => {
    const host = new FakeHost();
    host.runScript = async (script: string) => {
      host.calls.push(`run:${script}`);
      return {
        steps: [{
          operator: {},
          events: [{
            event: "discarded",
            vessel: 1,
            into: "waste",
            moles_total: 0.052,
            grams_total: 5.1,
            species: [
              { species: "H2SO4(aq)", moles: 0.05, phase: "aqueous" },
              { species: "NaCl(s)", moles: 0.002, phase: "solid" },
            ],
            materials: ["milk"],
          }],
          rendered: ["v2 → Abfall: 5,100 g (0,052 mol) entsorgt"],
        }],
        scene: { scene: 1, vessels: [] } as Scene,
      };
    };
    const s = new Session(host, new FakeStorage());
    expect(await s.submit("discard v2")).toBe(true);

    expect(s.feed).toContainEqual({
      kind: "line",
      text: "v2 → Abfall: 5,100 g (0,052 mol) entsorgt",
    });
    // Not re-worded, not re-numbered, and not translated a second time:
    // the client renders no discard prose of its own.
    expect(s.feed.filter((entry) => entry.kind === "line").map((entry) => entry.text))
      .toEqual(["v2 → Abfall: 5,100 g (0,052 mol) entsorgt"]);
    // The durable notebook evidence the engine's own line does not replace
    // (see `incidents.ts`) still lands beside it.
    expect(s.feed.some((entry) => entry.kind === "note" && entry.text.includes("5.100 g"))).toBe(true);
    // The receipt the station shows: totals and substances, structured.
    expect(s.lastDiscard).toEqual({
      vessel: 1,
      gramsTotal: 5.1,
      molesTotal: 0.052,
      species: ["H2SO4(aq)", "NaCl(s)"],
      materials: ["milk"],
    });
    // Disposal is chemistry that happened, so it replays like the rest.
    expect(s.commandLog).toEqual(["discard v2"]);
  });

  it("forgets the last disposal when the bench is cleared", async () => {
    const host = new FakeHost();
    host.runScript = async () => ({
      steps: [{
        operator: {},
        events: [{ event: "discarded", vessel: 0, moles_total: 1, grams_total: 18 }],
        rendered: [],
      }],
      scene: { scene: 1, vessels: [] } as Scene,
    });
    const s = new Session(host, new FakeStorage());
    await s.submit("discard v1");
    expect(s.lastDiscard).toMatchObject({ vessel: 0, gramsTotal: 18, species: [], materials: [] });
    await s.clear();
    // An empty bench with a receipt for a vessel that no longer exists is
    // the same lie the feed used to tell after a clear.
    expect(s.lastDiscard).toBe(null);
  });
});

it("records accepted thermal samples across automatic waits and discards a replaced future", async () => {
  const host = new FakeHost();
  const session = new Session(host, new FakeStorage());
  const reading = (seconds: number, celsius: number) => ({
    scene: 1, vessels: [{ id: 0, label: "beaker", elapsed_s: seconds, temperature_k: 273.15 + celsius }],
  }) as Scene;
  session.scene = reading(0, 25);
  let current = reading(0, 40);
  host.scene = async () => current;
  host.runScript = async (line) => {
    if (line === "bad") throw new Error("refusal");
    return { steps: [{ operator: { op: line.split(" ")[0] }, events: [], rendered: [] }], scene: current };
  };
  expect(await session.submit("heat v1 1kJ")).toBe(true);
  current = reading(1, 38);
  expect(await session.submit("wait 1s", {clock: true})).toBe(true);
  expect(await session.submit("bad")).toBe(false);
  expect(session.thermalHistory.map(f => f.readings[0]!.celsius)).toEqual([25, 40, 38]);
  current = reading(0, 40);
  await session.jumpTo(1);
  current = reading(10, 32);
  await session.submit("wait 10s");
  expect(session.thermalHistory.map(f => f.readings[0]!.celsius)).toEqual([25, 40, 32]);
  await session.clear();
  expect(session.thermalHistory).toEqual([]);
});

describe("interval sampling", () => {
  function bench(refuseAt = -1) {
    const host = new FakeHost();
    const session = new Session(host, new FakeStorage());
    const reading = (s: number) => ({
      scene: 1, vessels: [{id: 0, label: "beaker", elapsed_s: s, temperature_k: 300}],
    }) as Scene;
    session.scene = reading(0);
    let elapsed = 0;
    host.runScript = async line => {
      if (elapsed === refuseAt) throw new Error("refusal");
      elapsed += Number(line.slice(5, -1));
      return { steps: [{operator: {op: "wait"}, events: [], rendered: []}], scene: reading(elapsed) };
    };
    return session;
  }
  it("uses ordinary undoable commands and stops before overwriting a future", async () => {
    const s = bench(), signal = new AbortController().signal;
    const steps: number[] = [];
    await s.sampleWait(60, 3, signal, n => steps.push(n));
    expect(steps).toEqual([1, 2, 3]);
    expect(s.commandLog).toEqual(Array(3).fill("wait 60s"));
    expect(s.thermalHistory.map(f => f.readings[0]!.seconds)).toEqual([0, 60, 120, 180]);
    await s.jumpTo(2);
    await s.sampleWait(30, 2, signal, vi.fn());
    expect(s.position).toBe(2);
    expect(s.commandLog).toHaveLength(3);
  });
  it("keeps only accepted intervals after cancellation, interruption or refusal", async () => {
    for (const reason of ["cancel", "edit", "refusal"]) {
      const s = bench(reason === "refusal" ? 5 : -1);
      const controller = new AbortController();
      await s.sampleWait(5, 3, controller.signal, () => {
        if (reason === "cancel") controller.abort();
        if (reason === "edit") s.scene = null;
      });
      expect(s.commandLog).toEqual(["wait 5s"]);
    }
  });
  it("rejects fractional, empty and unbounded runs", async () => {
    const s = bench();
    for (const [seconds, count] of [[0, 5], [Infinity, 2], [1.5, 3], [3601, 2], [60, 61], [2, 1], [1, NaN]] as const) {
      await s.sampleWait(seconds, count, new AbortController().signal, vi.fn());
    }
    expect(s.position).toBe(0);
  });
});
