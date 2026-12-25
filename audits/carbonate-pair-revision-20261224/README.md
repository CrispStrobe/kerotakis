# Sodium's hold on carbonate, law version 2 — 2026-12-24

The four protocols are the unchanged ones of the
[2026-11-12 correction](../carbonate-law-correction-20261112/README.md): 300 mL of water and
0.0005/0.001/0.002/0.004 mol NaHCO3, measured at once.

## What failed first

[`first-failure`](first-failure/polyprotic-carbonate-law-checks.json) is the report as the fleet
wrote it: law `pc-bicarbonate-closed-carbon-v1` refused the evidence with "missing, duplicate or
unreviewed aqueous species". The engine no longer has NaCO3-, which that law demands.

## Why the pair went

`wateq4f.dat` gives Na+ + CO3-2 = NaCO3- a log K of 1.27. With it the buffer of 0.025 mol/kg each
of sodium hydrogen carbonate and carbonate reads pH 9.87. The National Bureau of Standards
certified 10.012 at 25 °C. The current `phreeqc.dat`, in the same pinned tree
(`vendor/iphreeqc/database`), has no such pair and gives sodium and hydrogen carbonate
`-analytic -3.589 7.94e-3 273`, from calcite solubilities in sodium chloride. That puts the buffer
at 10.02. The engine took over that entry on 2026-12-23
(`crates/kerotakis-phreeqc/src/lib.rs`, `CARBONATE_PAIRS`).

## Law version 2

[The checker](../../tools/chemistry-audit/carbonate_closed_equilibrium.py) takes the pair from
`phreeqc.dat`'s own analytic expression, not from the engine's constant, and allows the three
decimals to which the engine states it. Balances, the other mass-action equations, water activity,
provenance and rounding rules are those of version 1. No expected pH is stated. Version 1 is still
checked against the evidence it was written for.

The saved cases came from the native binary with SHA256
`d7c2fb6e043283ae550aa34cd045e3da0c67c3a544bb23799a1f9dc27a3b04a0`, built from commit
`cd18d1f19446e257efbc22b39c4760c65b396da8`. The law accepts all four and rejects 40 corrupted
variants. One corruption was changed for version 2: the pair now holds less than the rounding of
Na+ at the smallest dose, so emptying it can no longer be seen there. The variant fills it instead.

```console
python3 tools/chemistry-audit/review_closed_carbon_contract.py --check
python3 tools/chemistry-audit/test_carbonate_closed_equilibrium.py audits/carbonate-pair-revision-20261224 --law v2
```
