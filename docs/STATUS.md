# Kerotakis current state — 2026-11-21

Older checkpoints (2026-10-27/28 delivery, release acceptance, snapshot cleanup, earlier coverage
counts) moved to [HISTORY.md](../HISTORY.md#archived-status-and-handoff-entries-moved-2026-11-12).

## Kerotakis 0.1.10

- The campus presents the Discovery Wing, Research Library and Open Bench as
  three equal cards. At narrow widths the cards stack. The campus and bench
  menu open the same Research Library.
- The bench menu and macOS menu bar share file and notebook actions. About
  includes the publisher notice, credits and offline licences. The iOS app
  handles document launches from Files through its scene lifecycle.
- The periodic table includes 118 elements and interactive atom models. Reagents
  selected there open the cabinet's amount controls for the selected vessel.
- The lab journal puts provenance and modelling limits behind disclosure icons
  and lets readers resize and collapse sections. The run guide can dock on any
  edge and collapse to its controls. At large text sizes, the account scrolls
  independently of the run controls.

## Periodic table and atomic models (2026-12-06)

The periodic table opens with all 118 elements by default. An element's detail panel opens
to its existing lab information and offers an Atomic model view alongside it. The model
includes a schematic Bohr diagram with optional motion, an interactive subshell configuration,
and a view of its valence electrons or related shell occupancies for transition metals. The configurations
follow [NIST SP 966 (June 2024)](https://www.nist.gov/system/files/documents/2024/06/25/NIST_periodictable_June24_iupac.pdf).
The app labels the theoretical configurations of elements 109–118.
Choosing a reagent from an element opens its amount controls in the cabinet.
The cabinet shows the target vessel capacity and dispenses on confirmation.

The same panel offers comparisons between two pinned neutral atoms, charge-state
comparisons for eight elements, and a rotatable teaching model of orbital angular
shapes and phases. The flame-colour challenge remembers predictions while the
reader runs the three-salt companion lesson or the original flame-colour series.
Its wavelength markers are generated from the existing engine emission table and
show line positions without intensities.

The first-ionization-energy view uses neutral spectra from the
[NIST Atomic Spectra Database 5.12](https://physics.nist.gov/cgi-bin/ASD/ie.pl?spectra=H-Og+i&units=1&at_num_out=on&sp_name_out=on&unc_out=on&e_out=0).
It retains NIST's evaluated, theoretical and semi-empirical distinctions and shows
elements 109–118 as gaps in this dataset. The existing pinned comparison includes
the energy when this view is enabled.

## Bench timeline tools (2026-12-06)

A magnifying glass opens the reaction microscope from the vessel. On a
vessel with several solids it opens a chooser. The individual drawn solid
also opens its microscope view. The particle
census follows the timeline. A precipitation event is linked by species and
vessel to its own net ionic equation when the solver provided one, as in the
silver-and-salt lesson. From a later step the microscope can jump back to the
recorded precipitation.

The timeline’s titration comparison takes a sample at the selected step and runs
two concentrations with the same titrant, dose size and target pH. Both runs use
the current engine and its safety screen on copies of the sample bench. The
curves share axes and show each run's endpoint status. The live bench and its
history and quest progress are independent of these trials.

## Bench and desktop menus (2026-12-06)

The bench has one Menu at touch and desktop widths. It offers opening and
appending files, Save and Save As, saving and sharing sessions, and notebook
export, sharing and printing. The macOS menu bar uses the same bench actions.
Its Edit menu includes text editing and separate bench history actions. View
opens the existing bench panels. Lab opens the Research Library, its Guided
Lessons section, the periodic table, journal report, Studies and command line.
The application menu and the bench Menu both open About, which includes the
publisher notice, build information, credits and bundled offline licences.
Document and figure dialogs use the theme's backdrop. Ionization-energy
bands adapt to light, dark and high-contrast modes, while flame wavelength
markers retain their reference colours.
Charts and result cards each provide one export surface for SVG, PNG and
sharing. The iOS shell opens the system share and print sheets, verified on an
iPadOS 26.3.1 simulator.
The journal heading's ellipsis opens its views, note, report and export
actions. The bench toolbar's confirmed clear empties the active bench and
journal, including notes, report, saved studies and the current lesson.
The notebook flows across printed pages at its content height, including when
the journal pane is closed. Chromium PDF checks cover both a short notebook
and a 150-entry notebook.

### Portable sessions and Studies

Open prepares a fresh bench with the current engine and replaces the active bench
only after successful replay. Append to Current Bench executes a lab script on
the existing bench. A portable `.kerolab` file carries the command history, timeline
cursor, detail register, learner notes, and bench layout. Editable `.lab` scripts
remain available from the menu. The Apple bundles declare both document types for
opening from Finder and Files.

On macOS, the file commands open the system Open and Save panels, plus the
system sharing and printing controls. After saving a lab script to a selected
destination, Save reuses it until the file destination or bench changes.

Studies varies titrant concentration at a fixed timeline step and records the
engine’s endpoint volume for each trial. The chart plots reached endpoints.
The CSV also records trials with no endpoint and includes the sample and dose
settings.

The web suite and a Chromium exercise with a simulated native transport cover
the File menu, refused replacement, append, session download, and study CSV.
Tauri 2.13 and Tao 0.38 supply the initial scene's URLs through the same
event used for files opened while the app is running. The iOS bundle accepts
open-in-place URLs from Files and reads the document into the bench. Saving
uses the app's explicit export commands. A local `.lab` launched the app and
loaded its bench on the iPadOS 26.3.1 simulator. When Files requests a new
scene during a session, the current bench window moves into that scene and
the previous scene closes after the move. The simulator also opened a
`.kerolab` while the bench was running and confirmed the selected filename
after replacement. Finder delivery and access through other file providers
still need packaged verification.
[Upstream iOS scene fix](https://github.com/tauri-apps/tao/pull/1376).

### Guided lab reports and saved studies (2026-12-06)

The strong-acid/strong-base titration lesson opens the report editor inside the
existing bench journal. A report stores a prediction, pinned timeline evidence, an optional saved study,
and an explanation. The notebook's Print and Share commands include the report.
The printed study includes its chart and trial table. Portable `.kerolab`
sessions carry report and study data and still open files produced before these
fields were added.

The Research Library contains Guided Lessons alongside the shared catalog
for examples, published experiments and answered questions. Guided Lessons
shows the next investigation, district unlocks and completion counts. An
active lesson can be resumed from the top of the library, with its current
step, bench and recent evidence intact after restarting the app. Catalog
cards continue to use their existing lesson, quest and sandbox actions.
Starting a scripted experiment or reviewed question from Story opens it in
Sandbox. The run carries the selected prediction and checks the restored
Sandbox bench before making changes. Native bundles include the quest index
used by quest-backed Library cards.
The campus opens one Research Library. Its Starter filter finds the same
beginner experiments from inside the Library. Every scripted Codex experiment
asks for a prediction and compares it with the run's expected outcomes.
The campus presents Discovery Wing, Research Library and Open Bench as
equal-width cards, stacked on narrow screens.
The public question index contains the 436 runnable reviewed questions.
Refusals and unanswered prompts remain in the internal coverage corpus.
The browser reads typed event details and step measurements for those checks,
including phase transitions, cell voltages, and conductivity.

Vessels show computed gas release as bubbles, surface ripples and, for vigorous
releases, droplets. Gas intensity uses the reported pressure and temperature.
Ripples and droplets begin when their bubble reaches the surface.
The three-beaker peroxide run gives each vessel the same
amount of virtual foam stabilizer. The control barely changes, manganese dioxide
produces a small head, and catalase produces a cascade sized by the engine's
overflow result. Foam follows the sides and spreads where the cascade reaches
the bench. The Library scrolls the overflowing vessel into view and gives
the last animated step time before showing how much peroxide each vessel retained.
Reduced-motion mode keeps the final foam and overflow visible. The pour arrow
points from the source lip to the receiving mouth. A coloured stream follows the
tilting lip and falls through the receiving mouth to the liquid surface, where
it makes two ripples. Stream width follows the accepted transfer fraction.
Reduced-motion mode keeps the directional arrow visible.
The latest result card can replay bubbling, foam, precipitation, dissolution and transfer
animations on the current bench. Replaying a visual effect leaves the engine,
journal and timeline at the same step. Precipitate grains form at different
depths, then settle to the base of the vessel. Their size and colour use the
computed amount and the product's appearance when available.
Dissolving grains shrink at different depths. Settling moves grains downward
according to the reported travel and separated fraction. Stirring lifts grains
from the bed into the liquid when the solid's settled fraction decreases. Both
effects can be replayed. The bench blends between computed liquid colours, with
immediate updates in reduced-motion mode.
Warming and cooling play directional sweeps inside the liquid from the
engine's before-and-after temperatures. The sweeps can be replayed. Reduced
motion keeps the direction marker. Frost appears during freezing or below the
liquid's modelled freezing point.
Freezing and melting animate the affected layer from its previous height to
the final solid bed shown by the engine. The result card names the phase change
and lets you replay it. Reduced motion shows the final bed immediately.
Dew beads and runoff scale with the estimated film on the outside of the glass.
Inside the vessel, condensation droplets scale with reported moles and fall
to the liquid surface. Boiling bubbles and open-vessel plumes scale with the
reported vapour transfer. The result card can replay those transfers.
Animation intensity uses the engine's reported amount, rate, or scene geometry
as available. When an event supplies an amount without a rate, playback timing
is illustrative.
Electrolysis shows current on the leads and bubbles at the immersed electrode
where each gas was reported. Relative bubble counts follow the amounts at the
two poles. Deposited metal grows on the immersed cathode using the reported
amount, including on runs that also produce gas.
Emulsification shows oil dispersing from the upper layer. During a computed
separation, droplets return to that layer as its boundary moves and the
mixture clears. The display compresses the elapsed time using the model's
half-life and the recorded endpoints. Both transitions can be replayed.
A centrifuge cutaway shows particles moving along the radial tube by the
distance and direction the model reports. The outward and inward ends collect
different populations as applicable. Rotor playback follows the reported RPM
on a slowed display, and replay leaves the sample state and journal unchanged.
Distillation shows vapour entering the condenser, liquefied condensate
leaving it, and drops landing in the receiving vessel. The displayed cut
sets the number and size of the markers. The solver supplies the amount,
temperature range and stage count. The playback is illustrative and replayable.
Filtration shows suspended particles collecting on the paper and filtrate
falling vertically into the receiver. The source liquid volume scales the
drops, and the engine's suspended inventory sets the paper residue. The
result can be replayed. A dry source produces no filtrate animation.
The separatory funnel draws the two liquid layers from their computed
volumes. The lower layer drains through the stopcock to the receiving
surface while the upper layer descends and stays in the funnel. Playback
uses schematic timing and can be replayed from the result card.
Liquid–liquid extraction animates the final split of each displayed solute
between water and the extracting solvent. A tick marks the engine's
equal-solvent-budget one-stage comparison when it is available. Solutes the
engine retains entirely in water show no solvent share. The animation and
journal distinguish a nearly complete extraction from 100% transfer. Replay
leaves the computed state and journal unchanged.

The lesson guide can dock above, below, to the left or to the right of the
workspace. The bench and guide occupy separate space, and the guide scrolls
when its contents exceed that space. The selected edge is remembered on the
device.

The Research Library's run guide also docks on any of the four edges, with
its own saved position. It opens compact, retaining the current command and
run controls. Expanding it shows the step's guidance and engine output.
Step results use the journal's warning and solver-source controls. The source
button opens the same provenance dialog for the recorded step and vessel.
The detailed solver chain uses readable model names and an information button
on each row. Opening a row shows what the model handles and the engine's
reason for declining, when available. Model failures remain visible in the list.
The supply cabinet uses two-line reagent rows with a single information or
warning control. The Filters dropdown beside Reagents and Equipment holds
the phase and chemical-family filters. Substance panels explain their
individual safety tags and show further registry details on demand.
The cabinet suggests working concentrations for common acids, bases and
peroxide, and smaller doses for concentrated bottles. Water doses scale
with vessel capacity. Tap and drag share the same starting dose.
[OSHA hazard classification guidance](https://www.osha.gov/hazcom/appendix-b)
covers the physical hazards described by the cabinet.
The Equipment panel opens from the bench or the supply cabinet. Its first
shelf adds beakers, Erlenmeyer flasks, test tubes, measuring cylinders and
crucibles. The bench menu opens the same About dialog as the macOS app menu.
The journal puts a collapsed source disclosure next to the result that
introduced a solver route at every detail level. The disclosure opens the
existing provenance drawer for that step and vessel. Safety and model-limit
warnings open with a triangle the same size as the source button. The journal
menu copies or saves the full Markdown record, including collapsed warnings.
The latest-result card identifies partial results and withholds a phase amount
when the reported model boundary makes it unsupported. After a multi-step
script, the card shows the latest substantive step. Its source button opens
the evidence recorded at that step for the vessel shown on the card. Wrapped journal
rows keep their full height, and equations wrap inside the latest-result card.
Journal dividers can resize the vessel details, latest result, report and
observations with pointer or keyboard controls. The sections can fold
individually, and the device remembers the chosen sizes. Printing keeps
the full journal even when observations are folded on screen.
Vessel details put the microscope timeline and its precipitation jump in one
row. Measurement shortcuts use labeled icons, and particles, gas tests and
computed state open on demand inside a single scroll region.
Experiment verdicts combine the event checks with comparisons at authored
checkpoints. Species comparisons use the engine's stored inventory, including
the four final calcite amounts in the carbonate feed-order experiment.
The card is available at every detail level. All equipment entries have portraits,
including the pH meter and Geiger counter. The live gas-volume meter shows
a graduated syringe, moving plunger and a numeric reading.
The animated liquid canvas follows the vessel's HTML layout. This keeps
WebKit from rendering a pale rectangle offset from the liquid during mixing
and precipitation.
Curated reaction commands are available to scripts and the command line.

Studies can sweep titrant concentration or the volume added per dose. A saved
study records the settings, sample history and cursor, and every trial's reported
endpoint status. The results can be inspected and exported after reopening the
session. Returning to the recorded timeline step makes the study repeatable
when the session still contains the original sample history.
Two saved studies that vary the same setting can share an endpoint chart.
Each study still shows its own sample, settings and trial table, including
trials that did not produce an endpoint volume.

The [Apple document test runner](../tools/apple-documents/README.md) exercises
the Files and Launch Services workflows against a packaged app. The web replay
also covers cancelling a replacement and reopening a downloaded session.

## Release v0.1.7 (2026-11-23)

- GitHub release [v0.1.7](https://github.com/CrispStrobe/kerotakis/releases/tag/v0.1.7) published (latest): AppImage, deb, universal dmg, x64 setup.exe, msi (tag `0f4ebc1b`), plus signed Android `Kerotakis_0.1.7_universal.apk` / `.aab` built from main `52de0b69` (version 0.1.7). APK (v2) and AAB certificate SHA-256 `55940a57…d345` = `ANDROID_RELEASE_CERT_SHA256`, checked in the workflow and independently.
- Android pipeline fixes: #902 Python 3.12 + lint follows `tauri android/ios build`; #903 release signingConfig + certificate verification step; #904 one pinned NDK + cache key; #905 Gradle script fix.
- Production `/api/health` revision `0f4ebc1b` (= tag). GitHub Pages deployed from `0f4ebc1b`.
- TestFlight: iOS build 7 / macOS build 6 (0.1.7) VALID, assigned to Internal Testers and Public Beta; external beta review WAITING_FOR_REVIEW for both.

## Production and qualification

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

Production is `731931f090e3bc41059d0aef98ae64ca0223138b`. The [working catalog](https://github.com/CrispStrobe/kerotakis/blob/audit/systematic-chemistry-20261002/audits/working-experiments-20261114-pr881-reviewed-fo002.json)
has **414 entries and 414 distinct catalog IDs**, representing **410 unique originals out of the fixed
468**; **58 remain**. Four entries are from the separate supplied-reactions corpus and are outside
that denominator. These are reviewed historical qualifications, not a uniform replay on the latest
release. The goal is now to qualify the remaining originals without treating unsupported chemistry
or a successful process exit as a scientific pass.

## Rounds 4 and 5 — PR881 pending acceptance

[PR881](https://github.com/CrispStrobe/kerotakis/pull/881) is ready with auto-merge enabled. The previous head failed preflight on two stale Cu₂O coverage tables and native codex lint on two stale magnesium temperature claims; the successor regenerates the tables and corrects the claims using an independently checked phase-aware enthalpy balance. Hosted thermal, codex lint and coverage checks pass; the updated export snapshot is being retested. It has not merged or deployed; the production identity above remains current. Its first failing head is `bb168622`: six starch display names lack German translations,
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
