# Does stronger copper sulfate pairing explain the low c16 voltage?

**Stronger pairing lowers the predicted voltage in every equal-temperature
comparison here.** At 25 °C it lowers the prediction from 38.60 to
37.99 mV. At 41.24 °C changing just the temperature dependence lowers
the prediction by 0.24 mV. The concentrated solution loses a larger
fraction of its free copper activity than the dilute solution does.

The [original c16 experiment](scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
gave 36.2 mV against a 39 mV minimum. The solutions ended at different
temperatures. Each row below instead puts **both** solutions at the
listed temperature so the standard potential cancels. No row scores
the classroom case. A value above 39 mV with two warm vessels cannot
establish a pass with one warm vessel.

## What the experiments constrain

[Akilan, Tables 4.6 and 4.7](https://fileserver-az.core.ac.uk/download/pdf/11231089.pdf#page=118)
reports standard association constants from [dielectric spectroscopy](https://doi.org/10.1021/jp0620769)
and a molality-based reanalysis of an independent
[conductivity study](https://www.sciencedirect.com/science/article/pii/S0167732204001722).
The latter measured dilute solutions between 5 and 35 °C. Its estimates
at 41.24 and 45 °C below are **extrapolations**. The spectroscopy
estimates depend on the activity model used to extrapolate to infinite
dilution. Neither study measured the voltage of these cells.

| Temperature °C | WATEQ4F K | Conductivity K | Spectroscopy K |
| ---: | ---: | ---: | ---: |
| 25 | 204.17 | 245.47 | 245 ± 20 |
| 45 | 232.39 | 307.98 | 299 ± 41 |

K uses the molal convention of Table 4.6 for Cu²⁺ + SO₄²⁻ ⇌ CuSO₄(aq).
The conductivity central values track the spectroscopy estimates more
closely at both temperatures. The conductivity reanalysis gives
log₁₀ K at 25 °C as 2.39 ± 0.17, which includes the shipped 2.31.
These central values are sensitivity tests. They do not establish a
new default or resolve the [water activity bias](isopiestic-sulfates-20261231.md).

## Equal-temperature voltages in mV

| °C | WATEQ4F | Change only temperature dependence | Full conductivity estimate | Spectroscopy estimate |
| ---: | ---: | ---: | ---: | ---: |
| 25 | 38.601 | 38.601 | 37.991 | 37.997 |
| 25.17 | 38.620 | 38.619 | 38.009 | — |
| 35 | 39.748 | 39.632 | 39.008 | — |
| 41.24 | 40.473 | 40.231 | 39.598 | — |
| 45 | 40.912 | 40.576 | 39.939 | 40.041 |

At 25 °C the full conductivity estimate changes the dilute Cu²⁺
activity from 0.003878 to 0.003731 and the concentrated activity
from 0.078269 to 0.071809. The losses are about 4% and 8%.
The activity ratio falls even though the analytical ratio stays at 100.
The independently inferred standard constant cannot validate
individual ion activities at 1 mol/kg.

## Reproduce the calculation

Use the [native sulfate input](sulfate-activity-20261231.md#reproduce-a-sulfate-point)
with 0.01 and 1 mol/kg CuSO₄, the row temperature and `pH 7 charge`.
Append `lk` to the headings and `LK_SPECIES("CuSO4")` to the last
PUNCH list. Start each solution in a fresh engine. Keep WATEQ4F
unchanged for the first column. For the other columns prepend this
block, replacing L with the desired log₁₀ K **at the row temperature**.
Zero enthalpy prevents applying a second temperature correction.

```text
SOLUTION_SPECIES
 Cu+2 + SO4-2 = CuSO4
 log_k L
 delta_h 0 kcal
```

With T in kelvin, T₀ = 298.15 K and R = 8.314462618 J/(mol K), use

```text
L = L₀ + [(ΔH₀ − T₀ ΔCp)(1/T₀ − 1/T) + ΔCp ln(T/T₀)] / (R ln 10)
voltage_mV = 1000 R T ln(a_concentrated / a_dilute) / (2 × 96485.33212)
```

- For conductivity use ΔH₀ = 6500 J/mol and ΔCp = 250 J/(mol K).
  Set L₀ to 2.31 to isolate temperature dependence and 2.39 for the
  full estimate. For spectroscopy use log₁₀ of the two tabulated
  central values directly.
- For checking the native constant use L₀ = 2.31, ΔH₀ = 1.22 kcal/mol,
  ΔCp = 0 and the [pinned solver's gas constant](https://github.com/CrispStrobe/iphreeqc/blob/4f2840f2fcc97047860d5e8d395762efe265a373/src/phreeqcpp/global_structures.h#L25)
  of 8.31470 J/(mol K). Keep the same voltage formula throughout.

The first run inherited a pH 5 starting estimate from the earlier
input. The repeat used the planned pH 7 start. Both runs converged
for all 34 solutions. All 578 paired output values agreed within
1.3 × 10⁻⁹ in absolute terms. Both runs reproduced the requested log constants within 10⁻¹⁰.
Both analytical totals closed to 10⁻⁶ relative error, absolute charge
error stayed below 10⁻⁵ percent and recalculated chalcanthite SI
agreed to 10⁻⁶. The [driver, source, lock and binary](mineral-equilibria-20261231.md#evidence-identity)
are unchanged from the earlier audit. The two archives retain the plans,
inputs, calculations and raw outputs. SHA-256 for the pH 5 run is
`ccd0956c94f2432a85ab63e648575223f995543b906a1b0e58314f4798481aaa`.
For the planned pH 7 run it is
`65fcd055b8ca31807301c953c3be15748cfee02f833541c151c1886f72a3a3e8`.
