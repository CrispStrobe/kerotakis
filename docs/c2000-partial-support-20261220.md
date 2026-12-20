# C2000 partial-support review (2026-12-20)

Status: **43 of the 50 partial records raised to full support; 7 remain
honestly partial.** Verdicts are unchanged: 265/265 scripts exit 0,
552/552 expectations `MATCH`, 0 gap ids, 0 gap entries, 1287 evidence
quotes verified, schema valid. Final private clean-room support count:
**258 full / 7 partial / 0 none**.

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

Promotion was a review of already-matched records against this rule, not a
change to any expectation, evidence quote or script outcome. The fresh full
265-script replay used the final binary
`kero debug @ 6a13d007e436dd4fa40dd4cee25358d522dc83c8 +sha256:e309496643e29a9f73bce1d2de37434a3645b78d933727716730cb8d9dc7e3bb`.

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

Seven records retain partial support because a core mechanism or residue state
is genuinely still incomplete or provisional:

- E022 — electrolysis names iron nails, but the engine's generic electrolysis
  route does not model passive iron electrodes under alkaline carbonate while
  keeping the stated H2/O2 ratio; adding iron objects invokes sacrificial iron
  chemistry instead.
- E042 — the permanganate mixture's heated residue is a different state from
  the fresh violet permanganate used for the residue/peroxide test, and
  potassium manganate high-temperature products are not reviewed.
- E084 — the sugar/bisulfate/permanganate demonstration's thermal/rate story is
  partly bounded; some reaction heats and rate coupling remain not modelled.
- E101 — drying the neutralised carbonate/acid solution books solid NaCl, but
  trace acid/base and bicarbonate residues are still stranded aqueous ions
  when water is gone; a fully decidable dry-residue state remains open.
- E162 — the iron/copper workup still has missing competing iron solids,
  incomplete iron spectra and an uncoupled peroxide-oxidation rate/heat.
- E167 — fused sodium bisulfate/iron oxide heating books the extract but leaves
  a stranded dry iron/sulfate ion state and incomplete iron spectra.
- E175 — hot CuO/ethanol reduction uses an explicit reaction bookkeeping route,
  but the withdrawn organic-solubility provenance still makes dissolved/phase
  partition and dependent yields provisional.

These seven are publication limits, not failures hidden by weaker
expectations. Raising them requires new generic models/data under the
repository's permissive-source and provenance rules.

## Validation

- fresh full private replay: 265/265 exit 0, 552/552 MATCH, 0 gaps, 1287
  quotes verified, schema valid, support 258 full / 7 partial / 0 none;
- public follow-up: `cargo fmt --check`, core library 813 tests, CEA
  `did_not_ignite` 2 tests, clippy for `kerotakis-cea`/`kerotakis-core`
  libraries, and `tools/preflight.sh --light --no-clippy` all pass.
