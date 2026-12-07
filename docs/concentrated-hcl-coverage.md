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
