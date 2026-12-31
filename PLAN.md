# Kerotakis open work

Work in order of shared impact. Keep the [original forecasts](data/acceptance/acceptance-corpus-v1.json)
and first failures intact. Use the [case review](docs/scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
for readings, sources and limitations. Record completed work in [history](HISTORY.md).

## 1. Identify solid phases and check equilibrium

- For c01 and n26 compare [the sulfate series](docs/scientific-dashboard.md#separate-temperature-from-reagent-dose)
  against phase-identified measurements. Match ionic strength, temperature
  and preparation age. Measure density, free ligand and solid residue
  alongside dissolved metal. Use the [sulfate-free controls](docs/mineral-equilibria-20261231.md)
  to separate changes in zinc hydrolysis from changes in the solid.
  Reserve an independent sulfate dose per system before changing defaults.
- Repeat the [copper and magnesium sulfate comparison](docs/isopiestic-sulfates-20261231.md)
  at a second water activity within the fitted range. Test the pure
  copper and zinc salts against independent water and [mean sulfate
  activities](docs/sulfate-activity-20261231.md) across the c16 temperature
  range.
- For c16 measure both half-cell potentials against a common reference
  at 25.17 and 41.24 °C. Record the junction and thermal corrections
  before comparing with the [equal-temperature controls](docs/copper-pair-temperature-20261231.md).
  Identify which basic copper sulfates actually form. Check e04 against
  independent lead speciation. Resolve n05 with pH measurements that state
  the temperature, concentration basis and electrode convention.
- Compare total dissolved zinc at pH 7 and 9 against [the opposing
  predictions](docs/sulfate-activity-20261231.md#which-sulfide-measurement-would-distinguish-the-models)
  at fixed reduced sulfur. Require phase identity and an independent
  concentration series before extending SIT routing. Check transferred
  hydrates at known water activity and saturation. In the current
  comparison only 140 of 719 mineral phases exist in all three
  and 579 of 719 mineral phases exist in only some.

## 2. Measure heat transfer and release timing

- For n30 test retained gas only with a finite-volume equilibrium model that
  accounts for pressure and internal energy. Keep the existing refusal for
  unsupported boundaries. For d16 and n34 compare conversion with independent
  temperature traces at known wall capacity and catalyst loading.
- For e18 measure wall capacity and ambient conductance independently and
  predict cooling at a held-out fill. For e21 compare extracted energy at
  first ice, last liquid and solid cooling with a measured freezing curve.
- For d15, compare first-stage gas yield and residue phases against measured
  heating ramps. Account for the potassium-bearing oxide and subsequent
  manganate chemistry before claiming a quantitative product distribution.

## 3. Validate finite-time reactions

- Isolate heat loss, volatile loss and activity changes in paired runs.
  Check the solvent and solute balances through each wait, including
  evaporation, and compare rates at the same measured temperature.
- For c04 obtain dilute-acid conversion traces for both chromium pathways.
  For d17 measure aluminium surface history and induction. For e09 match zinc
  geometry, purity, sulfate and temperature and separate oxygen corrosion.
  Require a held-out time series before changing rate parameters.
- For n45 compare energy transferred by a match with ignition, charring
  and extinction observations. Keep ignition energy separate from burn yield.

## 4. Extend independent validation

- Check pure-salt water activity and heat recovery before refitting mixed
  hydrate melts. Separate equilibrium points from drying ramps and retain
  the published zinc mixtures and calcium chloride intermediates as controls.
- Obtain replicated peroxide foam recordings with measured geometry,
  formulation and timing through the rim. Score drainage, capture and runoff
  on a held-out vessel against persistence. See [foam evidence](docs/FOAM-ORACLES.md).
- Resolve source and redistribution gaps in the provenance report before
  promoting external data into the shipped model. Recheck the relevant
  [capability tasks](CAPABILITIES.md) and [experiment protocol](docs/EXPERIMENT-PROTOCOL.md)
  against the accepted binary. Report unsupported observations separately.

## 5. Keep tooling, validation and module boundaries maintainable

- Harden newly added diagnostic CLI flags and readouts (including `--curve-c=CELSIUS`
  and defensive curve-bound guards in `kero coverage phases`) without altering solver
  constants or classroom predictions.
- Continue decomposing large non-science-lane Rust modules (`kerotakis-data` validators
  and adapters, core integrators, and inline test suites) into cohesive submodules while
  keeping every locale, coverage, provenance, and phase-typed-withdraw gate green.
- Keep `cargo fmt --check`, `clippy -D warnings`, `wasm32-unknown-unknown`, and the
  Python/oracle preflight checks warning-free on every merge.
