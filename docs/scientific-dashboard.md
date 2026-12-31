# Chemistry evidence and replay costs

## The fifteen classroom misses on 30 December 2026

The [original scripts and criteria](../data/acceptance/acceptance-corpus-v1.json)
gave **130 of 145** at `2eb320656`. The dry permanganate change brings the
numerical score to **131 of 145**. The two d15 checks changed from failing
to passing. The other 215 checks are unchanged. The [eight probes](../data/acceptance/classroom-probes-v1.json)
and seven [internal balances](#reaction-and-solution-balances) are separate.
A probe changes one assumption or checks an accounting identity. It cannot
establish the accuracy of the original prediction.

| Case | What the original script measured | What explains the discrepancy |
| --- | --- | --- |
| d15 | No oxygen or MnO₂ at 247.80 °C | The model used the thermal peak as a cutoff and omitted the first-stage heat. See the [corrected balance](#dry-permanganate). |
| d16 | 1.501 mmol CuO, minimum 9 | The crucible takes 2.805 of 3 kJ. Conversion stops on the 157 °C plateau with copper still in the hydroxide. The 4 kJ probe passes. |
| n30 | 4.497 mmol each of CaO and CO₂, minimum 9 each | At the room-pressure decomposition plateau of 885.30 °C, the wall holds 18.281 of 20 kJ. The separate 22 kJ simulation converts the full charge. |
| n34 | No O₂ or KCl | The wall takes 4.764 of 5 kJ. Both 249.19 °C and the 6 kJ probe (294.03 °C) fall short of the model's [350 °C catalysed threshold](https://doi.org/10.1007/s10973-014-3907-z). The forecast assumes about 250 °C. At 9 kJ the simulation produces 10 mmol KCl and retains all MnO₂. |
| e18 | 33.42 °C, minimum 34 | The Mg reaction brings the solution to 36.45 °C. The script waits five minutes before reading it. Heat escapes during the wait. |
| e21 | −20.23 °C, minimum −14.5 | The [last liquid freezes](#cooling-in-steps) by 24.25 kJ removed. Another 750 J cools the solids. The endpoint is past both first ice and the crystal plateau. |
| e04 | 1 mmol dissolved lead, maximum 0.1 | The criterion names free Pb²⁺ but reads all dissolved lead. The same script gives 9.73 × 10⁻¹⁶ mol free and 0.979 mmol as Pb(OH)₄²⁻. The free-ion probe passes. |
| c16 | 36.2 mV, minimum 39 | The 59 mV midpoint assumes an ideal 100-fold ratio. Free Cu²⁺ activities and the two temperatures (41.24 and 25.17 °C) reproduce the reported voltage. This checks Nernst arithmetic only. |
| n05 | pH 11.358 at 25.58 °C, minimum 11.4 | Dissolution warms the solution. Its ionic strength is about 0.30 mol/kg. A dilute calculation from pKa alone cannot separate those effects. See the [reference comparison](#carbonate-comparison). |
| c01 | Blue liquid, 0.403 mmol Cu(OH)₂, maximum 0.1 | Ammonia both raises pH and complexes copper. At the stated dose part stays solid. Five times the ammonia clears the solid check. |
| n26 | 0.737 mmol zinc solid, maximum 0.2 | Only 0.263 mmol redissolves at this hydroxide dose. The fivefold dose passes. Both this and c01 need measured solubility across doses. |
| c04 | 3.014 µmol Cr(III), minimum 1,500, still orange | The model extrapolates a cubic acid dependence to about 0.2 M sulfuric acid. Its measurements cover 2–4 M. Both chromium pathways contribute. |
| d17 | 29.03 µmol H₂, minimum 4,000. Dissolved Al also misses. | The rate is extrapolated to cooler, weaker acid. The model lacks the oxide induction period and local warming. The [electrode comparison](#phase-inventories-and-rate-coverage) does not justify accelerating it. |
| e09 | 120.04 µmol H₂, minimum 500 | The rate uses hydrochloric acid coupon data in a sulfate system with estimated area. Oxygen corrosion consumes another 9.68 µmol of zinc without making hydrogen. |
| n45 | All 2 mmol sucrose remain and no CO₂ forms | The simulated match fails to light the crystals. The heat of combustion describes the energy *if* they burn. The event now reports the match barrier and omits the spurious 385 K deficit. |

The [crucible checks](../crates/kerotakis-phreeqc/tests/crucible_decomposition.rs)
track residual feed, metal balance and catalyst retention. The
[solution and ignition checks](../crates/kerotakis-phreeqc/tests/thermal_chemistry.rs)
sample the same Mg reaction before and after the wait and check the sugar
explanation in all three languages. These are simulation controls.
Changing heat doses, moving readings or fitting rate constants to the
failed forecasts would answer different questions.

### Dry permanganate

The [ILO/WHO card](https://chemicalsafety.ilo.org/dyn/icsc/showcard.display?p_card_id=0672&p_lang=en&p_version=2)
lists decomposition at 240 °C. Use that as a teaching threshold for a
dry solid. [Herbstein, Kapon and Weissman, pp. 305–307](https://citeseerx.ist.psu.edu/document?doi=d4959b7ef793ed48c04450ad35a962d9bd3075e6&repid=rep1&type=pdf#page=4)
describe a peak near 250 °C that varies with sample and heating rate.
Reported first-stage heats span −9.3 to −11.4 kJ per mole of feed in
different atmospheres. The model estimates −10 kJ/mol at 523.15 K and
uses that reference for sensible heat on both sides. A rigid vessel
also accounts for gas work at that reference. A bath absorbs the heat.

Before the change, the [focused checks](../crates/kerotakis-core/tests/thermal_chemistry.rs)
found no reaction at 515 K and zero heat release at 523.15 K. The controls
also cover wet material, an ignition trial, escaping oxygen and a sealed
headspace. The balanced classroom equation gives 0.5 mol of oxygen per
mole of feed, about 10.1% mass loss. The study reports about 12.1% in air
and a more complex oxide residue. A model notice flags the approximation.
The threshold gives neither a reaction time nor a calibrated yield.

### Carbonate comparison

[Kirk-Othmer via PubChem](https://pubchem.ncbi.nlm.nih.gov/compound/Sodium-carbonate)
reports pH at 25 °C by mass fraction. [EPA Table 4](https://downloads.regulations.gov/EPA-HQ-OPP-2012-0809-0003/content.pdf#page=7)
lists 11.6 at 0.1 M and 11.5 for a 1% solution. Keep both references
visible. The separate bath comparison uses 100 g total solution and an
absolute 0.05 pH comparison band chosen before replay. That band describes
a reporting tolerance. Measurement uncertainty remains unknown.

| Na₂CO₃ by mass | Model pH | Reference pH | Difference |
| --- | ---: | ---: | ---: |
| 1% | 11.363 | 11.37 | −0.007 |
| 5% | 11.582 | 11.58 | +0.002 |
| 10% | 11.723 | 11.70 | +0.023 |

All three meet the separate band. The original n05 uses 0.01 mol added
to 100 mL of water, allows the solution to warm and still misses its
lower bound. The bath test provides no basis for shifting that limit.

### Carbonate buffer temperature series

[Staples and Bates, Table 4](https://nvlpubs.nist.gov/nistpubs/jres/73A/jresv73An1p37_A1b.pdf)
gives experimental pH values for a mixed buffer. The
[bath test](../crates/kerotakis-phreeqc/tests/thermal_chemistry.rs)
adds 2.5 mmol each of sodium bicarbonate and sodium carbonate to 100 g
of water. Each temperature starts with a fresh vessel.

| Bath (°C) | 10 | 15 | 20 | 25 | 30 | 35 | 40 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Experimental | 10.178 | 10.116 | 10.060 | 10.012 | 9.968 | 9.928 | 9.892 |
| Simulated | 10.1912 | 10.1295 | 10.0740 | 10.0244 | 9.9800 | 9.9406 | 9.9056 |

The simulated decrease was 0.2856 against 0.286 observed. All seven
readings were high by 0.0120 to 0.0141. They meet the existing 0.03
teaching tolerance, which exceeds the uncertainty of the standard.
The mixed buffer has ionic strength near 0.10 mol/kg. Applying its bias
as a correction to pure carbonate at roughly 0.30 mol/kg in n05 would
require independent evidence.

## Endpoint and phase checks on 30 December 2026

[PR #1100](https://github.com/CrispStrobe/kerotakis/pull/1100) keeps all 217
original check records identical to the previous replay. The 131 of 145
score, seven of eight changed-script probes, seven internal balances and
eight retrospective endpoint controls answer different questions. Run the
last group against the saved original observations with

```sh
python3 tools/acceptance_corpus.py grade --out "$out/classroom" \
  --diagnostics data/acceptance/endpoint-probes-v1.json --json "$out/endpoints.json"
```

All eight controls passed. They check free lead after base addition (e04),
both half-cell activities (c16), the pre-wait temperature (e18), ice and
absence of liquid (e21), net products per mole of measured solid loss
(d15, d16, n30), and retained feed and catalyst (n34). Gas formation
includes inventory change plus escape minus uptake. Retaining a catalyst
says nothing about whether it would work at that temperature.

### Split heating

Replacing each heat input with two, four or eight equal commands without
waiting preserved all four original endpoints within 0.1 K and 0.1 µmol
for feed, solid product and cumulative gas. The n34 charge remains below
the modeled threshold. Two larger inputs also tested whether conversion
could resume. All four larger-dose runs consumed 10 mmol of feed.

| Case | Single input | Two inputs | Single final K | Split final K | Difference K |
| --- | --- | --- | ---: | ---: | ---: |
| d16 | 4 kJ | 3 + 1 kJ | 457.934 | 458.000 | +0.066 |
| n30 | 22 kJ | 20 + 2 kJ | 1207.150 | 1207.672 | +0.522 |

The second difference exceeds the diagnostic band. The first 4.497 mmol
of CO₂ already left at 1158.45 K in the split run. Warming that gas by
another 49 K would cost about 12 J, comparable to the 11.1 J difference
in the wall alone. A timing-dependent gas loss is consistent with the
difference. The endpoint comparison cannot determine a real release curve.

For each original partial conversion, subtract the final sensible energy
above 298.15 K from the dose. It already includes the wall. Compare this
remainder with measured conversion times the teaching reaction enthalpy
plus warming of the escaping gas from 298.15 K to the plateau.

| Case | Dose less sensible J | Reaction J/mol | Gas warming kJ/mol | Computed J |
| --- | ---: | ---: | ---: | ---: |
| d16 | 78.341 | 47,697.6 | 4.499 | 78.356 |
| n30 | 990.913 | 178,000 | 42.141 | 990.037 |

Interpolate [JANAF steam](https://janaf.nist.gov/tables/H-064.html) between
400 and 500 K for d16. Evaluate the [WebBook CO₂ Shomate equation](https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Mask=1#Thermo-Gas)
at 1158.45 K for n30. Both residuals are below 0.1% of the remainder,
within the 1% accounting check. The wall capacity, assumed reaction heats
and conversion rates still need independent measurements.

### Which hydroxide solid matters?

Two sulfate-free comparisons isolate part of the chemistry behind n26
and c01. The classroom mixtures contain sulfate. Neither study reproduces
the entire classroom preparation. The last point in each series was
reserved before replay. No parameters were fitted.

- [Dietrich and Johnston, IUPAC SDS 23, p. 199](https://srdata.nist.gov/solubility/IUPAC/SDS-23/SDS-23-pages_192.pdf#page=8)
  measured Zn(OH)₂ solubility after 24 hours at 25 °C. Multiply their
  zinc-to-alkali mole ratio by the NaOH concentration.
- [Arkhipov and colleagues, p. 51](https://srdata.nist.gov/solubility/IUPAC/SDS-23/SDS-23-pages_34.pdf#page=18)
  reported copper in ammonia at 20 °C. Use analytical ammonia and total
  dissolved copper. The copper complex constants refer to 25 °C and
  zero ionic strength.

| Ligand mol/L | Input mol | Free ligand mol/kg water | Observed metal mmol/L | Model mmol/L | Model / observed |
| --- | ---: | ---: | ---: | ---: | ---: |
| NaOH 0.1554 | 0.007762345939 | 0.1426 OH⁻ | 1.168 | 7.344 | 6.29 |
| NaOH 0.3416 | 0.017040313101 | 0.2927 OH⁻ | 5.636 | 26.054 | 4.62 |
| NaOH 0.5430 | 0.027046328157 | 0.4470 OH⁻ | 13.787 | 49.943 | 3.62 |
| NH₃ 2.58 | 0.137307906499 | 2.596 NH₃ | 59 | 34.841 | 0.59 |
| NH₃ 4.60 | 0.257893150481 | 4.722 NH₃ | 129 | 91.603 | 0.71 |

For each simulation start with `wall v1 200000J/K` and `add v1 water 50mL`.
For copper only, apply `cool v1 1001.045kJ` to this artificial thermal
reservoir. Add the tabulated NaOH or NH3 dose, then 0.01 mol Zn(OH)2 or
0.02 mol Cu(OH)2 respectively. Read `look v1` in JSON. Divide analytical
Na or ammonia inventory by final liquid volume to check concentration.
All five were within 0.05% and 0.1 K, retained hydroxide solid and closed
total metal to 0.1 µmol. All three zinc predictions missed the exploratory
factor-of-two band. Both copper predictions were inside it but low.
The model withholds supersaturated zinc oxides or tenorite at these
temperatures. This is a metastable calculation.

A separate sensitivity test used the pinned IPhreeqc WATEQ4F database.
Run the following for Na molalities 0.155714061, 0.341831757 and
0.542554226. Replace the phase suffix in turn and read dissolved
`TOT("Zn")/TOT("Na")` after equilibration. Require solid remaining and
absolute saturation index below 0.000001.

```text
SOLUTION 1
temp 25
units mol/kgw
pH 13 charge
Na 0.155714061
EQUILIBRIUM_PHASES 1
Zn(OH)2-a 0 0.2
END
```

| WATEQ4F suffix | log K | Predicted / observed Zn per Na, low to high dose |
| --- | ---: | --- |
| a | 12.45 | 6.29, 4.62, 3.62 |
| c | 12.20 | 3.77, 2.92, 2.36 |
| b | 11.75 | 1.42, 1.16, 0.98 |
| g | 11.71 | 1.30, 1.07, 0.90 |
| e | 11.50 | 0.81, 0.67, 0.58 |

The [fresh precipitate route](../crates/kerotakis-phreeqc/src/derived_tests.rs)
uses a. Its independent solver replay agreed with the application within
0.03%. Phase choice alone brackets the observations, but the preparation
does not uniquely identify the phase. Picking the closest suffix after
seeing these results would confound aging, activity corrections and
crystal identity. Preserve the fresh default pending phase-resolved data.

### Replay identity

The tested revision was `6c773fee61f36d66d012a2ccd1a03bb7cdb4183c`.
The squash merge `dc84f05cbc0b36d319e38d73b4b39cf57eafb2ca` has the
same tree. SHA-256 bindings for the original replay and follow-ups follow.

```text
kero       a11071e3d4eedf90f6d5c21bb3cac76e7423bc1bbfcfea11bf50519ce8fd56ba
Cargo.lock 091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50
wateq4f    93547b0343d9f151e73fb48e7927aa9e9c777399fedcb8c7497d00371af4d0ae
archive    6224ee8042b4ec7647bf1c6a93c6c83e5085a5b0c629d987e723d7f84d848a51
```

## Sulfate activity at 25 °C

The [sulfate comparison](sulfate-activity-20261231.md) shows why a
positive native saturation index can coexist with an unsaturated bench
solution. At 1 mol/kg copper sulfate, the mean activity coefficient
was 57% above the published fit. Changing the association constant
alone left most of the discrepancy. The reference gives no independent
measurement of the individual copper ion activity for c16.

In an [independent experiment](isopiestic-sulfates-20261231.md) all seven
solutions shared a water activity of 0.9800. Native predictions ranged
from 0.97153 to 0.97655. Changing the starting pH resolved a convergence
failure in one mixture and left the systematic error intact.

The [copper pairing comparison](copper-pair-temperature-20261231.md)
separates the 25 °C association constant from its temperature dependence.
At 41.24 °C in both vessels, changing only the temperature dependence
lowers the predicted voltage by 0.24 mV.

## What changes saturation after transfer?

The [31 December audit](mineral-equilibria-20261231.md) separates
the solid equilibrium constant from the reactions that bind free ions.
At pH 8 the same sphalerite constant gave SI −1.299 on WATEQ4F and
+9.367 on a forced SIT input. Suppressing two zinc sulfide complexes
in the first calculation gave +9.308. The fresh hydroxide defaults
remain in place after separate zinc and copper comparisons.

## Borrowed equilibria

[PR #1102](https://github.com/CrispStrobe/kerotakis/pull/1102) reproduced two failures with synthetic inputs.
The reader accepted a heat alone as an equilibrium law and could lose an
unsupported term before a recognized ion. The [transfer reader](../crates/kerotakis-phreeqc/src/derived/transfer.rs)
now checks the final donor definition, a finite equilibrium law, units,
solid identity, waters, ion basis, atom counts and charge. A direct
master match alone missed eight SIT imports. WATEQ4F writes Cu⁺ as
`Cu+1` and defines HS⁻ by proton loss from H₂S. Recognizing these two
conventions retained all eight without changing their equations.

The sorted, whitespace-normalized blocks matched before and after the
change. WATEQ4F imports 10, Pitzer 5 and SIT 68. MINTEQ imports none.
SIT is an additional activity route outside the three-database CLI report.
Native PHREEQC `LK_PHASE` agreed within 10⁻⁸ between donor and recipient
for all 83 pairs at 10, 25 and 40 °C at default pressure. This checks
the copied law. Differences in solution activities can still change
the resulting saturation index.

Try `kero coverage phases 'Fe(OH)2'`. WATEQ4F borrows the MINTEQ reaction
`Fe(OH)2 + 2 H+ = Fe+2 + 2 H2O`. At 25 °C the saturation index equals
log₁₀ a(Fe²⁺) + 2 log₁₀ a(H₂O) − 2 log₁₀ a(H⁺) − 13.564.
The native result matched within 10⁻⁷ at pH 6 and 8 on each database's
own activities. Actual solid formation still requires independent checks.

Validated source `110e63ddd78ca3fe5d158e31a83b1b059fd222f4`, executable SHA-256
`98137b95c28a4598c00d4aa39cb9a6df43e2cd3abe387a06e37d197ed12b63b9`, Cargo.lock SHA-256
`091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50`.
All 217 original checks matched the previous replay, with 131 of 145 cases
passing. Seven of eight changed scripts, seven balance controls and eight
endpoint controls passed separately.

## Phase selection and controlled replays

[PR #1101](https://github.com/CrispStrobe/kerotakis/pull/1101) corrects two
sources of error. Fallback ranking could inherit the first database's
constant for a shared phase name. Also, the index missed constants followed
by another statement on the same line. A controlled reversal of the
calcite and aragonite constants exposed the first error. Fixing that alone
exposed the second in Pitzer calcite. Its stated log K is −8.44.

### Inspect a solid

Run `kero coverage phases 'Zn(OH)2'` for a JSON report. Use a solid registry
key. Unknown keys and non-solids exit with status 2. Compare the candidate
with the actual input name on each route.

| Field or value | Interpretation |
| --- | --- |
| `salt_curve` | If present, this pure-water curve governs ordinary salt crystallization. [Check the temperature range and seed requirement](sulfate-activity-20261231.md#read-the-curve). |
| `direct` | The routed database accepts the candidate name. Its definition can be a Kerotakis extension. |
| `local_polymorph` | The database lacks that name but supplies a form of the same registry solid. |
| `borrowed` | The input writer imports a reviewed definition from another database. |
| `transfer` | On a borrowed route, the donor, reaction, hydration water count and copied constants. |
| `excluded` | A matching phase exists but has no admitted input name. |
| `missing` | No matching definition or import is available on this route. |
| `local_preference` | The preferred fallback. A directly available candidate keeps its name. |
| `upstream_present`, `upstream_log_k` | Distinguish an added entry from an upstream entry without a stated log K. |
| `forms_only_above_k` | Registry temperature gate. Vessel composition, competing phases and other reaction paths can affect admission. |

For zinc hydroxide the fresh candidate is `Zn(OH)2-a`. WATEQ4F supplies
it directly. MINTEQ substitutes `Zn(OH)2(am)`. The extended Pitzer database
has the original candidate name although the upstream file lacks it.
The report describes input selection before the vessel is solved. It
does not identify the age or structure of a real sample.

Of 483 [coverage rows](crystallisation-heat-coverage-20261027.md), two
changed. The Pitzer silica lookup now identifies quartz (−3.98) ahead
of chalcedony (−3.55). Silica remains excluded. Witherite reports
2.940 kJ/mol instead of 2.941. Where a Pitzer mineral has a constant
log K and an alternative analytic curve, the heat follows the active curve.
The separate calorimetric heats supplied for the ammonium extensions remain
in force.

Using curve slopes for aqueous inventories as well left a −0.05806 J
residual in the sealed balloon lesson. The limit was 0.05 J. Reading the
stated aqueous and gas heats brought the absolute residual below 0.000001 J
at both steps. Chromium measured three changed raw fields in the five
browser lessons, including a 0.00000227 K change for the washing soda.
The exact browser check passed after updating only those measured fields.

### Separate temperature from reagent dose

These are internal comparisons. They preserve the original scripts in
the corpus and use a separate simulated thermal reservoir for the
comparisons. Prepend `wall v1 200000J/K` to the original script. For c16
also set the same wall on v2 immediately after creating it. Read the
individual species from the solution and the solid residue from inventory.
Each solution stayed within 0.1 K of 298.15 K.

For c01 and n26 retain 50 mL water and 1 mmol of metal sulfate. Multiply
the original 10 mmol NH₃ or 8 mmol NaOH by the indicated factor. The
threefold dose was reserved before replay. No fitting was done.

| Factor | Free NH₃ mol/kg water | Cu(OH)₂ mmol | Free OH⁻ mol/kg water | Zn(OH)₂ mmol |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 0.1366 | 0.3974 | 0.1120 | 0.7601 |
| 1.5 | 0.2299 | 0.2497 | 0.1803 | 0.4466 |
| 2 | 0.3256 | 0.1643 | 0.2455 | 0.0560 |
| 3 | 0.5187 | 0.0497 | 0.4030 | 0 |

The copper residue first fell below 0.1 mmol at threefold dose among
these runs. Zinc fell below 0.2 mmol at twofold dose. Metal, sulfur,
analytical nitrogen or sodium and charge each closed to 0.1 µmol or
0.1 µmol of charge equivalents. Neither oxide accumulated. Some runs
reported supersaturation against withheld oxides or unoffered basic
copper sulfates. Ionic strength varied with dose. These observations
cannot establish the accuracy of the free ligand or the solid identity.

For c16, activities of 0.003886 and 0.07846 at 298.150 and 298.167 K
gave **38.604 mV**. The Nernst calculation agreed within 0.001 mV.
Equalizing the temperature brought the reading closer to the 39 mV
lower limit. The activity ratio is about 20.2 despite the 100-fold
difference in analytical dose. Both sides reported unoffered basic
copper sulfates.

[Modern Electroplating, Example 1.2](https://catalogimages.wiley.com/images/db/pdf/9780470167786.excerpt.pdf#page=3)
uses mean salt activity coefficients for 0.01 and 1 M copper sulfate
at 25 °C. Its rounded electrode potentials differ by about 31 mV.
That calculation cannot validate individual Cu²⁺ activities or the
voltage of c16. [Yoder et al.](https://www.cambridge.org/core/journals/mineralogical-magazine/article/abs/relative-stabilities-of-the-copper-hydroxyl-sulphates/20E18B7921228F714CC8DB7157A691D1)
found brochantite predominated over a range of copper to hydroxide
ratios in titrations with added base. The classroom cell lacks that
addition. Identifying a precipitate there still requires measurements
under the cell's preparation conditions.

For n05, append `look v1` and calculate analytical carbonate concentration
from half the sodium inventory divided by final liquid volume. The result
was 0.100046 mol/L at 298.151 K and **pH 11.3707**, still below 11.4.
The [reference conditions](#carbonate-comparison) remain important.

### Heat and reaction timing

The [split carbonate test](../crates/kerotakis-cea/tests/bench_thermal.rs)
sums CO₂ sensible enthalpy at each release using the NASA records.
The split charge retained 11.359 J more in the wall and lime. Its exhaust
carried away 12.147 J less. The −0.787 J difference lies within the
combined solver tolerance of 3.01 J. This accounts for the [temperature
difference](#split-heating) within the model. The [boundary test](../crates/kerotakis-cea/tests/thermal_boundary_refusal.rs)
checks refusal and unchanged carbonate inventory for sealed, swept and
pressure-controlled vessels. Retained-gas calcination is still unsupported.

Replace the original wait with equal intervals totaling 600 s for the
first three cases and 300 s for e18. Keep the final readout and all
reagents unchanged. Gas amounts below cover the wait only.

| Reading | One wait | Four waits | Twelve waits |
| --- | ---: | ---: | ---: |
| c04 Cr(III), µmol | 3.0140 | 3.0226 | 3.0243 |
| d17 H₂, µmol | 29.0289 | 29.0365 | 29.0382 |
| e09 H₂, µmol | 120.0500 | 120.0207 | 120.0139 |
| e18 °C | 33.4192 | 33.4180 | 33.4178 |

All three reaction readings moved less than 0.35% and each final
temperature moved less than 0.005 K. The preselected flags were 1% and
0.1 K. Metal, charge and reaction-product balances closed to 0.1 µmol
or the corresponding charge equivalents. The two chromium paths together
accounted for Cr(III). Ethanol vapor loss changed from 97.581 to 97.601 µmol.
The zinc hydrogen balance counts only the acid reaction. Increasing water
from 50 to 75 mL in e18 with unchanged reagents gave 32.57 °C immediately
and 31.16 °C after five minutes. These checks isolate numerical sensitivity.
They supply no independent kinetic or heat-transfer calibration.

### Evidence for the controlled replays

The tested revision and squash merge have identical trees. All 217 graded
records matched the previous replay. Exact comparison of the larger result
objects flagged only the final supplementary e18 temperature, which changed
by 2.49 × 10⁻¹⁰ K. The dashboard now shows seven balances and eight endpoint
controls separately, with their own corpus digests. Both sets passed.

```text
source     582d9c0f8fbf202246b39b1b36096d077b956742
merge      3fbdc41f3bfd917b2cf9e3b96ef8437d374bfdde
kero       5c35060610894c6f5c93a774516096d4983cdeb477531d78418e68dce950836b
Cargo.lock 091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50
archive    39286d1b286132e7bec794fdb39ef9a51495f1084de942452142f2e8b8463eb0
```

## Read a report

Open the generated `index.html` offline. Filter the rows by family, salt or
verdict. The accompanying `report.json` retains full precision. Only supplied
sections appear. Keep each run in a new directory and retain raw logs, scripts,
the commit, the binary SHA-256 and the exact Cargo lock beside the result.

- **Classroom** groups the existing corpus grader’s verdicts by category.
  Missing, refused and failed runs have separate columns. The limits come from
  the frozen expectations. The grader does not convert an unsupported event
  into a prediction.
- **Variants** reports each corpus separately. Author cases are regression
  controls. A known gap earns no credit even when the suite correctly detects it.
- **Fleet** separates conservation and independent laws from execution and
  metamorphic checks. The seventh batch has 30 cases. The sixth batch
  and each source family have 24. Notices count cases with at
  least one such event. A model boundary can accompany a correct conservation
  check. Read the underlying law report for the units and tolerances.
- **Audits** counts every recorded verdict, including earlier attempts. A
  record with no verdict contributes none. The [protocol](EXPERIMENT-PROTOCOL.md)
  covers review, basis and private evidence. Keep these reports private for
  unpublished audits.

## Reproduce

From the repository root with Python 3.11 or later, after the normal engine
setup, choose a fresh directory outside the checkout. Use the same build and
lockfile throughout. A successful workspace test log with `-- --show-output`
can supply both Rust inputs, avoiding another execution.

```sh
set -eu
out=$(mktemp -d)
cargo build --release -p kerotakis-cli
git rev-parse HEAD > "$out/revision"
cp Cargo.lock "$out/"
shasum -a 256 Cargo.lock target/release/kero > "$out/build.sha256"
cargo test --locked -p kerotakis-phreeqc --test suite mixed_melts:: -- --show-output > "$out/melts.log"
cargo test --locked -p kerotakis-cli --test suite heldout:: -- --show-output > "$out/variants.log"
python3 tools/acceptance_corpus.py local --binary target/release/kero --out "$out/classroom" --jobs 2
python3 tools/chemistry-audit/run_fleets.py --binary target/release/kero --out "$out/fleet" --jobs 2
python3 tools/scientific_dashboard.py --out "$out/dashboard" \
  --melts "$out/melts.log" --variants "$out/variants.log" \
  --classroom "$out/classroom" --fleet "$out/fleet"
```

The local classroom runner records `local-run.json` before the first case.
It identifies the checkout running the tool, whether tracked files changed,
the executable and Cargo.lock by SHA-256, and the canonical JSON corpus.
A checkout alone cannot establish where an executable was built. Keep the
original build records. A combined dashboard checks the checkout and binary
against the fleet when the local manifest is present.

Resume an interrupted run with the same command and directory. Use `--only`
with comma-separated case IDs to run a subset. Existing results including
refusals and timeouts are kept. For a retry, choose a new directory and
retain the first one. Legacy directories can still be graded offline.
Use separate directories for the deployed API and the local CLI.

All inputs are optional individually. To inspect an audit, use `--audit FILE`.
The dashboard rejects missing systems, inconsistent family identities and
incomplete fleet reports. It records the Rust log hashes and the fleet’s own
producer identity. Other inputs have independent provenance. The viewer cannot
prove that arbitrary logs came from a common executable.

## How to interpret melt errors

The historical comparison uses a quarter-kelvin grid and the first temperature
with 2% of the water liquid. Three of the eight examples informed development.
The 3 K rule is unchanged. The two illustrative zinc compositions differ from
the measured ones. The new comparison keeps its own denominator.

[Ahmed, Ibbotson, Somodi and Shamberger, Table 2](https://pmc.ncbi.nlm.nih.gov/articles/PMC10964232/#tbl2)
reports DSC measurements at 1 K/min. The [test fixture](../tests/measurements/zinc-nitrate-eutectics.json)
converts the component mass fractions to grams per 100 g and uses the reported
mean temperatures in °C. Only those fields enter the comparison. Enthalpies,
nucleation, cooling runs and literature estimates are excluded. The 2% liquid
proxy and a DSC onset need not coincide. The potassium measurement has only
one sample. [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/),
retrieved 2026-12-26. See `ahmed-zinc-eutectics` in
[the provenance inventory](../provenance/sources.toml).

For solubility, each residual is the difference in natural log activity
product between a two-salt solution and that solid’s pure-salt reference.
The RMS over all 127 points weights observations equally. A separate ceiling
on the RMS and largest absolute error for each of the 37 systems prevents
an improvement elsewhere from concealing a regression. The ceilings capture
the baseline at six decimal places rounded upward. They are regression
limits, independent of any claim about experimental accuracy.

The research column applies the mole-fraction Pitzer–Debye–Hückel term
to both the reference and the mixed point. It includes the solvent term for
hydrate water. See [the excess-energy expression and equation 3](https://www3.nd.edu/~markst/lsb2004.pdf#page=7).
The test holds the closest-approach parameter at 14.9 and uses the existing
25 °C slope 0.3915 from `activity_range.rs` across temperatures for sensitivity
only. The production coefficients are fixed and can already absorb part of
this effect. This exercise cannot validate a temperature-dependent activity
model or predict a corrected melting point.

### First comparison on 2026-12-26

[The fixed evidence](https://github.com/CrispStrobe/kerotakis/tree/27ac2e7b6fec663632da4c4c7a60bd3985c57a2f/audits/bench-reliability-20261226)
includes both runs, the test binaries’ hashes and the first gas failure.
Five of the eight original onsets remain within 3 K. At the published
mixtures the calculated onsets are 1.68 K high for sodium, 13.26 K high for
potassium and 16.37 K high for ammonium. Changing to the paper’s proportions
does not explain the potassium discrepancy.

| System and precipitating salt | Production RMS | Research RMS |
| --- | ---: | ---: |
| Barium and sodium nitrates, barium, 0 °C | 3.388 | 1.761 |
| Barium and sodium nitrates, barium, 30 °C | 1.662 | 0.704 |
| Calcium and potassium nitrates, potassium, 30 °C | 2.027 | 1.687 |
| Copper and sodium nitrates, sodium, 20 °C | 1.205 | 1.303 |
| All observations | 1.163 | 0.736 |

The worst absolute error fell from 4.874 to 2.581 in the trial. Eleven
systems had higher RMS and ten had a worse extreme. The production law is
unchanged. A new model needs independent pure-salt activity and vapour data
before testing mixed salts again.

## Zinc reaction rate

The [classroom case](STATUS.md#classroom-sweep-2026-12-06) asks for at least
0.5 mmol of H₂ in ten minutes. The [coupon experiment](https://doi.org/10.15406/japlr.2023.12.00424)
uses hydrochloric acid. A [sulfuric-acid study](https://doi.org/10.1149/1.3492163)
describes the importance of surface condition. Neither supplies a matched
time series for the classroom sample. The clock marks the extrapolation when
an observable zinc acid reaction occurs with aqueous sulfate present.
Changing the rate requires independent measurements with acid concentration,
temperature, exposed area, surface preparation and zinc purity. Keep the
original gas minimum and check zinc, hydrogen, charge and wait subdivision.

The [2009 zinc sheet study, pp. 714–715](https://www.peacta.org/articles_upload/PEA_27_6_2009_713_724.pdf#page=2)
also distinguishes mass loss from gas collection. Its sheet geometry and
test conditions do not establish the ten-minute yield of the classroom
sample. The model still marks that extrapolation.

## Replay benchmarks

The [workloads](../tools/bench-workloads.json) cover 100 doses, six salts
and an eight-vessel wait. Set the same Cargo profile for both revisions.
Run timed and instrumented measurements separately on an idle worker.

```sh
cargo build -p kerotakis-core --example replay_profile
KERO_ALLOCATIONS=1 target/debug/examples/replay_profile
target/debug/examples/replay_profile
cargo build --release -p kerotakis-cli
cargo build -p kerotakis-wasm --target wasm32-unknown-unknown
wasm-bindgen --target nodejs --out-dir "$out/node" target/wasm32-unknown-unknown/debug/kerotakis_wasm.wasm
node tools/bench-replay.mjs "$out/node" target/release/kero
(cd web/app && node tools/bench-fx.mjs)
```

Use the wasm-bindgen version in Cargo.lock. Native measures parsing and core
bench steps. WebAssembly measures offline replay in the portable Lab, including
serialization and JSON parsing. The first six-salt replay failed because
the cache was empty. The benchmark now generates results with the matching
native engine and stores the scripts and cache beneath the bindings directory.
Cache generation, loading and bench reset are outside the timed interval.
A missing result or safety veto still fails the run. Compare like with like. Each warms once before 11 timed runs.
The animation probe reports CPU time per frame and missed budgets for one
and four simulated vessels. It fixes the step count across display rates and
checks the same final state. Real browser paint, GPU and battery costs require
device measurements.

The first native measurements used the same lock and opt-level 1. The
hundred-dose workload allocated 59,872,224 bytes, down from 63,041,368.
The eight-vessel workload fell from 53,491,586 to 52,828,594 bytes and the
salt mixture from 71,261,955 to 70,802,841. The worker had different
background loads during the timed runs, so these support an allocation
comparison only.

## Investigate a classroom miss

To see the readings behind a miss without running the engine again, use
`python3 tools/acceptance_corpus.py grade --out "$out/classroom" --explain`
with the [saved run](#reproduce). The command prints whole-vessel samples
by command number, heat budgets, individual reaction extents and solution
species alongside graded inventories. It leaves grades and JSON unchanged.
The wall share is included in sensible heat. Reaction extents require
their stoichiometric coefficients to recover product amounts.

The report lists each miss and its readings. It also lists every case that
reported a model boundary, including those that met a narrower expectation.
An inventory can include complexed metal. A reported solution species is
converted from molality using the mass of solvent. An absent trace stays
unreported. The original expectations still grade the original inventory.

Run the [eight follow-ups](../data/acceptance/classroom-probes-v1.json)
separately. Each names its parent case. Six change one dose of reagent,
heating or cooling while retaining the outcome thresholds. The other two
replay the same commands and examine different quantities. One checks free
lead. The other reconstructs the voltage from the two reported Cu²⁺ activities
and temperatures. That comparison checks the model’s arithmetic. An
experimental voltage measurement would be needed for independent validation.

```sh
probes=data/acceptance/classroom-probes-v1.json
python3 tools/acceptance_corpus.py --corpus "$probes" local --binary target/release/kero --out "$out/probes" --jobs 2
python3 tools/acceptance_corpus.py --corpus "$probes" grade --out "$out/probes" --json "$out/probes.json"
```

To compare the two sets, use a fresh output directory.

```sh
python3 tools/scientific_dashboard.py --classroom "$out/classroom" --probes "$out/probes" --out "$out/comparison"
```

The two local manifests must identify the same clean checkout, binary
and Cargo.lock. Each corpus retains its own digest. The table links
each probe to its original status. The temperature table reports only
samples after commands. A peak between commands can be missed. If a
vessel is omitted from a later snapshot, the last column identifies
the earlier command that actually reported it.

### Reaction and solution balances

The classroom dashboard applies [seven internal checks](../data/acceptance/balance-probes-v1.json)
to the original responses. It requires identical command text, records the
diagnostic corpus digest and leaves the original score unchanged. Changed
scripts need their own run. These checks test bookkeeping and cannot establish
a physical rate constant or a solubility product.

For one command, multiply each reaction extent by its signed coefficient
and sum over the named pathways. Compare with the change in vessel inventory,
adding gas released and subtracting gas absorbed. Gas production events describe
the same material and are never added again. Use this check only when the
specified pathways and gas transfers account for the entire change. A missing
snapshot or inactive required pathway fails the check. The rate table divides
each extent by its own event duration. Parallel durations can overlap.

In the 600 s zinc replay (e09), acid dissolution consumed 120.04 µmol Zn
and oxygen corrosion consumed another 9.68 µmol. Only the first produced
hydrogen. In d17 each mole of reaction consumed two moles of aluminium and
produced three of hydrogen. In c04 both oxidant pathways contributed to the
3.014 µmol of chromium(III) and 4.521 µmol of acetaldehyde. The balances
close within 0.1 nmol while the original yield forecasts still fail.

For a dissolved component, list its multiplicity in each inventory carrier
and in each reported solution species separately. Convert molality to moles
using kilograms of solvent. The largest relative discrepancy across copper,
lead, zinc and carbonate (c01, e04, n26, n05) was 0.015% in the #1066
replay. The 0.1% reporting allowance covers rounding and omitted minor
species. A missing named species fails the comparison. In e04, 0.979 mmol
of the 1 mmol lead inventory was reported as Pb(OH)₄²⁻.

For solutes the dashboard reports the activity coefficient as activity
divided by molality relative to 1 mol/kg. A zero denominator leaves it
unreported. A metal concentration cell can use an `activity_cell` expectation
with `ion`, positive integer `electrons` and absolute voltage tolerance `tol`.
The original copper check uses Cu²⁺ with two electrons.

### Metal particle size and reaction rates

For a fixed volume of spherical grains the exposed area is 6V/d. The
kinetic rows use 100 µm as a reference diameter. The solver now retains
explicit sizes on both sides of that reference for acid dissolution,
oxygen corrosion and transfer through films on wet metal. It sums the
areas of the surviving populations. A grain's area scales with the
remaining volume to the power 2/3, a wire's with its square root, and
a sheet keeps its broad faces. Grinding resets the shape and diameter
of the remaining solid, including material without a recorded lot.

When a reaction has a finite acid rate and the solution admits that
rate, explicitly sized metal stays on the reaction clock even in strong
acid. An unspecified powder retains the legacy contact rule and uses
the reference diameter for timed rates. For mixed lots, the model
consumes uncharacterised powder first, then sized fine grains, then
coarse pieces. Within each group it removes the same fraction of each
lot. This allocation is a modelling assumption. Selective depletion,
surface roughness, passivation and transport limits for very fine
particles still need measurements.

The regression tests compare the same inventory at different diameters
and reconcile zinc loss with both acid attack and oxygen corrosion.
The geometric ratio applies to initial area. The amount dissolved over
a long wait also depends on depletion, temperature and solution chemistry.

In a 28-case native comparison against #1067, going from 100 to 25 µm
changed the simulated acid reaction extent over 10 s by factors of 4.000
for aluminium, 3.997 for zinc and 4.001 for iron. The previous factor was
1.000 in all three. Six strong-acid runs had consumed all metal on contact.
All six now start the timed step with the original inventory. Across all
28 runs, the largest difference between metal loss and the weighted sum of
reaction extents was below 1e-18 mol. These are simulation consistency checks.

### Independent metal mass loss

Use a fresh output directory for each build. The comparison records the
checkout, binary and lock hashes, the comparison corpus digest, raw observations,
temperature, discrepancies and model limits. It never writes to the classroom
corpus. The scripts use an artificial large heat reservoir to emulate a bath.
Verify each sampling temperature against the set point within 0.1 K. These
are simulator controls only. Nominal concentrations use 100 mL of water
and ignore the volume change on mixing.

```sh
python3 tools/metal_loss.py --binary target/release/kero --out "$out/metal-loss"
```

**Zinc.** [Fouda, Nazeer and Saber (2014), Fig. 1](https://doi.org/10.5012/jkcs.2014.58.2.160)
gives six approximate mass losses per area in uninhibited 0.5 M sulfuric
acid. The caption reports 25 °C and the methods report 30 °C. Run both
temperatures. The reported impurities total 0.007% by mass. The calculation
uses pure zinc and assumes all six faces of a 20 × 20 × 2 mm coupon are
exposed. The equivalent grains match its initial volume and 9.6 cm² area
but shrink differently from a sheet. The measured quantity is total metal
loss, including any oxygen corrosion. It cannot establish hydrogen yield.
The classroom e09 uses a different concentration and particle geometry.

**Aluminium.** [Fayomi, Fayomi and Elemike (2018), Tables 1, 2, 8 and 9](https://doi.org/10.1016/j.dib.2018.04.007)
report uninhibited A6063 controls in 1 M hydrochloric acid. Data adapted
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The
dimensions imply about 4.54 g at 2.70 g/cm³, inconsistent with the reported
starting masses near 1 g. The model uses each weighed mass, the stated
12 cm² and pure aluminium. The blank volume is assumed. Compare only the
fraction of each series' own five-hour loss, excluding Table 2 at 240 min
where subtraction disagrees with the reported loss. The normalised final
point equals one by construction.

The comparison verifies the simulated initial mass, balances solid metal
against the dissolved metal ions at every measurement and checks the
acid budget. Missing inventory cannot qualify as complete dissolution.

On the #1069 binary the zinc simulation at 25 °C lost 1.81 mg/cm² by
30 min and 10.59 mg/cm² by 180 min. The approximate observations were
5.0 and 9.5. At 30 °C the simulation gave 2.20 and 12.84. For aluminium
the simulated first hour accounted for about 20% at both temperatures.
The controls gave 5–9% at 30 °C and 51–53% at 40 °C. Neither comparison
justifies fitting a constant multiplier. Investigate time-dependent
surface state with independently measured area, temperature and alloy.

### Thermal gas accounting

An open vessel records gas leaving at its mouth for an immediate test.
A quiet wait clears that signal. A sealed headspace adds newly formed
gas to its initial inventory. Subtract trapped air when comparing production
to stoichiometry. A passive collection tube accepts only its unused capacity
at the receiving temperature and headspace volume. Untransferred gas remains
in its original compartment. The capacity calculation includes gas that
forms dimers as it enters. It uses the same equilibrium as the pressure
reading. A pressure-controlled receiver can expand. A continuously swept
receiver vents the incoming gas, including dense layers and gas at the
mouth. A second sweep cannot vent the same parcel again.

### Vessel heat capacity

Use the inspector on an empty vessel, or issue `wall v1 auto` before
adding material. A measured value such as `wall v1 30J/K` replaces
the estimate. Zero represents a massless wall for the contents calculation.
This is a constant lumped heat capacity in J/K at the sample temperature.
It assumes immediate thermal contact and leaves room conductance in W/K
unchanged. A calibration stays with the vessel when liquid moves.

The estimate uses the existing glassware mass and material data, including
the custom flask geometry and the porcelain crucible. Types without their
own thermal row use the existing beaker fallback. Without a wall command
the original assumptions remain in force. A loaded crucible already counts
21.25 J/K. Counting this twice would bias d15, d16 and n34. A massless
empty vessel still uses the ambient clock fallback.

Both heat and cooling events now report sensible energy integrated over
the temperature range for the **final** inventory. The wall contribution
is part of this value. Each dose with a modelled wall records the effective
`wall_capacity_j_per_k`, including a loaded crucible without a wall command.
The inspector and classroom report use the adjacent temperature readings
and reverse the sign for cooling. Older logs can supply an explicit calibration.
Without a matching previous reading the split is unknown. The report balances
`wall_j + contents_j + other_j = delivered_j` even when the temperature moves
against the applied dose. The difference from delivered energy can include
phase changes, reaction heat and material leaving the vessel.

To compare the same forecasts with estimated walls, use a fresh output
directory. The local probe generator inserts the calibration after each
vessel is created and remaps explicit sample indices. It preserves the
original checks and stores a hash of the parent corpus.

```sh
python3 tools/acceptance_corpus.py wall-probes --out "$out/walls.json"
python3 tools/acceptance_corpus.py --corpus "$out/walls.json" local --binary target/release/kero --out "$out/walls" --jobs 2
python3 tools/acceptance_corpus.py --corpus "$out/walls.json" grade --out "$out/walls" --json "$out/walls-report.json"
```

For e21 the original 25 kJ removal freezes all the water and takes the
solids to −20.23 °C. With the 83 J/K beaker estimate the simulation leaves
ice, sucrose crystals and liquid at −13.728 °C. The residual liquid contains
about 62.2% sucrose by mass. The
[Carleton SERC phase diagram](https://serc.carleton.edu/files/research_education/equilibria/water-sugar.pdf)
shows a eutectic at −13.9 °C and 62.4%. This checks the scale of the
equilibrium point only. It does not measure our vessel, verify nucleation,
or validate the energy needed to reach it. Keep this probe separate.

To distinguish apparatus error from chemistry, measure the vessel constant
with known water masses at two temperatures. Use a separate cooling trace
for ambient losses. Check the resulting parameters at a held-out volume
and compare both the immediate and delayed temperature in e18.

The 145 estimated-wall probes on top of #1064 gave 125 passes against
131 on the default route. Only e21 changed to a pass. c21, d01, d02,
d10, d20, e23 and n49 went the other way. In the three original crucible
misses, the vessel alone accounts for 4.734 of 5 kJ (d15), 2.805 of 3 kJ
(d16) and 4.764 of 5 kJ (n34). Do not fit the wall to these endpoints.

### Cooling in steps

The [freezing tests](../crates/kerotakis-phreeqc/tests/freezing_round_trip.rs)
compare a single cooling dose with several smaller ones. They calculate
the change in energy from the endpoint inventories. Liquid water and
dissolved solute at 25 °C are the reference. The calculation includes
sensible heat, excess enthalpy, the heat of solution of the actual crystal
and the heat of fusion of water carried from 0 °C to the reference.

- **e21** starts with 50 mL of water and 0.05 mol of sucrose. In a separate
  simulation with 250 J steps, the first ice appeared by 6.25 kJ and the
  first sucrose crystals by 21 kJ. By 24.25 kJ the last liquid had frozen.
  Removing the remaining 750 J cooled the solids to −20.23 °C. With the
  separate 83 J/K wall estimate, liquid remained at 25 kJ. Both schedules
  reproduce their single-dose results. The original miss stands.
- **Calcium chloride** in 50 mL of water exposed two numerical problems.
  At 10 g, the 28th 1 kJ step alternately melted and froze 0.049 mol of
  water on successive passes. A missing freezing point had sent chemistry
  back to 252 K despite a lower known limit. In 500 J steps a 0.02 K jump
  also prevented convergence. At 5 g the ice transfer itself overshot.
  The solver now uses the salt's lower limit and a continuous temperature
  bound. When successive pure ice transfers reverse, it narrows the
  interval and accounts for the latent heat of the correction. It still
  tests the full proposal for convergence before shortening any step.
- **Ice and crystals forming together** leave a solution of fixed strength.
  The energy balance now estimates the correction from two trials at that
  strength. For the 10 g dose cooled by 30 kJ in one step, the residual
  fell from 0.105 J to less than 1 µJ.

These are checks of numerical consistency. The
[activity limit](../crates/kerotakis-phreeqc/data/pitzer-electrolyte-ranges.json)
still withholds pH for concentrated calcium chloride. The
[existing table](../crates/kerotakis-core/src/cryohydrate.rs) puts its
eutectic at −50.99 °C. [Oakes, Bodnar and Simonson (1990)](https://doi.org/10.1016/0016-7037%2890%2990356-P)
measured −49.95 ± 0.15 °C at 30.33% by mass. The difference remains open.
No freezing point or classroom criterion was fitted to these simulations.

### Concentrated solutions near boiling

A macOS failure on #1064 also occurred on Linux in five of 51 simulations
within 25 J of the original 10 kJ input. A diagnostic replay needed 16–17
physical passes for two successive answers to agree. The solver now permits
bounded extra iterations for concentrated solutions with small changes in
pH and heat. The normal closure checks still apply to every accepted pair.
A deterministic oscillation test requires rollback at the hard limit.

### Phase inventories and rate coverage

Two of the [original misses](#classroom-replay-on-2026-12-28) came from
how the solver accounted for phases. The forecasts and probes are unchanged.

- **d22** counted dissolved molecular chlorine in the gas reading. Hydrolysis
  still sees the conserved molecular pool. Only the gas fraction contributes
  to pressure. Repartitioning also runs when the headspace changes without
  further reaction, including when loading a previous gas-only inventory.
- **n42** used the candle extinction limit during the burn even after
  checking the fuel at ignition. Both stages now use the same fuel data.
  The condensed reaction can consume only the material it can withdraw.
  The simulated vessel bursts in this case, so the carbon balance includes
  released gas. This adiabatic calculation cannot predict vessel failure in
  an experiment. The fuel inputs use the original nitrogen-diluent column
  of [NFPA 69, Annex C, Table C.1(a)](https://docinfofiles.nfpa.org/files/AboutTheCodes/69/69_FDR_F2023.pdf)
  as simulation approximations only.

**Rate evidence.** A modeled rate can be outside the conditions of its
source. The engine now flags this separately from missing rate coverage.
For c04 the regression checks both chromium carriers against all four
alcohol rates at 297 K in 4 M sulfuric acid from
[Hassan et al., Table 1](https://www.researchgate.net/publication/317449684_Kinetics_of_oxidation_of_aliphatic_alcohols_by_potassium_dichromate_in_aqueous_and_micellar_media).
That check cannot establish accuracy at 0.2 M.

For d17, [Al-Mayouf and Al-Suhybani, Table 4](https://direct.ksu.edu.sa/server/api/core/bitstreams/c259086e-c2a3-49bd-aa90-ae245433315d/content#page=12)
report 80.15 µA/cm² in 0.6 M HCl at 25 °C without inhibitor. Their polished
aluminium electrode and polarization measurement after 30 minutes at open
circuit differ from a ten-minute hydrogen trace for powder. For a scale
check, assume all cathodic current produces hydrogen, with the model's
initial area of 0.005 mol × 5996 cm²/mol = 29.98 cm². Then
`j = 2 F n(H₂) / (A t)` gives about 311 µA/cm² for the simulated
29.03 µmol over 600 s. The forecast of 4 mmol would require about
42,911 µA/cm². This comparison gives no basis for increasing the rate.
Surface preparation, changing area and competing reactions matter.

At this earlier checkpoint fourteen forecasts remained unresolved. The original table below tracks
the dose and activity assumptions (c01, n26, c16, e04, n05), heat and
timing (d15, d16, n34, e18, e21), and sugar ignition (n45). The three
rate cases (c04, d17, e09) need independent measurements at the modeled
conditions, including exposed metal area where relevant.

### Interval sampling

Open **Temperature and reaction rates** in the vessel inspector. Set the
seconds per interval (1–3600) and the number of intervals (2–60). Check
the total before choosing **Sample whole bench**. Ten 60-second waits
advance every vessel by ten minutes. Each wait runs the normal chemistry,
including evaporation and solution updates, then records a timeline step.
Stop after any interval or close the panel. Completed steps remain available
for undo. Sampling from an earlier step is disabled to preserve later work.

Use **Plot reading** to switch between temperature, pH, liquid volume and
individual reaction or evaporation rates. The chart places each mean rate
at the end of its interval. The table and JSON show the number of moles
evaporated per species in each interval. Missing rates leave gaps.
An ordinary single wait still produces a single endpoint.

To reproduce the schedule comparison with a built CLI, use a fresh output
directory. The tool preserves raw responses and source metadata there.
It writes CSV to standard output and never grades altered scripts.

```sh
python3 tools/wait_sampling.py --binary target/debug/kero --out /tmp/kerotakis-waits > samples.csv
```

These 24 runs gave 272 samples with the #1061 engine (binary SHA-256
`37ae6db6adfd06b1372550a2a58c00a1bc78518a61961810ffd7de6b17e15a4d`).
The first three columns of results use 600 seconds. The last uses 300.
Extra digits expose numerical differences and imply no measurement precision.

| Intervals | c04 aqueous Cr(III), µmol | d17 escaped H₂, µmol | e09 escaped H₂, µmol | e18 °C |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 3.014019 | 29.028943 | 120.043720 | 33.419164 |
| 2 | 3.019727 | 29.033922 | 120.024707 | 33.418892 |
| 5 | 3.023098 | 29.036974 | 120.013060 | 33.417935 |
| 10 | 3.024167 | 29.038009 | 120.009269 | 33.417801 |
| 20 | 3.024553 | 29.038531 | 120.007404 | 33.417761 |
| 30 | 3.024712 | 29.038295 | 120.006782 | 33.417753 |

The d17 trend reverses slightly at 30 intervals. In c04 after ten waits,
the liquid ethanol inventory fell by 102.15 µmol. Surface evaporation
accounts for 97.62 µmol of that change. Assigning the entire loss to
reaction would substantially overstate conversion. The pH fell from
0.81448 to 0.79784. These schedules refresh several quantities together,
so they cannot isolate the effect of acidity. None resolves the original
classroom misses or validates a rate constant.

### Wait consistency

In the vessel inspector, open **Temperature and reaction rates**. The chart
preserves separate commands at the same time, such as the addition in e18.
Select a sample to revisit its step. The JSON export includes the retained
samples. A temperature excursion reported inside a command has no known
time, so it appears separately. For a single wait, each rate is the sum
of reported reaction extents for that reaction and vessel divided by the
elapsed seconds. These are interval means. Missing events give no rate.

For an open aqueous vessel initially between 0 °C and 100 °C (exclusive at
the upper end) with room heat exchange and no thermostat, the kinetic
solver estimates the surface contribution by comparing two passive paths,
with and without drying. It adds that temperature difference to the
reaction and room heat calculation. Only the normal drying step commits
material and latent heat. Reaction heat can change evaporation, and a
single wait does not continuously refresh composition and activities.

To reproduce the controls, replay each original script from scratch with
only its wait changed. Use 25%, 50%, 75% and 100% of the duration, then
replace the full wait with ten equal waits in seconds. Read the final
aqueous Cr(III) inventory for c04, total hydrogen gas including escaped
gas for d17 and e09, and liquid temperature for e18. The first pair of
columns uses #1060. All numbers are simulated.

| Case and quantity | Previous single | Previous split | New single | New split |
| --- | ---: | ---: | ---: | ---: |
| c04 Cr(III), µmol | 3.22484 | 3.04786 | 3.01402 | 3.02417 |
| d17 H₂, µmol | 29.029 | 29.038 | 29.029 | 29.038 |
| e09 H₂, µmol | 120.927 | 120.109 | 120.044 | 120.009 |
| e18 temperature, °C | 33.4192 | 33.4178 | 33.4192 | 33.4178 |

Relative to the single wait, the absolute discrepancy fell from 5.49% to
0.34% in c04 and from 0.68% to 0.03% in e09. In e18 the liquid reached
35.60, 34.82, 34.09 and 33.42 °C at 75, 150, 225 and 300 seconds.
The original grade still uses 300 seconds. All four original misses remain.
These controls test numerical consistency. They cannot establish the true
reaction rates or heat losses.

### Classroom replay on 2026-12-28

On clean checkout `776c9c1505abde1fe4694987bf150970081cd30f`, the native dev
binary gave **129/145** in the frozen corpus and **7/8** in the separate
probes. These are simulation results. The table covers all original
misses. Passing a diagnostic leaves the original failure in place.

| Original | What the replay shows | What to check next |
| --- | --- | --- |
| c01, n26 | Both higher reagent doses pass the residual-solid checks. | Compare measured solubility across doses. |
| c16, e04 | The activity-based cell calculation and the free lead check pass. | Verify voltage at both cell temperatures and distinguish dissolved inventory from free ions. |
| d15, d16 | The higher heating doses pass. The original samples end at 247.80 and 157.00 °C respectively. | Check heat absorbed by the container and partial reaction extent. |
| e21 | The original ends at −20.23 °C with a model limit. The reduced cooling probe ends at −3.74 °C. | Check the freezing curve against extracted energy. |
| n34 | Both samples, 249.19 and 294.03 °C, stay below the [model's sourced 350 °C onset](../crates/kerotakis-core/src/salt_decomposition.rs). | Resolve the different onset assumption in the original expectation. |
| e18 | The 36.45 °C sample after addition falls to 33.42 °C during the five-minute wait. | Compare the time of measurement and ambient losses. |
| c04, d17, e09 | Conversion after the specified wait is low. d17 also flags missing rate coverage. | Obtain time courses at matched temperature, composition and surface conditions. |
| d22 | The reported 4.155 mmol combines released and retained gas. | Check which fraction the measurement collects. |
| n05 | The pH is 11.36 at 25.58 °C against a lower bound of 11.4. | Check the reference activity convention and temperature. |
| n42, n45 | Ethanol remains in the sealed simulation. The sugar sample stays at 25 °C with a missing-data flag. | Review flame extinction and the sugar ignition barrier separately. |

Replay identifiers (SHA-256)

```text
binary    37e394bd25ca3fabc44e941094cb3bd6f8862f548b2f7addcccfdefd347c042e
lock      533465bbd55e02451bf66de5713ebd6fb0e6221a13952a73d5fbbfad40e5bdd3
classroom 4cac06ef49959a14db53d90db68efd15908ee29706479ef65d21bf0b949fd329
probes    90c6d5f6faaff0e70345a400f199d6eeb8784b3db2410c0d992730b6c7d219cb
```

A successful workspace log also includes [two calcium chloride drying
comparisons](constants-checked-20261223.md#the-last-water-of-calcium-chloride-2026-12-28)
at 12 mbar. The smaller mixed-melt test selection above omits these core
tests. The dashboard keeps them separate from the historical and zinc scores.

## Replay comparison on 2026-12-28

The first integrated build (`9156bc8b5`) and the follow-up (`dc0da5f6c`)
used the same workloads, lockfile, compiler and dev profile at opt-level 1.
The second build indexed reviewed input names and reused parsed formulas in
the conservation ledger. It also included the updated crystal density.
These are whole-replay allocations after warmup.

| Workload | Earlier bytes | Follow-up bytes | Earlier allocations | Follow-up allocations |
| --- | ---: | ---: | ---: | ---: |
| Eight vessels | 53,158,730 | 52,987,778 | 1,250,951 | 1,247,279 |
| Six salts | 70,807,344 | 70,500,780 | 1,510,123 | 1,502,067 |
| Hundred doses | 59,888,937 | 59,719,661 | 1,385,035 | 1,381,399 |

The reduction was under half a percent by bytes on every workload.
Repeated timing runs on the same worker gave mixed results. No general
speedup follows from these allocation counts.

### Failed ignition controls

On `f6fab3b`, adding 50 mL of water and applying the simulated spark
returned the vessel to 25 °C but reported 2.76714 mol of water leaving as
gas. The empty inventory persisted. In n45, the sugar remained at 25 °C
but a warning said that it had exceeded 188 °C. Both came from treating
the temporary flame temperature as a bulk heat input.

An unsuccessful trial with vaporisation or entrainment now uses the bench
checkpoint unless the pressure model committed a rupture. A sealed gas
control exposed that distinction in the first regression run. Its pressure
warning and vented inventory must survive even without a burn. A separate heating command can supply real energy.
The dry-solid check runs again at the restored temperature if the trial
raised a decomposition warning. Test both a cold and a preheated sample.
A genuine positive combustion energy still commits the burn. The n45
forecast remains unchanged and failing. Removing the spurious warning
provides no evidence that sugar burns under these conditions.

### Sealed decomposition energy

The decomposition tables quote reaction enthalpy at 298.15 K. A rigid
sealed headspace uses internal energy. Under the ideal gas approximation
and neglecting condensed-phase pressure-volume terms, the reference
reaction energy is ΔU° = ΔH° − RT°Δn(g). See
[Chemistry LibreTexts, Enthalpy, equation 5.3.6](https://chem.libretexts.org/Bookshelves/General_Chemistry/Map%3A_Chemistry_-_The_Central_Science_%28Brown_et_al.%29/05%3A_Thermochemistry/5.03%3A_Enthalpy).
The sensible heat integral already uses Cv for sealed gases. Applying
the conversion at the final temperature would double count part of it.
A pressure-controlled gas volume can expand and retains the enthalpy basis.

The regression in `roasting.rs` computes a second balance using Cp and
the endpoint difference R(n₂T₂ − n₁T₁). It includes an inert gas inventory
in both retained-gas cases. The matrix covers 51 salt and 12 nitrate rows,
three starting temperatures and four gas boundaries. With the solver
from `63de216`, all 189 sealed cases missed the 1 µJ tolerance. The largest
residual was 1,301.45 J. After correction the largest sealed residual was
below 0.000001 J. The other 567 outcomes retained their original extent
and temperature. A second check verifies that pressure or piston volume
already agrees with the settled temperature before the next solver runs.

These are simulated conservation checks. They do not measure rates,
equilibrium shifts with gas pressure, or the heat capacity of a real
crucible. The original classroom forecasts remain fixed.

### Calibration curves in the inspector

Open **Calibration curves** in the vessel inspector. The app fits the
published numbers offline. Move the slider to interpolate, or use the
vessel temperature when it lies inside the measured interval. The button
copies only the temperature. The experiment still assumes the metal,
acid concentration and measurement method printed above the curve.
The curves describe uninhibited specimens. They do not overwrite the
bench rate laws, fit the classroom forecasts or reuse the independent
mass-loss comparisons above.

The two temperature fits use ordinary least squares of ln(rate) against
−1/(RT) with T in kelvin. The concentration fit uses ln(rate) against
ln(nominal HCl molarity). A single temperature or concentration slice
does not determine a two-variable rate surface.

| Data and scope | Fit | Prediction error when each interior reading is omitted |
| --- | --- | --- |
| [Pesha et al. (2023), Table 1](https://doi.org/10.15406/japlr.2023.12.00424), zinc, 1 M HCl, 318–338 K, three-hour mass loss per area and hour | 30.84 kJ/mol | +14.38% at 328 K |
| [Hassan and Zaafarany (2013), Table 1](https://doi.org/10.3390/ma6062436), aluminium, 4 M HCl, 30–40 °C, hydrogen volume per area and minute | 33.95 kJ/mol | −3.13% at 35 °C |
| Same study, Table 2, aluminium, 40 °C, 2–5 M HCl | Apparent order 1.818 | +6.71% at 3 M and −9.80% at 4 M |

The displayed curves use all points. For each interior check, refit
without that point and report 100 × (prediction / observation − 1).
Endpoints are excluded from scoring because withholding them would
require extrapolation. These checks test interpolation within one
study. The activation energies in the same publications are consistency
checks only. Both aluminium slices contain the same 4 M, 40 °C reading.

For zinc, the ratio of mass loss to reported rate and time implies
6 cm², whereas a single face of the reported specimen is 12 cm².
Retain the reported rates with an area warning. For aluminium, follow
the authors’ definition of exposed area in cm² and use the gas data.
The table headings have inconsistent powers of cm. Values in parentheses
use gravimetry and are excluded. The aluminium data are adapted under
[CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).

The same inspector also offers [air-foam height curves](FOAM-READINGS.md#published-air-foam-curves).
