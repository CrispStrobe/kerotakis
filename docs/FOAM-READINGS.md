# Comparing a foam recording

Choose **Design a flask** or **Compare two designs** on the empty bench.
For a matched pair, change only one dimension. Run a starter and advance
the simulation clock to sample drainage. Open **Foam over time** for
either vessel to freeze the readings and the command list. The chart
switches between height above the liquid inside the glass and instantaneous
excess outside. The table gives the same values. Export JSON before
leaving the page if you need the earlier readings.

## Align the clocks

Use a recording with a known scale, inside profile, dose, temperature and
time origin. Align it to the vessel clock, including any elapsed time before
the final addition. Measure the vertical gap from the liquid surface to the
standing head, capped at the inside rim. Do not include an airborne plume.
Leave the outside field blank unless the current excess volume is known.
A collected mass, maximum plume height or cumulative spill is a different
observable.

In **Compare a recording**, paste CSV with decimal points and the exact
vessel token shown above the chart. The following **synthetic fixture**
illustrates the format. It supplies no calibration data.

```csv
# source=synthetic fixture
# conditions=linear interpolation test
# vessel=flask_18_30_45
time_s,height_cm,outside_ml
0,2,0
1,5,
2,9,55
6,1,0
```

For constant-rate footage add `# fps=25` (using the actual frame rate)
and replace `time_s` with `frame` in the header. Frame zero must correspond
to simulation time zero. Use timestamps for variable-rate footage. Provide
two to 1,000 strictly increasing readings. In the source and conditions
fields record the clip ID, scale, time origin, run conditions and uncertainty.
Pasted data stay in the local dialog. The JSON export includes these fields,
the current command prefix, model points, aligned rows and differences
in model minus observed order. It always says `calibrated: false`.

## Read the comparison

- The engine reports discrete states. The plot uses vessel seconds, independent
  of animation speed. Multiple commands at one time replace that sample.
  The first positive head begins the series. Undo, deletion or a changed
  profile starts fresh. A restore supplies the current reading only.
- The comparison interpolates the model at measurement times inside its
  window. It reports the number excluded, with no extrapolation or time fit.
  Peak height is the greatest matched sample. Outside-volume error uses
  only numeric outside readings. Both errors use root mean square differences.
- The first overflow interval spans the last known zero and the first positive
  exterior reading. If either is missing, the time is unknown. A head already
  over the rim at the first engine tick has no observed arrival interval.
- The time from peak to half height uses the first descending half-height
  crossing, interpolated between observations. It measures the visible head.
  A tapered vessel can give a different half time for volume.

## Evidence still needed

The application tests use synthetic curves with known differences. To
calibrate, collect independent repeated runs at multiple bores and neck
lengths, preserve the unmodified recordings and document reuse rights.
Separate fitting and held-out comparisons before estimating parameters.
Repeat with a different supported foaming mixture. Report uncertainty,
excluded observations and failed comparisons as well as successes.
Follow the [experiment audit protocol](EXPERIMENT-PROTOCOL.md) before
promoting any result to a benchmark.
