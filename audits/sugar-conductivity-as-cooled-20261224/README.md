# Sugar as a conductivity control, at the temperature it leaves — 2026-12-24

Four unchanged protocols dissolve 1 or 2 mmol of glucose or sucrose in 250 mL of water and measure
the conductivity. The original relation asks for equal readings to 1 part in 100 000.

## What failed first

[`first-failure`](first-failure/household-biochemistry-law-checks.json): 0.055066, 0.055044,
0.055077 and 0.055065 uS/cm, a spread of 6 parts in 10 000.

The readings used to be equal because the water's pH was taken before the sugar had cooled it. In
the same corpus `r435-12-glucose-ph-wait-null` asks that a wait leave the pH of a sugar solution
alone, and that failed for the same reason: the pH caught up with the temperature one step late.
The engine now reads it at the temperature the solution comes to. That relation holds, and this one
no longer does.

## The bound

It is worked out without the engine. Dissolving glucose takes up 10.9 kJ/mol, so 2 mmol cool 250 mL
of water by 0.021 K. The conductivity of pure water rises by about 5.5 % per kelvin at 25 °C: half
of the 55.8 kJ/mol of its dissociation gives 3.8 %, the mobility of its ions the rest. The four
solutions may therefore differ by 0.0012 of the reading. The control loses nothing by it: 8 mmol/L
of a substance that conducts would read about ten thousand times as much.

`source-fleets-2` keeps the original relation. The successor
[`source-fleets-2-reviewed-20261224`](../../tools/chemistry-audit/source-fleets-2-reviewed-20261224/)
changes this relation and the [closed-carbon law](../carbonate-pair-revision-20261224/README.md);
`review_closed_carbon_contract.py --check` proves that it changes nothing else.
