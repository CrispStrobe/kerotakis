# Kerotakis

[Current state](docs/STATUS.md) · [Open work](PLAN.md) · [History](HISTORY.md)

Kerotakis is an offline chemistry laboratory. Run an experiment, inspect
the quantities behind each observation and replay it with one change.
The same simulation supports three levels of explanation. It combines
thermodynamic data, kinetic models and simplified teaching rules. The
bench reports where a prediction exceeds its coverage.

Named for the sealed reflux vessel invented by Maria the Jewess in Alexandria,
1st–3rd century CE — the first named alchemist in recorded history, who also
gave us the bain-marie, and whose airtight seal is the origin of "hermetically
sealed". The name describes the architecture: a sealed vessel you put things
into, and reactions happen.

## Try it in a browser

The bench runs live at
**[crispstrobe.github.io/kerotakis/app](https://crispstrobe.github.io/kerotakis/app/)** —
drawn glassware, drag-and-drop reagents, the register dial (lv1 "what you
see" → lv3 "everything"), lessons, undo-by-replay, and the real aqueous
engine solving in a worker. The
[console](https://crispstrobe.github.io/kerotakis/) is the same engine as a
terminal. Both are offline-capable after the first visit.

It is also an installable app. Your browser will offer to install the bench;
it then runs from its own window with the engine, the thermodynamic
databases and the whole lesson library cached locally, and works with the
network switched off. On iOS, *Share → Add to Home Screen*.

The same bench is packaged for macOS and iOS as a native app, where the
solver is linked in-process rather than run in a worker — same UI, same
answers, no network at all. See [PACKAGING.md](PACKAGING.md) for how the
three are built and how they stay identical.

Experiments are shareable as links:
[silver meets salt](https://crispstrobe.github.io/kerotakis/#run=add%20v1%20water%20200mL;add%20v1%20NaCl%200.1mol;add%20v1%20AgNO3%200.01mol;look%20v1;particles%20v1).

## What works today

Breadth is measured against a checked-in 500-question child/teen curiosity
corpus. Run its 16-case cross-family gate or emit the full typed report:

```console
$ kero coverage curiosity --smoke --check
$ kero coverage curiosity --check --json
```

The report keeps computed, curated, qualitative, deliberate boundary, missing,
and solver-failure outcomes distinct; it never classifies rendered prose.

```console
$ kero run lessons/silver-and-salt.lab
  You add water to v1.
  You add sodium chloride to v1.
  The sodium chloride disappears into the water in v1!
  ...
  It went cloudy in v1! A white solid appears at the bottom — that's called a precipitate.
```

The same bench, same solvers, at lv3:

```console
  v1 (beaker) — 25.00 °C, 201.7 g, 200.0 mL liquid, pH 7.10, I = 0.0502 m
        0.0099 mol  silver chloride    Solid
      speciation (mol/kgw · activity · γ):
        Na+             1.0040e-1    7.8550e-2   γ=0.782
        Ag+             9.5630e-6    7.4690e-6   γ=0.781
        AgCl            3.2140e-7    3.2890e-7   γ=1.023   ← the neutral complex
```

Computed, not scripted:

- **Dissolution and precipitation** with real solubility limits — 8 mol of salt
  in a litre of water leaves ~1.9 mol undissolved.
- **Acids and bases** from charge balance: strong (HCl → pH 3.0), weak
  (acetic → 2.88), polyprotic (phosphoric, all three pKa's), and **buffers**
  that resist acid where plain water crashes.
- **Titration curves** walked with a burette, to equivalence and past it.
- **Explicit gas boundaries** — vinegar and baking soda can vent CO₂ to room
  air, retain it at fixed volume, expand a pressure-controlled headspace, or
  lose it under a nitrogen sweep. Use `seal v1 500mL`,
  `regulate v1 1.5bar 500mL`, `sweep v1 1bar`, and `open v1`; gas/liquid
  partitioning, pressure, volume, energy, and the balance respond to the
  constraint. Rigid trapped gas uses its constant-volume heat capacity, while
  a pressure-controlled headspace includes expansion work.
- **Bidirectional gas transfer** — `add v1 CO2 0.01mol` bubbles a finite dose
  through an open vessel. Limewater turns milky as calcite forms; continued
  excess CO₂ redissolves it, with absorbed and vented carbon accounted for.
- **Heat**: dissolution enthalpies drive the vessel temperature, so calcium
  chloride is a +20 K hot pack and potassium chloride a −4 K cold pack.
- **Changes of state, for any liquid the registry has a transition for.**
  Water freezes and boils on a plateau that *moves* with what is dissolved
  in it — the cryoscopic and ebullioscopic constants are derived from
  water's own enthalpies of fusion and vaporisation rather than tabulated,
  and the particle count comes from the solved speciation rather than a
  looked-up van 't Hoff factor, so a mole of salt freezes a kilogram of
  water at −3.72 °C and a mole of sugar boils it at 100.5 °C. Real brine
  freezes at about −3.4, and the eight per cent is stated rather than
  tuned away: the dilute-solution law is being used at one molal, where
  the solvent's activity is no longer its mole fraction. Beyond
  the solvent, ethanol boils at 78.4 °C and holds the thermometer there,
  naphthalene draws the school cooling curve at 80.2 °C, glacial acetic
  acid freezes at 16.6 °C, and a flame casts lead, zinc, aluminium, silver
  and copper — but not iron, whose melting point is above what a Bunsen
  reaches.
- **A vessel that is not a solution says so.** Ice has no pH, and a beaker
  on the boil has no *settled* one, because solvent is leaving while the
  reading is taken. Both withdraw the aqueous readout and name the reason
  rather than quoting a number to two decimals off a composition with a
  stopwatch running on it.
- **Hard-water chemistry**: chalk, limescale, and gypsum binding its two
  waters of crystallisation into the crystal.
- **Separations**: filter a precipitate off, evaporate brine to crystals.
- **Fire**: chalk calcines to quicklime when heated hard enough (the
  decomposition temperature is computed, not assumed), and magnesium burns at
  ~3000 K, *gaining* mass because the oxygen came from the air.
- **The activity series, computed**: zinc pushes copper out of solution
  (218.7 kJ/mol of heat with it), copper shrugs off acid but trades
  itself for silver, and a sacrificial zinc block guards iron — each
  verdict, including the refusals, decided by Nernst over computed
  activities rather than a stored table of who beats whom. Two
  half-cells make a battery: the Daniell cell offers 1.104 V
  open-circuit, tenfold dilution costs 18.2 mV rather than the
  textbook 29.6 (the activities are not the concentrations), and two
  beakers differing only in concentration read a real 18 mV from
  imbalance alone.
- **Colour, from absorption spectra rather than a tint per substance.**
  Absorbances add and Beer–Lambert is applied over the CIE 1931 observer,
  so mixtures compose the way a beaker composes them, the depth of liquid
  matters, and *concentration changes hue*: one permanganate spectrum reads
  pink at 10⁻⁵ M and purple at 10⁻³ M.
- **Hazards that teach**: bleach + ammonia warns precisely and *then shows*
  the chloramine forming and leaving the beaker. Prohibition teaches nothing.
  Hold a flame to salt and it does not burn — it gives the sodium flame test.

Equations are balanced by the engine, not by memory — the coefficients are
the null space of the element-count matrix, charge included:

```console
$ kero balance "Cr2O7-2 + Fe+2 + H+ -> Cr+3 + Fe+3 + H2O"
  Cr2O7-2 + 6 Fe+2 + 14 H+ → 2 Cr+3 + 6 Fe+3 + 7 H2O
```

That makes "balance this equation" an exercise the lab can mark, and it
turned into a lint: every codex equation is now checked for atom *and*
charge balance, which caught two wrong ones on its first run.

And you can look at the particles — the ratios are solved, not drawn:

```console
kero> particles v1
  v1 — what the particles are doing:
  ······   H2O  (solvent)
  ●●●●●●●●●●●   Na+  (positive ion)
  ○○○○○○○○○○   Cl-  (negative ion)
  ▪   AgCl  (solid)
  one ● ≈ 4.388e-2 mol/kgw; the water is drawn sparsely, not to scale
  present below one glyph, so not drawn: AgCl2- (1.31e-5), AgCl (2.96e-7), …
```

That last line is the point. A species too dilute to earn a dot is *named*
rather than dropped, because a picture that silently omits the neutral
complex teaches that the complex is not there.

And every answer can explain itself:

```console
kero> explain v1
  v1: answered by PHREEQC (IPhreeqc, USGS) using pitzer.dat
    model:   Pitzer specific-ion-interaction model (valid at high ionic strength)
    routing: chosen because the solution is concentrated (~16.0 mol/kgw)
  the same question, asked of every dataset:
    wateq4f.dat    pH 7.059 · I = 6.4224 m · Halite 1.5969 mol
    minteq.v4.dat  pH 6.855 · I = 3.6940 m · Halite 4.3171 mol
    pitzer.dat     pH 6.469 · I = 6.1108 m · Halite 1.9075 mol
```

Three thermodynamic datasets, three answers, each with its model's validity
range stated. **Showing the disagreement is the lesson** — that is philosophy
of science as a computed result rather than a paragraph, and it falls out of
the engine rather than being narrated.

## Why it is built this way

Chemistry lives at three levels — what you *see*, the *particles* underneath,
and the *symbols* we write — and the research literature is clear that
novices fail because instruction moves between them without saying so. Our
engine computes the particle level for real (that AgCl(aq) complex above is
an answer, not an illustration), so one vessel state can render consistently
at all three.

Detail and representation are separate axes: `lv1|lv2|lv3` sets how much
detail, and macroscopic/submicroscopic/symbolic sets *what kind of picture*.
`particles` is the submicroscopic one — dots drawn at solved ratios rather
than an artist's impression — and every cell of that grid renders the same
solved state.

From that follow the rest of the design commitments:

- **Models are content, not background.** The codex carries 28 model
  entries whose most important field is `fails_at` — a model shown without
  its boundary is shown as truth, which is why the next model feels
  arbitrary instead of necessary. The lint refuses a model with an empty
  `fails_at`. They form eight supersession chains, so a learner meets
  Bohr's atom as the thing that fixed Rutherford's and then meets helium,
  which breaks Bohr's.
- **Prediction comes before observation.** Entries carry a question whose
  wrong options are the mistakes learners actually make; the engine is the
  arbiter. Because it computes rather than looks up, a *quantitative*
  prediction can be checked — which is what makes working out the moles
  load-bearing rather than ritual.
- **Order comes from prerequisites, not school years.** Years are an artefact
  of national administration and differ by country; the dependency structure
  of the ideas does not. Curriculum placements stay on each entry so a
  learner who needs their syllabus topic can still find it.
- **Honesty is a feature, and silence is not honesty.** Solver failures are
  surfaced, unmodelled states are named as such, and every answer says which
  engine, dataset and model produced it. The rule we had to learn: wherever
  the engine declines to model something it must *say so*, because a silent
  filter reads as a fact. Holding a flame to ethanol once reported "nothing
  ignited" — which was not an observation about ethanol but the absence of a
  solver. It now says which it is.
- **Guided, not a sandbox.** Minimally guided discovery is the
  best-documented failure mode in science education, so the codex leads with
  a paradigm case, a committed prediction and a model with a stated boundary;
  the free REPL is the faded end of the scaffold, not the front door.

## Try it locally

```bash
git clone --recurse-submodules https://github.com/CrispStrobe/kerotakis
cd kerotakis
cargo run -p kerotakis-cli -- run lessons/fizz.lab   # or: cargo run -p kerotakis-cli
```

`kero` with no arguments opens the bench as a REPL. `help` lists the
operators; `register lv1|lv2|lv3` sets how much detail; `explain` traces an answer;
`--json` on a script emits one JSON object per step (that stream is the API
contract the future UI consumes).

To build and look at the browser bench:

```bash
tools/build-web.sh build/site            # the whole payload, not just web/app/dist
node tools/test-pwa.mjs build/site       # installable, offline-first
node tools/shot.mjs build/site shots --locale de --clicks "Sandbox betreten"
```

`tools/shot.mjs` drives the built site in headless Chrome at a tablet
viewport and writes a PNG per click; `tools/measure.mjs` reports element
geometry. Build with `build-web.sh` rather than copying `web/app/dist` —
the script also places the wasm modules, IPhreeqc, the codex and the
lessons, and a hand-copied `dist` loads but cannot start its engine.

The app speaks German as well as English; `I18N.md` describes the four
surfaces and how to add a third language.

## What is on the shelf

Two halves, asked for the same way. `kero species` lists the pure
substances the solvers speciate — the formula keys most of this README uses.
`kero materials` lists the eighty-nine named household, school and workshop
bottles, which is what most experiments actually start from:

```console
$ kero materials
white_vinegar_5_percent        liquid     g   5% white vinegar
      → CH3COOH 5.0%, water 95%
      also: Essig[de], Haushaltsessig_5%[de], household_vinegar[en]
whole_milk                     liquid     g   whole milk surrogate
      → water 87%, K+ 0.150%, Na+ 0.038%, Ca+2 0.035%, Cl- 0.106%,
        H2PO4- 0.107%, C6H5O7-3 0.174%, 12% conserved but unresolved
      also: Milch[de], Vollmilch[de], whole_milk[en], cow's_milk[en]
```

A bottle says what it resolves to *and* what it does not: the 13% of milk
that is fat, protein and lactose stays a conserved unresolved amount rather
than becoming a fictional molecule, and the listing says so.

`kero find <word>` searches both halves at once, which is the command to
reach for when you know what you want and not what it is called:

```console
$ kero find vinegar
  white_vinegar_5_percent material 5% white vinegar   homogeneous liquid in g
```

So the first five minutes look like this — no formulas required:

```console
$ kero
kero> register lv1
kero> add v1 white_vinegar_5_percent 50mL
  The liquid in v1 is an acid.
kero> add v1 baking_soda 5g
  Bubbles! A gas rises out of v1.
  The acid and the alkali cancel each other out in v1 — what they make is water.
  v1 gets warmer!
kero> measure v1 ph
  The pH meter on v1 reads 10 pH.
```

Every name printed by `materials` can be typed, in either language, in the
REPL or in a `.lab` file. `help` inside the bench lists every verb the
grammar takes — a test holds it to that — and `kero lessons` lists the
thirty-seven worked lessons that ship:

```console
$ kero lessons
fizz                               The fizz: vinegar meets baking soda
limewater                          Carbon dioxide enters as well as leaves an open vessel.
silver-and-salt                    Case file: identify chloride with silver nitrate
…
$ kero run lessons/fizz.lab
```

`KIDS.md` is the audit that drove this: sixty experiments a child would
recognise plus a spot check of the 12–16 band, run through the bench, with
the verdict on each and the tasks the gaps became.

## Status

The browser runs the thermal model and solves aqueous chemistry in a
worker. Native and browser lessons share the same engine and replay format.

### Classroom evidence

At [#1099](https://github.com/CrispStrobe/kerotakis/pull/1099) the bench met
**131 of 145** original forecasts. Seven of eight separate probes passed.
The [full review](docs/scientific-dashboard.md#the-fifteen-classroom-misses-on-30-december-2026)
records the measurements, sources and remaining uncertainties.

| Cases | What limits the prediction |
| --- | --- |
| e04, c16, n05 | The lead check reads total inventory instead of free ions. The cell depends on activities and two temperatures. The carbonate references use different solution conditions. |
| c01, n26 | Complex formation competes with precipitation. More solid remains than forecast at the stated doses. |
| d16, n30, n34 | The wall absorbs much of the heat. Two charges convert partly and one stays below the model’s catalytic threshold. |
| e18, e21 | The thermometer reads after cooling or after the last liquid freezes. |
| c04, d17, e09 | The rate data cover different acid strengths, temperatures or metal surfaces. Oxygen corrosion also consumes zinc. |
| n45 | A match fails to light the sugar crystals. Heat of combustion alone cannot predict ignition. |

The recovered case, d15, distinguishes the decomposition threshold from
the thermal peak. The model still simplifies reaction time and residue.
To inspect a [saved replay](docs/scientific-dashboard.md#reproduce), run
`python3 tools/acceptance_corpus.py grade --out "$out/classroom" --explain`.

Eight [endpoint controls](docs/scientific-dashboard.md#endpoint-and-phase-checks-on-30-december-2026)
passed on those same observations. They check what the simulator measured
and leave the score unchanged. A separate [hydroxide comparison](docs/scientific-dashboard.md#which-hydroxide-solid-matters)
shows why the solid’s preparation matters when predicting dissolved zinc.

Run `kero coverage phases 'Zn(OH)2'` to [inspect a solid](docs/scientific-dashboard.md#inspect-a-solid)
across all three databases. The JSON shows the actual
input name, alternative forms, reference constants and any temperature
gate. Try `kero coverage phases 'Fe(OH)2'` to see the [donor equation
and constants](docs/scientific-dashboard.md#borrowed-equilibria) when
a database borrows a definition. In [separate sulfate simulations](docs/scientific-dashboard.md#separate-temperature-from-reagent-dose),
more ligand reduced the solid residue in both systems. The original
classroom doses and forecasts remain unchanged.

Run `kero coverage phases CuSO4` to see which [salt curve](docs/sulfate-activity-20261231.md#read-the-curve)
controls crystallization. The report defaults to 25 °C. Try
`kero coverage phases ZnSO4 --curve-c 40` to check a different
temperature and the selected hydrate.

[Zinc and copper comparisons](docs/mineral-equilibria-20261231.md)
show how both the solid and the dissolved complexes affect solubility.
Two PHREEQC examples reproduce the high-dose zinc result and the
sphalerite saturation check. The [mixed sulfate example](docs/isopiestic-sulfates-20261231.md)
compares two models against solutions with equal water activity.
The [copper cell calculation](docs/copper-pair-temperature-20261231.md)
shows how ion pairing changes voltage at five temperatures.

### Coverage

The codex holds **131 reaction entries, 28 models and 185 concepts**, anchored
to a 189-topic CC0 curriculum spine (48 covered; `kero codex gaps` prints the
rest). Every numeric claim in it is replayed through the real solvers by
`kero codex lint` in CI, so a curation error cannot merge and a solver change
that breaks a lesson is caught the same day.

A 500-prompt **curiosity corpus** measures what the bench can actually answer
for the questions a curious child asks. It stands at **269 computed, 20
curated, 70 qualitative, 59 explicit boundary, 82 missing**, and every prompt
ends in exactly one auditable disposition — silent fall-through is a test
failure, and a checked-in baseline means a change cannot quietly turn a
computation into a refusal. What the remaining 82 need is mechanisms rather
than more substances: no protein species is installed, so egg white does not
set, gelatine does not gel and cream does not whip. See
[BREADTH.md](BREADTH.md) for the breakdown and
[KIDS.md](KIDS.md) for what it means for thirty real kitchen experiments.

| Crate | Role |
|---|---|
| `kerotakis-core` | Bench and vessel state machine, operators, energy balance, solver router, `.lab` grammar, levels |
| `kerotakis-phreeqc` | IPhreeqc FFI, embedded thermodynamic databases, the aqueous equilibrator (engine optional at compile time) |
| `kerotakis-cea` | NASA-9 thermochemistry and the Gibbs minimiser: heating, calcining, burning |
| `kerotakis-safety` | L0 reactivity screen — runs before any chemistry |
| `kerotakis-codex` | Curated reactions, their concepts, and the lint that replays every claim through the solvers |
| `kerotakis-cli` | `kero`: REPL, batch runner, JSON interface, cache pre-warmer, codex lint |
| `kerotakis-wasm` | The same bench in a browser |

See [PLAN.md](PLAN.md) for the ordered investigation lanes,
[CAPABILITIES.md](CAPABILITIES.md) for solver capability tasks, and
[BREADTH.md](BREADTH.md) for the dependency-ordered programme that grows
familiar substances, materials, reaction families, biochemistry, crystals and
tactile/scientific views. [HISTORY.md](HISTORY.md) records what has already
landed and what it taught us; the planning files carry only open work.

## Licence

Code: AGPL-3.0-or-later, with an App Store / Google Play additional permission
for binaries published by the copyright holders. See [LICENSE](LICENSE) and
[NOTICE](NOTICE).

Kerotakis-authored curated data is licensed separately under CC BY 4.0.
Imported CC0 material remains CC0, and every third-party dataset keeps its
own named terms — including where an upstream licence claim looks wrong to
us, in which case we honour the original.

Contributions are welcome under AGPL-3.0-or-later **plus** the store
permission — see [CONTRIBUTING.md](CONTRIBUTING.md) before your first PR.
