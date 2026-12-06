# Kerotakis current state — 2026-11-21

Older checkpoints (2026-10-27/28 delivery, release acceptance, snapshot cleanup, earlier coverage
counts) moved to [HISTORY.md](../HISTORY.md#archived-status-and-handoff-entries-moved-2026-11-12).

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
