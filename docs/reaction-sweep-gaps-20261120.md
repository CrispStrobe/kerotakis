# Reaction sweep, 2026-11-20: 30 new everyday and school-lab reactions

## Inventory first: how many prepared reactions exist?

Far more than the ~440 "qualified originals" suggest. That number counts
reviewed qualifications against the fixed 468-case target, not scripts.

| Source | Scripts | Executed before this sweep? |
| --- | ---: | --- |
| Fixed target (original 147 + first120 + batch2 101 + batch3 100) | 468 | yes, all screened once natively; 436 currently qualified |
| Curriculum 200 (common-engine) | 200 | yes, hosted native screen (668 total with the above) |
| Reaction dataset 200 | 200 | yes, all executed once |
| Curiosity corpus (`tests/coverage/curiosity-v1`) | 500 prompts | yes, on every CI run (`kero coverage curiosity --check`) |
| Lessons | 113 | yes, on every CI run |
| Contract/follow-up/control scripts in audits | several hundred | yes, each with saved outputs |
| **Distinct `.lab` scripts in the audit tree** | **1,624** (2,141 files) | no unexecuted batch was found |

So: yes, well over 2,000 prepared reactions exist, but no batch of
never-executed prepared scripts was found. Each batch above has saved
execution results. That is why this sweep wrote 30 new reactions.

## Method

Criteria for all 30 scripts were written down before any run (kind:
gas evolved, reactant consumed, precipitate present, temperature change,
pH band). Each script was posted once to the production REST API on
revision `ad21c6de` (an ancestor of current main). Verdicts were read
from the final bench contents and the full event stream.

## Verdicts

| ID | Reaction | Verdict | Final T (°C) | Unmet criterion |
| --- | --- | --- | ---: | --- |
| S01 | Mg ribbon in dilute HCl | works | 30.5 | |
| S02 | Zinc granules in dilute H2SO4 | fails | 25.0 | no H2, Zn unchanged |
| S03 | Aluminium foil in NaOH solution | fails | 29.2 | no H2, Al unchanged, **no event at all** |
| S04 | Iron filings in CuSO4 | works | 27.8 | |
| S05 | Zinc in CuSO4 (warms) | works | 28.9 | |
| S06 | Pb(NO3)2 + KI golden precipitate | works | 24.9 | |
| S07 | AgNO3 + NaCl | works | 25.1 | |
| S08 | CuSO4 + NaOH | works | 25.5 | |
| S09 | FeCl3 + NaOH | works | 25.0 | |
| S10 | BaCl2 + Na2CO3 | works | 25.1 | |
| S11 | CaCl2 + Na2CO3 | works | 25.5 | |
| S12 | Hard-water softening with washing soda, filtered | works | 25.1 | |
| S13 | Baking soda + citric acid | works | 24.5 | |
| S14 | Vinegar + baking soda | works | 23.1 | |
| S15 | Marble chips + HCl | works | 25.1 | |
| S16 | HCl + NaOH neutralisation | works | 37.0 | |
| S17 | H2O2 + MnO2 | works | 27.1 | |
| S18 | Elephant toothpaste (H2O2 + KI + soap) | works | 30.0 | |
| S19 | NH4Cl + NaOH, warmed | fails | 37.4 (froze to −1.3 first) | no NH3 gas; **heat wrong by ~600 kJ/mol** |
| S20 | Limewater + CO2 | works | 25.3 | |
| S21 | CuO + warm H2SO4 | works | 46.8 | |
| S22 | Magnesium burning | works | 2512 (adiabatic) | |
| S23 | Iron wool rusting over 72 h | works | 25.0 | |
| S24 | Brine electrolysis | works | 24.2 | |
| S25 | CuSO4 electrolysis | works | 26.8 | |
| S26 | Copper carbonate thermal decomposition | fails | – | refused: `CuCO3` unknown species |
| S27 | Sugar + concentrated H2SO4 | fails | 25.0 | typed model-boundary refusal (concentrated acid medium) |
| S28 | Fischer esterification | works | 25.0 | |
| S29 | NaOH dissolving | works | 35.7 | |
| S30 | NH4NO3 dissolving | works | 18.8 | |

**Score: 24 work, 0 partly, 6 fail.**

## Gaps grouped by root cause

### G1. Wrong thermo basis for derived aqueous species (missing thermo consistency) — FIXED in this PR

Symptom (S19 and follow-up probes): `NH4Cl + NaOH` in 50 mL of water
cooled the beaker by 26 K and froze part of it. The real reaction is
almost thermoneutral (`NH4+ + OH- -> NH3 + H2O`, ΔH = −3.6 kJ/mol from
NBS/NIST standard enthalpies of formation; the NaOH itself warms the water
by about 2 K). In the other direction, `NH3 + HCl` heated 50 mL by 40 K
instead of about 7 K.

Root cause: each aqueous species was priced with the `delta_h` of the
reaction that *defines* it. That number is relative to whatever is on the
reaction's left-hand side, which is a master species only sometimes.
wateq4f and phreeqc.dat define `NH4+` from `NO3-` by an eight-electron
reduction (−782.6 kJ/mol) and then `NH3` from `NH4+` (+52.2). Read raw,
the two members of one acid–base pair sat 835 kJ/mol apart.

The same error affects every family whose root is a secondary (redox)
master:

- ammonia/ammonium (wateq4f, phreeqc.dat);
- every ferric complex defined from `Fe+3`, which is itself defined from
  `Fe+2` (wateq4f, phreeqc.dat: `FeOH+2`, `FeCl+2`, `FeSO4+`, `Fe(OH)2+`
  and others);
- every ferrous complex in minteq.v4, where `Fe+3` is the master and
  `Fe+2` is defined from it;
- sulfides defined from `H2S`/`HS-`, which are defined from sulfate.

An offline count over the vendored databases: wateq4f 51, phreeqc.dat 22
and minteq.v4 261 species with a stated enthalpy were priced against an
inconsistent basis.

Fix: the database index now chains every species' enthalpy back to the
primary basis (`species_basis_h_kj`). That is the reaction `delta_h` plus
the basis enthalpies of the other species in the reaction, with `H+`,
`H2O` and `e-` at zero (PHREEQC's convention). A species whose chain
reaches a non-master with no stated enthalpy now declines by name. Heats
*within* one family do not change, by construction. Only the inconsistent
cross-root heats move. No new number was introduced. Every value still
comes from the vendored database.

Tests: `derived_species_are_priced_against_the_primary_basis` checks
NH4+/NH3 against the literature on wateq4f and minteq.v4. It also checks
that the stated reaction heat is recovered exactly for NH3/NH4+, FeOH+2,
FeCl+2 and HS-/H2S.

A second symptom stays open and is linked to G1: while the beaker was
wrongly freezing, the same step emitted "the reaction heat of this step is
not modelled … the temperature stays where the step began" for water
after a phase change. That sentence contradicts the temperature event
before it. It should disappear now that the false cooling is gone, but the
wording rule itself was not changed here.

### G2. Metals outside the activity series are silent (missing route, no typed refusal) — OPEN

S03: aluminium in 0.5 M NaOH produced no event at all. The metal stayed
unchanged and no hydrogen formed. `displacement::SERIES` lists only Ag,
Cu, Pb, Fe, Zn and Mg, and the per-metal sentences (`bystanders`) run only
when a series metal is present. No other pass names an unlisted elemental
metal that sits in a characterised solution. The same holds for Sn, Ni and
other metals outside the six.

The amphoteric route itself (`2 Al + 2 OH- + 6 H2O -> 2 Al(OH)4- + 3 H2`)
needs a curated rate. The aluminate species exists in the vendored
databases, but this lab has no reviewed rate. The minimum fix is a typed
`not_yet_modeled` sentence for any elemental metal outside the series. It
needs DE/FR phrase entries and a curiosity-baseline refresh by the
generator on CI, so it is left as a separate change.

### G3. Zinc in dilute acid is blocked by a hydrogen-overpotential rule (refusal arguably too strict) — OPEN

S02: zinc in 0.1 M H2SO4 is reported `inert` with a computed reason
("kinetically blocked … overpotential"). Pure zinc does react slowly with
dilute acid, and school zinc visibly fizzes. The rule is deliberate,
explained and typed. Changing it needs a reviewed rate, not a threshold
tweak. The same rule covers other high-overpotential metals.

### G4. Missing species: basic copper carbonate / malachite, Al2O3 (missing species) — OPEN

S26 was refused at parse: `CuCO3`, `Cu2(OH)2CO3`, `malachite` and `Al2O3`
are all unknown. Adding them needs reviewed formation enthalpies, density
and molar mass with primary citations. Malachite has NBS values. None was
added without that review.

### G5. Concentrated-acid media (model boundary) — OPEN, correct typed refusal

S27 (sugar + concentrated H2SO4) is refused with a typed model-boundary
reason: no validated activity model exists for a concentrated mineral-acid
medium. This is the honest answer. A dehydration route would need its own
curated reaction and its own heat.

### G6. Ammonia gas does not leave a warmed open beaker (missing gas event) — OPEN, re-check after G1

S19 kept all ammonia dissolved. The false freezing came first, so the
gas-release question has to be re-checked once G1 is deployed.

## Fixes

| Gap class | Change |
| --- | --- |
| G1 thermo basis | this PR |
| G2–G6 | open, reasons above |

## 2026-11-28 sweep

Thirty own-design experiments in families earlier sweeps had not covered:
redox titrations, gas collection and gas tests, electrolysis, organic
tests, silver and lead halides, thermal decomposition of carbonates and
nitrates, flame tests, buffers, solubility against temperature, and
indicators. Expectations were written before the scripts were run. The
binary was a release CLI from the gate build of the nitrogen-oxides branch,
close to current main. Tally: 23 pass, 3 fail, 3 gap, 1 bug.

Passes include the starch-iodine colour, Fehling and Tollens with glucose,
AgCl/AgBr/AgI/PbI2 precipitates, AgCl redissolving in ammonia, electrolysis
of CuSO4, acidified water and brine, Daniell cell EMF, CaCO3/ZnCO3/NaHCO3
decomposition, flame colours, acetate and ammonia buffers, peroxide
titration with permanganate, and H2/O2/CO2/NH3 tests over a sealed
headspace.

Gaps, most severe first:

### S1. Titration endpoint "until colour persists" fires early (wrong quantity) — FIXED (fix/titrate-endpoint-20261128: persists now needs a titrant-derived colour; new `until colour disappears`; I2/S2O3 reaches 20 mL with or without starch. Fe(II)/MnO4- completed by fix/permanganate-inert-20261128, see S1a and S1b)

Titrating acidified iron(II) with 0.02 M permanganate stopped after the
first 1 mL. About 25 mL was expected, and 2.48 mmol Fe(II) was still
present. Titrating iodine with thiosulfate stopped at 11 mL with 0.45 mmol
I2 left when starch was present. The same titration without starch
correctly stopped at 20 mL. The detector behaves like "the colour stopped
changing between steps", not "the titrant's colour persists". A
decolourising endpoint (`until colour disappears`) is also missing.
Generic fix: judge the endpoint from the excess-titrant species, or from a
colour change against the pre-endpoint colour, and keep the rule in one
place for all titrants. Acceptance: Fe(II)/MnO4- endpoint within 1 mL of
stoichiometry. I2/S2O3 with starch gives the same volume as without it.

### S1a. Excess permanganate oxidises water in an open acidic flask (wrong chemistry) — FIXED (fix/permanganate-inert-20261128)

Past equivalence the electron balance of Fe/Mn has its root above pe 17,
the top of the coupled search. The coupled solve refused, and the fallback
uncoupled solve fixed pe from atmospheric O2 with manganese unpinned (it was
in two states). PHREEQC then reduced every MnO4- to Mn(II) by oxidising
water, and the oxygen made was booked nowhere. Real permanganate does not
oxidise water on a bench timescale. Generic fix: a table of water-inert
oxidants (`WATER_INERT_OXIDANTS` in aqueous.rs: Mn(VII) 1.507 V, Cr(VI)
1.36 V, sourced). When one of them is the excess, the search continues
above the water ceiling to the oxidant's own standard pe + 4, with the O(0)
master held from forming (a separate engine instance, the same pinning
device as the fast-redox state pins). Manganate and other unlisted states
keep the old ceiling. An above-ceiling answer that leaves a coupled element
in a solid was refused until S1c counted solid electrons (see S1c). The equivalence point now earns its own
pe (18.6 in the redox tests), between the iron and permanganate couples. Acceptance: the 0.5 mL titration stops at 25 mL
with MnO4- left and Fe(II) consumed. Below equivalence, MnO4- still reacts
completely with Fe(II) (negative control).

### S1b. Thermal fixed point fails at 1 mL titration steps (numerical) — FIXED (fix/permanganate-inert-20261128)

At 1 mL steps the same titration failed at 17 mL with "coupled aqueous
temperature did not converge within 64 passes" (at 0.5 mL steps it failed
near 5 mL). Raising the cap would only hide the cause. The pe search
stopped as soon as the electron residual was below 1e-4 of the inventory
(OPT-7). The accepted root then depended on the search path, and the warm
start changed that path on every thermal pass. The reaction heat in that
slack moved T by about 1e-4 K between passes, which never meets the
1e-6 K tolerance. The same residual was also booked into the next step's
electron target, so the ledger drifted. Fix: locate a bracketed root to
1e-11 of the inventory using Illinois false position (a few evaluations),
write the trial pe with 12 decimals, and keep the verdict tolerance
unchanged. Acceptance: the 1 mL titration reaches the endpoint.

### S1c. The coupled electron balance ignores electrons held in solids (bug) — FIXED (fix/open-gaps-20261130)

`oxidation_sum` reads dissolved oxidation-state totals only. When a solve
puts a coupled element into a posed phase, that solid's electrons are not
counted, and the pe search compensates. Example: Fe(OH)3 from an
acid-starved flask with 0.005 mol HCl, 0.005 mol FeSO4 and 0.0015 mol
KMnO4. There the found root left 0.635 mmol MnO4- against an expected
0.5 mmol. The above-ceiling search of S1a refuses such an answer and the
beaker is shown as added. The undercount below pe 17 predates this sweep
and is not fixed. Generic fix: add phase moles × state to the sum, using
each phase's oxidation-state composition from its dissolution reaction.

Fix: `solid_oxidation_delta` (aqueous.rs) adds, for every posed phase,
(final − initial moles) × the oxidation state each coupled element carries
in the phase's derived elements (`Fe(3)` for Fe(OH)3, fixed by the
hydroxide's own stoichiometry). It applies at every pe, below and above the
water ceiling. A phase whose amount changed and whose composition is
unknown, or holds a coupled element without a tagged state, refuses the
trial instead of being counted as zero. The above-ceiling refusal of S1a is
lifted, because the books now include the solid. Acceptance
(`tests/redox.rs`): the acid-starved HCl flask leaves 0.5 mmol MnO4-, no
Fe(II), Fe(OH)3 in the solid, and the electrons over solution plus solid
close to 1e-7 mol; the H2SO4 flask gives the same answer. The stand-down
announcement test now uses excess permanganate under a sealed headspace,
which still keeps the water ceiling.

### S2. Sodium nitrate decomposes to sodium metal, with no oxygen (bug) — FIXED (fix/nitrate-decomp-20261128)

Heating NaNO3 to 1335 °C reports NaNO2 and then 0.0117 mol liquid sodium.
No O2 or other gas is booked for either step. Real behaviour is
2 NaNO3 → 2 NaNO2 + O2. NaNO2 decomposes further only to Na2O and nitrogen
oxides, never to the metal. Generic fix: a nitrate-decomposition table
row per cation class, with the gas products and a no-metal-product guard.
Acceptance: about 5.9 mmol O2 from 1 g NaNO3, and no Na(l).

### S3. Heavy-metal nitrates do not decompose (missing reaction) — FIXED (fix/nitrate-decomp-20261128)

Cu(NO3)2 held at 1500 °C stays intact, with 0 kJ to chemistry. The
anhydrous salt is also drawn "white". Expected:
2 Cu(NO3)2 → 2 CuO + 4 NO2 + O2, black solid, brown gas. This could share
the S2 table: an alkali row gives nitrite + O2, and a row for other metals
gives oxide + NO2 + O2. Each needs reviewed onset temperatures.

Fix (S2 and S3): `kerotakis_core::nitrate_decomposition` holds one row per
cation class (group 1 except Li → nitrite + O2; noble metals → metal + NO2 +
O2; every other metal → oxide + NO2 + O2) and one cited onset and reaction
enthalpy per salt, from Stern, J. Phys. Chem. Ref. Data 1 (1972) 747 and the
registry's reviewed decomposition points: NaNO3 873 K, KNO3 923 K,
Cu(NO3)2 500 K, AgNO3 513 K, Pb(NO3)2 539 K. The reaction is paid from the
heat the vessel holds above the onset. The Gibbs route no longer maps the
nitrates and nitrites, and no longer offers an alkali metal as a product
unless the charge already holds that metal. KNO2 joins the registry.
Cu(NO3)2 is drawn blue-green (word-colour table). Pb(NO3)2 was refused with a
typed note because PbO was not a registry species. FIXED
(fix/open-gaps-20261130): PbO joins the registry (PubChem CID 14827
identity, CEA molar mass 223.1994 g/mol, HSDB beta density 9.6 g/mL, Cp
46.41 J/(mol K) at 298.15 K from the vendored CEA PbO(II-r) polynomial,
yellow per HSDB), and Pb(NO3)2 now decomposes to PbO + NO2 + O2 above
539 K and not below it (`crates/kerotakis-core/tests/nitrate_decomposition.rs`).

### S4. No haloform (iodoform) route (missing reaction and species) — FIXED (fix/haloform-indicators-20261128)

Ethanol with I2/KI/NaOH, warmed, gives no reaction and no CHI3. CHI3 is
not a species. Generic fix: a haloform family row (CH3CO– or CH3CH(OH)–
substrates, X2/OH-) plus a CHI3 registry row (yellow solid, sourced data).

### S5. Methyl orange has no acid-base colour; bromothymol blue colours off (wrong observation) — FIXED (fix/haloform-indicators-20261128)

Methyl orange stays "red" at pH 12.2, and the notice says it has no aqueous
mapping. Bromothymol blue is drawn orange at pH 1.75 and purple at pH 12.2,
where yellow and blue are expected. Generic fix: indicator table rows with
pKa and the two-form colours, using the existing phenolphthalein-style
indicator route.

Fix (S4 and S5): `kerotakis_core::haloform` holds one row per substrate
(propanone, propan-2-ol, ethanol), each a balanced overall equation checked
for atoms and charge; warm (editorial 50 °C onset) alkaline I2 gives CHI3 as
a yellow solid plus acetate (or, from ethanol, formic acid held molecular).
Methanol has no row and stays negative. CHI3 joins the registry (PubChem CID
6374, CIAAW mass, CRC/HSDB density 4.008 g/mL, HSDB colour "yellow", Kopp
Cp). Indicators: `Indicator::form_word` names the sourced acid colour below
the CRC transition range and the base colour above it, for every two-colour
indicator in the table; inside the range the computed hue is kept. Methyl
orange's pKa 3.47 now cites Sandberg et al., J. Phys. Chem. 76 (1972) 4023.
Still open: the mixed-band colour of an overdosed dye is still the
computed hue.

Notice — SCOPED (fix/open-gaps-20261130): methyl orange also raised "ionic solute without an
aqueous component mapping". No sound generic speciation exists: no vendored
database has a species for an organic dye anion, and booking a sulfonate as
sulfite or sulfate is formula arithmetic (see `extract_sulfite`). So any
solute with a row in `kerotakis_core::indicator` now gets a scoped
limitation instead (`not-modeled.indicator-dye-ions`, cause
ModelBoundary): the colour follows the indicator table from the solved pH,
and the dye's own ions are left out of the charge balance, ionic strength
and conductivity. The dye still counts as unrepresented for every
completeness certificate. Other unmapped salts (KIO3) keep the warning.
Test: `tests/unsupported_ionic.rs`.

### S6. No KNO3 crystallisation on cooling; cooling passes the freezing boundary (missing species) — CLOSED (fix/kno3-cooling-20261128)

25 g KNO3 in 20 g water stays fully dissolved down to −67.9 °C, still
"colourless and clear". A typed notice says that no validated KNO3 phase
exists. The −21.1 °C partial-freezing boundary is announced, but the
temperature then keeps falling with the liquid unchanged. Fix: a reviewed
KNO3 solubility phase (a data row). Separately, `cool` should stop or
refuse at the freezing boundary it announces.

Closed by two generic changes. (1) The crystallisation ledger admits the
reviewed Berkeley (1904) KNO3 measurement at runtime: no routed database
owns Niter, and llnl's Niter stays refused because it misses that
measurement by 51–74% without a concentrated-nitrate activity model. The
curve is used only inside its measured domain (binary K+/NO3−/water,
0.40–91.65 °C) at the routed Niter dissolution enthalpy, with the existing
typed refusals outside it. Any future salt gets the same treatment from one
curve row. A start that is already supersaturated now closes its ledger by
crystallising, which warms it. (2) `cool` stops at the partial-freezing
boundary (−21.1 °C) whenever the solution's freezing cannot be placed above
it, and says how much of the dose was not removed
(`not-modeled.cooling-stopped-at-freezing-boundary`). Tests:
`kerotakis-phreeqc/tests/kno3_cooling.rs` and `crystallisation_heat.rs`.
Still open: `add` dissolves a whole charge past saturation, as at t29's
−9.3 °C. The cool that follows now recovers the crystals.

### S7. Minor observations — MOSTLY FIXED (fix/sweep-minor-20261128)

- HCl added to sealed plain water raises the "acid and carbonate fizz"
  hazard. The only carbonate present is dissolved air CO2, so the hazard
  trigger needs a threshold. — FIXED: the safety screen's
  `GAS_RELEASING_GROUPS` table floors a *dissolved* gas-releasing group at
  what the solution can hold at one atmosphere (Henry's law, the registry's
  CO2 coefficient at the vessel temperature, times the liquid volume).
  Below it the gas stays in solution and no fizz is raised; solid
  carbonates are never floored.
- 0.05 mol CuSO4 in 50 mL water (1 M) precipitates 8.4 mmol chalcanthite,
  although 1 M is below its solubility (about 1.4 M). — CAUSE FOUND, OPEN:
  the solute load (~2 mol/kgw of ions, I ≈ 4) sends the solve to the Pitzer
  route, which cannot take it (the vendored pitzer.dat has no copper), so
  it falls back to wateq4f's Debye–Hückel activities far above their
  ~1 mol/kgw domain; the inflated ion activity product puts chalcanthite
  (and antlerite) above saturation. The step already says the phase amounts
  are outside the validated activity domain. No vendored database has a
  concentrated Cu–SO4 model (sit.dat has Cu+2 and Chalcanthite but no
  ε(Cu+2, SO4-2)), and the registry holds no sourced CuSO4 solubility, so
  the fix needs either a reviewed solubility row (with a curve route like
  `crystallisation::SolubilityCurve`) or a concentrated activity route; no
  number is invented here.
- When NaHCO3 is heated, −1.44 kJ "went into chemistry". The sign is
  inconsistent with an endothermic decomposition. — FIXED: the sign
  convention was right (positive = absorbed); the accounting was not. The
  curated row paid no reaction heat, so the vessel kept heat the
  decomposition should have absorbed, and the end contents' Cp·ΔT exceeded
  what was delivered. `curated::CURATED_REACTION_HEATS` now pays a cited
  heat for thresholded rows (NaHCO3: +91.60 kJ per reaction, NBS 1982),
  heat-limited above the threshold like the nitrate table.
- AgBr is drawn "yellow" rather than cream. Hot ZnO is not drawn yellow. —
  FIXED: a bright solid of yellow hue with saturation below 0.3 is named
  "cream" (AgBr; AgI stays yellow), and `appearance::THERMOCHROMIC_SOLIDS`
  holds temperature-dependent colours (ZnO yellow from 800 °C, where the
  cited source states the yellow non-stoichiometric phase), used by both the
  words and the scene.
- Gas tests on an open beaker answer "nothing to test, collect over a
  sealed vessel". This is correct and typed, and is noted here only so that
  scripts seal first.
- Regression of #941 — FIXED: withholding the metal nitrates from CEA made a
  nitrate-and-fuel charge unmappable, so KNO3 + sugar stopped burning. The
  nitrates and nitrites are now fuel-gated (`CEA_FUEL_GATED`): CEA takes
  them beside a fuel (`combustion::holds_fuel`), and the nitrate table keeps
  the salt heated alone.

## 2026-12-01 sweep

Thirty own-design experiments in families the earlier sweeps did not
cover: thiosulfate/acid turbidity, peroxide/iodide, ester saponification,
alcohol and methane combustion, weak-acid metal attack, carbonate
titration to a methyl-orange endpoint, antacid neutralisation, retrograde
Ca(OH)2 solubility, NaCl saturation, Fe(OH)2, iron in HCl, copper in
silver nitrate, halogen displacement, CaCl2 dissolution heat, sulfate and
sulfide precipitation tests, amphoteric Al(OH)3, iodide electrolysis, a
Mg|Cu cell, salt hydrolysis pH (Na2CO3, NH4Cl, NaOAc), yeast fermentation,
ethanol/water distillation, iron + sulfur, chlorate + MnO2, sodium in
water, acid-concentration comparison on marble, and dehydrating blue
copper sulfate. Predictions were written before any run. Each script was
posted once to the production API at revision `32325a1c` (engine binary
sha256 `782b8dc7…`); two combustion scripts were rerun with corrected
amounts after the first runs were (correctly) oxygen-starved or below the
lower flammability limit, and two heating scripts were rerun in a crucible.

Tally: 22 pass, 1 partial (correct dehydration, but an atom-balance bug
on further heating), 7 fail. Verdicts: 45 MATCH, 9 ENGINE_DISCREPANCY,
1 UNSUPPORTED.

Passes include sulfur turbidity from thiosulfate, iodine from acidified
peroxide, NaCl saturation (4.4 g left over, −5.6 K), CaCl2 warming
(+17.9 K), retrograde Ca(OH)2 on heating, Fe(OH)2, Cu/Ag displacement,
BaSO4, PbS, Al(OH)3 dissolving in excess base, a 2.71 V Mg|Cu cell, salt
hydrolysis pH within 0.4, Na2CO3/HCl endpoint at 20.0 mL, Mg in acetic
acid, sodium in water, methane combustion (and refusal below 5 % methane),
and distillation enrichment from 5.8 to 25.5 mol % ethanol.

Gaps, most impactful first:

### D1. CuSO4 decomposition loses an oxygen atom (wrong quantity, bug) — FIXED

Heating CuSO4·5H2O dehydrates it correctly (5 H2O per formula unit, white
anhydrous salt). Heated further, part of the CuSO4 becomes CuO + SO2 with
no O2 or SO3 booked, so one O atom per formula unit disappears — the same
class of bug as the earlier NaNO3 decomposition. Generic fix: a
sulfate-decomposition table like `nitrate_decomposition` (one row per
cation class: oxide + SO3, or oxide + SO2 + ½ O2 above the cited
equilibrium; cited onset and enthalpy per salt), plus an atom-balance
assertion on every thermal decomposition event. Acceptance: O conserved to
1e-12 mol; no decomposition below the cited onset.

FIXED (fix/sweep-a-20261201): the O2 was not destroyed but folded into the
Gibbs route's air reservoir, whose species were never reported. New
`salt_decomposition` table (sibling of `nitrate_decomposition`, one cited
row per salt): CuSO4 = CuO + SO2 + 1/2 O2, ΔH° 317.86 kJ (Stern & Weise,
NSRDS-NBS 7, 1966, p. 12-13), onset the registry's reviewed 873 K. CuSO4 is
fuel-gated out of CEA like the nitrates, and CEA now reports the net gain of
an air species instead of skipping it. Every row of both tables passes one
`balanced` check, in a test and again at run time before anything moves.

### D2. Anode product ignores halides other than chloride (wrong quantity) — FIXED

Electrolysing 0.1 M KI at 0.5 A for 600 s gives H2 at the cathode
(correct) but O2 at the anode; the iodide is untouched. Iodide (E° 0.54 V)
and bromide (1.07 V) are oxidised before water in practice. Generic fix: one
anode table row per oxidisable anion (standard potential + cited
overpotential/concentration rule), the same table that already chooses
Cl2 for brine; product I2/I3− or Br2 by Faraday. Acceptance: ~1.55 mmol I2
for this charge; dilute sulfate still gives O2.

FIXED (fix/sweep-a-20261201): `displacement::ANODE_ANIONS` (I-, Br-, Cl-),
ordered by the E° of their `halogen_redox::HALVES` rows (0.54, 1.10,
1.36 V); the lowest halide with enough moles for the charge is oxidised,
else water. Iodine and bromine stay dissolved; chlorine still bubbles.
Overpotential and concentration effects are not modelled.

### D3. Ester saponification gated by an editorial temperature floor (refusal that should work) — OPEN

Ethyl acetate + NaOH (0.1 M each) is declined: "needs at least 323.1 K".
Alkaline ester hydrolysis runs at room temperature (second order, half-life
of minutes at 0.1 M). Generic fix: replace the temperature gate of the
`alkaline-ester-hydrolysis` family by a sourced Arrhenius rate row per
ester (k and Ea from the primary kinetics literature); keep the gate only
where no rate row exists, and then say so. Acceptance: ester consumed and
pH falling within 30 min at 25 °C.

### D4. Iron in dilute HCl refused by the hydrogen-overpotential rule (refusal that should work) — OPEN, extends G3

0.2 M HCl leaves iron filings untouched ("kinetically blocked …
overpotential about 0.40 V"). Iron (and zinc, G3) visibly fizz in dilute
acid on a lesson timescale. Generic fix: a per-metal sourced corrosion-rate
row (exchange current / Tafel slope or measured dissolution rate in
1 M HCl), applied by the clock, instead of a binary overpotential veto.
Acceptance: Fe2+ and H2 appear within 30 min, pale green solution, no Fe3+.

### D5. Glucose is not fermented by yeast, silently (missing reaction) — OPEN

Glucose + dry yeast for 24 h: nothing happens, and no notice says why.
The fermentation lane accepts sucrose only, and the dry-yeast material is a
catalase surrogate. Generic fix: a fermentable-substrate table
(sucrose, glucose, fructose, maltose; stoichiometry to ethanol + CO2,
sourced rate scaling), the yeast material carrying fermentation activity,
and a typed not-modelled notice whenever yeast meets an unlisted sugar.
Acceptance: ethanol and CO2 from glucose; lactose gives the notice.

### D6. No metal + sulfur synthesis (missing reaction) — OPEN

Iron + sulfur heated in a crucible gives Fe3O4 and SO2 from the air and
no FeS, then an adiabatic 2790 K. Generic fix: a sulfide-synthesis table
(Fe, Zn, Cu, Mg rows; cited ignition temperature and formation enthalpy;
FeS, ZnS, Cu2S products), run before open-air oxidation when the metal and
sulfur share a charge. Acceptance: ~10 mmol FeS, exothermic, no SO2 when
sulfur is not in excess.

### D7. Bromine from displacement drawn colourless and booked as a separate liquid (wrong observation) — OPEN

Cl2 + KBr makes 1 mmol Br2 in 50 mL — below its aqueous solubility — but
it is booked as a separate liquid phase and the look says "colourless and
clear". Generic fix: the halogen partition uses Br2's sourced solubility
(as for I2), and the word-colour table gets a sourced Br2(aq) colour
(yellow-orange). Acceptance: Br2 aqueous, liquid drawn yellow-orange.

### D8. Missing species: KClO3 (missing species) — FIXED

KClO3 is not a registry species, so the classic oxygen preparation with
MnO2 is refused at parse. Fix: a registry row with sourced identity, molar
mass, density, Cp and formation enthalpy, plus a chlorate decomposition row
(KCl + 3/2 O2, MnO2-catalysed onset cited) in the same table as D1.

FIXED (fix/sweep-a-20261201): registry row (PubChem CID 6426889 identity,
CIAAW molar mass, density 2.338 g/mL from Stern 1974 Table 2.80, Cp
99.8 J/(mol K) from PubChem; no vendored thermochemical record exists), DE/FR
and web names, strong-oxidiser safety row. Decomposition row KClO3 = KCl +
3/2 O2, ΔH° −45.41 kJ from Stern's formation enthalpies; onset 480 °C, 350 °C
with MnO2 (Martins, Fernandes & Mojumdar, J. Therm. Anal. Calorim. 119
(2015) 831). The perchlorate intermediate and the melting point are not
claimed; no standard formation enthalpy is stored on the row.

Follow-up (fix/kclo3-fuel-20261201), KClO3 heated WITH a fuel: before,
charcoal or sulfur with chlorate did nothing on `ignite` (NASA CEA has no
KClO3 record, so the Gibbs route declined the whole charge, and the
decomposition table stands down beside a fuel); only the potassium flame
colour was shown. Sugar burned in the room's air while the chlorate sat
untouched. Now any decomposition-table salt with no NASA record enters the
Gibbs charge, beside a fuel and above its cited onset, as its row's
products, priced by the row's cited enthalpy (ΔCp of the decomposition taken
as zero, as the row already assumes); below the onset the route refuses with
`not-modeled.oxidiser-below-onset` (no reviewed ignition temperature for the
mixture). The curated combustion route (sugar, paraffin, paper) releases the
salt's oxygen from its onset before it burns. Still open: nitrates beside a
curated fuel (KNO3 + sugar) take the same path as chlorate did (the sugar
burns in air, the nitrate is untouched); a spark in a sealed vessel stays at
room temperature, below every onset.

Follow-up 2 (fix/oxidiser-fuel-followup-20261201): the nitrate table now
releases its oxygen beside a curated fuel through the same hook (KNO3 +
sugar), heat-limited from its cited onset. A spark in a closed vessel with an
oxidiser salt below its onset says `not-modeled.oxidiser-spark-local-temperature`:
no sourced local flame temperature at the salt exists in the lab, so the salt
keeps its oxygen. Mixture ignition temperatures: the lead is Hosseini,
Pourmortazavi & Hajimirsadeghi, Combust. Flame 141 (2005) 322-326 (DTA of
sucrose with KClO3/KClO4); its numbers were not read from the paper, so no row
was added and the below-onset refusal stays. Red phosphorus: not a registry
species, so it is refused at parse as an unknown substance; no sourced
datum was added.

### D9. Minor text issues (misleading text) — FIXED

- The water-reactive hazard for sodium shows real-world text about
  quicklime (CaO). Fix: per-substance real-world text in the hazard table
  row, not per rule.
- During a titration with methyl orange, the indicator-dye limitation
  notice is repeated at every increment (~40 times). Fix: emit each
  limitation once per titrate command (dedupe by key).
- Look reports "bubbles of gas rising" when only 2 µmol O2 formed from slow
  peroxide decomposition. Fix: a visibility floor for the bubbling clause
  (gas flux per liquid area), as the safety screen's dissolved-gas floor.
- An oxygen-free sulfide/lead mix warns of supersaturation against
  elemental sulfur (SI +27). Fix: suppress redox-implied phases whose
  oxidation state is not reachable without an oxidant in the charge.
- The look text says "in the beaker" for a crucible. Fix: name the vessel
  by its label.
- Phenolphthalein in base is drawn "purple"; its sourced base colour is
  pink. Fix: use `Indicator::form_word` above the transition range here too.

FIXED (fix/sweep-a-20261201), all six: the water-reactive real-world text is
chosen by the substance (reactive metals vs quicklime); the titration keeps
one copy of each identical limitation notice; "bubbles rising" needs 0.1 mL
of gas (`appearance::BUBBLES_VISIBLE_ML`, editorial); phases whose
dissolution moves electrons are not reported as supersaturated unless the
solve pinned its own pe (`PhaseInfo::electrons`); a dry crucible, flask,
tube or cylinder is named by its kind (`in-vessel` terms, DE/FR); a
one-colour indicator names its sourced coloured form, and phenolphthalein's
base colour is pink.

Not defects: an ethanol flame in a closed jar stops at ~16 % O2 (candle-jar
behaviour); 4.7 % methane is correctly refused as below its lower
flammability limit; 1 M CuSO4 precipitating chalcanthite is the known
open item in S7.

## 2026-12-01 sweep — batch B status

The D-numbered entries are listed in the 2026-12-01 sweep section.

- **D3 FIXED.** A family record can carry `rate_rows` (`family::RateRow`), sourced
  second-order k at 298.15 K plus an Arrhenius Ea. A row replaces the temperature gate
  for its ester. The family fires when the limiting reagent's half-life, at the vessel's
  temperature and concentrations, is within 30 min, and otherwise declines with
  `family-gate.rate-row-too-slow`. The ethyl acetate row is k = 0.1120 L mol⁻¹ s⁻¹ and
  Ea = 11.56 kcal/mol (Tsujikawa & Inoue, Bull. Chem. Soc. Jpn. 39 (1966) 1837). Esters
  without a row keep the 323.15 K gate.
- **D4 FIXED for iron and zinc (G3 FIXED).** Acid-dissolution rows in `kinetics::REGISTRY`
  are found by shape. Their sources:
  - Fe row: Diki et al., J. Electrochem. Sci. Eng. 11 (2021) 97.
  - Zn row: Pesha et al., J. Anal. Pharm. Res. 12 (2023) 60, blank weight-loss rate in
    1.0 M HCl at 318 K and Ea 30.85 kJ/mol; room temperature is an Arrhenius
    extrapolation. The codex lesson `charging-fights-the-series` (EN/DE/FR) now waits ten
    minutes and teaches the slow dissolution with hydrogen instead of quoting the refusal.
    Zinc in vinegar keeps the veto (weak-acid proton boundary).

  Metals without a row keep the overpotential refusal word for word.
- **D5 FIXED.** `FERMENTABLE_SUGARS` has rows for sucrose, glucose, fructose and maltose
  (Barnett 1976). Starch, cellulose and the lactose in milk solids give the typed notice
  `not-modeled.yeast-unfermented-sugar`. Each sugar uses the recipe's sucrose-fitted rate
  fraction, because no sourced rate per sugar was found.
- **D6 PARTIAL.** `sulfide_synthesis` table with Fe, Zn, Cu and Mg rows (cited ignition
  temperatures and formation enthalpies). It runs ahead of open-air oxidation for a dry
  charge of metal plus sulfur.
  - Zn → ZnS, Fe → FeS and Cu → Cu2S work end to end. FeS (troilite) and Cu2S
    (chalcocite) are registry rows: PubChem identities, CEA molar masses, Robie &
    Hemingway 1995 Cp and density, HSDB / Handbook of Mineralogy appearance.
  - MgS is still not a registry species: no Cp at 298.15 K (the vendored CEA record
    starts at 300 K, Robie gives no temperature table) and no sourced appearance for
    the bench product (only meteoritic niningerite in reflected light). The Mg row gives
    the typed "product missing" notice instead of burning the pair.
  - Still open: the Fe and Cu ignition temperatures are weakly sourced (NIMS DSC pages)
    and need review.
- **D7 FIXED.** Condensed products of the potential-redox route now dissolve at birth up
  to their reviewed solubility (`solve::aqueous_room`). Br2 uses its existing HSDB row
  (33.6 g/L) and is drawn with the existing Br2 optics row (yellow-orange).

## 2026-12-02 sweep

Thirty own-design experiments in families the earlier sweeps did not
cover: copper ammine and iron thiocyanate colours, silver chromate,
dichromate and ethanol, permanganate and oxalic acid, vitamin C and iodine,
calcium/potassium in water, MgO and SO2 in water, a sealed H2/O2 and a
propane explosion, heating NH4Cl, Mg(OH)2 and gypsum, NaOH electrolysis,
Zn|Ag and Cu concentration cells, an iodine clock, PbCl2 hot/cold
solubility, CuSO4 crystallisation on cooling, KCl dissolution, diluting
sulfuric acid, bromine water and cyclohexene, iodine into hexane,
evaporating brine, H3PO4 and NH3 titrations, hydrogen over hot CuO, and a
CuSO4 spectrophotometer reading. Predictions were written before any run.
Each script was posted once to the production API at revision `ddc1d7d8`
(engine binary sha256 `bcf718d5…`); one script (evaporation) was rerun
because it omitted the required fraction.

Tally: 18 pass, 5 partial, 3 fail, 4 typed refusals.

| ID | Experiment | Verdict | Note |
| --- | --- | --- | --- |
| C01 | CuSO4 + excess NH3 | partial | 82 % of the Cu precipitates as Cu(OH)2 at 0.2 M NH3; deep blue clear solution expected (E1) |
| C02 | FeCl3 + KSCN | pass | red |
| C03 | K2CrO4 + AgNO3 | pass | 0.99 mmol red Ag2CrO4 |
| C04 | Dichromate + ethanol | fail | acidified dichromate drawn blue (E2, fixed); acetaldehyde missing, typed refusal |
| C05 | KMnO4 + oxalic acid | pass | 5 mmol CO2, colourless; equation written with OH- in acid (E9) |
| C06 | Vitamin C + iodine | pass | decolourised, dehydroascorbic acid |
| C07 | Ca + water | pass | 5 mmol H2, pH 12.3 |
| C08 | K + water | pass | 2.5 mmol H2, pH 12.5 |
| C09 | MgO in water | pass | pH 10.4 |
| C10 | SO2 in water | pass | pH 2.19 |
| C11 | Sealed H2/O2 spark | pass | 4 mmol water, burst stated as adiabatic bound |
| C12 | Heating NH4Cl | partial | sublimes as NH4Cl molecules, not NH3 + HCl (E5) |
| C13 | Heating Mg(OH)2 | pass | 10 mmol MgO + water |
| C14 | NaOH electrolysis | pass | H2 1.55 / O2 0.78 mmol |
| C15 | Zn\|Ag cell | pass | 1.53 V |
| C16 | Cu concentration cell | pass | 0.034 V (1 M side precipitates chalcanthite, known S7) |
| C17 | Iodine clock | partial | final blue-black right, but acid decomposes the thiosulfate to sulfur before iodine reaches it (E6) |
| C18 | PbCl2 hot vs cold | refused | PbCl2 is not a registry species (E7) |
| C19 | CuSO4 crystallising on cooling | partial | crystals on cooling, but the hot step overshoots to 146 °C and the solver fails at the boil (E8) |
| C20 | KCl dissolving | pass | −5.5 K |
| C21 | Diluting H2SO4 | fail | no temperature change at all (E3, fixed) |
| C22 | Bromine water + cyclohexene | refused | cyclohexene not a registry species; no alkene addition (E7) |
| C23 | Propane combustion | pass | 3 mmol CO2, 4 mmol water |
| C24 | Iodine into hexane | partial | layers form, iodine stays drawn in the water (E4, notice added) |
| C25 | Evaporating brine | pass (rerun) | 70 mmol NaCl crystals |
| C26 | H3PO4 + NaOH | pass | 20.0 mL to pH 9.5 |
| C27 | NH3 + HCl | pass | 20.0 mL to pH 5.3 |
| C28 | H2 over hot CuO, sealed | refused | sealed boundary not modelled by the open-air thermal route (typed) |
| C29 | CuSO4 absorbance | refused | "no absorption spectrum for copper sulfate": the CuSO4° ion pair has no row (E10) |
| C30 | Heating gypsum | fail | gypsum unchanged at 1500 °C, no notice (E4b, notice added) |

### E1. Copper ammine loses to Cu(OH)2 at 0.2 M ammonia (wrong quantity) — OPEN

1 mmol CuSO4 + 10 mmol NH3 in 50 mL precipitates 0.82 mmol Cu(OH)2 (pH
10.0); classrooms see a clear deep-blue solution. The solid is in
equilibrium with the USBM IC 9429 ammine constants the speciation uses
(effective log β4 ≈ 11.8 here) and wateq4f's Cu(OH)2; the outcome is
sensitive to which β4 (10^11.8–10^13 in the literature) and which Cu(OH)2
solubility are used. Needs a reviewed, consistent constant set, not a
patch.

### E2. Acidified dichromate speciated as Cr(III) and drawn blue (bug) — FIXED

K2Cr2O7 in dilute H2SO4 or HCl: the ledger keeps Cr(VI), but PHREEQC's
speciation at the air's pe (≈ 20) puts 97 % of the chromium in Cr+3 and
CrSO4+, and the eye draws Cr(III) blue instead of orange. In neutral water
it was right. Cause: `fast_redox_pin_block` only synthesised the
state-holding pin when the element's primary master is a bare cation;
minteq.v4 writes chromium's primary as `CrO4-2`, so chromium got no pin.
Fix (generic, every database and element): `pin_equation` balances any
master holding one atom of the element with O and H against any such
primary (`CrO4-2 + 6 H+ + 3 e- = Cr(OH)2+ + 2 H2O`), and the primary's
own state comes from the tagged master of the same species. Cation
primaries produce exactly the old equations.

### E3. Diluting a neat liquid acid releases no heat (silent omission) — FIXED

0.05 mol H2SO4 (98 %) into 50 mL water stays at 25.0 °C (expected about
+20 K); HNO3 likewise, although HNO3 already carried a reviewed −33.26
kJ/mol. The enthalpy ledger priced a stocked liquid like the already
dissolved acid (as its ions), so dilution was free. Fix: a liquid whose
standard phase is liquid and which has a `DISSOCIATION` row and a registry
dissolution enthalpy is priced like a solid, its ions less the enthalpy of
dissolution. New registry datum: H2SO4(l) → 2 H+ + SO4-2, −95.28 kJ/mol
(Wagman et al. 1982, −909.27 − (−813.989)). HCl, stocked as the
concentrated aqueous reagent with no reviewed datum, keeps the ions-only
price.

### E4. Silent no-ops at a model edge (silent omission) — FIXED as typed notices

- **a. Two liquid layers.** Iodine + hexane + water forms layers, but the
  iodine stays drawn in the water (orange) and 0.13 mmol stays solid. The
  layers exchange solutes only on `drain`/`extract`. Now every solute with
  a distribution coefficient (empirical row or UNIFAC) gets
  `not-modeled.layer-partition-on-drain`. Still open: in-vessel
  equilibrium partition and dissolving the solid into the organic layer.
- **b. Hydrates that cannot be taken apart.** Gypsum (dehydration 180 °C
  reviewed, but no anhydrous CaSO4 species) and cobalt nitrate
  hexahydrate (no dehydration datum) stayed hydrates at 1500 °C with no
  notice. Now `not-modeled.dehydration-anhydrous-missing` or
  `not-modeled.dehydration-temperature-unsourced` (above 100 °C,
  editorial) for any hydrate outside `phase_route::hydrate_pairs`.
  Adding an anhydrite row (Robie & Hemingway 1995) would turn gypsum into
  a real dehydration; not done here.

### E5. Ammonium chloride sublimes as molecules (documented limitation) — OPEN

The vapour is NH3 + HCl recombining on the cold wall. `phase_route`
states this in its module docs but emits nothing to the learner. Generic
fix: a dissociative-sublimation row (cited enthalpy, products) in the
salt-decomposition table, with recombination on cooling.

### E6. Iodine clock ordering (wrong mechanism) — OPEN

All 0.1 mmol thiosulfate is decomposed by the acid to sulfur and SO2 over
the wait, because the kinetic interval runs the slow thiosulfate–acid rate
before the instantaneous I2 + S2O3^2- reaction gets the iodine. The end
state (blue-black) is right, the delay and the sulfur are not. Needs
instantaneous reactions interleaved with the clock.

### E7. Missing species (typed refusals) — OPEN

PbCl2 (cotunnite exists in wateq4f/minteq; without a registry solid
Pb(NO3)2 + HCl precipitates nothing), cyclohexene and its dibromide (no
alkene addition route), acetaldehyde (dichromate oxidation of ethanol
refuses by name), anhydrous CaSO4.

### E8. Concentrated CuSO4 heated past its boil (numerical) — OPEN

20 g CuSO4 in 50 mL heated with 15 kJ reports 146 °C and
`solver_failed` (coupled temperature not converged). The boiling plateau
of the concentrated solution is not held.

### E9. Wording — OPEN

Permanganate/oxalate in sulfuric acid is written
`2 KMnO4 + 5 H2C2O4 → 2 Mn2+ + 2 K+ + 10 CO2 + 2 H2O + 6 OH-`; in acid
the balancing species should be H+ on the left.

### E10. Ion-pair spectra (typed refusal) — OPEN

The spectrophotometer refuses CuSO4 solution because the CuSO4° ion pair
has no `complex_optics` row. Outer-sphere sulfate/nitrate ion pairs of a
coloured aqua ion could take that ion's spectrum (a `LikeIon` rule over
formula decomposition instead of per-pair rows), except where the ligand
changes the colour (Fe(III) sulfato complexes).

## 2026-12-02 sweep D

Production `599b203b` (PR #956). Batch-C reruns first, then 30 new
experiments, each run once against the production API, forecasts written
before the run. Raw responses, forecasts and summaries are kept privately
next to the earlier batches.

### Batch-C reruns on 599b

| id | experiment | verdict |
|---|---|---|
| C04 | acidified dichromate + ethanol | HOLDS: Cr(VI) stays as HCrO4- / Cr2O7 2-, drawn orange; the oxidation itself is still refused by name (no acetaldehyde, E7) |
| C21 | diluting sulfuric acid | HOLDS: 25.0 → 47.85 °C for 0.05 mol into 50 mL |
| C30 | heating gypsum | HOLDS: typed `no-reviewed-datum` dehydration notice; gypsum still shown at 1500 °C (anhydrite row still missing) |

### Verdicts

| id | experiment | forecast | verdict |
|---|---|---|---|
| D01 | NaOH pellets in water | ≈ +10 K, pH ≈ 13.9 | PASS (+10.7 K, pH 13.5 at I = 1) |
| D02 | NH4NO3 cold pack | ≈ −10 K | PASS (−12.3 K) |
| D03 | CuSO4 + NaOH | blue Cu(OH)2 ≈ 1 mmol | PASS |
| D04 | FeCl3 + NaOH | rust-brown Fe(OH)3 1 mmol | PASS (composition); heat typed as unpriced |
| D05 | CaCl2 + Na2CO3 | white CaCO3 | PASS |
| D06 | MgSO4 + NaOH | white Mg(OH)2 | PASS |
| D07 | AgNO3 + NaOH | brown Ag2O 0.5 mmol | FAIL → FIXED (F1): solution stayed clear, Ag2O had no registry solid |
| D08 | iron nail in CuSO4 | Cu plated, Fe2+ | PASS chemistry; heat notice contradicts the temperature (G-D3) |
| D09 | Mg ribbon in CuSO4 | Cu plated, warm | PASS chemistry; same notice (G-D3) |
| D10 | neutralisation by pouring | ≈ +6.5 K, pH 7 | NOT RUN: `pour` is outside the API command subset (HTTP 422) (G-D9) |
| D11 | citric acid + baking soda | fizz, cooling | PARTIAL: 11.4 mmol CO2 (rest dissolved), −1.7 K; citrate dissolution heat typed as unpriced |
| D12 | limewater + CO2 dose | CaCO3 | PASS |
| D13 | washing soda + slaked lime | CaCO3, pH ≈ 13 | PASS |
| D14 | magnesium burns | MgO, very hot | PASS |
| D15 | heating KMnO4 | K2MnO4 + MnO2 + O2, splint relights | FAIL: KMnO4 unchanged at 1500 °C, silently (G-D1) |
| D16 | heating Cu(OH)2 | black CuO | FAIL: 3 kJ drives 1 g to the 1773 K burner ceiling, CuO → Cu2O + O2, melt drawn "colourless and clear" (G-D2) |
| D17 | Al in HCl | H2, Al3+ | TYPED REFUSAL: aluminium outside the activity series (G2) |
| D18 | electrolysis of CuCl2 | Cu + Cl2 1.55 mmol | PASS |
| D19 | iron–copper cell | ≈ 0.78 V | NOT RUN: script error (second beaker never created) |
| D20 | Fischer esterification | ester at K = 4 | PARTIAL: K = 4 extent booked, 2 mmol catalyst acid reported as a concentrated-acid medium, then 3 kJ boils every volatile off |
| D21 | Na2SO3 + HCl | SO2, choking smell | PASS (SO2 stays dissolved at this scale) |
| D22 | bleach + HCl | Cl2, hazard | PARTIAL: hazard and Cl2 right, but all 5 mmol leaves as gas and the liquid is colourless (G-D5) |
| D23 | KI catalyses H2O2 | O2, warm | PARTIAL: 3.1 mmol O2 in 5 min, +2.3 K; open beaker still lists O2 gas while the splint says the gas left (G-D4) |
| D24 | (NH4)2SO4 + warm NaOH | NH3, litmus blue | FAIL → FIXED (F2): unknown species |
| D25 | salted water boils | ≈ 101.0 °C | PASS (100.95 °C) |
| D26 | salted water freezes | ≈ −3.4 °C onset | FAIL: freezing onset −2.24 °C for 1.0 mol/kg NaCl (G-D6) |
| D27 | Ba(OH)2 + H2SO4 | BaSO4, pH 7 | PASS |
| D28 | H2O2 oxidises acidified Fe2+ | Fe3+ | FAIL: nothing happens, silently; H2O2 booked as a separate liquid (G-D7) |
| D29 | ZnO in NaOH | zincate | UNCLEAR: 1.9e-5 mol dissolves; needs a solubility check against the database (G-D8) |
| D30 | sugar dissolves | clear, slight cooling | PASS (dissolution heat typed as unpriced) |

Summary: 16 PASS, 2 FAIL fixed here, 4 FAIL open, 4 PARTIAL, 1 unclear,
1 typed refusal, 2 not run (one API subset, one script error).

### F1. Silver oxide had no registry solid (missing species) — FIXED

wateq4f defines `Ag2O` and reported SI +6.9, but the crosswalk had no
registry solid of that composition. New registry row `Ag2O` (PubChem
CID 9794626; Cp 65.86 J/(mol K) and ΔfH −31.05 kJ/mol from NBS/Wagman
1982, cross-checked against wateq4f's own ΔH; density flagged as
secondary). The crosswalk then finds the phase by composition, no code.
A cited decomposition row joins `salt_decomposition`:
Ag2O = 2 Ag + 1/2 O2 from 350 °C (Herley & Prout 1960), +31.05 kJ.
Newly enabled: Tollens reagent preparation step (AgNO3 + NaOH, then
ammonia); heating silver oxide to silver and oxygen (glowing splint in a
sealed tube); silver(I) with KOH or limewater.

### F2. Ammonium sulfate unknown (missing species) — FIXED

Registry row `(NH4)2SO4` (PubChem CID 6097028; Cp 187.49 J/(mol K) and
dissolution enthalpy +6.57 kJ/mol from NBS/Wagman 1982 cr and ai rows;
HSDB density). It is also a dissociation row in the heat ledger and an
ammonia weak buffer in the strong-reserve table. Newly enabled: ammonium
sulfate + NaOH releasing ammonia; the acidity of a fertiliser solution;
the sulfate test with BaCl2 on a fertiliser.

### G-D1. Permanganate does not decompose on heating (missing reaction) — TYPED REFUSAL (sweep E)

2 KMnO4 = K2MnO4 + MnO2 + O2 needs a K2MnO4 registry row (PubChem CID
160931) and a `salt_decomposition` row (onset about 240 °C; ΔH from the
NBS formation enthalpies). Until then the heated salt should carry the
same typed notice the hydrates now get, rather than nothing. The gas test
also says "gas left as it formed" when no gas formed.

### G-D2. Crucible heating drives small charges to the burner ceiling (model boundary) — PARTLY FIXED (sweep E)

3 kJ into 1 g of Cu(OH)2 heats it to 1773 K, so CuO goes on to Cu2O + O2
and melts; the melt is drawn as a "colourless and clear" liquid and gets
`no-solver` for "copper(I) oxide in contact with liquid". The heat dose is
the script's, but a molten oxide needs its own appearance, and the
"in contact with liquid" check should not treat a melt of the same
substance as a solvent.

### G-D3. Displacement heat notice contradicts the thermometer (misleading text) — FIXED (sweep E)

Fe or Mg in CuSO4: the aqueous tail says "Cu changed amount and has no
reviewed enthalpy ... the temperature stays where the step began", then
the temperature rises by the displacement module's own Hess sum (+1.5 K,
+5.1 K, both about right). Copper metal is an element in its standard
state; the notice should not fire for a mover another route has already
priced.

### G-D4. Kinetic gas stays in an open beaker (bug) — OPEN

The iodide-catalysed peroxide decomposition deposits O2 as a gas portion
in an open vessel (`apply_coupled_extents` deposits every product), so
the bench lists 3.1 mmol O2 while the splint test says the gas left. A
gaseous kinetic product in a vessel that does not own its headspace
should leave with a `gas_evolved` event.

### G-D5. Bleach + acid sends all chlorine out as gas (wrong quantity) — OPEN

5 mmol Cl2 in 50 mL is about the solubility at 1 atm (≈ 0.09 mol/L), so
most should stay as chlorine water (pale yellow-green). The curated row
evolves it all.

### G-D6. Freezing-point depression too small for NaCl (wrong quantity) — OPEN

Onset −2.24 °C at 1.0 mol/kg NaCl, against about −3.4 °C (osmotic
coefficient ≈ 0.93, i = 2). The boiling side is right (+0.95 K), so the
freezing route probably uses a different activity of water. The step also
says "water changed amount and has no reviewed enthalpy", though the
fusion enthalpy is in the registry.

### G-D7. Peroxide does not oxidise iron(II) (missing reaction) — FIXED (sweep E)

Fe2+ + H2O2 in sulfuric acid stays Fe2+, with no notice, and H2O2 is
booked as a liquid phase beside the water. Needs H2O2 as an aqueous
oxidant couple (it already is one for iodide) for any reductant with a
lower potential.

### G-D8. Zinc oxide in alkali (needs review) — NOT A BUG (sweep E)

Only 1.9e-5 mol of 1 mmol ZnO dissolves in 0.2 mol/L NaOH. Compare with
the zincate constants in the routed database before calling it a bug.

### G-D9. `pour` is not in the API command subset (API boundary) — FIXED (sweep E)

Mixing two prepared solutions is the usual way to measure a
neutralisation heat; the API rejects the script with HTTP 422.

## 2026-12-02 sweep E

Production `c5444016` (PR #958). First the sweep-D gaps were worked, then 30
new experiments were run once each against the production API, forecasts
written before the run. Raw responses, forecasts and summaries are kept
privately beside the earlier batches. Fixes below are on branch
`fix/sweep-e-20261202` and are not yet deployed, so the verdicts are those of
`c5444016`.

### Sweep-D gaps

| gap | status | what was done |
|---|---|---|
| G-D1 KMnO4 heating | typed refusal | No K2MnO4(cr) formation enthalpy in the NBS tables (only K2MnO4 in KOH solution, PDF p. 357), so no cited row is possible. Generic: any dry solid above its registry `decomposition_k` with no route (salt row, nitrate rule, curated thermal row) gets `not-modeled.decomposition-unsourced`. The open-vessel gas-test refusal no longer claims a gas formed. |
| G-D2 molten oxide | partly fixed | A liquid made only of melted solids with no spectrum is described as "a melt of X; the colour of the melt is not recorded" (`look.melt-colour-unrecorded`). A solid beside only its own melt is no longer "in contact with liquid: no solver". The 1773 K burner ceiling itself is the script's dose, unchanged. |
| G-D3 displacement heat notice | fixed | When an earlier route in the step paid heat, the aqueous remainder notice names only the still-unpriced movers (`not-modeled.aqueous-heat-unpriced-remainder`) and no longer says the temperature stayed put. |
| G-D4 kinetic gas in open beaker | open | A fix (open-vessel kinetic gases leave with `gas_evolved`) broke the peroxide lessons' frozen behaviour, the codex claim `the-oxygen-is-counted-but-never-seen`, the peroxide heat-basis tests and a perturbation test; reverted. Needs the foam/heat-basis contracts revised together with the boundary change. |
| G-D5 bleach + acid Cl2 | open | Routing curated Cl2 through the Henry-partitioned chlorine pool (`chlorine::emit_chlorine`) gave pH 2.2 and broke the codex claim `bleach-and-acid` (pH 6.8–7.1) and two chlorine tests; reverted pending a review of those claims. |
| G-D6 NaCl freezing onset | open | Freezing and boiling already share the water activity; the scene's liquidus is −3.49 °C (Pitzer a_w 0.9667). The onset is read from a speciation solved at the supercooled trial temperature (−3.4 °C for a 12 kJ cool, −2.2 °C for 40 kJ). A ledger change treating ice as solvent made the aqueous/ice loop stop settling (partial_freezing, aq-099, th-005); reverted. Fix belongs in `equilibrate_phase_coupled`: read the activity at the liquidus. |
| G-D7 H2O2 + Fe2+ | fixed | H2O2/H2O (E° 1.776 V, CRC/Vanýsek) is an oxidant of the potential-driven redox table with a cited H2O2 + 2 Fe2+ + 2 H+ row; peroxide/iodide stays with the kinetic clock. Further reductants are data rows. |
| G-D8 ZnO in NaOH | not a bug | wateq4f Zincite log K 11.14 (ΔH −21.86 kcal) with Zn(OH)3−/Zn(OH)4 2− at pH 13.08, I = 0.2 gives ≈ 2e-5 mol in 50 mL at 27 °C; the bench gives 1.9e-5. `inspect` naming the dissolved zinc "zinc ion" although ~80 % is zincate is a display nit. |
| G-D9 `pour` | fixed | New verb synonym `pour <from> <to> [fraction]` = `decant` (fraction 1 by default), DE `gießen/umfüllen`, FR `déverser`; admitted by the API. |

Newly enabled: D10-style neutralisation by pouring one prepared solution into
another; any decomposition-temperature salt without a route now says so
(KMnO4, and sugar heated dry); molten salts/oxides in a crucible; peroxide
oxidation of iron(II) and the thiocyanate test after it; clean heat text for
metal displacement (Fe, Mg, Zn in Cu2+, Pb2+ salts).

### Fixes from sweep E

- **G-E2 inert-electrode plating — fixed.** `electrolyse_solvent` only plated
  metals with E° > 0. A metal ion now plates when its E° is above the
  hydrogen line at the vessel pH lowered by the existing
  `hydrogen_overpotential` of that metal (Zn 0.72 V). Newly enables:
  electroplating/electrowinning of Zn, Fe, Ni, Pb from their salts on inert
  electrodes. Na+ still gives H2.

### Verdicts

| id | experiment | forecast | verdict | evidence |
|---|---|---|---|---|
| e01 | Ca(OH)2 ppt from CaCl2 + NaOH | ~9 of 10 mmol white Ca(OH)2 | PASS | 8.60 mmol Ca(OH)2 solid, pH 12.27, "white…cloudy" |
| e02 | Ni(OH)2 green ppt | green Ni(OH)2 1 mmol | TYPED REFUSAL | `unknown species NiSO4` |
| e03 | Mn(OH)2 ppt | pale Mn(OH)2 1 mmol | TYPED REFUSAL | `unknown species MnSO4` |
| e04 | Pb(OH)2 redissolves in excess NaOH | white ppt, then clear plumbite | PARTIAL | final liquid clear but Pb kept as free Pb2+ at pH 12.8; notice says supersaturated vs Pb(OH)2/plattnerite SI +3.8, with no Pb(OH)2 solid in the registry |
| e05 | BaCO3 ppt | white BaCO3 1 mmol | PASS | 0.991 mmol BaCO3, white, pH 9.9 |
| e06 | Calcium oxalate ppt | CaC2O4 1 mmol | TYPED REFUSAL | `unknown species Na2C2O4` |
| e07 | Ag3PO4 yellow ppt | yellow 1 mmol | PASS | 0.994 mmol Ag3PO4, "yellow silver phosphate" |
| e08 | CuSO4 + Na2CO3 (basic copper carbonate) | blue-green basic carbonate, some CO2 | PARTIAL | brochantite 0.50 mmol (basic sulfate) instead; malachite "withheld below formation-temperature threshold 26 °C"; azurite not in registry; liquid "colourless" |
| e09 | Zn + dilute H2SO4, pop test | H2 5 mmol, pop | PARTIAL | only 0.129 mmol H2 in 10 min (2.6 %); pop test is a typed refusal in an open vessel ("collect over a sealed vessel first") |
| e10 | Cu + dilute HCl | no reaction | PASS | `inert` Cu, E° +0.342 V explanation, Cu 5 mmol kept |
| e11 | Zn displaces Pb (lead tree) | Pb 2 mmol plated | PASS | Pb 2.000 mmol plated, Zn2+ 2 mmol, Zn 3 mmol left |
| e12 | Cu does not displace Zn | no reaction | PASS | `inert` Cu, uphill-electrons explanation |
| e13 | Daniell cell (1 M) | 1.10 V | NOT RUN (my script error: missing `new`) | refused: `no vessel v2` |
| e13b | same, corrected | 1.10 V | PASS (minor) | 1.1022 V (std 1.1037). Side issue: 1 M CuSO4 half-cell precipitated 8.4 mmol chalcanthite at 42.8 °C |
| e14 | Electrolysis of dilute H2SO4 | H2 3.11, O2 1.55 mmol | PASS | H2 3.109, O2 1.555 mmol (2:1) |
| e15 | Electrolysis of ZnSO4 (inert electrodes) | Zn ~1.55 mmol plated, O2, acid | FAIL | only H2 1.555 + O2 0.777 mmol; no Zn plated; pH unchanged at 5.30 |
| e16 | KNO3 dissolving cools water | ≈ −8 K | PASS | 25.00 → 16.49 °C (−8.5 K) |
| e17 | Quicklime slaking | ≈ +6 K, pH 12.4, Ca(OH)2 solid | PASS | +6.36 K, pH 12.23, 19.1 mmol Ca(OH)2 solid, hazard warning |
| e18 | Mg + HCl reaction heat | ≈ +11 K, H2 5 mmol | PASS (misleading text) | +11.2 K, H2 5.000 mmol; yet a notice says "reaction heat … not modelled … temperature stays where the step began" |
| e19 | Acetic acid vs 0.1 M NaOH | 25 mL, pH ~8.7 | PASS | 25.00 mL, endpoint pH 8.70 |
| e20 | H2SO4 vs 0.1 M NaOH | 20 mL | PASS | 20.00 mL to pH 8.5 |
| e21 | Sugar solution freezes below 0 °C | Tf −1.86 °C (1 molal), ice forms | FAIL | liquid at −81.6 °C, no ice; ideal-solution ceiling notice "at 6.0 mol/kgw"; pH 10.4 for neutral sucrose; dissolution flagged as "reaction heat not modelled" |
| e22 | Sucrose + conc. H2SO4 | 0.12 mol C, steam, strongly exothermic | PARTIAL | C 0.109 mol (sucrose 0.9 mmol left); no heat (T 25 °C, typed no-datum); look says "liquid white and so cloudy" |
| e23 | Methanol + acetic acid esterification | methyl acetate toward K≈5, fruity smell | FAIL | ester structure `C(=O)(OC)C` "the registry cannot name"; 3 kJ heat boiled off all 50 mmol methanol; no ester |
| e24 | Glucose combustion | CO2/H2O 30 mmol each, ~14 kJ | TYPED REFUSAL | "no wired solver models combustion for them" |
| e25 | Thiosulfate + acid, concentration effect | S cloud, ~2× more S in the stronger solution | NOT RUN (my script error) | v1 ran (9.05 mmol S/SO2 in 2 min); refused at `v2` |
| e25b | same, corrected | as above | PASS (weak contrast) | v1 9.05 mmol S vs v2 4.99 mmol (1.8×), but v2 is ~100 % converted so the 2-min snapshot shows stoichiometry, not rate; 90 % conversion in 2 min looks fast |
| e26 | Flame test K | lilac | PASS | `flame_test` colour lilac |
| e27 | Flame test Li | crimson | TYPED REFUSAL | `unknown species LiCl` |
| e28 | Bromothymol blue acid/base | yellow / blue | NOT RUN (my script error) | v1 yellow, then refused at v2 |
| e28b | same, corrected | yellow / blue | PASS | v1 "yellow and clear", v2 "blue and clear" |
| e29 | KNO3 solubility rises with temperature | ~0.19 of 0.5 mol dissolves at 25 °C; nearly all near 80 °C | FAIL | all 0.5 mol dissolved at the start (I = 10), no Niter solid ever; partial-freezing boundary (−21.1 °C) triggered on adding; final 35.8 °C, all dissolved |
| e30 | NH3 gas dissolves to alkaline solution | pH ~11.3, litmus blue | PARTIAL | pH 11.27 correct; `test v1 litmus` refused "gas left as it formed" though 9.9 mmol NH3(aq) is in the liquid |

Summary: 17 PASS, 6 PARTIAL, 4 FAIL (one fixed here), 5 typed refusals; three
script errors re-run once as `b` variants.

### Gaps

**G-E1 — Missing salt rows for common teaching cations and anions (missing species/data row).** NiSO4, MnSO4, Na2C2O4 and LiCl are all unknown species (e02, e03, e06, e27). The aqueous ions exist elsewhere: Ni+2 and Mn+2 appear in safety tables, and wateq4f carries Ni/Mn/oxalate/Li phases. Fix: add data rows for each salt and its solid hydroxide/oxalate phases from the database the lab already ships, and add flame colours for Li, plus Sr/Ca if absent. No new code.

**G-E2 (FIXED, see above) — Inert-electrode electrolysis never plates a metal more active than hydrogen (missing reaction class / solver capability).** In e15, ZnSO4 with 0.5 A for 600 s gave H2 1.555 + O2 0.777 mmol and no Zn. Real zinc electrowinning plates Zn because of the large H2 overpotential on Zn. The table `HYDROGEN_OVERPOTENTIAL` already has Zn 0.72 V. In `displacement.rs::electrolyse`, the metal is only plated when the vessel is already a half-cell (`electrode(vessel)` needs the metal present). Otherwise the solvent route runs. Fix: choose the cathode product generically by comparing E°(M^n+/M) with E(H+/H2) − η_H2(M), using the existing table. Keep the documented current-efficiency upper bound, and give a typed notice when the margin is marginal.

**G-E3 (OPEN: the cap contract in `phase_cap_energy.rs` requires refusal before any mutation with delivered = requested energy; holding at the limit needs that contract changed) — Freezing a non-electrolyte solution supercools to −81.6 °C with no ice (bug / solver capability).** e21 was 1 mol/kg sucrose with 25 kJ removed. The ideal-route ceiling notice fired at "6.0 mol/kgw". The partial-freezing pass seems to concentrate the brine to the Raoult ceiling (`states.rs` `IDEAL_MAX_PARTICLE_MOLALITY`, `out_of_range_reason`), then roll back the ice and book all the cooling as sensible heat. Fix: when the transition hits the model ceiling, hold the vessel at the boundary temperature with the ice formed so far (or refuse the rest of the energy as uncommitted). Never send refused latent heat into sensible cooling of a liquid. Add an energy-ledger test.

**G-E4 — Sucrose solution shows pH 10.4, and its dissolution is called "reaction heat not modelled" (wrong quantity + misleading text).** In e21, neutral sucrose water read pH 10.41 at 25 °C (expected ≈ 7; sucrose pKa ≈ 12.6). The dissolution also printed the "reaction heat … sucrose changed amount" no-datum notice. Fix: check where the sucrose (or ice/cold-state) pH comes from. A non-electrolyte with no charge or acid inventory should leave pH at the water value. Route molecular dissolution through the dissolution-enthalpy notice key, not the reaction-heat key.

**G-E5 — KNO3 has no solubility limit, so it never crystallises (missing species/data row; known TH007 blocker).** In e29, 0.5 mol dissolved in 50 g of water (I = 10). Dissolving it in one go drove the bench to the −21.1 °C partial-freezing boundary. Heating gave 35.8 °C with no solid at any point. Fix: register the Niter solid with the full logK(T) analytic law already in pinned LLNL, together with a nitrate activity route valid at high ionic strength, or refuse when I is beyond that range. This is consistent with the open TH007 entry. Until then, emit a typed "solubility limit not modelled" notice instead of dissolving everything silently.

**G-E6 — Esterification products other than ethyl acetate cannot be named (missing species/data row).** In e23 the family `fischer-esterification` produced `C(=O)(OC)C` (methyl acetate), which "the registry cannot name". Fix: add the methyl acetate row (plus the common teaching esters: methyl/propyl/butyl/pentyl acetate, ethyl butanoate). Generically, register the family's product set rather than single instances.

**G-E7 — Heating a mixture boils off the whole volatile component in one pass (solver capability).** In e23, 3 kJ from a Bunsen burner boiled all 50 mmol of methanol and 20 mmol of acetic acid. Only 359 J went to sensible heating, and there was no reflux or vapour-liquid partitioning, so the reaction lost its reactant. Fix: boil-off should follow mixture VLE (Raoult, already used in distil) and be limited by the delivered energy. Add a `heat … reflux` or sealed-condenser option so classic esterification under reflux can be modelled.

**G-E8 — Combustion of solid organic fuels is not wired (missing reaction class).** In e24, igniting glucose gave "no wired solver models combustion". Ethanol, methane and propane already burn. Fix: a generic CHO combustion route (complete combustion with O2 from the headspace, ΔcH from registry formation enthalpies) for any CHO(N) solid or liquid with a reviewed ΔfH. Refuse only when no ΔfH exists.

**G-E9 — Basic copper carbonate does not form at room temperature (data row / threshold policy).** In e8, CuSO4 + Na2CO3 gave brochantite 0.5 mmol. Malachite was withheld by the "formation-temperature threshold 26 °C", and azurite "has no matching solid in the registry". Fix: review the malachite formation threshold, because the classroom precipitate is the room-temperature basic carbonate. Add an azurite/basic-carbonate row, or a typed note that the amorphous basic carbonate is the real product. Also check why the look text says "colourless" over a blue-green solid.

**G-E10 — Lead(II) in excess hydroxide: no Pb(OH)2 solid and no plumbite complex (missing data row).** In e04, a clear solution at pH 12.8 holds 1 mmol of free Pb2+, with "supersaturated vs Pb(OH)2 SI +3.8 … not in registry". Fix: add the Pb(OH)2 solid row, and make sure the hydroxo complexes (PbOH3-) are active so the amphoteric redissolution comes out of the equilibrium rather than by accident.

**G-E11 — The "reaction heat not modelled" notice contradicts a temperature change that did happen (misleading text).** In e18, Mg + HCl warmed the vessel by 11.2 K (the right value), but the same step printed "Mg … has no reviewed enthalpy … the temperature stays where the step began". Fix: emit the no-datum notice only when no thermal update was applied, or attach it to the part that really was not priced.

**G-E12 — The litmus test refuses a solution that holds dissolved gas (API boundary / misleading text).** In e30, damp litmus on 0.2 M NH3(aq) was refused with "gas left as it formed". e09 had the same pop-test refusal in an open beaker. Fix: let indicator-paper tests read the liquid (pH) when there is no headspace gas. Phrase the refusal as "test the solution with the pH meter or seal to collect the gas", not as an absence of NH3.

**G-E13 — Zn + dilute H2SO4 is very slow (kinetics calibration).** In e09, only 2.6 % of 5 mmol Zn reacted in 10 min (0.13 mmol H2). This is plausible for pure granules, but slower than the classroom experience. Fix: no data change without a source. Add a typed note on surface area and the copper-catalysis effect, and consider a `grind` or catalyst hook.

**G-E14 — The thiosulfate clock converts almost fully within 2 min (kinetics calibration / weak contrast).** In e25b, 0.2 M thiosulfate with 0.4 M HCl was about 90 % converted at 120 s. The concentration-effect lesson then reduces to stoichiometry (1.8×). Fix: check the A/Ea against a primary rate study, and report the cloud-onset time (the time to reach the observable S threshold) as a typed quantity so rate comparisons are possible.

**G-E15 — Concentrated sulfuric acid charring: carbon forms but there is no heat, and the look text is wrong (missing datum + misleading text).** In e22, 0.109 mol C formed and T stayed at 25 °C (no-datum notice). The look reported "liquid white and so cloudy" for a vessel holding 0.1 mol water and black carbon. Fix: price the step with ΔfH(sucrose, H2SO4 hydration) from existing rows. The turbidity text should not call black solids "white" when only 0.1 mol of liquid is left.

**G-E16 — A 1 M CuSO4 half-cell precipitates chalcanthite at 42.8 °C (solver / data check).** In e13b, 8.4 mmol chalcanthite formed in 1.0 M CuSO4. Literature solubility is about 1.4 mol/kg at 25 °C and higher at 43 °C, so the solution should be undersaturated. The +17.8 K heat itself matches ΔsolH(anhydrous CuSO4) ≈ −73 kJ/mol. Fix: check the chalcanthite logK(T) and the activity route at I ≈ 4.

## 2026-12-04 WS-A2 (bulk solids to database phases)

- G-A2-1 (fixed): bulk reagent rows had no aqueous role at all, so NiSO4,
  MnSO4, Na2C2O4 and PbCl2 from the bulk set sat in every beaker as inert
  solids; a bulk solid posed as a database phase became, once precipitated,
  an inert portion no later step could touch. This is what broke PbCl2 -> PbS
  with H2S in the first #963 attempt. Bulk rows now take roles by the curated
  formula rules, gated by data: a database phase only through the new
  `dbphase` TSV column, a freely dissolving role only when the row's own
  sourced solubility is >= 1 g/100 g (and carbon, if any, is carbonate).
- G-A2-2 (fixed): an admitted-curve salt (KNO3) dosed past saturation now
  holds the excess back at the dissolution step; only the dissolved amount
  pays the dissolution enthalpy (0.5 mol in 50 mL: ~0.08 mol dissolves,
  287 K, instead of all of it at 197 K).
- G-A2-3 (open): the hold-back estimates the end temperature from the
  vessel's heat capacity before the step and ignores a heat dose applied in
  the same step, so after `heat` the held KNO3 can sit next to an
  unsaturated solution until the next aqueous step (e29: 0.21 mol solid at
  67 C). Needs the hold-back inside the coupled energy ledger.
- G-A2-4 (open): `core::displacement` reads only dissolved oxidant ions, so a
  sparingly soluble oxidant salt (Ag2SO4) drops out of the activity-series
  order. Ag2SO4's phase is declined in the TSV until displacement can
  redissolve it.
- G-A2-5 (open, data): no routed database defines oxalate, so calcium oxalate
  (e06) cannot precipitate; needs a sourced oxalate master species and
  whewellite log K, not a phase mapping.
- G-A2-6 (corpus review): n26 expects <=0.0002 mol Zn(OH)2 left after
  0.001 mol Zn2+ + 0.008 mol NaOH in 50 mL. Baes & Mesmer (1976) constants
  (ZnO: log*Ks 11.14; Zn(OH)4 2-: log*beta4 -40.5) give ZnO + 2 OH- + H2O =
  Zn(OH)4 2-, log K about -1.4; at ~0.12 M OH- that dissolves only ~5e-5 mol
  in 50 mL. Redissolution needs ~1-2 M NaOH; the expectation looks wrong for
  this script, the engine's 0.00082 mol left is the physically plausible side.
- G-A2-7 (fixed): the fast-redox pin wrote a flat log K of +/-50 per held
  state. Posing the first manganese(II) phase showed it is too weak for
  multi-electron oxyanions: at the atmospheric pe of an acid solution ~1 %
  of the Mn2+ from a finished permanganate/oxalate titration came back as
  purple MnO4- (c05). The pin is now 50 per electron moved.
- Declined phases (TSV `dbphase` = `declined: <reason>`): SrCO3, SrSO4
  (strontium solid-solution lane), Ag2SO4 (G-A2-4), MnSO4 (freely soluble,
  never a bench precipitate).
