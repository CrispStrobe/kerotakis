import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { ComponentProps } from "svelte";
import { render } from "svelte/server";
import { compile } from "svelte/compiler";
import Vessel from "./Vessel.svelte";
import type { Effect } from "../magnitudes";
import { INSTRUMENT_READING_MS } from "../magnitudes";
import type { SceneVessel } from "../host/EngineHost";

/**
 * The instrument reading, at a size a phone can read.
 *
 * Owner, from the German deploy: clicking the thermometer shows a
 * thermometer on the vessel "too shortly and too tiny". Both halves are
 * measurable, so both are measured here — the SVG instruments live in a
 * 100-unit viewBox that `clamp(64px, 14vw, …)` gives 64 px on a 390 px
 * phone, which turns their 4.5-unit screen type into under 3 real pixels.
 */
const beaker: SceneVessel = {
  id: 1, label: "beaker", liquid: null, solids: [], bubbling: false,
  boundary: "open", temperature_k: 294.96, pressure_pa: 101325,
  elapsed_s: 0, mass_g: 104.2, words: "a beaker", badges: [],
};

function draw(effects: Effect[], props: Partial<ComponentProps<typeof Vessel>> = {}): string {
  return render(Vessel, { props: { vessel: beaker, register: "lv2", effects, ...props } }).body;
}

const reading = (kind: string, value: number, unit: string): Effect =>
  ({ kind, at: Date.now(), durationMs: INSTRUMENT_READING_MS, magnitude: 0.6, reading: value, unit });

describe("how long an instrument reading stays up", () => {
  it("is one value, long enough to read", () => {
    // 2500 ms is long enough to notice something flickered and not long
    // enough to read it. Anything under six seconds fails this on purpose.
    expect(INSTRUMENT_READING_MS).toBeGreaterThanOrEqual(6000);
  });

  it("is the value the vessel draws with and the session stamps", () => {
    // Split, these disagree and the shorter one silently wins: the drawing
    // window was 2500 ms while the effect itself lived 4000 ms, so no
    // amount of raising one alone would have fixed anything.
    const vesselSource = readSource("./Vessel.svelte");
    for (const instrument of [
      "thermometer", "ph_probe", "balance", "pressure_gauge",
      "volume_meter", "conductivity_meter", "uvvis", "calorimeter", "geiger_counter",
    ]) {
      expect([instrument, vesselSource.includes(`latestEffect("${instrument}", INSTRUMENT_READING_MS)`)])
        .toEqual([instrument, true]);
    }
    expect(readSource("../session.svelte.ts")).toContain("durationMs: INSTRUMENT_READING_MS");
  });
});

describe("the reading a phone can actually read", () => {
  it("lays out the animated liquid canvas beside the glass SVG", () => {
    const drawn = draw([]).replace(/<!--[\s\S]*?-->/g, "");
    expect(drawn).toMatch(/<button class="glassbtn[^>]*>\s*<svg[\s\S]*?<\/svg>\s*<canvas[^>]*aria-hidden="true"/);
    expect(drawn).not.toContain("<foreignObject");
  });

  it("renders a bounded liquid shape for an inspection instead of a clipped rectangle", () => {
    const drawn = draw([{
      kind: "inspect", at: Date.now(), magnitude: 0.5,
      appearance: { liquidRgb: [250, 250, 250], cloudiness: 0.2, bubbling: false },
    }]);
    expect(drawn).toMatch(/<path class="inspection-liquid\b[^"]*" d="[^"]+ A18 18 /);
    expect(drawn).not.toMatch(/<rect class="inspection-liquid\b/);
  });

  it("prints the number in the page's own type, not in viewBox units", () => {
    const drawn = draw([reading("thermometer", 21.81, "°C")]);
    expect(drawn).toContain('class="instrument-readout');
    expect(drawn).toContain('data-instrument="thermometer"');
    expect(drawn).toContain('data-reading="21.8100"');
    expect(drawn).toContain("21.8");
    expect(drawn).toContain("°C");
  });

  it("sizes the glyph and the value in px, above the legibility floor", () => {
    // px, not em: this is the one place on the bench where the number has
    // to survive a 64px-wide vessel, and an em there is whatever the
    // caption's 0.78rem happens to be.
    const source = readSource("./Vessel.svelte");
    expect(source).toMatch(/\.readout-glyph \{ font-size: (2[4-9]|[3-9]\d)px;/);
    expect(source).toMatch(/\.readout-value \{ font-size: (1[1-9]|[2-9]\d)px;/);
    expect(source).toMatch(/\.readout-unit \{[^}]*font-size: (1[1-9]|[2-9]\d)px;/);
  });

  it("shows every instrument the bench can read with", () => {
    const cases: [string, Effect, string][] = [
      ["ph_probe", reading("ph_probe", 3.42, ""), "3.42"],
      ["balance", reading("balance", 104.2, "g"), "104.20"],
      ["pressure_gauge", reading("pressure_gauge", 101.3, "kPa"), "101.3"],
      ["volume_meter", reading("volume_meter", 245, "mL"), "245.0"],
      // "mL" IS this instrument's glyph, so the unit is not printed twice.
      ["conductivity_meter", reading("conductivity_meter", 1280, "µS/cm"), "1,280.0"],
      ["calorimeter", reading("calorimeter", -1.42, "kJ"), "-1.42"],
      ["uvvis", reading("uvvis", 0.482, "AU"), "0.482"],
      ["geiger_counter", reading("geiger_counter", 35.1, "Bq"), "35.10"],
    ];
    for (const [kind, effect, expected] of cases) {
      const drawn = draw([effect]);
      expect([kind, drawn.includes(`data-instrument="${kind}"`)]).toEqual([kind, true]);
      expect([kind, drawn.includes(expected)]).toEqual([kind, true]);
    }
  });

  it("replaces the reading rather than stacking a second one", () => {
    const older = { ...reading("thermometer", 21.81, "°C"), at: Date.now() - 400 };
    const newer = { ...reading("ph_probe", 3.42, ""), at: Date.now() };
    const drawn = draw([older, newer]);
    expect(drawn).toContain('data-instrument="ph_probe"');
    expect(drawn).not.toContain('data-instrument="thermometer"');
    expect(drawn.match(/class="instrument-readout/g)?.length ?? 0).toBe(1);
  });

  it("draws the volume meter as a graduated syringe with a plunger and readout", () => {
    const drawn = draw([reading("volume_meter", 245, "mL")]);
    for (const part of ["barrel", "piston", "handle", "tick", "value"]) {
      expect(drawn).toContain(`class="syringe-${part}`);
    }
  });

  it("does not print a unit that is already the instrument's glyph", () => {
    const drawn = draw([reading("volume_meter", 245, "mL")]);
    expect(drawn).toContain('data-instrument="volume_meter"');
    expect(drawn).not.toContain("readout-unit");
    // …and does print one that is not.
    expect(draw([reading("thermometer", 21.81, "°C")])).toContain("readout-unit");
  });

  it("keeps the thermometer colours scoped to the component drawing the probe", () => {
    const { css } = compile(readSource("./VesselInstruments.svelte"), { generate: "client" });
    for (const [part, colour] of [["stem", "--edge-strong"], ["bulb", "--hot"], ["mercury", "--hot"]]) {
      const rule = css?.code.split(`.therm-${part}`)[1]?.split("}")[0];
      expect(rule).toContain(`fill: var(${colour}`);
    }
  });

  it("draws nothing when no instrument is live", () => {
    expect(draw([])).not.toContain("instrument-readout");
  });

  it("keeps the reading, and its duration, under reduced motion", () => {
    // Duration is information here, not decoration: what reduced motion
    // switches off is the slide-in, not the six seconds.
    const source = readSource("./Vessel.svelte");
    const reduced = source.slice(source.indexOf("@media (prefers-reduced-motion: reduce)"));
    expect(reduced).toContain(".instrument-readout { animation: none; }");
  });
});

describe("persistent electrode authority", () => {
  it("shows only engine-owned potential and surface concentrations", () => {
    const drawn = render(Vessel, { props: {
      vessel: {
        ...beaker,
        electrodes: [{
          label: "working",
          material: "Pt",
          surface_preparation: "polished",
          geometric_area_m2: 2.5e-4,
          roughness: 1.2,
          interfacial_potential_v: 0.315,
          surface_species: [{ reaction_id: "hydrogen", species: "H+", concentration_mol_per_m3: 12.5 }],
        }],
      },
      register: "lv2",
      effects: [],
    } }).body;
    expect(drawn).toContain('data-electrode="working"');
    expect(drawn).toContain('data-potential-v="0.315000"');
    expect(drawn).toContain('data-surface-species="1"');
    expect(drawn).toContain("12.50 mol/m³");
  });

  it("states when potential is unavailable instead of inferring it", () => {
    const drawn = render(Vessel, { props: {
      vessel: { ...beaker, electrodes: [{ label: "working", material: "Pt", geometric_area_m2: 1e-4, roughness: 1 }] },
      register: "lv2",
      effects: [],
    } }).body;
    expect(drawn).toContain("potential unavailable");
    expect(drawn).not.toContain("data-potential-v=");
  });

  it("projects the committed runtime diagnostic without inventing fit or film results", () => {
    const drawn = render(Vessel, { props: {
      vessel: {
        ...beaker,
        electrodes: [{
          label: "working",
          material: "Pt",
          geometric_area_m2: 1e-4,
          roughness: 1,
          diagnostics: {
            seconds: 5,
            balance: {
              electrode_potential_v: 0.21,
              terminal_potential_v: 0.24,
              partial_currents: [{ reaction_id: "hydrogen", parameter_record_id: "her-1", current_density_a_per_m2: -2.5 }],
              net_current_density_a_per_m2: -2.5,
              capacitive_current_density_a_per_m2: 0,
              total_current_density_a_per_m2: -2.5,
            },
            interfacial_conditions: [{
              reaction_id: "hydrogen", species: "H+", bulk_activity: 0.1,
              surface_activity: 0.02, depleted_at_surface: true,
            }],
            applied_parameters: [{
              reaction_id: "hydrogen", record_id: "her-1",
              nominal: { model: "butler_volmer" }, parameter_envelope: {},
              relative_uncertainty: 0.05, uncertainty_note: "test",
            }],
            inventory_limited: true,
          },
        }],
      },
      register: "lv2",
      effects: [],
    } }).body;
    expect(drawn).toContain('data-partial-current="hydrogen"');
    expect(drawn).toContain('data-surface-activity="H+"');
    expect(drawn).toContain('data-potential-frame="overpotential"');
    expect(drawn).toContain("transport limited");
    expect(drawn).toContain("parameter bounds");
    expect(drawn).toContain('data-film-diagnostics="unavailable"');
    expect(drawn).toContain('data-fit-diagnostics="unavailable"');
  });
});

function readSource(relative: string): string {
  return readFileSync(new URL(relative, import.meta.url), "utf8");
}
