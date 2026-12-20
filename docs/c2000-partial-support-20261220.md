# C2000 partial-support review (2026-12-20)

Status: **48 of the 50 partial records raised to full support; 2 remain
honestly partial.** Verdicts are unchanged: 265/265 scripts exit 0,
552/552 expectations `MATCH`, 0 gap ids, 0 gap entries, 1287 evidence
quotes verified, schema valid. Final private clean-room support count:
**263 full / 2 partial / 0 none**.

The private clean-room records and raw runs remain outside this repository.
No raw manual text or PDF was imported.

## Support grading rule applied

- **full**: every expectation is demonstrated by a generic state-, inventory-,
  phase-, transport-, optics- or thermal mechanism (including a declared,
  domain-bounded editorial teaching rule where no measured rate/value is
  claimed), and no caveat marks the core observed result itself as
  provisional, missing or stranded. Shared side caveats are retained; they do
  not erase a computed observed result.
- **partial**: at least one core observation is matched while the model still
  states that the governing process, residue state, material yield or
  intermediate chemistry is provisional, missing or not represented.

Promotion is a review against this rule; expectations and core script outcomes
were not weakened. The first review raised 43 records (T9–T11); the
generic-foundation pass (T13–T16) raised five more (E022, E101, E162, E167,
E175). E022's script restores the two iron nails named by the manual, and
evidence quotes were refreshed only where a generic model changed the wording
of an already-matching log line. The
fresh full 265-script replay used the final binary
`kero debug @ 8d403472b415fcde820a4762e253722496954b63 +sha256:cee0a7f6decdd68fe949bbff432630db7417448a0f66ef534ca786340c06019f`.

## Scoped follow-up tasks

### T9 — Qualitative rate, thermal and dissolution observables (closed)

Scope: reviewed dissolution-ease ordering, temperature/mixing comparisons,
thermal decomposition/gas evolution and qualitative warming against the
declared bounded teaching rules already installed by T4.

Closed together with T10–T11: the 43 promoted records across the former
partial set, including qualitative dissolution comparisons,
evaporation/crystallisation, filtration, distillation, electrolysis/gas
collection, acid/base and CO2/limewater tests, sulfur dioxide and anthocyanin
transitions, thermal decomposition, sublimation, paper/ink tests, soap hardness
and peroxidase-luminol readouts. The records use generic state and declared
bounded rules; no new external data or experiment-id branch was added. The
seven not listed in the final count remain partial below.

### T10 — Sealed thermal-route disclosure and phase wording (closed)

Scope: remove a misleading open-air CEA abstention claim when an independent
explicit thermal route has already booked a sealed-vessel phase change.

Change: the shared EN/DE/FR `not-modeled.cea-open-atmosphere-required`
disclosure now states that the open-air route adds no further equilibrium for a
sealed, pressure-controlled or swept boundary while independently represented
reactions and phase changes already booked are retained. The sealed ammonium
chloride sublimation/recombination result is computed by the explicit thermal
route; it is no longer described as "no thermal chemistry committed".

Closed: E147 (sealed ammonium chloride fog/coating) is promoted. No new data
source was introduced.

### T11 — Rechecked full-support candidates (closed)

Scope: replayed and re-reviewed previously partial records whose earlier
support labels predated T1–T8 closures (foam/catalase/splint, anthocyanin SO2
bleaching, iron corrosion, CO2 dense layer/fountain, paper-cell copper spots,
limewater/pH/colour endpoints, soap scum and luminol-peroxidase readouts).
With the generic T1–T8 models present, each core expectation is now computed
or state-derived; these records are full under the rule above.

### T12 — Remaining partial records (not promoted)

Two records retain partial support because a core mechanism or residue state
is genuinely still incomplete or provisional:

- E042 — the permanganate mixture's heated residue is a different state from
  the fresh violet permanganate used for the residue/peroxide test, and
  potassium manganate high-temperature products are not reviewed.
- E084 — the sugar/bisulfate/permanganate demonstration's thermal/rate story is
  partly bounded; some reaction heats and rate coupling remain not modelled.

These two are publication limits, not failures hidden by weaker expectations.
Raising them requires new generic models/data under the repository's
permissive-source and provenance rules.

### T13 — Dry-down phase assemblage and volatile acid closure (closed)

Scope: let a dry residue use all registered solids, close acid/carbonate
strands instead of leaving impossible aqueous ions, and avoid crystallising
while a non-water liquid phase remains.

Changes in `dryness.rs`, `solve.rs` and `bench.rs`:
- `salt_of` searches `species::all_species()`, including the existing bulk
  reagent set, so Fe(III) sulfate uses its existing registry identity rather
  than being stranded.
- dissolved neutral gases (`CO2(aq)` etc.) vent to the gas boundary at dryness;
  simple volatile mineral acids (HCl etc.) vent as acid gas; acid + bicarbonate/
  carbonate resolves to CO2 + water vapour; residual H+/OH- neutralises.
- a vessel with a non-water liquid (e.g. fused NaHSO4) is not treated as a dry
  residue; dissolved matter stays in the liquid phase.

Closed: E101 and E167 are promoted. The bulk Fe2(SO4)3 identity already had a
registry row; no new external data was imported.

### T14 — Iron(II) optical completeness and heterogeneous CuO/ethanol (closed)

Changes:
- added editorial `LikeIon("Fe+2")` rows for FeSO4, FeHSO4+, FeHCO3+, FeCO3,
  Fe(OH)2 and Fe(OH)3-, using the same editorial-band convention as existing
  Fe(II) ion-pair rows (no measured spectrum claim);
- moved CuO/ethanol out of the withdrawn organic-solubility table into the
  declared inert-solid teaching rules (cold solid oxide unchanged; hot contact
  is the separate explicit reduction route), leaving 64 withdrawn + 1 editorial
  solubility rows;
- updated the withdrawn-solubility disclosure so it marks only
  dissolution-dependent quantities/yields provisional, not independent
  heterogeneous solid-contact routes.

Closed: E162 and E175 are promoted. No new external data was added.

### T15 — Carbonate-electrolyte iron passivation (closed)

Change in `electrochem.rs`: a declared classroom passivation domain for an
iron anode in a neutral-to-alkaline carbonate/bicarbonate electrolyte blocks
sacrificial Fe dissolution and lets water oxidation carry the anode current;
the generic 2:1 H2/O2 electrolysis result is computed, with the iron nail
objects restored in the E022 script. Existing acidic/chloride iron dissolution
and paper-cell controls remain unchanged.

Closed: E022 is promoted. This is a bounded teaching rule, not a measured
passivation curve or external dataset.

## Validation

- fresh full private replay: 265/265 exit 0, 552/552 MATCH, 0 gaps, 1287
  quotes verified, schema valid, support 263 full / 2 partial / 0 none; the
  latest follow-up replay used `kero debug @ c1194c35 + sha256:e82a24df…8410`;
- public follow-up: targeted core integration tests (dryness/phase, liquid
  contact, honesty, residue heat capacity, electrochemistry, nonaqueous,
  thermal, C2000 T5–T7, scene/paper golden suites), core library tests,
  `cargo fmt --check`, clippy, and `tools/preflight.sh --light --no-clippy`.
