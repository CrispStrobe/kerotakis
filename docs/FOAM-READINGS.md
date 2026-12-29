# Comparing a foam recording

Choose **Design a flask** or **Compare two designs** on the empty bench.
For a matched pair, change only one dimension. Run a starter and advance
the simulation clock to sample drainage. Open **Foam over time** for
either vessel to freeze the readings and the command list. The chart
switches between height above the liquid inside the glass and instantaneous
excess outside. The table gives the same values. Export JSON before
leaving the page if you need the earlier readings.

## Compare bottles

Select **Compare two designs**. Edit A and B in turn. For a size
comparison, set the same opening, neck and shoulder in both. The default
openings differ. Choose **Capacity and inside height** for each bottle.

| Command | Rim capacity | Inside height | Liquid depth at 125 mL |
| --- | ---: | ---: | ---: |
| `new flask_18_30_45` | 250 mL | 125 mm | 36.40 mm |
| `new flask_18_30_45_500_200` | 500 mL | 200 mm | 37.21 mm |
| `new flask_18_30_45_750_250` | 750 mL | 250 mm | 33.19 mm |

The first three numbers give the inside opening, neck length and shoulder
height in millimetres. The body widens from 84% of its diameter over
a 3 mm heel. The engine solves for the cylindrical diameter that gives
the stated volume, including the shoulder and neck. A taller vessel
can therefore have a slightly narrower body. Both previews show 125 mL.
Starting an experiment uses the recipe's own doses in each vessel.

These dimensions are illustrative. A 500 mL retail bottle may hold more
than 500 mL at its rim. Check its actual profile before comparing a clip.
The model uses the opening for gas exchange, the space above the liquid
for drying and the wall area for heat transfer. Empty mass is estimated
using the stock flask's glass mass per unit area. Old custom commands
retain their shape, but heat and gas exchange can differ on replay.
The JSON export identifies the geometry in `glassware` and keeps
`calibrated` false. Geometry checks alone cannot validate foam kinetics.

## Enter a measured bottle

Choose **Use a bottle profile** for either design. Enter the height above
the inside floor and the inside diameter at that height, both in whole
millimetres. Include the bottom, each change of slope and the open rim.
For example, the illustrative outline in the editor is

```text
0 55
5 62
145 62
170 22
200 22
```

With a 0.3 mm PET wall this becomes
`flask_p_pet_3_0x55_5x62_145x62_170x22_200x22`. Thickness is stored in
tenths of a millimetre. Use 2–12 increasing heights from zero, a rim at
100–300 mm and bores of 12–100 mm no wider than 94/119 of total height.
The supported thickness is 0.1–3 mm. Each section is a circular frustum.
Its volume in mL is π times the rise in mm times (d₁² + d₁d₂ + d₂²)
divided by 12,000. The sum must be 150–1500 mL. Check this value against
rim capacity. The app preserves the entered bore even if the bottle's
nominal volume differs. Ribs, handles and a recessed floor are approximate.

For these profiles only, the empty shell uses estimated mass from area,
uniform thickness and density. The model uses representative values from
[NETZSCH PET](https://analyzing-testing.netzsch.com/de/polymere-netzsch-com/engineering-thermoplastics/pet-Polyethylenterephthalat/)
and [SCHOTT BOROFLOAT](https://www.schott.com/en-us/products/borofloat/technical-details).

| Material | Density kg/m³ | Specific heat J/(kg K) | Conductivity W/(m K) |
| --- | ---: | ---: | ---: |
| PET | 1370 | 1100 | 0.24 |
| Borosilicate | 2230 | 830 | 1.2 |

Wall conduction acts in series with natural convection. The filled
vessel's energy ledger still counts the contents alone. PET bypasses the
thin-glass shock flag. Deformation and material-specific impact strength
are outside this model. The illustrated wall stroke stays legible at all
thicknesses. For all custom flasks, diffusion above the liquid integrates
the mouth area divided by the local area along the air column. This gives
more resistance per millimetre in a tight neck than in a wide body.
Buoyancy still uses physical depth. The same geometry applies to
evaporation, condensation and the cooling estimate used during waits.

As exterior foam ages, the animation reduces adhesion and spreads more
of the remaining film across the bench. These visual parameters are
illustrative. The puddle shows projected area and cannot be read as a
cumulative overflow volume.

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

## Estimate volume decay

In **Local video**, mark at least six frames in time order during a single
period after gas production has stopped. Confirm that there were no
further additions. Mark overflow **No** only when both surfaces are
visible and the foam is contained. The estimate excludes clips with a
rim-censored surface, unknown overflow or unresolved depth.

The app integrates between the two marks using the actual profile.
It fits log volume against time on the first two thirds of the marks,
rounded down, and predicts the rest. A one-pixel displacement of each
interface must still allow a decline across the training interval.
An increase outside that tolerance in the training data blocks the fit.

### What a one-pixel change can do

The half-life range shows how much the result can change if **each liquid
and foam mark** moves independently by up to one pixel. The rim, base,
camera position, times and bottle dimensions stay fixed. For example, nine
synthetic marks for a six-second decay gave 5.99 s, with a range of
5.81–6.18 s. The interval describes the sensitivity to marker placement.
It has no statistical confidence level and omits camera and geometry errors.

For each fit frame the app converts the two extreme gaps to volumes using
the profile. Moving the earlier volumes up and the later volumes down gives
the steepest fitted decline. Reversing those choices gives the shallowest.
Earlier and later are relative to the mean time of the fit frames. When the
shallowest slope can reach zero, the marks do not set a finite upper limit
on the half-life. Try measuring over a longer interval with clearer marks.

The JSON export gives `decayEstimate.markerRange` with `pixelsPerSurface`,
`minSeconds` and `maxSeconds`. A null maximum means there is no finite
upper bound. The export also contains per-frame volume limits, predictions
and root mean square error in mL. The held-out frames affect the prediction
error alone. A different recording is needed to test generalisation.
The simulation parameters stay unchanged.

## Evidence still needed

The application tests use synthetic curves with known differences. To
calibrate, collect independent repeated runs at multiple bores and neck
lengths, preserve the unmodified recordings and document reuse rights.
Separate fitting and held-out comparisons before estimating parameters.
Repeat with a different supported foaming mixture. Report uncertainty,
excluded observations and failed comparisons as well as successes.
Follow the [experiment audit protocol](EXPERIMENT-PROTOCOL.md) before
promoting any result to a benchmark.

### Published air-foam curves

In the vessel inspector, choose **Calibration curves → Air foam · height decay**.
The nine selectable samples use the initial height and measured time to
half height in [Emami et al. (2022), Table 5](https://doi.org/10.1021/acsomega.2c00314).
The screening measurements used a cylindrical column at 25 °C. CMC means
critical micelle concentration. The dash for sample 3 denotes a blank salt
entry. Samples 8 and 9 report the same listed inputs but half-times of 25
and 20 minutes respectively. Both remain selectable.

For each sample the model sets k = ln(2)/t½ and h(t) = h₀ exp(−kt).
The slider stops at t½. The two endpoints constrain the curve by
construction. They cannot establish its accuracy between those times.
The reported heights describe air foams. Applying these constants to
oxygen production, peroxide mixtures, vessel overflow or a tapered
column would require matching data. The local-video fit above continues
to estimate volume decay independently.

## Testing foam predictions

Open **Calibration curves → Test foam predictions**. Select a sample to
inspect the measurements and see how omitting that sample changes the
overall ranking. The first three readings determine both fits. Neither
fit sees the final two readings until scoring.

The [European Patent Office publication EP 4 082 524 A1, page 18,
§§0149–0150](https://data.epo.org/publication-server/rest/v1.0/publication-dates/20221102/patents/EP4082524NWA1/document.pdf#page=18)
reports 14 suspensions, each shaken for 45 seconds in a graduated tube.
The app retains all 70 reported thicknesses, including 11 zeroes. This
is a patent applicant's dataset without replicate errors. It tests short
forecasts after agitation. It cannot determine oxygen production or
drainage coefficients in peroxide foam.

Both regressions use ordinary least squares against elapsed time. The
exponential fit uses log height. The linear fit uses height directly
and stops at zero. A fit requires a net decline and a negative slope.
The exponential also requires positive training heights. Each unavailable
fit uses the last training value, including in the aggregate. This affects
exponential forecasts for samples 1, 2, 6, 9 and 10. The baseline always
repeats the last value.

| Model | RMSE over 28 predictions | RMSE without sample 11 |
| --- | ---: | ---: |
| Exponential | 1.966 mm | 0.560 mm |
| Linear | 1.578 mm | 0.859 mm |
| Last reading | 3.396 mm | 1.019 mm |

Sample 11 fell from 15 mm at minute 3 to 5 mm at minute 5 and 1 mm at
minute 10. Both fits missed that change. Removing it reverses the ranking,
so the app shows both models and keeps the original half-life estimate.

For local recordings, the same comparison uses glass-corrected **volume**
and elapsed video seconds. The final third (rounded up) remains reserved.
The JSON export keeps the original exponential fields and adds
`linearMl` and `persistenceMl` for each held-out frame plus
`linearRmseMl` and `persistenceRmseMl` for the whole interval.

## Oxygen production and bubble survival

Open **Calibration curves → Oxygen from peroxide**. The source is
[Experiment 37.6](https://hwcchem.pages.dev/class/F570.pdf), a teaching
worksheet. It lists cumulative oxygen at 12 times for each MnO₂ mass.
It supplies neither raw replicates nor temperature, peroxide concentration,
foam observations or vessel dimensions. Treat the values as worksheet
data. They do not establish an intrinsic rate constant or a catalyst law.

Fit V(t) = A(1 − exp(−kt)) to the first eight volumes separately for each
series. For each trial k, solve for A by least squares with A at least the
largest training volume. Search over log k. The final four volumes never
set the plateau or rate. The origin V(0) = 0 is an assumption.

| MnO₂ | Apparent k (s⁻¹) | Fitted A (mL) | 150–240 s RMSE (mL) | Repeat 120 s reading (mL RMSE) |
| --- | ---: | ---: | ---: | ---: |
| 50 mg | 0.01009 | 15.40 | 0.536 | 2.739 |
| 100 mg | 0.02088 | 15.74 | 0.460 | 0.000 |

The 100 mg series already reads 15 mL at 120 s. Its flat tail is a
useful counterexample to always preferring the fitted curve.

### Separate foam scenario

The bubble calculation replays the **reported** volume increments at
uniform rates within each interval. For capture fraction c, oxygen gain
ΔV and x = ln(2) Δt / half-life, the gas still trapped is

    B_new = B_old exp(−x) + c ΔV (1 − exp(−x)) / x

The second term includes losses during production. Uniformly subdividing
an interval leaves its endpoint unchanged. Cumulative escaped oxygen
equals V − B. Initial settings use the saturated dish soap surrogate
(85% capture, 180 s half-life, 90% gas by volume). These are scenario
assumptions. Adjusting them leaves the oxygen observations and fit intact.

When a known vessel contains liquid, the inspector adds B / 0.90 above
that fixed liquid volume and converts both levels through its glass profile.
It clips the head at the rim and reports instantaneous excess separately.
This snapshot assumes a fixed interface, with no accumulated spill or
liquid depletion. It does not modify the reaction, bench foam or forecasts.
