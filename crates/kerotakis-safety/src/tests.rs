//! Unit tests for `kerotakis-safety`.

use crate::exposure::push_unique;

fn finding(rule: &str, hazard: &str) -> ExposureFinding {
    ExposureFinding {
        severity: Severity::Danger,
        rule: rule.to_string(),
        hazard: hazard.to_string(),
        real_world: "somewhere real".to_string(),
        species: ["A".to_string(), "B".to_string()],
        locations: ["v1".to_string(), "v1".to_string()],
    }
}

#[test]
fn two_rules_wording_a_hazard_the_same_way_both_survive() {
    // The case that used to lose one silently. Deduplicating on the
    // SENTENCE meant a rule whose wording matched another's was dropped,
    // and the thing dropped was a safety warning nobody saw go.
    let mut findings = Vec::new();
    push_unique(
        &mut findings,
        finding("acid-metal-hydrogen", "this gives off a flammable gas"),
    );
    push_unique(
        &mut findings,
        finding("acid-carbonate-co2", "this gives off a flammable gas"),
    );
    assert_eq!(
        findings.len(),
        2,
        "one rule's warning was suppressed by another's wording"
    );
}

#[test]
fn the_same_rule_twice_is_still_one_finding_however_it_is_worded() {
    let mut findings = Vec::new();
    push_unique(
        &mut findings,
        finding("bleach-ammonia-chloramine", "chloramine gas"),
    );
    push_unique(
        &mut findings,
        finding("bleach-ammonia-chloramine", "reworded, same rule"),
    );
    assert_eq!(findings.len(), 1);
}

#[test]
fn every_incompatibility_rule_id_is_unique_so_it_can_be_the_key() {
    // Deduplicating by id is only sound while ids identify rules. This
    // is the invariant that makes the line above correct, so it is
    // checked rather than assumed.
    let mut seen = std::collections::BTreeSet::new();
    for rule in INCOMPATIBLE.iter().map(|inc| inc.rule) {
        assert!(
            seen.insert(rule),
            "duplicate incompatibility rule id: {rule}"
        );
    }
    assert!(seen.len() >= 4, "the matrix looks empty: {}", seen.len());
}

#[test]
fn no_two_rules_share_hazard_wording_today() {
    // Not required for correctness any more — it is required for the
    // claim that switching the key changed no behaviour. If this ever
    // fails, the switch is what stopped a warning being lost.
    let mut byword = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    for inc in INCOMPATIBLE {
        byword.entry(inc.hazard).or_default().push(inc.rule);
    }
    let shared: Vec<_> = byword.iter().filter(|(_, rules)| rules.len() > 1).collect();
    assert!(shared.is_empty(), "rules sharing wording: {shared:?}");
}

use crate::*;
use kerotakis_core::*;

fn vessel_with(keys: &[&str]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "test");
    for k in keys {
        v.deposit(SpeciesId::new(k), Moles(0.1), Phase::Liquid);
    }
    v
}

/// Every hazard sentence the matrix can raise has German.
///
/// The other half of `kerotakis-core/tests/i18n_coverage.rs`, which
/// cannot walk this table: `INCOMPATIBLE` is private to this crate,
/// so the only place that can enumerate it is a unit test inside it.
///
/// These two strings are the most important prose in the app to not
/// leave in English — they say what the danger is and why it matters
/// outside the simulation — and they are looked up by their English
/// text, so a new row added without German warns a German reader in a
/// language they may not read. Nothing reports it: `localize_event`
/// returns the English unchanged, which is indistinguishable from a
/// sentence somebody chose to leave alone.
#[test]
fn every_incompatibility_warns_in_german() {
    let de = kerotakis_core::Locale::parse("de");
    let mut missing: Vec<String> = Vec::new();
    for rule in INCOMPATIBLE {
        if de.lookup(&format!("hazard.{}", rule.hazard)).is_none() {
            missing.push(format!("[hazard] \"{}\"", rule.hazard));
        }
        if de
            .lookup(&format!("real_world.{}", rule.real_world))
            .is_none()
        {
            missing.push(format!("[real_world] \"{}\"", rule.real_world));
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "{} hazard sentence(s) have no German. Add each to \
         crates/kerotakis-core/i18n/de.toml:\n  {}",
        missing.len(),
        missing.join("\n  ")
    );
}

/// …and so does every hazard sentence written OUTSIDE the matrix.
///
/// The test above walks `INCOMPATIBLE`, which is the right inventory
/// for the nine rules that are rows in it and no inventory at all for
/// the two that are not. `water-reactive-slaking` and
/// `liquid-nitrogen-handling` are constructed inline, and the blind
/// spot was exactly the size of the bug: slaking happened to have
/// German, liquid nitrogen happened not to, and no test could tell
/// them apart. A German learner met the one Danger-severity rule about
/// a cryogen as a German `real_world` sentence wrapped around an
/// English `hazard` clause.
///
/// So this reads the file instead. Every `hazard:` and `real_world:`
/// literal is a sentence somebody will see, wherever it was written,
/// and the source is the only inventory that includes the ones nobody
/// remembered to put in a table.
#[test]
fn every_hazard_sentence_in_this_file_has_german() {
    const WHOLE_LIB: &str = include_str!("lib.rs");
    const EXPOSURE_SRC: &str = include_str!("exposure.rs");
    // Stop at this module. Its fixtures say "somewhere real", which is
    // not a sentence anyone reads and not one anybody should translate.
    let lib_prod = match WHOLE_LIB.find("\n#[cfg(test)]") {
        Some(cut) => &WHOLE_LIB[..cut],
        None => WHOLE_LIB,
    };
    let source = format!("{lib_prod}\n{EXPOSURE_SRC}");
    let de = kerotakis_core::Locale::parse("de");
    let mut missing: Vec<String> = Vec::new();
    let mut found = 0usize;
    for (field, table) in [("hazard:", "hazard"), ("real_world:", "real_world")] {
        let mut rest = source.as_str();
        while let Some(at) = rest.find(field) {
            rest = &rest[at + field.len()..];
            let head = rest.trim_start();
            // Only a literal. `hazard: rule.hazard.clone()` forwards
            // a sentence written somewhere else, and somewhere else is
            // where it gets checked.
            if !head.starts_with('"') {
                continue;
            }
            let body = &head[1..];
            let Some(end) = body.find('"') else { continue };
            let sentence = &body[..end];
            // `.to_string()` is what marks a sentence written HERE.
            // The matrix's own rows are `&'static str` fields and have
            // no such call, which is exactly right: they are covered
            // by the test above, from the table, and counting them
            // twice would only make this one's arithmetic lie about
            // what it is guarding.
            if !body[end + 1..].trim_start().starts_with(".to_string()") {
                continue;
            }
            found += 1;
            if de.lookup(&format!("{table}.{sentence}")).is_none() {
                missing.push(format!("[{table}] \"{sentence}\""));
            }
        }
    }
    assert!(
        found >= 4,
        "only {found} hazard sentence(s) found in the source — the shape \
         they are written in must have changed, and this gate is now \
         checking nothing"
    );
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "{} hazard sentence(s) written outside the matrix have no German. \
         Add each to crates/kerotakis-core/i18n/de.toml:\n  {}",
        missing.len(),
        missing.join("\n  ")
    );
}

// ── existing tests ────────────────────────────────────────────

#[test]
fn bleach_and_ammonia_warns_and_proceeds() {
    let v = vessel_with(&["water", "NaOCl", "NH3"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn { hazard, .. } => assert!(hazard.contains("chloramine")),
        other => panic!("expected Warn, got {other:?}"),
    }
}

#[test]
fn bleach_and_acid_warns() {
    let v = vessel_with(&["NaOCl", "HCl"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn { hazard, .. } => assert!(hazard.contains("chlorine")),
        other => panic!("expected Warn, got {other:?}"),
    }
}

#[test]
fn exposed_material_is_assessed_across_locations_with_precise_sources() {
    let bleach = vessel_with(&["water", "NaOCl"]);
    let acid = vessel_with(&["HCl"]);
    let findings = assess_exposures([("bench", &bleach), ("tray", &acid)]);

    let chlorine = findings
        .iter()
        .find(|finding| finding.hazard.contains("chlorine"))
        .expect("cross-location chlorine hazard");
    assert_eq!(chlorine.severity, Severity::Danger);
    assert_eq!(chlorine.species, ["NaOCl", "HCl"]);
    assert_eq!(chlorine.locations, ["bench", "tray"]);
}

#[test]
fn exposure_findings_round_trip_for_save_and_notebook_evidence() {
    let lime = vessel_with(&["CaO"]);
    let water = vessel_with(&["water"]);
    let finding = assess_exposures([("new spill", &lime), ("old spill", &water)])
        .into_iter()
        .next()
        .expect("water-reactive finding");

    assert_eq!(finding.species, ["CaO", "water"]);
    let encoded = serde_json::to_string(&finding).expect("serialize finding");
    let decoded: ExposureFinding = serde_json::from_str(&encoded).expect("restore finding");
    assert_eq!(decoded, finding);
}

#[test]
fn acid_and_base_is_allowed() {
    let v = vessel_with(&["water", "HCl", "NaOH"]);
    assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
}

#[test]
fn benign_mixtures_pass() {
    let v = vessel_with(&["water", "NaCl", "AgNO3"]);
    assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
}

// ── CAP-11 new rules ──────────────────────────────────────────

#[test]
fn permanganate_and_ethanol_warns() {
    let v = vessel_with(&["KMnO4", "ethanol"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("oxidizer"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
}

#[test]
fn peroxide_and_isopropanol_warns() {
    let v = vessel_with(&["H2O2", "isopropanol"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("flammable"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
}

#[test]
fn peroxide_and_hexane_warns() {
    let v = vessel_with(&["H2O2", "hexane"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("flammable"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
}

#[test]
fn chlorine_and_hydrogen_warns() {
    let v = vessel_with(&["Cl2", "H2"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("explosion"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
}

#[test]
fn oxidizer_and_reducing_agent_warns() {
    let v = vessel_with(&["KMnO4", "Na2SO3"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("violent"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
}

#[test]
fn acid_and_metal_warns() {
    let v = vessel_with(&["HCl", "Mg"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Caution);
            assert!(hazard.contains("hydrogen"));
        }
        other => panic!("expected Caution, got {other:?}"),
    }
}

#[test]
fn acid_and_carbonate_warns() {
    let v = vessel_with(&["HCl", "CaCO3"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Caution);
            assert!(hazard.contains("carbonate"));
        }
        other => panic!("expected Caution, got {other:?}"),
    }
}

/// Dissolved carbonate at the level room air leaves in water stays in
/// solution when acidified: no fizz hazard (sweep S7).
#[test]
fn acid_in_water_with_trace_dissolved_carbonate_does_not_fizz() {
    let mut v = Vessel::new(VesselId(0), "test");
    v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
    v.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
    v.deposit(SpeciesId::new("CO3-2"), Moles(1e-6), Phase::Aqueous);
    if let SafetyVerdict::Warn { rule, .. } = ReactiveGroupScreen.assess(&v) {
        assert_ne!(rule, "acid-carbonate-co2");
    }
}

/// Dissolved carbonate above what 50 mL can hold as CO2 at 1 atm still
/// warns, as does a solid carbonate however small.
#[test]
fn acid_with_dissolved_carbonate_above_henry_floor_still_fizzes() {
    let mut v = Vessel::new(VesselId(0), "test");
    v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
    v.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
    v.deposit(SpeciesId::new("CO3-2"), Moles(0.01), Phase::Aqueous);
    assert!(matches!(
        ReactiveGroupScreen.assess(&v),
        SafetyVerdict::Warn { ref rule, .. } if rule == "acid-carbonate-co2"
    ));
    let mut solid = Vessel::new(VesselId(1), "test");
    solid.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
    solid.deposit(SpeciesId::new("HCl"), Moles(0.02), Phase::Liquid);
    solid.deposit(SpeciesId::new("CaCO3"), Moles(1e-6), Phase::Solid);
    assert!(matches!(
        ReactiveGroupScreen.assess(&solid),
        SafetyVerdict::Warn { ref rule, .. } if rule == "acid-carbonate-co2"
    ));
}

#[test]
fn acid_and_sulfide_warns_of_hydrogen_sulfide() {
    let v = vessel_with(&["water", "Na2S", "HCl"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity,
            rule,
            hazard,
            ..
        } => {
            assert_eq!(rule, "acid-sulfide-h2s");
            assert_eq!(severity, Severity::Danger);
            assert!(hazard.contains("hydrogen sulfide"));
        }
        other => panic!("expected Danger, got {other:?}"),
    }
    // The booking ion carries the same row as the bottle.
    assert!(groups("HS-").contains(&ReactiveGroup::Sulfide));
}

#[test]
fn sulfide_alone_or_sulfate_with_acid_does_not_raise_h2s() {
    let raised = |keys: &[&str]| {
        assess_exposures([("vessel", &vessel_with(keys))])
            .iter()
            .any(|finding| finding.rule == "acid-sulfide-h2s")
    };
    assert!(!raised(&["water", "Na2S"]), "sulfide alone");
    assert!(
        !raised(&["water", "Na2SO4", "HCl"]),
        "sulfate is not sulfide"
    );
    assert!(raised(&["water", "Na2S", "HCl"]));
}

#[test]
fn a_fluoride_warns_with_any_acid_and_with_nothing_else() {
    let raised = |keys: &[&str]| {
        assess_exposures([("vessel", &vessel_with(keys))])
            .into_iter()
            .any(|f| f.rule == "acid-fluoride-hf" && f.severity == Severity::Danger)
    };
    for salt in ["LiF", "NaF", "KF", "NH4F", "CaF2", "F-", "HF"] {
        assert!(raised(&["water", salt, "HCl"]), "{salt}");
        assert!(!raised(&["water", salt, "NaOH"]), "{salt}");
    }
    assert!(!raised(&["water", "NaCl", "HCl"]));
}

#[test]
fn hydrofluoric_acid_is_toxic_and_corrosive() {
    let (labels, assessed) = hazard_assessment("HF");
    assert!(assessed);
    assert_eq!(labels, ["toxic", "corrosive"]);
}

/// D9 (2026-12-01 sweep): sodium in water is told about sodium, and
/// quicklime keeps its own sentence.
#[test]
fn water_reactive_real_world_text_names_the_substance() {
    let real_world = |keys: &[&str]| {
        assess_exposures([("vessel", &vessel_with(keys))])
            .into_iter()
            .find(|finding| finding.rule == WATER_REACTIVE_SLAKING.rule)
            .map(|finding| finding.real_world)
            .unwrap()
    };
    let sodium = real_world(&["Na", "water"]);
    assert!(
        sodium.contains("sodium") && !sodium.contains("Quicklime"),
        "{sodium}"
    );
    let lime = real_world(&["CaO", "water"]);
    assert!(lime.contains("Quicklime"), "{lime}");
}

#[test]
fn quicklime_and_water_warns() {
    let v = vessel_with(&["CaO", "water"]);
    match ReactiveGroupScreen.assess(&v) {
        SafetyVerdict::Warn {
            severity, hazard, ..
        } => {
            assert_eq!(severity, Severity::Caution);
            assert!(hazard.contains("water"));
        }
        other => panic!("expected Caution, got {other:?}"),
    }
}

#[test]
fn all_inert_species_allow() {
    let v = vessel_with(&["water", "NaCl", "KCl", "CaCl2", "phenolphthalein", "N2"]);
    assert_eq!(ReactiveGroupScreen.assess(&v), SafetyVerdict::Allow);
}

#[test]
fn liquid_nitrogen_has_separate_handling_hazards_and_warns() {
    assert!(groups("liquid_nitrogen").is_empty());
    let (labels, assessed) = hazard_assessment("liquid_nitrogen");
    assert!(assessed);
    assert_eq!(labels, vec!["cryogen", "asphyxiant"]);
    let v = vessel_with(&["liquid_nitrogen"]);
    assert!(matches!(
        ReactiveGroupScreen.assess(&v),
        SafetyVerdict::Warn { rule, .. } if rule == "liquid-nitrogen-handling"
    ));
}

#[test]
fn liquid_nitrogen_warning_precedes_bench_mutation_events() {
    use kerotakis_core::{
        Bench, CuratedEquilibrator, Event, MixingEquilibrator, Moles, Operator,
        PhaseRouteEquilibrator, SolverStack, SpeciesId, VesselId,
    };

    let mut bench = Bench::new();
    let mut solvers = SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(CuratedEquilibrator),
        Box::new(PhaseRouteEquilibrator),
    ]);
    let events = bench
        .step_with(
            Operator::Add {
                vessel: VesselId(0),
                species: SpeciesId::new("liquid_nitrogen"),
                moles: Moles(1.0),
                at: None,
            },
            &mut solvers,
            &ReactiveGroupScreen,
        )
        .expect("virtual cryogen addition proceeds after warning");

    assert!(matches!(
        events.first(),
        Some(Event::HazardWarning { rule, .. }) if rule == "liquid-nitrogen-handling"
    ));
    assert!(bench
        .vessel(VesselId(0))
        .unwrap()
        .contents
        .iter()
        .any(|portion| portion.species.0 == "liquid_nitrogen" && portion.moles.0 > 0.0));
}

#[test]
fn every_emitted_rule_has_final_screen_metadata() {
    // Enumerate rule ids written in the non-test source rather than
    // trusting a list: a new `rule: "..."` without metadata fails here.
    const WHOLE_LIB: &str = include_str!("lib.rs");
    const EXPOSURE_SRC: &str = include_str!("exposure.rs");
    let lib_prod = &WHOLE_LIB[..WHOLE_LIB.find("\n#[cfg(test)]").unwrap()];
    let source = format!("{lib_prod}\n{EXPOSURE_SRC}");
    let metadata = rule_metadata();
    let mut ids: Vec<&str> = metadata.iter().map(|meta| meta.rule).collect();
    ids.sort_unstable();
    let before = ids.len();
    ids.dedup();
    assert_eq!(before, ids.len(), "duplicate rule metadata: {ids:?}");
    let mut emitted = Vec::new();
    let mut rest = source.as_str();
    while let Some(at) = rest.find("rule: \"") {
        rest = &rest[at + "rule: \"".len()..];
        let end = rest.find('"').unwrap();
        emitted.push(&rest[..end]);
    }
    assert!(emitted.len() >= 11, "rule literals not found: {emitted:?}");
    for rule in &emitted {
        assert!(
            metadata.iter().any(|meta| meta.rule == *rule),
            "rule {rule} has no final-screen metadata"
        );
    }
    for meta in &metadata {
        assert!(
            emitted.contains(&meta.rule),
            "metadata for unknown rule {}",
            meta.rule
        );
        if let FinalScreen::Exempt(reason) = meta.final_screen {
            assert!(
                !reason.trim().is_empty(),
                "{} exempt without reason",
                meta.rule
            );
        }
    }
    // The rule the old hand-written whitelist forgot.
    assert!(final_screened("liquid-nitrogen-handling"));
    assert!(!final_screened("no-such-rule"));
}

#[test]
fn final_screen_warns_on_newly_present_liquid_nitrogen_only() {
    let empty = vessel_with(&["water"]);
    let cryogen = vessel_with(&["water", "liquid_nitrogen"]);
    assert!(matches!(
        ReactiveGroupScreen.assess_equilibrated(&empty, &cryogen),
        SafetyVerdict::Warn { rule, .. } if rule == "liquid-nitrogen-handling"
    ));
    // Already present before equilibration: warned prospectively, not again.
    assert_eq!(
        ReactiveGroupScreen.assess_equilibrated(&cryogen, &cryogen.clone()),
        SafetyVerdict::Allow
    );
    // Boiled off entirely: nothing to warn about.
    assert_eq!(
        ReactiveGroupScreen.assess_equilibrated(&cryogen, &empty),
        SafetyVerdict::Allow
    );
}

// ── BRD-012.S02: the barium gate ──────────────────────────────

#[test]
fn soluble_barium_is_labelled_toxic_and_barite_is_not() {
    for key in ["BaCl2", "Ba(OH)2", "Ba+2"] {
        let (labels, assessed) = hazard_assessment(key);
        assert!(assessed, "{key} must carry a safety row");
        assert!(
            labels.contains(&"toxic"),
            "{key} must show as toxic on every shelf that shows hazards, got {labels:?}"
        );
    }
    // The precipitate is the form that is swallowed for a radiograph.
    let (labels, assessed) = hazard_assessment("BaSO4");
    assert!(assessed, "barite must still be assessed, not unknown");
    assert!(
        !labels.contains(&"toxic"),
        "the insoluble sulfate is not the toxic form: {labels:?}"
    );
}

#[test]
fn barium_hydroxide_is_a_strong_base_as_well() {
    let (labels, _) = hazard_assessment("Ba(OH)2");
    assert!(labels.contains(&"corrosive"), "{labels:?}");
    assert!(labels.contains(&"toxic"), "{labels:?}");
}

/// The GUI-080 safety-audit mission recognises hazards by these rule
/// ids (`outcomeMission.ts`), and they cross the locale boundary
/// untranslated. Renaming one silently breaks a shipped mission
/// contract — this test is the tripwire.
#[test]
fn rule_ids_are_stable_contract_surface() {
    let cases: &[(&[&str], &str)] = &[
        (&["NaOCl", "NH3"], "bleach-ammonia-chloramine"),
        (&["NaOCl", "NH4NO3"], "bleach-ammonia-chloramine"),
        (&["(NH4)2SO4", "ClO-"], "bleach-ammonia-chloramine"),
        (&["NaOH", "NH4Cl"], "ammonium-strong-base-ammonia"),
        (&["Ca(OH)2", "NH4+"], "ammonium-strong-base-ammonia"),
        (&["(NH4)2SO4", "OH-"], "ammonium-strong-base-ammonia"),
        (&["NaOCl", "HCl"], "bleach-acid-chlorine"),
        (&["KMnO4", "ethanol"], "oxidizer-flammable-liquid"),
        (&["HCl", "Mg"], "acid-metal-hydrogen"),
        (&["HCl", "CaCO3"], "acid-carbonate-co2"),
        (&["HCl", "Na2S"], "acid-sulfide-h2s"),
        (&["HCl", "NaF"], "acid-fluoride-hf"),
        (&["CaO", "water"], "water-reactive-slaking"),
    ];
    for (keys, expected) in cases {
        match ReactiveGroupScreen.assess(&vessel_with(keys)) {
            SafetyVerdict::Warn { rule, .. } => {
                assert_eq!(rule, *expected, "for {keys:?}");
            }
            other => panic!("expected a warning for {keys:?}, got {other:?}"),
        }
    }
}

#[test]
fn iron_iii_chloride_is_not_silently_harmless() {
    let (labels, assessed) = hazard_assessment("FeCl3");
    assert!(assessed);
    assert!(labels.contains(&"irritant"), "{labels:?}");
}

#[test]
fn sodium_sulfide_and_its_booking_ion_are_screened() {
    assert!(COVERED_KEYS.contains(&"Na2S"));
    assert!(COVERED_KEYS.contains(&"HS-"));
    let (labels, assessed) = hazard_assessment("Na2S");
    assert!(assessed);
    for label in ["corrosive", "reducing_agent", "toxic"] {
        assert!(labels.contains(&label), "{labels:?}");
    }
    assert!(groups("HS-").contains(&ReactiveGroup::ReducingAgent));
    assert!(!groups("HS-").contains(&ReactiveGroup::BaseStrong));
    for key in ["S-2", "H2S(aq)"] {
        assert!(COVERED_KEYS.contains(&key));
        assert!(groups(key).contains(&ReactiveGroup::Sulfide), "{key}");
        assert!(!groups(key).contains(&ReactiveGroup::FlammableGas), "{key}");
    }
}

#[test]
fn cuprite_has_explicit_matrix_coverage_without_false_soluble_or_metal_groups() {
    assert!(COVERED_KEYS.contains(&"Cu2O"));
    let row = groups("Cu2O");
    assert!(!row.contains(&ReactiveGroup::ToxicSoluble));
    assert!(!row.contains(&ReactiveGroup::ActiveMetal));
    // An empty compatibility row is a documented model gap, not a
    // general handling-safety or complete GHS assessment.
}

#[test]
fn totality_of_covered_keys() {
    let registry_keys: std::collections::HashSet<&str> = kerotakis_core::species::registry()
        .iter()
        .map(|s| s.key)
        .collect();
    let safety_keys: std::collections::HashSet<&str> = COVERED_KEYS.iter().copied().collect();

    let missing: Vec<&&str> = registry_keys.difference(&safety_keys).collect();
    assert!(
        missing.is_empty(),
        "registry species without safety row: {missing:?}"
    );

    let extra: Vec<&&str> = safety_keys.difference(&registry_keys).collect();
    assert!(
        extra.is_empty(),
        "safety rows for species not in registry: {extra:?}"
    );
}

// ── real_world names only what the rule guarantees ───────────────

/// The reason sentence must not name a reagent the beaker may not hold.
///
/// `oxidizer-reducer` used to say "Permanganate and sulfite solutions
/// react vigorously" over hydrogen peroxide and sodium sulfite, or
/// chlorine water and thiosulfate — a warning about two substances not
/// on the bench. The sentences are looked up by their exact English to
/// be translated, so they cannot carry the actual pair; each says what
/// is true of the whole group pair and names a substance only as an
/// example ("such as", "the classic demonstration", "the textbook
/// example", "the school version") or when the rule's group holds
/// nothing else (bleach for hypochlorite rows, quicklime for the
/// water-reactive row, whose only member is CaO).
#[test]
fn real_world_names_substances_only_as_examples_or_when_guaranteed() {
    const NAMED: &[&str] = &[
        "permanganate",
        "sulfite",
        "thiosulfate",
        "glycerol",
        "ethanol",
        "hydrogen and",
        "chlorine mixtures",
        "vinegar",
        "chalk",
        "baking soda",
        "caustic soda",
        "magnesium",
        "hydrochloric",
        "peroxide",
        "ammonia",
    ];
    const EXAMPLE: &[&str] = &[
        "such as",
        "classic demonstration",
        "textbook example",
        "school version",
        "ammonia-based",
    ];
    for inc in INCOMPATIBLE {
        let text = inc.real_world.to_lowercase();
        let framed = EXAMPLE.iter().any(|marker| text.contains(marker));
        for name in NAMED {
            assert!(
                !text.contains(name) || framed,
                "rule {} names \"{name}\" as though it were present: {}",
                inc.rule,
                inc.real_world
            );
        }
    }
    // Guaranteed-name rows: the group really is that one substance.
    assert!(groups("CaO").contains(&ReactiveGroup::WaterReactive));
    for key in ["NaOCl", "ClO-", "HClO"] {
        assert!(groups(key).contains(&ReactiveGroup::OxidizerHypochlorite));
    }
}

fn real_world_of(keys: &[&str]) -> Option<(String, String)> {
    match ReactiveGroupScreen.assess(&vessel_with(keys)) {
        SafetyVerdict::Warn {
            rule, real_world, ..
        } => Some((rule, real_world)),
        _ => None,
    }
}

/// The reported case: hypochlorous acid and sodium sulfite. Whatever
/// fires, it must not talk about permanganate.
#[test]
fn hypochlorous_acid_and_sodium_sulfite_do_not_mention_permanganate() {
    if let Some((rule, real_world)) = real_world_of(&["water", "HClO", "Na2SO3"]) {
        assert!(
            !real_world.to_lowercase().contains("permanganate"),
            "{rule} names permanganate over HClO + Na2SO3: {real_world}"
        );
    }
}

#[test]
fn oxidizer_reducer_without_permanganate_or_sulfite_names_neither() {
    for pair in [
        ["H2O2", "Na2SO3"],
        ["Cl2", "Na2S2O3"],
        ["H2O2", "KI"],
        ["KIO3", "ascorbic_acid"],
    ] {
        let (rule, real_world) = real_world_of(&pair).expect("oxidizer-reducer warns");
        assert_eq!(rule, "oxidizer-reducer", "{pair:?}");
        let lower = real_world.to_lowercase();
        assert!(!lower.contains("permanganate"), "{pair:?}: {real_world}");
        assert!(!lower.contains("sulfite"), "{pair:?}: {real_world}");
    }
}

/// Hypochlorite is classed apart from `OxidizerStrong`, so it needs its
/// own reducer row. Every hypochlorite key against every kind of
/// reducing agent warns under it, and the sentence names no reducer.
#[test]
fn hypochlorite_and_reducing_agents_warn() {
    for oxidant in ["NaOCl", "ClO-", "HClO"] {
        for reducer in ["Na2SO3", "Na2S2O3", "KI", "ascorbic_acid"] {
            let v = vessel_with(&["water", oxidant, reducer]);
            let finding = assess_exposures([("vessel", &v)])
                .into_iter()
                .find(|f| f.rule == "hypochlorite-reducer")
                .unwrap_or_else(|| panic!("{oxidant} + {reducer} warns"));
            assert_eq!(finding.severity, Severity::Caution, "{oxidant} + {reducer}");
            let lower = finding.real_world.to_lowercase();
            for absent in [
                "sulfite",
                "thiosulfate",
                "iodide",
                "ascorbic",
                "permanganate",
            ] {
                assert!(!lower.contains(absent), "{oxidant} + {reducer}: {lower}");
            }
        }
    }
    // Alone with the reducer, the first verdict is this rule.
    let (rule, _) = real_world_of(&["water", "NaOCl", "Na2SO3"]).expect("warns");
    assert_eq!(rule, "hypochlorite-reducer");
}

/// Negative control: bleach with a spectator salt raises no reducer rule.
#[test]
fn hypochlorite_without_a_reducer_does_not_warn_as_reducer() {
    for keys in [["water", "NaOCl", "NaCl"], ["water", "HClO", "Na2SO4"]] {
        let v = vessel_with(&keys);
        assert!(
            assess_exposures([("vessel", &v)])
                .iter()
                .all(|f| f.rule != "hypochlorite-reducer"),
            "{keys:?}"
        );
    }
}

/// Positive control: the real permanganate + sulfite pair still warns
/// under the same rule, with the generic sentence.
#[test]
fn permanganate_and_sulfite_still_warn_as_oxidizer_reducer() {
    let (rule, real_world) = real_world_of(&["KMnO4", "Na2SO3"]).expect("oxidizer-reducer warns");
    assert_eq!(rule, "oxidizer-reducer");
    assert!(real_world.contains("reducing agents"), "{real_world}");
}

#[test]
fn every_solid_carbonate_of_the_shelf_fizzes_with_acid() {
    let shelf = kerotakis_core::species::all_species();
    let solids = |held: bool| {
        shelf
            .iter()
            .filter(|d| d.standard_phase == kerotakis_core::species::Phase::Solid)
            // Malachite has its formula written as a sum, its key not.
            .filter(move |d| (d.formula.contains("CO3") || d.key.contains("CO3")) == held)
    };
    let silent: Vec<_> = solids(true)
        .filter(|d| !groups(d.key).contains(&ReactiveGroup::Carbonate))
        .map(|d| d.key)
        .collect();
    assert!(silent.is_empty(), "{silent:?}");
    for key in ["CaMg(CO3)2", "K2CO3", "FeCO3"] {
        assert!(groups(key).contains(&ReactiveGroup::Carbonate), "{key}");
    }
    // An oxalate or a formate is no carbonate.
    let wrong: Vec<_> = solids(false)
        .filter(|d| groups(d.key).contains(&ReactiveGroup::Carbonate))
        .map(|d| (d.key, d.formula))
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}
