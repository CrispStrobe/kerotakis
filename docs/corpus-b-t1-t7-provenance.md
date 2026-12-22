# corpus B T1–T7 model and data provenance record (2026-12-19)

This record audits the public corpus B tranches T1–T7 for source traceability and
licence discipline. It is the central public inventory; the T6 and T7 bounded
editorial tables remain authoritative for their own tranches in
[corpus-b-t6-editorial-provenance.md](corpus-b-t6-editorial-provenance.md) and
[corpus-b-t7-editorial-provenance.md](corpus-b-t7-editorial-provenance.md).

## Summary of external data used

T1–T7 introduced **no new external numerical table, measured spectrum,
crystallographic dataset or handbook row**. The 2026-12-19 closure wave
likewise imported no new external data (including the rebalanced wood-ash
surrogate). The new code and registry entries are either:

1. bounded, project-authored editorial teaching rules/constants (listed
   below and marked in their code comments and `provenance` strings), licensed
   CC BY 4.0 separately from the AGPL-3.0-or-later code; or
2. uses of sources already recorded in the repository's provenance registers.

The only third-party values touched by the new T5 species/recipes are:

| Use | External source | Existing register row | Exact use / derivation |
|---|---|---|---|
| Standard atomic weights for T5 molar masses (`tartaric_acid`, `(NH4)2CO3`, `lactose`, `luminol`, `casein` placeholder, `maltobionic_acid`, `lactobionic_acid`, `bassanite`, `anthocyanin_sulfonate`) | IUPAC/CIAAW 2021 standard atomic weights | `provenance/upstreams.toml` `ciaaw` (decision-required; pre-existing open commercial-use question, not introduced by T5) | Arithmetic sum over the formula unit; no atomic-weight table is copied. T5 sources state the computed molar masses and that they are derived, not measured. |
| `tartaric_acid` aqueous acidity/speciation | USGS PHREEQC `minteq.v4.dat` (`Tartarate` master species; `Tartarate-2 = Tartarate-2` line 270; `H+ + Tartarate-2 = H(Tartarate)-` line 9040, `log_k 4.366`; `2 H+ + Tartarate-2 = H2(Tartarate)` line 9048, `log_k 7.402`; master line 124) | `provenance/sources.toml` `usgs-minteq-v4-database` (USGS User Rights Notice; pinned checksum) and `provenance/upstreams.toml` `phreeqc-databases` (`primary`) | Kerotakis adds no Tartarate constant of its own. `derived.rs` routes `C4H4O6` to `Tartarate` and books the three protolytic states under the registry `tartaric_acid` identity; the routed `minteq.v4.dat` bytes supply the equilibrium constants. The T5 citation names the exact database lines and says no solubility, enthalpy or stereochemistry claim is made. |
| Whole-milk lactose share in T5 curd/whey separation (`biopolymer.rs`, `MILK_LACTOSE_SHARE_OF_UNRESOLVED = 0.0481 / 0.1220149`) | USDA FoodData Central Foundation Foods entry FDC 746782 (published 2019-12-16; CC0 1.0; retrieved 2026-09-05 in the existing whole-milk recipe citation) | Existing `kerotakis/material-recipes-v1` citation and `provenance/upstreams.toml` `usda-fdc` (`primary`, `CC0-1.0`) | `4.81 g lactose per 100 g milk` divided by the recipe's existing `0.1220149` unresolved fraction. Only the individual value is transcribed into the curated recipe/derivation; the quarantined FDC fixture (`crates/kerotakis-data/tests/fixtures/quarantine/usda-fdc-v1`) is not distributed. The new `provenance/about-sources.toml` row documents the shipped use. |

The new T5 source ids in `data/registry/registry-source-v1.json` are:

- `kerotakis/t5-tartaric-acid-teaching-v1`
- `kerotakis/t5-ammonium-carbonate-teaching-v1`
- `kerotakis/t5-lactose-teaching-v1`
- `kerotakis/t5-casein-teaching-v1`
- `kerotakis/t5-luminol-teaching-v1`

Each citation names Kerotakis T5 bounded teaching properties, says which
numbers are editorial Kopp-rule/room-temperature estimates and which is the
CIAAW arithmetic molar mass, and states the omitted claims. They are
project-authored data, licensed **CC BY 4.0** (the registry `licence` field
was corrected in T8 from the code licence AGPL-3.0-or-later to CC-BY-4.0 for
this and the other Kerotakis-authored runtime data sources, matching NOTICE
and CONTRIBUTING; `kerotakis/aqueous-basis-v1` remains CC0-1.0). The T5
species are also listed in the exported registry and their source rows carry
revision `T5 v1`, origin `data/registry/registry-source-v1.json`, and
retrieved date `2026-12-18`.

## Bounded editorial constants and rules introduced in T1–T7

All items below are **project-authored editorial teaching rules**, not
measurements of a named material, reaction rate, spectrum or retail product.
The code comments and provenance strings state the domain/omission at each
site. Where a number's own source is the existing registry (formation
enthalpy, reviewed transition temperature, existing half-cell potential), that
existing source row remains the authority. No entry below was attributed to a
third-party measured source.

### T1 — solver/state robustness and aqueous/redox correctness

Files: `crates/kerotakis-phreeqc/src/{aqueous,inventory,derived}.rs`,
`crates/kerotakis-core/src/{curated,potential_redox,reducing_sugar,solve,acid_endpoint}.rs`,
`crates/kerotakis-core/src/kinetics.rs` (iron-sulfite-air corrosion).

- Trace room-air CO2 in a sealed/pressure-controlled headspace (CO2 share
  `<= 0.001` of total gas, no reactive carbon and no solid) is kept as inert
  headspace inventory rather than instantaneously acidifying an unbuffered
  indicator (`aqueous.rs`). Editorial classroom threshold, not a measured
  detection limit.
- Acidic curated ferric/ferrocyanide precipitation is gated at characterised
  pH `<= 6`, with concentration heuristic `>= 0.5 mol/kg` solute for the
  uncharacterised acidic ferric case (`curated.rs`); warm acid dissolution of
  hematite is gated at pH `<= 3` and `T >= 305 K` (`curated.rs`). Stoichiometry
  is standard bookkeeping; no heat or rate is claimed.
- Cold permanganate/HCl reaction takes an editorial `0.45` share of the
  equilibrium extent on first mixing and pauses thereafter until an explicit
  heat step (`potential_redox.rs`); not a measured kinetics law.
- Initial PHREEQC starting-pH fallback attempts add pH `1`, `5`, `9` to the
  numerical solver (`aqueous.rs`); these are solver initial guesses, not data.
- `iron-sulfite-air-corrosion` kinetics row: editorial pre-exponential
  `2.0e3`, activation energy `45 kJ/mol`, first order in Fe/SO2/O2, balanced
  net `Fe + SO2 + O2 -> Fe2+ + SO4^2-` (`kinetics.rs`); no measured corrosion
  rate claimed.
- Reducing-sugar product bookkeeping adds `maltobionic_acid` and
  `lactobionic_acid` as representative two-electron oxidation products for
  the qualitative Fehling/Benedict test (`reducing_sugar.rs`); molar mass
  from CIAAW 2021 arithmetic, density/appearance/phase editorial, no enthalpy
  or solubility claim.
- The corrected curated `4 CuO + 2 NH4Cl -> 3 Cu + CuCl2 + N2 + 4 H2O` row
  uses existing registry species and formation data; no new heat value.

### T2 — apparatus geometry, locality and phase-surface observation

Files: `crates/kerotakis-core/src/{locality,apparatus_geometry}.rs`,
`vessel.rs`, `bench.rs`, `appearance.rs`, `kit_apparatus.rs`.

- Local-region lifetimes: drop plume `8 s`, density layer `20 s`,
  buoyant-rise recollection `60 s`; density-streak progress scale `0.25 g/mL`;
  deposit-zone progress scale `5e-6 mol`; rinse threshold `0.0015 L`
  (`locality.rs`, `apparatus_geometry.rs`).
- Apparatus thresholds: cardboard cover soak `60 s`; thermal-shock warning
  from `>= 343.15 K` on a `>= 20 K` one-step drop of liquid-bearing hot glass;
  oil redispersion half-life `8 s`; boiling regime onset `365 K`; superheat
  cap `500 K`; oil-dispersion fraction from rpm/time; buoyant H2 loss
  `0.05 per 4 s` capped at `0.35`; submersion default `0.05 m`/`0.5 L`;
  wall/mouth capture limits `2 mmol water`, `5 mmol HCl/NH4Cl`, `5 mmol Cl2`
  with editorial capture shares (`20%` water, `50%` HCl, `20%` NH4Cl, `50%`
  chlorine, `50%` Cl2 to mouth) (`apparatus_geometry.rs`).
- Drop-plume pH-change trigger `0.08`, density-layer trigger `0.02 g/mL`,
  Luminol/copper stirring trigger `> 50 rpm` and `> 0 s`, oil-dispersion
  trigger `> 50 rpm` (`bench.rs`).
- All are classroom geometry/timescales; no heat-transfer, diffusion or
  nucleation-rate measurement is claimed.
- Closure-wave apparatus geometry (`apparatus_geometry.rs`, `bench.rs`):
  `DipInWater` into a sealed inverted tube absorbs headspace
  HCl/NH3/SO2/H2S, draws at most 90% of the basin liquid proportional to the
  pressure deficit and shrinks the headspace while recording
  `water_column_rises`/`water_column_has_risen`; a dense-gas `pour_gas`
  transfers only species with editorial classifier molar mass `> 33.0 g/mol`
  (leaving N2/O2 behind), and `seal` subtracts the dense layer volume from
  trapped room air; `WipeSurface` moves a requested fraction of an
  electrode-zone solid deposit; `BurnSpoon` consumes solid S + headspace O2
  to SO2 in a sealed jar and sets a transient sulfur flame cleared by later
  non-look steps; hot solid/liquid contact (`>= 373.15 K` with a solid
  present and liquid rising) records a bounded hiss observable. These are
  declared state thresholds, not measured solubility, transport or sound
  values.

### T3 — generic electrochemistry and local electrode chemistry

Files: `crates/kerotakis-core/src/electrochem.rs`, `bench.rs` hooks,
`displacement.rs`, `chlorine.rs`, `senses.rs`.

- Uses existing shipped half-cell/activity-series rows for Fe, Cu, Zn and the
  halogen/ferrocyanide couples; no new standard potential was imported.
- Aluminium sacrificial-anode half-reaction `Al -> Al3+ + 3 e-` is placed
  below zinc by editorial activity order, without a numeric E°
  (`electrochem.rs`).
- Editorial teaching boundaries/fractions: brine hypochlorite domain
  `>= 2.0 mol/L` chloride; damp copper-ammonia limit `5e-6 mol`; ammoniacal
  peroxide etch `0.20`, contact decomposition `0.10`, elapsed decomposition
  `0.50`; aluminium-foil copper cementation share `0.10`; iron anodic product
  represented as Fe(III) in aerated brine (`electrochem.rs`). No measured
  yield/rate/surface-area claim.

### T4 — phase, thermal, dissolution and solid-state transformations

Files: `crates/kerotakis-core/src/thermal_chemistry.rs`,
`curated.rs`, `phase_route.rs`, `crystallisation.rs`, `combustion.rs`,
`crates/kerotakis-core/src/food.rs`, `universal_render`/`appearance.rs`.
Also `crates/kerotakis-core/src/{biuret,chemiluminescence,senses,sensory,complex_optics,indicator,solution_optics,instrument,paper}.rs`
for T6/T7 listed below.

- New `EXTRA_SPECIES` in `thermal_chemistry.rs`:
  - `bassanite` (`CaSO4·0.5H2O`): molar mass from CIAAW 2021, Kopp-style
    `Cp = 120 J/(mol.K)`, density `2.69 g/mL` — editorial;
  - `caramel` (`C12H22O11`): nominal brown sucrose-melt bookkeeping species,
    `Cp = 400 J/(mol.K)`, density `1.40 g/mL` — editorial, no molecular
    identity/melting claim;
  - `anthocyanin_sulfonate` (`C21H20O14S`): colourless bisulfite-addduct
    bookkeeping species, density `1.35 g/mL` — editorial, no formation
    constant/identity claim.
- Editorial NH4Cl teaching solubility curve: `(0 C 30.0), (20 C 39.0),
  (40 C 48.5), (60 C 62.5), (80 C 71.0), (100 C 79.0) g/100 g water`
  (`thermal_chemistry.rs`, `crystallisation.rs`); piecewise-linear school
  approximation, not a cited primary curve.
- Thermal/phase logic thresholds and yields:
  - neutral permanganate/peroxide domain pH `<= 3`; sucrose/KMnO4 heat
    estimate `5600 kJ/mol` sucrose (same order as combustion, not a measured
    path enthalpy); KMnO4 decomposition and NH4Cl dissociation use existing
    registry transition values (`thermal_chemistry.rs`);
  - NH4Cl open-tube sublimation onset `450 K` below the reviewed `610.95 K`
    dissociation point; bisulfate/copper fusion from `455 K`; anthocyanin
    SO2 bleaching; CuO/ethanol reduction from `330 K`;
  - gypsum dehydration stops at bassanite (`453.15 K` full-dehydration
    boundary), sucrose caramel from `450 K`, char from `650 K` with water
    limit `<= 0.25 g/g` sugar; dry carbohydrate char from `473.15 K`;
    protein char `570 K`; alkaline protein deamination `pH >= 11.5`,
    `T >= 345 K`, editorial `0.005 mol NH3/g protein` with half split to
    liquid/gas; temporary-hardness boil sweep `372 K`, cap `0.01 mol/L`;
    sucrose acid inversion `350 K`/pH `<= 4`; starch acid hydrolysis
    `350 K`/pH `<= 3`; hot-water starch dispersion `>= 85 C`; bread-starch
    paste `356 K`; carbonic-acid thermal degassing onset `333.15 K` with
    `((T-333.15)/40).clamp(0.15,0.90)` release share; starch-iodine heat
    bleaching at `>= 356 K`, cooling-front return below `45 C`;
  - gypsum paste setting `15 s` at water `<= 1.2x` gypsum mass; slaked-lime
    paste hardening `1 h` at water `<= 1.0x` lime mass;
  - basic copper carbonate precipitation bookkeeping from alkaline Cu(II) and
    carbonate/bicarbonate at room temperature (stoichiometric).
  All `thermal_chemistry.rs`; none is a measured rate or equilibrium curve.
- Closure-wave thermal/dissolution/foam rules (`thermal_chemistry.rs`,
  `foam.rs`, `kitchen_biology.rs`, `bench.rs`):
  - editorial dissolution ease ordering `NH4Cl 1.0`, `Na2CO3 0.85`,
    `sucrose 0.55`, `CuSO4 0.30` with a Q10 factor of `2` per `20 K` and a
    `2x` mixing factor, emitting `quickly/readily/slowly/very slowly` and
    `easily/steadily/only with difficulty` `look` clauses; only direct
    addition/pure-solute dissolution records the state, other progress clears
    it; not measured rate constants;
  - sealed carbonate/weak-acid CO2 stages a `0.75` share in a local
    `StagedGas` region and releases it with clock `tau = 40 s` at `298.15 K`,
    `Q10 = 12 K`, capped fraction `0.98` per interval; bounded classroom
    evolution clock, not measured kinetics;
  - over-burned anhydrite history threshold `1273.15 K`; when water is added
    the over-burned solid moves to an `InertSolid` local region so the aqueous
    solver cannot rehydrate it to gypsum; `NaHSO4` is the sole
    `EDITORIAL_UNPRICED_MELT_KEYS` entry (uses the existing registry 455 K
    melting point without a latent-heat value); hot-contact hiss threshold
    `373.15 K`; trace ferric hexacyanoferrate green band
    `Prussian_blue/liquid <= 0.0015 mol/L` and peroxide deepening for
    `<= 1e-5 mol` solid Prussian blue; neutral/basic permanganate–peroxide
    admission now reads dissolved alkali ions with sulfate/carbonate/
    bicarbonate ions (leaving pure water for the acidic endpoint);
  - catalase-rich yeast + peroxide foam stabilizer (bounded fill/drainage
    parameters in `foam.rs`), foam removable by `skim`, and a visible
    soap-scum classroom floor `5e-6 mol` divalent Ca/Mg (`bench.rs`;
    `kitchen_biology.rs` two-soap-per-divalent bookkeeping), with scum
    suppressing lather. None is a measured enzyme, drainage or sensory value.
- `food.rs` editorial constants: dry `NH4Cl + Ca(OH)2` surface conversion
  share `0.10`; hartshorn decomposition onset `333.15 K`; liquid-colour trace
  strength thresholds `0.35` and `12/255`; anthocyanin shelf-life alcohol
  threshold `0.02` volume fraction (`food.rs`).
- `biopolymer.rs`: casein placeholder molar mass `20000 g/mol`; milk lactose
  share derived from FDC 746782 as tabulated above; dough gas-volume factor
  `0.85`; dough-rise observation threshold `0.08` (`biopolymer.rs`).
- `biuret.rs` T6-related development time constant `25 s` and developed
  fraction `0.60 -> 1.0` (also listed in the T6 record).

### T5 — shelf materials, recipes, food/biopolymers and functional roles

Files: `crates/kerotakis-registry-export/src/lib.rs`, `material.rs`,
`schema.rs`, `validate.rs`, `reducing_sugar.rs`, `biopolymer.rs`, `food.rs`.

- Five new species (T5 source ids above): properties are editorial teaching
  values; tartaric acid acidity is the existing vendored USGS `minteq.v4.dat`
  Tartarate constants. `maltobionic_acid` and `lactobionic_acid`
  (`reducing_sugar.rs`) are editorial representative oxidation products.
- New/changed recipes (all `confidence = surrogate` or `curated`, evidence
  `kerotakis/material-recipes-v1`, editorial method) with bounded teaching
  values:
  - unripe/ripe apple and cut variants (water/sugar/malic/citric/cellulose
    compositions and `0.85 g/mL` bulk density; browning surface role);
  - white-wine surrogate (`11.5%` ethanol, `0.6%` tartaric, `0.15%` malic,
    `0.05%` citric by mass, `0.99 g/mL`);
  - grape and grape-juice surrogates (`1.05`/`1.06 g/mL`; anthocyanin trace
    in grape);
  - saliva (`99%` water + `1%` amylase activity equivalent; `10 mg/g`
    editorial equivalent tied to the cited starch-amylase protocol window);
  - hartshorn/ammonium carbonate (idealised `(NH4)2CO3`), washing-soda aliases;
  - laundry detergents: regular `30%` Na2CO3 builder with editorial
    hard-water sequestration `0.003 mol Ca/g`, peroxide-bleach equivalent
    `0.0005 mol H2O2/g`, foam/surface-tension roles; mild detergent `15%`
    carbonate, `0.0015 mol Ca/g`, no peroxide-bleach role;
  - liquid/bar hand soap surface-tension/travel roles and `DissolvesInWater`;
  - red-cabbage juice anthocyanin shelf-life `7 days`, alcohol extension
    factor `3.0` (bounded teaching shelf-life, not cultivar stability);
  - cola dilution `LiquidColourTrace` (`sRGB [92,52,20]`, saturation
    `50 g/L`);
  - wheat flour/dough `DoughMatrix` roles (`0.35`/`0.85` and `0.25`/`0.80`
    gluten fraction/gas retention);
  - blood/hemoglobin/heme/radish/meat `PeroxidaseSource` relative activities
    `5`, `25`, `50`, `1`, `0.2` units/g (editorial ordering for luminol
    teaching, not enzyme assays);
  - dry luminol and alkaline `95%` Na2CO3/`5%` luminol mixture; sugar cube;
    casein curd/whey.
  - closure-wave rebalance of the wood-ash surrogate: `20%` CaCO3, `30%`
    SiO2, `10%` KCl, `0.2%` Fe2O3 with `0.398` unresolved mass fraction
    (previously `50%`/`20%`/`10%`/`0.2%` with `0.198` unresolved), chosen so
    acid neutralisation leaves enough bisulfate for the trace hematite to
    dissolve; still a bounded editorial teaching composition under the same
    `kerotakis/material-recipes-v1` citation, no new external source, with
    `data/registry/registry-source-v1.json` regenerated.
  Each lot assumption and recipe preparation string states the surrogate
  boundary; no retail formulation, nutritional value or kinetics claim.
- New `MaterialRole` schema variants validated in `validate.rs`:
  `PeroxideBleachEquivalent`, `LiquidColourTrace`, `AnthocyaninShelfLife`,
  `DoughMatrix`, `PeroxidaseSource`, `DissolvesInWater`,
  `HardWaterSequestrant`.

### T6 — optics, indicators, luminescence and sensory observables

Fully recorded in [corpus-b-t6-editorial-provenance.md](corpus-b-t6-editorial-provenance.md).
No new external numerical data. The record inventories indicator hue words,
optical depth, dilute iodine names, trace-water copper sulfate, copper
carbonate-peroxide blue regime and homogeneous catalyst, Mn(II)/Fe(III)
bands, Fe(III) citrate band, biuret development `25 s`, carbonic-acid thermal
degassing, flame fallback, SO2 odour weakening, bounded `taste`/`feel`
thresholds and sealed-headspace classification, with why no measured value
is claimed.

### T7 — paper, chromatography, surfaces and inks

Fully recorded in [corpus-b-t7-editorial-provenance.md](corpus-b-t7-editorial-provenance.md).
No new external numerical data. The record inventories dry indicator strips,
organic-ink charring, local paper drop sites, invisible copper-sulfate
writing, editorial water-ethanol mobile-phase Rf values
(`indigo carmine 0.10`, `betanin 0.66`, `anthocyanin 0.78`, `litmus 0.62`,
`curcumin 0.93`), permanent-marker origin rule, gas-opening indicator paper
and local dark-streak front, with why no measured Rf/ink formulation is
claimed. `paper::EDITORIAL_PROVENANCE` and `sensory::PROVENANCE` carry the
source-of-model notes alongside code.

### Closure wave — final luminol/luminescence readouts

The final closure edits in `chemiluminescence.rs`, `electrochemistry` glue,
`apparatus_geometry.rs` and `thermal_chemistry.rs` add only bounded editorial
state rules, with no new external data:

- acid-quench history flag set when a strongly acidic solution (pH <= 3) is
  poured into a luminol liquor and cleared by strongly alkaline carbonate
  addition; it distinguishes the acid fade from a fresh pH 9.1–9.4 buffer;
- alkaline glow envelope 9.0–9.6 (editorial classroom response);
- fresh raw-luminol dark copper-oxide cloud sequences, stirred weak-glow
  recovery, crystal-trail phase and carbonate drop-impact glow regions;
- copper-wire halo fade/return keyed to elapsed time since the latest H2O2
  addition and the presence of copper metal as bounded catalyst;
- hypochlorite treated as a direct oxidant for raw-luminol flash/cloud readout.

The preceding T6 provenance table already records the related pH gate,
catalyst and sensory rules; the final values are bounded editorial teaching
choices, not measured photochemistry or kinetics.

## License-bundle attribution and excluded sources

`provenance/about-sources.toml` is the maintained machine-readable manifest
rendered as **Scientific models and data sources / Wissenschaftliche Modelle
und Datenquellen** in `web/app/public/legal/third-party-licenses.html`. It
lists only sources that actually supply shipped models/data (including the
project-authored CC BY 4.0 editorial data row). `provenance/sources.toml`
remains the release-lane byte/path manifest and `provenance/upstreams.toml`
remains the scientific-upstream terms/verdict audit.

Deliberately excluded from the About manifest:

- `ebi-chebi-identity-slice`, `pubchem-pug-rest-brd010` and
  `usda-fdc-foundation` **quarantine fixtures** (never in release payloads);
- the IUPAC InChI native validation library and SUNDIALS/CVODE (development/
  test-only paths; released apps use chematic and diffsol);
- Han et al. 2018 Q345R corrosion candidates (quarantined non-runtime);
- NIST Chemistry WebBook SRD 69, CAMEO Chemicals CRW4, CAS Common Chemistry,
  ECHA, Burcat and other `avoid`/`permission-required`/`decision-required`
  rows.

## Recorded residual blockers (pre-existing, not introduced by T1–T7)

The T8 audit found two pre-existing provenance questions that T1–T7 did not
create and that this tranche does not silently clear:

1. **`sit.dat` (ThermoChimie / ANDRA-NWS-ONDRAF).** The repository embeds
   `vendor/iphreeqc/database/sit.dat` (`crates/kerotakis-phreeqc/src/lib.rs`,
   `databases::SIT`) and routes concentrated cobalt chloride to its Co–Cl
   SIT activity model (`activity_routes.rs`), while
   `provenance/upstreams.toml` `sit-dat` is `decision-required` and
   `provenance/sources.toml` has no runtime-data row for it. Its terms page
   was not read and no licence is invented here; it is therefore excluded
   from `provenance/about-sources.toml` and remains a release blocker needing
   a terms review (or removal/gating of the route).
2. **Borrowed-legacy thermo files.** `data/thermo/shipped-complex-borrows.dat`
   and `data/thermo/shipped-complex-borrows-minteq.dat` are embedded by
   `kerotakis-phreeqc::complexation`. They contain hand-borrowed `log_k`
   values attributed in-file to `llnl.dat`, `sit.dat` and a Handbook
   solubility-product table (Patnaik/Dean), without their own
   `provenance/sources.toml` checksummed rows. This predates T1–T7; T5's new
   `tartaric_acid` route uses the separately checksummed `minteq.v4.dat`
   bytes, not these borrow files. A future provenance lane should either
   source-record each borrowed slice (with the same per-field review as USBM
   IC 9429) or move the rows out.

The pre-existing `ciaaw` upstream row remains `decision-required` for the
commercial-use question on IUPAC/CIAAW standard atomic weights; T5 only
continues the repository-wide arithmetic use of those weights and names the
question here rather than inventing a permissive grant.

### Final gate alignment

The last workspace-wide gate fixed lesson/prose drift without importing any new
scientific source: the anthocyanin school band now names yellow at pH >= 12.8
(keeping limewater pH 12.44 yellow-green), the kitchen-pH lesson describes the
reviewed minteq.v4 malate extension, the float-or-sink lesson states the
reviewed Na+/Cl- partial molar volumes for brine density, and the new
material/apparatus display terms were translated in the German/French web
catalogues and template. Coverage fixtures (chromophore, stocking phase,
organic-solid dissolution, starch/amylase, iodine observables, transition
point, crystallisation route, dissolution enthalpy, and source-withdrawal)
were regenerated by their generators; the new `TransferGas` and `WipeSurface`
rows each have conservation tests. No external source or licence boundary was
widened.

### Support re-audit (2026-12-20)

The support re-audit imported no new external data or licence boundary. It
promoted 43 already-matched clean-room records under the support grading rule
and updated the shared CEA sealed-boundary disclosure (EN/DE/FR) so it no
longer claims no thermal chemistry was committed when an explicit thermal
route had already booked a phase change. See
[corpus-b-partial-support-20261220.md](corpus-b-partial-support-20261220.md).

### Generic-foundation support pass (2026-12-20)

This pass imported no new external numerical data. It used existing bulk
registry identities (including Fe2(SO4)3) in the dry-down salt lookup, vented
dissolved gases/volatile mineral acids and neutralised acid-carbonate residues,
added editorial LikeIon("Fe+2") optical rows for Fe(II) sulfate/hydroxo/
carbonato complexes, declared a bounded carbonate-electrolyte passivation
domain for iron anodes (pH 7.0–12.5 with carbonate/bicarbonate present), moved
CuO/ethanol from the withdrawn organic-solubility table into the declared
inert-solid teaching rules (64 withdrawn + 1 editorial rows remain), and
clarified that withdrawn-solubility warnings apply only to values or yields
depending on the withdrawn dissolution. See
[corpus-b-partial-support-20261220.md](corpus-b-partial-support-20261220.md).

### Halogenated-polymer extension (2026-12-20)

A bounded editorial PVC repeat-unit species (`PVC`, C2H3Cl) and material recipe
were added to support the generic halogenated-polymer route. Heating any listed
C/H/Cl polymer above its editorial dehydrohalogenation onset derives the
stoichiometry from its formula and books carbon char, HCl and H2; Ca(OH)2
present in the vessel captures HCl as CaCl2 and water. The route auto-discovers any solid C/H/Cl polymer species by formula and uses
`thermal_chemistry::DEHYDROHALOGENATION_ROWS` for explicit onset overrides; the PVC thresholds (423.15 K)
and physical constants are project-authored classroom teaching values, not a
measured TGA curve, grade specification or reaction rate law. This introduced
no new third-party data or licence boundary.
