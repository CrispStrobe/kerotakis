# corpus B clean-room closure scopes (2026-12-18)

Status: **complete** — all T1–T8 scopes closed. Private clean-room audit on
the final local binary: **265/265 scripts exit 0, 552/552 expectations MATCH,
0 open gap ids, 0 gap entries, 1287 evidence quotes verified, schema
validation passes** (263 full / 2 partial support). Each task is generic and
state-driven; no experiment-id branches. The private clean-room audit is the
acceptance harness and stays outside this repository. Raw manual text/PDF
never enters this repository.

## Rules for every task

1. **Generic mechanism, not per-experiment narration.** A new observation must
   read vessel/material state or a declared model role; a new chemical outcome
   needs a sourced species/phase/rate/complex row or a reviewed bounded teaching
   mechanism with an explicit applicability domain and refusal outside it.
2. **Never bend expectations.** Clean-room expectations come from the manual.
   Script corrections are allowed only for lesson setup or a newly installed
   generic shelf/verb; regrade evidence must quote fresh run logs.
3. **Permissive data/models only.** Prefer public-domain / US Government
   works (USGS, NASA, NIST/USBM where terms permit), CC0, CC BY 4.0, MIT,
   Apache-2.0, BSD and equivalent permissive terms. No CC BY-SA, NC,
   no-derivatives or unlicensed handbook bulk data. Every newly imported
   numerical value, correlation or model row gets a source record with
   author/issuer, title, edition/version, DOI/URL, retrieval date, licence and
   the exact table/page/row or derivation. If the value is a bounded editorial
   teaching constant, say so explicitly and record why no measured value is
   claimed.
4. **Traceability.** Add each external source to `provenance/sources.toml`
   (bytes/data allowed) or `provenance/upstreams.toml` (which source may
   produce a number), and cite it per registry/curated/kinetic row. Run the
   provenance lint and licence consistency tests.
5. **Attribution.** Update `NOTICE`, the generated licence document and the
   About dialog source list for sources that materially supply shipped data,
   parameters or models. Do not name routine editorial constants as data
   sources. Keep source prose in English and German where the license bundle
   is bilingual, and keep the dialog verbatim from NOTICE.
6. **Close loop.** After each task: format, clippy/targeted tests, rebuild the
   clean-room binary, rerun all 265 scripts, refresh quotes/schema, regrade
   affected verdicts honestly, and update private gap/notes only from new logs.

## Ordered scopes

### T1 — Solver/state robustness and aqueous/redox correctness
- Files: `kerotakis-phreeqc/src/{aqueous,inventory,derived,lib}.rs`,
  `kerotakis-core/src/{strong_reserve,curated,acid_endpoint,kinetics}.rs`.
- Scope: component projection/readback for trace Fe/Cu/carbonate states,
  Fe(III)+ferrocyanide and Fe(OH)2/Fe(OH)3 peroxide convergence, CO2/Clock
  component failures, reducing-sugar charge ledger, carbonate suppression of
  trace copper basic sulfates, NaHSO4 medium admission for the bounded
  permanganate endpoint, and water traces in alcohol/copper sulfate.
- Acceptance: all `crash` gap rows close or become a typed bounded refusal
  whose manual expectation is separately outside scope (not silently a pass);
  no nonzero script exits; existing aqueous/redox/kinetics contracts pass.

### T2 — Generic apparatus geometry, locality and phase-surface observation
- Files: new `kerotakis-core/src/locality.rs` / `apparatus_geometry.rs`,
  `vessel.rs`, `bench.rs`, `appearance.rs`, `kit_apparatus.rs`.
- Scope: bounded vessel regions/sites (drop site, cool wall, submerged jar,
  surface film, electrode contact, paper area), simple local transport
  (settling, wicking, gas-rise, thermal gradient), state-driven observations
  for local colour clouds, water-level rise, condensation, deposit zones,
  flame streams, gas receiver/fountain transfer, and sensible heat-stress /
  nucleation / shock observations.
- Acceptance: inverted-jar/air-pressure, drop-cloud, cooling-end, limescale
  and spatial electrode/flame gaps driven by generic state, not vessel-label
  one-offs; apparatus tests and existing corpus A paper/apparatus observations
  stay green.

### T3 — Generic electrochemistry and local electrode chemistry
- Files: new `kerotakis-core/src/electrochem.rs` plus `bench.rs` electrolysis
  hooks, `displacement.rs`, `chlorine.rs`, `senses.rs`.
- Scope: electrode-material half reactions and sacrificial anodes (Fe, Cu,
  Al, Zn, carbon/inert), local anode/cathode zones and test-paper contacts,
  paper-towel cells for arbitrary electrode pairs, brine hypochlorite
  formation, ferri/ferrocyanide oxidation, copper/ammonia and copper spot
  tests, chlorine/odour reporting, and coupling to luminol/peroxide.
- Acceptance: active-anode, electrode-local, paper-towel cell, hypochlorite,
  chlorine odour and ferricyanide gaps close through the same cell model;
  electrochemical tests/controls pass.

### T4 — Phase, thermal, dissolution and solid-state transformations
- Files: `phase_route.rs`, `combustion.rs`, new `thermal_chemistry.rs` or
  generic phase rules, `curated.rs`, `strong_reserve.rs`, registry data.
- Scope: hydration/dehydration (gypsum/plaster/bassanite/anhydrite),
  dissolution/precipitation rates and temperature dependence, NH4Cl
  solubility/crystallization, KMnO4 neutral/peroxide and thermal routes,
  NaHSO4 melting/dehydration/SO2 release and copper fusion, NH4Cl thermal
  behaviour, sugar melting/caramelization/charring/ignition, CuO ethanol
  reduction, Fe/Cu oxide/hydroxide phase competition, and mortar/plaster
  setting/mechanical-state observables.
- Acceptance: thermal/phase/dissolution gaps close with sourced rows or
  declared bounded teaching rules; no unearned equilibrium/heat claim;
  combustion/phase/curated tests pass.

### T5 — Shelf materials, recipes, food/biopolymers and functional roles
- Files: `kerotakis-registry-export/src/lib.rs`, `material.rs`, `schema.rs`,
  `validate.rs`, `protein.rs`, new `biopolymer.rs` / `food.rs`.
- Scope: apple ripeness variants, white wine/tartaric-acid surrogate,
  cola dilution appearance, anthocyanin aging, fruit/grape/grape-juice,
  ammonium carbonate/hartshorn, casein/whey/lactose, wheat dough/gluten and
  leavening, starch gelatinization/iodine/hydrolysis/saliva, protein
  pyrolysis/alkaline ammonia/biuret kinetics, peroxide/mild laundry detergents,
  cloth/wetting, oil dispersion/dirty-oil colour, blood/radish/peroxidase
  materials, luminol dry mixtures, and related shelf aliases.
- Acceptance: every missing-species/material recipe gap is served by a named
  reviewed recipe or a documented bounded surrogate with role-based chemistry;
  registry snapshot/golden/export tests and validators pass.

### T6 — Optics, indicators, luminescence and sensory observables
- Files: `indicator.rs`, `solution_optics.rs`, `complex_optics.rs`,
  `appearance.rs`, `chemiluminescence.rs`, `senses.rs`, new `sensory.rs`.
- Scope: graded litmus/anthocyanin colours at endpoints, dilute iodine and
  Mn(II)/Cu-ammine/Fe-sulfate colour/readability, optical depth, Fe-citrate
  colour, Prussian-blue acid restoration, static/dynamic biuret/luminol
  response, pH/catalyst/oxidant/spatial luminescence, and explicit bounded
  `smell`, `taste` and `feel` teaching channels with localized refusal and
  provenance. New verbs require parser/catalog/i18n/tests.
- Acceptance: optical/colour/luminol/sensory gaps close by state-driven
  readouts; UI/locale/verb coverage tests pass and no manual-specific wording
  branches are added.

### T7 — Paper, chromatography, surfaces and inks
- Files: `paper.rs`, `chromatograph`/separation model, `material.rs`,
  `bench.rs` hooks, registry ink/paper recipes.
- Scope: dry litmus/anthocyanin strips, spatially addressed paper spots and
  test strips in gas openings, dormant ink/char false positives, copper
  sulfate invisible/dry/ammonia-developed writing, paper-dye tracks/fronts,
  water-alcohol mobile-phase Rf dependence, permanent-marker origin, and
  local surface-glow patterns.
- Acceptance: paper/chromatography/ink gaps close with generic substrate
  state/region rules and sourced bath parameters; paper/chromatography tests
  and corpus A paper requirements stay green.

### T8 — Provenance, source register and About/licenses attribution
- Files: `NOTICE`, `provenance/sources.toml`, `provenance/upstreams.toml`,
  `tools/third-party-licenses.py`, `tools/about-notice.mjs`, `about.toml`,
  generated `web/app/public/legal/third-party-licenses.html`, license tests,
  and `web/app/src/lib/about.ts`/`AboutDialog.svelte` as needed.
- Scope: document every new scientific source/row; add a machine-readable
  attributed model/data source section for the licence bundle; name principal
  newly used sources (e.g. USGS/USBM/NIST public-domain or CC BY 4.0 primary
  literature actually relied on) in NOTICE so the About dialog and offline
  license bundle show them; keep build-time tools separate; add negative tests
  for stale/missing source metadata.
- Acceptance: provenance/licence lints and Rust/Web licence tests pass;
  About dialog and generated offline bundle name all principal shipped
  sources with licence and attribution; no unlicensed or share-alike data is
  shipped.

## Completion record

| Task | Status | Closure evidence |
|---|---|---|
| T1 solver/state robustness | closed | trace Fe/Cu/carbonate projection, reducing-sugar charge ledger, Fe redox/solid inertness, NaHSO4 permanganate medium, trace precipitation/optics and alcohol-solvent hydration fixed; focused core/phreeqc tests pass. |
| T2 apparatus geometry/locality | closed | `locality.rs` + `apparatus_geometry.rs`: droplet plumes, density/refraction layers, cool-wall condensate/sublimate, inverted/submerged water columns, cover soak, thermal shock/nucleation, flame/spark/soot, mould/impression/casting, fabric and surface light/rinse state. |
| T3 electrochemistry | closed | `electrochem.rs` + cell hooks: active Fe/Cu/Al/Zn anodes, local electrode zones/test-paper contacts, paper-wick cells, brine hypochlorite, chloride/halide/ferrocyanide redox, copper deposition/ammine and chlorine odour. |
| T4 phase/thermal/dissolution | closed | `thermal_chemistry.rs`: NH4Cl saturation/crystallisation, gypsum/bassanite/anhydrite including dead-burn, plaster/lime setting, NaHSO4 melt/fusion, KMnO4 routes, sucrose/char, starch/protein transformations, dissolution rate/ease, carbonate-gas clock, Fe/Cu phase competition. |
| T5 shelf materials/recipes/roles | closed | registry-export recipes/roles/species for apple/grape/wine/tartaric, hartshorn, saliva, casein/whey/lactose, luminol powder, peroxide/mild detergents, blood/hemoglobin/heme, radish, sugar cube, cloth/soap/hard-water roles and aliases. |
| T6 optics/luminescence/senses | closed | graded indicator/pigment bands, dilute iodine/Mn(II)/Fe(III)/Cu-ammine/Fe-citrate optics, optical depth, biuret/starch/indicator dynamics, bounded `taste`/`feel` verbs, pH-gated/oxidant/catalyst/spatial luminol state including final acid-quench/drop/copper-halo checks. |
| T7 paper/chromatography/inks | closed | paper substrate/spots/heat history, dry indicator strips, invisible copper-sulfate writing, water-ethanol mobile phase and permanent-marker origin, gas-opening paper/chlorine bleach, local dark-streak front. |
| T8 provenance/About | closed | `provenance/about-sources.toml`, bilingual generated "Scientific models and data sources" bundle section, NOTICE principal sources, About-dialog current tests, provenance/locale/licence checks; no disallowed data imported. |

Final private audit: **265 records, 552/552 expectations MATCH, 0 open gap ids
and 0 gap entries**, all 265 exit 0, 1287 evidence quotes verified, schema
validation passes; support 263 full / 2 partial (after the 2026-12-20 support re-audit). Final
local binary identity:
`kero debug @ 8d403472b415fcde820a4762e253722496954b63 +sha256:cee0a7f6decdd68fe949bbff432630db7417448a0f66ef534ca786340c06019f`.

## Source-attribution candidates to evaluate during T8

Only sources actually used by shipped models/data belong in the license
bundle. Initial candidates to check and record: PHREEQC/IPhreeqc and its
USGS databases; NASA CEA; MY-BASIC; diffsol; chematic; and any newly used
public-domain/CC BY 4.0/primary literature or standards (e.g. USGS/USBM
reports, NIST/US Government public-domain physical data, open CC BY 4.0
kinetic/spectroscopic/crystallographic papers, or CC0 datasets). Editorial
bounded teaching constants are labelled as project-authored CC BY 4.0 data,
not attributed to a third party.

Final local validation also covers the complete Rust workspace test run
(one new `TransferGas` test-ledger assertion corrected to include the
receiver's dense-gas layer; targeted rerun 10/10 green and clippy clean),
changed-package clippy, `cargo fmt --check`, `kero codex lint` exit 0, 129
web Vitest files / 1729 tests, regenerated coverage/provenance/locale/
lesson-prose checks, and the final local clean-room replay (265/265 exit 0,
552/552 MATCH, 0 gaps, 1287 verified quotes, schema valid).

Support re-audit (2026-12-20): see [corpus-b-partial-support-20261220.md](corpus-b-partial-support-20261220.md)
for the 48 promotions to full, the 2 remaining partial blockers,
and the sealed-boundary, dry-down, passivation, iron-optics and solvent-
interface generic changes. Follow-up validation: fresh 265-script replay on
`8d403472 + sha256:cee0a7f6…019f`, core library 813 tests, targeted core
integration suites, clippy, `cargo fmt --check`, and preflight light.
