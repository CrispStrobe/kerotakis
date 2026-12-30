# Oracle Jobs (LIC-010)

Oracle jobs run build-time-only validation tools against external
references (stock PHREEQC, Cantera, Reaktoro, etc.). Their output
never ships in a release binary.

## Directory structure

```
tools/oracle/
├── README.md          ← this file
├── cache/             ← oracle-specific build cache (gitignored)
├── output/            ← raw oracle results (gitignored)
└── approved/          ← reviewed oracle facts promoted to test fixtures
```

## Rules

1. Oracle binaries and their outputs live under `tools/oracle/`,
   never in `crates/` or `data/`.
2. `cache/` and `output/` are in `.gitignore`. Nothing from these
   directories enters version control without explicit review.
3. Approved oracle facts (numerical values, tolerances) are copied
   to `crates/*/tests/oracle/expected/` as reviewed test fixtures.
4. Oracle jobs do not run in CI by default. They run on demand in a
   licensed oracle environment.
5. The oracle itself (e.g. stock PHREEQC binary) is never committed,
   vendored, or fetched by CI.

## Foam comparisons

[Dashboard](../../docs/FOAM-ORACLES.md) · [Data credits and admission](approved/README.md)

Run `python3 -m tools.oracle.foam` from the root for JSON. Use `--check`
to compare the reviewed dashboard and numeric fixtures, or `--write` to
regenerate after review. The dependency-free comparisons run under
`python3 -m unittest tools.tests.test_foam_oracles`. In web/app run
`npm test -- src/lib/foamOracle.test.ts` to check the app against the
reviewed targets. No external solver, network, production dependency or
new hosted job. Input digest changes require a fresh rights and split review.

Use `--score path.json` only with locally authorised, matched observations.
The file is an array. A record with `sample` (as in peroxide.csv) and
`predicted_height_cm` scores the distance to the reported range at about
60 s. Check membership too, since an excluded boundary has zero distance.
A record with `trace_s_ml` (predicted [seconds, foam mL] pairs), `target_ml`
and `observed_s` reports the first linear crossing and signed time error.
An unbracketed crossing returns null. Neither format fits coefficients.

### Interpretation

* Fit A(1−exp(−kt)) and Akt/(1+kt) to the same eight early oxygen volumes
  per dose. The second k is an effective inverse time, not an intrinsic
  bimolecular rate constant. Profile the amplitude subject to A ≥ last
  training volume. Search log k on a grid, refine locally and compare with
  persistence. Deletion ranges measure sensitivity, not confidence intervals.
* For each detergent, estimate the mean of yield stress divided by σ/r32
  and mean growth of squared radius per minute on the other three products.
  Predict with the held-out product's 20-minute radius and surface tension.
  Compare with the training mean and unchanged radius. These folds overlap.
  Treat the small sample as exploratory. No shared coefficients across assays.
* Represent a fixed gas volume by equivalent equal spheres at the measured
  or predicted radius. Their count follows inverse cubic scaling and their
  pressure jump is 2σ/r. Actual counts cannot be inferred from r32 alone.
* Compare a spatially uniform draining fraction dL/dt = −k L^p at matched
  half times. The linear, node-like (3/2) and channel-like (2) reductions
  neglect capillary gradients. See [Perspectives on foam drainage](https://www.princeton.edu/~stonelab/Publications/pdfs/From%20Howard/foams/stonekoehleretal-foam-mini-review03.pdf).
  Liquid drainage and bubble survival are separate observables.
* Integrate fully developed Herschel–Bulkley pipe flow outside the plug.
  The example uses radius 7 mm, length 40 mm, yield stress 10 Pa, consistency
  1 Pa·s^0.7 and index 0.7. Compare Newtonian and Bingham limits analytically.
  These illustrative values cannot establish transient overflow timing.
* Integrate 512 midpoint disks per profile section. Compare volume and
  inverse height fractions and relative opening area to within 1e-6.
  Geometry uses stated capacity and height, so cannot validate either input.
  Oxygen rate comparison uses absolute tolerance 5e-8 per second.
  Frozen scores detect regressions, without certifying physical accuracy.
