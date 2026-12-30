# Foam oracle dashboard

Generated with `python3 -m tools.oracle.foam --write`. [Evidence, rights and exclusions](../tools/oracle/approved/README.md) · [Methods and checks](../tools/oracle/README.md#foam-comparisons)

## Peroxide

Oxygen worksheet, 8 training and 4 later readings per mass. Errors are RMSE in mL. Rate ranges omit one training point at a time.

| MnO₂ (mg) | First order | Second order | Last value | First-order k (1/s) | Deletion range (1/s) |
|---|---|---|---|---|---|
| 50 | 0.536 | 0.243 | 2.739 | 0.01009 | 0.00902–0.01113 |
| 100 | 0.460 | 1.735 | 0.000 | 0.02088 | 0.01928–0.02301 |

Five approximate foam heights at about 60 s are available as bounds only. No matched tissue-specific forecast. No peroxide foam calibration or time-to-volume score.

## Detergents

Leave one product out. Each row uses the other three products to predict yield stress and 30-minute radius from initial properties.

| Held out | Yield observed / predicted (Pa) | Within published ± | Radius observed / predicted (mm) |
|---|---|---|---|
| A | 15.0 / 13.69 | no | 0.2806 / 0.3493 |
| B | 10.0 / 9.27 | yes | 0.3682 / 0.3922 |
| C | 10.1 / 12.84 | no | 0.4475 / 0.3748 |
| D | 11.0 / 10.42 | yes | 0.4303 / 0.4283 |

Yield RMSE 1.587 Pa against 2.725 Pa for the training mean. Radius RMSE 0.0514 mm against 0.1035 mm for persistence. Four products from one study give a transfer diagnostic, with no external replication.

## Numerical checks

These are model predictions. No experimental accuracy implied.

- Liquid remaining after four half-drain times for p = 1 is 6.25%.
- Liquid remaining after four half-drain times for p = 1.5 is 14.17%.
- Liquid remaining after four half-drain times for p = 2 is 20.00%.
- Example neck at 100 Pa differential passes 0.000 mL/s.
- Example neck at 150 Pa differential passes 0.467 mL/s.
- Example neck at 200 Pa differential passes 2.619 mL/s.
- 6 profiles with 19 internal heights each, plus opening areas, have independent disk-integration targets.
