# Concentrated hydrochloric acid coverage

The shipped PHREEQC Pitzer fit for HCl has a stated range of about
6 mol/kg water. Outside that range, the solver withholds aqueous pH,
speciation, saturation, dissolution, precipitation and reaction heat.
The poured inventory and any changes from independent supported solvers stay
in the vessel. [Shipped parameter ranges](activity-model-range-coverage-20261109.md)

## KCl solubility benchmark

The [benchmark evaluator](../tools/kcl-hcl-benchmark.py) transcribes the HCl and
KCl mass percentages from Table B-4 of Noble, Shanks and Bauer's public-domain
Bureau of Mines report. It converts each saturated solution to moles per
kilogram of water by subtracting both reported solute masses from the solution
mass. It interpolates along each isotherm at fixed HCl molality, then across
temperature. Both neighbouring isotherms must bracket the requested
composition. This preserves the measured upturn in KCl solubility at high HCl
and excludes extrapolation as the acid-saturation limit changes with temperature.
[Bureau of Mines RI 8991, Table B-4](https://stacks.cdc.gov/view/cdc/10707)

The native CLI replay (engine source `87a7f595`) of the reported bench case
retained the 37% HCl and KOH inventories at **25 °C** and withheld aqueous
results. The activity-range refusal persisted through stirring and the
pH measurement. For an independent check,
assuming complete stoichiometric neutralization gives **15.8006 mol/kg HCl**
and **0.2380 mol/kg total KCl**, with the product water included in the solvent
mass. This calculation defines a reference composition outside the engine run.

| Evaluation | KCl saturation (mol/kg water) |
| --- | ---: |
| RI 8991 interpolation at the reference composition and 25 °C | 0.2650 |
| RI 8991 interpolation at the reference composition and the earlier displayed 32.2 °C | 0.3025 |
| Linke and Seidell measurement at 15.772 mol/kg HCl and 25 °C, reproduced in Nichols and Taylor Table 6 | 0.300 |

The three estimates are above the reference KCl total. The equilibrium evidence
therefore points away from the earlier **0.0132 mol** precipitate. At the exact
Linke and Seidell HCl molality, the Bureau of Mines interpolation gives
**0.2643 mol/kg**, about **12% below** the 25 °C measurement. Keep that
discrepancy as a check for future fits. The warmer evaluation is a sensitivity
check to the earlier display. [Nichols and Taylor, Table 6](https://inldigitallibrary.inl.gov/content/uploads/50/2026/04/3318196.pdf#page=96)

```sh
python3 tools/kcl-hcl-benchmark.py --hcl-molal 15.8006 --temperature-c 25 --kcl-molal 0.238
python3 -m unittest tools/test_kcl_hcl_benchmark.py
```

## Independent checks across concentration

Eight clearly readable overlapping measurements from Potter and Clynne
(Table II) cover **1.44–6.86 mol/kg HCl and 23.89–58.75 °C**. The unchanged
RI 8991 interpolation has a **2.5% mean absolute relative error** and a
**5.5% maximum** across those points. Measurements outside the isotherms
and one ambiguous digit in the available scan were excluded. The comparison
is reproducible with `python3 tools/kcl-hcl-benchmark.py --cross-check`.
[Potter and Clynne, 1980](https://doi.org/10.1021/je60084a015)

At 25 °C, **18 of the 19** Linke and Seidell points reproduced in
Nichols–Taylor Table 6 are inside both neighbouring isotherms. The remaining
point at 17.227 mol/kg HCl exceeds the 40 °C isotherm's maximum. The **8
in-domain points above 8 mol/kg** all give higher KCl solubility than the
benchmark, with the interpolation **6.1–14.5% low**. This direction makes
the earlier simulated precipitate even less plausible, but the low-acid
agreement does not establish a quantitative high-acid phase route.
[Nichols and Taylor, Table 6](https://inldigitallibrary.inl.gov/content/uploads/50/2026/04/3318196.pdf#page=96)

## Reduced concentration-product fit

The [fit evaluator](../tools/kcl-hcl-fit.py) fits a smooth correction to
the apparent KCl saturation product `Q = s(a + s)`, where `a` is analytical
HCl molality and `s` is KCl saturation molality. It anchors the zero-acid
product `Q₀` to the measured pure-water solubility. The four fit terms are
`x`, `x²`, `x³` and `xt` in `log(Q/Q₀)`, with `x = a/10` and
`t = (T − 40 °C)/20 °C`. The fitted product defines a saturation boundary,
without separately identifying ion activities or Pitzer interaction parameters.

The split reserves every third interior RI 8991 row before fitting, giving
31 training and 12 held-out rows. The comparison interpolator uses the
same training rows and both methods use the same domain. Potter–Clynne and
Linke–Seidell measurements are excluded from the fit. They were already
available from the preceding source review.

| Check | Points compared | Interpolation mean absolute relative error | Fitted product mean absolute relative error |
| --- | ---: | ---: | ---: |
| RI 8991 held out, all in-domain | 12 | 3.39% | 3.90% |
| RI 8991 held out, above 8 mol/kg HCl | 6 | 2.32% | 4.07% |
| Potter–Clynne overlap | 8 | 1.91% | 3.31% |
| Linke–Seidell at 25 °C, all in-domain | 18 | 6.32% | 7.48% |
| Linke–Seidell at 25 °C, above 8 mol/kg HCl | 8 | 10.48% | 14.65% |

At the reference bench composition the fit gives **0.2394 mol/kg** KCl
saturation against **0.2380 mol/kg** total KCl. That margin is small compared
with the errors on held-out high-acid measurements. Since the fit is worse
than interpolation on all five comparisons, it remains a research result.
The bench keeps the current model-domain limits.

Run `python3 tools/kcl-hcl-fit.py` with NumPy to reproduce the RI 8991
and Potter–Clynne comparisons. To evaluate additional measurements, pass a
CSV with columns `temperature_c,hcl_molal,kcl_molal` via `--reference-csv`.
The compiled Linke–Seidell table stays in its source.

## Association-based Pitzer model

Nichols and Taylor's 2003 report parameterizes the chloride system through
about 16 mol/kg at atmospheric pressure and 0–110 °C. Its HCl–KCl solubility
regression has direct support at 25 °C. The reference composition above
has about 16.04 mol/kg on the report's stoichiometric ionic strength scale,
near that boundary. Redistribution rights for the report's compiled parameters
and ASPEN files remain unconfirmed. The independent interpolator uses the
public-domain RI 8991 experimental table. [Nichols and Taylor, INEEL/EXT-03-01167](https://digital.library.unt.edu/ark:/67531/metadc879391/)

The interpolator is a read-only acceptance tool. An engine route needs
independent validation of the KCl partition in its admitted range and checks
for mixed electrolytes, composition limits and mass conservation. Hydrogen-ion
activity and reaction heat require their own measurements. Potter and
Clynne provide KCl and NaCl solubilities from 20–85 °C up to 20% HCl by
mass for lower-acid checks. [Potter and Clynne, 1980](https://www.usgs.gov/publications/solubility-nacl-and-kcl-aqueous-hcl-20-85degc)

Partanen and colleagues give a separate check on the **mean activity** of
binary HCl through 16 mol/kg water at 0–50 °C. Mixed HCl–KCl requires
its own interaction terms and validation data.
[Partanen et al., 2007](https://doi.org/10.1007/s10953-006-9099-9)
