# Kero scripting pitfalls for experiment audits

This checklist is for anyone translating a manual experiment into a `.lab`
script and grading it. Most false "engine gap" reports in kit audits come from
one of these usage errors, not from missing chemistry. Check this list before
recording a gap.

## 1. Start by checking the shelf and the existing library

- `kero species` and `kero materials` list what is installed. `kero find <word>`
  searches both. A missing bottle is a data gap only after confirming that no
  alias or equivalent material exists (for example, an iron nail may be
  installed as `iron_nail`, not `steel_nail`).
- Search `lessons/*.lab`, `crates/*/tests/`, and `docs/` for an existing
  command or mechanism before declaring a capability missing. `look` at the
  shipped lessons for chromatography, foam, titrations, protein tests, paper
  marks, foam/scum, crystal habit and gas tests.
- `register lv1`, `register lv2` or `register lv3` selects the detail level;
  most chemistry requires `register lv2`. The first command in a script is not
  a place for bench actions.

## 2. Quantities and concentrations are real numbers

- `add` accepts `g`, `mL` or `mol` attached to the number (`0.5g`, `20mL`).
  Convert manual spoonfuls, centimetres and drops to sensible bench amounts.
- **Indicator dyes are used in milligram or smaller amounts.** Adding
  `litmus 0.15mL` to a beaker is treated as 0.15 mL of pure dye, which is
  nearly 200 mg, not three drops of a dilute indicator stock. It saturates
  the Beer–Lambert model and renders black. Use a realistic dilute amount
  (roughly 0.001 g of dye in 30 mL, or a prepared dilute solution), then
  check the colour with `look` and `measure v ph`.
- A saturated solution is not a pile of solid: `add v1 NaCl 10g` to 20 mL
  water leaves undissolved solid; use `inspect` to see it. Similarly, a
  quiet drop of acid may be neutralised by an excess of base before the
  colour changes; follow the manual's qualitative words ("excess", "until
  the colour persists", "a spoon tip").
- `seal vN <volume>mL` is needed before `test v limewater`, `test v pop`
  or `test v splint` can see a headspace. In an open vessel gas leaves as it
  forms and the test refuses or reports negative.

## 3. Tests, readouts and verbs that are easy to misuse

- `test v litmus` is the **damp red litmus test for alkaline gas** (ammonia).
  `test v blue_litmus` holds damp blue paper there and shows acid gases (SO2,
  HCl, vinegar vapour, much CO2) and chlorine, which bleaches it. Neither
  dips the paper into the liquid. To show
  an acidic solution turning blue litmus red, add the litmus to the vessel
  and use `look`/`measure v ph`; to model gas delivery into a separate vessel,
  record the missing gas-transfer device explicitly.
- `test v splint` on an open vessel with no captured gas prints `not yet
  modelled — nothing to test — an open vessel keeps no gas`; seal the vessel
  or collect the gas first (or pour a dense CO2 layer into the open vessel).
  A glowing-splint result describes the vessel headspace/collected tube, not
  an external apparatus.
- `measure v pressure` reports **kPa** (`v1 pressure gauge: ... kPa`), while
  headspace lines use bar. `measure v ph` prints both the pH summary and the
  meter line. Quote the exact engine line in evidence.
- `filter vA vB` creates/uses a receiver vessel; referencing `v2` in `add`
  without creating it fails with `no vessel v2`. `new` creates the next free
  vessel id. Prefer explicit `new beaker` / `new tube` when the script has
  several vessels.
- `titrate v1 <titrant> <conc>M <step>mL until ph 7` (or `until colour
  persists`, `until pe > ...`) exists and counts steps. A bulk `add` cannot
  stand in for a dropwise endpoint when the expectation is a drop count.
- `chromatograph v1` separates dissolved neutral dyes by computed partition
  coefficients; the peak/Rf output is the engine's paper/column analogue.
- `stir v1 500rpm 10s` is the timed mechanical operation; it also entrains
  air into surfactant solutions to show foam. `look` shows foam, precipitates,
  gases, colour and pieces; `inspect` lists conserved phase inventory. Use
  both when grading.

## 3b. Kit devices, paper, gas transfer and surface vessels

- `new` accepts the kit device kinds as well as glassware:
  `paper_sheet`, `folded_paper`, `perforated_paper`, `filter_paper`,
  `filter_paper_strip`, `writing_paper_strip`, `paper_towel`,
  `collection_tube`, `gas_jar`, `inverted_tube`, `angled_tube`, `siphon`,
  `liquid_column_thermometer`, `candle_jar` and `tea_light`. The implicit
  `v1` beaker always exists first, so the first `new` creates `v2`; add to
  the vessel id you actually created.
- Gas handling has explicit verbs: `collect_gas <from> <to> [fraction]`
  moves headspace gas into a receiver (a `collection_tube` fills over water
  at atmospheric capacity; sealing a receiver lets the gas dissolve),
  `pour_gas <from> <to> [fraction]` puts a dense gas layer into an open
  receiver (a CO2 layer extinguishes a burning splint/match and a tea-light),
  `stopper v1` fits a stopper (high pressure then reports stopper blow-off),
  and `plug v1 cotton` fits a moist cotton wad (the hydrogen collection tube
  keeps its gas for the 5–6 s soft-puff test).
- Paper devices use normal chemistry and `look` for spot/ink/capillary
  observations, e.g. `add v2 water 0.5mL`, `add v2 K4Fe(CN)6 0.02g`,
  `chromatograph v2`. Read `look v2` — the paper clauses are on the paper
  vessel, not the implicit `v1` beaker. `litmus_powder` carries a conserved
  insoluble lichen residue; `blue_marker_ink`, `violet_ink`,
  `black_marker_ink_a` and `black_marker_ink_b` are reviewed marker
  surrogates for the paper-chromatography comparisons.
- Surface-tension objects (`sewing_needle`, `razor_blade`, `paper_clip`,
  `paper_matchsticks`, `soap_matchbox`) and `dish_soap` are material
  recipes with declared support-length/role data. Put the object on water,
  `look`, then add soap and `look` again. The overfilled pure-water dome is
  shown by adding about 251 mL water to a beaker, then looking before and
  after `dish_soap`.
- `test v splint` still refuses an ordinary open vessel with no gas capture,
  but an open vessel holding a poured dense CO2 layer gives the
  extinguishing result. Use `register lv3` when you need the gas-test
  `notes` line in the log; `lv2` prints only the positive/negative summary.
- In review, run `kero find <word>` before concluding a material is missing:
  recipes such as `wood_ash`, `knife_blade`, `coin`, `litmus_powder`,
  `violet_ink` and the marker inks are on the shelf.

### corpus B shelf and readout additions

- Paper strips and sheets carrying `litmus` or `anthocyanin` now print a
  test-paper readout (acid red/red-violet, neutral blue, alkaline blue/green/
  yellow-green, and dry impregnated paper after evaporation). A `paper_towel`
  cell reports green iron(II) hydroxide / brown iron(III) hydroxide spots and
  its metal imprint needs dissolved ions, not the untouched metal.
- New shelf materials include `fruit_syrup`, `egg_shell`, `flower_petals`,
  malic acid in apple/cut-apple recipes, a citric-acid baking-powder component,
  wood-ash Fe2O3 and red-cabbage anthocyanin. Cut apple in contact with free
  water releases part of its fruit acid even while remaining a coherent object.
- Indicator hue words are graded: litmus runs red → red-violet → reddish-violet
  → violet → blue across its range; anthocyanin runs red → red-violet → pale
  violet → blue-violet → green → yellow-green. Read the word and pH; the
  computed Beer–Lambert colour still supplies the rendered RGB.
- Sealed vessels with water vapour report condensation droplets; gas jars with
  ordinary room air do not report collected CO2 from trace air CO2; candle-jar
  suction only fires when actual water and CO2 are present.
- Curated hot reactions now include `NaCl + NaHSO4 -> HCl(g) + Na2SO4`,
  `Fe2O3 + 6 NaHSO4 -> ...` hot extraction, peroxide oxidation of Fe(OH)2 and
  `CuO + 2 NH4Cl -> CuCl2 + 2 NH3 + H2O`; check the log before claiming these
  still need a batch-specific script.
- corpus B T6 readouts are state-driven: `taste vN` and `feel vN` are bounded
  sensory verbs (lab mixtures/non-aqueous liquids refuse with a localized
  note), dilute iodine names yellow/yellowish-brown, Mn(II) and dilute acidic
  Fe(III) sulfate are practically colourless, Fe(III)-citrate is yellow,
  copper-ammine is deep blue, and copper carbonate/peroxide excess is dark
  blue. Luminol glow is gated by pH, oxidant, catalyst and dark copper clouds;
  a sealed headspace of trapped room air is not described as bubbling unless
  new gas is produced. Use the verb or state, not a label heuristic.
- Closure-wave verbs and state reads: `skim vN` removes surface foam,
  `wipe FROM TO fraction` moves an electrode-zone deposit to paper or another
  surface, `dip TUBE WATER` dips a sealed inverted tube into a basin (drawing
  water and absorbing HCl/NH3/SO2/H2S with a hiss), and `burn_spoon JAR`
  burns solid sulfur in O2/air inside a covered jar to SO2 gas. Dense
  `pour_gas` transfers only heavy gases (molar mass > 33), leaving N2/O2 in
  the source; `seal` subtracts an existing dense layer from trapped room air.
  `look` reports dissolution rate/ease clauses from addition temperature and
  stirring (only for direct additions/pure solutes), foam/catalase and
  soap-scum lather suppression, fresh sharp vs opened/vented weaker SO2 waft,
  and indicator hue over weak trace colourant. Hot solids struck by liquid
  hiss; NaHSO4 shows a yellow-brown melt above 455 K; over-burned anhydrite
  stays a loose non-setting paste with water; sealed carbonate/weak-acid CO2
  is released by a temperature-dependent clock and accelerates on warming.
  Use the new verbs/state rather than dosing products directly; probe litmus
  weak-acid bands with pH (pure water 7.00 is blue; pale violet anthocyanin
  covers 4.5–6.5).

- Luminol/luminescence readouts now track new `taste`/`feel` and closure-wave
  verbs/states: carbonate addition after acid quenching restores glow, a fresh
  weakly alkaline carbonate/ammonium buffer still glows faintly, dark copper
  oxide clouds suppress then recover weakly on stirring, ferricyanide portions
  show crystal trails, and electrolytic hypochlorite gives a blue flash/cloud.
- `taste` and `feel` are bounded classroom channels for food/drink and
  aqueous alkaline rubbing tests only; they refuse mixtures outside those
  domains rather than inventing flavour or skin-corrosion numbers.

## 4. Solver notices are not failures

Messages beginning `not yet modelled —` (for example an unpriced reaction
heat, an omitted absorption spectrum, or a supersaturation advisory) are
non-fatal notes; the script still exits 0. Read the message: distinguish
`reaction heat ... no reviewed enthalpy` from `no wired solver models this
dissolution/reaction`, which is a real capability gap. A `solver ... failed`
line is an engine failure and deserves a separate recorded follow-up.

## 5. For gaps: test the actual mechanism first

- Check whether a missing colour or precipitate is only a concentration or
  amount mismatch by probing the script with a realistic amount before
  writing a gap.
- Confirm a missing species/material with `kero find` and `kero species`; if
  a recipe exists, check its declared ingredients and roles rather than
  assuming the bottle name.
- For a proposed new engine capability, record whether the expectation is
  spatial/device-level (paper spots, inverted tubes, air-pressure apparatus)
  or chemistry-level (missing reaction, missing phase, wrong colour). These
  need different acceptance checks and often a smaller first slice.
- Preserve the first failing log, the script and the exact binary identity
  (git head + SHA-256; debug builds may not support `--version`).
