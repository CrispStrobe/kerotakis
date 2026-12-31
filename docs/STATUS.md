# Kerotakis current state — 2026-12-31

## Copper concentration cell (2026-12-31)

[Temperature checks](copper-pair-temperature-20261231.md) show that
stronger copper sulfate association lowers the voltage at fixed
temperature. The two vessels in c16 end at different temperatures.
The test leaves the classroom result and production constants unchanged.

## Salt curves and sulfate activity (2026-12-31)

The [independent mixture check](isopiestic-sulfates-20261231.md) found
that WATEQ4F underestimated water activity in all seven solutions.
Published binary parameters reduced the error at 25 °C. Individual
ion activities and the temperature response remain unverified.

[PR #1103](https://github.com/CrispStrobe/kerotakis/pull/1103) added `--curve-c` to `kero coverage phases`.
The [sulfate checks](sulfate-activity-20261231.md) explain why a native
phase constant can give a different answer from the measured bench
limit. All 217 classroom checks matched, with 131 of 145 cases passing.
The [next measurements](../PLAN.md) target concentrated solutions and
zinc sulfide speciation.

## Mineral equilibrium checks (2026-12-31)

The [native comparisons](mineral-equilibria-20261231.md) found that
changing the zinc solid alone missed the reserved NaOH dose. Crystalline
copper hydroxide increased the error in ammonia. A forced SIT comparison
traced opposite sphalerite saturation signs to dissolved complex coverage.
The experiments leave the last full replay at 131 of 145 cases. The
[open plan](../PLAN.md) calls for matched measurements before model changes.

## Borrowed equilibria and buffer temperature (2026-12-30)

[PR #1102](https://github.com/CrispStrobe/kerotakis/pull/1102) checked all 83 imported definitions against their
donors at three temperatures. The [buffer comparison](scientific-dashboard.md#carbonate-buffer-temperature-series)
passed the teaching tolerance with a consistent positive bias.
The replay preserved all 217 checks, including the 14 remaining case
failures. See [validation and limits](scientific-dashboard.md#borrowed-equilibria).

## Database selection and heat accounting (2026-12-30)

[PR #1101](https://github.com/CrispStrobe/kerotakis/pull/1101) added
`kero coverage phases 'Zn(OH)2'` and corrected destination ranking and
inline database parsing. [Controlled replays](scientific-dashboard.md#phase-selection-and-controlled-replays)
accounted for the split-dose energy difference, isolated the temperature
effect in the copper cell and checked the sulfate mixtures across doses.
All 217 original checks matched. The remaining 14 misses need independent
evidence or additional physics. See [open work](../PLAN.md).

## Measurement and phase checks (2026-12-30)

[The endpoint replay](scientific-dashboard.md#endpoint-and-phase-checks-on-30-december-2026)
retained every original check and passed eight separate endpoint controls.
Splitting the heat preserved the original four endpoints. In sulfate-free
solutions the model overpredicts dissolved zinc and underpredicts copper.

## Classroom replay (2026-12-30)

The [review of fifteen misses](scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
separates energy limits, measurement choices and uncertain rates.
The original score moves from 130 to 131 of 145, with both d15 checks
now met. Seven of eight separate probes pass. The model still approximates
the solid residue. Dry permanganate now distinguishes the decomposition threshold from the
thermal peak and includes estimated reaction heat. The bench explains
why the simulated match left crystalline sugar intact. Use
`grade --explain` on a saved run to compare individual dissolved species,
temperature samples, wall heat and reaction extents with the original grades.

## Independent foam comparisons (2026-12-30)

The [oracle dashboard](FOAM-ORACLES.md) separates oxygen kinetics,
detergent transfer and numerical benchmarks. Two of four held-out yield
predictions fall within the reported bands. Five approximate peroxide foam
heights have no matching forecast. No production coefficients changed.

## Timed gas release and foam (2026-12-29)

The bench integrates timed gas capture during waits and stirring.
Mixed-sugar fermentation reports each sugar’s products once. During a
gas-free stir, mechanical air capture and drainage run together. The
[foam inspector](FOAM-READINGS.md#continuous-production-and-replay)
tracks film liquid, drainage, overflow and deposits separately. It scores
predictions across the two worksheet doses. Foam transport parameters
remain illustrative pending independent measurements.

## Peroxide oxygen curves (2026-12-29)

[The inspector](FOAM-READINGS.md#oxygen-production-and-bubble-survival)
separates reported oxygen production from hypothetical bubble capture.
The first-order curve improves on persistence at 50 mg MnO₂. At 100 mg
the last training reading already predicts the entire tail exactly.

## Foam prediction checks (2026-12-29)

[The inspector and video analysis](FOAM-READINGS.md#testing-foam-predictions)
compare linear and exponential decay against the last measured value.
One of the 14 published samples reverses the overall model ranking when
omitted. Both models remain available for inspection.

## Published reference models (2026-12-29)

The inspector now fits [metal rates](scientific-dashboard.md#calibration-curves-in-the-inspector)
and [air-foam heights](FOAM-READINGS.md#published-air-foam-curves) from
published measurements. It shows the calibration range, source and model
limits. The engine defaults and frozen classroom predictions are unchanged.

## Decomposition energy (2026-12-29)

The [salt decomposition balance](scientific-dashboard.md#sealed-decomposition-energy)
now distinguishes rigid vessels from movable gas boundaries. All 756
simulated cases conserve energy within 1 µJ. This checks the calculation.
Reaction timing and physical calibration remain separate questions.

## Ignition trial (2026-12-29)

A failed spark that would have vaporised material now restores the
pre-step checkpoint unless the pressure model committed a rupture. This discards the whole provisional
step, including any coupled chemistry on that path. Dry decomposition
warnings are checked again at the restored temperature. See the
[control cases](scientific-dashboard.md#failed-ignition-controls).

## Heat accounting (2026-12-29)

The inspector and classroom reports now show the wall and contents shares
for loaded crucibles as well as calibrated vessels. This changes reporting
only. A modelled wall capacity remains an estimate until independently measured.

## Current checkpoint

Use this section for project status, the [agenda](improvement-agenda-20261014.md)
for priorities and the [handoff](next-agent-handoff.md) for validation.
Dated sections preserve findings on their original revisions. In particular,
the November catalog totals describe different snapshots of the same 468
experiments. They cannot be combined or used to infer current qualification.
The [December integration record](#the-101-app-and-the-open-branches-taken-in-2026-12-24)
covers the 1.0.1 app and the work from #882 and #883.

- [Cooling in steps](scientific-dashboard.md#cooling-in-steps) now brings
  calcium chloride solutions through the ice and crystal transitions
  without cycling at 28 kJ. The energy comparison includes the remaining
  solution and hydrate crystals. The published eutectic discrepancy and
  the original sugar-solution miss remain open.
- When several hydrates of one salt dissolve together, the drier crystals
  now draw from one shared saturation limit. With 100 g of water at 20 °C,
  0.07 mol of dry magnesium sulfate, 0.08 mol of monohydrate and 0.50 mol
  of hexahydrate, the old calculation admitted 3.026 mol/kg. The
  [solubility test](../crates/kerotakis-core/src/solubility.rs) counts the
  water released by both hydrates and checks the tabulated 2.88 mol/kg.
  This checks the allocation of material before phase equilibration.
- On #1078 the classroom replay matched 130 of 145 original cases and
  seven of eight separate probes. The change from 131 after #1067 is n30.
  With the pressure threshold from #1070, 20 kJ decomposes about 45% of
  the chalk in the crucible. The original case still requires at least 90%.
- [Thermal gas accounting](scientific-dashboard.md#thermal-gas-accounting)
  uses one owner per oxygen parcel. Collection respects the remaining
  volume. [Independent metal comparisons](scientific-dashboard.md#independent-metal-mass-loss)
  reveal timing discrepancies. The reaction parameters remain unchanged.
- [Metal surface kinetics](scientific-dashboard.md#metal-particle-size-and-reaction-rates)
  now retain explicitly ground diameters at and below 100 µm, including
  after partial dissolution. No empirical rate parameters changed.
- [Reaction and solution balances](scientific-dashboard.md#reaction-and-solution-balances)
  explain seven classroom misses using the same responses. All seven internal
  checks pass. The REST API admits
  empty-vessel wall calibration with the engine's units and numeric range.
- [Concentrated solutions](scientific-dashboard.md#concentrated-solutions-near-boiling)
  can use a longer bounded iteration budget to meet the same convergence
  criteria after the macOS sodium sulfide failure.
- [Vessel heat capacity](scientific-dashboard.md#vessel-heat-capacity) can be
  set on an empty vessel in the inspector or by script. Cooling now reports
  sensible energy after phase changes. Original scripts keep their former
  thermal assumptions.
- [Phase inventories and rate coverage](scientific-dashboard.md#phase-inventories-and-rate-coverage)
  correct d22 and n42 under the original criteria. The model now reports
  where it extrapolates rates. Physical calibration remains open.
- [Interval sampling](scientific-dashboard.md#interval-sampling) advances
  the whole bench through undoable waits. In the four controls, switching
  from ten to thirty intervals changed yields by less than 0.02% and the
  e18 temperature by less than 0.00005 °C. All four original misses remain.
- The inspector now tracks temperature by command and reports mean rates
  during individual waits. The [timing controls](scientific-dashboard.md#wait-consistency)
  compare long and split waits with the same initial conditions. Open aqueous
  vessels now use the drying model to estimate the temperature for kinetics
  even when the liquid starts more than two degrees from room temperature.
- [Bottle profiles](FOAM-READINGS.md#enter-a-measured-bottle) use measured
  internal diameters, a uniform PET or glass wall and a tapered diffusion
  path. Nine synthetic marks for a six-second decay gave
  5.99 s. [Moving the two surfaces by one pixel](FOAM-READINGS.md#what-a-one-pixel-change-can-do)
  allows 5.81–6.18 s. The app shows and exports that range.
  Independent video validation remains open. The estimate changes no
  simulation coefficients.
- The [classroom replay](scientific-dashboard.md#classroom-replay-on-2026-12-28)
  on #1059 reproduced 129 of 145. Seven of eight separate probes passed.
  The dashboard links the results and shows sampled temperatures by command.
- [Version 1.0.3](https://github.com/CrispStrobe/kerotakis/releases/tag/v1.0.3)
  shipped with macOS and iOS build 13. It combines wet-salt
  heating, staged hydrates, moisture uptake and the liquid and glassware
  changes since 1.0.2. The [delivery check](../PACKAGING.md#check-a-published-release)
  compares the release, Pages and Vercel and reports both Apple uploads.
  The [live offline check](../PACKAGING.md#verify-the-live-bench-offline)
  tests whether each deployed bench can reopen and execute a command
  with its network connections closed.
- On `117d1e227` and the first combined heating and humidity build
  `9156bc8b5`, the same **129 of 145** original classroom cases passed.
  The [eight follow-ups](scientific-dashboard.md#investigate-a-classroom-miss)
  examine dose, solution species and cell activity separately. The original
  classroom target remains open.
- [Dry copper hydroxide](constants-checked-20261223.md#dry-copperii-hydroxide-2026-12-28)
  now uses a measured transition and heat of dehydration. The dry reaction
  can stop partway through if the powder has too little heat.
- In the lab report, compare a prediction with pinned observations or a
  saved study. The explanation and comparison survive saving, printing and
  Markdown export. A missing measurement and a run that exhausted its doses
  have separate labels.
- [Calcium chloride monohydrate](constants-checked-20261223.md#the-last-water-of-calcium-chloride-2026-12-28)
  now uses a crystal density of 2.32 g/mL. At 12 mbar the two calculated
  drying temperatures are 64.9 and 115.5 °C. The published heating ramp
  gave 81 and 110 °C. Cooling can visit a phase the bench lacks.
- [v1.0.2](https://github.com/CrispStrobe/kerotakis/tree/v1.0.2) tags
  `336bffbb5` from [#1050](https://github.com/CrispStrobe/kerotakis/pull/1050).
  The checkpoint sets macOS and iOS build 12. It includes staged
  dehydration and evaporation from open vessels. Surface losses are reported
  separately from boiling and vapour carried by bubbles. The rate calculation
  estimates near-room water cooling before the final surface loss is booked.
  Competition between slow reactions and evaporation is still approximate.
- After the tag, [classroom runs](scientific-dashboard.md#reproduce) record
  the runner checkout, binary, lock and corpus. Resuming a local run keeps
  the original observations, including failures. Regrading the checkpoint
  still gives 129 of 145. The other 16 remain open.
- For measurements in a constant-temperature bath, `kero fit --isothermal`
  holds the observed vessel at its post-setup temperature during each wait.
  Evaporation still removes material. Without this option the lesson’s thermal
  conditions apply. The fit report records which mode was used.
- [Heating a wet salt](#heating-makes-nothing-colder-2026-12-27) now produces fewer
  temperature reversals. In a sweep over 115 salts, 50 had a step that ended colder than it began,
  by up to 225 K. Now 15 do, four of them by more than 10 K.
- [Crystal drying](../PLAN.md) now distinguishes the last two waters of
  strontium chloride. Low hydrates still have large uncertainty. The measured
  pressures for the earlier steps do not validate the final step.
- The bench now follows vessel IDs when recording elapsed time. Removing an
  earlier vessel preserves the surviving vessel’s gas observation. A real wait
  without further evolution still clears it. Rollback and observers share one
  pre-step snapshot.
- Studies can overlay up to three saved trials with the same sweep variable.
  Notebook exports include the engine and pack versions when reported. Open
  the solver chain for the basis, data and limits of a result.
- The [evidence dashboard](scientific-dashboard.md) reports melt errors,
  classroom outcomes, audit verdicts and conservation separately. The three
  historical melt misses and the [zinc gas yield](#classroom-sweep-2026-12-06)
  remain open. No original forecast or qualification has changed.
- [PLAN](../PLAN.md) tracks active glassware work. The
  [delivery policy](PR-WORKFLOW.md) governs new branches and merges.
  No deployment or release is implied by these source notes.

## Dated findings

## Thin spirit and vapour pressures (2026-12-27)

- **A little alcohol or acetone in much water** gives off as much vapour as was
  measured. It was up to three times too volatile in the cold. An open beaker with
  0.01 mol of ethanol in 100 mL keeps most of it for a day.
- **Pure liquids** follow measured vapour pressures, 32 of them by a whole curve.
  Octane had been 1.6 times and butanoic acid over 5 times too volatile at 20 °C.
  The few without a measurement take a rule that is 6 % off in the mean.
- **The separating funnel and the column** share alcohols and acetone out between
  water and an alkane by the same measurements. A hundredth of the ethanol goes
  into as much hexane, where it was nearly 4 %. 1-Propanol can be extracted too.
- **Two liquids poured together** warm, cool and shrink as measured for 49 pairs
  of them. Equal volumes of acetone and water warm by 9 °C, chloroform and acetone by 16.
  For other pairs the bench says that it has no measurement. Formic, acetic, propanoic
  and butanoic acid warm or cool the water they are poured into as measured.
- Not yet: benzene takes up none of these liquids, because the group table lacks
  its pairs with them.

## Melted crystals with a second salt (2026-12-26)

- **A second salt no longer stops the melting.** 100 g of sodium acetate
  trihydrate with 4 g of table salt melt at 57 °C, a little below the pure
  crystal. They used to reach 214 °C as crystals, and part of the heat was lost.
- The state is the same however the heat is dosed and whichever salt goes in
  first, and heat that went in comes out again.
- **Bischofite (magnesium chloride with six waters) melts** too, at 117 °C.
- **How good it is:** of eight mixtures whose melting was measured, five begin to
  melt within 3 K of it. Three of the eight were looked at while the model was
  made; of the five compared afterwards three hold. The other three, all of two
  nitrates, are 4 to 25 K off. They stand in the tests as known gaps.
- **Two metals in one melt act on each other** (`mixed_melt.rs`): one that water
  holds loosely takes the place of water around one that it holds tightly. The
  strength of it comes from the two salts by themselves. Against 127 measured
  solubilities of two salts in one water the logarithm of the product is 1.16 off
  on average, and was 1.69. Still far off: thin barium nitrate, potassium with
  calcium nitrate, sodium with copper nitrate.

## Crystals at their transition (2026-12-26)

- **Lithium chloride monohydrate** is on the shelf. Dry lithium chloride in little
  water takes it up below 98 °C.
- **A crystal in its own strong solution becomes the drier solid** where it would melt:
  lithium chloride at 98 °C. The
  temperature rests there until all of it has turned, and again on the way down.
- Alone, without water, lithium chloride monohydrate is still heated as a crystal
  until it dries at 155 °C.
- **Eight salts lose their water in steps** in their strong solution. Iron(II) sulfate
  goes from seven waters to four at 56.6 °C and to one at 64 °C, zinc sulfate from seven
  to six at 39 °C and to one at 70 °C, manganese sulfate from five to one at 27 °C. The
  chlorides of strontium (61.3 °C), manganese (58.1 °C), cobalt (56 °C) and iron (65 °C)
  end at two waters, cobalt sulfate at six (40.7 °C). Cooled, they go back the same way.
- **Epsom salt** goes to six waters at 48.2 °C and to one at 68 °C, nickel sulfate from
  seven to six at 31.5 °C. Near 100 °C a kilogram of water now holds the 5.9 mol of
  magnesium sulfate that were measured. It held over 7 mol before.
- Without liquid water they give their water off in steps as well (2026-12-27). Copper
  sulfate goes from five waters to three at 101 °C, to one at 107 °C and is dry at 200 °C.
  Epsom salt goes to six at 93 °C, to one at 108 °C and is dry at 265 °C. The temperatures
  are worked out. For twelve pairs of crystals the vapour pressures behind them are within
  6 °C of measured ones. Where the last one or two waters leave they can be 50 °C off.
- **Cobalt and nickel sulfate** stop at one water: cobalt sulfate at 100 °C, dry at 201 °C;
  nickel sulfate at four waters from 94 °C, at one from 119 °C, dry at 243 °C.
- **Nickel chloride** goes from six waters to four at 35.2 °C and to two at 72 °C in its
  strong solution.
- Crystals heated in a dry crucible no longer dissolve in the water that is part of them.
- A few drops on white copper sulfate boil off in part, and the rest makes crystals with one
  and three waters. Dry salt no longer lies beside them.

## Heating makes nothing colder (2026-12-27)

- Each of the 115 salts was heated in 3 mL of water, 0.05 mol at a time, in 24 steps of 2 kJ.
  In 50 of them a step ended more than half a degree below its beginning. Caustic
  potash fell from 218 °C to -7 °C, ammonium carbonate from 25 °C to -104 °C.
- Steam now leaves the crystals the heat that they take up. What the last
  water leaves behind dries or melts in the same step. Solids under water do
  not melt before the water has boiled.
- Ammonia that leaves with carbon dioxide cools the solution as it goes, and a
  cooler solution gives off less.
- A strong solution that no model covers boils by the share of its water
  among all particles. It used to stay at 102.9 °C at any strength. Real
  salts of this kind boil hotter still.
- Above its last reading, the solubility of a salt without its hydrates stays
  level. This is a rule, not a measurement.
- Calcium chloride has its crystals with four, two and one water. The one with
  two gives off steam of one atmosphere at 172 °C, from pressures measured
  over it. Its solubility now goes to 260 °C.
- Barium hydroxide has its crystals with three and one water.
- A drier crystal that goes back to a wetter one now goes back whole. Under 0.2 % of it used to stay for good.
- A second look within one step no longer wipes the record of which solvers gave the first answer.
- Nickel and cobalt nitrate go to their crystals with three waters at 54.5 and
  55 °C (2026-12-28). A melt in its own water now knows every crystal of its salt.
- Heated further, the nitrates of magnesium, calcium, strontium, barium, zinc,
  nickel and cobalt leave their oxides.
- Iron(III), aluminium and chromium(III) nitrate melt, boil down and give off
  nitric acid at 150 °C, from the crystal as from a solution, and leave their
  oxides. The basic salts on the way are not shown, nor the acid that leaves
  earlier. Bismuth nitrate with crystal water does not fall apart yet.
- Copper nitrate melts, boils down, leaves its green basic nitrate at 170 °C, and
  that turns to black oxide under brown fumes at 215 °C. The dry salt, which water
  never gives, does not come of it any more. The basic nitrate is on the shelf and
  dissolves in acid.
- Ice no longer lies in a hot solution that is too strong for the freezing model.
- Sodium and potassium nitrite leave their oxides, with nitrogen and oxygen, from 750 and
  800 °C. Nitrate and nitrite standing side by side below that is not shown.
- A mixed solution boils like the ions in it that were measured, once these hold a
  third of the charge or more. Potassium bicarbonate boiled down stays solved.
- Heated dry, 31 more solids melt and freeze with their measured heat: silver nitrate and
  the silver halides, zinc and iron(III) chloride, the iodides of potassium, sodium
  and lead, sodium sulfate, ammonium nitrate, benzoic acid, phenol, menthol,
  2-naphthol and others. 65 with a known melting point still wait for that heat.
- Lead iodide melts at 412 °C; air drives violet iodine out of the melt, not out of the
  crystals. How fast that goes is not known here.
- Magnesium sulfate falls apart at 1077 °C and stays there while it does.
- Dry baking soda stands at 80 °C while it gives off steam and carbon dioxide.
- Over a flame a solid gives off its gas at the pressure of the room and at one temperature:
  chalk 885 °C, slaked lime 517 °C, magnesium carbonate 304 °C, magnesium hydroxide 276 °C.
  These are equilibrium temperatures; real magnesium carbonate is slower and wants more.
  In a vessel held at a temperature the air still carries the gas off, so it goes earlier.
- Ammonium chloride sublimes at 337.8 °C for 176 kJ/mol and hartshorn leaves for 215 kJ/mol; both
  used to go for nothing. The heat of hartshorn leaves out its heat of solution, which is unknown.
- Hydrates of oxalates, acetates, the alums and iron(III) phosphate dry to salts of their own.
  Calcium oxalate loses water, CO and CO₂ at 219, 455 and 885 °C; potassium and manganese(II)
  oxalate and the aluminium sulfates come apart as well. Dry ammonium oxalate, zinc, copper and
  lead acetate have no reviewed products, which the bench says. The densities of most of these
  salts are estimates or cell volumes. Values:
  [constants](constants-checked-20261223.md#dry-forms-of-hydrates-2026-12-28).
- A large cooling dose is taken in full while something condenses, sets or freezes.
- Chromium(VI) oxide leaves green chromium(III) oxide and oxygen from 250 °C.
- Phenol under water melts at 40.9 °C over as much heat as that takes, and freezes there
  again. What freezes no longer warms past its melting point on the way.
- Soda and Glauber salt boil dry without a solver failure. What melts or boils in a bath
  leaves the vessel at the temperature of the bath.
- 12 of now 117 salts still go back, all by 11 K or less.
  Four of these dry a little below the boiling point of their own solution.

## More hydrates dry (2026-12-26)

- Iron(II) chloride, strontium hydroxide, potassium carbonate, sodium sulfide
  and manganese sulfate give off their crystal water at 116 to 198 °C. They used
  to be heated to hundreds of degrees as hydrates.
- The temperatures follow from the heat of drying and the entropy that crystal
  water gains in other hydrates. They were not compared with measurements.

## Glassware and foam (2026-12-26)

**2026-12-27.** The [foam comparison](FOAM-READINGS.md) accepts local
video as well as CSV. Mark the inside rim and base once, then the two
surfaces per frame. Visible overflow can be timed without estimating
its volume. The chart preserves same-time interventions and each series
brackets overflow on its own clock. Tests use synthetic footage.

The pouring animation now computes the last-drop angle from the
source wall profile. At the old 118° limit, 1,797 of 56,916 custom
shapes could still hold more than 0.01 mL. The widest shoulders need
up to 136.38°. The hand also aims the stream using its acceleration,
width and sideways drift through the receiving neck. The engine's
accepted quantities and the chemistry clock stay unchanged.

On an empty bench choose **Compare both flasks** under **Try one**, then
**Elephant toothpaste**. Each flask gets the same portions before the shared
clock advances. Both hold 250 mL to the rim. Their estimated inside diameters
at the mouth are 18 mm and 36 mm. The narrower neck takes less foam to fill
its last centimetre and gives the higher, narrower crest at equal flow.

**Design a flask** and **Compare two designs** let you set the inside
diameter (12–42 mm), straight neck (10–45 mm) and vertical shoulder
length (10–60 mm) separately. Choose a rim capacity and inside height
of 250 mL / 125 mm, 500 mL / 200 mm or 750 mL / 250 mm. The body
diameter adjusts to hold the chosen volume. The original command
`new flask_18_30_45` keeps the 250 mL size. For the taller bottles
use `new flask_18_30_45_500_200` or `new flask_18_30_45_750_250`.
See [comparing bottles](FOAM-READINGS.md#compare-bottles) for model limits.
The engine validates the same bounds on replay. A wider mouth can
change the visible height and discharge without changing the dose.

- The engine and the bench read [one set of profiles](../web/glassware.json).
  Each pair of adjacent diameters bounds a circular frustum. The volume under
  each surface sets its level, including the liquid beneath a second layer.
  The low beaker holds 330 mL to the rim. The foam height in the journal
  measures the standing head inside the glass. Overflow measures the excess
  present at that instant and never counts overfilled liquid as extra foam.
- Stirring reports one final head after drainage. A covered vessel retains
  its foam. Open vessels feed only newly arrived excess into the moving crest,
  which spreads down the walls. The SVG view also follows the mouth and shoulders.
- A second burst uses only the increase in overflow during its own step.
  Its rate survives replay and the end of the bubble animation. Drainage and
  restored scenes keep their standing foam without launching a fresh crest.
  If the automatic clock sees drainage before a crest reaches the rim,
  the loss reduces the remaining burst without resetting its clock. Replay
  still shows both flasks from the last dose together. The journal compares
  the amount before and after the step so a shrinking head above the rim
  reads as settling foam.
- A pour can carry the supported wet head to the receiving glass. Exterior
  runoff stays out of the stream. The moving head uses the volume between
  two gravity-level surfaces. Bubbles accelerate with the falling liquid.
  Spills still remove the proportional fraction. Emptying, filtering or
  breaking the vessel clears the old head. The existing chemical inventory
  accounts for the liquid in the films. For a poured fraction `f`, the
  wall retains `0.20 × f × (1 − f)` of the mobile head, and up to 75% of
  the released trapped gas survives. These are illustrative estimates.
- Window reflections follow each section of glass. Two images of a rear
  light strip follow a thin-wall ray calculation with a water reference
  index. SVG and Canvas use the same vertices. The wet clip moves with
  the liquid. Bubble rims show a faint interference colour as the head
  drains. The assumed film thickness and reference index are visual
  approximations, independent of the engine's colour readings.
- Stirring marks follow the remaining depth and local width of the glass.
  Dye and cloudiness obscure the submerged arcs while surface glints remain
  visible. At a rounded floor, strokes fade out as space runs out.
- Boiling bubbles follow the bore from the floor through the shoulders.
  During a pour, the moving outline determines how high to lift the glass,
  when to tip it and how far the stream falls into the receiver.
- A contracting shoulder and long, narrow neck can admit air in pulses.
  The source, falling stream and impact share the same discharge curve.
  The timing uses the temperature-dependent water viscosity reference and
  the liquid's surface tension when available. Missing properties use the
  animation's reference pace. The pulse envelope and playback duration
  are illustrative. No animated delay advances the chemistry clock.
- With two or more foaming vessels the bench compares the estimated mouth
  diameter, the height of foam inside each glass and the current excess
  outside. A well-spaced pair fits on a phone. After the starter's first
  drainage tick the two flasks show 10.5 cm and 9.2 cm of standing foam,
  with the same 886.2 mL outside each.
- **Foam over time** records up to 1,000 distinct vessel-clock readings
  during this run. Compare an aligned recording and export the commands,
  samples and signed residuals as JSON. See [recording format and
  limits](FOAM-READINGS.md). No independent calibration is claimed.
- The rising head uses the volume of each section between the liquid and
  the final foam level. The live solver converts that volume to bubble
  area. The SVG view reveals the same front by height, so bubbles keep
  their shape as the head crosses a shoulder. The ratio of internal to
  excess volume sets arrival at the rim. Equal headroom and production
  give the same timing in both starter flasks. Playback bounds keep a
  sudden fill visible. Individual bubbles still need time to pack and
  escape. The animation clock and crest are illustrative.
- The live view keeps one pre-dose snapshot per vessel, including the
  previous spill, bubble velocities and random generator state. Replaying
  a second dose restores that motion. A late first paint uses the recorded
  height and previous excess to reconstruct the head. Emptying a vessel
  clears its baseline.
- Outside the glass both views use the same wall clearance, including
  sloped shoulders and rounded feet. In the live view only nearby films
  cling to glass. Foam spreads on impact and settles again when a stand
  moves. The SVG streams use up their share of the drawn spill along
  each wall before any remainder pools on the bench. A small fixed
  imbalance keeps their edges distinct. Even the first trickle below
  one fiftieth of capacity contributes to the drawing.
- Gas bubbles and suspended particles follow the local width of the
  vessel and the moving sediment bed. A lid or a standing head suppresses
  surface splashes. The SVG paths for fizz, fermentation and absorption
  use the same wet region as the live view.
- A phase transfer in an open vessel sends wisps through the mouth.
  Both views carry warm wisps upward and route cold mist over the lip and
  down the outside wall. The existing temperature cutoff is a visual
  approximation. These paths do not model gas density or air currents.
  Frost and dew follow the glass profile.
- Slow frames can reduce detail and paint frequency. The bubble clock
  keeps taking fixed steps within a time budget and recovers detail as
  load falls. Very slow devices can still lag behind the screen clock.
- In a tipped glass, the level and the angle that brings liquid to the
  lip come from the volume below a horizontal plane through the same
  circular sections used for upright filling. A narrow mouth slows the
  pour. Falling liquid accelerates and narrows. The receiver gains the
  released volume only as it reaches the moving surface, even if a frame
  is skipped. The impact drives ripples, spray and mixing. Switching to
  reduced motion during a pour puts down the glass immediately.
- Standing foam ages with experiment time. Touching bubbles can merge
  while preserving their combined drawn area. A fresh dose keeps the
  previous trail on the glass and grows the existing puddle in the SVG
  view. Bubble sizes and the pace of a hand pour remain illustrative.
- The bench accepts commands once its restored history and first scene
  agree. Notes taken during startup wait to save alongside that history.
  An early command could previously replace a saved snapshot, leaving
  a filled flask in the journal and an empty one on the bench.
- The estimated flow divided by the opening area controls a bounded animation.
  Gas trapping and decay still come from the mixture. The drawings do not
  predict a physical jet height, a pressure or a safe working volume.

## Replaying aqueous results offline (2026-12-26)

If Chromium reports a network error while streaming a WebAssembly file
into offline storage, the installer retries with a complete buffer and
checks the module before storing it. The offline browser test shuts down
the server and verifies the engine's length and validity after reopening
the bench. An empty shell alone cannot pass that check.

The desktop engine and WebAssembly now use the same portable math for
cold brines and for converting each solver reading of log water activity
back to activity. This keeps the full temperature and liquid mass in a
partially frozen solution. The bubble boundary uses 12 decimal places for the derived
log pressure, so tiny differences in vapour pressure and logarithms do not
give the same gas dose different solver inputs. Replay still requires an
exact match to the input that the native solver ran.

## Crystals that melt in their own water (2026-12-25)

- **A heat pack works from beginning to end.** Sodium acetate trihydrate melts
  at 57.9 °C in its own water, stays liquid when it cools, and goes back to
  57.5 °C when a seed crystal is dropped in. Standing in the room it keeps that
  warmth while it sets.
- The same holds for nine salts: thiosulfate, disodium phosphate, calcium
  chloride, and the nitrates of calcium, magnesium, zinc, nickel and cobalt.
  They used to stay solid with a note that melting is not modelled.
- **One rule**: such a melt is a very strong solution, so how much is crystal
  follows from the solubility and how warm it is from the heats of solution and
  dilution. Melting and setting close to 0.01 g and a degree.
- **Heats of dilution for eleven more salts** (copper sulfate and nitrate, nickel
  chloride, manganese sulfate, strontium chloride and nitrate, zinc nitrate,
  soda, potash, potassium acetate and thiocyanate), and then nine: copper
  chloride, ammonium sulfate and acetate, zinc acetate, lead and manganese
  nitrate, then the iron chlorides and nickel sulfate. 30 g of copper chloride
  in 100 mL reach 44 °C and no longer 50; iron(III) chloride gives 131 kJ/mol
  as measured, where it gave 147.
- **Solutions that cool as they stand set their crystals.** Seven salts
  (potassium and sodium nitrate, potassium bromide, iodide and permanganate,
  silver and lead nitrate) did so only when cooled by hand: hot saturated
  saltpetre left overnight stayed at 9.6 mol/kg where 3.7 is its limit. Their
  curves now serve the one rule all other salts follow, and `cool` follows it
  too: a strong citric acid solution chilled by one large dose used to pass its
  crystals and stand liquid at −39 °C; it comes to −10 °C with half of it out.
- A step of heating or cooling is told by its first and last temperature, no
  longer by one the vessel never had ("25 °C → 257 °C" for a melt at 58 °C).
- **Potassium alum, iron(III) chloride and nitrate, and barium hydroxide** melt
  too, at 93, 37, 47 and 78 °C. They used to get up to 450 °C hot as crystals.
- The heat adds up however it is dosed. Baryta melt cooled in fifteen steps used
  to end 22 °C warmer than in one, and one of the steps warmed it. Any salt that
  takes up heat as it crystallises used to do so for nothing.
- **Trisodium phosphate and ammonium alum** melt as well (2026-12-26), at 76 and
  94 °C. Alums stay whole beside other dry salts; potassium alum with sodium
  nitrate used to fall apart at room temperature and cool to −25 °C.
- Rochelle salt, chrome alum and some more still say that their melting is not
  modelled. A melt with a second salt in it goes to the aqueous engine as before.
  No pH is given for a melt. Values: `docs/constants-checked-20261223.md`.

## Solutions in the cold (2026-12-25)

- **Every common salt has its own lowest temperature.** 71 salts and molecules
  stop where ice and crystals were measured to come out together (salt −21.1 °C,
  calcium chloride −51.0 °C, potassium nitrate −2.8 °C), and freeze solid below.
  Eight of the points are worked out for sparing salts, all above −1 °C.
- **Spirits, antifreeze, acids, lyes, ammonia, sugar and peroxide** begin to
  freeze where that was measured. Vinegar and 3 % peroxide used to freeze at 0 °C.
- **Freezing and thawing give back what they took**: mass exactly, temperature
  within 0.02 °C for all but three of 54 solutions. Crystal water is no longer
  counted twice on thawing, and the heat of mixing is settled in the same step.
- **Phenol, naphthol, vanillin, paracetamol and aniline** dissolve in lye or acid
  by their own constants; twelve more solutes have a measured share between water
  and an organic liquid.
- **Mixtures of sodium, potassium, calcium and magnesium chlorides and sulfates**
  settle by one model of cold brines (`cold_brine.rs`): table salt with potassium
  chloride stops at −23.1 °C (measured −22.9).
- **Table salt crystallises with two waters below 0.17 °C** (measured 0.1), and those
  crystals fall apart into dry salt and brine when it gets warmer.
- Mixtures with other ions, and salts without a measurement, keep the general end
  of the model at −21.1 °C, which is named.
- Values, sources, stand-in crystals and limits:
  `docs/constants-checked-20261223.md`.

## Two liquids in one beaker, and the end of dissolving (2026-12-25)

- **Layers**: any of 32 liquids that do not mix with water makes a layer of its
  own, where only hexane did. Three measured facts decide: how much of it water
  takes up, how much water it takes up, and how much ethanol makes one liquid
  of both. The denser one lies below, so chloroform, dichloromethane and
  bromine come out of the stopcock first, and aniline sinks in water and floats
  on brine. Little ether dissolves; more of it makes a layer.
- **Solutes between them** go by measured coefficients: iodine (violet below)
  and caffeine into chloroform, acetic acid into ether, and what the group
  model can spell into the other alkanes, cyclohexane and benzene. Where
  nothing is on file the beaker says so and counts it as dissolved in water.
- Two layers becoming one is an event of its own (`layers_united`).
- **Boiling together**: two or more volatile liquids in an open vessel boil at
  one temperature, below that of either where they do not mix (toluene and water
  at 84 °C), and it climbs as the more volatile one leaves. Checked against
  eleven of Lecat's mixtures with water that the model had not seen: 0.8 K off
  on average, 2.2 K at worst.
- Hartshorn in hot water dissolves and loses its gases from the solution. Only
  dry it goes straight to gas.
- **An end to dissolving** for 14 more salts, and for all bulk reagents at other
  temperatures than 20 °C, carried there by their heat of dissolving.
- Values, sources and limits: `docs/constants-checked-20261223.md`.

## The 1.0.1 app and the open branches taken in (2026-12-24)

- The app of the 1.0.1 release is merged: campus, periodic table, journal,
  saved sessions and titration studies. So are the open requests it depended
  on (#969 to #973, #882, #883): a voltmeter with a positive and a negative
  lead, a finite dose of gas beside the clock, prepared kitchen objects, and
  the benchmark of potassium chloride in strong hydrochloric acid.
- **Shares** are read as a fraction or a percentage wherever a script takes one.
- **Reference electrodes**: a metal beside its own sparingly soluble salt reads
  as the electrode it is. Silver on silver chloride gives 0.288 V at 0.1 mol/kg
  potassium chloride and 0.235 V at 1; lead on lead sulfate likewise.
- **Crucibles**: thermal equilibrium counts the porcelain, so the heat already
  in it pays for a decomposition with the powder. Magnesium hydroxide and
  limestone now go to the end on the heat a burner gives them. A match still
  reports the flame's temperature.
- **Metal against metal oxide**: magnesium, aluminium, zinc and iron take the
  oxygen from the oxides of copper, lead and iron where the formation energies
  allow it, as in thermite. Lit, the charge gives its own heat to the crucible.
  Metal won from its oxide is no longer burnt back in the same step.
- **Basic copper carbonate** comes from the equilibrium solver whenever copper
  meets carbonate that was put in the water, in either order.
- **Bromine on double bonds** is one reaction-family record for every alkene
  whose dibromide has a name here. It claims no heat and no bromohydrin share.
- **Common ion**: the solubility model meets the Bureau of Mines measurements
  of potassium chloride in 0 to 5.5 mol/kg hydrochloric acid within 5%, without
  having seen them (`bulk_solubility.rs`).
- The acceptance corpus runs on a local binary:
  `python3 tools/acceptance_corpus.py local --binary B --out DIR`. 128 of its
  145 cases held on 2026-12-24, 129 a day later, 131 on 2026-12-27 and 130 since
  chalk waits for the pressure of the room: 20 kJ warm the crucible of n30 to
  885 °C and pay for 45% of its limestone. Its expectations are unchanged; some that fail give less heat
  than a real crucible needs, and others mark open gaps.

## Simulated foam, gas and flame on the bench (2026-12-23)

GUI-134 ([ROADMAP-GUI](../ROADMAP-GUI.md)) adds a WebGL2 layer over each vessel:
foam that climbs, overflows and slumps, bubble trains, steam, falling solid,
flame. It reads the engine quantities the SVG already read and changes no
chemistry. The SVG remains the fallback. Open: frame rate on a real iPad, and a
run against the live aqueous engine; the authoring container had neither.

GUI-137 does the same for pouring, adding, stirring and mixing: the glass is
carried and tipped, colour spreads between the engine's two colours, and the
still picture takes over where the motion stops.

GUI-138 ran all of it against the live aqueous engine and fixed what that
showed: precipitates cloud in their own colour, reactions wait for the stream,
and pours take turns.

GUI-139 played the shipped lessons on it. The engine now names a cloud by the
powder in it (yellow lead iodide, not white), starch-iodine stays blue-black,
and reaction heat no longer tints the liquid. Open: frame rate on a real iPad.

GUI-140 gives the empty bench four one-tap starters and a "What next?" that
tries additions on a copy of the vessel and offers those that visibly react.
The shelf has its groups back, everyday bottles first, and the result card
stays about the last pour while the clock runs.

## Strong solutions, mixed liquids and melts (2026-12-23)

General models from measured tables; every number and its source is in
[constants-checked-20261223](constants-checked-20261223.md).

- **Strong electrolytes** (`electrolyte.rs`): boiling points, heats of dilution,
  heat capacities (62 rows) and densities (58 rows) of salts, acids and
  alkalis, mixed by charge. Sugar syrup boils where it was measured. The vessel holds the heat of its solution and
  settles it whenever the strength changes, so no route invents or loses heat.
- **Solubility** (`solubility.rs`): curves from 0 to 100 °C for 67 salts. What
  goes beyond them crystallises in one place, whatever the salt. A curve runs on past
  its last reading for a solution that boils above 100 °C. A hydrate comes out only
  below its melting point and holds the solution there while its heat is given off; a
  dry salt under its own solution turns into it. Sodium acetate stays dissolved
  until a crystal drops in, so the hand warmer lesson clicks and turns warm.
- **Heats checked against each other**: a database heat of solution more than
  20 kJ/mol away from the NBS formation heats gives way to them. Four solids did;
  manganese chloride used to freeze its glass. A salt whose ions have no name for
  its electrons (persulfate, manganate) stays undissolved instead of leaving charge.
- **Strong salts without a base** drop no hydroxide: past an ionic strength of 2
  the activity equation of most metal ions no longer holds, and nickel nitrate
  alone used to read pH 0.9.
- **Liquids** (`volumetrics.rs`): expansion with heat, and volume and heat of
  mixing for measured pairs. A millilitre holds what it does at its own
  temperature. Distillate arrives mixed and does not warm its flask.
- **Phenols and aniline** (2026-12-25): phenol, 2-naphthol, vanillin and paracetamol dissolve up to their measured
  limit, dissolve whole in lye and come back with acid; aniline does the reverse and comes back as a liquid. They have
  a pH and a heat of neutralisation. Beside benzene, toluene, chloroform or ether the uncharged acid goes over, alone
  and in pairs, in one equilibrium with its ions: soda keeps benzoic acid in the water and leaves phenol in the
  benzene. Constants, sources and limits: `docs/constants-checked-20261223.md`.
- **Distillation** (2026-12-25) uses the same mixtures model as boiling
  (`co_boiling.rs`): a column stops where vapour and liquid are alike, and steam
  carries over a liquid that does not mix with water, toluene at 84.8 °C. A
  component may be used up during a cut.
- **Melts** (`melts.rs`): molten salts lower one another's melting point; heats of
  fusion for 19 salts. Molten salts, sulfur and eight metals have the density of
  their melt, so a melt takes more room than its solid.
- **Lye, lime and buffers**: strong caustic alkalis have a pH; slaked lime is less
  soluble hot; carbonate buffers read their certified pH.
- **Chlorates and iodate by their measured solubility** (2026-12-24): with ions of their own (#1010, #1011), potassium
  and sodium chlorate and potassium iodate dissolve and crystallise by the curve of the International Critical Tables, vol. IV (1928). The
  held-out case `potassium-chlorate-crystallises` holds. Every registered salt now has a role in solution.
- **Closed-carbon law, version 2** (2026-12-24): the fleet's independent check of baking soda in water still asked for
  the ion pair that puts the NBS carbonate buffer at pH 9.87. It now has the pair of the current `phreeqc.dat`;
  version 1 stays with its evidence ([audit](../audits/carbonate-pair-revision-20261224/README.md)).
  Sugar as a conductivity control now allows for the cold of its dissolving
  ([audit](../audits/sugar-conductivity-as-cooled-20261224/README.md)).
- **Browser and desktop answer alike** (2026-12-24): all 522 held-out scripts were run through the wasm bench with
  the wasm PHREEQC and through `kero`. 515 told the same story at first, 520 now. The browser had no `sit.dat` and
  took another database for it, ran corrosion before the aqueous solver, and missed the melting of ice before a flame.
  The two left lie far outside the databases' range (15 mol/kg zinc chloride, 50 % lye) and differ in late digits.
  `tools/test-browser-parity.mjs` keeps eight scripts of it in the hosted wasm job.
- **Minerals in strong solutions**: carbonates and hydroxides `pitzer.dat` does not
  list keep the constant of a sister database, so barium carbonate stays solid.
- **Volume of a solution**: what is dissolved takes room. The bench's litres used
  to be those of the water alone, so 10 mL of 37 % hydrochloric acid stood as
  7.5 mL and every mol/L of a strong solution was too high. Gases still dissolve
  into the water's own volume.
- **Bottles**: a bottle of any solution whose strength can be weighed is on the
  shelf (`copper sulfate 100mL 1M`), measured, or refused with the most that
  dissolves.
- **Molecules dissolve along measured curves** (sugars, urea, malic, oxalic and
  citric acid, lactose, iodine), the rest of the shelf up to its one measured
  figure, and what chills the water stops where the cold solution
  is full: 100 g of urea in 100 mL of water leaves a third undissolved near 0 °C.
- **Heat of dissolving** for three plant acids, sugars, boric acid, borax and
  nine more organic solids. Citric acid with baking soda now turns cold.
- **Borax** dissolves as boric acid and borate (pH 9.2), is held to its curve, and
  comes back as crystals with ten waters.
- **Quicklime with little water** slakes to a hot dry powder; it used to fail.
- **Past the equations**: from 59 mol of particles per kilogram of water the
  engine has no answer. A salt with a measured solubility dissolves there all the
  same; pH, activities and heat are withheld with the reason.
- **Boiling drives out gases** (`steam.rs`): steam and the hotplate carry off
  ammonia, carbon dioxide, sulfur dioxide and hydrogen sulfide by Henry's and
  Rayleigh's laws, and the solution remakes them as they go. Baking soda boils down to
  washing soda.
- **Acids boil off with their water** (`acid_vapour.rs`): hydrochloric, nitric and
  acetic acid from measured vapours. Strong hydrochloric acid fumes first and weak
  acid loses water first, and both end at the 20 % that boils unchanged at 108.6 °C;
  nitric acid ends at 68 %. Ammonia water boils well below 100 °C.
- **Brine boils to saturation and no further**: at 108.7 °C the salt falls out while
  the water goes. After a boil the chemistry is asked again, so the pH is that of
  what is left, and hard water leaves its lime.
- **Benzoic, salicylic and phthalic acid, their salts, and glycine** have their own pH
  and buffers. A strong acid drops the crystals out of a benzoate solution, lye takes them
  back, and hydrogen phthalate reads pH 4.0 as the standard does.
- **Vitamin C and aspirin** are acids with a pH; both used to dissolve without one.
  Tartaric acid and vitamin C leave what the water cannot hold.
- **Silicate** dissolves to a strong alkali, and acid throws it out as silica gel.
  Lye takes the gel back and leaves sand alone. Metasilicate used to lie in water unchanged.
- **`minteq.v4.dat` runs on its own activity equation**, Davies. PHREEQC read the ion size
  of zero in 1152 of its lines as a limiting law with no end, and in strong acid and lye
  the highly charged complexes won. Silver phosphate with hydrochloric acid now gives
  silver chloride, lye takes the last proton of phosphate, and salt drives benzoic acid out.
- **Acid dissolves a sparingly soluble base whole**: what it uses up makes room for more.
- **Hydrogen fluoride** is told from fluoride; a sodium fluoride solution reads pH 8.2.
- **Strong cobalt chloride solutions** have their solids and gases: the carbonate fizzes in
  acid, lye drops the hydroxide. Sulfide there no longer turns into polysulfide by itself.
- **A solid one database lacks** borrows its constant from a sister database whenever both
  know its ions, on all three databases. Nickel carbonate no longer dissolves
  as a pair with a misprinted constant.
- **Heats of solution** for 22 more salts, and a bound no salt may exceed.
- **Oxalic acid** has one owner of its solubility, the database's crystal with a
  constant fitted to the measured curve; two used to pull against each other.
- **Sulfide in water** is hydrosulfide. The shipped databases counted polysulfides
  as if solid sulfur were always there, and called it sulfide ion beside free acid.
- **Drying**: a solution boiled dry leaves the solids its ions belong to: lye its
  hydroxide, a bicarbonate with lye its carbonate, borax one borax.
- **Dissolving**: crystals bring their own water into the solution from the first
  step, and the hydroxides of the alkali metals dissolve as their salts do.
- **Metals take the noblest ion**, also from a salt that lies undissolved: zinc in
  silver nitrate with copper sulfate takes the silver out of the silver sulfate first.
- **Iron(II) beside ammonium** can stand in air. The part that had rusted used to be
  solved with electrons from nowhere, and the balance check stopped every such solution.
- **Colour**: dilute copper(II) from a measured spectrum. Nickel solutions are green, they
  were colourless; cobalt chloride stays red until the acid is strong, then turns blue.

Open: no curve was found for
tripotassium phosphate, aluminium, iron(III) and chromium nitrates, chromium
chloride, copper acetate or iron(III) sulfate. Lead(II) hydroxide lies in acid and lye unchanged, because
the pure solid is not established (IUPAC 2009); what lye throws out of a lead salt is the
oxide. Barium salts in strong lye get no pH, the parameters end at 0.1 mol/kg. Potassium
dichromate in hydrochloric acid stops at what dissolved first. The oxides of manganese(II),
iron(II), cobalt and nickel, lithium fluoride and dolomite stay solid in acid.

## Held-out known gaps closed (2026-12-23)

Of the 31 known gaps left in [`tests/heldout`](../tests/heldout/README.md), 30 now
hold and were promoted; 329 cases hold in all. No expectation or script was
changed. The models that closed them:

- **Aqueous data**: oxalate, sulfite, borate and strontium solids and complexes
  from the shipped databases; malachite dissolves in acid; hydroxo anions
  without an enthalpy get an estimated 40 kJ per hydroxide, the mean of the
  three the databases price, for the equilibrium only (never the heat ledger).
- **Solubility**: van 't Hoff between 20 and 100 °C instead of a straight line;
  a salt's ions already in solution count towards its limit. Borax follows
  a measured table, and past three times saturation a solution crystallises
  without a seed (an editorial bound), so a borax snowflake now forms.
- **Dry heat**: charcoal reduces copper, lead and iron oxides; potassium
  bicarbonate decomposes; bisulfate with a chloride gives off hydrogen chloride.
- **Flames**: a fuel whose vapour is too thin does not light, and compact copper
  only oxidises at its surface.
- **Surfaces and densities**: surface tension of alcohol-water mixtures decides
  whether a needle or a dome of water holds; dissolved ions add their volumes.
- **Organic**: isopropyl, propyl, butyl, pentyl, ethyl propanoate and methyl
  salicylate esters; the haloform test for acetone; egg white in nitric acid
  and isopropanol; oxalate takes iron from tannin ink.

Also fixed: bleach with an ammonium salt made chloramine without a warning, and
a strong base with one freed ammonia without a caution.

A survey of every solid on the shelf (300 g in 100 g of water) then found salts
that dissolved without end and cooled the beaker as they went: potassium bromide
to -94 °C, sodium nitrate to -102 °C. Potassium permanganate, sodium nitrate,
potassium bromide and iodide, silver nitrate and lead nitrate now stop at their
measured solubility (Seidell 1919, public domain) and crystallise on cooling.
Saltpetre no longer counts its own chill twice: 20 g in 100 g of water dissolve
and reach 8 °C, where 5.6 g used to stay behind.

Open: **copper nitrate with excess ammonia** keeps 0.4 mmol of hydroxide that
should dissolve. The mixed hydroxo-ammine complexes are missing and no sourced
constants were found. Very large amounts of a few hydrates (calcium nitrate,
manganese chloride) still cool the water too far, and 100 g of potassium
hydroxide in 100 g of water still heats it past its boiling point.

## Foundation repair after the December audit (2026-12-22)

An audit of #975–#999 found main red since 2026-12-08 and support grades that
overstated what the models predict. Changes:

- **Held-out variants** ([`tests/heldout`](../tests/heldout/README.md)): each case
  varies one thing about chemistry the bench already shows. Known gaps must
  keep failing until a general model closes them.
- **Audit basis** ([EXPERIMENT-PROTOCOL](EXPERIMENT-PROTOCOL.md)): `full` now
  states whether it was `predicted`, `editorial` or `scripted`. The corpus A and
  corpus B counts below carry **no basis yet**: read them as "the script shows the
  expected observation", not as predictions. The author of the engine changes
  also graded them, which the protocol does not allow.
- **Thermal kinetics**: temperature is solved together with the reaction
  extents, replacing fixed substeps and one-hour chunks. A wait reports one
  temperature change instead of one per internal step. The chunks had hidden a
  separate fault: rounding on a reaction with no reagent could cancel a whole
  long wait. That rounding is now cleared before the step is applied.
- **Gas reports** state each gas at its own coefficient, not the extent.
- **Scene golden** is compared to the integrator's tolerance; platforms differ
  by 1e-8 in pressure.
- **Independent regrade** (2026-12-22, by a grader who wrote none of the models;
  full = every expected observation, split by basis):

  | corpus | full | predicted | editorial | scripted | partial | none |
  |---|---|---|---|---|---|---|
  | A (126) | 121 | 65 | 32 | 24 | 5 | 0 |
  | B (265) | 263 | 124 | 111 | 25 | 2 | 0 |
  | C (333) | 185 | | | | 72 | 51 |

  Three full grades in corpus B have no single basis. In corpus C, 17 scripts are
  themselves faulty and 8 cannot be asked of the bench; the last grade before this
  one had 118 full.
- **The grader's variants** are `tests/heldout/independent.toml`: 240 cases when written, of
  which 199 held and 41 were known gaps; 291 cases now, all hold (2026-12-24). They replace impressions of coverage.
- **Salts and minerals**: a salt without a solubility datum follows the ion rules;
  32 sourced solubilities bound the rest between 10 and 35 °C; minerals dissolve at
  published rates; hydrates form only below their melting point.
- **Heats** come from formation enthalpies of the written equation. Two iron
  oxidations have no datum and say so.
- **Electrodes**: an iron anode gives iron(II), in a beaker and in damp paper.
- **Dry reactions** of oxides with hydrogen, carbon monoxide and alcohols follow
  the sign of ΔrG instead of a list of experiments.
- **Acids**: formic, propanoic and butanoic acid speciate. Oxalic, ascorbic,
  gluconic, maltobionic and lactobionic acid have no database species and say
  that their acidity is missing; they used to read pH 7.00.
- **Fast runaways**: undiluted peroxide on a catalyst stopped the clock with a
  solver error. It now runs.
- **Start-up** of an unoptimised build takes 1.4 s of processor time, not 3.3 s.

## Generic dry-residue and long-wait kinetics foundations (2026-12-21)

Two generic engine foundations from the corpus A/corpus B audit waves:

- **Dry-residue chemistry** (`crates/kerotakis-core/src/dryness.rs`):
  exact-formula/charge protonation of neutral aqueous bases feeds the
  existing common-ion salt pairing (e.g. ammonia + acid → ammonium salt);
  fully protonated nonvolatile acid anions deposit their registry solid acid
  (citrate → citric acid); volatile neutral molecular liquids with curated
  vaporisation data and boiling point ≤ 400 K leave through the gas boundary
  instead of staying dissolved in a dry vessel (paper substrates retain the
  applied ink mark for later heating). All rules are formula/charge driven
  with conservation and negative tests in `tests/c1_phase_change.rs`.
- **Chromatography background carriers** (`crates/kerotakis-core/src/bench.rs`):
  analytical acid/base basis species and dissolved-gas carriers such as
  `CO2(aq)` are excluded from the injected sample, so paper/column dye
  chromatograms no longer report carbonate/CO2 background as
  unparameterised sample components. Regression test in
  `tests/chromatograph.rs`.
- **Long-wait kinetic integration** (`crates/kerotakis-core/src/kinetics.rs`):
  superseded on 2026-12-22, see above.

corpus A, corpus B and corpus C fresh replays on the resulting main have been
imported. Superseded by the independent regrade above: corpus A support
audit now reads **122 full / 4 partial** (253 quotes verified): the
remaining partials are organics melting, hydrated
hexacyanoferrate residue and the candle-combustion ownership note. Paper-applied vinegar marks now survive drying in paper state
while bulk volatile acetic acid co-evaporates; indigo carmine
carries a scoped colourant/dye boundary rather than a missing-component
warning.
corpus B is **264 full / 1 partial** (permanganate residue, 1285 quotes verified);
corpus C is **333/333 scripts exit 0** on main `4ccba675`, with residual gap
mechanism waves scheduled from the fresh regrade.

## corpus B kit-audit engine fixes — first generic wave (2026-12-18)

A private clean-room replay of audit set corpus B (265 experiments) was
scripted and graded against the engine. The first generic wave closed 18
original gap ids and added 7 narrower new gaps after regrading, bringing the
audit to 325 MATCH of 552 expectations (149 UNSUPPORTED, 77 ENGINE_DISCREPANCY,
1 SCRIPT_DISCREPANCY; 166 distinct gap ids remain open for future waves):

- **Paper and indicator readouts:** filter/writing paper strips now report
  litmus-paper acid/base colours and anthocyanin-paper hues, dry anthocyanin
  test paper is shown after soaking/evaporating, paper-towel iron(II)/iron(III)
  hydroxide cells report green/brown spots, and metal imprints require
  dissolved ions rather than the untouched metal contact.
- **Indicator optics:** litmus and the red-cabbage anthocyanin ladder render
  graded weak-acid/neutral/alkaline bands (red-violet, violet, pale violet,
  green, yellow-green) instead of collapsing to red/black; pure neutral litmus
  reads blue.
- **Apparatus corrections:** a gas jar of ordinary room air no longer reports
  collected carbon dioxide from its trace CO2; candle-jar suction requires real
  water, not melted paraffin, and only mentions the coin area when a coin is
  present; water vapour in a sealed headspace reports wall condensation.
- **Shelf materials and extraction:** cut apples release malic/citric acid into
  damp contact; apple recipes carry malic acid plus citric acid; baking powder
  carries a reviewed citric-acid surrogate; wood ash carries a bounded Fe2O3
  content; red cabbage carries an anthocyanin fraction; fruit syrup, egg shell
  and colored flower petals recipes are installed; hand soap and laundry
  detergent carry surface-tension-reducer roles.
- **Curated chemistry:** heating NaCl + NaHSO4 releases HCl gas; hot
  Fe2O3 + NaHSO4 extracts ferric sulfate; H2O2 oxidises Fe(OH)2 to Fe(OH)3;
  hot CuO + NH4Cl gives CuCl2 + NH3 + H2O.

The private clean-room audit validates 265 records, all scripts exit 0, and
1100 evidence quotes verify against fresh logs on the current binary. Remaining
corpus B gaps are tracked by stable IDs in the private `notes/GAP-LIST.md`; the
largest clusters are spatial/geometry observations, unmodelled reaction
kinetics/corrosion/electrolysis routes and additional missing household
species/recipes. Focused public tests and the lessons golden passed; the full
workspace gate was not rerun for this tranche.

## corpus B T5 shelf, food and biopolymer tranche (2026-12-18, uncommitted)

The T5 scope extends the public shelf and state-driven functional chemistry
without naming experiments or scripts:

- **Shelf recipes and species:** unripe/ripe apple (whole and cut), grape and
  grape juice, white wine with reviewed tartaric-acid acidity from the vendored
  `minteq.v4.dat` tartrate constants, saliva, hartshorn/ammonium carbonate,
  mild and regular peroxide laundry detergents, dry luminol powder and
  alkaline carbonate-luminol mixture, blood/hemoglobin/heme, radish,
  sugar cube, casein curd and whey recipes; added lactose and lactobionic acid
  to the reducing-sugar route.
- **Functional roles and state:** `LiquidColourTrace` for cola dilution,
  `AnthocyaninShelfLife` for alcohol-stabilised red-cabbage indicator,
  `DoughMatrix` for wheat dough/leavening, casein/lactose curd filtration,
  `PeroxidaseSource` for biological luminescence catalysis,
  `DissolvesInWater` for hand soaps, `HardWaterSequestrant` for
  builder-softened hard water, and dry NH4Cl/Ca(OH)2 plus hartshorn thermal
  decomposition with cool-wall water condensation and no salt residue.
- **Observations:** raw/prepared state-driven luminol glow, catalyst revival,
  dry-luminol starry-surface and rinse wording, casein-curd drying and whey
  filtrate, dry-mixture reaction-water conservation, and builder-sequestered
  hardness kept in the ledger without visible chalk haze or soap scum.

Focused Rust tests (core, registry export, data validators, Phreeqc milk/order
contracts) and kero probes for the T5 shelf names pass. The private audit has
not been regraded for this tranche yet.

## corpus B T6 optics, indicators, luminescence and sensory tranche (2026-12-18, uncommitted)

The T6 scope adds state-driven optical and sensory readouts without naming
experiments or scripts, and without importing external numerical data:

- **Indicators and optics:** graded litmus and anthocyanin hue bands
  (weak-acid red-violet/violet transitions, anthocyanin orange band, paper
  pale-violet shimmer), optical-depth clause for added dye, dilute iodine
  yellow/yellowish-brown names, weakened Mn(II) and Fe(III) sulfate bands,
  exact-name matching for solver-native iron(III) citrate whose yellow band
  now colours the liquid, trace-water copper sulfate surface blue, copper
  carbonate-peroxide dark-blue regime with homogeneous catalyst rows, and
  copper-ammine deep blue.
- **Luminescence and senses:** luminol pH gate, dark copper-cloud
  attenuation, stirred residual glow, ferricyanide catalyst revival,
  crystal-trail/region wording and raw-powder catalyst gating; graded SO2
  odour weakening; new explicit bounded `taste` and `feel` verbs with parser,
  catalogue, localized de/fr wording and refusal outside food/drink or
  aqueous alkaline states.
- **State-driven corrections:** brown rust coating, black magnetite,
  Fehling green-to-red sequence, gradual biuret deepening, carbonic-acid
  thermal degassing with bounded pre-boil pH fallback, ethanol pale blue
  flame, permanganate/HCl cold partial reaction versus heated reddish-brown
  completion, charcoal-in-oil/dirty-emulsion wording, candle-soot coating
  and rubbing observation, and sealed trapped air no longer reported as
  effervescence.

Bounded editorial teaching rules and why no measured value is claimed are
recorded in
[corpus-b-t6-editorial-provenance.md](corpus-b-t6-editorial-provenance.md).
Focused Rust tests (including new `corpus_b_t6.rs`), engine locale lint and
provenance lint pass; kero probes confirm the target experiments exit 0 and
show the intended reads. Known residual limits: strong-acid litmus at
pH 1.52 stays honestly red rather than faked red-violet; the sooted-copper case shows the
removable soot layer while the ledger still books copper(II) oxide; private
scripts for nine sensory cases do not yet invoke
the new `feel`/`taste` verbs, and some luminol/blood/radish scripts still
use the legacy prepared solution instead of the T5 raw shelf. The private
audit has not been regraded for this tranche yet.

## corpus B T7 paper, chromatography and ink tranche (2026-12-19, uncommitted)

The T7 scope adds state-driven paper/ink/chromatography observables without
naming experiments or scripts, building on the uncommitted T1-T6 work:

- **Paper substrate state:** `Vessel.paper_state` records local reagent/drop
  applications (`PaperSpot`) and actual heat history. Dry litmus and
  anthocyanin strips report the unchanged dry colour with no red/blue/green
  coloration and no heating/charring before water; dryness alone no longer
  triggers organic-ink char; faded strips record separate acid/alkaline drop
  sites as colourless because the pigment is destroyed.
- **Copper-sulfate ink:** wet copper sulfate on writing paper shows a faint
  hidden message, dried copper sulfate is suppressed from visible white solid
  deposits and read as invisible writing developable with ferrocyanide, and
  ammonia develops a clear deep blue copper-ammonia message.
- **Gas-opening paper:** heated vessels move a bounded share of evolved Cl2
  into the MouthGas region; a moistened indicator paper in the opening reports
  the red spot from acidic chlorine vapour then chlorine bleaching.
- **Chromatography and inks:** paper-strip `look` shows visible dye bands,
  tracks and a solvent front; the 4:3 water-ethanol mobile phase uses a
  declared editorial dye-Rf table (changing runner speeds and widening the
  black-ink separation) and excludes mobile-phase/carrier ethanol and water
  from injected peaks; permanent-marker colorants stay at the origin in water
  and separate into colour zones in water-alcohol.
- **Local reaction front:** heated copper(II) hydroxide/basic copper carbonate
  precipitates report a local dark-streak front before bulk black oxide.

Declared editorial rules and why no measured values are claimed are recorded
in [corpus-b-t7-editorial-provenance.md](corpus-b-t7-editorial-provenance.md).
Focused Rust tests including new `corpus_b_t7.rs`, locale coverage/lint and kero
probes pass; the private clean-room audit has not been regraded for this
tranche. Known script-level items: the red-cabbage/vinegar case needs more vinegar than the 9 mL
scripted (probe: 20 mL total gives pH 4.68 orange, 30 mL total gives pH 4.37
red-violet, acetate buffering keeps pH above the engine's strict red band
below 3.0); the paper-strip script still has no separate paper-strip object and reads
the gas-opening paper clause from the heated tube state. Private audit defs
were not edited.

## corpus B T8 provenance, source register and About/licenses attribution (2026-12-19, uncommitted)

The T8 tranche audits T1-T7 and puts the shipped scientific attribution where
both the About dialog and the offline licence bundle show it:

- **T1-T7 provenance audit:** the public
  [corpus B model and data provenance record](corpus-b-t1-t7-provenance.md)
  inventories every new species, recipe, model constant and bounded editorial
  rule, linking the existing T6/T7 records and stating why no measured value is
  claimed. T1-T7 imported no new external numerical/kinetic/spectral dataset:
  T5 uses IUPAC/CIAAW 2021 arithmetic molar masses (existing `ciaaw` row and
  pre-existing open commercial-use question), the vendored USGS `minteq.v4.dat`
  Tartarate constants (existing `usgs-minteq-v4-database` /
  `phreeqc-databases` rows), and the USDA FoodData Central FDC 746782 lactose
  value (existing CC0 recipe citation). T5's `kerotakis/t5-*` species source
  rows now explicitly say project-authored editorial teaching data licensed
  CC BY 4.0; Kerotakis-authored runtime registry source licences were aligned
  from AGPL-3.0-or-later to CC-BY-4.0 with NOTICE/CONTRIBUTING (`aqueous-basis`
  stays CC0-1.0), and the registry export/golden were regenerated.
- **Machine-readable About source manifest:** `provenance/about-sources.toml`
  (17 shipped entries: IPhreeqc/PHREEQC and the four USGS databases, MY-BASIC,
  NASA CEA, diffsol, chematic, USBM IC 9429, Sander 2023 HBr, Goldberg-Parker
  1985 SO2, USCG CHRIS, van Ede & Angst 2024, USDA FoodData Central, Sander
  2015 Henry, MPI-Mainz UV/VIS atlas, Robie & Hemingway USGS Bulletin 2131,
  NBS thermochemical tables, and the Kerotakis-authored CC BY 4.0 editorial
  data row). `tools/third-party-licenses.py` validates required fields,
  permissive licences, URLs and shipped evidence, renders the bilingual
  **Scientific models and data sources / Wissenschaftliche Modelle und
  Datenquellen** section with attribution/version/licence/terms/source/usage/
  changes, and pins the manifest hash in the generated HTML.
- **NOTICE and About dialog:** NOTICE now names the newly surfaced principal
  shipped data sources (Goldberg & Parker 1985, Sander 2015 under CC BY 3.0,
  the MPI-Mainz atlas under CC BY 4.0, USDA FoodData Central CC0 1.0, Robie &
  Hemingway USGS Bulletin 2131 and the public-domain NBS tables) and states
  that bounded editorial constants are project-authored CC BY 4.0 data. The
  About dialog stays verbatim from NOTICE through `NOTICE_SECTIONS`, with the
  generated offline bundle carrying the complete source manifest. Quarantine,
  build-only, oracle-only and avoid/permission-required entries (ChEBI/PubChem/
  USDA quarantine fixtures, IUPAC InChI validation library, SUNDIALS, Han et
  al. 2018 Q345R, NIST Chemistry WebBook SRD 69, CAMEO CRW4 and similar) are
  deliberately excluded and named in the provenance record.
- **Source-naming rationale:** NOTICE remains the authoritative dialogue
  summary and names principal sources only; `provenance/about-sources.toml` is
  the maintained machine-readable record for every shipped scientific model or
  data source and is what the licence bundle renders, so no second hand-kept
  list can drift. `provenance/sources.toml` still governs release-lane bytes,
  and `provenance/upstreams.toml` remains the scientific terms/verdict audit.
- **Verification:** `python3 -m unittest tools/tests/test_about_sources.py`,
  `node tools/about-notice.mjs`, `python3 tools/third-party-licenses.py
  --check`, `bash tools/provenance-lint.sh`, `kero provenance lint`,
  `kerotakis-cli` `licence_consistency`, `kerotakis-registry-export` tests,
  `registry_snapshot`/`corpus_b_t5`, and the web `aboutNotice` vitest pass.
  `kero provenance upstreams` remains reporting-only (137 findings over 678
  strings, including the pre-existing 231 `ciaaw` open-question count).
  Recorded pre-existing blockers not introduced by T1-T7 and not silently
  cleared here: embedded ThermoChimie `sit.dat` (`sit-dat` is
  decision-required with no sources.toml row) and the borrowed-legacy
  `data/thermo/shipped-complex-borrows*.dat` files; both are detailed in
  `docs/corpus-b-t1-t7-provenance.md`. The full clean-room replay was not rerun
  for T8.

## corpus B clean-room closure wave (2026-12-19)

The final generic closure wave closed all remaining corpus B clean-room gaps
without adding experiment-id branches or external datasets:

- **Generic bench verbs:** added parser/catalog/i18n/event support for
  `skim` (remove surface foam), `wipe` (transfer a fraction of an electrode
  deposit to paper or another surface), `dip` (inverted sealed tube drawing
  water from a basin with absorption of soluble HCl/NH3/SO2/H2S gas) and
  `burn_spoon` (sulfur burns in a suspended spoon over the water to SO2 gas).
  German/French catalogues, the codex event matches and locale-lint composer
  coverage include `thermal_chemistry.rs`.
- **Dissolution and thermal state:** recorded classroom dissolution rate/ease
  observations (editorial ease table, Q10 2 per 20 K, 2x mixing factor) now
  give hot/cold, unshaken/mixed and readily/slowly/difficulty `look` wording;
  dead-burned anhydrite above 1273.15 K stays an inert non-setting solid on
  adding water; NaHSO4 shows its sourced 455 K melt without inventing fusion
  enthalpy; sealed carbonate/weak-acid CO2 is staged (75% in a local gas
  region) with a temperature-dependent release clock (tau 40 s, Q10 12 K);
  hot solid/liquid contact records a bounded hissing observable; peroxide
  deepens a trace ferric hexacyanoferrate green; and the neutral/basic
  permanganate–peroxide route now recognises dissolved sulfate/carbonate
  medium ions as well as solid salts.
- **Foam, soap scum and senses:** catalase-rich yeast/peroxide suspensions
  trap oxygen as persistent foam removable with `skim`; visible soap-scum
  aggregation uses a 5 µmol divalent-hardness classroom floor and suppresses
  lather; fresh sealed SO2 headspace gas keeps a sharp odour while vented or
  absorbed gas weakens the waft.
- **Optics, paper and electrochemistry:** litmus bands now resolve
  red/red-violet/violet/reddish-violet/blue with pure water blue, and
  anthocyanin has a pale-violet 4.5–6.5 weak-acid band (orange removed).
  An active pH indicator hue takes priority over a weak trace food colourant
  while the trace tint clause remains. Alkaline carbonate paper cells
  dissolve iron as Fe(II) to green iron(II) hydroxide, peroxide oxidises it
  to brown iron(III) hydroxide, copper deposit wiped onto folded paper shows
  dark spots that turn blue with ammonia, and dense-gas pouring transfers
  only heavy gases while sealing subtracts the dense layer from trapped room
  air.
- **Registry recipe correction:** the installed wood-ash surrogate composition
  is now 20% CaCO3 / 30% SiO2 / 10% KCl / 0.2% Fe2O3 with a 0.398 unresolved
  fraction (previously 50% / 20% / 10% / 0.2% with 0.198 unresolved), leaving
  enough bisulfate acidity after ash neutralisation for its trace hematite to
  dissolve and give the green hexacyanoferrate/deepened peroxide readout.
  `data/registry/registry-source-v1.json` and generated registry fixtures
  were regenerated; no new external data was imported.

The final luminol/luminescence extension closes the last six ids
(`KB2-B17-12`, `KB2-B18-02`, `KB2-B18-17`, `KB2-B18-18`, `KB2-B18-19`,
`KB2-B18-20`): acid-quench history with carbonate revival; fresh-buffer
weak-glow admission at pH 9.0–9.6; raw-luminol dark copper-oxide clouds and
stirred weak glow; catalyst crystal-trail and carbonate drop-impact glow
regions; dynamic copper-wire halo fade/return with latest-peroxide fade
clock; and hypochlorite oxidant flash/cloud handling for raw luminol powder.
All rules are state-driven and editorial, with no new external dataset.
The following final gate pass also restored the per-step dissolution clearing
(recording a dissolution rate only for a non-reactive step so the CuSO4/Mg
addition orders agree), kept sealed trace room-air CO2 inert only alongside a
solute, moved the anthocyanin school plate to yellow at pH >= 12.8, refreshed
affected lesson prose and coverage fixtures, updated the web German/French
vocabulary and effect-visibility accounting, and added source-withdrawal
closure tests for `TransferGas` and `WipeSurface`.

Private clean-room validation: all 265 records exit 0; **552 of 552
expectations MATCH** (**0 open gaps**, 0 UNSUPPORTED, 0 ENGINE_DISCREPANCY),
all 1287 evidence quotes verify against fresh logs, schema validation passes;
264 records full support / 1 partial / 0 none. Final binary:
`kero debug @ 8d403472b415fcde820a4762e253722496954b63 +sha256:cee0a7f6decdd68fe949bbff432630db7417448a0f66ef534ca786340c06019f`.

Support re-audit (2026-12-20): the 50 earlier partial records were reviewed
against the declared support grading rule and rerun with all 265 scripts;
the first review promoted 43, and the generic-foundation pass promoted five
more. Only the permanganate-residue case remains honestly partial [record](corpus-b-partial-support-20261220.md). No external data was
imported; the sealed-boundary thermal disclosure and the generic dry-down,
passivation, iron-optics and solvent-interface mechanisms are recorded there.
Bounded editorial rules are recorded in
[corpus-b-t1-t7-provenance.md](corpus-b-t1-t7-provenance.md),
[corpus-b-t6-editorial-provenance.md](corpus-b-t6-editorial-provenance.md) and
[corpus-b-t7-editorial-provenance.md](corpus-b-t7-editorial-provenance.md).
Full local verification on the 2026-12-19 validation tree: `cargo fmt --check` clean;
the full Rust workspace test run (`cargo test --workspace --no-fail-fast`)
completed with one assertion in the newly added `TransferGas` source-withdrawal
test fixed by making the test ledger count the receiver's dense-gas layer;
the targeted test passes 10/10 on the final head, clippy passes for that test
target, and every other workspace test target passed. Changed-package
clippy/focused suites are green; 129 web Vitest files / 1729 tests green;
locale, lesson-prose, vocabulary, provenance and coverage linters green
(including regenerated chromophore, stocking-phase, organic-solid,
starch/amylase, iodine-observables, transition-point, crystallisation-route,
dissolution-enthalpy and source-withdrawal tables); `kero codex lint` exits 0;
and the private corpus B clean-room replay 265/265 exit 0 with 552/552 MATCH and
0 open gaps. The shared external offload target went offline during the final
run, so the final binary was rebuilt into the worktree-local
`target/debug/kero` and the private audit tools were repointed to that local
binary.

Support re-audit follow-up validation (2026-12-20): all 265 clean-room scripts
were rerun on the new local binary `8d403472 + sha256:cee0a7f6…019f`; after
the generic-foundation pass 263 records grade full and 2 remain partial. The foundation pass added dry-residue volatile-acid/gas and
all-registered-solid closure, iron(II) optical-like-ion rows, a declared
carbonate-electrolyte iron-passivation domain, inert-solid CuO/ethanol
handling, and the sealed-boundary CEA wording fix. No new external data or
license boundary was introduced. Public follow-up checks passed:
`cargo fmt --check`, core library tests (813 passed), CEA and targeted core
integration suites, clippy for changed crates, and
`tools/preflight.sh --light --no-clippy`.

Post-closure clean-room follow-up (2026-12-20): after the corpus A rerun
exposed a reducing-sugar regression, `reducing_sugar.rs` now includes aqueous
Cu(II) complexes and basic copper carbonate solids (malachite/azurite) in the
copper inventory and reduction equations; `appearance.rs` keeps the local deep
Berlin blue zone visible around solid iron alongside a trace-green
ferrocyanide filtrate; `paper.rs` treats the electrochemical paper-cell copper
contact as a dissolved-copper source for the brownish-red hexacyanoferrate
imprint. corpus A rerun: 126/126 exit 0, 254 evidence quotes verified (0 missing).
Final corpus B replay after the PVC/dehydrohalogenation merge uses `kero debug @ c1194c35 + sha256:e82a24df…8410`:
265/265 exit 0, 552/552 MATCH, 1287 quotes verified, 0 gaps, 264 full / 1 partial.
corpus C rerun on the earlier `747762eb` Linux build: 332/333 exit 0 (only the
known `PVC` material gap in one script) and no blind regrade was performed.
The follow-up adds a formula-driven halogenated-polymer dehydrohalogenation
table, PVC repeat-unit species/material recipe and Ca(OH)2 HCl capture; the
corrected corpus C script now exits 0 with 99.3 µmol white AgCl dissolving
in thiosulfate. The routes were generalized further: reducing-sugar copper
stoichiometry now derives from any solid Cu_a C_b H_h O_o basic formula, and
alkaline sugar-bound Cu(OH)2 moves into the dissolved copper/base pool through
a post-aqueous equilibrator (the copper–sugar inventory now matches its clear complex,
not merely hidden appearance); C/H/Cl solid polymers are auto-discovered for
dehydrohalogenation instead of only a PVC row. Final corpus A replay: 126/126 exit
0, 253 verified quotes; corpus B: 265/265 exit 0, 552/552 MATCH, 1287 quotes,
264 full / 1 partial. Full 333-script corpus C regrade remains pending.

## corpus A kit-audit engine fixes (2026-12-16)

A private clean-room replay of audit set corpus A (126 numbered
experiments, English 5th edition) drove a first engine/data tranche for
common school-kit observables. The main changes are:

- **Registry and materials:** added ammonium iron(III) sulfate dodecahydrate
  and stearic acid to the bulk reagent set, added reviewed material recipes
  for effervescent drink powder, effervescent calcium tablets, citrus cleaner,
  wooden sticks and exhaled breath, and gave bar hand soap its declared fatty-soap
  equivalent. `derived` now infers ferric iron from charge balance in ferric
  sulfate/alum formulas and chooses overlapping organic-anion groups by atoms
  consumed (so calcium acetate resolves to Ca²⁺ + 2 acetate).
- **Bounded kitchen/bench observables:** dilute indicator amounts render
  correctly; tea/apple tannin + iron(III) gives black iron-gall ink that
  citrate/lemon lightens; tea tannin and iron(III) coagulate egg white;
  reducing sugars hold Cu(II) in a clear green complex before heating;
  acidified fatty soap precipitates stearic acid and collapses mechanically
  entrained foam; `stir` entrains air into surfactant solutions, hard-water
  scum suppresses foam, charcoal collects in an oil layer, table-salt brine
  uses Na⁺/Cl⁻ partial molar volumes for buoyancy, and appearance reports
  crystal habit, carbonate surface skin, foam and whole-object pieces.
- **Docs for future audits:** added
  [Kero scripting pitfalls](kero-scripting-pitfalls.md) and linked it from
  [EXPERIMENT-PROTOCOL](EXPERIMENT-PROTOCOL.md) so fresh agents check shelf
  aliases, indicator concentration, vessel creation, gas-test semantics,
  titration verbs and existing lessons before recording a capability gap.

Focused checks green: `cargo fmt --check`; clippy on `kerotakis-core`,
`kerotakis-phreeqc` and `kerotakis-registry-export`; the focused core tests
(`corpus_a_observables`, foam, material recipe, protein, buoyancy, i18n,
scene/lessons goldens), data/registry-export tests and the engine/prose/Python
lints. The private audit still tracks remaining device/physics gaps separately.

## corpus A kit-audit engine fixes — second tranche (2026-12-17)

The remaining 25 corpus A gap ids were closed generically rather than with
per-experiment branches:

- **Paper-substrate devices and capillary/chromatography observations**:
  new vessel kinds (`paper_sheet`, `folded_paper`, `perforated_paper`,
  `filter_paper`, `filter_paper_strip`, `writing_paper_strip`, `paper_towel`)
  with bounded spot/ink/char/flow/radial/cell observations and `chromatograph`
  support; `litmus_powder` now carries an explicit conserved lichen residue.
  A small set of reviewed marker-ink surrogates supplies the ink
  comparisons.
- **Generic gas handling and air-pressure apparatus**:
  `collect_gas`, `pour_gas`, `stopper` and `plug` verbs; dense gas layers,
  stopper blow-off reporting, cotton-plugged hydrogen collection, inverted and
  angled tubes, siphon, liquid-column thermometer, gas jar/collection tube,
  candle jar and tea-light apparatus kinds. Open-vessel dense-CO2 splint
  extinction is handled through the same gas boundary.
- **Surface-tension mechanics**: declared surface-tension object roles compare
  `2 gamma L` with object weight, so needle/blade/cargo flotation, surfactant
  sinking, matchstick Marangoni drift, soap-driven matchbox and the overfilled
  pure-water dome are computed from state rather than narration.
- **Generic aqueous/ligand/redox chemistry**: a reviewed malate extension on
  minteq.v4 (malic acid now speciates and computes apple-juice pH); carbonate/
  citrate phase competition suppresses competing basic copper sulfates and
  keeps iron/copper citrate complexes in solution; citrate-catalysed bounded
  air oxidation of Fe/Cu and ferrocyanide developmental Prussian-blue routes;
  CuO/Cu(OH)2 peroxide catalysis and peroxide-conditioned CuO formation;
  litmus/meat protein extraction and biuret, thermal char/soot roles, and
  solver projection tolerance fixes for trace Fe/carbonate readback.
- **Docs and audit**: `kero-scripting-pitfalls.md` now covers device kinds,
  gas-transfer verbs and paper/collection vessel-id semantics. The private
  clean-room audit is 126/126 scripts exit 0, 169/169 expectations MATCH,
  0 open gaps, 253/253 evidence quotes verified, schema validation green.

Focused checks green after formatting: data/registry-export validation, core
lib (808), phreeqc lib (262), focused core integration tests (registry
snapshot, i18n coverage, material recipe, corpus A observables, combustion,
chromatography, surface/surface-spread, foam, lessons/scene goldens), and
phreeqc food/complex-salt/displacement/milk tests. Full workspace gate was
not rerun for this second tranche before commit.
## iPad startup crash (2026-12-04)

Kerotakis 0.1.9 build 9 crashed in `objc_retain` while UIKit connected its scene on an iPad Air
(3rd generation) running iPadOS 26.3.1. The shell moves from Tao 0.35.3 to 0.37.3 via Tauri 2.12,
which includes [Tao's scene configuration lifetime fix](https://github.com/tauri-apps/tao/pull/1245).

## Integration validation for PR #968

The first hosted preflight failed in a crucible corpus test. Its final named
inspection returns a single vessel, so the test now identifies the crucible by
its stable vessel ID. The bicarbonate unit test uses a starting temperature
that leaves the decomposition heat-limited with the porcelain wall included.
The locale gate resolves the production brine-boundary key, and the licence
bundle was regenerated from the integration branch's Tauri lockfile.

The archived kinetics-boundaries run recorded the oxygen that escaped the open
peroxide sample. The analyzer now balances the inventory with the reported
net exchange over the checked interval, counting escaped gas and absorbed gas
with opposite signs. Reanalysis passed all 30 checks on the archived
`18a696b9` run without changing its manifest or raw output. The first report
remains available in the
[hosted run](https://github.com/CrispStrobe/kerotakis/actions/runs/47409008764).

The local CLI now passes both production-path tests. The original nitrate
checks reproduced incomplete conversion with the porcelain wall included.
The full-conversion check exercises a dose that funds the whole reaction.
The original dose remains covered by a partial-conversion check for residue
and gas balance, the thermal onset, and absence of fuel products.
The regenerated LLNL dissolution table adds 25 phases and 10 aqueous
species identified by the current solid registry. Its three source and
ownership checks pass.
Concentrated freezing now retains the ice and brine at the admitted model
boundary across repeated solves and snapshot restore. Warming above the cap
allows melting again. The five partial-freezing tests, both production-path
tests, and the 18 composed-locale checks passed locally.

The native permanganate report now resolves the species distribution from the
electron budget of the existing manganese oxidation-state split. The swept
flask still withholds pe. The seven titration controls passed, including the
one-drop colour endpoint and the swept-flask conservation check.

The lead carbonate reaction now leaves hypothetical pure solid Pb(OH)₂ out
of aqueous phase selection. The database match remains visible in the mineral
crosswalk, and aqueous Pb(OH)₂ remains available for speciation. All 15 registry
solid tests and seven mineral crosswalk checks passed. The original failures
are preserved in the first
[hosted preflight](https://github.com/CrispStrobe/kerotakis/actions/runs/47408976624).
[IUPAC phase review, §7.1](https://doi.org/10.1351/PAC-REP-09-03-05).

### Classroom sweep (2026-12-06)

A fresh local CLI at `ebbae598` met the frozen expectations for 14 of 15
selected corpus cases (`c05,d01,d02,d10,d11,d12,e09,e11,e19,n15,n18,n19,n27,n42,n50`).
The case verdicts retain their typed model-boundary notices. These are checks
against the corpus expectations for the selected cases.

In `e09`, zinc in dilute sulfuric acid evolved 0.1293 mmol H₂ in ten minutes
against the original 0.5000 mmol minimum. The simulated gas identification
was positive. A separate run with ten shorter waits gave 0.1249 mmol, leaving
the quantitative mismatch unresolved. The current rate row uses an extrapolation
from hydrochloric-acid coupon measurements and an assumed particle geometry.
The classroom source supports the qualitative observation. Matching the yield
requires independent rate data for dilute sulfuric acid and defined zinc
geometry. The original forecast and raw output are preserved.
[Rate study](https://doi.org/10.15406/japlr.2023.12.00424).
[Classroom reference](https://www.ncert.nic.in/textbook/pdf/jesc102.pdf#page=3).

The CLI binary SHA-256 was
`310b19ce084116ca40dea2206862c3ff4a644a2d332e82652dddb937a2a4c8c8`.
The generated Cargo lock SHA-256 was
`3dbebedbd9375efe888248ef4ac30c538434e05543c2b8bc455887a4485960f2`.

## Concentrated HCl benchmark (2026-12-07)

The [KCl solubility benchmark](concentrated-hcl-coverage.md) interpolates public-domain
saturation data for HCl, KCl and water. Two sources place the reported
bench case below KCl saturation. Independent checks show about 2.5% mean
absolute relative error at lower acid concentration and systematic
underprediction against the high-acid 25 °C series. An apparent-product fit
performs worse than interpolation on the held-out and external data.
The engine's existing activity-range refusal remains in force.

## Release v0.1.7 (2026-11-23)

- GitHub release [v0.1.7](https://github.com/CrispStrobe/kerotakis/releases/tag/v0.1.7) published (latest): AppImage, deb, universal dmg, x64 setup.exe, msi (tag `0f4ebc1b`), plus signed Android `Kerotakis_0.1.7_universal.apk` / `.aab` built from main `52de0b69` (version 0.1.7). APK (v2) and AAB certificate SHA-256 `55940a57…d345` = `ANDROID_RELEASE_CERT_SHA256`, checked in the workflow and independently.
- Android pipeline fixes: #902 Python 3.12 + lint follows `tauri android/ios build`; #903 release signingConfig + certificate verification step; #904 one pinned NDK + cache key; #905 Gradle script fix.
- Production `/api/health` revision `0f4ebc1b` (= tag). GitHub Pages deployed from `0f4ebc1b`.
- TestFlight: iOS build 7 / macOS build 6 (0.1.7) VALID, assigned to Internal Testers and Public Beta; external beta review WAITING_FOR_REVIEW for both.

## Production and qualification

> Archived November 2026 notes. See the [current checkpoint](#current-checkpoint) before choosing work.

**2026-11-21:** `main` is at `5e0d5897` (integration PR #897, folding #890, #893 and #894):
- hydrogen sulfide now fizzes from the sulfide fast endpoint, as one `GasEvolved hydrogen_sulfide`
  event, with a `not-modeled.sulfide-fast-endpoint` note in EN/DE/FR (#890);
- typed formulas such as CH4, C3H8 and C4H10 resolve to registry species, while engine-internal
  names stay exact so hydrocarbon combustion networks keep working (#893);
- carbonate and hydroxide solids such as MgCO3 and Mg(OH)2 now decompose on heating; MgCO3 has a
  sourced NASA Cp record and regenerated goldens (#894).

The full local gate passed once on the final head; see [PR-WORKFLOW.md](PR-WORKFLOW.md) for the
local-gate merge policy that replaced waiting on hosted CI queues. Not yet deployed to production.
v0.1.6 (macOS build 5, iOS build 6) is on TestFlight for internal testers and is waiting for
public-beta review.

**Round 7 / v0.1.6 (2026-11-20):** app 0.1.6 (macOS build 5, iOS build 6) from
`integrate/round7-20261119`. Zero-time repeats of an addition now read the same native solvent
diagnostics to solver precision (1e-8 relative, was 1e-4; see
[zero-time-determinism-20261119.md](zero-time-determinism-20261119.md)). Hosted validation (Kaggle `dh`)
passed lints, clippy, curiosity, codex and all named original runs; tr-006 keeps its known
finite-feed refusal.

Production is `731931f090e3bc41059d0aef98ae64ca0223138b`. The [working catalog](https://github.com/CrispStrobe/kerotakis/blob/audit/systematic-chemistry-20261002/audits/working-experiments-20261114-reviewed-an006.json)
has **418 entries and 418 distinct catalog IDs**, representing **414 unique originals out of the fixed
468**; **54 remain**. Four entries are from the separate supplied-reactions corpus and are outside
that denominator. These are reviewed historical qualifications, not a uniform replay on the latest
release. The goal is now to qualify the remaining originals without treating unsupported chemistry
or a successful process exit as a scientific pass.

## Residual solid notice follow-up

The focused successor changes both live and preview notices to describe remaining solid without claiming dissolution from a registry flag. PVA without reviewed aqueous solubility now receives the existing missing-data notice. On source `1b7f2f86`, hosted solid-dissolution, liquid-contact, locale and rendering tests, generated coverage, formatting, CLI build and PO-008 replay passed. PO-008 remains unqualified: this corrects the notice, not the missing polymer dissolution model. The same source also passed the hosted 500-prompt curiosity check with zero unmet requirements, solver/runtime failures or baseline drift; two declared missing boundaries remain. Integration follows PR881; do not replace the working catalog count with this test result.

## Fermentation inventory follow-up

[The unchanged FE-003 comparison](https://github.com/CrispStrobe/kerotakis/blob/7e7686834/audits/fe003-finite-dose-clock-20261114/README.md) qualifies on source `0bf5205db`: zero solver failures, six known C/H/O/charge ledgers within 1.2e-15 mol/eq under the original 1e-10 bound, exact retained yeast/catalyst stock and the original three-arm response. The fixed count is now 414/468, with 54 remaining. All 414 predecessor catalog entries remain unchanged.

The mass candidate passed 71 focused controls but retained three original solver failures. Its successor fixes finite-dose/clock ownership, the exact registry ethanol witness and the certified post-uptake solvent query. All 17 projection/witness controls, three selector guards, the unowned-dose/floor guard and four native boundary controls pass. A separately corrected saved reader follows the wire's omitted-Complete scope contract and rejects carbon/stock/scope/solver mutations; the first reader failure and both source failures remain preserved. The actual source-bound executable also passes one 500-prompt regression with zero unmet requirements, failures or baseline drift; two missing boundaries remain. Broader coherent-source CI, full applicable fleet and integration acceptance remain pending. No empirical calibration or new release is claimed.

## Chromatography and historical original review

[AN-006](https://github.com/CrispStrobe/kerotakis/blob/370c26b5a/audits/an006-chromatogram-basis-20261114/README.md) improves from 3/4 to 4/4 original criteria on `af15a2511`: an analytical base coordinate is no longer reported as a missing neutral molecule. Every physical vessel snapshot remains exactly equal to the earlier result; genuine ions and unknown neutral model refusals are preserved. Ten core/three native chromatography controls, core Clippy and the source-bound 500-prompt check pass with zero unmet requirements, failures or baseline drift; two missing boundaries remain.

The separate unchanged BD-004 method-versus-inventory comparison qualifies after correcting its omitted 0.188 g retained protein. MO-011's two original criteria qualify on authenticated historical `4bd93add`, with staged ester/ethanol/acetate inventories and no mole-ratio inference from normalised areas. Its original entry stays bound to that historical source; the new replay confirms 2/2 without claiming new hydrolysis physics. Broader coherent-head platform/full-fleet checks and integration remain pending. The successor also retains the previously focused-tested prepared-object single clock/rendering and explicit signed-lead changes; RX-012's legacy automatic-polarity syntax and unsupported PVA dissolution remain holds.

## Rounds 4 and 5 — PR881 pending acceptance

> Archived November 2026 notes. See the [current checkpoint](#current-checkpoint) before choosing work.

[PR881](https://github.com/CrispStrobe/kerotakis/pull/881) is ready with auto-merge enabled. The previous head failed preflight on two stale Cu₂O coverage tables and native codex lint on two stale magnesium temperature claims; the successor regenerates the tables and corrects the claims using an independently checked phase-aware enthalpy balance. Hosted thermal, codex lint and coverage checks pass; the updated export snapshot also passes on `00784e5fe`. Required checks remain queued. It has not merged or deployed; the production identity above remains current. Its first failing head is `bb168622`: six starch display names lack German translations,
the bicarbonate demo lacks step prose, and carbonate/gas/selectivity fleet contracts fail. Repair
work preserves those first failures and distinguishes physical source defects from invalid oracles.
Normal exact-head auto-merge and one bound deployment follow acceptance. Version/tag publication remains pending.

[Authenticated focused source results](../audits/carbonate-focused-source-20261112/README.md)
show72 internal cases/92 declared checks passing on `32f3aed5`, plus core/Clippy/type checks and
eight identical-process aq-023 readbacks. Two native controls and two translator-template checks
failed on that producer; later source-bound runs passed their corrections. This adds no original
qualification.

The subsequent hosted workspace run on `583a681d` exposed additional carbonate ownership,
locale inventory and Clippy failures. Candidate `e862b601` addresses the reported calcite and
molecular-reagent ownership gaps and the two inventory/lint issues. Original heat and chalk
assertions remain in place. Three atmospheric-equilibrium contracts were independently reviewed
against the finite-time gas model, with their originals and first failures preserved. No release
acceptance is claimed for this candidate.

The `e862b601` workspace run subsequently passed the original chalk, pouring-order heat,
gas-event and transfer controls and Clippy. Its remaining failures and three independently
audited readbacks are preserved in [the native carbonate contract correction](../audits/carbonate-native-contract-correction-20261112/README.md).
Concentrated mineral and gas yields remain model-domain holds. The successor controls and the
full fleet were subsequently executed on the candidate described below.

Candidate `7bd82c80` passed its [hosted workspace, frontend and 702-case own-fleet checks](../audits/source-acceptance-7bd-20261112/README.md).
Its [macOS CI first failure](../audits/macos-clippy-1100-first-failure-20261112/README.md)
is a Clippy 1.100 iterator lint in solver-owner discovery; the successor must validate the
same solver order and ownership on the newer toolchain before this PR can be accepted.
The same CI run also exposed a [browser foam overflow failure](../audits/browser-foam-clock-first-failure-20261112/README.md). The successor advances an explicit observation interval appropriate to the revised iodide rate while retaining the browser assertions. The repaired overflow checks passed in Chromium on `66d0d970`; the same job then identified a [carbonate lesson snapshot change](../audits/gui003-carbonate-model-adjudication-20261112/README.md). The original snapshot, browser readback and independent native evidence are preserved; a real-browser run on the reviewed successor is still required. The earlier preflight also found [implicit Python text encodings](../audits/python-encoding-first-failure-20261112/README.md); the successor fixes them and still requires the complete preflight. Both native jobs also found three [outdated carbonate codex claims](../audits/codex-carbonate-claims-adjudication-20261112/README.md). The original forecasts and source-bound readbacks are preserved; the revised English, German and French lessons pass a bounded whole-codex check. The following CI run found the corresponding [codex export snapshot drift](../audits/codex-export-a4-first-failure-20261112/README.md); its reviewed update retains the original and first actual exports. Exact-successor CI remains required. The next Linux native run exposed [curiosity coverage failures](../audits/curiosity-cbab-first-failure-20261113/README.md) affecting finite CO2 doses and high-temperature silica, plus three classification changes; the original baseline and refusal controls remain in force pending source-level review. A local successor passed the six focused CO2 clock tests and 16 coverage unit tests. Its CEA phase repair restored the original magnesium and chalk tests but still fails a zinc pour/phase control, a hot-calcite energy check, and five curiosity scenarios involving iodine, propylene, and copper hydroxide. The full curiosity run also reports classification changes. These results are not release acceptance; fix and rerun before integration.

The next local CEA candidate corrects phase-name parsing and formula identity, handles the zinc
fusion boundary and reports a nonconverged energy balance instead of returning an unclosed state.
Its hot-solid heat-capacity continuation reports its model limitation. Hosted focused CEA, phase,
clock and coverage tests pass. The complete 499-prompt curiosity check still reports one thermal
solver failure (`th-042`), one unmet polyethylene observation (`mat-032`) and 19 baseline changes.
Review each remaining classification change against its actual routes and observations,
including the polyethylene and silica cases, before updating any baseline. The candidate has not
been pushed, merged or deployed.

The copper follow-up adds sourced cuprous oxide to the thermal product pool. Hosted CEA,
phase, core and aqueous controls pass, including the original copper charge with conserved
elements and a closed energy balance; the full curiosity run has no solver failures on that
candidate. Its registry-export check found a coefficient formatting difference, since corrected
locally. The revised coverage report retains actual modelling limitations and identifies the
polyethylene melt as partial evidence with combustion unsupported. A combined workspace and
curiosity run is in progress; it predates the exporter formatting correction. PR881 is still draft
and no successor has been pushed or released.

The hosted follow-up on the corrected candidate passes chalk and phase controls, registry and
aqueous coverage, exporter, locale, safety, curiosity-unit, corpus perturbation and frontend
checks. The earlier 702-case chemistry fleet passed on the copper runtime. Chalk's independent
per-pass accounting closes within 1% using the actual CO2 exit temperatures; the previous test
priced the exhaust at the later final temperature. The crystallisation report now distinguishes
a database phase from one excluded by aqueous admission. Complete PR checks and delivery remain
pending; no new production release or original qualification is claimed.

Round 4:
- S(IV) couples to iodine, peroxide and the other sourced oxidants (Yiin & Margerum; Hoffmann & Calvert;
  HOBr/OBr-; MnO4-/Cr(VI)/Br2 acid-limited); KI-011.
- Iodine in hexane is labelled a non-aqueous solution and counted by `inspect`; hexane/water K_D = 26.0
  from Hildebrand & Scott saturation data (the exam value 85 is gone); SP-011.
- Polymer and wax latent heat ΔHf = Xc·ΔHf(100 %) (Wunderlich via TA TN048); PO-009, TH-004.
- Englyst RDS/SDS/RS starch digestion across seven starch sources and states; EN-001.
- 27 NBS Circular 500 and 9 WebBook-quoted transition points; NaHSO4, H2O2 and NH3-solution density corrected.
- UV-vis cited molar absorptivities: I2, I3-, MnO4- (3340), MnO4^2-, Cr2O7^2-/HCrO4-, CrO4^2- (Haupt 1952,
  NBS RP2331), Co(H2O)6^2+ (Davis & Gibson, NBS MP114), Cl2(aq) (Fergusson 1936 via the MPI-Mainz atlas,
  CC BY 4.0), HOCl/OCl-, Br2/Br3-, FeSCN2+, Cu(NH3)4^2+, Ni2+. Only FeCl2+ is still refused.
- Iodide-catalysed peroxide decomposition uses the measured k0 = 0.0115 L/mol/s (15x slower than before).
- **Carbonate boundaries under repair.** Instantaneous operations now share the zero-time boundary;
  signed finite-time CO2 film transfer has a separate owner. The old bulk-pH/atmospheric-sink fizz
  fallback is replaced by a bounded curated parcel with an explicit EN/DE/FR modelling limit.
  [Design, first failures and pending acceptance](carbonate-boundaries-20261112.md) distinguish
  transport, new reaction gas and old stored supersaturation. The versioned independent NaHCO3
  law preserves the original failed ordering and all original scripts.

Round 5 (from the typical-experiment sweep): `ignite` burns liquid ethanol, methanol, propanone and
n-hexane in an open dish (curated rows from Circular 500 / NIST-quoted formation enthalpies) instead
of boiling them off; headspace gas colour (Cl2, Br2, I2, NO2, O3) from the MPI-Mainz atlas. Metal +
acid and displacement heats were already charged by the displacement solver from formation
enthalpies. A second route was withdrawn after double counting: zinc in copper sulfate warmed
51.8 K instead of about 25 K, and the metal-acid lesson lost its 25.0 to 36.2 °C reading.

## Open work (detail and acceptance in the [handoff](next-agent-handoff.md))

> Archived November 2026 notes. See the [current checkpoint](#current-checkpoint) before choosing work.

1. Volatile acid–base gases beyond CO2: H2S needs a reduced-sulfur family first, SO2 a sourced gas-phase
   slice; NH3 needs no fizz rule (see the handoff).
2. Headspace gas colour: done (Cl2, Br2, I2 vapour, NO2, O3 cited; `gas_colour.rs`).
3. Complete hosted acceptance of the new finite-time CO2 owner and bounded endpoint; broader
   gas-transfer and nucleation domains remain scoped separately.
4. Remaining unsourced data: FeCl2+ absorptivity, starch–iodine blue value, maltose/maltotriose split,
   PVC latent heat, salt/oxide boiling and decomposition points (NaOH, CaCl2, BaCl2, Pb(NO3)2, …).
5. Typical-experiment sweep through the CLI (15 classroom reactions) and fixes for anything off.
6. Re-run only originals whose blocker a merged lane removed, once per deployed sha; strict and
   adversarial review; new catalog version. TR-006 stays correctly refused.

## November qualification snapshots

**2026-11-14 reviewed delivery follow-through:** [Historical coverage](https://github.com/CrispStrobe/kerotakis/blob/14757d27a/audits/working-experiments-20261114-reviewed-sp012.json) is426/468 originals,42remaining,430catalog entries with all429 predecessor objects exact. [The actual predecessor failures and scoped review](https://github.com/CrispStrobe/kerotakis/blob/14757d27a/audits/pr882-reviewed-followups-20261114/README.md) preserve both platform artifacts and full original expectations. Only six lesson blocks and25 mass lines are updated;107 lesson blocks and every other scene line remain exact. Finite-owned-dose successor controls retain all genuine unsupported-stock/phase and atomic rollback cases and add strict signed-clock/overdraw checks. Runtime chemistry, routing and1e-10component/charge bounds are unchanged. Corrected-head full platform/preflight/fleet and successor-test execution remain required before readiness. Proper selector/floor guards passed on predecessor439 on both platforms, not on PR883; the zero-match filter earns no control credit. Historical qualifications do not depend on this delivery gate.

**2026-11-14 coverage:** [The catalog](https://github.com/CrispStrobe/kerotakis/blob/15b63aacc/audits/working-experiments-20261114-reviewed-mo003.json) contains 428 entries representing **424/468 originals, 44 remaining**. [MO003 evidence](https://github.com/CrispStrobe/kerotakis/blob/15b63aacc/audits/mo003-finite-carbonate-owner-20261114/README.md) earns both unchanged original criteria at source `4aca6ecd1`, with all 427 predecessor objects preserved. Its 93 output hashes, 43 matched focused tests, full physical ledgers and 500-prompt check verify the source-specific qualification. The selector filter matched zero tests: correctly matched selector/floor controls and full applicable source/platform/fleet acceptance remain delivery gates. PR882 is the separate reviewed prerequisite; its active head and acceptance must be preserved. Earlier coverage figures below describe historical checkpoints.

Older checkpoints (2026-10-27/28 delivery, release acceptance, snapshot cleanup, earlier coverage
counts) moved to [HISTORY.md](../HISTORY.md#archived-status-and-handoff-entries-moved-2026-11-12).
