# Zinc and copper equilibrium checks, 31 December 2026

**Keep the fresh hydroxide defaults.** A constant measured for one zinc
preparation improved the first three comparisons but missed the reserved
dose. Switching copper from fresh to crystalline hydroxide made both
earlier discrepancies larger. The strongest effect in the sulfide test
came from which dissolved complexes the database could represent.

These are native equilibrium calculations on the [reviewed databases](../crates/kerotakis-phreeqc/src/lib.rs).
The tests leave the [classroom forecasts](../data/acceptance/acceptance-corpus-v1.json)
and all shipped constants unchanged. Neither hydroxide study included
the sulfate present in c01 and n26.

## Zinc in nitrate

[Schindler et al., IUPAC SDS 23, p. 191](https://iupac.github.io/SolubilityDataSeries/volumes/SDS-23.pdf#page=210)
report two different quantities. Compare their experimental column
for 0.2 M KNO₃ or NaClO₄ with a concentration quotient in that medium.
Use the extrapolated column only for a standard-state comparison.

At 25 °C the [USGS WATEQ4F table, entries 271–275](https://wwwbrr.cr.usgs.gov/projects/GWC_chemtherm/pubs/wq4fdoc.pdf#page=36)
identifies `a` as amorphous. Treat `g` and `e` as candidate correspondences
for γ and ε. Neither a matching value nor a suffix identifies an
unknown precipitate.

| Solid | Experimental log quotient | WATEQ4F in KNO₃ | Study extrapolation | Database log K |
| --- | ---: | ---: | ---: | ---: |
| Amorphous | 12.70 | 12.746 | 12.48 | 12.45 |
| γ candidate | 11.96 | 12.006 | 11.74 | 11.71 |
| ε candidate | 11.75 | 11.796 | 11.53 | 11.50 |

Use 0.2000 and 0.2015 mol/kg each of K and N(5), with K balancing
charge, 10⁻⁸ mol/kg each of Zn and Cu(2), pe 8 and pH 7 and 8. The
calculated nitrate concentrations spanned 0.19941–0.20090 mol/L. All
four trials per solid met the preselected 1% concentration and 0.10
log-unit comparison bands. These bands exceed the reported precision
for amorphous material. The database and review may share source data.

The trace solutions establish the activity correction. No solid was
precipitated. To evaluate the conditional saturation quotient, subtract
the saturation index (SI) from log₁₀([Zn²⁺]/[H⁺]²) at the same medium
composition. With PHREEQC molalities the expression is
`LM("Zn+2") - 2*LM("H+") - LOG10(TOT("water")/SOLN_VOL) - SI("Zn(OH)2-a")`.
Changing the trace pH had an effect below 0.000001 log unit.

## Zinc in sodium hydroxide

[Dietrich and Johnston, p. 199](https://iupac.github.io/SolubilityDataSeries/volumes/SDS-23.pdf#page=218)
prepared zinc hydroxide by evaporating ammonia from a solution of a
washed precipitate. They measured solubility after 24 hours and reported
a separate electrochemical solubility product of 3.3 × 10⁻¹⁷. Treating
this as an activity product with pKw 14 gives an acid dissolution log K
of 11.51851. This assumption tests the sample's reported value without
assigning a crystal structure.

At 25 °C vary the solid constant and the aqueous hydrolysis constants
independently. The alternative aqueous set uses the [IUPAC Zn review,
Table 1](https://publications.iupac.org/pac/85/12/2249/index.html).
For Zn²⁺ + n H₂O ⇌ Zn(OH)ₙ⁽²⁻ⁿ⁾ + n H⁺, replace log β for n = 2, 3, 4
from −16.90, −28.40, −41.20 to −17.82, −28.05, −40.41. Both sets use
−8.96 for n = 1. Keep WATEQ4F activity corrections. This isolates a
change in standard constants without implementing the review's full
treatment of the medium.

Each result is predicted divided by observed dissolved Zn per mole of
sodium. The last dose was reserved before running this comparison.

| NaOH mol/L | Observed Zn/Na | Fresh | Study solid | Fresh + revised aqueous | Study solid + revised aqueous |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0.1554 | 0.007513 | 6.29 | 0.84 | 20.56 | 4.13 |
| 0.3416 | 0.01650 | 4.63 | 0.70 | 12.68 | 3.36 |
| 0.5430 | 0.02539 | 3.63 | 0.60 | 9.05 | 2.74 |
| **0.8641** | **0.04017** | **2.45** | **0.43** | **5.82** | **1.89** |

No column stayed within the exploratory factor of two across all four
doses. The study solid alone moved the first three inside that band
and undershot the fourth. At the fourth dose, revised aqueous constants
with the study solid raised calculated Zn(OH)₄²⁻ from 0.0142 to 0.0642
mol/kg. Free OH⁻ fell from 0.837 to 0.737 mol/kg. The latter calculation
reached ionic strength 0.93 mol/kg, where activity corrections matter.
The native solution volume stayed near 1.003 L/kg water. Independent
density and free hydroxide readings would test those assumptions.

## Copper in ammonia

[Arkhipov et al., p. 51](https://srdata.nist.gov/solubility/IUPAC/SDS-23/SDS-23-pages_34.pdf#page=18)
used dried hydroxide and a 24-hour wait at 20 °C. Compare the
[existing fresh definition](../crates/kerotakis-phreeqc/src/complexation.rs)
and the database crystal. Their 25 °C log K values are 9.36 and 8.64.
At 20 °C the solver returned 9.55064 and 8.83065. The
[fresh reference](https://doi.org/10.1021/es981121q) studied nitrate
solutions. It cannot establish the phase in concentrated ammonia.

| Analytical NH₃ mol/L | Observed Cu mol/L | Fresh Cu mol/L | Crystalline Cu mol/L |
| ---: | ---: | ---: | ---: |
| 2.58 | 0.059 | 0.03485 | 0.01854 |
| 4.60 | 0.129 | 0.09162 | 0.05122 |
| **7.28** | **0.187** | **0.17279–0.19343** | **0.10146–0.11971** |

For the first two points use the [prior application runs](scientific-dashboard.md#which-hydroxide-solid-matters)
to set ammonia molalities of 2.7544690632 and 5.1734506972. The fresh
native dissolved copper agreed with those runs within 0.03%, inside a
1% implementation check. At the reserved dose, try 1.00 and 0.75 kg
water per litre of solution. These are sensitivity endpoints, with
unknown actual density. Only the fresh results bracket the measurement.
Two endpoints cannot identify the phase or validate the activity model.

### Reproduce the dose comparisons

In independent `SOLUTION` blocks use `units mol/kgw` and `pH 13 charge`.
Give Na and Zn for zinc or N(-3) and Cu(2) for copper. Solve for the
metal molality at SI zero for each solid separately. Use 25 bisections
in log₁₀ molality from −9 to log₁₀(initial ligand molality / 3), raising
the lower limit for negative SI. For zinc start with the listed NaOH
number as molality and update it after each step to the target molarity
times `SOLN_VOL/TOT("water")`. For copper keep the fixed ammonia
molality. Multiply the resulting Cu/N ratio by target analytical
ammonia molarity. No competing solid was equilibrated.

All 24 endpoints had absolute SI below 10⁻⁵ and ligand concentration
within 0.05% of target. For example, this final fresh zinc input at
the reserved dose should give SI near zero and Zn/Na about 0.09848.

```text
SOLUTION 4
 temp 25
 units mol/kgw
 pH 13 charge
 Na 0.8666626773186936
 Zn 0.08534490449199085
SELECTED_OUTPUT
 -reset false
 -high_precision true
USER_PUNCH
 -headings si ratio
 10 PUNCH SI("Zn(OH)2-a"), TOT("Zn")/TOT("Na")
END
```

## Sphalerite and dissolved complexes

The [earlier audit](scientific-dashboard.md#borrowed-equilibria) verified
that the imported solid has the same log K. Here WATEQ4F and SIT give
opposite saturation signs at the same analytical Zn and reduced sulfur.
This comparison forces SIT outside the [normal cobalt chloride route](../crates/kerotakis-phreeqc/src/activity_routes.rs).
It establishes a coverage limit for future routing.

| pH | SIT | WATEQ4F | Suppress two sulfide complexes | Also suppress aqueous Zn(OH)₂ | Also suppress remaining zinc hydroxides |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 7 | 8.1714 | −2.0633 | 8.1898 | 8.1902 | 8.1940 |
| 8 | 9.3674 | −1.2985 | 9.3080 | 9.3412 | 9.3757 |
| 9 | 10.3932 | −0.3302 | 9.3846 | 10.1316 | 10.3991 |

The last three columns are cumulative WATEQ4F sensitivity tests. In
a separate input redefine each affected aqueous formation log K as −100.
First suppress Zn(HS)₂ and Zn(HS)₃⁻. The absolute SI difference shrinks
by 90.6–99.8%. At pH 9 the residual is still 1.009. Suppressing neutral
aqueous zinc hydroxide leaves 0.262. Suppressing ZnOH⁺, Zn(OH)₃⁻ and
Zn(OH)₄²⁻ as well leaves 0.006. SIT lacks these six species. Matching
the omissions explains the gap but would discard real chemistry.

Use the following input at pH 7, 8 and 9. For SIT only, prepend the
[borrowed block](../crates/kerotakis-phreeqc/src/derived/transfer.rs)
for Sphalerite, `ZnS + H+ = Zn+2 + HS-`, log K −11.618, ΔH 8.25 kcal/mol.

```text
SOLUTION 1
 temp 25
 units mol/kgw
 pH 7
 pe -6
 Na 0.01 charge
 S(-2) 0.01
 Zn 1e-8
SELECTED_OUTPUT
 -reset false
 -high_precision true
USER_PUNCH
 -headings si zn h hs h2s z2 z3
 10 PUNCH SI("Sphalerite"), LA("Zn+2"), LA("H+"), LA("HS-")
 20 PUNCH LA("H2S"), LA("Zn(HS)2"), LA("Zn(HS)3-")
END
```

Sodium balances charge and varies across solutions. The SI calculated
as `zn + hs - h + 11.618` agreed with the solver within 10⁻⁶. Both
element totals closed within 10⁻⁶ relative error. No solid was added.

For the original WATEQ4F inputs, `z2 - h2s - si` and
`z3 - h2s - hs - si` yield −3.620 and −2.460 at all three pH values.
Use actual activities because H₂S has an analytical temperature law.
The [1990 solubility study](https://www.sciencedirect.com/science/article/pii/001670379090367T)
inferred −5.3 and −3.3 at 25 °C. Both discrepancies exceed the 0.3
log-unit comparison band. These are inferred reaction constants. A
[second study](https://doi.org/10.1016/0016-7037(93)90129-K) uses a
different complex set. Compare total dissolved zinc with measurements
at matched pH and reduced sulfur before changing either database.

## Evidence identity

The diagnostic binary called `Phreeqc::with_database` on
`databases::wateq4f()` and `databases::sit()` and returned
`selected_output()`. The same binary ran all follow-ups. Its digest
belongs to the experimental driver, separate from the released CLI.
Original forecasts, full inputs and outputs were retained separately.

```text
source      774c1030435add0fa831f471cd8838bf312385c1
IPhreeqc    4f2840f2fcc97047860d5e8d395762efe265a373
SHA-256
Cargo.lock  091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50
driver.rs   93ecdf0210be0e61c58596e97cde9b36c5ceabd795caadade0f124361c777db9
binary      c1c8828e51b3c51742928fde2c312d6b1005370b213cfba8d0c61fc3f7d7fe88
WATEQ4F     1d89aac30a7579b587cba86a0670262c4af4e97afff07b4467900306f63131d6
SIT         c8e9b11a4ee3f726159598af7e5794d0f5398099c3a16d1bc89dcb44b2e295c9
first run   cb6eafd1a027d0903bb37ee0f81a4a29316b4f6c4f2015392d483356e971d16e
doses       61eafac628f58ebfdefcb5e4462a5c5738a10992f9b117b2acaa7783dfba364e
sulfides    d6bb51f57782bd769b1c6f96660260f51967f036b2b503260dd92c1b383eb83e
hydroxides  8d1ec7cf06709490af5d8e07d91b395888213b830beea464301495240739489b
```
