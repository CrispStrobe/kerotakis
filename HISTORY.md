# Kerotakis — history

Current integration state and ordered next work: [STATUS](docs/STATUS.md).
Dated historical entries retain their original evidence scope.

What landed, and what it taught us. Newest first, one line per item:
task number, what it did, and the PR, branch or commit that carries it.

Planning lives elsewhere — `PLAN.md` holds intent and open work,
`ROADMAP-GUI.md` and `ROADMAP-Webapp.md` hold the numbered open tasks, and
`BREADTH.md`, `CAPABILITIES.md`, `EXPERIMENTS.md`, `KIDS.md`,
`OPTIMIZATION.md` own their own task registries. **Task numbers are never
renumbered and never reused**; a finished item keeps the number and the date
it had while it was open, which is why a few numbers appear twice below.

---

## 2027-01-01

- Hardened `tools/engine-locale-lint.py` (`without_test_modules` handling of
  semicolon-terminated `#[cfg(test)]` declarations, parameterized
  `test_module_paths(root)`, and expanded unit tests in
  `tools/tests/test_engine_locale_lint.py`) and split `tools/acceptance_corpus.py`
  into `tools/acceptance_corpus_graders.py` (`503` lines) plus the runner/CLI
  module (`637` lines) with full re-export compatibility.
- Split large web shell TypeScript/Svelte modules without changing rendered
  DOM or snapshots: `web/app/src/lib/magnitudes.ts` (`magnitudes/chemistryEvents.ts`,
  `magnitudes/physicalEvents.ts`), `web/app/src/lib/catalogEntry.ts`
  (`catalog/taxonomy.ts`, `catalog/filters.ts`), and pure headspace/FX-plan
  helpers from `Vessel.svelte` (`components/vesselStage.ts` + unit tests).
- Moved test-only `postcard` dependency to `[dev-dependencies]` in
  `kerotakis-phreeqc/Cargo.toml` (clearing the `--no-default-features`
  unused-dependency warning) and split `kerotakis-core/src/{ops,script,paper}.rs`
  into cohesive submodules (`ops/types.rs`, `script/quantities.rs`,
  `paper/state.rs`) without altering solver outputs or public APIs.
- Split seven multi-crate Rust modules into cohesive submodules without
  altering solver outputs or public APIs: `kerotakis-core/src/curated.rs`
  (`curated/{iron_routes,tests}.rs`), `kerotakis-phreeqc/src/complexation.rs`
  (`complexation/tests.rs`), and
  `kerotakis-core/src/{cryohydrate,polarization,dry_reactions,volatility,anode}.rs`
  (`tests.rs`).

## 2026-12-31

- Split six multi-crate Rust modules into cohesive submodules without altering
  solver outputs or public APIs: `kerotakis-safety/src/lib.rs` (`exposure.rs`),
  `kerotakis-core/src/properties.rs` (`properties/tests.rs`),
  `kerotakis-core/src/instrument.rs` (`instrument/{melting_point,tests}.rs`),
  `kerotakis-core/src/nonaqueous.rs` (`nonaqueous/{tables,provenance_tests}.rs`),
  `kerotakis-thermo/src/unifac.rs` (`unifac/tests.rs`), and
  `kerotakis-core/src/gas_boundary.rs` (`gas_boundary/tests.rs`).
- Split five multi-crate Rust modules into cohesive submodules without altering
  solver outputs or public APIs: `kerotakis-core/src/species.rs`
  (`species/aliases.rs`), `kerotakis-phreeqc/src/dbindex.rs`
  (`dbindex/{parse,tests}.rs`), `kerotakis-cli/src/coverage.rs`
  (`coverage/execute.rs`), `kerotakis-wasm/src/lib.rs` (`catalog.rs`,
  `solvers.rs`), and `kerotakis-cli/src/main.rs` (`stack.rs`, `output.rs`).
- Split five multi-crate Rust modules into cohesive submodules without altering
  solver outputs or public APIs: `kerotakis-core/src/vessel.rs`
  (`vessel/{state,thermal,headspace}.rs`), `kerotakis-cli/src/upstreams.rs`
  (`upstreams/{audit,command}.rs`), `kerotakis-data/src/schema.rs`
  (`schema/{materials,numeric}.rs`), `kerotakis-thermo/src/vle.rs`
  (`vle/flash.rs`), and `kerotakis-core/src/apparatus.rs`
  (`apparatus/{heat_source,tests}.rs`).
- Split six multi-crate Rust modules into cohesive submodules without altering
  solver outputs or public APIs: `kerotakis-phreeqc/src/lib.rs`
  (`databases.rs`), `kerotakis-data/src/chebi.rs` (`chebi/{formula,policy}.rs`),
  `kerotakis-codex/src/quest.rs` (`quest/{types,lint}.rs`),
  `kerotakis-thermo/src/pack.rs` (`pack/tests.rs`), and
  `kerotakis-core/src/{salt_decomposition,starch_amylase}.rs` (`tests.rs`).
- [Copper sulfate pairing](docs/copper-pair-temperature-20261231.md) was
  tested from 25 to 45 °C. Stronger association lowered the predicted
  voltage in equal-temperature cells. The c16 forecast remains unchanged.
- Hardened `kero coverage phases` (`--curve-c=CELSIUS` support, non-panicking
  `SaltCurve::at` bounds and finite-temperature guards) and split
  `kerotakis-data/src/{validate,usda}.rs`, `kinetics_integrator.rs`, and
  `sulfur_iv.rs` into cohesive submodules without altering solver outputs.
- [Seven sulfate solutions](docs/isopiestic-sulfates-20261231.md) tested
  published binary parameters at one water activity. The five mixtures
  gave a mean absolute osmotic coefficient error of 0.00283, compared
  with 0.14606 for WATEQ4F. No bench defaults changed.
- [Salt curves #1103](https://github.com/CrispStrobe/kerotakis/pull/1103) exposed the active crystal, solubility,
  seed requirement and temperature interval in the phase report.
  [Native comparisons](docs/sulfate-activity-20261231.md) separated
  water activity from ion pairing and identified opposing predictions
  for dissolved zinc as pH changes.

- [Mineral equilibrium audit](docs/mineral-equilibria-20261231.md) checked
  zinc in nitrate and reserved new zinc and copper doses. Isolated six
  dissolved zinc complexes behind the forced sphalerite discrepancy.
  Kept the original phase selection and classroom forecasts.

## 2026-12-30

- [Borrowed equilibria #1102](https://github.com/CrispStrobe/kerotakis/pull/1102) rejected incomplete laws and
  malformed reactions, exposed donor details and verified 83 transfers
  at three temperatures. The [carbonate buffer series](docs/scientific-dashboard.md#carbonate-buffer-temperature-series)
  showed a small positive pH bias at all seven temperatures.

- [Phase selection #1101](https://github.com/CrispStrobe/kerotakis/pull/1101)
  fixed ranking with another database's constants and recovered inline
  PHREEQC statements. Added a JSON report and the dashboard's separate
  endpoint controls. Preserved stated solution and gas heats after a
  balloon regression. Chromium confirmed three raw snapshot changes.
- [Controlled replays](docs/scientific-dashboard.md#phase-selection-and-controlled-replays)
  checked ligand doses in sulfate, near-isothermal half cells, carbonate
  concentration, gas enthalpy at each release, wait subdivisions and a
  second fill volume. All 217 original grading records stayed identical.

- [Measurement checks #1100](https://github.com/CrispStrobe/kerotakis/pull/1100)
  fixed three groups of false positives involving selectors and snapshots,
  incomplete solution readings and events outside the requested window.
  All 217 original checks stayed identical. Eight separate endpoint controls
  passed, including three balances based on measured reactant loss.
- [Heat accounting](docs/scientific-dashboard.md#split-heating) at the same
  revision reproduced four original endpoints across twelve subdivisions.
  The two partial conversions closed within 0.1% of the reaction and gas
  term. The larger carbonate dose exposed a 0.522 K timing difference.
- [Hydroxide comparisons](docs/scientific-dashboard.md#which-hydroxide-solid-matters)
  at the same revision covered five sulfate-free solutions and fifteen
  phase sensitivity runs. Zinc solubility depends strongly on which solid
  the solver uses. The preparation leaves its identity uncertain.
- [Classroom replay #1099](https://github.com/CrispStrobe/kerotakis/pull/1099)
  corrected dry permanganate heating, explained the sugar match barrier and
  added three carbonate comparisons. Both d15 checks changed. The other
  215 check records remained identical. The [case review](docs/scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
  retains the remaining discrepancies and model boundaries.
- #1094–#1098 split the solver and CLI modules and aligned native lesson
  comparisons with browser readings. #1099 integrated both CLI checks.
- [Independent comparisons #1093](docs/FOAM-ORACLES.md) cover peroxide
  kinetics, detergent transfer and glassware. The measurements have
  different domains and do not establish transferable foam parameters.

The [planning record before consolidation](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md)
preserves design decisions, architecture, provenance research, earlier
assignments and deferred proposals. Historical checklists describe their
own checkpoints. Use [the current plan](PLAN.md) for active work.

### Independent model and data checks (2026-12-30)

- ORACLE-01. Share source, units, evidence type and pass criteria across checks.
- ORACLE-02. Verify peroxide and detergent source licences, pin inputs and
  reject unreviewed data. Track unavailable or restricted studies explicitly.
- ORACLE-03. Compare peroxide oxygen evolution with independent kinetic
  fits. Distinguish gas volume, foam height and time to a fixed volume.
- ORACLE-04. Compare channel and node drainage laws and their limiting cases.
- ORACLE-05. Check bubble populations, curvature pressure and coarsening
  against gas conservation.
- ORACLE-06. Benchmark yield stress and neck flow against pipe-flow limits.
- ORACLE-07. Integrate actual vessel profiles numerically and verify fill
  and opening predictions against the app.
- ORACLE-08. Estimate parameters with uncertainty on training series only.
- ORACLE-09. Score independent experimental holdouts by source or condition,
  with explicit transfer limits and baseline errors.
- ORACLE-10. Publish a reproducible accuracy dashboard and regression tests
  in existing checks. Keep expensive solvers and downloads off hosted CI.

### Gas production, foam and calibration (2026-12-29)

- FOAM-01. Share the survival law across the Rust bench and inspector.
  Use common numerical fixtures including no production and zero duration.
- FOAM-02. Integrate continuous gas release during waits and stirring.
  Preserve instantaneous pulses. Check 60 seconds against 60 one-second steps.
- FOAM-03. In the replay, track gas escape, bubble collapse and film liquid drainage
  separately. Check gas conservation and prevent double-counting liquid.
- FOAM-04. Use glass profiles, opening area and neck resistance for
  overflow. Separate standing foam, excess and deposited material.
- FOAM-05. Couple temperature to supported reaction rates and foam
  behaviour. Keep unknown temperature coefficients explicit.
- CAL-01. Fit competing models to available published measurements,
  including a persistence baseline. Keep source conditions and units.
- CAL-02. Reserve entire series, report uncertainty and refuse
  unsupported extrapolation. Grade evidence A (independent validation),
  B (fit), C (physical model with estimates) or D (illustration).
- VIS-01. Drive bubble size, merging, wetness, wall films and exterior
  runoff from the physical state. Test frame timing and reduced motion.

### Published calibration data (2026-12-29)

- Fit zinc and aluminium measurements in the inspector and test
  predictions by withholding individual interior readings.
- Add nine air-foam half-height controls and show the conflicting
  time measurements. Preserve the independent local-video fit.
- Compare decay laws against 28 later readings from 14 shaken
  suspensions and show the same comparison on local video volumes.
- Fit two peroxide oxygen series with chronological checks. Integrate
  gas survival within each reading interval and project onto vessel geometry.

### Decomposition energy (2026-12-29)

- Use the gas inventory change to convert standard enthalpies to
  internal energies for rigid sealed vessels. Recompute pressure or
  piston volume immediately after the final temperature is set.
- Check all salt and nitrate rows against a separate endpoint energy
  balance across four gas boundaries and three starting temperatures.

### Failed ignition (2026-12-29)

- Reproduce water loss and the false sugar decomposition warning.
- Restore the pre-spark checkpoint on provisional vaporisation.
  Preserve pressure ruptures. Recheck thermal warnings against the settled inventory.

### Heat and cooling diagnostics (2026-12-29)

- Carry effective wall capacity from the final inventory through the
  [thermal report](docs/scientific-dashboard.md) and inspector. Keep original
  classroom forecasts and separate wall storage from contents and residuals.

### Foam marker sensitivity (2026-12-29)

- Bound [foam volume half-life](docs/FOAM-READINGS.md#what-a-one-pixel-change-can-do)
  over one-pixel changes at each surface, using fit frames alone. Show
  an unresolved upper bound explicitly and preserve it in the export.

### Gas accounting and independent metal comparisons (2026-12-29)

- Route thermal oxygen through the shared gas boundary. Account for
  remaining collection volume before withdrawing any source gas.
- Compare [zinc and aluminium time series](docs/scientific-dashboard.md#independent-metal-mass-loss)
  independently of classroom grades. Keep conflicting observations visible.
- Check command admission and translated sections across grammar modules.

### Sized metal reactions (2026-12-28)

- Use [surviving particle geometry](docs/scientific-dashboard.md#metal-particle-size-and-reaction-rates)
  for acid attack, oxygen corrosion and transfer at wet surfaces.
- Carry measured diameters through the 100 µm reference and keep
  sized metal on the reaction clock during strong-acid displacement.
- Test area scaling, mixed lots, shrinkage and competing zinc pathways.

### Solution readings and competing reactions (2026-12-28)

- Align REST wall calibration with the engine and remove the local verb exception.
- Separate inventory, activity, molality and free amount in the dashboard.
- Check [component and reaction balances](docs/scientific-dashboard.md#reaction-and-solution-balances)
  against the original observations, preserving every classroom grade.

### Vessel heat capacity (2026-12-28)

- Include an optional constant wall heat capacity in the vessel energy
  integral from first contact through emptying. Keep legacy scripts stable.
- Report both heating and cooling on final contents. Show the wall
  contribution in the inspector and in [replay evidence](docs/scientific-dashboard.md#vessel-heat-capacity).
- Bound retries for concentrated aqueous solutions near boiling and
  exercise both convergence and rollback.
- Generate separate wall comparisons without moving observation points.

### Phase inventories and rate coverage (2026-12-28)

- Separate dissolved chlorine from gas in measurements and pressure.
- Share fuel-specific oxygen limits between ignition and sustained
  burning. Keep vapour out of the condensed fuel budget.
- Distinguish missing kinetics from extrapolation. Check both chromium
  carriers and compare the aluminium forecast with independent evidence.

### Sampled waits (2026-12-28)

- Make interval sampling explicit and interruptible. Record pH,
  volume, evaporation and mean reaction rates alongside temperature.
- Compare six schedules with unchanged total time in four classroom
  cases. See the [272 simulated samples](docs/scientific-dashboard.md#interval-sampling).

### Classroom timing (2026-12-28)

- Show temperatures by command in the inspector, including immediate
  jumps, elapsed time and mean reaction rates over individual waits.
- Evaluate kinetic rates along the passive surface heat exchange path
  for open aqueous vessels, including warm solutions and mixed volatiles.
- Compare one wait with ten equal waits in c04, d17, e09 and e18.
  See the [timing controls](docs/scientific-dashboard.md#wait-consistency).

### Measured vessels and drainage (2026-12-28)

- Carry measured bores, material and wall thickness through the editor,
  simulation, paired views, saved commands and recording export.
- Use wall resistance and integrate the diffusion path through the
  unfilled sections for moisture exchange during waits.
- Adjust wall contact and puddle spread as overflow ages. Test area
  conservation and bench bounds on wide bottles.
- Estimate volume decay with held-out frames and pixel bounds.

### Earlier implementation records moved from the plan

These links retain the original dated measurements, PRs and decisions.

- [Phase and energy work](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L2453-L2808)
  covered dilute and concentrated brines, boiling, combustion attribution,
  redox distributions and charge accounting at electrodes.
- [Mechanisms and reference values](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L3094-L3308)
  added Cantera mechanism parsing, source uncertainty and common water constants.
- [Perturbations and lessons](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L3514-L3581)
  traced terminal events, checked the remaining constant mutations,
  investigated fermentation and connected 44 lessons to the catalogue.
- [Material models](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L3740-L4057)
  extended freezing, heats of dilution, hydrate melting, drying agents
  and mineral dissolution. The browser comparison gained a native check.
- [Reviewed decisions](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L4155-L4405)
  covered iron and aluminium conductivities, the KCl fit, solvent mass,
  ionic provenance, partial solution reporting, milk buffering and GUI-093.
- [Solution routing and reporting](https://github.com/CrispStrobe/kerotakis/blob/13d8cd074af566eb8a3859e0cb25f1a8a8fd1bcf/PLAN.md#L4509-L5167)
  incorporated the solved solution into saturation decisions and corrected
  misleading concentrations, repeated messages and contradictory dissolution reports.

## 2026-12-28

**Chalk needs 900 °C** (`thermal.rs`). In an open crucible chalk went at 660 °C and magnesium carbonate at
217 °C: every heating step mixed fresh air into the gas, eight moles for each mole of solid, and the solid
answers to the pressure of its gas in that. A charge that takes nothing from the air now stands under what
it gives off, at the pressure of the room, and gives it off at one temperature. Dolomite no longer cools
from 700 to 664 °C over the flame.
What it taught: over pure carbon dioxide the balances of carbon and oxygen are one equation twice, and
the minimiser has no answer. A hundredth part of air is enough.

**Cooling takes the whole dose** (`bench/cool.rs`). A dose larger than the warmth of the contents down to
absolute zero was cut off there, though what condenses gives up far more: steam three times as much. The
rest is asked again now, as heating has long done against the flame. A portion goes halfway to absolute
zero at most as long as the contents give heat back, or the nitrogen of the flask would turn liquid too.
And steam under a lid stayed steam when one dose took it below 0 °C, where the vapour pressure curve ends.

**Sal ammoniac and hartshorn pay for leaving** (`phase_route.rs`, `salt_decomposition.rs`). Ammonium chloride
sublimed and ammonium carbonate came apart for nothing: a kilojoule carried off 2.7 g of the one, two all
of the other, and the empty dish stood at 275 °C. They cost 176 and 215 kJ/mol now.

**Hydrates find their dry salts** (`phase_route.rs`, `reagents-v1.tsv`). Eleven crystals kept their water at
any heat because the registry lacked what they leave, or, for sodium acetate, spelled it CH3COONa. The last
drops then "boiled" at 1499 °C. Ten dry salts were read from the NBS tables, and calcium oxalate now runs the
curve every thermobalance is checked with: water at 219 °C, carbon monoxide at 455 °C, carbon dioxide at
885 °C. Alum boiled dry leaves burnt alum instead of two sulfates (`dryness.rs`), which gives alumina at
804 °C. An organic salt without a reviewed decomposition is named above 600 °C; it used to stay without a word.

**What freezes through gives off the heat of its parts** (`cryohydrate.rs`, `enthalpy.rs`). Twelve more salts
have a lowest point, four printed and eight worked out. Lithium hydroxide, sulfide and the oxalates are booked
as base, or as acid and base, and had none. Their crystals took that base along while the snapshot of the step
kept it, so it was priced as neutralised, 56 kJ/mol, and the end depended on the dose. Baking soda gave back
25 kJ/mol as it crystallised and took 16.7 as it dissolved: one was asked of the free ions, the other of the ion
pair with the name of the salt. Citric acid kept the heat of its first proton, and a thirtieth of the sal
ammoniac stayed dissolved in the ice.
What it taught: weigh the heat of a finished block against that of its parts. None of these showed in a
temperature that merely looked wrong.

**A hard chill makes ice** (`aqueous.rs`). 100 g of water with 8 g of potassium iodate, cooled by 30 kJ at
once, stood at -47 °C as a clear liquid, and in small doses at -0.8 °C half frozen. The chemistry was asked
at -47 °C, before the ice had its turn; the databases' constants, run on that far, dissolved 40 mol/kg of air,
and no freezing point was left. A solution is worked out no colder than it freezes now, as it has long been
worked out no hotter than it boils. Iodate, chlorate, trisodium phosphate, borax and the oxalates end at the
same temperature however the cooling is dealt out.

**Washing phosphate no longer stops the solver** (`aqueous.rs`, `solubility.rs`). Na2HPO4·12H2O warmed in
small doses failed at 30 and 34 °C with "did not converge". Two reasons. The search went on taking plain
steps past temperatures it had already ruled out, down to -0.5 °C, and each step corrected the limit of the
crystals for a temperature the vessel never sees. It halves what is left now. And a solution counted as at
rest up to 0.2 % past its limit and beyond that let all of the excess out at once, so the heat jumped and no
temperature fitted. The share begins at nothing now. Taken salt by salt that made two nitrates that drink
each other's water lose half a kilojoule; it is taken once, for all of them together.

**Cooling in passes kept only the last route** (`bench/cool.rs`), so steam that condensed by the cited phase
route was filed as calculated (`th-097` of the curiosity corpus). The baseline is unchanged.

**The kiln lesson gave too little heat.** It claimed 8 kJ take 10 g of chalk past 1000 °C. Warming alone costs
9.7 kJ up to 885 °C. It gives 15 now, and a third of the chalk goes.

**Calcium chloride is not melted twice** (`thermal.rs`). The registry has it melt at 782 °C, the thermal
records at 775 °C: in between it was solid for one and liquid for the other, and the melting took its heat
twice. Where the bench pays for a melting, its own melting point counts.

**Chromium(VI) oxide turns green** (`salt_decomposition.rs`): Cr2O3 and oxygen from 250 °C, for 19.65 kJ/mol.

**Phenol melts and freezes under water** (`aqueous/rebuild.rs`, `enthalpy.rs`). At its melting point the
aqueous solver took all that lay undissolved for crystal, half a kelvin higher all for melt, and found no
temperature between the two: it failed at each step of the melting. Crystal and melt now both dissolve
and stay what they are, and the phase route alone melts and freezes, for the heat it costs.

**What freezes does not warm past its melting point** (`phase_route.rs`). Freezing went round four times
before the heat of the first round was spent, so a liquid cooled below its melting point rose above it
and melted again in the same step.
What it taught: the room's clock had lived off that. It asked whether the melting point still lay ahead,
and a vessel resting on it by a rounding error below it was told no.

**The boil comes before the question** (`solve/phase.rs`). The last kilojoules took a strong solution of
soda or Glauber salt to 287 °C, and the aqueous engine was asked about liquid water there. Where it has
no answer the boil is now paid first, the measured curves take out what the rest cannot hold, and
the engine is asked about that.

**A bath pays for melting** (`phase_route.rs`). Phenol that melted in a bath at 60 °C cooled the vessel in
it to 50 °C.
What it taught: this too was hidden while phenol had no heat of melting.

**Dry baking soda no longer cools over the flame** (`curated.rs`). It went from 80 to 51 °C, with two
solver errors in every step: the water of the reaction lay as a film of micromoles on the powder. It
now leaves with the carbon dioxide and is paid for as steam.

**31 more solids melt** (`salt-melts-v1.toml`, `phase_route.rs`). They had a melting point and no
heat of melting, so silver nitrate lay in the crucible as a crystal at 500 °C with a warning beside it. The
heats are read from two bulletins of the Bureau of Mines, Circular 500 and the International Critical
Tables, and seven of them agree with NASA's records to one per cent.
What it taught: the circular of 1952 gives zinc chloride 5.5 kcal/mol, the bulletin of 1984 gives 2.33.
One printed source is not a check. And once a solid could melt, three rules turned out to mean
"liquid at room temperature" where they said "liquid": potassium iodide dissolved in its own melt,
phenol's vapour was counted as a gas bubbling through it, and both had been hidden by the missing number.

**Magnesium sulfate falls apart at one temperature** (`salt_decomposition.rs`). The open-air
equilibrium started each step under fresh air and ended it up to 60 K colder than the last. It is now
a row like that of copper sulfate. The same solver gave up on potassium and sodium bromide, whose
two elements only ever come together, and that is mended (`gibbs.rs`).

**Two nitrites fall apart** (`salt_decomposition.rs`). Sodium and potassium nitrate left their
nitrites, and those lay in the crucible at 1500 °C. From 750 and 800 °C they now give nitrogen and
oxygen and leave the oxide.

**A mixed solution boils like the part of it that was measured** (`electrolyte.rs`). Measured boiling
points counted only where they covered nine tenths of the charge. Potassium bicarbonate turning into
carbonate has two thirds, so an ion model for 25 °C answered at 113 °C: 34 K above water, or 11 K
where that was past believing. The solver went to and fro between the two and gave up. Potash alone
was measured, 15 K. The measured part now counts from a third of the charge and decides from two
thirds.
What it taught: the solver was not at fault, and making it more patient only hid the step.

**Copper nitrate turns green, then black** (`acid_nitrates.rs`, `salt_decomposition.rs`). Its blue
crystals melt and boil down, at 170 °C green basic copper nitrate is left, and at 215 °C that turns to
black oxide under brown fumes. The bench used to leave dry copper nitrate, which no solution gives,
and it lay there at 1500 °C.
What it taught: the reader of formulas took the nitrogen and the three hydrogens of Cu2(OH)3NO3 for
ammonia, so the solid could not dissolve in anything.

**Three nitrates lose their acid with their water** (`acid_nitrates.rs`). Iron(III), aluminium and
chromium(III) nitrate stayed as they were up to 1500 °C. No dry salt comes of them: they melt, boil
down and give off nitric acid until the oxide is left. The metal keeps the water that its acid needs,
and at 150 °C both go. The loss of weight agrees with three measured ones within 0.5 per cent.
What it taught: posed at an ionic strength of 30, a database had the acid of the chromium melt boil
off at 96 °C, below the boiling point of water. Such a melt is not posed any more. And a little ice
in a solution too strong for the freezing model used to lie there at 1500 °C.

**Metal nitrates end as their oxides** (`nitrate_decomposition.rs`). The nitrates of magnesium,
calcium, strontium, barium, zinc, nickel and cobalt had no temperature at which they fall apart, so
a crucible held them unchanged at any heat. They have one now, with its heat, from a review of the
National Bureau of Standards (Stern 1972); cobalt leaves its black Co3O4.
What it taught: the residue of a boil was solved at the temperature all the heat would have
given it, for a moment 4000 K, and there zinc oxide came out as metal. The ceiling now holds first.

**The nitrates of nickel and cobalt melt through their crystal with three waters**
(`own_water.rs`, `solubility.rs`). A melt in its own water knew the first crystal and the dry
salt. It now knows every crystal in between, and where water is short two neighbours share it. The
curve of cobalt nitrate comes from the International Critical Tables up to 91 °C.
What it taught: 90 g of barium hydroxide in 100 mL of water used to rest at 78 °C with 990 g/kg
dissolved, where 841 is the most it holds. A test had been worked out for that wrong state.

**What happens at a metal follows the temperature inside a wait** (`wait_course.rs`). A strip in
acid, copper in iron(III) chloride and foil in lye now go at the temperature of each moment: from
where the step began, as the room and the open surface cool it and the reaction warms it. The heat
of the reaction comes from a trial solve, since most of it can lie in what the ions do to each
other, and it is taken only where it would be felt. The share of it that is left at the end counts
from when it was released, and the vessel dries as warm as it was. Magnesium ribbon that is gone
within minutes used to leave 100 mL of acid at 53 °C after 45 minutes; it is 32 °C now.
What it taught: the plan named only the warming inside a wait. The test that was to lose its
allowance showed two larger faults beside it: a hot vessel was taken to start at the temperature
it ended at, and displaced metal and lye kept all their heat however long the wait.

**Marble in hot acid, and hot water that dries beside a slow reaction, start hot too**
(`mineral_rate`, `clock.rs`). Looking for the same fault elsewhere found it twice. Lumps now
follow the same course of temperature, and the solves they need anyway say how much the
dissolving warms. Water at 60 °C with iron powder in it lost 0.024 mol in an hour, where water
alone lost 0.065; now both lose the same.

**Densities that were measured part of the way are used that far** (`volumetrics.rs`). Propanoic,
butanoic and lactic acid and acetonitrile were weighed in water up to 40, 62, 9 and 16 per cent.
Forty per cent propanoic acid reads 1.02 g/mL as measured, not 0.99. From the last point on the
saving of room fades evenly to none in the pure liquid, and the bench says that this is assumed.

**What is drier than the room draws water from its air** (`drying.rs`). The air in a vessel's mouth
let water out and never in. Now it goes the way the pressures say: into strong solutions, into a
beaker colder than the dew point, and onto dry salts, each of which counts as its own saturated
solution. No list of drying agents is kept. In a room of 50 % calcium chloride, magnesium chloride, soda
lye and potash flow away, and table salt and saltpetre stay dry.

**The vapour over a strong solution is that of its temperature** (`electrolyte.rs`,
`activity_at`). It was read off boiling points and taken for the same in the cold. The heat of
dilution, which the bench had, takes it to any temperature, and for 15 salts the vapour was also measured between
22 and 40 °C (International Critical Tables III). Humidities over saturated solutions (Greenspan, NBS 1977), which are
only a check, came from 43 to 28 % for calcium chloride (about 29), from 57 to 45 for potash (43.2)
and from 18 to 8 for lithium bromide (6.4).
What it taught: salts with little heat of dilution had been right all along, and those with much were
all wrong the same way. That pointed to the one missing relation.

**A melt of a hydrate gives its heat to the room during a wait, and a dry salt with its first drop of
water makes crystals** (`own_water.rs`, `mixed_melt.rs`). Calcium chloride left standing went to 130 °C over three
days; two drops of water on dry magnesium chloride ended in a solver that found no answer.

**Crystals take water from the room's air, or lose it to it** (`phase_route.rs`, `turns_in_air`). The energies
that tell when a hydrate dries by heat also tell what steam stands over it in the cold. A dry salt now goes step by
step to the crystal that stands beside air of 50 %: white copper sulfate turns blue, magnesium sulfate and barium chloride
take their waters, sodium phosphate with twelve, white vitriol, washing soda and Glauber's salt crumble, and blue vitriol, Epsom
salt, borax and hypo keep. Only steps whose steam was measured count; an estimated entropy is good
enough for a drying temperature, and here it would be a factor of five in pressure.
What it taught: a drop of water on magnesium chloride kept it dry for ever. The salt was still warm from the drop as the wait began, gave
off the first trace of water, and had nothing left to start from. It now begins once it is cool.

**Strong sulfuric acid draws water from the air** (`electrolyte.rs`, `LoneAcid`). The vapour over it was
measured from 10 to 95 % (Greenewalt, in International Critical Tables III), and an acid alone with its
water now dries, or grows wet, by that table until it has the room's vapour, at 43 %. Acid of 95 % used
to lose all its water to the room and end up pure.
What it taught: the first try drew nine times too much. The height of the liquid was scaled with
what is volatile in it, so one drop of water on pure acid filled the beaker to the rim. It now counts the litres that came or went.

**A slow machine no longer ends a BASIC program that a fast one finishes** (`KeroBasicAdapter.cpp`).
A program had two seconds by the clock. The longest one of the corpus takes 0.25 s
alone, and in a full test run, beside all the others, its test failed once and passed when repeated. The
failure's own message was not kept, so the clock is the likely cause, not a proven one. The budget of a million
statements ends a runaway at the same place everywhere; the clock now allows 30 s.

## 2026-12-27

**A little alcohol in much water is as volatile as measured** (`thin_solution.rs`). The group model
made alcohols and acetone up to three times too active in cold, thin solutions, so a beaker lost
its last alcohol too fast. Henry's constant, the heat of dissolving and two heat capacities now fix
the thin end for six liquids, and one shape for all, consistent with the water beside it, leads
over to the model. Its one number was set by ethanol. Methanol and acetone, which had no part in
it, came out better, 1-propanol the same. What it taught: the first trial took the heat of
dissolving as constant and made warm 1-propanol worse; ethanol alone would not have shown it.

**The separating funnel and the column share alcohols out as measured** (`bench.rs`). They still
took the group model for both layers. The water side now has the values above, and for five
alcohols the alkane side has what isooctane takes up out of the gas. Three distributions between
water and isooctane that were shaken, and are in none of these numbers, came from 3.4, 2.8 and 1.4
times off to 1.3, 1.2 and 1.2 (ethanol, 1-propanol, acetone). 1-Propanol can be extracted at all.
What it taught: with only the water corrected, methanol and ethanol no longer parted on the column.
The limit in that test was right, and the fault lay in the other solvent.

**Two liquids warm, cool and shrink as measured, or the bench says that it does not know**
(`volumetrics.rs`, `hmix.rs`). 45 pairs of liquids now have a measured heat of mixing where eight
had one, and six more a measured volume with water. Chloroform with acetone goes from 25 to 41 °C;
it used to do nothing. Heat is counted layer by layer. Acetic and formic acid take the room in
water that they were measured to take: half and half, acetic acid read 1.02 g/mL, now 1.05. A pair
without a row says so once, where there is enough of both to notice. What it taught: acetone in
water had its heat from the group model, "checked in sign and shape". The size was never checked,
and was a quarter of the measured one. Set against all the pairs, the model finds a third to a half
of the heat between organic liquids, so it fills no gaps here.

**Strong acids of vinegar's family warm or cool the water they are poured into** (`hmix.rs`,
`enthalpy.rs`). Formic acid warms its own volume of water by 5.6 °C, propanoic acid cools it by 5;
both used to do nothing. A row of measured heats alone would have been wrong: when an alkali took
the acid away, the mixing heat would have come back out. The dissolved molecule is now counted from
endless dilution, as ions are, and the neat liquid carries the heat of getting there.

**The numbers of the browser's reference are an ordinary test** (`browser_snapshot.rs`). A last
digit that moved in a lesson had passed every check before the merge and turned main red after it.

**Every liquid of the shelf has a vapour pressure with a measurement or a tested rule behind it**
(`dryness.rs`, `vapour-pressure-v1.toml`). Below their boiling points most followed Trouton's rule
or a straight line. At 20 °C that made octane 1.6 times and butanoic acid over 5 times too volatile,
and aniline 2.6 times at 60 °C. 23 more liquids now have the curves of the International Critical Tables, and seven
the data sheet of the U.S. Coast Guard. The heat of vaporisation falls as a liquid warms, by one
number for all of them, water included. The rest take a rule fitted to the curves, off by 6 % in
the mean where Trouton's was off by 16. The mixtures with water that Lecat boiled in 1918, which had no
part in it, are now met within 0.8 K in the mean, before 1.1. What it taught: printed tables carry
the wrong substance too. The row for amyl alcohol reaches one atmosphere six degrees below the
boiling point printed beside it.

**Nine liquids have measured vapour pressures** (`vapour-pressure-v1.toml`). Checking the above
against partial pressures of 1928 showed ethanol 5 % and 1-propanol 13 % too low as pure liquids: each
had a line through one point of a safety sheet, printed to two digits, and the boiling point.

**Heating makes nothing colder** (`solve/phase.rs`, `own_water.rs`, `gas_boundary.rs`). A sweep over
the 115 salts of the solubility table found 50 that a burner cooled: caustic potash from 218 C to
-7 C, ammonium carbonate from 25 C to -104 C. What it taught: every part kept its own books in
order and the step as a whole did not. Steam took all the heat before the crystals asked for
theirs. The residue of a boil was looked at one step too late. Bubbles left at the temperature the
dose alone would have made. And a search for "the" temperature of a given heat found, where there
are two, whichever the halving hit. The dry salt of calcium chloride used to crystallise where the
crystals with two waters do; it, four waters and one are on the shelf now, with the steam pressures
measured over them.

**Cobalt and nickel sulfate stop at one water** (`reagents-v1.tsv`). A review by the U.S. Bureau of
Mines has the heats that the NBS tables lack. What it taught: a printed table can contradict itself.
The Gibbs energy of cobalt sulfate with one water does not follow from the heat and entropy in the
same line. And pressures printed for "one water" lay above those of pure water.

**Dry crystals give their water off in steps** (`phase_route.rs`). Heated in a crucible, blue
vitriol went from five waters to none at one temperature. A hydrate now becomes, of all the drier
crystals on the shelf, the one over which its steam reaches one atmosphere first. Copper sulfate
got its crystals with three waters and with one. What it taught: a tabulated temperature of
dehydration says where the last water leaves, and had been used for the first. And the aqueous
engine counted crystal water as solvent, so a dry monohydrate "dissolved in itself" at 107 C and
came out as a mixture. Crystals of one salt with nothing beside them are now left alone.

**The steps stand beside measured vapour pressures** (`phase_route.rs`). Eleven pairs from the
International Critical Tables VII come out 1.2 K off in the mean. The one pair that did not fit,
nickel chloride with four waters and with two, was 16 to 22 K off because of a Gibbs energy in the
NBS tables: six measured pressures over that crystal agree with one another and not with it.
Nickel chloride has its two drier crystals now. What it taught: a table of measurements that a
rule was not made from also checks the numbers that went into the rule.

**A little water on white copper sulfate is shared out rightly** (`set_solid`). The heat of
hydration boils part of the water off. What was left stayed where it was at that moment, so dry
salt lay beside crystals of three waters. The bench now finds the steam at which the lever rule
and the heat both close. Two held-out cases had been written for a salt that takes and gives
five waters at once; their figures were worked out again by hand, from the Critical Tables and
the heats of formation, before the bench was asked.

**An open beaker dries up** (`drying.rs`). Every volatile liquid and acid leaves through the still
air between its surface and the rim, then through the plume above; the room holds half the water
vapour it could (ISO 554) and gives the heat back. The column's onset of turning over is fitted to
Buell and Catton's, the plume is Dollet and Boulogne's, the diffusivity of water vapour Marrero and
Mason's, the others follow Fuller's volumes. A solution stops where its vapour is no more than the
room's, so salt water dries up and magnesium chloride stays wet. The reactions of a step come before
its drying: at first an ester evaporated for a day before lye could split it.

Three older mistakes came to light by it. A wait on something hotter than 100 °C was walked in 512
steps at most, so in ten days each step was long enough to heat or chill the vessel by hundreds of
kelvin while its phases were asked, and a strong solution boiled dry on the way to the room. The
steps are now as short as the vessel is quick, and once no melting or boiling point lies ahead the
rest is one closed form. And the heat of mixing met the vessel whole during a wait, where the room
makes good most of it. Third, the clock did not know that a hydrate sets as it cools: melted Glauber's
salt was cooled to the room at once, warmed again, and told twice. It now holds its melting point
for the hours it takes. What it taught: each half of the way has a law, the two in series have no
open measurement we could find, and the plan says so.

## 2026-12-26

**Epsom salt and nickel sulfate lose their crystal water in steps** (`solubility-v1.toml`). Three
crystals came onto the shelf. For magnesium sulfate the crystals alone changed nothing: the ion
model kept dissolving it, far past the 3 mol/kg it was fitted to, so none of them ever had a
reason to come out. The measured curve holds for it now, as for the other salts of that table.

**Salts lose their crystal water in steps** (`solubility.rs`). A row of the solubility table named
one crystal, so iron(II) sulfate boiled as the heptahydrate and cobalt sulfate became the dry salt
at 41 C. A row now names the chain, and the solution lets out whichever crystal lies in it at that
temperature. Ten crystals came onto the shelf, with the heats and curves of the NBS tables, the
International Critical Tables and Seidell. What it taught: the shelf had two opinions about where
a crystal ends, its melting point and its measured transition, and on cooling the solids went back
and forth between them. A measured transition now decides for both.

**Two metals in one melt act on each other** (`mixed_melt.rs`). A metal that water holds loosely
takes the place of water around one that it holds tightly, by the difference of the two
stiffnesses; no number was added. 127 measured solubilities of two salts in one water, from the
International Critical Tables, bear it out: 1.16 off in the logarithm in place of 1.69. Zinc with
sodium nitrate now melts where it was measured to, so five of eight mixtures hold. What it
taught: a rule found on three pairs of nitrates was only worth taking after chlorides had been
asked too, and "not measured" must not count as zero: aluminium nitrate fell to -10 C by that.

**More hydrates give up their water** (`phase_route.rs`). A hydrate dries where its heat and
entropy of drying balance. Without a Gibbs energy the entropy was missing, and the crystal went to
hundreds of degrees with its water in it. The water of the fifteen hydrates with both numbers gains
147 J/(mol K), 141 to 159, so the heat is enough: iron(II) chloride, strontium hydroxide,
potassium carbonate, sodium sulfide and manganese sulfate now dry. Copper nitrate and tin(II)
chloride give off acid first and stay out. What it taught: a first mean, 149, came from ten of
the fifteen; the test over all of them found it.

**Trisodium phosphate and ammonium alum melt** (`own_water.rs`, `mixed_melt.rs`). The first
needed its heat of melting; the second is new on the shelf and needed none, and comes out 10 % too
high. A strict test, that a mixture holds more heat the warmer it is, then found three faults that
older salts had too: curves of drier hydrates taken for those of the dry salt, alums weighed on
another scale than their melt, and a search that ran out of passes polishing two solids while a
third wanted to form, or stopped in the last film of liquid, so that two dry salts traded ions. What it taught: an allowance in a test (here 300 J "for cobalt nitrate")
hides more than what it was made for.

**Melted hydrates with other salts in them** (`mixed_melt.rs`). The solids are those that
make the Gibbs energy the least, found by the same search as for brines below 0 °C
(`least_energy.rs`); what each crystal is worth comes from its own solubility and heat of
melting. What it taught: ideal mixing puts the melting points far too low, and one number a
salt mends that for chlorides but not for nitrates. And compare with mixtures that nobody
looked at before: the three used on the way looked fine by a kind measure, and of five fresh
ones only two held.

**Damp test paper has a pH of its own.** The litmus test knew ammonia and nothing else: over
vinegar or sulfur dioxide it had nothing to say. Now the water in the paper takes up every gas that
reaches it, from a bubbling vessel, a headspace or the vapour over a solution, and a charge balance
gives its pH (`damp_paper`). Solubilities and acid constants follow from one set of formation data
(NBS tables 1982) and agree with the measured Henry and acid constants used elsewhere. What arrives
in half a minute is limited by diffusion, so dilute hydrochloric acid does not turn the paper and
concentrated acid does. For ammonia the old floor of 0.1 % stays until a measured one is found.
`test v1 blue_litmus` holds blue paper there, which shows acid gases and is
bleached by chlorine; `litmus` is still the red one. Nitrogen dioxide
and sulfur trioxide turn the paper red by the nitric, nitrous and sulfuric acid they make in it.

**Bubbles take every volatile along, not only water.** A gas that bubbles through spirit now
leaves with alcohol and water, each by its pressure over the mixture; hydrogen chloride leaves strong
hydrochloric acid that way and ammonia its water, while acetic acid hardly stirs. The vapour over
spirit was compared with what Smith weighed at 25 and 55 °C, the acid's and the ammonia's with
tables of their pressures. Two mistakes came to light: water over an acid too strong for the solver
counted as pure, and what a boiling liquid gives off counted as a gas that bubbles through it, which
left boiling toluene at −38 °C. The held-out cases caught the second.

**Turmeric is an indicator**, yellow to reddish-brown at pH 7.4 to 9.2, and paper soaked in any
indicator now names its colour. A drop on paper is acid or alkaline by the way it moves the pH,
and a poured liquid by its own; the lists of names that decided it are gone. A liquid with two dyes has the word of the mixture: an
indicator gives the word only when the other dye leaves its hue as it is.

**A bubble holds water vapour too.** A gas began to bubble once its own pressure reached that of
the room, and warm water kept too much of it: a tenth at 45 C, twice as much at 82 C. The
threshold is now the room's pressure less the vapour of the water, one rule for every gas that
bubbles off, for doses and for the oxygen that air gives to water. Measured amounts of hydrogen
sulfide between 20 and 60 C (Winkler) and of the oxygen of air between 5 and 25 C are met.
The vapour leaves with the gas, and its heat with it (`gas_boundary::carry_vapour`): a cold fizz is
0.2 K cooler and a hot one several, as far as the room has not warmed it again on a long wait.
Hydrogen sulfide and nitrogen got the temperature curves of phreeqc.dat where a dataset had only
one constant heat for them; at 60 C that heat was 15 % off (`gas_phases::MEASURED_CURVES`).

**A gas led into a solution reaches what binds it.** Water first took what it could hold and the
rest left, before a metal or a base saw it: soda lye was half neutralised by twice the hydrogen
sulfide it needs. Now the solver gets as much as the other matter could bind and lets the
remainder bubble off. A gas that dissolves also warms the water, by the slope of its solubility.

**A wet crystal does not outlive its transition.** Lithium chloride monohydrate came onto the
shelf and stayed a crystal in its own brine at 154 C. The rule that gives a dry salt its water
back had no counterpart; manganese and cobalt salts had the same fault unseen. With it three
others showed. At a transition both forms were each given all the free room in the solution, so
it was filled twice. A solution too strong for the equations let its crystals out at the
temperature before their heat was counted, and 88 C fell to -10 C. And the note that melting is
not modelled came up for crystals that had simply dissolved. What it taught: walk a new
substance through its transition in small steps, up and down again.

## 2026-12-25

**Four more crystals melt in their own water**: potassium alum, iron(III) chloride and
nitrate, barium hydroxide. The missing number was the heat of a solution as strong as the
crystal, and it follows from the heat of melting. What it taught: look for the quantity
that was measured, not for the one the table asks for.

**The same heat, in one dose or in fifteen.** Two red tests about baryta looked like
limits to move. Cooling it in small doses instead ended 22 degrees off, and a check by
hand found three faults: hydroxide has two names and the melt knew one; a salt that takes
up heat as it crystallises came out for nothing (`let_crystals_out`, any salt); and dry
salt beside a melt made one content of heat fit two temperatures. What it taught: split a
dose before believing a number, and never move a limit before the heat adds up.

**Mixed brines have a lowest point of their own.** Ice, crystals and liquid are shared out
by least Gibbs energy with the ColdChem model, and the heat of the vessel picks the
temperature; no point of a mixture is stored. Table salt forms its dihydrate in the cold.
What it taught: at −60 °C the model's energy is not convex for very strong brines, and a
Newton step judged by its slope alone went round in circles. Each step has to lower the
energy itself.

**Hydrogen sulfide leaves water with time.** Acid on weak sulfide used to send all its gas
off at once, below the strength at which a bubble can form, and acid on strong sulfide kept
what saturates the water for ever. Both now follow one rule, the one of ammonia and carbon
dioxide: what is over saturation bubbles off, the rest leaves through the still surface with
a time constant of hours. The rule made for sulfide alone (`carbonate_endpoint`) is gone.
Dissolved hydrogen sulfide also smells now, of rotten eggs, and the lab warns of it.
Under a stopper it shares itself between water and air, as the other gases did already, and
its heat is counted: the datasets had it, under the formula and not the bench's own name.
So acid warms a sulfide solution, and the warm water keeps less of the gas.
Sulfide poured into strong acid failed: at the limit between two datasets each handed the step to
the other. Now the one that is valid at the strength keeps it, whatever the substance.

**Sulfide and the higher states of iron, chromium and manganese stay in the strong model.**
A pinch of iron(III) hydroxide or permanganate took strong potash from pH 12.6 to 11.5. The
brine dataset now holds each state as a component of its own, as all datasets do with
nitrogen and sulfur (`redox_isolation`, now by a list), so nothing turns into another by
itself; a mixture whose states could exchange electrons goes to the dilute datasets, which
have the reaction. Metal sulfides came along by the rule for metals. What it taught: all
unit tests passed while no such solution could be solved, because the hold on a state
rewrites a reaction that is no longer there; and a scan that compares numbers must say
where there is none.

**Chromate, nitrite, ferrocyanide and ferricyanide stay in the strong model.** Their
potassium salts, and sodium's with the first two, have measured coefficients (May et al.
2011, as tabulated in pyEQL), so whole solutions of them are covered and not just traces;
lead, barium and silver chromate came along by the rule for metals. A pinch of chromate
took strong potash to pH 14.7 and 38 degrees too cold; it now leaves it at 12.7. What it
taught: an anion needs its acids too. Nitrite without nitrous acid, which the dilute
datasets have from a file of their own, gave pH 0.9 for 3.3, and a test now asks this of
every anion. Plain `Cr` is chromium(III) in the ledger and chromate in the dataset, so a
price is refused where a dataset lacks the oxidation state.
Water that is strong by ammonia and not by ions keeps a metal on the dilute dataset, since
the brine dataset has no word on that metal beside ammonia.

**The rule covers calcium, magnesium, strontium, barium, manganese and iron(II) too.** The
brine dataset has these metals, but says nothing of calcium beside phosphate or of iron(II)
beside hydroxide. It now takes a reaction where it has neither a coefficient nor a complex
for the metal and its partner, so nothing binds twice. A pinch of iron(II) sulfate leaves
strong potash at pH 12.3, where it went to 11.3. What it taught: the choice by metal and
ligand switched datasets even when the one in use had the complexes; and a definition of a
solid at the head of every input made the engine sort all coefficients anew each time, four
to five times the work once the dataset had grown. It goes in once per instance now.

**A pinch of a metal salt no longer moves a brine to a dataset for dilute water.** The
brine dataset takes nine metals from the two others by one rule: every species and solid
whose reaction closes over ions it has (`brine_metals`). An ion without coefficients gets
the median of the measured salts of its charge type (`charge_analogs`; each salt predicted
from the others misses by 0.06 to 0.09 in log activity at 1 mol/kg, against 0.09 to 1.04
with none). What it taught: with no coefficients a complex of charge three is made
thousands of times too stable by the electrostatic term alone, and silver stayed dissolved
in hydrochloric acid; a dataset defines the electron like an ion, so a rule about "known
ions" let copper(II) turn into copper(I) and acid in salt water, which only a case with a
known outcome showed, not a comparison with the step before; and a limit on pairs of ions
says nothing about an acid that is alone.

**Crystals melt in their own water as one state of salt, water and heat.** A melted
hydrate is a very strong solution, so its solubility and its heats of solution and dilution
say where it melts, what that costs, and how warm a seed crystal makes a cold melt
(`own_water.rs`). A heat pack runs from beginning to end. What it taught: a big step of heat
passes the drying temperature before the crystals have melted, so melting is asked first;
a wait must be walked in small steps while a melt sets, or the room takes too little; and a
crystal whose curve crosses its own strength melts at that point sharply, which has to be
its melting point or heat is lost.

**Hot solutions left standing crystallise, whatever the salt.** Potassium nitrate and six
more kept a solubility ledger of their own that only the `cool` command asked; left to cool
in the room they stayed dissolved at two and a half times their limit. Their points now feed
the common table. Found by reading a lesson's output after changing it. The command has no
path of its own any more: chilled in one dose, a solution of any salt lets its crystals out
and closes the balance on the temperature they hold the rest at.

**Checks that finish.** Main had published nothing for a day. Jobs that run on `always()`
ignore cancelling, so the tests of superseded runs stayed in the queue for hours with the
newest run behind them, and every merge cancelled the run before it. The tests took 84
minutes on the runner; at optimisation level 1 the whole suite takes 13 here, and 6 more to
build. What it taught: time a job's wait and its work apart before making the work faster.
And the level found a fault of the compiler: one remark about iodine and toluene was
missing. LLVM 22.1.6 in Rust 1.97.0 answers `x != Some(None)` wrongly at levels 1, s and z
where the same function also flattens `x`; a program of 20 lines shows it. The release's
level 3 was right. The engine asks two plain questions there now (`layers.rs`).

**An answer no longer depends on what was solved before.** A solve that holds an element
in one oxidation state redefines species in the engine, and such definitions stay for the
life of an engine instance. One instance served all of them, so the pin of an earlier solve
reached a later one that left the element free: iron held in two states lost all its
iron(III). Every set of redefinitions now has its own instance, in the terminal and in the
browser, eight at most.

**All 56 mixtures of two redox salts with soda have an answer** (four had none: iron(II)
with manganese(II), with and without acid, dichromate with manganese(II) in acid, iron(II)
with sulfite). Besides the pins: a trial of the electron search made methane from soda;
the search climbed above the potential water allows although the balance was met; what an
accepted balance misses was judged by a second, tighter limit; and a potential that ends
with its couple was an error instead of another round.

**A strong solution keeps the model made for its strength.** The dataset for strong brines
knew no nitrate, phosphate, acetate, formate or citrate, so a pinch of any of them moved
the whole solution to one for dilute water: potassium carbonate of 5 mol/kg went from pH
12.6 to 14.2 on a little citric acid, and from 58 to 27 °C. It has them now, with measured
coefficients, and so have iodide, fluoride, thiocyanate, chlorate and perchlorate: salts
from May et al. 2011, nitrate mixtures from the Extended AIM list,
citrates fitted to water activities of the NIST ThermoML archive (`fit_citrate_pitzer.py`).
The strength is asked first, and only a partner without coefficients moves a solution to
the dilute datasets. The gas that spent acid and soda give off is bounded by the range of
the model in use, not by 1 mol/kg for all.
A little sulfite, thiosulfate, hypochlorite, iodate or organic acid no longer moves a
strong solution to the dilute datasets either: two millimoles had cooled strong potash by
40 degrees, because the Davies equation at 9 mol/kg turned its carbonate into bicarbonate.
A closed brine with soda and hydrogen bromide had no answer at all, because the engine mixes
no ideal with real gases; the two gases added to that dataset have critical constants now.

**What boils or breaks during a wait does so at its moment.** A wait whose contents
passed a boiling or melting point was solved to its end first and paid the latent heat
afterwards; the glass was judged only then. A closed bottle of peroxide held 3.6 bar after
one wait of ten minutes and burst in four shorter ones. The rate solver now hands the
vessel back after each small change of temperature, or when the glass reaches its rating;
the phase engines settle it, and the solve goes on. Mixtures with ethanol and closed
vessels agree over any cut.

**Heat for roasting comes from one balance.** Dry salts and nitrates that come apart
were charged the reaction heat on the light residue alone: lead nitrate, aluminium
hydroxide and nickel carbonate ended at -273 °C. `roasting.rs` now finds extent and
temperature together, from the heat held before, the reaction enthalpy and what the
products and the escaping gas hold; salt that is left stands at its onset. A test runs
every row of both tables. New rows: hydrogen sulfates and potassium persulfate give the
pyrosulfate, that gives sulfate and sulfur trioxide, and water takes it back; strontium
and nickel carbonate leave their oxides.

**What a step makes may boil or freeze within it.** The record of how a step began counts
such a change as already paid. For matter the step itself had made, that left less than
none of one phase, and the whole answer was refused: copper won from its oxide by zinc,
and permanganate heated with alcohol. Now no substance may stand below zero, all its
phases together. One of two copies of the correction is gone; it dropped such matter.

**Five more oxides meet water.** Strontium, potassium, phosphorus(V), sulfur(VI) and
chromium(VI) oxide, with heats from the NBS tables. The rule that made barium hydroxide
now also takes products that are liquids, sulfuric and phosphoric acid. Chromium(VI) oxide
has no acid of its own to become and dissolves as chromate and protons. The oxides that
leave strong lye or acid carry a hazard class; sodium, lithium and barium oxide had none.

**A neat liquid acid gives its heat of dissolving** wherever its formation enthalpy is
known. Phosphoric acid had none.

**Hydroxide paired with its metal counts.** BaOH+ and SrOH+ were left out of two sums.
The solubility let 15 % too much strontium hydroxide in, a little in each round, and the
heat balance took the hydroxide for neutralised, so that the crystals warmed the water they
should cool. Barium sulfate falling from barium hydroxide now has its heat. The pairs are
priced by minteq.v4, which has the NIST values.

## 2026-12-24

**Aluminium and its oxide skin.** Aluminium was left out of the activity series, so foil
did nothing with any metal salt. It now gives its electrons to the ions that can hold it
above its pitting potential, which a halide sets (`oxide_skin.rs`, Jackson 1975): copper,
tin and lead plate out in salt water, zinc does not, and in sulfate nothing does.
Iron(III) chloride etches foil, iron(III) sulfate does not. The ions arrive by diffusion, as
for the other metals; that is an upper bound, because real attack spreads from pits.

**Foil in lye takes its time.** Alkali finished any aluminium on contact. Pieces now lose
what their surface loses at a measured rate (0.64 um a minute on each side in 2 M at 30 C,
52.5 kJ/mol), and the heat of the reaction speeds it up. Powder still goes at once.
In plain water the bench says that the oxide skin protects the metal.

**Foam has the whole beaker.** It ran over at the 250 mL mark; the rim of that beaker is
at 0.33 L (ISO 3819, table 1). The scene and the event now ask the same table.

**Tin ions reach a metal.** They had no diffusivity, so tin never grew on zinc however long
one waited. A test now asks for one for every ion of the series.

**Neutral permanganate: thiosulfate and heat.** Thiosulfate goes to sulfate and leaves
manganese dioxide, before iodide does. Nitrite is left alone, as measured. The dioxide has
a price, from its formation enthalpy and the manganese(II) of each database, and hydroxide
that a reaction made no longer stops the heat of a step. A wait charges the heat of
permanganate with peroxide. Thiosulfate beside sulfate now counts in the split of sulfur, as
iodate and chlorate do in theirs.

**Oxygen has to cross the water.** Rusting and the other slow oxidations used the gas as
if it lay on the metal, at a rate set by hand. Dissolved oxygen now comes through the
surface, faster when stirred, and reaches the metal through the film round each piece.
A nail in 3.5 % salt water loses 0.32 mm a year (measured: 0.30). Metal that stands out of
the water takes its oxygen through the film on it, so damp steel wool uses up the air in a
jar in a day and a covered nail does not. Oil on the water is a second film, some twenty
times tighter. An open beaker draws its oxygen from the room.

**Iron(II) by its potentials.** Peroxide, bleach and hypochlorous acid oxidise dissolved
iron(II) and its hydroxide by one rule; the listed reaction is gone. The solver's trace of
hydrogen gives its electrons back.

**Oxides take up water.** One rule for barium, sodium, lithium and boron oxide
(`oxide_hydration.rs`): the partner and the amounts come from the formulas, the heat from
the NBS tables. Lithium hydroxide dissolves.

**Chlorate and perchlorate are ions.** They used to lie in water as solids.

**Copper hydroxide falls fresh.** Its solubility is that of the fresh solid (log K 9.36,
Hidmi and Edwards 1999), so excess ammonia takes all of it into solution.

**Metals react beside a fizz.** The electron balance refused every answer in which carbon
dioxide left, so metals that could react stood side by side unreacted. And where all was
oxidised already, the search for a potential ran to its ceiling and never came to rest;
now it stops where the balance is met. Sixteen of 145 mixtures of a metal salt, a
carbonate and iron(III) or aluminium had no answer; three are left.

Of 56 mixtures of two redox salts, a carbonate and an acid 28 had no answer, now 10: where
every metal is already in its highest state, no electrons are looked for.

**Traces do not choose the model.** An hour in brine gave copper 4e-19 mol of hydroxide,
and the brine model stood aside for it. Oxygen now takes copper and iron this way only
where citrate is dissolved, and only what is dissolved in amounts that can move the water
activity decides who computes it.

**The iodine clock runs on the bench.** Potassium iodate never dissolved, so the clock
worked only in unit tests. Iodate is an ion now, the clock is written in ions and turns
the mixture acid, and iodate takes iodide at its measured rate (fourth order in acid and
iodide): 6 mmol/L of bisulfite with 10 mmol/L of iodate turn blue after two minutes.

**Acid may come last.** The redox routes ran before the acid of a step was solved, so
iodide with permanganate, dichromate or iodate did nothing when acid was added last. A
route that the solved acid sets free now runs in the same step: in 54 mixtures both
orders give the same iodine, bromine, iron and temperature (21 differed).

**Permanganate stops at the dioxide without acid.** The step to manganese dioxide is a
couple of its own, its potential taken from the two beside it. Manganese(II), iodide and
sulfite turn neutral or alkaline permanganate brown; in acid manganese(II) leaves it alone
for hours (Rosseinsky and Nicol 1965). Such mixtures had no answer or stood unreacted.

**Oxalate by its potential.** The listed reaction ran only if oxalate was there first and
left hydroxide in acid, so the titration failed the other way round. Now the order does not
matter, oxalic acid brings its own hydrogen ions, and neutral oxalate leaves permanganate
alone.

**Nitrous acid with peroxide, urea and ammonium.** Each at its measured rate. The rate laws
ask for the protonated share of nitrite, one table for every acid-base pair of which the
registry holds only the total. Whatever takes nitrous acid faster than it falls apart
(Park and Lee 1988) has it first, so urea gives nitrogen and no brown gas. The published
abstract's constant for ammonium was twelve times too fast at 90 °C once the pH of the hot
mixture was used; the constant now comes from measured gas volumes (PMC10035020).

**Nitrous acid falls apart at a rate.** The decomposition ran to its equilibrium at once, so
the end depended on what was poured first: with acid before iodide half the iodine was
missing. It now goes by the fourth power of the acid (Inorg. Chem. 51 (2012) 2178): half a
mole per litre loses two thirds in a minute, 0.02 mol/L three per cent in an hour. Eight
partners in all six orders of pouring end alike; six of them differed.

**Idle reactions stay out of the solver.** Its error norm is a mean over all rows of the
registry, so every new row loosened the tolerance in beakers it had nothing to do with.
Only rows that can run in a vessel are integrated.

**Alcohols with chromic acid and permanganate.** Methanol, ethanol and both propanols
reduce dichromate at measured rates (Hassan and others 2011), a tertiary alcohol does not.
Permanganate takes minutes with ethanol and hours with methanol; it used to be instant.

**Left-over dichromate and permanganate stand.** Waiting puts the carbon dioxide of the
room beside the liquid, and any gas switched off the search that keeps such an excess: the
solution lost its colour or had no answer. Only oxygen and hydrogen do now.

**A rate after boiling.** A liquid that had just boiled had no pH on record, so every rate
that depends on acid stood still for the next wait. And acid poured last onto nitrite did
nothing until the next step.

**Sodium oxide was right.** The held-out case wanted the pH of 25 °C. At the 31 °C the heat
gives, IAPWS and Pitzer put it at 12.97, and so does the bench.

**Nitrite reacts.** It only ever decomposed. In acid it now takes the electron of iodide
and of vitamin C and leaves as nitric oxide, and permanganate, dichromate and chlorine
take it to nitrate; bromide and neutral water leave it alone, by the potentials.

**All six simple alcohols burn**, not ethanol and methanol alone, with measured heats and
flash points; 1-pentanol refuses at room temperature.

**Silver iodate falls**, from the NBS free energies.

**Acid from sulfite is kept.** Halogens, hypochlorite and peroxide turned sulfite into
sulfate and dropped the protons. The pH was right, the ledger was not.

## 2026-12-23

**Pieces of metal take their time in acid.** A nail lost half its iron the moment it
touched 1 mol/L acid, because every piece counted as powder. Iron and zinc now dissolve
at their measured rates over the surface the piece really has. A metal without such a
rate, like magnesium ribbon, dissolves as fast as the acid gets to it: the film model
counts the field that holds protons back, the weight of the salt that gathers at the
metal, and the stirring by the hydrogen. It meets 9 rates measured in still hydrochloric
acid between 0.02 and 1.1 mol/L (Roald, Lehigh University 1950) within 40 %. Weak acids
are slower because their molecules are. The bench says when a piece needs waiting.
Ribbon, strip and foil keep their area until they are gone, wire and nails get thinner.
Aluminium now dissolves in hydrochloric acid, at a rate that goes with acid and chloride
(Hassan and Zaafarany 2013), so vinegar still leaves foil alone.

**A reagent that has just run out no longer stops the clock.** Rounding could leave it
4e-25 mol above the mark, and the next solve ended before it had moved: peroxide on
manganese dioxide failed for some amounts and not for others. It is no longer watched
that close to the mark.

**Two lines of work joined.** Main and this branch had modelled the same gaps apart
from each other. One model is kept per question: solubility curves, the borax table and
the limit on dissolving from main; flash points, surface tension, ion volumes, oxalate
and hydroxide heats from here. Eight oxalate complexes only main had are carried over
(`sit.dat`). A salt's curve in pure water no longer caps it in a mixture that the brine
database covers.

**Cold packs stop where ice forms.** 5 g of ammonium nitrate in 5 mL of water went to
-51 °C without any ice. A solution of one salt now has a lowest temperature, where ice
and salt crystallise together, and stands there until it is solid: -16.8 °C for
ammonium nitrate, with rows for ammonium chloride and sulfate (Linke 1965, in Marion et
al. 2012), potassium chloride, nitrate and chromate (Seidell 1919). It works from both
sides, so ice with dry salt makes a freezing mixture, and heat taken out and put back
ends at the starting temperature. How much of a salt dissolves follows from its
solubility at the temperature the mixture really has; the cooling was counted twice.
Ice melts before anything boils, sublimes or is speciated.

**Ammonium hydrogencarbonate dissolves and gives off gas.** 1.5 g in 5 mL ended in "did
not close within 12 passes". Each pass lost a third as much carbon dioxide as the last,
so the solver now goes on while the gas of a pass keeps shrinking, for any salt. Behind
the error the databases had no such solid: any amount would have dissolved. It is there
now, saturating at the amounts H. Dibbits measured at 0 and 20 °C (in Seidell 1919), and
meets his values between them within about 5 %. Baking soda's potassium twin with
ammonium chloride drops it as crystals.

**Room air reaches every open solution.** Carbon dioxide from the air is now also
taken up beside recipe matter, as long as what is dissolved with it is known: any
neutral molecule of carbon, hydrogen and oxygen and any enzyme, not a list of names.
A mixture that gives off its own carbon dioxide takes up none from the room. What has no
heat of reaction is treated alike in every pass of a step, so iron(II) with
hexacyanoferrate(II) in air settles.

**Ammonium in strong brines.** The brine database had no nitrogen, so strong
ammonium solutions were given to the model for dilute water: ammonium chloride
dissolved without limit and pastes with lime failed. It now holds ammonium and
ammonia with the interaction coefficients of Marion et al. (Icarus 2012, 220, 932)
and the E-AIM mixing terms, and both salts saturate within 3 % of the solubilities
measured from 0 to 100 °C (Mulder, in Seidell 1919). The made-up classroom curve for
ammonium chloride is replaced by the same measurements. Mixtures made of an ion pair
without coefficients stay on the other databases, and the range check knows ammonium,
so a strong ammonium chloride solution keeps its pH.

**Drying a crystal takes its heat.** Driving the water out of a hydrate was free;
now every hydrate with formation enthalpies pays for its steam (blue vitriol
300 kJ/mol, NBS) and waits at its drying temperature, so wetting gives back what
drying took. Where no drying temperature is tabulated it follows from NBS enthalpies
and Gibbs energies, as the point where the vapour reaches 1 atm: barium chloride
121 °C, cobalt chloride 118 °C, and others. Trivalent chlorides and nitrates are left
out, since they lose acid. Gypsum goes by way of plaster and pays for both steps.
A salt in water too scant for any solution model takes its crystal water first,
which removes liquids at 170 to 215 °C, and anhydrite no longer forms from gypsum in
warm water.

**One long wait equals many short ones.** Two causes are gone. Carbon dioxide from
the air was booked only after a first solve and only above a micromole, so pure water
stayed at pH 7.00 for ever; the solvent path now reports a measured zero, unbooked
uptake counts in the next interval, and the threshold follows the volume. Water
standing open reaches pH 5.6. And a mixture that boils by its own heat now boils
inside the kinetic solve: the temperature stands at the boiling point while the
surplus makes steam (0.3 mol peroxide in 20 mL reached 276 °C before). Heat left when
the last water goes is shared with the steam, not given to the residue alone.

**Salts with too little water.** A salt with no more water than its crystals can hold
now sets: the water is shared between the two neighbouring crystal forms by the lever
rule, and hydration gives its heat (NBS formation enthalpies), so a few drops on
anhydrous copper sulfate reach the boil and steam. A hydrate stops forming at its
melting point, and warmed past it, melts in its own water and holds that temperature;
the solver settles the solution beside the standing crystal. Soda gained its
monohydrate (constants of Harvie, Møller and Weare 1984). The restart for
oversaturated mixtures picks the crystal that fits the solution best and counts its
water. One rule for every salt replaces the former one for copper, magnesium and
calcium sulfate. A name check keeps sucrose from turning into lactose monohydrate.

**Tin.** The metal melts (Bureau of Mines Bulletin 672). minteq.v4 holds tin(II) and tin(IV) in one couple and oxidised tin(II) with no
oxidant in the beaker; `tin.rs` gives each state an element of its own, constants
unchanged. Tin(II) hydroxide falls and redissolves in lye, the sulfide falls, and
iron(III), the halogens, dichromate and permanganate take tin(II) to tin(IV). Three
general rules came out of it. A metal's electrons go to hydrogen only after its
overpotential on that metal, so zinc in an acid lead or tin solution plates before it
fizzes. An oxidant takes a stronger reductant before it makes chlorine. The redox
routes see metals of the bulk registry too.

**A complex gives off its heat.** Dissolved complexes are booked as metal and ligand,
so copper sulfate in ammonia warmed only by the salt. The balance now counts what
ligands and protonation states bind before and after each step (`bound_heat_j`), from
the reaction heats of the database, and both pouring orders end alike. minteq.v4.dat
has the proton term of its ammine heats with the wrong sign (silver diammine -160
instead of the NBS tables' +48 kJ/mol); `ligand_heats` corrects those rows and fills
in zinc, cadmium, thiosulfate and oxalate. Oxalic acid and its salts are priced. Nickel
gets its hexammine, so its hydroxide dissolves in ammonia.

**A wait shares its reaction heat with the room.** What the solver booked for a whole
wait met the room only afterwards: strong ammonia left open for a day ended frozen.
Now the share still in the vessel at the end follows from its cooling time and the
rate at which the heat came (`heat_share_kept`); one wait of 20 minutes and two of 10
differ by 0.05 K.

**Steam condenses, liquids expand, more liquids boil.** A closed flask that cools gets
its steam back (104 instead of 225 kPa), and a burst one flashes to 100 °C. Water takes
its volume from IAPWS SR1-86, ethanol and water contract by the Bureau of Standards
table of 1913. Every molecular liquid boils with a measured latent heat or
Trouton's rule, sulfur by the CEA records.

**Slow and fresh carbonates.** Dolomite is on the shelf, dissolves by the USGS rates
and never falls from a bench solution. Iron(II) carbonate comes down only where fresh
precipitate has been seen to (index 2.6 over siderite), so iron in dilute hydrogen
carbonate rusts first; the solid itself browns in air. Formic acid is a liquid of the shelf.
Every solid carbonate now warns of fizzing with strong acid, not only the curated ones.

**The wall takes some of a closed flame's heat.** Every closed flame carried the
remark that its pressure was only an adiabatic upper bound. For fuel gases the bench
now bounds the loss: the time a flame needs to cross the vessel follows from the
burning velocities of NACA Report 1300 and the closed-sphere flame equation, and in
that time heat is conducted into the cold wall (at most 12 % for propane, 9 % for
hydrogen in a litre of air). If even the lower peak passes the burst limit the burst
is certain. Candles and metals, whose speed is unknown, and flames above
2500 K, whose gases break up, keep a remark.

**A fizzing carbonate stirs its own acid.** The lift of the released gas now drives
the film at the surface, by the correlation Sepahi et al. (2024) found for
gas-evolving electrodes. It sets in where the film would hold more carbon dioxide
than dissolves, so dilute acid is unchanged. Marble in 1.5 and 3 mol/L acid follows a
published school series (Queensland Studies Authority 2014) within a third for chips of
3 and 6 mm; the report does not state its chip sizes.

**A solubility curve is no heat of reaction.** The anchored constants had taken the
slope between two solubilities as the heat, so dissolving potassium dichromate hardly
cooled the water. The curve is now an analytic expression beside the measured heat.

**A liquid burns when its vapour does.** Any alcohol in water burned completely. The
vapour over the mixture (UNIFAC activities, Coast Guard vapour pressures) is now
compared with the lower flammable limits by Le Chatelier's rule, so spirits light and
wine does not, and the refusal says how many degrees are missing. Thirteen flash
points, from ether at -45 °C to glycol at 111 °C, come out within 6 K without having
been used. A metal burns on only if its oxide's heat takes it above 1800 K in air,
which leaves out copper and silver.

**Sparingly soluble solids and their solubilities.** 33 solids the databases already
define had no counterpart on the shelf and never precipitated: phosphates, fluorides,
sulfides, carbonates. They do now, as do calcium and silver sulfite and boric acid.
For very soluble salts each database's constant is shifted so that its own activity
model saturates at the measured solubility (`generate-solubility-anchors`). Basic
salts such as malachite carry the hydroxide in their charge balance and dissolve in acid.

**Heated salts decompose.** About twenty carbonates, hydroxides, sulfates and
bicarbonates sat unchanged at 1500 °C, some without a word. Their products and heats
come from the NBS tables, the onset from a reviewed temperature or from the point
where the gas reaches one bar. Charcoal takes the oxygen out of a hot oxide where
that is downhill: copper, lead and iron oxides, not magnesia.

**Densities of solutions, egg white, gases and paper.** Ions carry partial molar
volumes, so an egg floats on bromide brine. Protein coagulates by the permittivity of
the mixture or strong acid. Only a gas heavier than air pours. Haloform and ester
reactions go by functional group. Ammonia leaves a drying solution as gas. Weak nitric
acid leaves copper alone, a sheet over a flame scorches instead of reaching 1500 °C,
any wet coloured stain prints on folded paper, and gaseous HCl is hydrogen chloride.

**Needles and domes follow the liquid they rest on.** Every liquid had the surface
tension of water unless soap was in it, so a needle floated on alcohol. The tension
now comes from the composition: Jasper's reviewed values for 19 pure liquids and the
Tamura-Kurata-Odani rule for their mixtures with water, checked against measured
solutions. A dome stands to the capillary height, and a piece ten times heavier is
one bigger needle, not ten. One held-out case asked too much: 4 mL above the rim is
a dome that some alcohol can still hold, so it now asks for 14 mL and the low dome
has a case of its own. Four of the five gaps close; salt water made up to the
beaker's mark needs the real rim. For a liquid without a recorded tension the bench says so.

**Oxalate is solved.** Oxalic acid dissolved without its acidity and no oxalate
ever precipitated. `oxalate-minteq.dat` adds the two acid steps, 21 metal complexes
and nine sparingly soluble solids to the minteq.v4 route, so calcium, iron(II),
copper, zinc, manganese, lead and silver oxalate come down and strong acid takes
them up again; the acid stops at its solubility and crystallises as the dihydrate.
Oxalate that holds the iron(III) bleaches tea ink; the solve decides, a trace does
not. Magnesium oxalate stays supersaturated, as it does in a beaker, and that is said.

**A coloured precipitate clouds the liquid in its own colour.** Only powder that had
been stirred up lent its colour to the liquid; a fresh precipitate made it "white and
so cloudy" with blue copper(II) hydroxide or Prussian blue at the bottom, and the step
announced "blue to white". The full private replay showed it.

**Hydroxide complexes keep their heat, copper ammines get better constants.** The
databases state many hydroxide complexes and some hydroxides without a reaction
heat, and PHREEQC reads that as zero, which makes warm lye dissolve far too little:
0.4 of 1 mmol zinc hydroxide stayed in 2 M potash that had heated itself to 53 °C.
`hydroxide_heats` fills the gaps from the other routed database, the NBS tables or,
for divalent metals and silver, an estimate that misses known heats by 26 kJ/mol
(rms; taking none misses by 153). No 25 °C constant changes. The copper ammines now
follow the NBS tables, with their heats and a fifth ammonia; the fourth constant was
half a log unit too low.

**Sulfur dioxide bleaches anthocyanin by its equilibrium.** Any trace of sulfite
used to bleach all the dye in a beaker for good, and none on paper, by a rule made
for one test. Now hydrogen sulfite and the red form share the dye by one constant,
both ways: weak acid bleaches, strong acid, alkali or peroxide bring the colour
back, on paper as in a beaker. Sodium metabisulfite dissolves as hydrogen sulfite.
Wet paper is now 1 mm deep to the eye, not 1 cm, and a dye that takes less than 5 %
of the light no longer lends the liquid its name.

**Displacement takes time on a strip, a nail or a wire.** Zinc in copper sulfate
finished on contact whatever its shape. Pieces of a declared size above 0.1 mm now
get only the ions that diffuse to them (`metal_attack`), so nothing happens on
adding, minutes show a coat and hours finish the job; stirring and thinner pieces
are faster. Metal of undeclared size still counts as powder and reacts at once, the
rule mineral lumps follow. The heat is charged once, as the copper plates.
Not modelled, and said: oxide films and the growing coating.

**The bench says when the liquid changes colour.** Iodate and iodide turned the
water brown and the step said nothing until somebody looked. A step now names the
old and the new colour (`Event::LiquidColourChanged`), once per vessel, with the word
`look` would use, so the two cannot disagree. The first coloured liquid poured into
an empty vessel is no change, and neither is water that powder clouds or leaves clear.
The held-out checker now reads only the last colour of each vessel: a case that asks
for "colourless" would otherwise pass on "turns from colourless to red".

**Iron(III) takes its time on a metal.** It finished on contact, so a copper sheet
in iron(III) chloride was etched the moment it went in. `metal_attack.rs` now works
out how much iron(III) reaches the metal in a `wait` or `stir`, by the sphere
correlations the mineral lumps use and a diffusivity from the ion's conductivity,
and the route spends that allowance in the solve. Metals take the size `grind` or
their named form gives (ribbon, strip, nail and wire now have one) or 0.1 mm.
The first try let the clock react the metal itself; its heat would have been lost,
because a step's heat is counted from after the clocks.
Metals are now priced in the heat balance, but only while no other owner has
charged heat in the step: displacement charges its own, and what had kept that from
being charged a second time was only that a metal had no price.

## 2026-12-22

**Redox in solution now warms the beaker.** Iodine, bromine, chlorine, peroxide,
hypochlorite and tetrathionate had no price in the solution heat balance, so every
step that moved them charged none. `formation_solute` prices them from the NBS
formation enthalpies. Holding every redox species against the NBS tables
(`redox_species_agree_with_the_nbs_tables`) found prices that were wrong before:
hypochlorite (346 kJ/mol), thiosulfate and sulfite had a zero of their own in
minteq.v4, its hydrosulfide enthalpy prints kilocalories as kilojoules, its
chromium(III) lies 268 kJ/mol off chromate (against llnl.dat), and
wateq4f's permanganate was 84 kJ/mol too low. The thiosulfate ion now has the
tables' erratum value, -652.3 kJ/mol.
A salt already in solution is priced as its ions, and the ceiling for an unpriced
species includes them: it assumed no species costs more than a mineral dissolving,
so bleach would have cooled 100 mL by 8 K unnoticed.

**Three solver refusals that had an answer.** A few millilitres of alkali under a
closed gas space never settled: the ledger books nothing under 1e-12 mol, which in
5 mL is 2e-10 mol/kg, and the loop asked for 1e-10. The tolerance now follows the
amount of water. Copper held by citrate needs PHREEQC's own small-step setting
(`KNOBS`), tried in a fresh instance because failed attempts leave guesses behind
that spoil the next one. The equations and the convergence tolerance are unchanged.

**Redox pairs as data rows.** Iodate and copper(II) with iodide, iron(III) with
metals and ascorbic acid, and permanganate with ascorbic acid are now couples and
routes in `potential_redox.rs`. Dichromate reacts with sulfite because its two
dissolved forms no longer count as rival oxidants. Permanganate and peroxide
without acid no longer need a sulfate or carbonate beside them once time passes.
Eight of the grader's nine gaps closed. In the ninth the amounts are right, but the
bench names the brown only when asked to look. Nine new held-out cases cover
shortages and the pairs that must not react.

**Models instead of rows for single experiments** (#1001). An audit found support
grades that rested on rows written for one script. The change replaces them where a
sourced general model exists and measures the rest: solubility rules, mineral rates,
formation-enthalpy heats, iron(II) anodes, dry reductions by ΔrG, volatile solutes,
heat and rates in one solve.

What it taught us. The author of a model is a poor judge of it. An independent
grader's replay and 240 variants found a panic on fluoride, washing soda heating
itself to over 50 °C, and five acids at pH 7.00. The full gate then found undiluted
peroxide stopping the clock, which neither had tried. A test that scans every species for silence finds more than a list of the
acids one remembers; it named three more on its first run.

Replaying whole scripts still finds what neither did. Splitting water on damp paper
left the sheet at pH 2, and acid on a fluoride gave no warning. The fluoride rule
asks the solved pH how much hydrogen fluoride there is: our first version, a list of
acids, warned about ammonium fluoride and missed citric acid.

The gate's rusting test then failed for a good reason. The beaker kept all its
reaction heat for the whole wait and only then cooled, so 2 g of iron in 20 mL of
water reached 63 °C. The room now takes its heat inside the same solve: the peak is
28 °C, and one hour gives the same rust as six times ten minutes.

Replaying old scripts on that build showed five new solver failures: rounding in
the solve had put 4e-11 mol of iron(III) into beakers that never held iron. A
reaction whose reagents are neither present nor made there now has no extent.

`main` had drifted from its recorded coverage on 16 questions before this change.
Four of those were noise: hot plain water announced the micromole of carbon dioxide
it had taken from the air, up to six times. The rest are recorded as they are.

## 2026-09-18

**The welded prose really ends: the ionic drawer's source line (owner's
ruling, 2026-09-18)**

The entry below calls `Provenance.dataset`/`.model` "the fifth and final
instance". It was the fifth. It was not the final one, and the reason is
worth keeping: #655 gave the provenance two recipes and two readers for
them (`dataset_in`, `model_in`), and then a function that could not reach
either went on printing the English fields. `ionic.rs::provenance_of`
builds `"{engine} · {dataset} · {model}"` for the net-ionic drawer, and
there was no `Locale` anywhere in `ionic.rs` to render a recipe with. A
German reader met *Pitzer specific-ion-interaction model (valid at high
ionic strength)* under a German equation.

**The fix is an argument, not a mechanism.** `net_ionic_for` and
`net_ionic` take a `Locale`; `provenance_of` calls `dataset_in`/`model_in`
with it. Emitting a `Phrase` and letting every host compose the line was
offered and not chosen — the line is a producer's and every host prints
it verbatim, so a second composition surface would be a second place to
drift.

**What this one teaches, and it is not "translate the string".** A
recipe on a record does not translate anything by existing. It translates
where a caller has a locale to render it with, and a caller that never
had one is invisible to every test that checks the record. The lint over
catalogue coverage was green through all of this, correctly: no key was
missing, because this line never asked for one. What found it was reading
the CALL SITES of the fields rather than the fields.

Zero catalogue rows added: the three parts are a name (`PHREEQC
(IPhreeqc, USGS)`), a name-or-recipe, and a recipe, and ` · ` is
punctuation. English output is byte-identical.

**Two beakers that held provenance nobody could see (owner's ruling,
2026-09-18)**

`Event::SolutionRouted` (#653) put the aqueous routing on the wire from the
direct solve. Two other paths write a `Provenance` into `vessel.solution`
and announced nothing: MIX, and the solvent-only analytic path. The drawer
reads `event.provenance`, so a beaker filled by pouring two others — or one
holding only water — carried a claim about where its numbers came from that
no reader could ever reach. Both now announce, under the same
fire-on-change rule, through one shared `announce_routing`.

**The finding is about a proxy, and it is the one worth keeping.** #653
declined the solvent-only path for a stated reason: that function returns
an empty event list ON PURPOSE, because `kero coverage curiosity` reads a
computed route with events as *this solver produced an answer*, and a
beaker of plain water has `chemistry_applies == false`. Giving it an event
would have filed routine water setup as a computed result — and the
baseline gate, which pins the exact outcome and reason code for all 500
rows, would have failed on it.

That reasoning was correct about the consequence and wrong about the
cause. The defect was never in the line; it was in reading "the solver
emitted something" as "the solver answered something". A routing
announcement says WHERE an answer came from. It is narration about a
result, not a result, and `solve::answer_event_count` now says so — a
change that is a no-op on everything that shipped before it, because the
only producer of the event emitted one only where the chemistry flag was
already true.

**Which is the shape of defect this repo keeps finding: a quantity used as
a proxy for something it only correlates with.** A count of events tracked
"did work" for as long as every event was a result. The moment one was not,
the count went on being right and the inference went wrong.

**The last of the welded prose: a dataset and a model are names again (#655)**

`Provenance.dataset` and `.model` were the fifth and final instance of the
defect `Inert.why` (#626), `NotYetModeled.what` (#632), `scene_vessel`
(#628) and `routing` (#642) closed one field at a time. `kero explain`
made it plain the moment it spoke German (#648):

    Modell:  WATEQ Debye-Hückel extension (reliable to about I = 1 mol/kgw)
    ... mit wateq4f.dat plus USBM IC 9429 reference-temperature complexes,
        with the reviewed Sander HBr gas-uptake slice

`wateq4f.dat` is a NAME. What was welded to it is a SENTENCE — a
reliability range in a parenthesis, and two clauses saying what this lab
added to the vendored file. Same split #642 struck: the English fields
stay, `dataset_phrase` and `model_phrase` carry the recipe, and each
English field is that recipe rendered at `Locale::EN`, byte for byte what
it was.

**#642's entry above says "nothing branches on the sentence — the one
structural read of a provenance uses `model`, a dataset's name, which is
the shape to keep". Half of that was wrong, and it is the finding here.**
`solve.rs::solvent_activity_of` does read `model`, but `model` was never a
name: it was *Pitzer specific-ion-interaction model (valid at high ionic
strength)*, prose with a name on the front, matched by
`starts_with("Pitzer")`. To that caller the field is a **boolean spelled in
English**, and it picks the ion-interaction route over the ideal one. One
molal salt water freezes at −3.44 °C on the first and −3.61 °C on the
second, against a thermometer's −3.4. A reword, or a translation, sends
every brine back to Raoult with nothing failing. It is
`#632`'s `why.contains("cannot name")` again, one field along and with a
number on the end of it. The seam is pinned from both sides now:
`ActivityModel::phrase().render(EN) == describe()` is asserted, and
`describe()` still starts with the prefix.

Two things the earlier passes could not have done. `Provenance::new` takes
a `Claim` — `Name` or `Said` — because a dataset is sometimes a name and
nothing else (`NASA CEA thermo.inp`), and the old `impl Into<String>` could
not tell a name from a sentence, which is how this lasted; a name gets no
catalogue row, because a row over a name invites a translator to change
one. And `dataset_file()` asks the recipe for its `file` slot instead of
taking the first whitespace token (#653) — a guess that worked only because
English puts the noun first — so the water route can say *vendored USGS
phreeqc.dat* without LV1 announcing "vendored".

Eleven catalogue rows, German authored. `dbindex.rs` joins the engine
lint's composer list: `ActivityModel::phrase` is the only place those three
descriptions exist, and it is the first composer outside `kerotakis-core`
and `kerotakis-cea`. One thing left deliberately: `ionic.rs`'s
`provenance_of` still welds the three fields with `format!` and no
`Locale`, into `NetIonic.provenance` — a field no reader reaches today, and
localizing it means threading a `Locale` through a public signature
`kerotakis-wasm` calls.

**The catalogue list became a window, and the search had to earn it (#650)**

GUI-105 (#638) put 752 rows in one index, and the list drew all of them.
Measured in Chromium over the built payload before touching anything:
**12,191 elements in one dialog**, and **3.9 s** from pressing *experiments*
to the list being on screen with the CPU throttled 4× — the 2018-class
device the performance budgets in `ROADMAP-GUI.md` are written for. The
dozen cards that fit a viewport now cost **1,125 elements** and **0.9 s**.

The interesting half is not the window. Windowing a list retires
find-in-page, because `Strg+F` can only see what the browser painted; the
whole case for doing it rests on the in-app box reaching MORE than Ctrl-F
ever did, which it does only if it greps the descriptions. So the first
thing done here was to audit that claim rather than repeat it — and **it
was false in three places**, all of them prose a card draws today:

- `safety_rationale` and `safety_guidance` were in no haystack at all,
  while **58 guided cards print the rationale** as their safety line. The
  one visible paragraph of a guided card the search could not see.
- The built payload carries `procedure_de` and `observations_de` on **22
  rows** — `tools/kids-catalog.py` merges `experiments-de-v1.json` in at
  build time — and the haystack held only the English. `kidsList` PREFERS
  the German twin, so the card printed words the search could not match.
  A checked-in fixture cannot see this: the source file has no `_de` at
  all, and the hole opens in the build step. The test walks the merge.
- A question card draws `t(reason)`; the haystack held only the
  untranslated `words(reason_code)`. **All 500 questions**: a German
  reader could read a refusal on a card and then find nothing by typing it
  back. Now `Bruchmechanik` returns the three ceramic-fracture rows.

The lesson is the shape of the defect, not the fields. A haystack that is
merely *adequate* while the whole list is painted becomes load-bearing the
moment the list is windowed — the same latency the corpus route leak had,
where a bug stays invisible for exactly as long as something else is
covering for it. Six test cases now fail if any of it is taken back out.

Two performance findings worth keeping. The first window was **three times
slower to scroll** than the unwindowed list, from two feedback loops that
only measuring found: a `ResizeObserver` watching the grid whose height
the windowing code SETS, so every learnt row height re-entered the
measurement that produced it; and `getComputedStyle` read on every scroll
frame rather than on resize, a style recalculation per frame costing more
than the window saved. The second: a row-height estimate recomputed as the
running mean moves *every unmeasured row* a pixel or two on every
measurement, which moves the scroll anchor, which moves the scroller,
which raises a scroll event — a list re-settling every frame instead of
once. Held still between material changes, it settles.

What the estimate costs is stated rather than promised, because cards are
not uniform (a refused question is three lines, a guided experiment with a
kit is twenty): the scrollbar reports **99,172 px on open, peaks at
116,516 px partway down, and converges to 90,702 px against an unwindowed
truth of 90,698**. Up to ~28% long ahead of the reader, exact to 4 px in
90,000 behind them. It overshoots because the tall experiment cards come
first and the 500 short question rows are still estimated.

Accessibility was the other thing not to trade away. A screen reader is
still told there are 730: `role="list"` labelled with the FILTERED total,
`aria-setsize` and `aria-posinset` on every card, so "3 of 730" survives a
DOM holding twelve. And the focused row is pinned into the window wherever
the reader scrolls — verified at 40,000 px away, the button still focused,
still connected, Tab still moving to the next control in the list. Drop
the element that holds focus and focus goes to `<body>`, which silently
restarts the tab order at the top of the document.

## 2026-09-17

**I18N-10's two follow-ups — the routing line and the joined lists (#642)**

`Provenance.routing` was the third instance of prose welded shut inside a
solver, after `Inert.why` (#626) and `NotYetModeled.what` (#632), and the
first one said BESIDE the numbers rather than instead of them. Five
writers had been appending to one string: the aqueous router's dataset
choice, its activity-model caveat, the redox note, the second-speciation
note, and a whole paragraph about the electrode pushed on by
`displacement.rs`. All of it is `Phrase` now, composed by NESTING —
`{routing}` is a hole in the clause that qualifies it, so a language that
puts the qualification first writes its row the other way round.

What made this one different from the two before it is that `routing` has
consumers that are not readers: `tools/chemistry-audit/analyse.py` files
it verbatim as a `routing_claim`, `kero explain` prints it, and three
tests assert on what it says. So the field stays and is now **the recipe
rendered at `Locale::EN`, byte for byte what it was**, with
`routing_phrase` beside it. Nothing branches on the sentence — the one
structural read of a provenance uses `model`, a dataset's name, which is
the shape to keep; #632's `why.contains("cannot name")` is what it looks
like when that goes wrong.

Two surface facts the roadmap entry had wrong, and they are the reason
this was scoped rather than declared finished. The provenance drawer reads
`event.provenance`, and the only event carrying one is
`ThermalEquilibrium` — the combustion route. `localize_event` translates
that, so the routing line a reader actually sees is German. The **aqueous**
routing lives on `vessel.solution.provenance`, which reaches `kero explain`
(English end to end, with `self.locale` one frame up) and the `inspect`
machine contract and nothing a German reader reads. Translatable now;
wiring it to the drawer is a GUI task with a shape decision in it.

The lists: eight sites held a `", "`-joined list inside a `Slot::Text`,
where the separator is in the Rust and the final conjunction is absent.
**The count was disputed — five, six, eight and nine were all on record —
and the answer is eight**, settled with a paren-matching scan because the
line-window scans that disagreed all missed a `.join(", ")` sitting
several lines below the `Slot::text(` containing it. I18N-10's nine was
honest: it is these eight plus `particles.rs`' `", and {n} more"`, which
is not a `Slot` at all — `Census::render` has no `Locale` and every
caption in it is a literal, so a German session draws its particles under
English captions. Written down as its own item rather than half-converted.

One golden line moved and no number did: `lessons.json`'s stranded-solute
sentence gained the word *and*. The lint went 555/555 → 570/570 with
`combustion.rs` and `kerotakis-cea/src/thermal.rs` added to its composer
list — leave a file off and its keys are orphans in one direction and
missing from the denominator in the other, which is #505's scar. German
is authored, not moved: no catalogue row said any of these fifteen
sentences, because the web's `engineText` never translated `routing` and
the engine catalogue had no `[routing]` section at all.


**GUI-105 — two doors onto one question, closed (#638)**

The app showed "only 208 experiments" and the owner asked the sharper
question: does it make sense to *not* bundle the experiments and the
capabilities together? The answer built here is that the split between them
is an **author's** distinction, not a reader's. Nobody arrives asking
whether their question is a runnable experiment or a reviewed capability
claim; they ask "can it do this?", and that had to be asked in two places
or it got a wrong "no".

**One index, typed facets** — not a flattening. `CatalogSourceKind` gained
a third value and stopped being internal: what a row IS became the reader's
question, so it is now a badge and a facet chip with its own count. One
matcher for all three populations (`capabilityMatches` is gone — a second
predicate over a second shape is precisely how the two doors happened), and
the headline is derived from the rows: **"252 experiments and 500 answered
questions"**, rather than a false "752 experiments" or the old "208". The
`Fähigkeiten-Explorer` is retired; its three flags survive as three doors
onto the same surface, closing through one `closeCatalog()`.

What a question row deliberately does NOT carry is the point. No derived
materials list — the corpus script writes `add v1 NaCl 5g` where the shelf
is keyed `sodium_chloride`, so `scriptKit` would have reported salt that is
on the shelf as missing. No readiness line, no completion chip (progress is
a record of successful codex runs and a question id is not a codex id), and
no duration where there is no script.

Three defects the move exposed, every one of them live in the retired
explorer:

- **Sixty rows offered a button that produced nothing.** All 500 prompts
  carry a `script`, but all sixty `boundary` rows ship it EMPTY — the
  refusal is the answer. The explorer gated its run button on
  `support !== "missing"` alone, so pressing it handed the runner an empty
  string. The affordance now follows *script presence*, and #630's lesson
  (`inspect` where the reader needed `look`) is the same lesson in a new
  costume: a control whose press cannot do what its label says.
- **A machine code reached the reader, in English.** `prompt.boundary` is
  null on all 500 rows, so `boundary ?? reason_code` always rendered
  `unsupported-fracture-mechanics`. All 57 codes the corpus ships now have
  authored German, and the coverage is read out of the corpus rather than
  typed — `capabilityFacets.test.ts`, whose vacuity guard immediately
  earned its place: the shards author the field as `action` and the
  exporter renames it to `topic`, so the topic-mapping check had been
  passing over an empty list (the #505 shape again).
- **24 questions had no level.** The corpus bands them `all` rather than to
  a school age, which `BAND_LABELS` had no entry for. Such a row now passes
  every level chip rather than being filed under one the corpus never
  chose, and `levelCounts` counts it under each — a chip's number has to be
  the number of rows the chip will show.

A fifth finding came from CI rather than from the code: the theme-contrast
gate reads `#[0-9a-f]{3,8}` over a whole `.svelte` file, so `#505` written
in a doc comment — explaining why a count is derived — failed
`Catalog.svelte` on a *sentence*. Comments are stripped before the colour
scan now, proved by appending a real `color: #ff00aa` and watching the gate
still bite.

1355 → 1376 web tests, `svelte-check` clean, `vite build` clean, no engine
change.


**German reached the engine's own voice, and four green suites were wrong**

The shell had been German for weeks; the *engine* was not, and one pasted
lesson transcript showed exactly where the boundary fell — "Du gibst
Citronensäure in v1" followed by "Du gibst baking_soda in v1", then "Du
siehst dir v1 genau an. **There is white baking soda in the beaker.**"

Four PRs closed that, and the diagnosis in each was a missing *mechanism*
rather than a missing string, which is why no translation count had ever
caught them.

**#617 — material names, and the German that already shipped.** `Event::Added`
rendered through `species_name`; forty lines below, every event naming a
MATERIAL printed the key the script typed. No translation was authored: all
132 registry recipes already carried `aliases.de`, because the *parser* has
accepted German input since BRD-002. The renderer had simply never asked. The
same change exposed the identical defect in English — the engine was printing
`naked_egg` and `cut_apple` into learner prose and `frozen_behavior` had
frozen it as correct. 162 golden lines changed and every number on them
stayed byte-identical.

**#626 — `appearance.rs` took no locale at all.** Not a missing key: the file
never received one, and could not have used one, because its words reached
the reader through an *event* with the sentence already assembled. Fragment
translation was never available either — French orders colour and noun the
other way, German inflects the colour to the noun's gender, and `", "`
against `" and "` is a list *grammar*. So the engine emits a recipe and the
host cooks it: `Phrase`, with typed slots, where `Term` carries what a flat
substitution cannot — only the composer knows *silver chloride* is a species
and *white* is an appearance word.

**#628 — the scene, where the web reader actually looks.** The roadmap said
eleven sentences; it was twenty, and composing clauses in `observe` had
bought a browser reader nothing, because the canvas paints its caption from
the *scene*. `SceneVessel` now generates its `words` from clauses. The scene
golden: **11777 insertions, zero deletions.** It also corrected the migration
count it inherited — 93 sites was `matches!` patterns counted as
constructions; the lint reads 82 from the source.

**#629 — all 113 lessons.** 413 labels, authored German for every one, and
the migration proved rather than asserted: each lesson replayed against its
pre-migration self for byte-identical `kero run` output. A `#@label` is still
a `#` comment. French is `lessons/prose/fr.toml` and nothing else.

**What the day really taught: four suites were green and the product was
wrong.**

A lesson named "The Lugol colour test" printed an inventory and never showed
a colour (#630). A sealed gas flask and a filtered beaker of sand each
described themselves as `"."`, and **241 conformance checks asserting the
words are non-empty were satisfied by that full stop** (#626). A mutation
verdict came back "caught" from a test rung that ran in 0.1 s where it takes
34, because the harness hardcoded one box's `TMPDIR` (#625). And a defect
report where every observation was correct — the gauge did read atmospheric,
the boundary *was* open, doubling the dose changed nothing — reached the
wrong conclusion, because the bottle had burst and a burst leaves no trace in
a pressure reading taken afterwards (#627).

Each was found by looking at output rather than at an assertion about it. The
common shape: **a single plausible scalar is not evidence.**

**Measurement.** The const-table mutation run finished at 70 of 70 — 36
caught, 34 survived — and found that five conductivity constants are watched
and that is the whole list: H+, OH-, Na+, K+, Cl-. The ions in table salt and
in the acid and base every lesson pours. **The λ° table was verified exactly
where the lessons happen to go** (#623). The owner chose to source the values
and cover the class rather than pin each constant; 23 unwatched became 6, and
the six that survive are exactly the six for which no second source could be
reached — the survivor list is now a list of unsourced *data* rather than of
untested code (#625).

**Chemistry.** Fermentation extent went as the *square* of the batch, because
a rate in grams of culture was never divided by volume (#618); the magnitude
was then calibrated against published fermentations and never against pH,
and bio-069 crossed real yoghurt's 4.4–4.6 band from below to above with
nothing aiming at it (#621). `solution.pe` was published for beakers holding
no couple, because the guard asked whether any element *could* be redox-active
and carbon can — 760 mV of path residue on the wire (#631). And the published
contract stopped calling residual cation charge "hydroxide" (#619).

**Two records were withdrawn rather than quietly edited**: the seal defect
that was a burst (#627), and a duplicate-key count of mine that came from
counting pairs across two sections of one file (#620).

---

## 2026-09-16

**Provenance: the audit that found its own instrument broken**

An audit on 2026-09-13 found roughly eighty-five shipped numeric claims resting
on sources the project's own table marks as refused, and the lint promised to
catch exactly that still unbuilt. What followed is recorded as one arc because
each step changed what the next one was for.

- **#600 — citing is not harvesting.** The 2026-09-13 ruling had been applied
  too strictly: a book without a digital object identifier was treated as
  uncitable and a world-facing comparison was dropped for it. The owner
  corrected the principle — "we should be able to cite any book, only not
  harvest the books per systematic scraping, and we should be able to trace
  original sources for almost all values, and cite those" — so the line is
  **bulk dependence, not attribution**. `CONTRIBUTING.md` gained the
  distinction that would otherwise have blocked the first accuracy PR: an
  engine carrying the answer it should compute has stopped computing, while a
  test carrying a CITED EXTERNAL MEASUREMENT does the one thing the engine
  cannot do for itself.
- **#601 — the dropped anchors restored**, four of six traced to the original
  measurements with identifiers, the book cited as a book. The distinction
  between identifying a source and verifying a transcription is a FIELD, not an
  implication: every paper was closed access and no copy of the book was opened,
  so the values are the repository's own prose finally given its sources.
- **#602 — the supply cabinet says when it did not answer**, and the cause
  beneath the cause. The app's own address was never precached, because the
  build stamps files and that address is a directory, so the document came from
  the network while the engine and databases — whose names never change between
  builds — came cache-first from whichever deployment installed the worker.
  Anyone whose first visit fell after a release ran a new app against an older
  engine, which is exactly the payload #599 was reproduced with, and the network
  answer was then written into the old generation so it outlived the deploy.
- **#603 — the accuracy corpus starts**, one family, six rows. Its most
  valuable output is a disclaimer: **three of the six rows are not independent
  of the path they test**, because the virial coefficients being checked were
  fitted to the very measurements used as the reference. The most independent
  row is the weakest as evidence, since two separate two-per-cent errors nearly
  cancel. The lint refuses a family in which every row claims independence.
- **#606 — the blind spot separated.** 105 citations naming no audited source
  split 3 / 32 / 70, and under them 487 numeric records split further: **228 are
  declarations that no claim is being made**, 39 computed or editorial, 100
  named by a spelling the table cannot match, 120 named by nothing. Fewer than a
  quarter of the numbers behind the blind spot were actually unattributed.
- **#607, #609 — the instrument repaired.** Blind spot **105 → 6**, findings
  59 → 60, open questions **0 → 154**. The table could not see a correctly cited
  1908 paper with a DOI, nor the atomic-weight table behind nearly every molar
  mass. One row it lacked entirely was condemning two correct public-domain
  values, and adding it was not sufficient: the 1971 edition IS the JANAF
  tables' second edition, so its correct title carries the refused family's
  name. A naming collision, not a transcription.
- **#608 — uncertainty, and what it exposed.** 1093 records asserting a source
  reported no band now say instead that nobody established one; 66 molar masses
  carry a propagated interval; exactly one record is `measured`. The field was
  empty not because nothing is measured but because `method` was being answered
  as "how the value entered the registry", and no export measures anything.
- **#610 — one value for the solvent.** Eighteen literal copies of water's
  molar mass across seven files collapsed into generated constants, both silent
  fallbacks deleted. **Nothing moved**: no golden, transcript, corpus row or
  shipped value, and the registry diff is purely additive. The two spellings
  differ by 1.6 ppm and both lie inside the published interval, so no accuracy
  verdict was available — but the longer one is the sum of the PRE-2009 atomic
  weights, under a comment claiming the 2021 ones. The label was wrong though
  the number was not. Water's enthalpy of vaporisation, which had no source at
  all, now cites Osborne, Stimson & Ginnings 1939, read and cross-checked three
  ways, arriving at the figure already carried.
- **#611 — the vocabulary learns the difference.** An excuse could say only one
  thing; a citation of a refused work does three. **Eleven of eighteen findings
  on the code surface cleared, and every one was a citation naming a refused
  source in order to REJECT it** — to say a circular is not the restricted kind,
  to report a transposed digit, to record a retired figure, to refuse a route
  that would have laundered the handbook. The seven that stayed claim a value
  with no locator, each admitting no copy was opened.

### Lessons

- **A measure that reads complete has stopped measuring.** The curiosity corpus
  reached 499 of 500 and could no longer say where the engine was weak. Worse,
  its `expected` field takes ROUTE names, not outcomes: one row asks whether a
  beaker cools and nothing records that it should, so the engine could report it
  warming by forty degrees and the row stays green.
- **An instrument that cannot see a correct citation makes its own count
  meaningless**, and the fix is the instrument, not the data. The expensive half
  — 120 numbers over 65 species — stays with the accuracy corpus one number at a
  time.
- **Provenance can be decorative.** The bench did not read the records whose
  bands were being argued over. Attaching an uncertainty to a record nothing
  consumes changes nothing at all.
- **The term you cannot see may dominate.** One per cent on the enthalpy of
  fusion consumes 88 % of the tightest model band; the molar mass, which had
  just been given intervals, contributes 0.2 %. The reach numbers pointed the
  opposite way.
- **A finding that clears may hand the problem to nothing.** Clearing the
  glucose row moved it out of this lint and into the unattributed population the
  lint openly cannot see.
- **Nine agents were killed mid-task by session limits this week.** Every one
  that had pushed a draft pull request lost nothing; every one holding a working
  diff lost everything unless it was caught. Push the draft first and work
  inside it.

## 2026-09-13

**Post-579 integration and source audit continuation**

- **`feat/couple-electrodiffusion`** — gave the Nernst-Planck boundary a caller.
  `electrodiffusion.rs` had been verified, extended and merged three times
  without one; the only mentions of it outside the module were its `pub mod`
  line and three refusals inside `electrochemistry.rs` that named the missing
  model instead. The live one is a charged interfacial Faradaic flux, which is
  every real electrode reaction — which is why the module's one
  local-equilibrium fixture was two neutral species. That case now reaches
  `reactive_electroneutral_surface` inside the existing interfacial fixed
  point, so transport, migration and homogeneous speciation are one solve
  rather than Fick's law followed by a correction and a charge inspection. The
  diffusion-only path is untouched and unchanged in value: it already *is* the
  boundary's zero-potential limit, since `concentrations_for_fluxes` at zero
  potential is exactly `bulk + net_production * L / D`. Only cases that
  refused now compute, so no corpus row could move, and none did. The charged
  path inverts the compatibility rule — one common layer thickness rather than
  one common `D / L` — which is what lets a proton and its conjugate base
  cross the same layer at their own diffusivities. The charged-*bulk* refusal
  was misdescribed and is now honest: Nernst-Planck needs electroneutral
  endpoints exactly as Fick does, so that message named a missing model when
  the network was missing a counterion. Refusals that remain are the transient
  layer under a charged flux, a per-species layer thickness, and every solver
  boundary, each reaching the caller carrying the solver's own error and never
  the diffusion-only answer. The published working envelope turned out to
  belong to `zero_current_junction`, not to the surface solve a caller uses:
  the surface residual is a charge concentration whose slope carries no
  `D / L`, so it converges across 10 mM to 12 M for layers from 10 nm to
  100 um, including the 10 nm / 2 M corner where the junction refuses. Nothing
  was widened to fit.
- Integrated the separately audited reactive-electrodiffusion solver, exposing
  homogeneous mass action, migration, electroneutrality and component-flux
  closure in one focused test envelope.
- Added persistent electrode state to the additive scene contract and existing
  vessel UI. Missing potential remains explicitly unavailable; the client does
  not infer it from net current.
- Retained all 28 exported Codex models in the browser and placed their power
  and `fails_at` boundaries inside the existing catalogue, without creating a
  fourth learner-facing surface.
- Re-audited the 19 old cleanup candidates. All are inactive and clean, but
  patch-unique commits remain, so none was deleted.
- Froze source-fleet v3 before execution: 120 original cases, five families and
  30 named relations, scheduled as at most four GitHub Actions shards in
  parallel. The first run executed every script cleanly; 18 relations exposed a
  missing operation boundary in the new manifests, repaired without changing a
  tolerance or scientific expectation. The repaired fleet passed 150/150
  checks. Promotion review retained every case as regression evidence: none
  cleared the distinct-concept evidence bar. Source traceability remains
  private.

**Electrode diagnostic authority follow-up**

- Persisted the final committed electrochemical clock segment on its electrode
  and projected its potentials, partial currents, parameter records, surface
  activities, transport/inventory limits, parameter frames, envelopes and
  uncertainty through the existing vessel readout. Rollback leaves no stale
  diagnostic. Whole-curve fit and film diagnostics are explicitly unavailable
  because the runtime report does not yet own those results; the browser does
  not infer them.

## 2026-09-11

**Guided catalogue**

- **`extract/kids-protein-enzyme`** — added K74–K77, the catalogue cards for
  the four protein and enzyme lessons that had shipped unlinked: thermal
  denaturation of egg white and albumin, and protease, lactase and lipase each
  against a no-enzyme and a wrong-enzyme control. The rows restate what their
  scripts do — same ingredients, same quantities, same stated boundary — and a
  test pins that pairing so a card cannot outgrow its lesson. Extracted from
  the KIDS half of PR #540, renumbered twice: #562 had bound K61–K64 and #569
  took K73 while this branch was open, and a catalogue number is never
  re-bound. No engine behaviour changed, and the coverage and classifier half
  of #540 was not carried.

**Route kinds**

- **`task/boil-route-kind`** — decided the open PLAN question "is a boil a
  curated route or a computed one?" by measuring it rather than by
  argument alone. Twenty-six corpus rows have a succeeded `phase-routes`
  route; twenty-three of them only melt, boil, freeze or condense, one
  only sublimes, one does both, one changes no phase at all (it is graded
  on `plastics::settle`), and **none hydrate** — so the sublimation-and-
  hydrate population the bullet was protecting is a single row. Declaring
  `Computed` would have moved twenty-four rows `curated -> computed`. It
  stays `Curated` anyway: `kind` records which road the vessel took and
  where that road's numbers came from, not whether the last step was a
  lookup or a division, because on the second reading every curated solver
  is computed and the label sorts nothing. The pass also found that the
  asymmetry which raised the question is not a declaration —
  `CombustionEquilibrator` has no `route_kind` and takes the trait
  default, while being named `curated-combustion` and reading a curated
  `FUELS` table — and left that as its own bullet with its eight affected
  rows already counted. No engine change and no corpus row moved; the
  decision is pinned in `direct_model_routes.rs`.

- **`fix/combustion-route-kind`** — gave `CombustionEquilibrator` the
  declaration it had never had. It was `Computed` by the trait default
  while being named `curated-combustion` and running on the curated
  `FUELS` and `GAS_AUTOIGNITION` tables, which is the asymmetry the
  boil-route pass found and left standing with its measurement already
  taken. On the provenance rule that pass settled — `kind` records which
  road the vessel took and where that road's numbers came from — it is
  `Curated`, and it now says so. **Exactly the eight rows the measurement
  predicted moved `computed -> curated`: `th-030 th-048 th-051 th-058
  th-059 bio-008 bio-009 bio-044`**, the only rows in the five hundred
  with a succeeded `curated-combustion` route and none of them already
  counted as curated by another. The corpus is 320 computed and 64 curated
  where it was 328 and 56. No chemistry changed and no event moved: the
  same solver burns the same fuel and releases the same heat. A relabelling
  moves corpus rows, so it got its own commit and its own PR rather than
  riding on the boil decision's — doing both at once would have made the
  attribution of either impossible.

**Quest and codex prose**

- **`task/quest-lint-mechanism`** — `quest lint` proved a quest could not lie
  about being ACHIEVABLE and said nothing about whether its prose described
  the mechanism the engine runs. On 2026-09-08 the iodine-clock quest told a
  learner the Landolt rate law was consuming `NaHSO3` after the law had been
  re-keyed onto `HSO3-`, and the lint passed on the false sentence; it was
  fixed by inspection, not by a gate. `kerotakis_codex::mechanism` is that
  gate, and both `quest lint` and `codex lint` now run it. The distinction
  that makes it tractable was already written down: only sentences about
  what the engine DOES go stale, so a species is checked only where the
  sentence puts it in a mechanism position — inside a concentration bracket,
  as the object of a consuming or producing verb, or as what a law is "keyed
  on". "The bottle is on the shelf" stays quiet, and is pinned quiet. Two
  companion checks came with it: a `reacted:<id>` trigger must name a real
  rate law (nothing checked that, so a renamed law left a nudge that could
  never fire), and a written-out rate expression must have bracketed species
  that some registry law is actually keyed on. Turning it on found one false
  sentence already shipped — the iodide–peroxide nudge wrote
  `k·[H₂O₂]·[I⁻]·[H⁺]` while the law is keyed on `KI` — and running that
  down changed the story: this one was not stale, it was wrong from birth.
  The law was keyed on `KI` in `26531ed4` at 20:49 on 2026-08-24 and the
  nudge was written fifteen minutes later in `9fca7c80`, quoting the
  textbook's rate law rather than the engine's. Nineteen days, and every
  lint run in between silent. Fixed here. The reach is narrow on purpose
  and the module says so: common names, translated prose, coefficients,
  reaction order and step prose are all outside it, and a passing lint is
  not a claim that the prose is true. Narrower than the word "quests"
  suggests, too — the mechanism-position rule needs a `reacted:<id>`
  binding, and one quest file of thirty-six and fourteen codex entries
  have one. It is a tripwire on the path these four rate laws take, not a
  sweep of the prose.

**Colligative properties, from the solvent's activity**

- **`improve/colligative-water-activity`** — replaced the dilute-solution law
  with the relation it is the limiting case of. `states.rs` now computes
  `1/T_f = 1/T_f° − (R/ΔH_fus)·ln a_w` and `1/T_b = 1/T_b° + (R/ΔH_vap)·ln
  a_w`, and takes a_w from the speciation that answered the beaker. One
  molal brine reads −3.44 °C against a measured −3.4 where ΔT = K_f·m said
  −3.72; a six molal brine boils at 108.0 °C against a measured 108.7 where
  the law said 106.1. Both constants are kept and still derived from water's
  two enthalpies — they are now named as the limiting slopes they are.
  What it taught:
  - **The particle count was never the problem, and was not touched.** The
    speciation is still asked how many particles there are. The llnl NaCl
    ion pair stays declined: borrowing it would have moved the count 2.00 →
    1.93 and the answer to −3.59, closing most of the gap by the one
    mechanism the diagnosis said was not it, and hiding the real correction
    behind a partial cancellation. `pitzer.dat` — built for brine — carries
    no such pair either and corrects the solvent instead, which was the
    decisive evidence.
  - **Only one loaded dataset computes a solvent activity.** `pitzer.dat`
    solves an osmotic coefficient (`COSMOT`, `AW = exp(-OSUM * COSMOT /
    55.50837)`) and gives φ = 0.937 at one molal NaCl against a measured
    0.936. `wateq4f.dat` and `minteq.v4.dat` do not: with no `PITZER` block,
    PHREEQC closes its water-activity unknown with a hard-coded `1 −
    0.017·Σm` (`model.cpp`, `AH2O_FACTOR`), which is the dilute law with a
    different constant. **That placeholder is declined**, and the argument
    is worth keeping: 0.017/0.018015 = 0.944 sits near the osmotic
    coefficient of a common electrolyte, so it gives GOOD answers for salts
    (0.1 molal NaCl at −0.351 against a measured −0.346) and confidently
    wrong ones for a non-electrolyte, whose φ is above one. A constant that
    carries no information about what is dissolved is not a solvent model.
    Where none applies the bench uses Raoult's law and says `IdealSolution`
    rather than dressing an assumption as a measurement.
  - **The number needed no new plumbing.** Water's activity has been on the
    wire all along as the `H2O` row of the ordinary species distribution —
    the same rows `particles` draws its census from — so the replay cache
    and the wasm path read exactly what the native engine does, and the
    2026-08 native/wasm one-value rule was never at risk.
  - **It is carried as φ, not as a_w.** A speciation solves at one molality
    and the freezing pass asks about a liquid compartment that has just
    given water up to ice. φ re-applies at the new molality; a_w does not.
    Particles no speciation saw — sucrose, which no loaded database carries
    — are blended in at φ = 1, exactly, because both populations concentrate
    by the same factor.
  - **Both routes state where they stop, and refuse past it.** The
    ion-interaction route is claimed to I = 20 mol/kgw, and the first
    number was wrong: it was 6.5 for a day, taken from halite's saturation
    at I = 6.11 in this dataset. Halite is one salt and ionic strength is
    not — a 2:1 chloride reaches I = 6.5 at a third of the particle
    molality a 1:1 one does — so a sodium-chloride figure refused `th-005`
    ("why does calcium chloride help melt road ice?") four degrees short of
    the eutectic boundary that should have stopped it. The evidence for the
    wider range is in the shipped file rather than in a citation:
    `pitzer.dat` carries the evaporite sequence to its end — `Bischofite`,
    `MgCl2_4H2O`, `Carnallite` beside `Halite` and `Kieserite` — and
    bischofite saturates near I = 17, so its virial coefficients are fitted
    through there. After the correction the 252 K boundary bites first for
    every salt on the freezing path, which leaves this ceiling doing the job
    it should have had: an entry gate against a solution already past the
    model before anything is asked of it. The ideal route stops at 6 mol/kgw
    of particles, which is where
    sucrose saturates — a boundary the solubility curve draws rather than one
    this module picked. That second ceiling is a stopping point and NOT an
    accuracy claim, and the review that landed this said so after checking:
    against measured sucrose freezing points a sugar's osmotic coefficient at
    the freezing point is 1.01 at one molal but near 1.4 at six, so Raoult's
    law is 2 % short at one molal and about a THIRD short at the ceiling. The
    first draft of the comment said 1.2 and a fifth, which are the figures for
    3.5 mol/kgw; the corrected numbers are in `states.rs` beside the constant,
    with the one promise that does hold all the way — the sign never reverses,
    so a sugar's shift on this route is always under-stated, never over.
    Beyond either ceiling,
    `StateEquilibrator` declines the transition and names the boundary
    instead of extrapolating a fit that reads as authoritatively as a real
    one. The 252 K eutectic boundary is unchanged and still fires first for
    brine; its freeze-concentration cap moved from 11.37 to 13.80 mol/kgw
    because it is now inverted through the same relation rather than
    through K_f·m.
  - **The dilute end was left open and has since been closed
    (`feat/dilute-brine-solvent-activity`, 2026-09-13).** The fix above
    took a_w from "the speciation that answered the beaker", and for a
    solution under 1 mol/kgw that speciation is a Debye–Hückel one, so
    there was no a_w and Raoult's law stood in — 0.1 molal brine at
    −0.371 °C, a dissolved salt's whole effect on its solvent taken as a
    mole-fraction correction with nothing in it about the salt.
    `pitzer.dat` is now asked for the activity in a SECOND speciation of
    the same solution, posed lean (element totals and the solvent mass; no
    phases, gas or interfaces) and read for a_w alone, and the beaker lands
    at −0.3516 °C — a 0.020 K correction, six per cent of the quantity
    being reported, on virial coefficients `pitzer.dat` attributes to
    Appelo, 2015, Appl. Geochem. 55, 62-71,
    doi:10.1016/j.apgeochem.2014.11.007. What it taught:
    - **The cost had to be measured, and it is not one solve per step.**
      `kero prewarm lessons/*.lab` — 113 lessons,
      1333 steps, plus five R1 scenarios — cost **52 extra engine calls
      out of 750, or 7.4 %**, and grew the shipped cache by the same 52
      entries (667 to 719, ~33 kB on 955 kB). The figure is exact rather
      than differenced between builds, because a second solve does not
      mutate the vessel and so cannot change which main solves happen —
      and an earlier run with the feature mostly declining measured the
      same 698 underneath it. **10 of the 62 solvent questions were
      answered from the cache for nothing**, which is what the lean
      problem buys. Whether 7.4 % is worth 0.020 K turns on the engine not
      being the bottleneck: the whole 113-lesson replay is eighteen
      seconds of CPU, so this is a second of it, once, at build time. The
      counters are `PhreeqcEquilibrator::solvent_activity_solves()` and
      `kero prewarm` prints them, so the next person re-measures instead
      of trusting this paragraph.
    - **It is conditional, and the conditions are a cost argument.** No
      second solve where the chemistry already routed to `pitzer` (it
      would be the same solve twice), where `pitzer` lacks an element,
      where a gas phase, surface, exchanger, solid solution or surviving
      solid means the posed totals are not the solution's, where the lean
      problem would be redox-coupled, or below 0.05 mol/kgw of dissolved
      particles — there a_w rounds to 1.000 in PHREEQC's four-figure
      table, φ computes as zero, `from_speciation` rejects it, and the two
      models are within 0.003 K of each other in any case.
    - **Two solves must be visible, or the bench is lying by omission.**
      `SolutionInfo::solvent_activity` is `Some` on exactly the vessels
      that cost two, and names `pitzer.dat` while `provenance.dataset`
      beside it still names `wateq4f.dat` — which is the honest statement,
      because the pH and the speciation really did come from wateq4f.
      `routing` says it in prose, `kero` prints it on its own line, and
      `activity_route()` reads `IonInteraction`. A hundredth-molal test
      asserts the record is ABSENT, which is what stops the trigger
      widening by accident into "every aqueous step solves twice".
    - **Keeping Raoult and saying so was the real alternative, and it
      loses.** Nothing was hidden — the route already declared itself
      `IdealSolution`. But the correction is seven per cent of the
      reported quantity; it is the same defect, in the same direction,
      from the same cause as the one-molal case this branch's predecessor
      fixed; a tenth molal is nearer what anyone actually makes than a
      textbook mole in a kilogram; and the limit was never the modelling.
      `pitzer.dat` is vendored, loaded and routed to every day, and
      describes this solution perfectly well. It had simply never been
      asked.
    - **No measured value is asserted, and that is an open item rather
      than an oversight.** Neither new test compares against a measured
      freezing point or osmotic coefficient. The figures usually printed
      for this solution trace to Robinson and Stokes' tabulation, a book
      with no resolvable identifier, and the critical re-evaluations of it
      are `J. Phys. Chem. Ref. Data` — NIST Standard Reference Data, on
      the avoid row of PLAN.md's provenance table. Every number the new
      tests assert is one this repository ships or computes, pinned and
      labelled as such, with the model side traced through `pitzer.dat`'s
      own `# ref. 3` marker to a paper with a DOI. The world-facing anchor
      is owed — and it is owed for the one-molal test beside it too, which
      has carried −3.4 °C, φ = 0.936 and 108.7 °C with no source id since
      2026-09-11.
  - **A string test, pinned from the other side.** `kerotakis-core` sits
    below the crate that knows which dataset is which, so it decides whether
    to believe an activity by testing `Provenance::model` against
    `ION_INTERACTION_MODEL_PREFIX`. Inverting the dependency to type one
    boolean would be the larger mistake; leaving the string unpinned would
    be a silent failure, so `dbindex.rs` asserts that the Pitzer description
    starts with it and that neither Debye–Hückel description does.
  - **The liquidus now runs away from the pass that chases it, so the pass
    solves instead of stepping.** Under ΔT = K_f·m the plateau fell 1.86 K
    per molal, linearly, and freezing the amount the cooling asked for left
    the vessel close enough to the new plateau that the coupled loop closed
    the rest. With the solvent's activity in it the liquidus falls faster
    and faster — concentrating a brine raises its osmotic coefficient as
    well as its molality — and for a 2:1 chloride the two together move it
    several kelvin in one transfer. `th-005` rang between −11.6 and
    −14.4 °C for all 32 passes and came out a solver failure. Both sides of
    coexistence are closed-form in the amount frozen (the temperature rises
    with it, the liquidus falls with it), so their difference is monotone
    and one bisection lands on the crossing: `self_consistent_freezing`.
    Where the liquidus really does stand still the crossing IS the amount
    the cooling asked for and nothing changes. Melting got the same
    treatment in the same pass, with the signs turned round — nothing in the
    corpus rang that way, because the coupled loop reaches coexistence from
    the freezing side, and leaving one direction solved and the other
    stepped would have been a bug waiting for the first vessel to arrive
    from above.
  - **The stage withholds the liquidus it will not reach, and only that.**
    A saturated chloride's liquidus computes at −25.7 °C, past the 252 K
    boundary `StateEquilibrator` refuses to cross, so `scene.rs` stops
    drawing that plateau — while still drawing the BOIL of the same beaker,
    which is an ordinary answer from a model inside its range. The two
    boundaries are different boundaries and the stage now treats them that
    way. Past the activity model's own ceiling both are withheld, because
    there the number itself is the thing that is not available.
  - **Three goldens moved, and the arithmetic of each was checked from
    outside.** `scene-five.json` moved four melting/boiling pairs at
    unchanged molality: those vessels have no ion-interaction speciation, so
    they take the ideal route, and each pair is exactly
    `1/T = 1/T° ∓ (R/ΔH)·ln(1/(1 + M·Σm))` at the molality the old dilute
    number implies — 1.9068, 1.9077, 1.9116 and 1.9449 mol/kgw, recovered
    from the OLD values and reproduced independently rather than read back
    out of the new implementation. The melting point rises about 0.10 K and
    the boiling point falls about 0.014 K in every class, which is the
    curvature of the logarithm against the straight line and nothing else.
    `codex-export.json` moved only where `codex/states.toml` and its German
    catalogue moved: the `salt-holds-the-water-liquid` summary, one predict
    option, one diagnosis, three registers, the provenance sentence and the
    acceptance window. `tools/golden/gui003-dom-five.json` moved seven
    leaves, and a census of the changed keys is five `boiling-k`, one
    `temperature-k` and one `volume-l` — no label, no appearance, no
    structure.
  - **The best evidence in the change is a beaker of washing soda.**
    `cabbage-rainbow`'s v4 is 4 g of Na2CO3 in 100 mL, and its boiling point
    moved 373.68 → 373.55 K: the printed value implies an osmotic
    coefficient near 0.75 at Σm = 1.03, which is what a sodium carbonate
    solution measures there (published φ runs 0.78 at 0.1 molal down to 0.71
    at 0.5). The dilute law could not see that, because it counts particles
    and a 2:1 salt's particles are as good as a 1:1 salt's to it. Its
    neighbours in the same scene, at Σm = 0.80 and 0.31, did not move at two
    decimal places at all — which is the other half of the same evidence.
    The correction is large exactly where ideality fails and invisible where
    it holds.
  - **What is left, and named in PLAN.** A solution the router sends to a
    Debye–Hückel dataset takes the ideal route even where an ion-interaction
    model would do better, so a 0.1 molal brine is still a few per cent
    optimistic. Fixing that means a second solve per step.

---

**Electrolysis**

- **`feat/faraday-electrolysis`** — charge to moles to mass at an electrode,
  the arithmetic a learner can check against a balance: charge over the
  Faraday constant, over the electron count, times the molar mass. The
  bookkeeping mattered more than the sophistication, so the electron ledger
  is closed and checked rather than asserted in prose. **Current efficiency
  is stated rather than assumed**: a bench that reports a perfectly
  efficient deposit is making a claim it cannot support, since hydrogen
  evolution competes with metal deposition in any real cell, so the
  assumption lives where the number is and the bench says so. Running the
  ion out mid-electrolysis stops the deposit rather than continuing to mint
  mass.

**Coverage classification**

- **`fix/inert-aside-outranks-computed`** — an `Inert` verdict standing
  beside a corrosion answer now lifts the observation short-circuit, as a
  curated route and an `Adsorbed` event already did. The two are answers to
  different questions: `Inert` is the displacement solver saying this metal
  will not displace that ion, while `Corroded` is the corrosion route saying
  the metal is wasting, and a beaker can honestly get both. Letting the aside
  outrank the answer demoted six corrosion prompts to `qualitative`. The
  trigger was new and the fragility was not: once open vessels began taking
  up the room's CO2, beaker water reached its true pH 5.6 instead of 7, which
  is acid enough to wake the displacement solver. Anything that moved the pH
  would have done it. One row moved, `mat-101`.

**Backlog hygiene**

- **`docs/plan-status-reconcile`** — three status clauses in PLAN.md
  described merged work as open: the Cp(T) wiring half as "in flight", the
  `Vessel::heat_capacity` residual as "open until #509 merges", and
  open-vessel CO2 uptake as a peer's still-open PR. All three had landed. A
  backlog that says a landed thing is open costs the next session either
  duplicated work or the time spent proving it is done.

### Lessons

- a test envelope that stops exactly where the code stops working reads as
  stronger evidence than it is. The Nernst-Planck grid's forty-eight points
  ended at the solver's convergence cliff, so hydrogen ion at one molar, near
  the fastest thing in aqueous chemistry, refused. Sampling, not the oracle,
  was the weakness.
- the fix for a scale mismatch is rarely a better constant. An absolute
  potential floor against an absolute current tolerance only works over the
  range someone happened to test; deriving the floor from what the arithmetic
  can still resolve made the working range follow the physics.
- prose can be born false rather than going stale. The rate law the
  iodide-peroxide nudge quoted was the textbook's, written fifteen minutes
  after the engine's own order term and wrong for nineteen days, so no rename
  event existed for a reviewer to watch for.
- a negation on a float is often load-bearing: `!(x > 0.0)` catches NaN and
  `x <= 0.0` does not, so the obvious lint fix would have been a silent
  behaviour change.
- work stopped for two days with two pull requests fully green and unmerged.
  Finished work that nobody lands is indistinguishable from unfinished work.

## 2026-09-09

**Electrochemical kinetics**

- **`fix/electrodiffusion-working-envelope`** — the Nernst–Planck bisection
  floored its bracket at a constant 1e-12 V while testing the residual against
  an absolute current, a scale mismatch: convergence needs
  `current_tolerance / |dI/dphi|` volts of bracket and that slope grows with
  `(D / L) · c`, so the floor capped the working range at whatever case the
  constant was picked for. The old 48-point grid's steepest corner already
  needed 9.9e-14 V and passed only because a midpoint landed lucky; one step
  past the grid in any direction refused — two molar, a diffusivity of 5e-9, a
  ten micrometre layer, and hydrogen ion at one molar, whose 9.31e-9 m²/s is
  nearly the fastest in aqueous chemistry. The floor is now derived rather
  than constant: bisection runs down to the spacing of `f64` near the root, so
  the range follows the physics, and `potential_tolerance_v` became
  `Option<f64>` so a caller can still pin a coarser floor. The grid runs past
  the cliff (200 points over two layer thicknesses, to two molar and to the
  hydrogen ion) and asserts the accuracy the current tolerance actually buys
  instead of a flat constant. A Goldman–Hodgkin–Katz oracle covers asymmetric
  multi-ion junctions and a quadratic oracle covers a 2:1 electrolyte, so the
  closed form is no longer only the binary symmetric case; the `bernoulli`
  Taylor/`exp_m1` seam is probed directly; and all seven refusal paths are now
  exercised, `DidNotConverge` included.
- **`feat/reactive-electrodiffusion`** — coupled arbitrary validated homogeneous
  reaction networks to the constant-field Nernst–Planck boundary. A continuation
  solve now finds every homogeneous reaction-flux extent while enforcing surface
  mass action, conserved-component fluxes, migration and electroneutrality; it
  does not substitute an effective buffer diffusivity. Independent one- and
  two-reaction acid systems with unequal species diffusivities close mass action,
  charge and component-flux balances without reaction-specific code.
- **`feat/nernst-planck-boundary`** — added a reusable one-dimensional,
  constant-field Nernst–Planck boundary with a stable Scharfetter–Gummel flux.
  It computes zero-current liquid-junction potentials or an electroneutral
  electrode-surface composition from arbitrary charged species, mobilities,
  concentrations and signed fluxes. Authored potential and residual tolerances,
  non-negative surface inventories, countercharge and electroneutral endpoint
  checks fail closed. A 48-point binary-electrolyte grid agrees with the
  constant-field closed form. The implementation follows published equations;
  no external code or data is included.
- **`feat/interfacial-local-equilibrium`** — added a generic extent-based local
  mass-action solver with authored conserved components, charge balance,
  caller-supplied activity coefficients, positivity-preserving Newton steps and
  explicit temperature/relaxation validity. Electrode diffusion layers can now
  couple any reviewed fast homogeneous network when all participating species
  have a mathematically compatible common steady transfer coefficient or
  transient relaxation time. Bulk disequilibrium, dependent or unbalanced
  reactions, insufficient timescale separation and mixed transport modes
  refuse. The diffusion-only adapter also enforces electroneutral bulk and zero
  net Faradaic charge across the local network; charged coupling names
  Nernst–Planck migration as the next required model instead of inventing an
  effective diffusivity. The implementation uses no external code or data.
- **`feat/transient-diffusion-layer`** — added the exact constant-flux advance
  for a lumped Nernst diffusion layer, including signed production/consumption,
  relaxation to the quasi-steady limit, an exact depletion time and time-split
  invariance. Near-surface concentrations persist transactionally on the
  electrode, feed every transported activity into the common Nernst solve, and
  force clock slices below the fastest declared diffusion relaxation time so
  nonlinear current feedback is recomputed instead of linearly scaled. The
  equation and provenance are the CC BY 4.0 model of Hankins, Yablonsky & Kiss
  (PLoS ONE 12 e0173786, 2017); no external code or data is included.
- **`feat/coupled-interfacial-transport`** — generalized the quasi-steady
  electrode boundary from one transported reactant per direction to any number
  of stoichiometric reactants and products. Signed Faradaic fluxes now update
  all local activities in one quotient before one Nernst potential is solved;
  the tightest consumed species supplies each directional current ceiling.
  Diffusion-layer and rotating-disk geometries compose per species, zero-bulk
  products require an explicit activity coefficient, and ambiguous mixtures of
  legacy and coupled transport refuse. A balanced oxygen-reduction test proves
  simultaneous O2/H+ depletion, common potential feedback and conservation.
- **#565** — typed active/passive transition potentials as overpotential, SHE,
  or a declared reference offset. Kinetic overpotential stays separate from the
  empirical transition coordinate, film-corrected interface potential is used
  inside the implicit solve, and legacy JSON defaults to overpotential. The
  CC0 alkaline diagnostic found that a six-parameter active/passive fit worsened
  holdout error in all eight dark curves and was non-identifiable in two, so no
  source-specific decomposition or catalog experiment was promoted.
- **#564** — added signed whole-polarization-curve prediction and bounded
  fitting over the shared partial-current engine. Measurements now declare
  area, reference offset, current polarity and scan timing; CSV and whitespace
  imports validate their schema and acquisition seams. Fits report holdout
  error, convergence, bounds and Jacobian rank, and refuse underdetermined or
  non-identifiable parameter sets. Synthetic tests and wasm passed. A private
  CC0 49-file fleet found 48 curves and one impedance table: 46 fits converged,
  two did not, and 43 hit a bound, rejecting the diagnostic two-Tafel model as
  a transferable cross-electrolyte parameterisation.
- **#559** — landed the modular electrode engine: condition-scaled reviewed
  kinetics, computed Nernst and transport terms, mixed/current-controlled and
  connected-cell solves, finite conserved electrodes/deposits, implicit film
  and double-layer effects, atomic Faradaic commits, typed validity refusals,
  and quarantined source records whose printed equations do not reproduce
  their reported current.

## 2026-09-08

**Second source-informed experiment corpus**

- **#562** — reviewed all 80 v2 relation groups and promoted four distinct
  concepts onto the existing learner surfaces: K71–K72, two Missions and four
  bilingual Codex cards. Native replay corrected two draft assumptions before
  merge: waits advance the registered peroxide-decomposition network, while
  cases 657–660 authoritatively assert elemental conservation; and numeric
  carbonate gas ordering remains owned by the independent source-fleet gate
  because the Codex semantic adapter intentionally exposes no gas-event scalar.
  The final head passed Linux and macOS native tests, full preflight, browser,
  WebAssembly, presentation adapters, all 240 original cases and all 288 v2
  cases. No engine behavior changed and no build ran on the deployment VPS.
- **#560** — froze and executed 288 original scripts, IDs 489–776, in twelve
  scientific families on GitHub CI. All 288 executions and 80 conservation,
  independent-law, metamorphic and explicit-boundary relations pass: 368/368.
  The first preserved run passed 284/288 executions and 362/368 total checks;
  review found an unregistered Lugol-material shorthand, premature decimal
  formatting of rational evaporation fractions, and an overlapping artifact
  glob. The repaired run changed only generator inputs and the workflow
  envelope—no engine code and no widened, reversed or removed expectation.
  Public manifests carry no source identity or source-to-case mapping, and the
  deployment VPS performed no build or fleet execution.

**Engine**

- `feat/modular-electrode-kinetics` — consolidated electrode kinetics onto one
  SI-unit Butler–Volmer kernel and added a deterministic mixed-potential,
  galvanostatic and implicit-iR potentiostatic solver. Finite electrode
  substrates and deposits now survive replay and participate in mass/element
  ledgers. The pre-existing heterogeneous-rate records now execute shared
  area, shrinking-sphere and diffusion-limit arithmetic. Parameter records use
  a closed permissive-licence enum and explicit temperature, activity and
  surface-preparation domains; gaps and overlaps refuse instead of
  extrapolating or depending on registry order. Exact synthetic tests caught a
  false convergence rule: a narrow voltage bracket is insufficient on a steep
  polarization curve unless the current residual also closes. Coupled anodic
  and cathodic extents now form one transactional delta and take one shared
  depletion scale before commit; implementing that exposed and fixed the older
  general case where two individually valid withdrawals could jointly overdraw
  one bulk reservoir. A general reaction-quotient Nernst relation now joins
  arbitrary computed activities to exactly one reviewed kinetic record, while
  preserving reaction identity and parameter-record identity separately in the
  serialized result. Vessel state now exposes solver-resolved aqueous activity
  and ideal-gas activity for finite owned headspaces as shared primitives;
  unresolved aqueous species and open/swept gas reservoirs remain absent rather
  than silently becoming concentrations or unit fugacities. A generic runtime
  proposal now resolves separate equilibrium and kinetic-domain activities,
  selects records, balances all competing partial currents, converts them to
  one Faradaic delta and reports the uniform inventory fraction without
  mutating the vessel. Standard-state gas is an explicit reference condition,
  distinct from measured owned gas, so a reviewed gas-evolution
  parameterisation can start without inventing headspace composition. Its
  end-to-end acid/metal test exposed a second solver defect: fixed absolute
  current tolerance cannot represent cancellation of large opposing partial
  currents. The solver now combines absolute tolerance with a scale-relative
  cancellation bound; all 513 core library tests pass
- `feat/modular-electrode-kinetics` — closed three further generic surface
  gaps before admitting empirical data. Parameter selection now matches the
  electrode's persisted preparation and typed hydrodynamic bounds, and a
  correlated parameter envelope retains reported fit ranges without inventing
  a distribution. Stagnant-film and rotating-disk models compute transport
  ceilings from SI diffusivity, concentration, geometry, viscosity and rpm.
  Conformal and island-coalescence growth compute deposit thickness and
  coverage from conserved moles; the same atomic delta updates matter and
  geometry, while unknown deposit coverage/effect refuses derived passivation
  instead of treating the surface as clean
- `feat/modular-electrode-kinetics` — added adaptive depletion integration,
  implicit resistive-film polarization, backward-Euler double-layer charging,
  and irreversible solution/film heat without converting capacitive current
  into reaction extent. Diffusion and rotating-disk transport now use electrons
  per transported mole, and surface concentration feeds back through the Nernst
  quotient until current and interfacial activity converge. A connected-cell
  solver enforces one total current across unequal electrode areas and includes
  both electrode polarizations and solution iR
- `feat/modular-electrode-kinetics` — made configured electrode networks the
  exclusive shared-clock owner of matching reaction ids, with fallible
  equilibrium re-solves at depletion boundaries, and made two-compartment
  commits atomic. The combined ordinary/electrode clock publishes its cloned
  state and buffered events only after the whole interval succeeds. Results
  now carry exact parameter provenance and uncertainty
  envelopes. The first shipped record is the CC BY 4.0 van Ede/Angst
  X5CrNi18-10 cathodic HER ensemble: arithmetic means and observed replicate
  bounds from Supplementary Table B1. A directional Tafel law preserves what
  was measured without inventing an anodic Butler–Volmer coefficient
- `feat/modular-electrode-kinetics` — extended that same reviewed CC BY 4.0
  source to its exact X5CrNi18-10 oxygen-reduction ensemble. Supplementary
  Table C1's three compatible upward-scan repetitions supply the arithmetic
  mean and observed envelope for the cathodic Tafel branch. The paper's
  measured rotating-disk limiting currents remain validation evidence: the
  engine continues to derive transport ceilings from oxygen inventory and
  hydrodynamics. A second CC BY source was classified as active/passive and
  polarity-reversal validation only because its curves were not numerically
  tabulated; no coefficients were digitized or invented
- `feat/modular-electrode-kinetics` — generalized kinetic conditions beyond
  fixed rectangular records: composable Arrhenius/activity-order prefactors,
  temperature-derived Tafel slopes, union-shaped validation slices, typed
  measured/model/pending evidence and a potential-dependent
  active/passive/transpassive anodic law. A CC0 pure-iron curve set was refused
  as an isolated anodic fit because it measures net mixed current. Four CC BY
  Q345R source-model records remain quarantined and unselectable: their printed
  equations reproduce the 30 °C, pH 6 corrosion potential but calculate about
  0.0262 A/m2 rather than the paper table's 0.017 A/m2. A regression test pins
  the discrepancy instead of blessing a tuned coefficient
- **#541** — the heat-capacity integral in **difference form**. Each NASA-9 and
  Shomate term is now written so `(t1 − t0)` factors out, instead of evaluating
  an antiderivative at both ends and subtracting terms around 1.2e9 J/mol that
  cancel to −9.2e8. Liquid water's residue falls from 7.9e-7 to 8.0e-8 J/mol on
  arbitrary spans and from 7.3e-7 to 5.7e-10 on spans under a kelvin. The ratio
  understates it: the old error was a **floor independent of span**, so a mole
  differenced across a millikelvin shed the same quarter-microjoule as a mole
  boiled, while the new one is proportional to the span and therefore to energy
  moved. That is what let the `5e-6 × water` term come out of the conservation
  bound (#537), proved over 4096 scripts — tightest margin 100× to 230 373×,
  and 464 of them now close at exactly zero, which the antiderivative form could
  not do for any script touching water. **Not one golden moved**: not the CLI
  replay pins, the browser DOM golden, the lesson or scene goldens, the registry
  snapshot, and no corpus drift. A change scoped as "moves every golden in the
  last digits" moved nothing, because the residue it deleted had always been
  below the precision anything is pinned to
- **#546** — the sulfite couple, borrowed from `llnl.dat` as hypochlorite (#530),
  lactate (#448) and thiosulfate (#536) were. A sulfite vessel had **no pH at
  all** before; it now reads 9.70, bisulfite reads 4.17, and acidified sulfite
  buffers at 7.04. Entered as a **pseudo-element rather than as `S(+4)`**,
  because a real redox state would let the bench air-oxidise the bottle to
  sulfate on contact with water and then report sulfate as the beaker's
  contents. Two mistakes are recorded here because both were instructive. A
  plausible claim — that an acid constant of 7.20 inside the working range makes
  a sulfite beaker half and half — was written in five places **before** being
  measured, and is false: the salt hydrolyses and is 99.86 % dianion. The split
  is justified by a truer argument, that the two bottles the bench stocks
  straddle the constant. And the chemically correct ionic equation was still
  wrong for this engine: minting free `H+` from a rate law perturbed the shared
  represented-strong-acid bookkeeping and broke three tests **in a vessel the
  reaction never fires in**, so the protons stay bound in the product salt and
  the spectator sodium goes back on the arrow — the opposite of what #536 did,
  because there the products carry no sodium and here the product is a sodium
  salt
- **#539** — the chemistry audit's evidence tree stops being carried. The 25
  reusable probes and documents land in the repository; the 2 235 one-off run
  records are archived to storage as one verified tarball, with its checksum,
  size, file count and source commit recorded where EXP-53's retention criteria
  ask for them, and PR #504 is closed. The repository tracks 1 809 files, so
  landing the tree whole would have more than doubled that to carry records of
  runs that had already happened

**Source-informed experiment programme**

- PR #542 landed a GitHub-built, revision-bound chemistry audit: frozen cases
  195–218 passed 66/66 checks and 240 original cases 219–458 passed 338/338.
  The first catalog tranche then selected nine distinct ideas: K61–K63, five
  runnable Codex cards and one intermediate staged-transfer Mission, all on
  the existing bilingual Experiments/Codex/Missions surfaces. Private source
  mappings remain outside Git; variants remain regression evidence.

**Source-fleet coverage audit**

- Audited the two curiosity-coverage movements row by row: sealed inert-gas
  warming now remains on the typed pressure/thermal event path instead of
  being claimed by combustion equilibrium (`th-023`), while steam
  condensation reports the curated latent-heat phase route that actually
  answered it (`th-097`). No unrelated baseline was regenerated.

**Separation and solution behavior**

- **#543** — a vessel containing only liquid water now receives a computed,
  finite neutral-solution characterization without invoking an external engine;
  the rule is based on solvent identity and phase, not on a lesson or prompt.
- **#547** — added a generic `extract` operator with
  arbitrary source, receiver, solvent amount and stage count. It uses a reviewed
  distribution coefficient when one exists and otherwise a UNIFAC activity-
  coefficient prediction converted to the concentration convention by solvent
  molar volumes. Repeated equal portions use a closed-form mass balance, so the
  cost does not grow with the requested stage count; every refusal is atomic.
  A reviewed 25 °C iodine/water solubility point bounds crystalline-reservoir
  replenishment, and loadings that require an unsupported persistent
  solid/water/organic equilibrium stand aside explicitly. Standing layer
  readouts, drain and extraction now share the same partition calculation.
  The new `repeated-liquid-extraction.lab` lesson preserves the same-total-
  solvent comparison, moving `aq-085` from missing to computed and leaving the
  other 499 curiosity rows unchanged. A live run also exposed and removed a
  false safety warning: molecular iodine is no longer treated as a
  permanganate-strength oxidizer when mixed with hexane or iodide. Rebuilt CI
  then exposed a shared grammar hole: non-finite amounts could enter any
  amount-bearing operator. The common amount parser now rejects both
  non-finite input and conversion overflow before an operator can be logged;
  the preserved lesson's derived title also has a German shell-vocabulary
  entry.

**Coverage contract**

- **The curiosity grade is a floor, and the previous count is gone.**
  `expected` has been a requirement on the engine since #341; it is now read
  as a MINIMUM rather than as an equality, `computed` and `curated` are one
  grade when a requirement is checked, and `boundary` is off the scale and
  compares for equality only. The metric was `expectation mismatches`, which
  required equality on all four grades and stood at **75**; it is now
  `unmet requirements` and stands at **22**. The old definition was REMOVED
  rather than reported beside the new one, so no count under it survives
  anywhere but in these dated entries, which stay as written — the JSON key
  moved with it (`expectation_mismatches` -> `unmet_requirements`,
  `route_differs` -> `below_required_grade`) so nothing can read a redefined
  number under an unchanged name. **No row moved and `baseline drift` is 0**,
  which is the property that separates a definition change from a
  classifier change. Why: the two provenance grades are ordered by which
  solver claimed a vessel and not by quality — `PhaseRouteEquilibrator` does
  arithmetic over a curated latent heat and calls itself curated,
  `CombustionEquilibrator` reads an equally curated table and calls itself
  computed — and a row required to hand-wave that answers with a Gibbs
  energy has over-met its requirement rather than failed it. The merge is in
  the comparator only: `by_observed` and `baseline.toml` still record which
  road each row took, so #511-class relabelling stays reviewable. `boundary`
  is deliberately NOT ranked, because `Event::SafetyVeto` files any row as
  `boundary` and an over-eager veto swallowing an ordinary question must
  never satisfy a `qualitative` floor. No ratchet was added: `baseline.toml`
  plus `--check` already ratchets every row on exact outcome and exact
  reason code, on every PR, which is strictly finer than a ratchet on the
  grade. Two claims in `docs/CURIOSITY-COVERAGE.md` were corrected against
  the record in the same change — PR **#362** is not the PR that attempted
  the classifier reordering (it added `Event::Reacted` to the
  `NotYetModeled` allow-list, its own body records that the count did not
  move, and it was closed because the rule also moved `mat-099`) and is not
  unblocked by this; and the ledger for that reordering is **nine fixed and
  seven broken**, not ten and seven, because `aq-037` requires `curated` and
  lands on `computed`, which reverses the sign of the document's own
  conclusion from a losing trade to a two-row improvement

**Experiment audit**

- **EXP-53 continuation** — moved frozen cases 195–218 onto a dedicated GitHub
  CI fleet: the runner builds the audited CLI from the workflow revision,
  isolates all 24 scripts, binds the frozen harness and contract by SHA-256,
  applies 66 predeclared independent checks and uploads raw evidence even when
  a check fails; no fleet build is charged to the deployment VPS

**Engine**

- **#537** — `energy_is_conserved` had gone flaky, and the bound was not the
  first thing wrong. Ablating the failing script one operator at a time put the
  whole 1.57e-2 J on `AddSalt`: `NonAqueousEquilibrator` dissolves a solid into
  an organic solvent by relabelling it `Solid` → `Liquid` **at a fixed
  temperature**, and NaCl owns a Cp(T) curve for its solid and none for its
  liquid, so the fallback constant and the curve agree at 298.15 K and nowhere
  else. The residue was quadratic in (T − 298.15) and independent of how much
  salt was poured, because only the solubility limit ever dissolved. The
  relabelling now holds enthalpy rather than temperature, the rule the aqueous
  tail already kept: 1.57e-2 J → 2.1e-6 J. Only then the bound, which had been
  scaling by a **signed** sum that near-cancellation can drive to nothing; it is
  now `3e-6 × gross + 5e-6 × water`, the second term because water poured in at
  room temperature moves no energy and is still differenced. 4096 random scripts,
  tightest margin 100×
- **#535** — borate. `wateq4f` and `minteq.v4` both define it and both are
  **loaded**, and the bench refused anyway: no boron in `derived.rs`'s oxyanion
  groups, so borax fell to the "dissolves without speciation" fallback and the
  registry wrote that down as a fact about databases. The finding was the guard,
  not the extraction — `DerivedRole::Dissolves` is phase-blind, so the first
  working version put the undissolved crystals of the borax-snowflake lesson
  into solution on the same step that computed them. A soluble solid whose
  dissolution this bench bounds with a curated number now keeps that bound; over
  all 21 solubility-limited species it changes exactly one outcome. The aqueous
  NaCl ion pair was corrected in wording and **declined** in substance: it would
  close most of the colligative gap by the one mechanism PLAN.md says is not the
  problem, and pitzer.dat, built for brine, carries no such pair either
- **#536** — thiosulfate, borrowed from `llnl.dat` as hypochlorite and lactate
  were. Hypo in pure water now reads **pH 7.025**, which is neither the
  textbook rule's 8.5 nor a defaulted 7.00; the codex entry that had called the
  refusal correct *and* 8.5 "the right chemistry" keeps its id, because the id
  now names the mistake. The casualty was not a curated rule but the **kinetic**
  rate law, which named the bottle in its stoichiometry and orders while a
  solved beaker holds the ion — and five hand-built test vessels, which lost
  electroneutrality when the reactant became a bare 2− anion, so the
  represented-strong-acid bookkeeping read them as holding base and one 100 s
  step disagreed with ten 10 s steps by 58%

### Lessons

- a residue that is quadratic in temperature and flat in quantity is a
  relabelling, not an accumulation: ablate the script one operator at a time
  before touching a tolerance (#537).
- a tolerance scaled by a signed net can be driven to nothing by cancellation
  while the arithmetic under it handled hundreds of kilojoules (#537).
- "no database defines it" and "nothing here asks for it" are different
  statements, and the second escalating into the first is how borate was refused
  by a bench that had it loaded all along (#535).
- speciating a reagent moves it from the bottle to the ion, and everything keyed
  on the bottle follows — curated rules (#530), rate laws and the
  electroneutrality of hand-built test vessels (#536).

- an improvement can be worth landing when it changes no output at all: #541's
  value was deleting a tolerance term that existed to cover one fit's
  arithmetic, and every golden staying put is the evidence that it was safe.
- the entry above has a **fourth** surface, and the pattern is now a rule:
  prose addressed to a learner goes stale too, because a quest saying "the rate
  law is consuming the bottle" describes something the bench stopped doing.
  Only sentences about what the ENGINE does age; "the bottle is on the shelf"
  stays true. Rate laws had no guard through three of these and now have
  `kinetic_reactants_survive_a_solve` (#546).
- a chemically correct equation can still be the wrong thing to write in an
  engine: free protons from a rate law are real chemistry and broke bookkeeping
  in a vessel the reaction never touches (#546).
- write the claim after the measurement, not before it. Five copies of a
  plausible sentence about an acid constant were all wrong, and the harvest test
  caught it only because it ran before the assertions were written (#546).
- a guard can be necessary and still test the wrong axis: a step-size
  consistency check cannot see a cross-reaction bookkeeping interaction (#546).
- three of the four CI failures on #546 were formatting, lint and export
  ordering, each of which fails BEFORE any test runs and so reports under a job
  name that reads like a test failure.

## 2026-09-07

**Chemistry audit — unmerged PR #504**

- **EXP-53 audit evidence** — 194 original virtual cases accumulated 565
  predeclared conservation, model-law and matched-control passes on their
  recorded native revisions; a refused-operation mutation and a false
  zero-extent/missing-reactant diagnostic were retained, repaired generically
  and covered by regression tests. These results are evidence for declared
  model domains, not empirical certification or 194 production case branches.
- The audit branch carries three original bilingual catalog lessons and totals
  113 entries, 28 models, 189 defined concepts and 167 used concepts. Its safe
  rebase preserved 179 registry identities and 37 Cp(T) records field-by-field.
- CI run 34118803477 failed on deterministic snapshot ordering/formatting, two
  stale diagnostic assertions and a stale German journal selector. Functional
  repair `5338e3e6` and documentation consolidation `b5894243` are pushed on
  the audit branch; PR #504 remains draft, conflicting with newer main and has
  no rebuilt check suite. No merge is claimed.

**Engine**

- **#530** — the bench had been telling learners that *"no thermodynamic
  database defines a hypochlorite species … and the ClO⁻ matches are all
  perchlorate."* Every part of that was false: the `llnl.dat` vendored here
  carries `Cl(1) ClO-`, its formation, and `H+ + ClO- = HClO, log_k 7.5692`.
  Borrowed the way lactate was (#448), so **diluted bleach now reads pH 9.74**
  and buffers — a tenfold dose moves it 0.5 units where NaOH moves 0.90. The
  work was not the borrowing: speciating a reagent means a solved beaker holds
  `Na+` and `ClO-` and no longer holds `NaOCl`, so five curated rules keyed on
  the bottle name became dead code, and the bleach-and-acid hazard needed six
  spellings because each side may be solved or freshly added. Corpus `missing`
  3 → 2
- **#529** — the generic half of the chemistry audit (PR #504), rebuilt on main
  in twelve reviewable commits without its 27 MB evidence tree. Among the
  repairs: a refused operation still mutated the bench; a failed PHREEQC init
  produced a degraded stack that answered pH questions anyway; MIX was a
  different chemistry from adding the same reagents; the family router created
  and destroyed matter; and `deny.toml` carried an AGPL allow-all. Its own
  broadening of `partition()` was **not** carried: characterising every
  solvent drifted 69 corpus rows, and only 35 of those were the grading leak —
  26 rows lost a typed observation outright because a solvent-only solve
  silences the honesty pass, and 3 became hard solver failures on freezing
  water. Main's guard stands, both audit tests were rewritten to pin the
  boundary as a table, and the order the real work has to happen in is in
  PLAN.md
- **#533** — three claims that lactate is in no loaded database, left behind by
  the fix that put it there (#448 changed no document). Struck through in place
  with the correction beside them, including one the brief did not name. The
  yoghurt rows are still not *answered*, for a different and now stated
  reason: casein is unmodelled, so the pH is a lower bound at the same acid
  dose. The sweep found three more false claims — borate (in **loaded**
  databases), thiosulfate (vendored, not loaded) and the aqueous NaCl ion pair

- **#509** — the heat ledger spends the **integral**, not the rectangle. Every
  dose and every mix now solves for the temperature where the enthalpies
  balance over Cp(T), so a beaker given 240 kJ lands at 470.2 °C where the flat
  constant said 600.9 °C, and 60 kJ out of 100 mL leaves ice at −90.6 °C on
  ice's own curve rather than −77.4 °C on water's. Bisections run to adjacent
  floats; the conservation bound moves from a part in a million to a part in a
  hundred thousand, because liquid water's NASA-9 fit differences an
  antiderivative whose terms are ~1.2e9 J/mol cancelling to −9.2e8 and gives up
  2.6e-7 J per mole — ice's fit gives up 4e-11, so it is that one curve's
  conditioning, not the ledger. The last rectangle in the whole ledger was the
  aqueous tail's, which balanced two flat spans read at different temperatures
  and so made Hess's law order-dependent by 7.25e-5 K; that is now an area on
  both sides. Two bugs the integral **exposed** rather than caused: CEA's
  `Consumed` loop emitted only for `Phase::Solid` while its `Precipitated` loop
  had no such guard, so once the larger melt budget left no solid magnesium the
  ribbon burned without being reported (`combustion.rs` had fixed the identical
  defect on the core path); and two codex entries tuned to straddle the 500 K
  kinetic threshold no longer straddled it, so their doses were re-tuned to
  reproduce the temperatures their prose already quotes
- **#537** — `conservation::energy_is_conserved` was flaky on main, and it was
  a **leak, not a rounding**. Dissolving a solid in an organic solvent
  (`nonaqueous.rs`) relabelled the portion `Solid` → `Liquid` at a fixed
  temperature, and a species that owns only a solid Cp(T) curve has none for
  the liquid phase, so the portion silently moved onto the flat registry
  constant. Curve and constant agree at 298.15 K and nowhere else, so the
  vessel's enthalpy was rewritten for free: sodium chloride into warm ethanol
  lost 4.3e-5 J per (K above reference)², *independent of how much salt was
  poured*, because only the handbook limit ever dissolves — 0.0157 J on a
  beaker 48 K up, which is what job 101869813421 caught. The relabelling now
  conserves **enthalpy** and lets the temperature move (1.5e-5 K), the same
  rule `kerotakis-phreeqc`'s aqueous tail already kept across speciation; the
  residue on that case falls from 1.57e-2 J to 2.1e-6 J. The bound's *shape*
  was wrong too: `1e-5 × |net budget|` scales the tolerance by a signed sum
  that near-cancellation can drive to nothing while the arithmetic behind the
  residue handled tens of kilojoules — 102 kJ moved, 414 J netted. It is now
  `3e-6 × gross energy handled + 5e-6 × mol of water`, two terms because the
  residue has two sources: the accumulated solve residues, which scale with
  the energy, and liquid water's 2.6e-7 J/mol-per-difference conditioning,
  which scales with the matter and does not care whether any energy moved at
  all. Measured over 4096 random scripts (to 1.18 MJ and 39 operators): worst
  residue/net 1.7e-6, worst residue/gross 3.5e-8, tightest margin under the
  new bound 100×. The seed is pinned in `conservation.proptest-regressions`
- **#531** — an open vessel takes up the room's CO₂ **as a rate**.
  `GasExchangeClock` joins the slow clock ahead of `ambient` and drives
  dn/dt = k_L·A·K_H·Δp through the vessel's mouth, with k_L = 5.75e-6 m/s, the
  still-air intercept of Cole & Caraco (1998) — a published number, and its
  limits stated where it lives: a lake at low wind is an upper bound for a
  beaker, chemical enhancement is unmodelled so a strong base is understated by
  up to 10× near pH 12. A 200 mL beaker has τ ≈ 2.5 h, water reaches pH 5.68 in
  about three hours, and limewater puts chalk down on the first day and reads
  hazy after about a week. Outward transport stays instantaneous, deliberately:
  a drink going flat is a different mechanism. Two real defects surfaced with
  it — a school equation printed for a sixth of a micromole (the observability
  floor now applies to spending a parcel, not earning it) and `unspent_acidity`
  reading room carbon booked as HCO₃⁻, which let one transcript say both "4.48
  mmol reacted" and "iron does not react, kinetically blocked"

- **#501** — `Event::DidNotIgnite` gained the candidate fuel, its moles, the
  oxygen fraction, `gap_k` and a four-way `reason` (`NoFuel` / `NoOxygen` /
  `BelowAutoignition` / `NotModelled`), closing the one animation-audit row
  that could not be closed from the client: three of the four are deliberate
  blanks, and only one of them is drawable
- **#507** — `heat_capacity_polynomials` entered the registry: 37 Cp(T)
  records over 35 species, with an evaluator and tests that say the curves
  belong to the substances they are filed under, and **no ledger reading them
  yet**, so no lesson golden, corpus row or flame temperature moves
- **#508** — hydroxylapatite, β-Ca₃(PO₄)₂ and octacalcium phosphate entered
  the registry with PubChem identities fetched 2026-09-07 and each row stating
  what its identifier does not settle, so milk lays down a calcium phosphate
  instead of apologising for phases `minteq.v4` has and this lab did not
  (the gap #446 left behind)
- **#510** — the portable Cantera-YAML parser accepts the **reversible**
  three-body and falloff forms, which is the dominant shape in every published
  mechanism file and the one refusal standing between the shipped subset and
  `gri30.yaml` / `air.yaml`. No new rate law was needed: a third-body factor
  and a falloff blending function multiply the rate *constant*, not one
  direction of it, so `RateExpression`'s evaluator already applied them.
  BRD-040 §4 items 1 and 2
- **#513** — hotfix: #508 regenerated `crates/kerotakis-core/tests/golden/registry.json`
  from a branch cut before #507, so the three new species carried no
  `heat_capacity_polys` field and `registry_matches_the_golden_snapshot`
  failed for every branch
- **#518** — the bench refuses in the reader's language: `BenchError` is a
  typed `Refusal { key, en, params }` and the host boundary (CLI, wasm,
  src-tauri) renders it in the session's locale, so "no vessel v2" reaches a
  German learner as German with the identifier kept as typed. 18 error keys,
  25 `[refusal]` rows, all 22 hazard sentences and all 18 fixed `NotYetModeled`
  reasons gated by `i18n_coverage.rs`, which reads the keys out of `bench.rs`
  itself. Two bugs found on the way: the liquid-nitrogen hazard was translated
  under the wrong table, and "cooling an empty vessel" had no row at all
- **#520** — `discard v1` (German alias `entsorgen`): every condensed portion
  and unresolved material moves into one shared `SpillDestination::Waste`, and
  `Event::Discarded` names the vessel, the total in moles and grams and each
  species largest-first so both hosts print the same evidence lines. A sealed
  vessel refuses with the typed `VesselSealed`; the safety screen assesses the
  combined bin BEFORE anything moves and, unlike a spill that has already
  happened, may refuse a discard. `Bench.spills` is still off the wire
- **#521** — German for the 18 fixed gap reasons the coverage table had
  reported complete; the 39 interpolating reasons (seven in the aqueous tail)
  still need an optional `Refusal` on the event

**Web / i18n**

- **#528** — the catalogue answers instead of listing. A card says
  `jetzt durchführbar` or names what is missing, and where the refusal is the
  engine's it renders the engine's own reason; before the answer arrives it
  says so rather than guessing. Story Map and Concept Map locks state what is
  **left** rather than repeating an absolute threshold, and the concept map's
  new gate is Story-only, because Sandbox gates nothing (#517)
- **#527** — `docs/CURIOSITY-COVERAGE.md`: the standing analysis of the 500-row
  corpus, from a fresh run rather than the recorded file. 497 rows answer, 3
  produce nothing, baseline drift is zero. Of the 76 expectation mismatches
  only **two** are engine gaps: 32 are the corpus under-predicting its own
  engine, 11 are the provenance grades being ordered rather than ranked, 20 are
  the classifier short-circuiting before it looks at which route succeeded, and
  11 rest on the weakest evidence it accepts. The highest-value change named
  there is a definition, not code: reading `expected` as a floor and merging
  the two computed grades takes 76 to 22 without moving a row, and unblocks the
  classifier fix that #362 died on

- **I18N-1 (#505)** — the whole experiment catalogue speaks German: **1255 of
  1255** authored strings, up from 1108 of a denominator that was itself
  wrong, with `models.toml` going from a reported 100 % on 84 fields to
  196/196; `tools/codex-locale-lint.py` is promoted from a report to a gate in
  `preflight.sh`, and `codexProse.test.ts` gates the same claim from the
  exported document the app parses
- **#506** — `kero run` reads a `.lab` file in the language it was typed in:
  `--lang de`, `KERO_LANG`, and a `lang de` first line for the case a flag
  cannot cover — a shared lesson whose reader does not know what it was
  written in. Unlike the flag, an unshipped tag in the directive is refused by
  name
- **GUI-052** — provenance drawer: the solver routing record reaches the wire
  as `step.routes` (native and wasm), and the drawer shows which solver
  answered, on what dataset and model, within what stated bounds, and what the
  bench declined — each in the engine's own sentence (PR #512)
- **#515** — five German-deploy defects: a collapsed shelf or journal is
  `display: none` with one floating chevron, not a hover overlay that came
  back over the experiment; the periodic table's experiment rows render
  `t(title)` + `tEngine(summary)` instead of `t()` over engine prose (which
  echoed the English key); a reagent tapped in the table now returns the
  reader to the bench like every other add path; the disposal station is a
  button with the toolbar's ask-once shape; the "Aufgabe auswählen" picker
  got the drawer's styling and a bounded width, and quest prose picks
  `lv2_de` through one `registerText` (no quest ships a `_de` cell yet —
  content, not code)
- **#516** — the capability explorer's content speaks German: 500 questions,
  186 material classes and 367 tags in
  `tests/coverage/curiosity-v1/i18n/de.toml`, keyed by prompt id and by
  English token, folded into `capabilities/index.json` by
  `tools/curiosity-index.py`; `tools/curiosity-prose.py --check` refuses a
  missing id, a stale key, a translated task identifier, a German row
  byte-identical to its English, and age wording. The corpus shards are
  untouched: a `question_de` field there would be a build failure
- **#517** — the concept map gives its activities a scrolling column above
  47.5 rem and collapses to a prerequisite-ordered accordion below it;
  `entryLocked` gates only in Story mode, so Sandbox shows "builds on: …"
  instead of "gesperrt" on 104 of 108 codex entries; the instrument tray's
  "Alle Geräte" door left `position: sticky` and no longer rides over the
  MESSEN pills. `catalogEntry.test.ts` walks all 168 entries at three points
  on the progression
- **#525** — the disposal station disposes: with a vessel selected and full it
  submits `discard vN` through `session.submit` (replayable, in the script);
  with nothing selected it keeps the bench-clearing press. `wasteStation.ts`
  owns that decision so the control's wording and the command are one fact;
  the remove-vessel dialog's "open waste station" arrives with THAT vessel
  selected; a sealed vessel is offered and refused by the engine in German
  rather than greyed out. The feed line is the engine's own
  (`v2 → Abfall: 5,100 g (0,052 mol) entsorgt`); `session.lastDiscard` keeps
  the receipt and forgets it on clear

### Lessons

- a species claim ages badly and silently: #448 speciated lactate and touched
  no document, so three files went on saying it could not be done, and #530
  found the same shape again in a sentence that named the file it had searched.
  A note that says "no database defines X" is a claim about today's wiring, so
  it belongs where the wiring is, not in prose.
- speciating a reagent kills every curated rule keyed on the bottle it came in:
  a solved beaker holds ions, not `NaOCl`, and five rules went silent silently
  until a test that walks curated reachability caught them (#530).
- restoring a guard and fixing a classifier are not interchangeable: 35 of the
  69 drifted rows were a grading leak, 26 were the engine going quiet, and no
  classifier can un-fail a solver (#529).

- a bench that answers a rate question instantly cannot teach it: limewater
  going cloudy, rain turning acidic and a drink going flat are all the same
  missing clock (#531).
- an improvement can expose a latent bug rather than cause one, and the two look
  identical from the failure: the integral melted the last solid magnesium and
  a `Phase::Solid` guard that had been wrong all along stopped matching (#509).
- a claim tuned to sit either side of a threshold is a claim about the
  threshold; when the arithmetic under it changes, re-tune the dose and keep the
  prose, never the reverse (#509).
- a coverage mismatch is not a defect until you say which side is wrong — 43 of
  76 were the corpus under-predicting its own engine or mislabelling it (#527).
- characterising the solvent of every vessel silently cost 26 rows their honest
  observation and turned 3 into solver failures: a grading leak and an engine
  regression can wear the same number.

- the coverage lint counted only the fields it knew, so a file that was 42.9 %
  German reported 100 %: a coverage number is only as honest as its
  denominator.
- a golden regenerated from a stale branch turns one merge into a red main for
  every branch; regenerate against the tip being merged into, not the tip the
  branch was cut from.
- an event carrying nothing but a vessel id cannot be drawn at all — a visual
  has to be a function of a quantity, so the engine must name the absence
  before a client can show it.
- splitting the data half of a physical model from the wiring half is what
  makes a large change reviewable: #507 moved no golden precisely because
  nothing read it yet.
- `ValidityBounds` is deliberately left unrendered in the provenance drawer:
  no solver in the tree populates it, so a box for it would imply a check
  nobody ran (#512).
- a parser refusal can look like a missing model and be neither: #510 needed no
  new rate law, because a third-body factor and a falloff function multiply the
  rate constant rather than one direction of it.
- a coverage table can report 100 % over the wrong denominator twice in one
  day: #521's gap reasons were "complete" because the table never listed the
  `what:` literals it was meant to count. Scrape the source, do not keep a list.
- `t()` answering an unknown key with the key is how a German build prints
  English and looks finished from the inside (#515, #516); the fix is to route
  engine prose through the engine's own `_de` sibling and keep `t()` for the
  shell's dictionary.
- a lock the product cannot enforce is a lie in a badge: "gesperrt" had one
  call site and the button under it opened the entry anyway (#517).
- a test that passes when nothing happens proves nothing: the 768 px
  concept-map check reported `compact === false` both when the panel heard the
  resize and when it heard nothing; only the 390 px case could tell them apart.
- Svelte appends a scoping class, so `toContain('class="add"')` can never
  match; the house convention leaves the closing quote off (#515).
- a veto means different things before and after the fact: a spill has
  happened when the screen sees it and can only be warned about; a discard has
  not, so the same screen may refuse it (#520).

## 2026-09-06

- **GUI-003** — closed Scene JSON v1 with normalized per-step engine goldens
  and dependency-free real-browser semantic DOM goldens for five contrasting
  release lessons: solution colour, boiling, filtration, gelation and corrosion
- **KIDS GUI reachability / tranche 2** — gave K02, K04, K26, K31 and K33
  bilingual structured recipes, preparation, procedures and expected
  observations, then connected them by exact id to all five familiar kit part
  lists inside the existing unified catalogue
- **ANIM-10 (standing partition)** — put neutral-solute partition equilibrium
  on the persistent scene: paired layer bars and an accessible lower/upper
  percentage come from current two-layer matter and UNIFAC, without replaying
  an event or claiming a mass-transfer rate
- **ANIM-11 / K14 standing osmosis** — projected each prepared object's
  durable cumulative water exchange into the standing scene and existing
  vessel as a signed mol/g readout with its bounded osmolarity/time teaching
  model named in the accessible provenance; deliberately
  did not draw swelling geometry, membrane mechanics, or a final equilibrium
  the model does not compute
- **GUI-054 / GUI-077 discovery tranche** — unified Catalog cards gained an
  engine-backed ready/missing explanation and authored continue-with links;
  the live Story Map now states each locked district's exact remaining
  prerequisite instead of repeating its absolute threshold; unknown catalog
  state stays unknown, instrument tokens share the cupboard's id mapping, and
  Concept Map mission links cannot bypass the same district gate
- **Codex learning progress** — replaced age-derived catalogue levels with a
  required Rust-owned authored band on all 108 reactions (20 starter, 44
  intermediate, 44 advanced), enforced conservative prerequisite ordering,
  and removed invented Codex safety classifications
- **ANIM-6 (standing half)** — projected the stored charcoal/dye adsorption
  split into the *persistent* scene, so held and still-dissolved masses,
  equilibrium loading and an accessible readout survive between events rather
  than only at the instant of the `adsorbed` verdict; the capacity gauge is
  schematic and makes no claim about rate, pores or surface coverage
- **ANIM-5** — made gas-production bubble cadence follow the engine's molar
  rate and foam collapse reach half height on the engine's half-life, with
  readable/data-attribute evidence and reduced-motion coverage
- **KIDS GUI reachability / tranche 1** — replaced safety-derived guided
  levels with authored learning-progress bands, made mixed lesson/Codex
  completion route-accurate, and put localized actionable safety guidance for
  K03, K19, K35, K41 and K54 on the unified cards before launch
- **Planning reconciliation** — aligned the roadmaps with shipped reality:
  closed GUI-001, GUI-004 and GUI-017 with source-backed evidence, recorded
  BRD-042's terminal no-go, removed the retired catalogue fixture claim, and
  kept GUI-003 honestly open for numeric/browser goldens
- **ANIM-4** — put corrosion extent on the standing scene and existing vessel:
  a labelled “metal in oxide” fraction and restrained schematic marker follow
  the core's current oxide bookkeeping without claiming rate, history,
  thickness or surface coverage
- **BRD-032 / learning slice** — made the liquid-nitrogen/ethanol phase-change
  model an Energy Yard investigation, with source-backed cryogen/asphyxiant
  handling warnings, last-tier Story stock and mission-only loan access
- **ANIM-2** — matter and pressure: precipitate count from moles, grain size from molar volume, piston height from V=nRT/P (PR 2 of GUI-099, #454)
- **BRD-023** — promoted the bounded thermoplastic/thermoset heat comparison into the unified catalogue with a runnable script and complete German learner copy
- **BRD-032** — promoted methyl-orange adsorption on activated charcoal into the unified catalogue with a runnable filtration script and explicit parameter/safety boundaries

**Engine**

- **#452** — nothing is heated above its heat source: `apparatus::HeatSource`
  gained a name, a ceiling and provenance (burner 1500 °C, candle 1400 °C,
  hotplate 550 °C), so `heat v1 40kJ` on chalk stopped reading 4913 °C and
  teaching that chalk on a burner makes carbon monoxide. Two findings from the
  same CI transcript sweep land with it: ice was being chilled at liquid
  water's heat capacity, and the particle count behind sugar water's
  colligative shift was zero
- **#456** — the room the bench stands in: a new `ambient` clock member, last
  in `standard_clocks()`, cools every vessel toward 298.15 K by Newton's law
  with `h = 7.0 W/(m²·K)` **computed** from Bahrami's ENSC 388 natural-convection
  correlation rather than guessed — so open dry ice sublimes, an ignited beaker
  stops sitting at 2496 °C for the session, and a heated vessel cools
- **#457** — four things the bench said that were not true: an inverted
  displacement verdict that told the more reactive metal it sat above the less
  reactive one, warnings about reagents that were not in the beaker, a pale
  green solution called colourless, and a conductivity sixty percent too high
- **#459** — a flame's plume is re-settled at a stated exhaust temperature
  before it is vented, on the same solver and the same conserved element
  budget, so a burning beaker gives up carbon dioxide and water instead of the
  dissociation products it really had at 2769 K
- **#460** — a dry burn is not a precipitate (`Event::Precipitated.dry`,
  `serde(default)` and combustion-only, so older logs read exactly as before)
  and 39 µmol is not zero (`si_amount` in the inventory table)
- **#462** — six quantities the animation audit named went onto the wire:
  `boiling_point_k` / `melting_point_k`, `headspace_volume_l` /
  `headspace_moles`, `StateChanged.kind` / `.moles`, and the electrolysis
  anode/cathode species and moles — each replacing a client-side
  reconstruction that is kept underneath for older logs
- **#483** — six defects the second CI transcript sweep (18 experiments) found
  in the telling rather than the physics: the heat split reported as an
  enthalpy difference, an equilibrium temperature from the last pass with
  chemistry rather than where the vessel ends, duplicate phase-change lines
  over a wait's sub-steps, a doubled burst hazard, µmol inventory rows printed
  as 0.0000, and a solid "at the bottom" for 1e-12 mol
- **#488** — an open vessel's air may carry heat away, never pay for
  chemistry: `gibbs::OpenAtmosphere` admits only the air that is still gas and
  only the downward half of its sensible change, so a 17.9 kJ calcination
  stops being ~10 kJ subsidised by a room no burner ever paid for
- **#489** — the lemon-cell power guard asserted on `" W"`, which is a test
  against a letter and not against watts; the lesson's own word "Whichever"
  tripped it. `states_watts` matches the unit shape instead, hand-rolled
  rather than pulling in `regex` for four characters of lookbehind

**Web**

- **GUI-099 ANIM-1 (#450)** — `docs/ANIMATION-AUDIT.md`, the walk: every event
  kind that changes a vessel's visible state, 73 rows scored **32 done, 18
  partial, 23 missing** — plus the tranche it names first, chiefly `steaming`
  moving off a hard-coded `temperature_k >= 368` and onto `state_changed.at`,
  the plateau the solver actually held the vessel at
- **GUI-099 ANIM-3 (#458)** — the three events that produced no picture at
  all: emulsion (droplet count from `dispersed_fraction`, size from
  `dispersed_volume_l` shared between them, drift-back on the engine's
  coalescence half-life), fermentation over its own seconds, and the
  spectrophotometer beam; electrolysis redrawn on charge, which is the honest
  driver
- **GUI-099 ANIM-5 (#490)** — five rows whose driving number the wire already
  carried: `gas_absorbed` (the mirror of `gas_evolved`, on the same log ramp),
  `headspace_partitioned`, `headspace_equilibrated`, `supersaturated` and
  `corroded_fraction`
- **GUI-099 ANIM-6 (#492)** — six more: `reacted` (the commonest event the
  bench emits and it drew nothing — extent ring on the moles, tempo on
  moles ÷ seconds), `reaction_heat_released` on the same ramp as
  `heat_of_mixing`, `neutralised`, `bubble_ride`, `adsorbed`, `thickened`
- **GUI-099 ANIM-7 (#493)** — the last six `missing` rows: `flame_starved`
  (no flame at all when `burned` is zero), `below_autoignition`,
  `nuclide_spiked`, `partitioned`, `osmosis_changed`, `thermal_equilibrium`
- **GUI-099 ANIM-8 (#494)** — the constants six rows were still drawn from:
  `plated`, `consumed`, `ground`, `vessel_swept`, `enzyme_hydrolysed`,
  `decayed`
- **GUI-099 ANIM-9 (#495)** — the last three the audit called partial —
  `gel_formed`'s sol→gel step, `mixed` putting all three temperatures on one
  warmth ramp, `hydrated`/`dehydrated` — taking the audit to **73 done, 0
  partial, 0 missing**, each row carrying a `data-*` attribute naming the
  quantity that drives it
- **#451** — a script runs step by step when the learner wants it to: a second
  pacer in `catalogRunner.ts` that submits one line, reports what it wrote into
  the feed, and waits for a `next` / `rest` / `stop` verdict; its presence is
  the mode, so an automatic run passes nothing
- **#453** — the activity kits went behind an `(i)` like the reagents, with the
  pattern extracted into shared `InfoToggle.svelte` / `InfoPanel.svelte`
  components rather than copied into a second one that drifts
- **#461** — the flame under the vessel is named, so a candle stays a candle:
  every heater in the cabinet emitted a bare `heat` and therefore silently
  claimed a 1500 °C burner; the hotplate was borrowing 950 °C it does not have
- **GUI-101 (#466)** — one cupboard from one model: `equipmentCatalogue.ts`
  merges instruments, apparatus verbs, the six transfer verbs (which had no
  module and therefore no test) and the kits into one list keyed by the id
  space `equipmentAccess()` already answers about, with a kit an `aliasOf` the
  tool it skins and **no new path into the engine**
- **GUI-102 (#469)** — the second instrument surface deleted:
  `EquipmentCabinet.svelte` and `cabinetTab` go, and all five places that
  switched a tab in order to show equipment open the one cupboard
- **GUI-103 (#475)** — the owner's five cupboard decisions, in one PR: four
  recents plus the door, the dock keeps its three landmarks, kits become a
  header chip, five shelves, and both defects fixed
- **#464** — the journal and the shelf open on their content: two rows of
  chrome instead of seven, with the tooltip as state rather than `title=`
  (which reaches a mouse and nothing else)
- **#465** — the app shell enters the bench: the deployment boots into the
  laboratory last stood in rather than `WorldHome`, the `kero>` console moves
  behind a persisted toggle, and the register becomes a `<select>` in place of
  a three-button radiogroup that hid two of the three under 760 px
- **#468** — one catalogue surface, no tier: `catalogEntry.ts` maps both
  corpora into one view model and *derives* what only one side carried,
  because a filter half the library cannot answer is the tier split wearing a
  filter's clothes
- **#471** — a learner is addressed by level, never by age: the three
  remaining age surfaces (catalogue card, explorer filter, explorer bands)
  lose their year labels; the corpus's `age_band` identifier stays, because
  curriculum placements really are stated in school years
- **#472** — the logbook is the log again: #464's header rendered entries
  carrying a `status` as icons *and* filtered them out of the list, so a
  restored session's two entries showed as zero
- **#473** — one telling of a reading, and one you can read: `summarizeResult`
  returns `null` when the winning event is a plain reading carrying nothing
  computed beside it, so a thermometer's number is not printed three times
- **#474** — the apparatus and the pour belong on the stage: every apparatus
  part now carries `at`, its position in the vessel's own `0 0 100 140`
  viewBox, so the naming sits on the picture instead of in a 12 rem column
  beside it
- **#486** — CI's `presentation-authority` job named **13** vitest files by
  hand while `web/app` held **93**; the job now runs the whole suite, after a
  deliberate diagnostic commit that widened it without touching a test
- **#487** — `MissionControl.svelte` deleted: 13 KB and 23 translated strings
  that nothing has ever mounted, with its thirteen locale keys removed from
  both `de.json` and `_template.json` so bundle parity is unchanged
- **#491** — one sentence per step, as data: `data/steps/step-prose-v1.json`
  keyed by the codex entry whose script it paces, merged by
  `tools/step-prose.py` into the `{ say, say_de }` sibling shape the codex and
  guided exports already use, so a guided card inherits the sentences of the
  script it resolves to

**i18n**

- **#470** — a learner types the grammar in their own language: an alias layer
  read at parse time and rewritten away before anything is stored, so a session
  typed in German replays byte-identically on a bench that has never heard of
  German. `a_canonical_line_is_never_rewritten` walks the whole verb inventory
  in every shipped language; adding French is one `fr.toml` and no code

**Docs**

- **GUI-100 (#463)** — `docs/INSTRUMENTS-ONE-SURFACE.md`: what each of the
  three instrument surfaces lists, how it is opened, what it emits into the
  engine grammar; the duplication measured (all 12 instruments listed twice,
  `chromatograph` three times, the kits a fourth vocabulary); the target and
  the three-PR migration
- **#467** — `HISTORY.md` created, and finished work moved out of the eight
  planning files into it: `PLAN.md` 2912 → 2143 lines, `ROADMAP-GUI.md`
  2294 → 1454, `BREADTH.md` 2755 → 825, so reading a planning file to find
  what is left no longer means reading past most of what is done

### Lessons

- a visual counts only when its size, count, colour, tempo or position is a function of an engine-computed quantity; a picture of the verb drawn at a constant does not.
- a suite that cannot fail is indistinguishable from one that passes: CI named 13 of 93 vitest files by hand, and the other 80 were written, reviewed and merged while nothing ever executed them.
- a guard that matches a letter rather than a unit can only be satisfied by rewording prose it has no business constraining, which teaches everyone to route around it instead of taking it seriously.
- a heat source has a temperature of its own; dividing a dose by a heat capacity and writing the answer on the thermometer will heat chalk to 4913 °C and then teach, correctly for 5186 K, that it makes carbon monoxide.
- a combustion plume vented frozen at flame temperature claims the room still holds its dissociation products; re-settle the gas at a stated exhaust temperature before it leaves.
- the ANIM series was numbered twice on 2026-09-06 — once for the standing/persistent scene tranche (#478, #484, #498) and once for the event-visual tranche (#450, #454, #458, #490–#495). Slice numbers are never reused, so the collision is left on record; the PR number is what disambiguates them.

## 2026-09-05

**BRD**

- **BRD-012** — S02 landed P0 school salts plus the gated toxic barium pair
- **BRD-012** — S03 landed the food-chemistry identity tranche (glucose, fructose, malic/citric acid, cellulose)
- **BRD-012** — S04 landed six species (fuel-gas alkanes, helium, naphthalene, H2S) reaching the CEA equilibrium route
- **BRD-012** — S05 landed uranium as a decay-heat species, flipping th-122 to computed
- **BRD-014** — S02 landed 13 materials including mayonnaise, hand sanitiser, petrol and sugar water
- **BRD-014** — S03 landed the biology tranche including chlorophyll and nylon 6,6 species
- **BRD-014** — S04 landed dry-solid electrical resistivity for seven pure metals
- **BRD-014** — S06 landed diesel surrogate species flipping th-048 via a curated autoignition comparison
- **BRD-014** — S06 landed insulator resistivity for nine glass/ceramic/silicon materials, flipping mat-053 to computed (PR #413)
- **BRD-014** — S07 landed alkaline-battery and battery-terminal-corrosion materials, flipping mat-058/mat-071 to computed
- **BRD-014** — UV attenuation model landed, flipping bio-111 to computed after S05 first assessed the row as unclosable
- **BRD-014** — corrosion barrier checkpoint stopped stainless/galvanized/painted steel recipes rusting like bare iron, closing mat-014
- **BRD-020** — phase 3 landed FamilyRouter wired after CuratedEquilibrator with an esterification/hydrolysis pack v1 (#395)
- **BRD-023** — S01 landed PolymerHeatResponse distinguishing thermoplastic softening from thermoset charring, flipping mat-025
- **BRD-023** — alcohol-oxidation reaction added to ORG_REACTIONS, unblocking bio-064 at the parser (#412)
- **BRD-023** — galvanic-couple corrosion shipped, flipping mat-099 and five other rows to computed
- **BRD-023** — peroxide-melanin kinetic rate law shipped, closing bio-112 as curated on an editorial timescale
- **BRD-031** — identity-seam checkpoint closed: nine fluids keyed by Standard InChIKey with per-parameter provenance lint
- **BRD-031** — open-licence search found seven CC BY 4.0 PC-SAFT candidate papers but none promoted; liquid density stays unsourceable
- **BRD-032** — Langmuir adsorption isotherm shipped for methyl orange on charcoal, closing bio-103 via a new adsorbed ledger
- **BRD-032** — dry-ice species and sublimation enthalpy route shipped, closing th-026
- **BRD-032** — liquid-nitrogen cryogen route shipped coupling freeze/boil energy transfer, closing th-123
- **BRD-032** — pressure-dependent boiling routed through the BRD-031 pack by InChIKey, closing th-019/th-020
- **BRD-041** — packs wired into the engine via the slow clock, with an integrator Jacobian-probe and depletion-gate fix (PR #404)
- **BRD-041** — three project-original combustion mechanisms authored from primary literature shipped as CC BY 4.0 (PR #393, PR #399)
- **BRD-050** — bounded biochemical route shipped: pH window, irreversible denaturation, food-carried enzyme role, three fermentations
- **BRD-052** — respiration equation added to ORG_REACTIONS as an unapplied combustion-enthalpy quote, not a metabolic model
- **BRD-052** — vocabulary-only tranche gave ten biology rows their words; only bio-051 and bio-085 gained real mechanisms
- **BRD-060** — S01 landed silicon/doped_silicon resistivity objects, flipping mat-066 to computed without a doping model

**KID**

- **KID-5** — galvanic coupling extension (BRD-023): lower-E metal corrodes for both, zinc-corrosion companion entry, barrier table for passive/paint films (crates/kerotakis-core/src/corrosion.rs)

**Engine**

- **#436** — ammonia reaches the litmus, and a burst seal is an answer: new
  `kerotakis_core::volatility` moves a dissolved species with a reviewed Henry
  coefficient (`properties::HENRY_COEFFICIENTS`, Sander 2015) to its
  equilibrium share of an owned headspace in either direction, **booking no
  heat on purpose** — the amount is robust to the representation, the heat is
  not — and `Event::Burst` joins the classifier's answering list. aq-036 and
  aq-062 leave `missing`
- **#437** — a fizz is not a fire: `Bench::step_with`'s ignite arm read
  "something was consumed or a gas came off" as ignition, so a beaker of
  vinegar and baking soda caught fire on every step, kept the spark's 1200 K,
  boiled, and logged 388 °C. Only a combustion engine's
  `ThermalEquilibrium { reaction_energy_j: Some(>0) }` counts now; the
  acid-base products are kept and only the flame is undone
- **#446** — milk gets its mineral buffer, and lactate gets a key: `whole_milk`
  stops being `[water 0.87] + 0.13 unresolved` and carries six bare ions per
  100 g, so a vessel of it has solutes for `partition` to find and
  `measure v1 ph` reads something — the half that makes the aqueous lane's
  lactate number defensible
- **#447** — sealed mass across the gas/solution crossing: two full-stack tests
  in `crates/kerotakis-phreeqc/tests/sealed_mass.rs` separated the candidates
  (the crossing alone, then the sealed volcano weighed against what went in),
  and the fix landed on the same branch once the inventory said where the mass
  went

**Web**

- **#438** — the shelf carries identity and the two states that change what a
  tap will *do* (a mission loan, an empty bottle); everything descriptive moved
  behind a small `(i)` opening one `<dl>` at a time. One filter row, and an
  honest instrument tally
- **#439** — the concept map leads somewhere: `conceptLinks.ts` joins one
  concept to every activity affiliated with it through three relations, each
  named for exactly what it can defend — `teaches`, `evidence` and
  `materials` — built from cross-references that already exist rather than a
  new table someone has to maintain
- **#440** — guided experiments run on the visible bench, in one catalogue:
  `catalogRunner.ts` walks a script one `submit()` per line at a
  caller-controlled pace, and the full-screen scrim that hid the bench for the
  whole run is gone. The run was never fake; two presentation faults hid it
- **#442** — the learner chooses what to balance, and the drill says why:
  `balancingCandidates` replaces the flat pool with three tiers — the bench,
  the active mission, then the rest of the catalogue — and refuses a partial
  kit overlap. The defect was the silence, not the selection
- **#443** — six bench-chrome defects, each a control that said one thing and
  did another: `clear()` reaches registered bench extras through
  `session.registerBenchExtra`, and `session.clearable` answers the real
  question rather than gating on an empty command log
- **#444** — the whole district opens, and a mission can be abandoned: three of
  Discovery Hall's seven missions were counted in the header and never drawn,
  so the board honestly said "0 of 7" beside a case on which they could not be
  opened; they are listed beneath the case and deliberately not promoted into
  it, whose evidence bar stays three leads

**i18n**

- **#441** — English fragments closed inside German sentences, at the source:
  26 arms of `render.rs` wrote the catalogue's **English** name via
  `species::lookup(id).map(|d| d.name)` and about half then forgot the
  `locale.lookup` beside them, so the fallback was per term and no gate saw
  it. The two lines are now one `species_name(locale, id)`

### Lessons

- a condensed-gas phase such as dry ice or liquid nitrogen must never be matched to a database mineral phase by formula alone, since its stability is a temperature threshold, not a solubility product.
- a curated reaction and a kinetic rate law answer different question shapes; a process that takes minutes needs a rate law, because a curated reaction would fire and complete on the same step the reagent is added.
- a strong base in the aqueous tail must be read from measured free_hydroxide/free_proton, not solute_charge, which conflates bicarbonate alkalinity with free base.
- BRD-041's 25-prompt acceptance floor was not met as counted: the three rows that moved closed through a registry-identity fix reaching CEA equilibrium, not through the reviewed reduced mechanism the criterion actually asks for.
- milk's diffusible mineral buffer now characterises a beaker of milk near pH 6.7, but casein stays unresolved so a computed yoghurt pH is only a lower bound, not a prediction.
- BRD-014.S06 was independently claimed the same day by two unrelated shipped tranches (insulator resistivity and diesel identity); slice numbers are never reused, so the collision is left on record for a reviewer to reconcile.
- a fragment composed in Rust or in a Svelte expression and then dropped into a translated template is a leak no amount of catalogue work can reach, and no locale gate reports it.
- the PHREEQC GAS_PHASE block had no temperature, so a sealed vessel's headspace was solved at the database default while the rest of the bench had moved.
- something being consumed, or a gas coming off, is not evidence of fire: a beaker that fizzes on every step is read as burning unless ignition is tied to a combustion engine's own reaction energy.
- a heat term whose magnitude is robust and whose sign is not should be left unbooked and said so; a 35 kJ/mol desorption enthalpy priced against a portion carrying the mass of the solute alone would cool a jar by hundreds of kelvin.

## 2026-09-04

- **BRD-001** — missing corpus rows fell from 145 to 82 of 500 with protein species identified as the largest single blocker
- **KID-11** — foam observable generalized from one hardcoded reaction id to any gas-evolving reaction with a declared surfactant
- **KID-19b** — float/sink observable lands: a solid of known density floats or settles against its liquid and look says which (lessons/float-or-sink.lab)
- twenty-six materials landed (twelve inert solids, fourteen foods/fibres), moving 63 corpus rows out of missing with no expectation-mismatch drift

### Lessons

- counting how many corpus rows mention a substance overstates the payoff of adding it; a row can die on a different substance further down its own script.
- adding a named species can make a row pass without making it answerable, turning a passing test into a lie the day its second condition still is not modelled.
- a recipe's declined-in-writing refusal is only as durable as the next editor remembering it; add an automated check that the refusal still holds.
- a bare-word alias policy already granted in one locale was denied in another for the same registry items, serving one language's learners worse for no chemistry reason.
- a verdict classifier that checks for a bystander event before checking the main result can score a chemically more accurate answer as worse than a less accurate one.
- a corpus prompt's declared parse-boundary can go stale the moment the missing species ships; a lint that re-checks the declaration catches it before anyone notices.
- a finding fixed by several separate follow-up tasks over days still needs someone to re-read and close the original row, or it sits marked wrong long after the bench answers it.
- listing a deliberately out-of-scope experiment as partial instead of declined reads as a promise nobody intends to keep and costs the next planner real time.
- a database-phase-matching function keys phases to registry solids by composition, so a message naming a phase in the database but not the registry means one species entry, not a routing project.
- a symmetric matching rule silently asserted a claim that has no direction, reporting a salt as smelling of the acid it comes from until a per-substance concentration floor replaced the fallback.
- when no vendored database defines a solid phase at all, the correct deliverable is a refusal stating the concentration and the missing phase by name, not a workaround.
- the same solubility-and-cooling mechanism gives two different real answers for two different substances, and the interesting content was in running it on a second substance for contrast.
- a verdict recorded once and never re-run drifts from true-when-written to false-while-trusted; three of twelve spot-checked rows had already changed underneath their verdict.
- a prompt that claims to distinguish N things must be checked to actually produce N different answers; only six of fifty-five comparison questions scripted both conditions.
- a material property field read by exactly one caller in the whole codebase left six carefully sourced densities silently floating and sinking nothing until the mechanism was checked, not assumed.
- cargo test's fail-fast is per test binary, so a partially-green run means nothing failed before the first failure, not that everything else passed.
- a more accurate chemistry addition can cascade through an unrelated branch: precipitating a basic sulfate lowered pH past a threshold that flipped a bystander-metal comparison off the intended answer.

## 2026-09-03

- **KID-7** — temperature-dependent solubility and Event::Supersaturated land; sucrose is the first solute with a second reviewed solubility point (lessons/rock-candy.lab)
- **KID-12** — combustion module lands for paraffin/cellulose/sucrose with a limiting-oxygen-fraction model
- **KID-13** — oobleck and dancing-raisins land as bounded physical-mixture observables (lessons/dancing-raisins.lab)
- **KID-14** — slime lands as a calibrated dose response (PVA plus borax), closing the last unrunnable script in the first thirty
- **KID-19a** — measure v1 density / hydrometer lands, reading solution density with solute volume included
- **KID-20** — apple-juice and chalcanthite recipe data errors fixed; drink-recipe acid lint added (material_recipe.rs)
- **KID-21** — three ordering-trap refusals (grind/filter/cell) gained remedy text

### Lessons

- a curated reaction sitting ahead of the aqueous solver only fires if its reactant is still spelled the way the curated equation expects, so pouring reagents in the more common order silently killed it.

## 2026-09-02

**KID**

- **KID-1** — shelf reachable from terminal: normalize_material_name treats underscore/dash/space as one separator, kero materials and kero find added
- **KID-2** — curdling dose reads total acid inventory across a Bronsted pair instead of one species key (crates/kerotakis-core/tests/milk_curdling.rs)
- **KID-3** — hazard screen slice 1 landed: components arriving from one MaterialRecipe are no longer screened against each other
- **KID-5** — rusting landed as curated kinetic reaction iron-corrosion, four-arm EXP-34 comparison passes (lessons/rusting.lab)
- **KID-6** — boiling plateau lands: latent heat paid at the boiling point before the Gibbs minimiser sees the vessel
- **KID-8** — PigmentLadder generalizes the two-form Indicator to n-form chromophores; red cabbage lands as a four-form pH ladder (lessons/cabbage-rainbow.lab)
- **KID-9** — paper chromatography Rf mode lands, sharing one partition coefficient with the existing column mode (lessons/ink-chromatography.lab)
- **KID-17** — help regrouped to name all 31 verbs in script::VERBS; kero lessons lists 37 shipped lessons

**WORLD**

- **WORLD-003** — ship runtime catalog contract; hosts answer availability from engine, never serialize it
- **WORLD-004** — ship mission schema v2; all 35 shipped v1 quests parse unchanged
- **WORLD-005** — ship objective evaluator; evaluate_claim is the single source both status and completion read
- **WORLD-006** — ship transactional mission outcomes with absolute change sets, safe retry after failed write
- **WORLD-007** — ship localized-content lint over content tables, not just t() call sites
- **WORLD-008** — encode contaminated-sample vertical slice as 3 concurrent v2 quests with byte-pinned migration

**BRD**

- **BRD-020** — phase 2 landed a conservation ledger that refuses any template application not balancing atoms and charge

**EXP**

- **EXP-44** — excess-enthalpy function generalized from water-anchored to any verified organic binary pair (kerotakis-core/tests/heat_of_mixing.rs)

### Lessons

- a model's restriction to one solvent pairing was an accident of the first verified pair, not a claim about the chemistry, once the underlying math was checked to already be pair-agnostic.
- thirteen of thirty children's-experiment scripts failed on a species name already present in the registry, so the gap was reach into working chemistry, not the chemistry itself.
- a corpus run by a stranger finds shipped claims that do not reproduce precisely because the author's own corpus never drives the closed path.
- an alias nobody could type was recorded as a missing engine capability and filed against the task that had already built it, so an unreachable name lies to the coverage report as well as blocking a learner.
- A TOML authoring trap: root keys must precede the first [[claims]] table or they silently become part of that claim, because serde's flatten and deny_unknown_fields cannot combine to catch it.
- Mission-outcome change sets must be absolute next-state values rather than deltas, so replaying a commit after a failed write is indistinguishable from making it once, and a remembered failed write merges safely into the next commit.
- A drift test pinning the runtime catalog's verb tiers against the parser's own verb table caught two verbs (remove, stock) that nothing had tiered, showing cross-module consistency needs an explicit two-way test, not just one-way coverage.
- A translation-coverage gate that scans source for literal t("..") call sites cannot catch content reached only as a variable (mission text, labels, award names); it must walk the content tables themselves and check interpolation parity, with a ratchet baseline for existing untranslated debt.
- Routing both live status display and quest completion through one evaluate_claim function keeps them from ever disagreeing, and returning stable unmet-reason tags with parameters (never prose) lets clients localize without inventing the underlying arithmetic.

## 2026-09-01

- **EXP-30** — MIX-path parity closed: oxidation-state pin, candidate-list derivation and SELECTED_OUTPUT ordering fixed so mixed solves complete in one engine call (mix.rs::mix_solves_in_one_engine_call_without_falling_back)
- **WORLD-001a** — land pure AppSave v1 codec with deterministic encode/decode and legacy migration (commit 710aeaad; run 33479564633)
- **WORLD-001b** — land atomic last-known-good repository over injectable KeyValueStorage (commit 9a585d76; run 33481140466)
- **WORLD-001c** — integrate repository at session boundary with one-way Story-to-Sandbox copy (commit 24b9ddf9; run 33482173371)
- **WORLD-001** — ship versioned AppSave envelope with independent Story/Sandbox namespaces (commits 710aeaad/9a585d76/24b9ddf9)
- **WORLD-002** — prove Story/Sandbox mode isolation and equal-input equal-chemistry conformance (commit ecccf36b; run 33485348208 (#301/#302))

### Lessons

- a failed MIX solve was silently treated as advisory and re-solved via the direct path, masking three real engine bugs behind chemistry that looked right.

## 2026-08-31

- **BRD-031** — S01 rights audit closed a runtime-promotion no-go for six-fluid PC-SAFT parameters (provenance/brd-031-pilot-source-audit.md)
- **BRD-031** — fail-closed fluid contract and current-solver domain safety merged (PR #274, PR #279)
- **BRD-080** — 3Dmol.js 2.5.5 provisionally selected over Mol* under the smaller-adequate rule (168,749 vs 1,968,375 gzip bytes)
- **EXP-44** — acetone-chloroform re-audited against the engine: chloroform is not a species and UNIFAC main group 11 is absent
- **EXP-48** — water surface tension from IAPWS R1-76 and Jurin's-law capillary rise computed and pinned against reference points (kero properties water-surface-tension)
- **GPU-6a** — bench-owned injectable metrics registry, 32-session cap evicting diagnostics never presentation
- **GPU-6b** — probe contract hardening: the evaluator validates the raw v1 artifact instead of trusting its summaries
- **GPU-6c** — `tools/test-gpu-release-tools.sh` as the single local, preflight and CI entrypoint
- **GPU-6d** — end-to-end evidence manifest joining app metrics, paired probes, asset reports and provenance hashes

### Lessons

- feos ships no parameters directory and its own repository parameters tree carries no licence statement at all, so silence there must not be read as clearance.
- a computed quantity's valid range is bounded by its narrowest input's own validity, not its own wider range.
- no CI run, simulator or unavailable adapter may be turned into physical evidence; unavailable/headless evidence is valid but cannot pass.

## 2026-08-30

**BRD**

- **BRD-013** — USDA adapter shipped over 15 pinned Foundation Foods records; salt/oil/butter flagged as proximate conflicts
- **BRD-030** — feos spike closed go (scoped): adds liquid density/critical points/gases the existing thermo stack cannot compute (brd030/feos-spike)
- **BRD-070** — scene/chemistry authority contract shipped typed proposals, replay seeds and chemistry-owned break/spill events
- **BRD-073** — spill/tipping/breakage operator semantics shipped with conservation across every failure path
- **BRD-077** — progressive periodic table shipped: generated coverage report, lab/full toggle, capability levels, accessibility
- **BRD-093** — closed no-go for a universal thermochemical engine; portable-dependency-lint enforces native-only packages
- **BRD-094** — closed no-go for Taichi/NanoVDB GPU backend adoption; frontend WebGPU spike scoped to a named ignite-flame visual

**GPU**

- **GPU-1** — WebGPU lifecycle and fail-closed fallback: structural provider, adapter and device acquisition
- **GPU-2** — dynamic environment policy honouring reduced motion and document visibility, idempotent disposal
- **GPU-3** — ignition flame uniforms mapped only from a live authoritative `ignite` effect, never from temperature
- **GPU-4a** — shader ABI and fail-closed renderer core: analytic flame shader and canonical buffer writer
- **GPU-4b** — browser compiler and bounded canvas host under one policy-owned lifecycle
- **GPU-5a** — authoritative vessel integration; +14.7 kB minified / +5.7 kB gzip over GPU-4b

**GUI**

- **GUI-090** — reactant chips, concept and safety notes, and the lv3 drop rule
- **GUI-091** — reaction-class badge and before/after temperature with a delta chip, both confidence-encoded
- **GUI-095** — `balance` as a protocol command returning coefficients and the composition matrix they null
- **GUI-097** — one shareable result card exported as deterministic dependency-free SVG or 2x PNG

**CAP**

- **CAP-9** — shipped kero fit, bounded golden-section parameter fit recovering rate constant within 3%
- **CAP-12** — extended titrate endpoint grammar to pe and colour-persists via EXP-39
- **CAP-13** — fixed chematic molfile bridge via 0D structure route, closing stereo/isotope identity gap (Opus)

**I18N**

- **I18N-2** — map-screen vocabulary closed; `tools/i18n-slug-lint.py` in preflight, 308 slugs answered
- **I18N-3** — engine vocabulary gate derives all 267 substitutable terms from registry, colours, hazards and lessons

**EXP**

- **EXP-39** — titrate verb gained potentiometric and self-indicating-colour endpoints beside the existing pH default

### Lessons

- the Salva prototype passed every functional and determinism gate but was rejected on dependency hygiene (an archived RUSTSEC-flagged crate, MPL-2.0 code) and a missed 30fps budget.
- chematic's V2000 molfile writer cannot express stereochemistry or isotopes at any version, so the fix bypassed molfiles via InChI's own 0D structure API.
- the engine already knows how to withhold an undetermined potential, but a single-redox-couple flask swept of air returned a flat republished input value instead of withholding it.
- an open flask's atmospheric oxygen couple buffers pe near a constant value regardless of titration progress, so a naive pe-target claim is satisfied on the first drop.
- no shipped PHREEQC database speciates oxalate, so classic permanganate-oxalate standardisation must ride curated reaction rows rather than the coupled solver.
- a numeric verb slot must reject non-finite values outright, since 1e999 parses to infinity which serde_json cannot serialize.
- "absent rather than guessed" has to be enforced, not intended: most of what a bench does is not a reaction, so stirring gets no class badge at all.
- a test caught that the `unknown` classification branch was unreachable, so the strictness existed only in the comment.
- a heat of mixing is `modeled`, not `computed`; a fitted UNIFAC hE and a solver result are different claims and must look different.
- marking a balancing exercise against the solver's coefficients would fail a correct multiple; mark arithmetic over the learner's own vector instead.
- `t()` falling back to its argument means an English node inside a German map fails nothing, which is why a slug lint had to derive its key set from the fields components actually read.
- a translation key for a retired concept is an error, not a spare: two German strings still asserted that stirring changes nothing after the engine learned that it does.
- the equation must be taken from anywhere in the accepted command, not from the one event that won the priority list — a curated precipitation showed none because `reaction_occurred` carries the equation and `precipitated` wins.

## 2026-08-29

- **BRD-002** — stockroom StockLedger shipped finite bottles with proportional transfer proven already correct
- **BRD-003** — gate closed with units normalization for 201 spellings, a fuzz target and lint_promotion
- **BRD-010** — PubChem adapter shipped a 100-record fixture with InChI agreement on both independent identity routes (brd010/pubchem-adapter)
- **BRD-011** — ChEBI adapter shipped release 253 pinned, reporting tautomer/protonation families rather than merging them
- **BRD-040** — Cantera audit fixed reaction-order/activation-energy parser bugs and found no mechanism carries a redistribution grant (brd040/cantera-audit)
- **BRD-040** — audit found no BRD-041 need requires the Cantera C-API, parking BRD-042 as a no-go
- **EXP-30** — seven sealed-unknown salt quest specs authored, six single unknowns plus a two-unknown capstone, no engine change needed (quests/two-white-jars.toml)
- seven quests upgraded from event-only to value claims; two new sealed-unknown quests authored (weak-acid pH, metal molar mass)
- **GUI-096** — toolbox relations carry purpose, validity and source on both bindings, English and German

### Lessons

- PubChem supplies identity only, never a promotable experimental physical property, because its licensed structured values and its CC-clean sources never coincide on one field.
- Cantera's shipped combustion mechanisms (GRI-Mech 3.0, Ó Conaire, Boivin, syngas sets, FFCM-1, San Diego) carry no redistribution grant despite an earlier PLAN.md claim they were BSD-3.
- flame temperature is intensive while combustion energy is extensive, so a temperature value-claim must read the flame itself rather than assume a calorimetric delta-T into water.
- a validity range shown only after the number has already let the mistake happen; the drawer must state purpose, validity and source first.

## 2026-08-28

- **BRD-003** — quarantine framework foundation shipped snapshot manifests, per-field provenance and conflict reports
- **BRD-003** — offline quarantine-review binary shipped for snapshot verification and refresh diffs
- **GUI-062** — instruments drawn on the bench; freestanding stations user-positionable and collision checked
- **GUI-090** — structured result card projected from the accepted command's typed events, no second engine call

## 2026-08-27

**GUI**

- **GUI-033** — apparatus palette and instrument panel; chromatography column, magnifying inspection and Geiger slices
- **GUI-059** — fourteen apparatus slices: computed transfer colour, pour motion, filtration, still, separatory funnel, magnet, settling, centrifuge, stirring, gas tests, waft, piston, evaporation, dilution, gas sweep
- **GUI-074** — bench focus controls: cabinet and journal collapse to edge rails, persisted per mode
- **GUI-075** — unobstructed vessel controls moved off the vessel body
- **GUI-077** — explicit action target: the dock names its vessel and shows its live volume, temperature and materials
- **GUI-078** — phase-colour cabinet with icon and text still the primary encoding
- **GUI-079** — first-run callout anchored inside the work surface
- **GUI-080** — honest apparatus motion: configured tools stay still until the engine is actually running
- **GUI-083a** — freely positioned instrument stations, dragged or arrow-key nudged, stored per lab mode
- **GUI-083b** — legible apparatus targets: drag grip, focus treatment, dotted sample route

**BRD**

- **BRD-001** — coverage classifier shipped a five-way disposition report and checked-in 500-entry baseline (codex/brd-001-baseline)
- **BRD-002** — MaterialRecipe schema landed with versioned recipes, aliases, ranges and unresolved fractions
- **BRD-002** — runtime add operator resolves recipes through bulk density with an explicit unresolved-material ledger
- **BRD-074** — first elephant-toothpaste slice shipped gas-rate/foam/overflow observables driven by peroxide kinetics
- **BRD-074** — quantitative-catalysis checkpoint replaced boolean catalyst presence with KI/catalase/MnO2 dose-response kinetics

**Other**

- breadth-audit findings converted into versioned BRD-000 500-prompt regression corpus with an EXP-to-BRD prerequisite map

### Lessons

- read the source vessel BEFORE the engine replaces the scene: transfer, filtration and drain visuals need the computed pre-transfer colour and layers.
- an aggregate-liquid colour can visibly drain the wrong phase; use the engine's own bottom-first layers when they exist.

## 2026-08-26

- **GUI-076** — world/home shell: Research Campus home, Story and Sandbox scoped independently, non-destructive migration
- **GUI-079** — progression-aware catalog: access-policy slice, then finite-stock dispenses consumed only by accepted transactions
- **GUI-080** — first vertical slice "the contaminated sample": case board, engine-typed outcome contracts, thermal baseline
- **GUI-059** — typed-event mapper covers twelve effect families; every scale factor names its event field

## 2026-08-25

- **EXP-30** — hydroxide precipitation matrix computes for six cations plus AgCl/CO2 tests, needing four engine repairs for Fe2+'s green hydroxide (kerotakis-phreeqc/tests/qualitative.rs)
- **EXP-31** — gas-test verbs (pop/glowing-splint/limewater/damp-litmus) landed as curated headspace tests (branch kero1/exp31-gas-tests)
- 32 quest TOML files authored across 26 EXP tasks, all passing kero quest lint (quests/)
- **GUI-058** — liquid layers in Scene JSON: additive per-layer species, volume, colour and density stacking (#30)
- **GUI-061** — volume-true fills from per-kind capacity and a volume-to-height profile (#36, kero-basic)
- **GUI-063** — in-experiment visual shelves: lessons and codex entries present their kit as a rendered strip (#36, kero-basic)
- **GUI-064** — animation of running tasks on one clamped, cancellable, reduced-motion-honest scheduler (#35, #37, #45)
- **GUI-065** — fluid dynamics as the transport layer: Eulerian stable-fluids grid plus Lagrangian surface particles
- **GUI-065a/b/c** — MAC stable-fluids core with pinned Rayleigh-Taylor, ledger-exact splash handoff, true-glass wall masks
- **GUI-066** — engine-evaluated quests: observe/answer in the protocol, 17 quests exported, QuestBar and claim cards
- **GUI-067** — instant restore via snapshot-token autosave with triple fallback
- **DATA-010** — `load_pack` end to end: a hash-verified .pack adds species to shelf and chemistry at runtime
- **WEB-003** — inventory in `hello`; PROTOCOL gains its `load_pack` row
- **GUI-060** — superseded by GUI-065: the scripted plume was replaced by the fluid-dynamics transport layer

### Lessons

- an animation may only relax toward the solver's answer, never past it; settled concentrations must converge to the engine's own layer volumes and colours.

## 2026-08-24

**CAP**

- **CAP-2** — shipped kero study one-parameter sweep runner, rayon-parallel, byte-deterministic (Fable)
- **CAP-8** — added Monte Carlo sampling to kero study with seeded percentiles and chart band series (Fable)
- **CAP-10** — wired MIX operator with three-body adiabatic mixing and a hard-water softening lesson
- **CAP-13** — adopted official MIT InChI library with build-time identity totality check (Fable)
- **CAP-13** — grew InChI-verified species tranche from 23 to 65 (Opus)
- **CAP-20** — wired 1-D transport verb onto existing CellChain solver (Opus)
- **CAP-20** — wired extract/drain/chromatograph/react verbs onto existing ungrammared physics (Fable)
- **CAP-23** — added NonAqueousEquilibrator with curated solubility and metal-inertness verdicts (Fable)
- **CAP-23** — curated permanganate-ethanol oxidation reaction with MnO2 deposition (kero1)
- **CAP-23** — curated silver metathesis reactions gated on dissolved solvent fraction only (kero1)
- **CAP-23** — grew organic solubility table from 8 to 65 rows across four solvents (kero-basic)
- **CAP-24** — added EXP-43 iodide-peroxide and iodate-bisulfite clock-kinetics rate laws
- **CAP-24** — curated EXP-13 vitamin-C iodine decolorisation with titration endpoint persistence
- **CAP-24** — curated EXP-14 amylase starch hydrolysis with enzyme gating, catalyst not consumed
- **CAP-24** — curated EXP-2 NaHCO3 thermal decomposition with temperature-gated firing
- **CAP-25** — added smell/waft verb and sealed-glassware Burst overpressure event (Fable)

**GUI**

- **GUI-015** — undo/replay/timeline as one cursor over the replayed log, plus snapshot/restore protocol commands
- **GUI-020** — lesson player: lessons walk as guided steps
- **GUI-025** — the equation strip renders reactions as balanced equations
- **GUI-026** — pour and stir shipped as SVG interactions
- **GUI-027** — utilities drawer / toolbox shipped
- **GUI-028** — voice input: a microphone drives the command bar
- **GUI-053** — concept map draws the concept DAG layered by longest prerequisite chain, with a cycle guard
- **GUI-055** — curriculum browser: all / by concept / by curriculum doors over the codex export

**EXP**

- **EXP-43** — iodide-peroxide and iodate-bisulfite Landolt clock rate laws landed with four new registry species
- **EXP-44** — excess enthalpy of mixing computed from UNIFAC temperature dependence as a vessel state function; acetone-water allowlisted, ethanol-water withheld
- **EXP-49** — nuclide ledger wired to bench chemistry: curated teaching isotopes decay inside wait, Geiger counter reads total Bq (tests/nuclear.rs)
- **EXP-50** — SN1/SN2/E1/E2 selectivity rules landed: six curated rules over two substrates with condition-flip tests (branch kero1/exp50-mechanistic-selectivity)

**OPT**

- **OPT-3** — replaced anonymous cache 5-tuple with named Rc-wrapped struct, hoisted env-flag reads (87e4608, kero1)
- **OPT-5** — replaced per-iteration Vec-of-Vec allocation in CEA Newton loop with one flat matrix (Opus)
- **OPT-9** — measured wasm-JS boundary at 139 crossings post OPT-6/7 and decided against building a fix
- **OPT-11** — landed client half of one-worker web engine, attaching IPhreeqc in-process via shared bridge

### Lessons

- a study runner surfaced that titrate delivered pure titrant by volume instead of a standard solution, correcting titration-curve semantics.
- curated data checked against handbook values found permanganate's molar absorptivity curated at 1.8x the literature value.
- a registry key can pass an identity gate for the wrong reason, as Al's stored InChIKey matched an independently-wrong hydride computation.
- evaluating a mixing state function's derivative at the vessel's own changing temperature lets the path leak into the result; anchoring to a fixed reference temperature restores path-independence.
- nucleons conserve exactly across radioactive decay but elements do not, so alpha/beta/gamma departures and the mass defect must be stated as boundaries rather than silently balanced.
- corpus audits converged from sixteen new tasks down to zero across eight collections, confirming the bench's wet-chemistry scope is finite and coverable.
- decomposing solve_once was proven move-only by diffing a whitespace-normalized multiset of the hunks against signatures and forced borrow-shape changes only.
- measuring the wasm-JS boundary after call-count fixes landed showed solver compute (24 ms/call) dominates marshalling, so a faster boundary would fix nothing.
- CEA's Newton loop allocated a fresh Vec-of-Vec every iteration inside a 60-iteration outer bisection, up to 24000 allocations per solve, fixed by hoisting one flat matrix.

## 2026-08-23

**CAP**

- **CAP-1** — wired kerotakis-thermo into the bench via the distil operator with full UNIFAC bubble point
- **CAP-3** — defined chart JSON contract and shipped CLI/PWA SVG renderer plus kero diagram txy (Fable)
- **CAP-4** — computed Pourbaix pe-pH predominance diagrams for Fe and Cu with water-stability lines (Fable)
- **CAP-11** — expanded reactive-hazard safety matrix from 4 to 142 species with CI totality test
- **CAP-12** — added titrate and dilute as first-class verbs with an auto-stepped titration curve
- **CAP-14** — turned licence policy into cargo-deny CI lint with synthetic copyleft proof
- **CAP-15** — resourced Antoine constants to Stull 1947 and added methanol/propanone/acetic-acid data (8e7e461, kero-basic)
- **CAP-16** — added temperature-coupled gamma to dew-point and flash solvers (Fable)
- **CAP-17** — added Rayleigh batch distillation and N-stage column with energy coupling (Fable)
- **CAP-18** — grew UNIFAC table to 6 main groups/30 interactions, fixed OH-CH2CO parameter bug
- **CAP-19** — built Python-thermo differential oracle for UNIFAC gamma and bubble points (Fable)
- **CAP-21** — generated species registry at build time from JSON, species.rs 1563 to 179 lines (Fable)

**OPT**

- **OPT-1** — added criterion benches to core/phreeqc/cea crates and recorded baseline medians (9a88ba7, kero1)
- **OPT-2** — added workspace release profile, wasm-opt -Oz pass, moved shared deps to workspace deps (kero1)
- **OPT-4** — indexed species registry lookup with OnceLock HashMap, replacing linear scan
- **OPT-6** — decomposed 968-line solve_once into six named move-only phases plus SolveSetup struct (e51d870, kero1)
- **OPT-7** — cached redox bisection trials, warm-started bracket, added residual-tolerance break (Fable)
- **OPT-8** — unified two chemical-formula parsers behind stoich.rs after a full differential check (11fe338, Fable)

**LIC**

- **LIC-001** — resolve store-permission text scope between LICENSE and NOTICE, pinned by test
- **LIC-002** — resolve curated-data store distribution licence/grant structure

**Other**

- 10 types (molecule graphs through electrode states) have Rust types/tests, await grammar and data
- lab grammar covers 17 commands, 8 instruments, 50 event types across 7 chemistry domains

### Lessons

- exact rational arithmetic was needed for balancer families since integer solutions cannot pass through floating point without drift.
- differential oracles catch what self-consistency tests cannot, as a chempy comparison caught a UNIFAC combinatorial bug internal tests missed.
- declining to model something must be loud, so Pourbaix cells where the engine fails render as explicitly unknown rather than being interpolated over.
- caching redox bisection trials plus warm-starting the bracket cut engine calls per equilibration from 272 to 20 without moving any test result.
- a checkbox without its acceptance evidence in the marking commit is a claim not a status, and this file was restored twice after replacements silently re-bound task numbers.
- SymEngine differentiates the ODE right-hand side symbolically once, feeding CVODE's dense Jacobian slot directly with exact f64 entries (no finite-difference approximation), while a separate sparsity-pattern pass picks the KLU sparse solver for large mechanisms.

## 2026-08-22

- **LIC-004** — inventory 13 workspace crates, 234 deps, 3 vendored dirs; all pass cargo-deny
- **LIC-005** — kero provenance lint rejects missing/ambiguous records, stale checksums, oracle leakage
- **DATA-003** — compile deterministic postcard runtime pack, 586KB JSON to 116KB, hash cd14829b
- **DATA-004** — load pack behind registry API verifying KREG magic/version/SHA-256 hash
- **DATA-005** — implement property-resolution ladder returning rung/uncertainty/validity, never naked default
- **DATA-006** — import 3 Wikidata CC0 identity crosswalks end to end through full pipeline
- **DATA-007** — import 3 compatible PubChem fields, reject 1 incompatible annotation with reason
- **DATA-008** — generate build-time PHREEQC derived indexes for 4 embedded databases
- **DATA-009** — generate reachable CEA subset matching 34 of 75 registry species to NASA-9 polynomials

## 2026-08-21

**AQ**

- **AQ-004** — boundary-aware headspace energy, owned in the shared checkout without touching the kinetics modules (codex-AQ)
- **AQ-005** — typed finite-capacity HFO surface interfaces with strong/weak site ownership and ligand-exchange water ledgers (codex-AQ)
- **AQ-006** — pH-dependent HFO adsorption oracle (codex-aq/aq-006-oracle)
- **AQ-007** — first finite-capacity cation-exchange slice (codex-aq/aq-007)
- **AQ-008** — first typed mineral solid-solution slice (codex-aq/aq-008)
- **AQ-009** — one evidence-producing PHREEQC-kinetics route (codex-aq/aq-009-phreeqc-kinetics)
- **AQ-010** — couple aqueous speciation to partial-freezing water phase to 0.05K, refuse below 252K (CI 32506920952; codex-aq/aq-010-partial-freezing)
- **AQ-011** — add 1-D cell chain with conservative first-order upwind transfer, passive tracer proven (CI 32508147378; codex-aq/aq-011-cell-chain)
- **AQ-012** — couple exchange/transport in CellChain; four-cell resin column closes calcium/sodium (CI 32509744496; codex-aq/aq-012-exchange-transport)
- **AQ-013** — couple surface/transport; four-cell HFO column matches PHREEQC TRANSPORT within tolerance (CI 32514634767; codex-aq/aq-013-surface-transport)
- **AQ-014** — publish R1 acceptance suite (5 outcomes) passing native, Wasm, cache, offline (CI 32516261610; codex-aq/aq-014-r1-acceptance)

**KIN**

- **KIN-001..003** — first generic-kinetics slice: reaction-network IR, both rate laws compiled through it, conservation lint (codex-kin/reaction-network, CI 32481885344)
- **KIN-004/005** — adaptive BDF integration over reaction extents replaces the explicit midpoint loop; `diffsol =0.16.2` audited MIT, no JIT in the portable graph (codex-kin/adaptive-integrator, CI 32484407871)
- **KIN-006** — mechanism-file front end: strict portable Cantera-YAML species and elementary Arrhenius parsing into the IR (codex-kin)
- **KIN-007** — third-body concentrations, species efficiencies, Lindemann/Troe falloff, gas-network execution over finite headspace (codex-kin)
- **KIN-008** — CLI-first runtime gas-mechanism simulation with an explicit finite sealed headspace and stable JSON reports (codex-kin)
- **KIN-009** — bounded sampled gas-mechanism trajectories at exact evenly spaced requested times (codex-kin)
- **KIN-010** — one- and two-region NASA7 thermochemistry and elementary reversible detailed-balance execution (codex-kin)
- **KIN-011** — instantaneous mechanism-rate diagnostics with an explicitly defined rate-determining candidate (codex-kin)
- **KIN-012** — pressure-dependent Arrhenius kinetics: pressure-grid validation, logarithmic interpolation, nearest-endpoint extrapolation (codex-kin)

**DATA**

- **DATA-001** — define typed registry schemas across 8 record families with units/uncertainty/source (CI 32518836256; codex-data/data-001-schema)
- **DATA-002** — export 75 current species to source records; byte-identical runtime behaviour (CI 32520759936; codex-data/data-002-export)

## 2026-08-20

- **P0** — four libFuzzer targets in `fuzz/`, including the `.lab` grammar
- **P3e** — `displacement.rs`: Nernst over computed activities, the activity series, displacement, galvanic `cell v1 v2`, hydrogen overpotential

## 2026-08-19

- **P0** — feasibility spike passed: IPhreeqc native + Emscripten wasm, four databases embedded, AgCl case identical on both

## Undated (early work, before dates were recorded here)

**ARCH**

- **ARCH-001** — freeze current lesson JSON contract and outputs as regression snapshot
- **ARCH-002** — add typed quantities for power, current, potential, area, flow, photon flux
- **ARCH-003** — introduce ConservedLedger in shadow mode, asserting mass/charge/energy agreement
- **ARCH-004** — introduce MaterialLot tracking additions/transfers independent of resolved species
- **ARCH-005** — introduce ResolvedState as invalidatable derived-state container for aqueous/thermal/phase info
- **ARCH-006** — add Compartment and Environment wrapping vessel as well-mixed liquid/solid
- **ARCH-007** — add Headspace and Interface types with migration-preserved save/log replay
- **ARCH-008** — define StateDelta so models propose ledger/phase/energy transfers, not mutate vessel
- **ARCH-009** — add transactional commit/rollback validating positivity and conservation before commit
- **ARCH-010** — define structured capability/validity reports replacing boolean applies concept
- **ARCH-011** — build first orchestrator path routing a water operation through planning to commit
- **ARCH-012** — migrate solvers one at a time; frozen corpus rerun after each migration
- **ARCH-013** — remove sequential direct mutation once every solver returns deltas
- **ARCH-014** — emit coverage manifest reporting claimed models, validity, observables per operation

**ORG**

- **ORG-001** — audit Indigo/InChI toolkit versions, keep runtime graph minimal or build-time
- **ORG-002** — define molecule graph with bond order, charge, isotope, stereochemistry, round-trip
- **ORG-003** — add canonical identity/formula derivation cross-checked against two independent tools
- **ORG-004** — add functional-group perception fuzzed via SMARTS/graph matching
- **ORG-005** — define atom-mapped transformation templates, linted before application
- **ORG-006** — implement esterification/saponification end to end across structure/kinetics/heat/separation
- **ORG-007** — cross-validate templates with RDKit oracle-only, persisting discrepancies not exports
- **ORG-008** — add conditions/incompatibility filters deciding whether a template match is claimed
- **ORG-009** — add confidence labels distinguishing computed/curated/estimated/qualitative/unsupported
- **ORG-010** — add reaction families one at a time with source audit and yield boundary
- **ORG-011** — add oracle enrichment (xTB/CREST, PySCF) as separate reviewed pipeline
- **ORG-012** — add polymer population state with conversion and molar-mass moments

**ELEC**

- **ELEC-001** — add explicit electrode/interface state serializing material, area, roughness, deposits
- **ELEC-002** — move Nernst/Faraday behaviour onto electrodes, existing cell tests unchanged
- **ELEC-003** — add reviewed kinetic parameter records for exchange-current/Tafel/overpotential
- **ELEC-004** — implement Butler-Volmer/Tafel kinetics tested at equilibrium and Tafel limits
- **ELEC-005** — add galvanostatic and potentiostatic control keeping charge/work in ledger
- **ELEC-006** — add ohmic and diffusion limits via boundary-layer model
- **ELEC-007** — add competing electrode reactions chosen from thermodynamics/kinetics/activities
- **ELEC-008** — add deposit/passivation state altering kinetics without changing elemental inventory
- **ELEC-009** — publish electrochemical acceptance cases identifying limiting mechanism per result

**INST**

- **INST-001** — define instrument contract: sampling, detection limit, calibration, uncertainty, provenance
- **INST-002** — migrate eyes, balance, thermometer, pH meter preserving deterministic ideal mode
- **INST-003** — add gas pressure/volume instruments validating ideal/non-ideal routing
- **INST-004** — add conductivity using approved mobility/conductivity data
- **INST-005** — complete UV-Vis/indicator measurements from CC BY/CC0/public-domain spectra only
- **INST-006** — add calorimetry recovering ideal enthalpy in zero-loss limit
- **INST-007** — add chromatography with ideal plates connecting peak area to recovered material
- **INST-008** — add qualitative-analysis workflows emerging from computed tests, never a scripted key

**LIC**

- **LIC-003** — define provenance/sources.toml schema for source id, licence, checksum, attribution, decision
- **LIC-006** — add cargo-deny with explicit runtime/dev licence graph policy
- **LIC-007** — generate attribution notices via cargo-about, diffed against source manifest in CI
- **LIC-008** — generate CycloneDX/SPDX SBOMs for CLI, web, iOS, Android release payloads
- **LIC-009** — define signed model-pack manifest with hash, licence, ABI, min app version
- **LIC-010** — segregate oracle jobs into separate caches/outputs, excluded from release artifacts
- **LIC-011** — add dependency/data PR checklist covering terms, shipping, database rights, removal
- **LIC-012** — audit release artifacts as golden baseline for automated payload reconciliation

**THERMO**

- **THERMO-001** — audit FeOS/vle/water-property versions and parameter files before adding dependencies
- **THERMO-002** — put existing ideal VLE behind FluidModel trait, preserving water/ethanol tests
- **THERMO-003** — add phase-specific property records with ranges and sources
- **THERMO-004** — complete UNIFAC from approved parameters only, blocking proprietary consortium table
- **THERMO-005** — implement bubble/dew and TP flash validated against ideal/pure-component limits
- **THERMO-006** — add HP and UV flashes coupling energy and phase state
- **THERMO-007** — integrate one approved equation-of-state backend with cleared parameter set
- **THERMO-008** — add liquid-liquid split validated on one allowlisted extraction case

**ADV**

- **ADV-001** — environmental pack from approved PHREEQC data for soils/treatment/weathering/acidification
- **ADV-002** — photochemistry IR with light-source state, approved spectra/cross sections/quantum yields
- **ADV-003** — materials/metallurgy pilot expanding cleared CEA subset for iron/copper process
- **ADV-004** — polymer kinetics pilot coupling one network to population moments/heat ledger
- **ADV-005** — nuclear module design defining nuclide ledger and CC0/public-domain decay source
- **ADV-006** — keep biochemistry parked pending approved data source and dedicated architecture

**APP**

- **APP-001** — add powered heat sources replacing free evaporation with power/duration/loss
- **APP-002** — add condenser and receiver connections proving conservation in distillation
- **APP-003** — add repeated ideal stages and reflux; ethanol-water azeotrope boundary holds
- **APP-004** — add separatory-funnel stages compared against repeated small extractions
- **APP-005** — add recrystallization tracking crystals, mother liquor, cooling energy

**BRD**

- **BRD-000** — curiosity corpus v1 shipped 500 stable prompts with typed dispositions and a runner (codex/brd-000-curiosity)
- **BRD-071** — decision: go with optional Rapier 2-D; deterministic replay golden and wasm payload measured under budget
- **BRD-072** — decision: no-go for shipping Salva in the interactive path; kept the improved lightweight fluidScene path
- **BRD-075** — transparent-dye and Kubelka-Munk opaque-pigment mixers shipped for food-colour/watercolour/acrylic surrogates
- **BRD-076** — guided Bunsen-burner placement/valve/air-collar controls shipped compiling to authoritative heat/ignite operators

**GUI**

- **GUI-002** — typed Event enum crosses every host as structured JSON; register prose rendered engine-side
- **GUI-005** — parse-only endpoint validates a command without executing it, on both client hosts
- **GUI-011** — bench canvas v1: SVG vessels from Scene JSON with true-volume fills, headspace, badges
- **GUI-029** — affordance manifest: `affordances.json` maps every grammar verb to a surface; conformance rejects missing and invented verbs
- **GUI-087** — toolbox relations gained purpose and validity; GUI-096 later closed the item by adding the citation

**KIN**

- **KIN-001** — define reaction-network IR with stoichiometry, rate law, catalysts, uncertainty
- **KIN-002** — compile two current rate laws into IR with identical lesson outputs
- **KIN-003** — add reaction-network conservation lint for elements, charge, sites, electrons
- **KIN-004** — audit and add DiffSol with approved permissive feature graph only
- **KIN-005** — implement adaptive implicit integration with positivity and event detection

**P2**

- **P2** — `PhreeqcEquilibrator`, weak acids and buffers from the database's own equilibria, content-addressed result cache
- **P2** — `kero prewarm` exports 9 lessons / 73 steps to 26 unique solver results in 20 KB, served bit-identically with zero engine calls
- **P2** — database routing by validity domain; carbonate chemistry with an open vessel; true speciation in the expert register
- **P2** — phosphate via minteq routing, pitzer.dat for concentrated brines, hard-water chemistry

**AQ**

- **AQ-001** — compile finite Headspace to GAS_PHASE for sealed CO2/water system
- **AQ-002** — add sealed, open-reservoir, pressure-controlled, and swept headspace boundary modes
- **AQ-003** — support inward/outward gas transfer; limewater/excess-CO2 sequence conserves carbon

**CAP**

- **CAP-5** — added named-relations layer (Arrhenius, Eyring, Nernst, H-H, Debye-Huckel) with kero calc (f0af26a)
- **CAP-6** — added water/gas property correlations with provenance and kero properties command (3e79ed2)
- **CAP-7** — replaced f64 Gaussian elimination with exact Rational64 arithmetic for balance families (94bbdb7)

**P4**

- **P4** — `kero codex lint` — the check that makes the format worth having
- **P4** — `kero serve --mcp` — the bench as an MCP server over the `--json` surface
- **P4** — codex schema and content in TOML; `codex/models.toml` in eight supersession tiers; `codex/concepts.toml` with 189 concepts

**WEB**

- **WEB-001** — ship generated pre-warmed cache with no unapproved oracle-derived material
- **WEB-002** — move both Wasm engines into one module Worker with async client commands
- **WEB-004** — make offline install atomic; required assets all cache or install fails

**ANIM**

- **ANIM-1** — thermal truth: boil held at the engine's own plateau, steam sized by moles of vapour, blackbody incandescence (PR 1 of GUI-099)
- **ANIM-3** — the three events that drew nothing: emulsion droplets, fermentation tempo, UV transmission, electrolysis on shared charge (PR 3 of GUI-099)

**CI**

- **CI-001** — build scientific artifacts once, reused across Wasm/bridge/browser/publication jobs
- **CI-002** — separate fast/full/oracle validation tiers across PR, main, scheduled jobs

**P1**

- **P1** — `kerotakis-cli` REPL + batch + `--json`; 256-case conservation proptest over mass and energy
- **P1** — bench state machine: `Bench`/`Vessel`, mutating and measuring operators, enthalpy bookkeeping, L0 on prospective state

**P2g**

- **P2g** — NASA-9 thermochemistry from CEA's `thermo.inp`; Gibbs minimiser (Gordon & McBride, Lagrange multipliers)
- **P2g** — `ThermalEquilibrator` wired into the bench; the `ignite` operator; adiabatic vessels solve enthalpy-conserving

**P3k**

- **P3k** — `codex/rates.toml`, 14 entries for the rate practicals
- **P3k** — `kinetics.rs`: rate law with Arrhenius k, time as a shared state dimension, catalysis as a lower Ea

**PERF**

- **PERF-001** — add bundle/model-pack budgets for size, memory, init, solve latency
- **PERF-002** — add node-level cache keys including model version, dataset hash, constraints

**REL**

- **REL-001** — add release gate refusing publication unless provenance/deps/SBOM/signatures all pass

### Lessons

- the EXP-33 sublimation route was athermal: it moved matter without moving energy, which a phase change must always do.
- the worst animation defect is not an absence but a constant: `steaming` gated on 368 K is wrong under vacuum, under pressure, for a salted solvent and for every non-water solvent.
- IPhreeqc under Emscripten needs `-fexceptions` at compile AND link plus `-sSTACK_SIZE=8MB` — found the hard way.
- pitzer.dat carries Latin-1 comment bytes, so databases embed with `include_bytes!`, never `include_str!`.
- loading a PHREEQC database resets the accumulated state; the wrapper documents the quirk rather than working around it silently.
- database routing by validity domain is mandatory: minteq.v4 and wateq4f disagree, and wateq4f lacks free H3PO4.
- naming a valence state in a `SOLUTION` block decouples that element in PHREEQC — it gets its own mass balance and exchanges electrons with nothing.
- a half-titrated redox couple sits at its own E°, exactly as a half-neutralised acid sits at its pKa, and it falls out of free-energy minimisation rather than being encoded.
- a narrowed bracket is not a struck balance: past the equivalence point no pe in water's stability field balances the books, so an unbalanceable beaker is refused rather than answered.
- the plausible pedagogical story (permanganate titrations use H2SO4 because chloride oxidises) died on the first experiment that could have confirmed it — the electrons are owed by the solvent, and swapping the acid changes nothing.
- oxidation-state bookkeeping is the explanation layer, not the solver; inconsistency is the detector (O = −2 on H2O2 fails, and that failure is the signal), and two unknown elements means refuse.
- an average oxidation state is honest: Fe3O4 really is +8/3, and an average is exactly what electron counting needs.
- the ten-degree rule falls out of Arrhenius rather than being applied.
- observation has a detection limit; bookkeeping stays exact, but what the bench reports as visible does not.
- derivation over tables: the equilibrator's hand-maintained constants were replaced by the database's own equilibria.
- a species with no role was not ignored but destroyed: the aqueous rebuild replaces the vessel's contents with the computed state, and the defect stayed invisible because an earlier bug meant the solver never ran on such a vessel.
- the midpoint integrator could freeze — a half-step pushing the copy's last reactant below the discard threshold returned a zero rate, costing two million substeps to advance seven milliseconds.
- `codex lint` verified ranges but not sentences, and a sentence is what the learner reads; the lint now pulls unit-carrying numbers back out of the register prose and asks whether the replay produced anything like them.
- that prose-number lint is advisory and stays advisory: a good entry legitimately quotes a literature activation energy or a textbook figure held up for contrast, and failing those would train authors to strip real content out.
- Kerotakis, not PHREEQC, owns time integration and the vessel clock; PHREEQC KINETICS is kept only as an opt-in development comparator, so numerical ownership stays with the project's own integrator.
- Reaktoro 2.13 was ruled ineligible as the pH-adsorption oracle because surface complexation with diffuse-layer electrostatics is still an open upstream gap, so a narrower project-owned mass-action oracle was used instead and scoped as an edge-direction check only.

## Archived status and handoff entries (moved 2026-11-12)

Moved verbatim from `docs/STATUS.md` (checkpoint 2026-10-28 and earlier) and
`docs/next-agent-handoff.md` (handoff 2026-10-27). Their pending notes are superseded and do not
authorize duplicate work.

### docs/STATUS.md as of 2026-11-11

Kerotakis current state — 2026-10-28

**Current delivery — 2026-10-28:** [PR #873](https://github.com/CrispStrobe/kerotakis/pull/873) merged normally as `abf4e9a34eb16e51f605a2009e542b62002a30ea` (49 successful checks, 1 expected skip; main CI on the merge commit also passed). It integrates the systematic chemistry lanes indexed in [systematic-lanes-20261027.md](docs/systematic-lanes-20261027.md): gas phases across routes, dissolution/crystallisation heat ownership, a whole-step heat ledger, halogen redox, chromophore refusal, metal–ligand routing, generated input aliases, strong reserve/media, model-domain refusals, plus optional (feature-gated, not shipped by default) CoolProp and FeOs crates.

The production deployment of `abf4e9a3` was dispatched once (Vercel workflow run 40701854764) and had **not yet been confirmed live** at this checkpoint: `/api/health` still reported `a7640a07`. The post-merge run of the **107 remaining originals** against `abf4e9a3` has **not executed yet**. Qualification therefore stays at **365 catalog entries / 361 unique originals out of 468**; 40 more earned originals are needed for 401. See [the handoff, section 0](docs/next-agent-handoff.md) for the exact open steps.

#### Previous checkpoint — 2026-10-27

**Current delivery — 2026-10-27:** The diagnostic release is merged and deployed. [Actual release acceptance](https://github.com/CrispStrobe/kerotakis/blob/fb78450195a56929ba25d670fe2853f39a571de2/audits/owned-diagnostic-release-accepted-20261027/README.md) verifies all 11 API protocols, security/admission/concurrency controls and all 82 browser checks on runtime `a7640a07`. Full source/platform and own-fleet acceptance are complete. The six ordered implementation/review lanes have reached their final maintained-summary update; the source and product checks do not need repeating.

199 product-owned diagnostic contracts have EN/DE/FR rendering, with raw technical details, opaque upstream fallback and old omitted-metadata JSON preserved. This release adds no original chemistry qualification: the catalog remains **343 entries / 339 unique originals out of 468**. There are 129 remaining, and 62 more earned qualifications are needed to exceed 400. Unsupported chemistry remains an explicit coverage limit.

Read [the ordered successor agenda](docs/improvement-agenda-20261014.md), [fresh-agent scopes](docs/next-agent-handoff.md) and [PR policy](docs/PR-WORKFLOW.md). Detailed dated scopes and frozen evidence retain their original source identities; superseded pending notes must not trigger duplicate work.

#### Accepted source

Accepted runtime source is `a7640a0759f091a31ed40b4cc29c8e127d19b245` from reviewed `b629f1d02447a5a73ab4352c794228565a8c1681`, common tree `054c62a5a7381b4608d8e0b22c94cd2fc8037782`. [The complete actual gates and normal merge](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/audits/owned-diagnostic-full-source-and-merge-20261027/README.md) are accepted. This includes the preserved33-file documentation delta and current implementation/evidence scopes. New-release product acceptance is separately earned below.

Previous physical-source foundation: PR859 merges normally as `c51758fa09a8ce0089bc93bb64338a587834a405`, reviewed candidate `0d4dee67b47fcdbd1e80c539a1fd710de31b6e23`, common tree `638dbf446e9ac6007e97ad3f7c13ce300da40b9e`. [Source acceptance](audits/pending-auxiliary-full-source-and-merge-20261026/README.md):27CI successes plus expected publication skip;33fleet jobs/142steps/29laws. Both native platforms pass36 selected controls, the unchanged12-call cost bound, stronger native zero-time auxiliary checks and500-curiosity requirements with zero unmet/runtime/drift failures. Real browser semantic-DOM and downstream checks pass.

The source closes cache serialization/live-engine startup, shared liquidus/fusion and physical canonical reentry, clockCO2 H/O/charge ownership, sourced carbonate heat/export and the pending-solvent native-call regression. Preserve first failures and exact source-specific evidence; no repeat of accepted source work is needed.

#### Current deployed release

[Production run 40429831287](https://github.com/CrispStrobe/kerotakis/actions/runs/40429831287) succeeds on actual normal merge `a7640a0759f091a31ed40b4cc29c8e127d19b245`, tree `054c62a5a7381b4608d8e0b22c94cd2fc8037782`. [Independent artifact/API/browser review](https://github.com/CrispStrobe/kerotakis/blob/fb78450195a56929ba25d670fe2853f39a571de2/audits/owned-diagnostic-release-accepted-20261027/README.md) authenticates native SHA256 `5427d0ee8092d4b21f2d4e33f1adbbee69a6fc2b253a1aaf40c54e6e868ab866`, genuine producer lock `568f0a32a69e7d7e8eca2b5e565bd1771dca6d5203d632f7a93403f5e7237216` and archive `072274e0a45ec4fac527279c5138e4baecf0d7289e5b9acf2652e23d452122ad`, including actual frontend/runtime-library bytes. Producer dependency resolution is not claimed to be source-committed or identical across independent builds.

All eleven unchanged API protocols and applicable security checks pass, including concurrency responses `[200, 429]`. All 82 browser controls pass in the mandatory 37/7/18/2/18 groups. The private CPU producer runs once, and unchanged saved predicates are independently assessed against its actual collected output. Source, native, lock, archive, frontend, worker, harness and input identities are bound. No older result is relabeled as the new release and no new original qualification is inferred.

#### Earlier deployed assessment and retained model holds

[Production attempt2](https://github.com/CrispStrobe/kerotakis/actions/runs/40284030952/attempts/2) succeeds on c517 after the approved snapshot cleanup. Actual nativeSHA256 is `daa3212fb76e4cbf1f2e445506c80d3fc7b9a9a933ac5d48fc0d1418f14e10f3`, actual producer lock `209945088b4357dadd374f6966356875ecc9b0fa3d8c8719f1c38aa61342c447`, archive `f62b597da6af8f3bd8f1c600b42794350c7df9a0bef0fd059ffb1fc148dc3c77`. The lock is a genuine producer artifact, not source-committed dependency resolution.

The [11API/82browser baseline passes](audits/c517-deployed-baseline-and-model-holds-20261026/README.md). [All15API/86browser controls are assessed](audits/c517-fifteen-eighty-six-complete-assessment-20261026/README.md): **API12pass/3unsupported holds; browser83pass/3unsupported holds**. Warm feed/wait passes on both interfaces; the same three cold mixtures remain held. This is complete assessment, not a full15/86 scientific pass. [Cold-model scopes](docs/cold-mixture-model-authority-20261026.md) distinguish calcium/silver's actual high ionic strength from conservative input-load warnings in the other two cases.

Both browser harness failures remain preserved. The first baseline loader fails before UI checks. The first additional-browser producer completes calcium/silver, then fails a late short/full revision check;14 actual replies are recovered and assessed without replay. A separately reviewed source/asset-bound build-revision guard executes only the remaining three protocols and passes capture. No synthetic single-producer report or full-commit substitution is used.

#### Vercel snapshot cleanup

[The approved cleanup](audits/deployment-snapshot-quota-first-failure-20261026/README.md) deletes 17 verified unused snapshots and frees 13.16 GiB. [A fresh scan after the current release](https://github.com/CrispStrobe/kerotakis/blob/fb78450195a56929ba25d670fe2853f39a571de2/audits/owned-diagnostic-release-accepted-20261027/README.md) covers all 39 accessible projects and all their sandbox inventories: five live snapshots belong to five retained READY deployments, no active sandboxes or new orphans exist, and the 17 deletion tombstones remain unchanged. No additional deletion is needed. Bindings use authenticated deployment workflow logs and snapshot-to-environment argument flow; decrypted environment-value readback is not claimed. Protect all current and rollback snapshots. [Lifecycle prevention](docs/deployment-snapshot-lifecycle.md) is a successor lane.

#### Original experiment coverage

**2026-11-11:** **402/468 unique originals** (406 entries, catalog `audits/working-experiments-20261111-reviewed-production-round3-29.json` on the audit branch); the goal of 401 is met. Two rounds since 11-10: fixes deployed as `d930a986` re-ran 13 rejected originals once (+4: SE-002, MO-012, AN-007, TH-003); round 3 plus seven rejection-fix lanes deployed as `731931f0` re-ran the 7 affected originals once (+5: EC-008, RX-004, AN-004, TH-004, PO-009), each under strict per-criterion and adversarial review. `731931f0` was deployed although main CI's Full preflight job failed three times on runner apt DNS (all 28 other jobs green; preflight lints passed on a hosted CPU run). Older figures below are historical. Current open work: [handoff section 0](docs/next-agent-handoff.md).

**2026-11-10:** **393/468 unique originals** (397 entries, catalog `audits/working-experiments-20261110-reviewed-production-gaps27.json` on the audit branch); 8 more needed for 401. Six gap lanes (flame by cation, transport desorption, transition points, organic partition, registry solids, iodine chemistry) deployed as `cbc741fe`; the 27 originals they targeted re-ran once (+14) under strict per-criterion and adversarial review. Older figures below are historical. Current open work: [handoff section 0](docs/next-agent-handoff.md).

**2026-11-09:** **379/468 unique originals** (383 entries, catalog `audits/working-experiments-20261109-reviewed-production-rerun12.json` on the audit branch); 22 more needed for 401. The 107 remaining originals ran once on production `abf4e9a3` (+11), and the 12 whose blockers #877 targeted re-ran once on `4bdc5da9` (+7), each under strict per-criterion and adversarial review. Older figures below are historical. Current open work: [handoff section 0](docs/next-agent-handoff.md).

The [working catalog](https://github.com/CrispStrobe/kerotakis/blob/8e75e480/audits/working-experiments-20261026-reviewed-pigment-one.json) has343 entries representing **339/468 unique originals**.129 remain;62 more earned originals are needed for401. Every previous342 object is preserved. These qualifications span explicitly bound sources and domains; they are not a uniform replay on latest production or empirical calibration.

[Original LI004 independently qualifies](audits/original-li004-current-source-qualified-20261026/README.md) within its forecast's curated pigment-identity-versus-dilution scope. All44 available vessel readbacks close known elements includingH/O and charge to8.88e−16mol/eq under the unchanged1e−10 bound. Actual UVvis wavelengths differ; no numerical cross-wavelength absorbance-loss claim or empirical oxidised-product identification is earned.

EN002/EN008 show the intended separate enzyme annotations and controls but retain the milk physical charge/pH hold; the originals accept aggregate annotations, so missing resolved molecules alone is not a rejection. FE006's substrate/lactic-stock arithmetic agrees, but the casein-buffer and charge limitations block its physical pH comparison. Inputs initialize40C and cool during8h; they are not held at40C. [Milk-matrix lanes](docs/milk-matrix-physical-closure-20261026.md) state the actual missing authority, observability and acceptance. All four unchanged protocols execute once; do not repeat them without a demonstrated changed-source question.

All668 supplied records already have baseline executions:557zero/111nonzero exits; fixed468 is465/3 and separate curriculum200 is92/108. Exit status is not scientific acceptance. Preserve original forecasts, scripts, first failures and source/native/lock bindings.

#### Next work

1. Implement the bounded CI acceleration lane after proving complete command/feature/platform equivalence. Preserve all logical checks, protected contexts and failure evidence.
2. **Done 2026-10-27:** the [remaining-129 production triage](audits/remaining129-production-triage-20261027/README.md) ran all 129 unchanged originals once on production `a7640a07` (126 completed, 3 refused) and classified each blocker. Formal review qualified 22 of its 30 ready cases (catalog now **365 entries / 361/468**, 40 more needed for 401). Next: the shared iodide/thiosulfate (~19) and reaction-heat ownership (~19) source lanes, the AB-017 NH3(g)/minteq.v4 regression and the confirmed TH-007/TH-009/TH-015 heat-sign defects. A new EOS/kinetics engine is not the next lever: only 3 cases named FeOs or teqp/CoolProp.
3. Repair supported mapping/ownership/data defects at their source. Cold-mixture, mixed-solvent and milk-matrix authority remain explicit prerequisites for broader physical predictions.
4. Strengthen diagnostic source-parser/helper-key inventory coverage and scoped snapshot lifecycle prevention.

The [fresh-agent handoff](docs/next-agent-handoff.md) supplies entry conditions, concrete actions, source paths and acceptance for each lane. Do not repeat accepted source/product checks or unchanged originals without a demonstrated changed-source question. Preserve forecasts, first failures, the immutable working ledger and each producer's true bindings. Private resource/process/account details belong only in the ignored operating handoff.


### docs/next-agent-handoff.md, previous handoff 2026-10-27

#### Previous handoff — 2026-10-27

Read [STATUS](STATUS.md), [the ordered agenda](docs/improvement-agenda-20261014.md) and [PR policy](docs/PR-WORKFLOW.md). The previous six-lane loop has completed source integration and actual product acceptance. This maintained-summary refresh records that checkpoint and scopes the next cycle. Do not follow historical pending notes as an active execution queue. Read the ignored operating handoff for private inputs, resource thresholds and protected evidence/worktree inventories; do not publish those details.

#### 1. Accepted source and product; start the successor lanes

[PR861](https://github.com/CrispStrobe/kerotakis/pull/861) integrates reviewed `b629f1d02447a5a73ab4352c794228565a8c1681` normally as runtime `a7640a0759f091a31ed40b4cc29c8e127d19b245`, shared tree `054c62a5a7381b4608d8e0b22c94cd2fc8037782`. [Full-source proof](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/audits/owned-diagnostic-full-source-and-merge-20261027/README.md) records 27 successful CI jobs plus expected publication skip, all33 fleet jobs/142 complete authored steps, and both native platforms'36 controls/500 curiosity requirements with zero unmet/runtime/drift failures. Protection remains intact; no bypass or force push is used.

199 owned reason contracts and EN/DE/FR rendering are implemented. Optional boxed metadata preserves omitted-metadata JSON, generic LV1, opaque upstream fallback and raw technical details. Actual propagation/locale/wire guards and strict compilation pass. Severity, rollback, routing, physical bounds and the preserved33-file documentation delta are retained. Do not repeat the implementation.

[The actual new deployment](https://github.com/CrispStrobe/kerotakis/blob/fb78450195a56929ba25d670fe2853f39a571de2/audits/owned-diagnostic-release-accepted-20261027/README.md) passes all11 API protocols, security/admission/concurrency and all82 browser controls:37 baseline,7 targeted,18 locale,2 heat,18 optics. Native5427d0ee, actual producer lock568f0a32 and archive072274e0 are independently authenticated with frontend/runtime libraries and actual source. Both original64 saved-reader chains and two optical18 saved assessments use actual collected output and unchanged predicates. The private producer executes once; no older evidence is retagged. Producer Cargo.lock remains a captured untracked build output, not a source-committed lock. The current snapshot scan protects five retained deployment snapshots across all39 accessible projects, with zero active sandboxes/new orphans and no additional deletion.

The source/runtime stays a764 when documentation-only commits integrate. Use a narrow branch from actual main for new work; never merge broad audit or validation-only branches. Review current prerequisites before choosing a successor lane below. CI acceleration is first in the ordered agenda, followed by bounded original triage, demonstrated generic model/ownership repairs, diagnostic source-gate coverage and snapshot lifecycle prevention. No goal of401 originals is claimed: qualification remains339/468.

#### 2. Preserve actual earlier product assessment and original qualifications

The last verified c517 [15API/86browser assessment](audits/c517-fifteen-eighty-six-complete-assessment-20261026/README.md) is API12pass/3unsupported and browser83pass/3unsupported, retaining the11/82 baseline. It is complete assessment, not a full15/86 scientific pass. Warm feed/wait passes; the three cold mixtures remain held. Calcium/silver's calculated ionic strength exceeds the audited fallback range. The other two have calculated ionic strength below1 but conservative input-load warnings; do not call those measured high-I failures. Preserve the first baseline loader failure and the extra-browser late revision failure; calcium/silver's14 replies were recovered without replay, then a reviewed successor ran only the remaining three protocols.

[The working catalog](https://github.com/CrispStrobe/kerotakis/blob/8e75e480/audits/working-experiments-20261026-reviewed-pigment-one.json) has343 entries representing339/468 unique originals.129 remain;62 additional earned originals are needed for401. Entries span explicit sources/domains, not a uniform latest-production replay or empirical calibration. All668 supplied records already have baseline executions:557zero/111nonzero exits; original468 is465/3 and the separate curriculum200 is92/108. Those exit counts are not scientific scores.

[LI004 qualifies](audits/original-li004-current-source-qualified-20261026/README.md) in its unchanged curated pigment-identity-versus-dilution scope;44 actual readbacks close knownH/O/elements/charge within the original1e−10 bound. Different405/525nm observations are not a numerical absorbance-loss measurement or empirical product identification. EN002/EN008 show the intended aggregate conversion/control annotations but retain the milk physical charge/pH hold. Missing resolved glucose/galactose/peptides alone is not a rejection criterion for these forecasts. FE006 substrate/lactic-stock arithmetic agrees; milk pH/buffer authority remains held. It initializes40C and cools over8h, rather than holding40C. All four exact originals execute once on c517; do not repeat them without a demonstrated changed-source question or invent an unobserved enzyme clock-owner defect.

#### 3. Successor lane: remaining-original qualification

**2026-10-27 update:** the [remaining-129 production triage](audits/remaining129-production-triage-20261027/README.md) supersedes the first partitioning step. Its formal review already qualified 22 of the 30 ready cases (361/468; catalog `audits/working-experiments-20261027-reviewed-production-remaining.json` on the audit branch). Next repair the shared iodide/iodine/thiosulfate ownership lane and reaction/solution heat ownership (confirmed TH-007, TH-009, TH-015), and fix the AB-017 regression (NH3(g) missing from routed minteq.v4). Treat the model-assisted triage as a lead list: re-verify each claim against raw output before a source change.

Prerequisites: [remaining-original scopes](docs/remaining-original-followups-20261022.md), [scientific coverage](docs/scientific-coverage-expansion-20261020.md), the exact original forecasts/first replies and current ledger. Partition only the129 remaining originals into disjoint8–12-case subsets. For each, record exact source ID, faithful Kero input, requested observable, first failure, model domain and next source question. Start from saved evidence and refresh current source before alleging an older TH015/SP003 or other defect persists.

Correct command syntax, a stock alias or a missing step only when the source experiment supports it. Do not add solvent, alter quantities, impose a thermostat, loosen a bound or replace the forecast to fit the implementation. Rank generic source repairs by demonstrated original beneficiaries; freeze changed-source follow-ups separately. Acceptance requires the unchanged original criteria and independent physical checks with exact source/native/lock bindings. Append newly earned entries without changing predecessor objects. An unsupported result remains a coverage limit and earns no credit.

#### 4. Successor lane: model-warning triage and phase/dissolution ownership

[Actual family saved readback](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/audits/owned-diagnostic-family-readback-20261027/README.md) verifies29 archives,702 distinct internal cases,3763 frames and991 declared checks, including702 execution checks. These are not the original468.490 model-limit events affect135 internal cases;34 hazard events remain visible. [Typed warning lanes](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/docs/source-family-warning-lanes-20261027.md) provide exact reason keys, source fixtures, sample IDs/input hashes, actions and acceptance. All17 observed nested message keys already have DE/FR catalog/placeholder coverage; the model warnings are not untranslated-string failures.

For a bounded representative per distinct key, trace the actual producer branch, stock/solvent history, solver problem, offered/registered phase, saturation result and domain. Distinguish a real mapping/owner defect from a correct data/model boundary. Repair a demonstrated shared defect at source; add data only with provenance and an explicit domain. Preserve elements includingH/O, charge and heat, with positive/negative and nearby boundary controls. Do not offer every solid, invent counterions or oxidation states, classify unknown coordinates as zero, or hide warnings. Map to original129 beneficiaries only after checking their requested observable; warning-event counts are not failed-experiment counts.

#### 5. Successor lanes: cold mixtures, mixed solvents and milk matrix

For [cold-mixture authority](docs/cold-mixture-model-authority-20261026.md), separate route selection, activity-model validity, subfreezing/phase ownership and physical coordinate closure. Add independently specified dilute/temperature companions before changing original domains. Source any parameter/database extension compatibly; keep original quantities and bounds. Numerical convergence or a conservative input proxy cannot establish physical validity. Acceptance requires an audited domain plus actual native/product checks, otherwise an explicit measured hold.

For mostly organic mixtures, use the typed warning samples and [UNIFAC scope](docs/unifac-input-admission-20261019.md). Determine which requested properties remain supported without ionic speciation. An ionic mixed-solvent extension needs appropriate thermodynamic data and composition/temperature/ionic-strength controls; do not turn an organic mixture into aqueous input by adding water. Reference-complex messages separately lack parts of formation heat, rates, spectra and strong-acid thiocyanate chemistry; a reference-temperature context message is not itself a bug.

For [milk-matrix closure](docs/milk-matrix-physical-closure-20261026.md), establish sourced analytical composition, charge/proton/buffer and physical pH authority before predictive claims. Preserve opaque inventory and knownH/O/charge, separately observe enzyme and fermentation channels, and retain actual temperature histories. Do not manufacture acidity/counterions or reject allowed aggregate products merely because resolved molecules are absent. Use unchanged originals only after a demonstrated changed-source question and meaningful supported/unsupported companions. Missing authority remains an explicit limit.

#### 6. Successor lane: bounded CI acceleration

Read [the measured acceleration scope](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/docs/ci-runner-acceleration-20261026.md) and [the source-derived142-step manifest](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/audits/ci-runner-timing-20261026/FLEET-RUN-STEP-SOURCE-MANIFEST.json). Preserve all29 logical families and every command inside all142 authored run steps, including49 multiline blocks. Physical job counts may change only while retaining those semantics, first failures, fail-fast within former groups, continuation across independent groups and always-uploaded evidence. Missing/skipped work must not pass. Prefer bounded source/authenticated-artifact reuse and physical shards over many tiny scheduled jobs.

Before removing duplicate native preflight work, prove command equivalence under identical source, features, platform, toolchain, lock and assets. Retain unique feature coverage, the full local preflight default, unchanged native platform matrix and every protected context name. A composed gate must require its delegated obligations. Do not cancel valid current runs or reset an accepted head for optional bundling. Acceptance needs actual complete outcomes and queue/wall measurements; summed wall time is not CPU time, billing or a promised speedup.

#### 7. Successor lane: automatic diagnostic source coverage

Read [the owned source-gate follow-up](https://github.com/CrispStrobe/kerotakis/blob/66f76fb75b4ad584948b6761f14d041b5c38f1e5/docs/owned-diagnostic-source-gate-followup-20261026.md). Current199 contracts pass; the observed gaps concern future parser/inventory coverage. Share precise lexical handling of cfg-test items so a test-only enum variant cannot swallow the following production implementation. Derive finite helper-selected reason keys automatically and check every shipped locale/placeholder set. Require negative fixtures for omitted translations/helper keys, comments, strings and nested/test-only declarations. Preserve opaque upstream fallback, raw detail, old JSON and physical behavior; do not allege a current missing translation without evidence.

For saved-evidence readers, derive field expectations from the pinned producer schema before interpreting missing fields as missing work. Authenticate identities through their actual owning records; never remove a physical or identity assertion to fit output. Create every report exclusively and write corrections under a new name. The current release audit documents five false-positive schema flags and the loss of the first ad hoc review body; all actual producer files and frozen reader evidence survive. A bounded reader-maintenance lane should add wrong-schema, missing-identity and existing-output negative fixtures, preserve original report bytes and actual invocation streams, and prove no product replay or scientific predicate change. This is a review-tooling follow-up, not an unaddressed runtime failure.

#### 8. Successor lane: deployment snapshot lifecycle

The approved17-snapshot cleanup frees13.16GiB. [The current all39-project scan](https://github.com/CrispStrobe/kerotakis/blob/fb78450195a56929ba25d670fe2853f39a571de2/audits/owned-diagnostic-release-accepted-20261027/README.md) finds five live snapshots bound to five retained READY deployments, zero active sandboxes and zero new orphans. All17 deletion tombstones remain unchanged. Bindings use actual workflow snapshot/deployment dataflow; decrypted environment values are not claimed. No further deletion is needed; protect current and rollback snapshots.

Use [lifecycle scope](docs/deployment-snapshot-lifecycle.md) for future work: authenticate pagination and retained-deployment/active-sandbox references, begin with dry-run reporting, and delete only demonstrably unreferenced snapshots within approved scope. Preserve first failures and raw inventories. Keep provider/account/host details private; do not introduce unrequested scheduled destruction.

Earlier dated handoffs remain immutable in Git history; their pending statuses do not authorize duplicate work. Check fresh load, available memory and disk before large work or extra agents. Use authorized hosted bounded validation when local gates close, independently review delegated outputs, and preserve protected evidence/worktrees.
