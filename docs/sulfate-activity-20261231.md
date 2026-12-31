# Sulfate activity and zinc sulfide solubility, 31 December 2026

**A database match alone does not determine when a salt crystallizes.**
The bench uses a [measured salt curve](../data/solutions/solubility-v1.toml)
for copper sulfate. At 25 °C its limit is 1.408 mol/kg water. In a separate
native solution, WATEQ4F gives a positive saturation index (SI) for
chalcanthite already at 0.8 mol/kg. The [bench partition](../crates/kerotakis-phreeqc/src/aqueous/partition.rs)
keeps salts with these curves out of automatic mineral precipitation.

## Read the curve

```sh
kero coverage phases CuSO4
kero coverage phases chalcanthite
kero coverage phases ZnSO4 --curve-c 40
```

The first two reports share the same `salt_curve`. At 25 °C copper sulfate
crystallizes as the pentahydrate. Zinc sulfate changes from seven waters
to six at 39 °C. The temperature argument selects a point on the salt
curve. The database entries retain their reference constants.

- `dissolves` names the salt. `dry_g_per_kg_water` excludes crystal water.
  `mol_per_kg_water` uses that same dry basis.
- `crystal` and `waters_per_crystal` describe the form selected at
  `temperature_c`. Both are null when there is no available form.
  Check `waits_for_a_seed` before predicting a visible solid.
- `range_c` gives the first and last points of the runtime curve,
  including a freezing endpoint where available. The default 25 °C
  reading can be outside that interval. Look for `in_range: false`.
  Explicit requests outside the interval exit with status 2. A solid
  without a runtime salt curve has no `salt_curve` field and rejects
  `--curve-c`. A curve used only in melts does not qualify.
- `source`, `also_from` and `steps_from` follow the
  [solubility registry](../crates/kerotakis-core/src/solubility.rs).
  This is a pure-water reference. Mixtures, limited water and nucleation
  can change the vessel outcome.

The [mass-balance test](../crates/kerotakis-phreeqc/src/phase_selection.rs)
starts with 0.1 mol each of Cu²⁺ and sulfate in 100 g water at 25 °C.
The crystallization step leaves all of it dissolved. After adding another
0.05 mol of each ion, the step removes five waters per formula unit of
chalcanthite. The remaining ion molalities agree with the reported limit.

## What shifts the saturation index?

[Guendouzi et al. (2003), Tables 1, 9 and 10](https://www.sciencedirect.com/science/article/pii/S0021961402003154)
measured water activity at 298.15 K and calculated mean salt activity
coefficients from their electrolyte model. Keep the two comparisons
separate. Here m is molality of added salt in mol/kg water. The comparison
bands were 0.001 absolute for water activity and 10% relative for the mean
coefficient. The 1 mol/kg row for each salt was reserved before replay.

| Salt | m | Measured water activity | WATEQ4F | Fitted γ± | WATEQ4F γ± | Hydrate SI |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CuSO₄ | 0.2 | 0.9963 | 0.99498 | 0.0993 | 0.11832 | −0.623 |
| CuSO₄ | 0.5 | 0.9917 | 0.98776 | 0.0593 | 0.08192 | −0.162 |
| CuSO₄ | 0.8 | 0.9868 | 0.98048 | 0.0457 | 0.06902 | +0.081 |
| CuSO₄ | 1.0 | 0.9833 | 0.97554 | 0.0408 | 0.06416 | +0.201 |
| ZnSO₄ | 0.2 | 0.9962 | 0.99558 | 0.1080 | 0.09347 | −1.681 |
| ZnSO₄ | 0.5 | 0.9914 | 0.98942 | 0.0651 | 0.06121 | −1.272 |
| ZnSO₄ | 0.8 | 0.9865 | 0.98304 | 0.0506 | 0.05213 | −1.023 |
| ZnSO₄ | 1.0 | 0.9828 | 0.97857 | 0.0454 | 0.04946 | −0.888 |

One of eight native water activities and three of eight mean coefficients
met those bands. Recomputing the published Pitzer equations from the
rounded parameters in Table 11 reproduced the tabulated coefficients
within 0.0005. That arithmetic check uses the same source as the table.
These are native WATEQ4F tests. A vessel can obtain a separate
[water activity estimate](../crates/kerotakis-phreeqc/src/aqueous/auxiliary.rs).

For a hydrate with n waters, calculate SI as
`2 log₁₀(m γ±) + n log₁₀(a_water) − log₁₀ K`. Here γ± is the geometric
mean of free ion activities divided by analytical salt molality.
For chalcanthite at 1 mol/kg, replacing just the water term with the
measurement adds 0.017 to SI. Replacing just the ion product with the
published fit subtracts 0.393. Together the substitutions give −0.175.
At 1.4 mol/kg, close to the bench limit, the same comparison gives
−0.025 against +0.390 native. These substitutions diagnose the source
of disagreement. They do not form a self-consistent mixed solution model.

### Check the sulfate pairs

On fresh native inputs, re-declaring the original association constants
reproduced every recorded value. Then change only these constants at 25 °C.

- [IUPAC copper review, section 6.4](https://old.iupac.org/publications/pac/2007/pdf/7905x0895.pdf)
  gives 2.35 ± 0.05 for log K of CuSO₄(aq). Changing 2.31 to 2.35 moves
  γ± at 1 mol/kg from 0.06416 to 0.06188, still 52% above the fit.
  Even 2.40 leaves SI positive at +0.131.
- [IUPAC zinc review](https://publications.iupac.org/pac/85/12/2249/index.html)
  recommends 2.304 for ZnSO₄(aq) and gives an indicative 3.2 for the
  cumulative log constant of Zn(SO₄)₂²⁻. Replacing 2.37 and 3.28 moves
  γ± from 0.04946 to 0.05295 at 1 mol/kg, outside the 10% band.

For the [c16 concentration cell](scientific-dashboard.md#separate-temperature-from-reagent-dose),
the 25 °C Nernst difference calculated from **individual Cu²⁺ activities**
at 0.01 and 1 mol/kg was 38.60 mV. With the reviewed constant it was
38.30 mV. Suppressing the pair artificially gave 43.42 mV. Removing
a supported complex merely to cross the 39 mV classroom threshold
would lose the evidence for association. Mean coefficients alone cannot
measure the two single-ion activities. These pure solutions also lack
the added ligands in c01 and n26.

### Reproduce a sulfate point

Run with the extended WATEQ4F database. Leave solids out of equilibrium
so the initial supersaturation remains visible. For zinc use Zn, Zn+2,
Goslarite and seven waters. For copper use five waters. The pH is a
starting value for charge balance.

```text
SOLUTION 1
 temp 25
 units mol/kgw
 pH 5 charge
 Cu(2) 1.0
 S(6) 1.0
SELECTED_OUTPUT
 -reset false
 -high_precision true
USER_PUNCH
 -headings m s err ph ionic aw a b free sulfate pair double si k ant bro
10 PUNCH TOT("Cu(2)"), TOT("S(6)"), PERCENT_ERROR, -LA("H+"), MU, ACT("H2O")
20 PUNCH ACT("Cu+2"), ACT("SO4-2"), MOL("Cu+2"), MOL("SO4-2")
30 PUNCH MOL("CuSO4"), MOL("Zn(SO4)2-2"), SI("Chalcanthite"), LK_PHASE("Chalcanthite")
40 PUNCH SI("Antlerite"), SI("Brochantite")
END
```

All 79 original and follow-up inputs closed both analytical totals to
10⁻⁶ relative error. Absolute charge error was below 10⁻⁵ percent and
recomputed SI agreed within 10⁻⁶. Unavailable species or phases in the
shared output columns are excluded from interpretation.

## Which sulfide measurement would distinguish the models?

The [earlier comparison](mineral-equilibria-20261231.md#sphalerite-and-dissolved-complexes)
held zinc fixed. Now solve for **total dissolved zinc at SI zero**.
Two alternative sets of complexes predict the opposite pH trend from
the shipped database. A measurement only at pH 8 could conceal this.

| Reduced sulfur mmol/kg | pH | WATEQ4F | Two revised complexes | Five complexes | Three complexes |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 7 | 111.23 | 2.43 | 23.93 | 12.37 |
| 1 | 8 | 18.94 | 0.43 | 37.14 | 21.12 |
| 1 | 9 | 2.04 | 0.046 | 39.53 | 22.72 |
| 10 | 7 | 1156.59 | 34.75 | 255.42 | 126.92 |
| 10 | 8 | 198.85 | 7.06 | 376.57 | 212.44 |
| 10 | 9 | 21.39 | 0.78 | 396.32 | 227.38 |

All four prediction columns are nmol Zn per kg of water. At 10 mmol/kg
reduced sulfur the WATEQ4F concentration falls 54-fold from pH 7 to 9.
The five- and three-complex alternatives rise by factors of 1.55 and 1.79.
No matched raw solubility series was verified. The alternatives transplant
published reaction constants into a common medium. They cannot establish
the accuracy of the original studies' models or identify a preferred fit.

Use the earlier pH inputs with sodium balancing charge, pe −6, 25 °C
and fixed S(−2). Start at 10⁻⁸ mol Zn/kg and multiply total Zn by
10 raised to the negative SI after each solve. All 24 cases converged
after two updates with absolute SI below 10⁻⁶. Keep the same sphalerite
log K of −11.618. For each alternative, retain all other WATEQ4F
species and use default PHREEQC activity corrections for new complexes.

- Use the first two and then all five net reactions in the
  [1990 solubility study](https://www.sciencedirect.com/science/article/pii/001670379090367T).
  The extra species are Zn(HS)₄²⁻, Zn(OH)(HS)₂⁻ and Zn(OH)(HS)₃²⁻.
- In the last column suppress WATEQ4F's Zn(HS)₂ and Zn(HS)₃⁻ by setting
  their formation log K to −100. Use the three constants for Zn(HS)₄²⁻,
  ZnS(HS)⁻ and ZnS(HS)₂²⁻ from [Daskalakis and Helz](https://doi.org/10.1016/0016-7037(93)90129-K).

To express a net reaction on the aqueous basis, subtract the sphalerite
dissolution reaction. For a reactant H₂S also subtract its dissociation
reaction, using the active log K of −6.941679. All net log constants
recovered from activities agreed to 10⁻⁶. No parameters were fitted.

## Reproduction records

All native comparisons used the [same driver, binary, lock and databases](mineral-equilibria-20261231.md#evidence-identity)
as the preceding audit. The intervening commit changed only Markdown.
SHA-256 digests of the retained inputs, procedures and raw responses follow.

```text
sulfates  4641ce1ad39838c8336d1e1e77bf910c442b157626068e2cba9c0bcacbd3907f
pairs     7e80275580d6ddbc60e96441a0a1f1dd39e220da1ee40bc6ee37d665f37e1e75
sulfides  618c962504c96bf61243c544e12b31a787da9606bffbf745f6184d8fd2a272d0
```

[PR #1103](https://github.com/CrispStrobe/kerotakis/pull/1103) added the curve report and mass-balance check.
The full gate ran on `88448c71d14613268f023f2514a7d560d494065b`, release CLI SHA-256
`cd69e0c574aa3c1f206a91cbe3ef1c0364b193e5557279701eed52a18075fd70`, Cargo.lock SHA-256
`091f77697fda061fe8bc686f156f84f5a7147231b9cb740109df794c8f578d50`.
The original 217 classroom checks matched the previous run. The separate
scripts passed seven of eight, with all eight endpoint checks and seven
balance controls passing.
