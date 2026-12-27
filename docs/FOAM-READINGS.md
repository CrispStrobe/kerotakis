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

## Measure a video on this device

1. In **Compare a recording**, select **Local video**. Use a fixed
   side view with the whole vessel in view. Match the actual inside
   height and profile to the simulated glass. A moving camera, zoom,
   an oblique view or a hidden liquid surface invalidates this scale.
2. Enter a clip ID and the conditions. Note the dose, temperature,
   clock reference and measurement uncertainty. The clip stays local.
   The export contains the ID you enter and excludes the filename and video.
3. Seek to a known time. Vessel time equals video time plus the offset.
   **Align here with first reading** sets this frame to the time of the
   first recorded model point. Use it only when those two events coincide.
   A negative offset allows a lead-in. Skip frames before vessel time zero.
4. Tap the inside rim, inside base, liquid and top of the standing foam.
   Correct the pixel rows with the number fields if necessary. Rows count
   down from the top of the frame. The first two marks set the scale and
   lock when you add a reading. Remove all readings to change the scale.
5. Mark visible overflow as yes, no or unknown. Add the reading, seek
   and repeat the two surface marks. Capture at least two distinct times.
   Selecting another video or closing the dialog discards the marks.
   Export before leaving. You can export valid observations even when
   fewer than two fall in the model window. The comparison is then null.

Height equals the inside height times the gap between the two surfaces
divided by the gap from rim to base. The export retains the scale,
original pixel rows and selected playback times under `observation.ruler`.
Playback time is the browser's seek position. For exact frame timing
use a timestamped CSV. Repeat runs to estimate scatter. One pixel in
the gap spans 0.05 cm for a 12.5 cm flask occupying 250 vertical pixels.

## Import a table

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
For visible spill without a volume, append an optional `overflow` column.
Use `yes`, `no` or an empty field. For example, `2,9,,yes` records visible
overflow at two seconds with no measured exterior volume. Where both
fields are supplied, a positive volume requires `yes` and zero requires `no`.

Pasted data stay in the local dialog. The JSON export includes these fields,
the current command prefix, model points, aligned rows and differences
in model minus observed order. It always says `calibrated: false`.

## Read the comparison

- The engine reports discrete states. The plot uses vessel seconds, independent
  of animation speed. At a same-time change the graph connects the
  incoming and final levels vertically. Earlier times interpolate to
  the incoming value (stored as `before`). The time itself uses the final value.
  The first positive head begins the series. Undo, deletion or a changed
  profile starts fresh. A restore supplies the current reading only.
- The comparison interpolates the model at measurement times inside its
  window. It reports the number excluded, with no extrapolation or time fit.
  Peak height is the greatest matched sample. Outside-volume error uses
  only numeric outside readings. Both errors use root mean square differences.
- Each series brackets first overflow from its own last dry and first wet
  readings. Interpolated volumes supply no event times. An incomplete
  interval or one outside the matched time span is unknown. A second burst
  cannot substitute for a missed first one. Truncated model traces omit
  this interval because an earlier overflow could have been lost.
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
