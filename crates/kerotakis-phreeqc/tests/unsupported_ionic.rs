//! Partial coverage must not become a pure-water answer for an unknown salt.
#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

#[test]
fn analytical_proton_and_hydroxide_are_not_unsupported_ionic_feeds() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    for reagent in ["HCl", "NaOH"] {
        for amount in [1e-6, 1e-4, 1e-2] {
            let mut v = Vessel::new(VesselId(0), "beaker");
            v.deposit(SpeciesId::new("water"), Moles(55.5), Phase::Liquid);
            v.deposit(SpeciesId::new(reagent), Moles(amount), Phase::Aqueous);
            for _ in 0..2 {
                let events = eq.equilibrate(&mut v).unwrap();
                assert!(v.solution.is_some());
                assert!(!events.iter().any(|e| matches!(e,
                    Event::NotYetModeled { what, .. }
                    if what.contains("ionic solute without an aqueous component mapping"))),
                    "represented {reagent} must not acquire a false missing-ion warning: {events:?}");
            }
        }
    }
}

/// The unrepresented ionic salt here is BORAX. It has been thiosulfate, then
/// sulfite, then iodate, and each move was this test doing its job: a subject
/// stops being one when the bench learns to place it. Boric acid and its first
/// anion are placed; the tetraborate that falls apart into them is not yet, and
/// it is the last salt of the registry without a role.
#[test]
fn unknown_ionic_feed_is_distinct_from_a_neutral_molecular_solute() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    for scale in [0.01, 0.1, 1.0, 10.0] {
        for acid in [0.0, 1e-4] {
            let mut v = Vessel::new(VesselId(0), "beaker");
            v.deposit(SpeciesId::new("water"), Moles(5.55 * scale), Phase::Liquid);
            v.deposit(
                SpeciesId::new("Na2B4O7"),
                Moles(0.001 * scale),
                Phase::Aqueous,
            );
            if acid > 0.0 {
                v.deposit(SpeciesId::new("HCl"), Moles(acid * scale), Phase::Aqueous);
            }
            assert!(eq.applies(&v));
            let events = eq.equilibrate(&mut v).unwrap();
            let (what, reason) = events
                .iter()
                .find_map(|event| match event {
                    Event::NotYetModeled {
                        what,
                        cause: ops::NotModelledCause::NotSpeciated,
                        reason: Some(reason),
                        ..
                    } if reason.key == "not-modeled.no-component-mapping" => Some((what, reason)),
                    _ => None,
                })
                .expect("an unmapped ionic feed must retain its typed coverage warning");
            assert_eq!(
                reason.slots,
                vec![("name".to_string(), Slot::term("species", "Na2B4O7"))],
                "canonical chemical identity belongs in the typed warning"
            );
            assert_eq!(*what, reason.render(i18n::Locale::EN));
            for (code, name) in [
                ("en", "sodium tetraborate"),
                ("de", "Natriumtetraborat"),
                ("fr", "tétraborate de sodium"),
            ] {
                let displayed = reason.render(i18n::Locale::parse(code));
                assert!(
                    displayed.starts_with(name) && !displayed.contains("Na2B4O7"),
                    "{code} must display the registered localized name: {displayed}"
                );
            }
            assert_eq!(
                v.solution.is_some(),
                acid > 0.0,
                "no pure-water pH for the unrepresented ionic mixture"
            );
            assert!(v
                .contents
                .iter()
                .any(|p| p.species.0 == "Na2B4O7" && (p.moles.0 - 0.001 * scale).abs() < 1e-12));
        }
        // The contrast this test is named for: a neutral molecular solute is
        // not accused of being an unmapped ion and does not prevent the
        // solvent's own autoionisation from being characterized.
        let mut sugar = Vessel::new(VesselId(0), "beaker");
        sugar.deposit(SpeciesId::new("water"), Moles(5.55 * scale), Phase::Liquid);
        sugar.deposit(
            SpeciesId::new("sucrose"),
            Moles(0.001 * scale),
            Phase::Aqueous,
        );
        let calls_before = eq.engine_calls();
        let events = eq.equilibrate(&mut sugar).unwrap();
        let solution = sugar.solution.as_ref().expect("water is characterized");
        assert!(solution.ph.is_finite());
        assert!(solution.ionic_strength.is_finite());
        assert_eq!(
            eq.engine_calls(),
            calls_before,
            "solvent-only characterization must remain a constant-time analytic evaluation"
        );
        assert!(
            !events.iter().any(|e| matches!(e,
                Event::NotYetModeled { what, .. }
                if what.contains("ionic solute without an aqueous component mapping"))),
            "a neutral solute is not an unmapped ion: {events:?}"
        );
        assert!(
            sugar
                .contents
                .iter()
                .any(|p| p.species.0 == "sucrose" && (p.moles.0 - 0.001 * scale).abs() < 1e-12),
            "and it is still all there"
        );
    }
}

#[test]
fn colorant_dye_ions_use_the_scoped_dye_boundary_not_missing_mapping() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    let mut v = Vessel::new(VesselId(0), "paper_sheet");
    v.deposit(SpeciesId::new("water"), Moles(0.55), Phase::Liquid);
    v.deposit(
        SpeciesId::new("indigo_carmine"),
        Moles(1e-5),
        Phase::Aqueous,
    );
    let events = eq.equilibrate(&mut v).unwrap();
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::NotYetModeled {
                reason: Some(reason),
                ..
            } if reason.key == "not-modeled.colorant-dye-ions"
        )),
        "the dye's colour/partition is curated even though its ions are not speciated: {events:?}"
    );
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::NotYetModeled { what, .. }
                if what.contains("ionic solute without an aqueous component mapping")
        )),
        "a curated colourant must not be reported as having no optical/partition model: {events:?}"
    );
}

#[test]
fn solvent_autoionisation_tracks_temperature_without_native_calls() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    let mut readings = Vec::new();
    for temperature in [273.15, 298.15, 323.15] {
        let mut vessel = Vessel::new(VesselId(0), "beaker");
        vessel.temperature = Kelvin(temperature);
        vessel.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
        let events = eq.equilibrate(&mut vessel).unwrap();
        // Plain water still needs no narrated REACTION. The one event it
        // earns is the routing announcement ruled in on 2026-09-18 —
        // which relation answered this beaker — and it is narration about
        // the answer rather than an answer.
        assert!(
            events
                .iter()
                .all(|e| matches!(e, Event::SolutionRouted { .. })),
            "plain water needs no narrated reaction: {events:?}"
        );
        let solution = vessel.solution.expect("liquid water is characterized");
        assert_eq!(solution.species.len(), 2);
        assert!((solution.species[0].molality - solution.species[1].molality).abs() < 1e-15);
        readings.push(solution.ph);
    }
    assert!((readings[0] - 7.47).abs() < 0.03, "0 C: {readings:?}");
    assert!((readings[1] - 7.00).abs() < 0.01, "25 C: {readings:?}");
    assert!((readings[2] - 6.63).abs() < 0.03, "50 C: {readings:?}");
    assert_eq!(eq.engine_calls(), 0);
}

#[test]
fn solvent_support_does_not_claim_mostly_organic_mixtures_as_chemistry() {
    let eq = PhreeqcEquilibrator::new().unwrap();
    let mut vessel = Vessel::new(VesselId(0), "beaker");
    // Representative post-esterification inventory: water exists, but the
    // liquid medium remains mostly organic and is outside the aqueous model.
    vessel.deposit(SpeciesId::new("water"), Moles(0.067), Phase::Liquid);
    vessel.deposit(SpeciesId::new("ethanol"), Moles(0.033), Phase::Liquid);
    vessel.deposit(SpeciesId::new("ethyl_acetate"), Moles(0.067), Phase::Liquid);
    vessel.deposit(SpeciesId::new("CH3COOH"), Moles(0.033), Phase::Aqueous);

    assert!(!eq.applies(&vessel));
    assert!(!eq.chemistry_applies(&vessel));
}

#[test]
fn solvent_characterization_preserves_honesty_for_unmodelled_spectators() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    let mut vessel = Vessel::new(VesselId(0), "beaker");
    vessel.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
    vessel.deposit(SpeciesId::new("PET"), Moles(0.001), Phase::Solid);
    let before = vessel.contents.clone();

    let support_events = eq.equilibrate(&mut vessel).unwrap();
    assert!(
        support_events
            .iter()
            .all(|e| matches!(e, Event::SolutionRouted { .. })),
        "solvent support state is not a narrated reaction: {support_events:?}"
    );
    let events = HonestyEquilibrator.equilibrate(&mut vessel).unwrap();

    assert!(
        vessel.solution.is_some(),
        "the water still has a solution state"
    );
    assert_eq!(
        vessel.contents, before,
        "a partial solve cannot relabel matter"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Inert { species, .. }
            if species.0 == "PET")),
        "the solvent answer must not silence the spectator's typed verdict: {events:?}"
    );
}

/// An indicator dye's ions are a scoped limitation, not a coverage warning
/// (2026-11-30). Methyl orange's sulfonate has no species in any vendored
/// database, so the dye is still unrepresented; but its colour is carried by
/// the indicator table from the solved pH, so the bench says which readings
/// leave it out instead of calling the whole solution incomplete. The rule
/// is the indicator table's membership, not the dye's name: any indicator
/// row follows it, and a non-indicator unmapped salt (borax, above) keeps the
/// warning.
#[test]
fn an_indicator_dye_is_a_scoped_limitation_not_an_unmapped_ion() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    for base in ["HCl", "NaOH"] {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
        v.deposit(SpeciesId::new(base), Moles(1e-3), Phase::Aqueous);
        v.deposit(SpeciesId::new("methyl_orange"), Moles(1e-6), Phase::Aqueous);
        let events = eq.equilibrate(&mut v).unwrap();
        assert!(
            !events.iter().any(|e| matches!(e,
                Event::NotYetModeled { reason: Some(r), .. }
                if r.key == "not-modeled.no-component-mapping")),
            "{base}: an indicator dye is not an unmapped-ion warning: {events:?}"
        );
        let reason = events
            .iter()
            .find_map(|e| match e {
                Event::NotYetModeled {
                    cause: ops::NotModelledCause::ModelBoundary,
                    reason: Some(r),
                    ..
                } if r.key == "not-modeled.indicator-dye-ions" => Some(r),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{base}: the scoped limitation is stated: {events:?}"));
        assert_eq!(
            reason.slots,
            vec![("name".to_string(), Slot::term("species", "methyl_orange"))]
        );
        for code in ["de", "fr"] {
            let shown = reason.render(i18n::Locale::parse(code));
            assert_ne!(shown, reason.render(i18n::Locale::EN), "{code}: {shown}");
        }
        assert!(v.solution.is_some(), "{base}: the represented pH is solved");
    }
}

/// D9 (2026-12-01 sweep): a titration states each limitation once. The
/// methyl-orange notice above used to repeat at every increment, about
/// forty times for one Na2CO3/HCl run; it is still stated, exactly once.
#[test]
fn a_titration_states_the_indicator_limitation_once() {
    let mut eq = PhreeqcEquilibrator::new().unwrap();
    let mut bench = Bench::new();
    {
        let v = &mut bench.vessels[0];
        v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
        v.deposit(SpeciesId::new("Na2CO3"), Moles(1e-3), Phase::Aqueous);
        v.deposit(SpeciesId::new("methyl_orange"), Moles(1e-6), Phase::Aqueous);
        eq.equilibrate(v).unwrap();
    }
    let events = bench
        .step_with(
            Operator::Titrate {
                vessel: VesselId(0),
                titrant: SpeciesId::new("HCl"),
                concentration: 0.1,
                step: Liters(0.0005),
                target_ph: 4.0,
                max_steps: 100,
                endpoint: ops::Endpoint::Ph,
            },
            &mut eq,
            &PermissiveScreen,
        )
        .unwrap();
    let steps = events
        .iter()
        .find_map(|e| match e {
            Event::Titrated { steps, .. } => Some(*steps),
            _ => None,
        })
        .expect("titration event");
    assert!(steps > 5, "a real curve: {steps} increments");
    let notices = events
        .iter()
        .filter(|e| {
            matches!(e,
            Event::NotYetModeled { reason: Some(r), .. }
            if r.key == "not-modeled.indicator-dye-ions")
        })
        .count();
    assert_eq!(notices, 1, "{events:?}");
}
