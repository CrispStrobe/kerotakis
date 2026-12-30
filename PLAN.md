# Kerotakis open work

Work in order of shared impact. Keep the [original forecasts](data/acceptance/acceptance-corpus-v1.json)
and first failures intact. Use the [case review](docs/scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
for readings, sources and limitations. Record completed work in [history](HISTORY.md).

## 1. Make measurements unambiguous

- Reject invalid command numbers, ambiguous vessel snapshots and incomplete
  solution evidence. Test sparse transcripts, missing ions, repeated species,
  solvent-only results and the difference between a reported zero and no reading.
- Bind checks to the actual vessel and sampling command. Keep total inventory,
  free amount, activity and temperature distinct. Verify e04 against its
  free-ion control, c16 against both half-cell activities and e18 before and
  after cooling. Require the original 217 check records to remain unchanged.

## 2. Separate heat transfer from conversion

- For d16 and n30, close the energy balance across the whole heating step,
  including the wall, residue, escaping gas and partial conversion. For n34
  distinguish a missed catalyst threshold from exhausted reaction capacity.
  Test a second heat dose and the same total heat delivered in smaller steps.
- For e18 and e21, separate the immediate reading, cooling curve, first ice,
  last liquid and solid cooling. Estimate wall capacity and ambient conductance
  independently and test a different fill volume before changing defaults.
- For d15, compare first-stage gas yield and residue phases against measured
  heating ramps. Account for the potassium-bearing oxide and subsequent
  manganate chemistry before claiming a quantitative product distribution.

## 3. Check equilibrium against matched solutions

- Measure free ligand and residual solid across the c01 ammonia and n26
  hydroxide series. Check competing solids and close each elemental balance.
  Hold out one dose per system.
- Compare n05 at fixed molarity and temperature with documented activity
  conventions. Resolve the divergent pH references. Check c16 with matched
  half-cell temperatures and e04 against independently measured speciation.
- Audit solid selection across databases. In the current comparison only 140 of 719 mineral phases exist in all three
  and 579 of 719 mineral phases exist in only some. Distinguish missing
  constants from suppressed phases. Test fallback and refusal on the same input.

## 4. Validate finite-time reactions

- Separate heat loss, volatile loss and activity updates during a wait. Compare
  one interval with subdivisions and close mass, charge, gas and elapsed time.
- For c04 obtain dilute-acid conversion traces for both chromium pathways.
  For d17 measure aluminium surface history and induction. For e09 match zinc
  geometry, purity, sulfate and temperature and separate oxygen corrosion.
  Require a held-out time series before changing rate parameters.
- For n45 compare energy transferred by a match with ignition, charring
  and extinction observations. Keep ignition energy separate from burn yield.

## 5. Extend independent validation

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
