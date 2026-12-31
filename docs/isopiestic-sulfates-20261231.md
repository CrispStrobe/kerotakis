# Copper and magnesium sulfate at equal water activity

At 25 °C the seven solutions below had the same measured water activity,
0.9800. The native WATEQ4F calculation gives 0.97655 at the magnesium
end and 0.97153 at the copper end. **It predicts a drop in water activity
as copper replaces magnesium even along a line of constant water activity.**

[Akilan (2008), Table 6.1, printed p. 149](https://fileserver-az.core.ac.uk/download/pdf/11231089.pdf)
reports an isopiestic experiment. Solutions exchanged water through the
vapor phase with a sodium chloride reference until their water activities
matched. The osmotic coefficient φ expresses the resulting depression of
water activity per mole of solute particles. For these salts use
φ = −ln(a_w)/(2 × 0.01801528 × m), where a_w denotes water activity and
m is total analytical salt molality. The tabulated φ values imply water
activities between 0.9800366 and 0.9800388. Keep the published φ values
to avoid amplifying rounding in the common reference.

| CuSO₄ mol/kg water | MgSO₄ mol/kg water | Experimental φ | Native φ | Pitzer φ |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 1.0660 | 0.5250 | 0.61770 | 0.53463 |
| 1.1591 | 0 | 0.4828 | 0.69161 | 0.47708 |
| 0.2345 | 0.8476 | 0.5172 | 0.62870 | 0.52190 |
| 0.4694 | 0.6358 | 0.5064 | 0.64103 | 0.51024 |
| 0.7003 | 0.4224 | 0.4985 | 0.65530 | 0.49870 |
| 0.9298 | 0.2112 | 0.4905 | 0.67188 | 0.48772 |
| 0.5852 | 0.5298 | 0.5019 | 0.64787 | 0.50451 |

Across the five mixtures the mean absolute error in φ falls from
0.14606 to 0.00283 using the published binary parameters. The two
pure-salt errors have opposite signs for Pitzer, so some cancellation
is possible. A linear interpolation of the **observed** endpoint φ
values by copper mole fraction gives an error of just 0.00065. This
last calculation already uses the same experiment. It shows how little
curvature these mixtures can resolve. Adding fitted mixing terms here
would have weak experimental support.

All seven points share one reference. A second water activity and a
temperature series are needed to judge transfer. The 1.7585 mol/kg
copper endpoint in the sodium series exceeds the earlier copper fit
range and was excluded. These measurements cannot determine individual
ion activities, the c16 voltage or the identity of a precipitate.

## Reproduce the comparison

Use the binary parameters from [Guendouzi et al. (2003), Table 11](https://www.sciencedirect.com/science/article/pii/S0021961402003154).
Both cations have charge +2 and the common anion has charge −2.
Evaluate each binary contribution at the **total** molality, with
ionic strength 4m on the stoichiometric basis. Weight by cation mole
fraction. This approximation sets the unlike-cation and ternary
interaction terms to zero. No parameters were fitted to Akilan.

```python
from math import exp, sqrt

def predict(cu, mg):
    m = cu + mg
    r = 2 * sqrt(m)
    def binary(b0, b1, b2, c):
        b = b0 + b1 * exp(-1.4*r) + b2 * exp(-12*r)
        return 1 - 4*0.39194*r/(1 + 1.2*r) + m*b + m*m*c
    phi = (cu * binary(0.2239, 2.504, -54.24, 0.0127)
           + mg * binary(0.2305, 3.267, -47.93, 0.0232)) / m
    return phi, exp(-2*m*0.01801528*phi)
```

For the native column, use the [same WATEQ4F driver and database](mineral-equilibria-20261231.md#evidence-identity)
as the earlier audit. Substitute each pair of molalities and their sum
for sulfate. Leave solids out. Start with pH 5 as the charge-balance
estimate. The last row is shown with the successful bench estimate.

```text
SOLUTION 1
 temp 25
 units mol/kgw
 pH 7 charge
 Cu(2) 0.5852
 Mg 0.5298
 S(6) 1.115
SELECTED_OUTPUT
 -reset false
 -high_precision true
USER_PUNCH
 -headings cu mg s err ph ionic aw
10 PUNCH TOT("Cu(2)"), TOT("Mg"), TOT("S(6)"), PERCENT_ERROR, -LA("H+"), MU, ACT("H2O")
END
```

The last row failed to converge at initial pH 5. Retrying initial
pH 3 through 8 with both 1.115 and 1.1150000000000002 mol/kg sulfate
gave the same split at both precisions. Starts at 3, 5 and 6 failed.
Starts at 4, 7 and 8 agreed within 10⁻⁹ across all output columns,
giving pH 4.50375 and water activity 0.974308. The
[bench input](../crates/kerotakis-phreeqc/src/aqueous/input.rs)
already starts at 7. The activity discrepancy persists after convergence.

All retained solutions closed positive analytical totals to 10⁻⁶
relative error and zero totals to 10⁻¹⁰ mol/kg. Absolute charge error
was below 10⁻⁵ percent. The archive includes the original failure,
12 retries, comparison plan and verification. Its SHA-256 is
`4def2b1352237a2b3aefd6d73334cf019881355373e82868b7684ad8bd3e61d7`.
