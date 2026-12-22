# corpus B T6 bounded-editorial provenance record (2026-12-18)

This tranche adds optics, indicator, luminescence and sensory observables
without importing any new external numerical data. No entry was added to
`provenance/sources.toml` or `provenance/upstreams.toml` because every new
constant or band is an explicitly bounded editorial teaching rule, not a
measured value or a table row copied from a source. Existing qualitative
colour references already used by `complex_optics.rs` (for example
Greenwood & Earnshaw for reported complex colour) remain colour word
provenance only; the bands drawn for those rows are editorial eye-only
shapes, not measured spectra.

Each table entry records where the rule lives, what it controls, and why
no measured value is claimed.

| Area | Bounded editorial rule | Location | Why no measured value is claimed |
|---|---|---|---|
| Indicator hue words | Litmus broad editorial bands: red <4.5, red-violet 4.5-5.5, red 5.5-6.0, red-violet 6.0-6.5, violet 6.5-6.7, reddish-violet 6.7-6.997, blue >=6.997 (pure water solves to 6.9974 and reads blue). Anthocyanin: red <3, red-violet 3-4.5, pale violet 4.5-6.5, blue-violet 6.5-7.5, green 7.5-9.5, yellow-green 9.5-12.8, yellow >=12.8 (the former orange weak-acid band is removed). Paper: red-violet <4.0, pale violet 4.0-6.5, purple <7.5, blue-green <9.5, yellow-green else. | `indicator.rs`, `paper.rs` | Named school-plate colour bands for broad dye mixtures; the computed Beer-Lambert spectrum still supplies the RGB. They are not additional chromophores or fitted pKa curves; the 6.997 neutral boundary is an editorial eye threshold. |
| Indicator vs trace colour priority | An active indicator's hue word takes precedence over a weak `food::liquid_colour_word` trace tint (e.g. acidic litmus over dilute cola brown), while the trace-colour clause is still emitted. | `appearance.rs` | Readability ordering for two simultaneously rendered eye-only observations, not a measured optical detection competition. |
| Optical depth | Peak indicator absorbance >= 15 counts as visibly deep enough for an added dye dose to deepen the hue. | `solution_optics.rs` (`indicator_colour_is_deep`) | Dimensionless eye-visibility teaching floor, not a measured absorption threshold. |
| Dilute iodine names | Total dissolved I2 + I3- <= 3e-4 M: yellow; <= 3e-3 M: yellowish-brown; else brown. | `solution_optics.rs` (`iodine_colour_word`) | School-bench naming bands for the eye; iodine spectra come from cited rows. Thresholds are not visual detection limits. |
| Trace-water copper sulfate | Alcohol-majority CuSO4 with trace liquid water develops a bounded surface blue tint scaled by water fraction and saturated well below bulk blue. | `solution_optics.rs` (`copper_sulfate_trace_blue`) | Eye-only surface hydration observable; no bulk hydrate yield, dissolution equilibrium or crystal rate is claimed. |
| Copper-carbonate-peroxide blue regime | Alkaline carbonate medium with H2O2/Cu molar ratio >= 15 is treated as a dissolved dark-blue complex regime with an eye-only band at 610 nm. | `solution_optics.rs` (`copper_peroxide_blue`, `add_copper_peroxide_blue`), `appearance.rs` | Teaching partition between the peroxide-excess blue demonstration and the black-oxide regime; not a measured phase boundary. |
| Copper-carbonate homogeneous catalyst | Same editorial 50 kJ/mol barrier and 0.25 mol/L reference loading as the existing CuO/Cu(OH)2 teaching catalysis. | `kinetics.rs` | Classroom timescale surrogate; no measured turnover frequency or catalytic rate law is claimed. |
| Manganese(II) optics | Mn(II), MnSO4, MnOH+, MnCl+, MnCl2 and MnCl3- carry very weak editorial bands at 525 nm (epsilon 0.05-0.08). | `complex_optics.rs` | High-spin d5 bands are weak and dilute acidic Mn(II) is practically colourless; the bands give that readable state without claiming measured molar absorptivity. |
| Iron(III) aqua/sulfate optics | Weakened editorial Fe(III)/hydroxo/chloro/sulfato bands at 330 nm so dilute acidic ferric sulfate is practically colourless. | `complex_optics.rs` | Bounded qualitative Fe(III) colour for the school dilution; the band is editorial and not a measured spectrum. |
| Iron(III) citrate | Editorial yellow citrate-complex band at 405 nm (epsilon 140, width 45 nm); solver-native `Fe(Citrate)` and `FeH(Citrate)+` names are matched exactly before formula parsing. | `complex_optics.rs`, `food.rs` | Reported yellow/amber-green colour drawn as an eye-only band; no measured citrate-complex spectrum or formation constant is added. |
| Biuret development | Time constant 25 s; developed fraction rises from 0.60 to 1.0 after the complex state first appears. | `biuret.rs` | Bounded lesson-timescale chelation/optical development, not a measured rate law; the colour remains an eye-only surrogate. |
| Carbonic acid thermal degassing | Onset 333.15 K drives neutral CO2/bicarbonate out and releases OH- from HCO3-. At an open boil, the indicator falls back to the last settled pre-boil pH as a bounded reading. | `thermal_chemistry.rs`, `solution_optics.rs` (`effective_ph`) | Qualitative heating threshold for the classroom demonstration, not a measured degassing kinetic or equilibrium curve. The boil fallback avoids inventing a settled boiling pH. |
| Flame appearance fallback | Clean ethanol/methanol combustion reports a pale blue flame when no cited emission row is available. | `combustion.rs`, `apparatus_geometry.rs`, `appearance.rs` | Qualitative teaching flame colour, not a calibrated flame spectrum. |
| Odour weakening | A fresh sealed jar with retained SO2 headspace gas still reads sharp; SO2 waft wording switches to "noticeably weaker" when the dissolved neutral SO2 share of dissolved neutral SO2 plus bisulfite/sulfite plus actually evolved/vented gas falls below 0.55, excluding gas still retained in the headspace. | `senses.rs` | Editorial qualitative odour-strength wording over the solved speciation; a fresh gas-filled jar and a shaken/opened absorbed or vented jar are distinguished by state, not a sensory threshold measurement. |
| Trace hexacyanoferrate deepening | Solid Prussian blue/liquid volume <= 0.0015 mol/L with excess ferrocyanide reads as a slight green trace colour; hydrogen peroxide with <= 1e-5 mol trace solid Prussian blue marks a one-way deepened green state and emits the bounded oxidation clause. | `solution_optics.rs`, `thermal_chemistry.rs` (`trace_hexacyanoferrate_green`, `peroxide_deepens_trace_hexacyanoferrate`) | Classroom dilution visibility and qualitative peroxide deepening bands; no measured absorptivity, detection limit or peroxide oxidation rate is claimed. |
| Taste and skin feel | Taste notes use a 10 g/L sweet teaching floor over recognised food/soda states and refuse other mixtures; feel reports slippery soapy skin above pH 10 for alkaline carbonate/hydroxide water and refuses non-aqueous liquids. | `sensory.rs` | Deliberately narrow classroom qualitative observations; no measured sensory threshold, flavour constant, toxicity or skin-corrosion rate is claimed. |
| Sealed headspace air | Trapped air-like N2/O2/CO2 (or nitrogen-only swept) headspace is a static gas cap, not effervescence; evolved gas or produced gas outside the air envelope still reads as bubbles. | `appearance.rs` (`headspace_is_unreacted_air`) | State classification of the model headspace; no physical bubble-size or degassing-rate claim. |

The existing typographic provenance note for anthocyanin (`indicator.rs`)
was extended to say explicitly that the pale-violet weak-acid band and the
other band names are editorial words for the eye, not new measured
chromophores; the orange weak-acid band was removed in the closure wave.
The sensory module carries its own `PROVENANCE` string so refusal and
sensory teaching rules travel with the code and localized catalogues.


## Final closure-wave luminescence additions (2026-12-19)

| Area | Bounded editorial rule | Location | Why no measured value is claimed |
|---|---|---|---|
| Luminol acid quench | Strongly acidic inflow (pH <= 3) into a luminol liquor sets a state flag that quenches the glow; strongly alkaline carbonate inflow clears it. Fresh mild-alkaline buffer (pH 9.0–9.6) still admits a weak glow. | `thermal_chemistry.rs` (`luminol_acid_quenched`), `apparatus_geometry.rs` (`update_luminol_acid_quench`), `chemiluminescence.rs` | Classroom distinction between an acid-quenched carbonate mixture and a freshly prepared weak-alkaline buffer; not a measured pH-response curve or photochemical quantum yield. |
| Raw-luminol copper dark cloud | With raw luminol/peroxide and a dark CuO/Cu(OH)2 cloud, the mixture reports a faint initial glow and non-glowing dark clouds; stirring clears the cloud and admits a weak residual glow (`intensity floor 0.12`). | `chemiluminescence.rs` | Bounded visual/optical teaching stand-in; no scattering coefficient, copper catalysis mechanism or photon yield is claimed. |
| Crystal-trail and drop-impact glow | A transient `ReactionFront` labelled `luminol-crystal-trail` and a `DropSite` from alkaline carbonate addition render local glowing trails/clouds while their bounded TTL is active. | `apparatus_geometry.rs`, `locality.rs`, `chemiluminescence.rs`, `bench.rs` | Local optical-observation model, not a transport or excited-state solver; TTL values are editorial. |
| Copper-wire halo fade/return | With copper metal and peroxide present, the copper-wire halo reports active for the first ~15 s since the latest H2O2 addition, faded after waiting, and a return phrase when a later peroxide addition restarts the clock; raw copper metal is treated as a bounded `0.35` catalyst factor. | `chemiluminescence.rs`, `electrochem.rs` | Classroom demonstration timescale ordered by elapsed time and addition history; no measured H2O2-luminol-copper rate law is claimed. |
| Hypochlorite flash | Hypochlorite/hypochlorous acid in a raw luminol liquor acts as an active oxidant and renders a per-drop blue flash/cloud wording (with a bounded weak-glow intensity floor). | `chemiluminescence.rs` | Qualitative oxidant role for the electrolysis demonstration, not a calibrated hypochlorite-luminol kinetic or intensity curve. |
