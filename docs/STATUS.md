# Kerotakis current state — 2026-11-21

**2026-11-14 reviewed delivery follow-through:** [Historical coverage](https://github.com/CrispStrobe/kerotakis/blob/14757d27a/audits/working-experiments-20261114-reviewed-sp012.json) is426/468 originals,42remaining,430catalog entries with all429 predecessor objects exact. [The actual predecessor failures and scoped review](https://github.com/CrispStrobe/kerotakis/blob/14757d27a/audits/pr882-reviewed-followups-20261114/README.md) preserve both platform artifacts and full original expectations. Only six lesson blocks and25 mass lines are updated;107 lesson blocks and every other scene line remain exact. Finite-owned-dose successor controls retain all genuine unsupported-stock/phase and atomic rollback cases and add strict signed-clock/overdraw checks. Runtime chemistry, routing and1e-10component/charge bounds are unchanged. Corrected-head full platform/preflight/fleet and successor-test execution remain required before readiness. Proper selector/floor guards passed on predecessor439 on both platforms, not on PR883; the zero-match filter earns no control credit. Historical qualifications do not depend on this delivery gate.

**2026-11-14 current coverage:** [The catalog](https://github.com/CrispStrobe/kerotakis/blob/15b63aacc/audits/working-experiments-20261114-reviewed-mo003.json) contains 428 entries representing **424/468 originals, 44 remaining**. [MO003 evidence](https://github.com/CrispStrobe/kerotakis/blob/15b63aacc/audits/mo003-finite-carbonate-owner-20261114/README.md) earns both unchanged original criteria at source `4aca6ecd1`, with all 427 predecessor objects preserved. Its 93 output hashes, 43 matched focused tests, full physical ledgers and 500-prompt check verify the source-specific qualification. The selector filter matched zero tests: correctly matched selector/floor controls and full applicable source/platform/fleet acceptance remain delivery gates. PR882 is the separate reviewed prerequisite; its active head and acceptance must be preserved. Earlier coverage figures below describe historical checkpoints.

Older checkpoints (2026-10-27/28 delivery, release acceptance, snapshot cleanup, earlier coverage
counts) moved to [HISTORY.md](../HISTORY.md#archived-status-and-handoff-entries-moved-2026-11-12).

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
