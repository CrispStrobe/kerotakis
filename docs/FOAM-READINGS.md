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
For example, the 16 and 32 mm openings with 35 mm necks and 50 mm
shoulders give slightly different gas temperatures in the peroxide starter.
Compare each spill with liquid plus foam minus capacity. To compare the
same burst at a common temperature, scale the foam volume by 298.15 K
divided by the temperature at production, before subtracting headroom.
This single-burst comparison does not apply to a sequence of releases
at different temperatures.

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

The selected glass profile converts volume to height. The inspector
replays the measurements without modifying the bench or its forecasts.

## Continuous production and replay

The bench now distinguishes a timed production report from a release
without a production rate. For a wait or stir it integrates the timed
portion over the interval using the survival equation above. It books
unmatched gas at the end. A zero-duration addition is a pulse. A matching
vent report is still counted only once. The result is independent of
step subdivision for a uniform source at fixed conditions. A reaction
whose rate changes during a long wait can still differ from many shorter
kinetic steps. The engine converts newly formed open-vessel gas at the
current Kelvin temperature relative to 298.15 K. The reaction model
already handles temperature where it has rate data. Existing bubbles
and controlled or sealed headspaces retain their established convention.

In a mixture of fermentable sugars, the sucrose report covers only the
products of sucrose. Glucose, fructose and maltose contribute their own
gas reports. A stir that produces gas uses the reaction source alone.

For a gas-free stir in a wet surfactant solution, trapped air enters as
the head drains. With trapped volume G, ceiling C (12 mL at full dose)
and drainage rate k, the lesson model uses
`dG/dt = max(C − G, 0) / (5 s) − kG`. A larger head left by a reaction
drains freely until it reaches C. At fixed conditions one minute of
stirring gives the same final head as sixty one-second stirs. The ceiling
and filling time are illustrative. A wait adds no mechanical air.

The inspector uses a separate **scenario clock**. Replay starts on demand
and advances at 20 simulated seconds per real second. Dragging time works
even with reduced motion. Choose **Start 99% full** to see how the same
gas increment moves through different necks. The diagram shows an
illustration of the liquid surface, cells, rim, wall film and deposit.
The bath starts at the selected liquid fill, or half capacity if unavailable.

### Where the liquid goes

Track gas equivalents at an assumed 25 °C so that expansion cannot create
oxygen. The sum of uncaptured, collapsed, internal and exterior bubble gas
is the reported cumulative volume. In each one-second replay interval,
newly captured gas borrows liquid from the bath according to the initial
gas fraction. Film survival uses the sum of the drainage and collapse rate
constants. Released liquid inside the glass returns to the bath. Liquid
outside goes to the deposit. Bath, inner films, wall liquid and deposit
sum to the initial liquid volume. Cumulative drainage is a flow counter,
excluded from that sum.

The dimensionless resistance index adds the positive excess of (R/r)⁴
over one above the widest station, weighted by section height, where
R is the radius of a cylinder with equal height and capacity. The integral
is evaluated analytically on each frustum. The square root of the index
scales an illustrative one-second outlet time, limited to 0.25–60 s.
Only excess can cross the rim. The main bench renderer uses the same
index to damp the crest while preserving the engine's spill volume. Cell
merging and wall adhesion follow the same drained fraction. The replay's
liquid compartments do not edit the vessel's chemical inventory.

### Evidence and transfer checks

- **A** requires independent experimental validation. None of these foam
  scenarios has that grade.
- **B** marks fits to published readings. The displayed rate range is the
  minimum and maximum after successive deletion of one early point.
  It is a sensitivity diagnostic, not a confidence interval.
- **C** marks a physical relation with estimated inputs, here ideal
  expansion at fixed pressure with a 25 °C reference. Changing gas
  temperature leaves the recorded release curve unchanged.
- **D** marks illustrative assumptions, including the 90 s drainage
  half-life, neck delay, cell sizes and deposits.

For each target dose, fit the other dose alone through 120 seconds.
Keep its fitted amplitude and compare an unchanged rate with a rate
proportional to dose. Score all 12 target readings in mL.

| Target | Rate deletion range (s⁻¹, own series) | Proportional RMSE | Unchanged RMSE |
| --- | ---: | ---: | ---: |
| 50 mg | 0.00902–0.01113 | 0.388 | 3.306 |
| 100 mg | 0.01928–0.02301 | 0.502 | 3.301 |

Both doses are from the same worksheet. A separate experiment with
reported foam height and gas production is still needed for grade A.

### Lesson regression review, 2026-12-29

The first ARCH-001 run at `c84658c` differed from the previous snapshot
in exactly one line of `elephant-toothpaste.lab`. Keep the old transcript
at `1f1db9b` as the comparison. The former room-temperature pulse gave
1.029 L foam and 0.830 L excess at 5.5 cm. The new timed calculation gives
1.069 L and 0.870 L at the same rim height. The chemistry, gas amount,
temperature readings and lesson script are unchanged.

Independent arithmetic from the rounded transcript gives
0.044546 × 24.465 × 0.85 / 0.90 = 1.02927 L before corrections.
The settled open gas temperature is 315.65 K. Multiplying by
315.65 / 298.15 and by (1 − exp(−x)) / x for x = ln(2) × 10 / 180
gives 1.06897 L. This calculation checks implementation consistency.
It is not a measured yield or a new experimental forecast.
