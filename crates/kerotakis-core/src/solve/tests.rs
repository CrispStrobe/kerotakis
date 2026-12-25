//! Unit tests for solver routing, solubility printing, and phase-residual certificates.

use super::honesty::significant_grams;
use super::phase::*;
use super::state::*;
use super::*;

#[cfg(test)]
mod solubility_printing_tests {
    use super::significant_grams;

    /// The defect: a sentence that cites a reviewed measurement and then
    /// prints zero. Every one of these is a value somebody measured and
    /// somebody else sourced.
    #[test]
    fn a_reviewed_measurement_never_prints_as_zero() {
        for (grams, why) in [
            (0.000_015_1_f64, "Fe(OH)3, Almkvist 1918"),
            (0.000_019_9, "CuO, Pechet 1940"),
            (0.000_150_49, "AgCl, Melcher 1910"),
            (0.000_247_39, "BaSO4, Melcher 1910"),
            (0.001_3, "chalk, which already printed"),
        ] {
            let printed = significant_grams(grams);
            assert!(
                printed.chars().any(|c| ('1'..='9').contains(&c)),
                "{why}: {grams} printed as {printed}, which says the engine has no figure"
            );
        }
    }

    /// The first draft of the fix coarsened these, which would have traded
    /// one wrong sentence for a dozen.
    #[test]
    fn values_that_already_printed_correctly_are_untouched() {
        assert_eq!(significant_grams(0.001_3), "0.0013");
        assert_eq!(significant_grams(0.156_33), "0.1563");
        assert_eq!(significant_grams(0.253_95), "0.2540");
        assert_eq!(significant_grams(0.200_8), "0.2008");
    }

    /// `{limit:.4}` gave silver chloride and barium sulfate the same
    /// "0.0002", and they differ by two thirds.
    #[test]
    fn two_different_solids_no_longer_read_the_same() {
        assert_ne!(
            significant_grams(0.000_150_49),
            significant_grams(0.000_247_39)
        );
    }

    #[test]
    fn a_soluble_salt_does_not_carry_four_meaningless_decimals() {
        assert_eq!(significant_grams(35.84), "35.84");
    }

    #[test]
    fn nothing_and_nonsense_do_not_panic() {
        assert_eq!(significant_grams(0.0), "0");
        assert_eq!(significant_grams(-1.0), "0");
        assert_eq!(significant_grams(f64::NAN), "0");
        // Absurdly small still terminates, at the 12-decimal ceiling.
        assert!(significant_grams(1e-30).len() < 20);
    }
}

#[cfg(test)]
mod route_trace_tests {
    use super::*;

    struct TestRoute {
        name: &'static str,
        applies: bool,
        kind: SolverRouteKind,
    }

    /// A solver that gives off one gas, for the step ledger below.
    struct GasRoute(&'static str, f64);

    impl Equilibrator for GasRoute {
        fn name(&self) -> &'static str {
            "gas-route"
        }

        fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            Ok(vec![Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new(self.0),
                moles: Moles(self.1),
            }])
        }
    }

    #[test]
    fn the_stack_books_each_solvers_gas_on_the_step_before_the_next_runs() {
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "v1");
        vessel.step_start = Some(crate::vessel::StepStart::capture(&vessel));
        let mut stack = SolverStack::new(vec![
            Box::new(GasRoute("CO2", 0.01)),
            Box::new(GasRoute("CO2", 0.02)),
            Box::new(GasRoute("O2", 0.005)),
        ]);
        let events = stack.equilibrate(&mut vessel).expect("equilibrates");
        assert_eq!(events.len(), 3);
        let start = vessel
            .step_start
            .as_ref()
            .expect("the stack does not clear the snapshot");
        assert_eq!(start.gas_out.len(), 2);
        let co2 = start
            .gas_out
            .iter()
            .find(|(s, _)| s.0 == "CO2")
            .unwrap()
            .1
             .0;
        assert!((co2 - 0.03).abs() < 1e-12, "{co2}");
        // Without a snapshot nothing is booked and nothing breaks.
        let mut bare = Vessel::new(crate::vessel::VesselId(1), "v2");
        stack.equilibrate(&mut bare).expect("equilibrates");
        assert!(bare.step_start.is_none());
    }

    /// A solver whose gas stays in a sealed headspace.
    struct ContainedRoute;

    impl Equilibrator for ContainedRoute {
        fn name(&self) -> &'static str {
            "contained-route"
        }

        fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            let species = SpeciesId::new("CO2");
            let kept = vessel.retain_gas(species.clone(), Moles(0.01));
            assert!(kept, "a sealed headspace keeps its gas");
            Ok(vec![Event::GasContained {
                vessel: vessel.id,
                species,
                moles: Moles(0.01),
            }])
        }
    }

    #[test]
    fn gas_kept_in_a_headspace_is_not_booked_as_gas_that_left() {
        // Booking it would count it twice: once as the `Phase::Gas` portion
        // the headspace holds, once as an outward transfer.
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "sealed");
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        vessel.step_start = Some(crate::vessel::StepStart::capture(&vessel));
        let mut stack = SolverStack::new(vec![Box::new(ContainedRoute)]);
        stack.equilibrate(&mut vessel).expect("equilibrates");
        assert!(vessel.step_start.as_ref().unwrap().gas_out.is_empty());
        assert!((vessel.moles_of(&SpeciesId::new("CO2")).0 - 0.01).abs() < 1e-12);
    }

    impl Equilibrator for TestRoute {
        fn name(&self) -> &'static str {
            self.name
        }

        fn route_kind(&self) -> SolverRouteKind {
            self.kind
        }

        fn applies(&self, _vessel: &Vessel) -> bool {
            self.applies
        }

        fn equilibrate(&mut self, _vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            Ok(Vec::new())
        }
    }

    /// A routing announcement is narration, and the route record says so.
    ///
    /// `kero coverage curiosity` reads a Computed route with events as
    /// "this solver produced an answer". The aqueous pass announces its
    /// routing on vessels it computes no chemistry for — a beaker of plain
    /// water — so counting the announcement would file routine water setup
    /// as a computed result and move rows that have nothing to do with
    /// provenance.
    #[test]
    fn a_routing_announcement_is_not_counted_as_an_answer() {
        let vessel = crate::vessel::VesselId(0);
        let provenance = crate::vessel::Provenance::new(
            "test engine",
            "test.dat",
            "test model",
            Vec::new(),
            // The REAL sentence for this key, not a placeholder. The
            // engine locale lint scans this file as a composer and does
            // not know a `#[cfg(test)]` block from the rest of it, so a
            // fixture that reuses a live key with stand-in prose reads to
            // the lint as one key meaning two different things — which is
            // precisely the defect the lint exists to catch, and it was
            // right to say so. The test does not care what the sentence
            // is; the catalogue does.
            Phrase::bare(
                "routing.default-inorganic",
                "the default inorganic aqueous dataset",
            ),
        );
        let announcement = Event::SolutionRouted { vessel, provenance };
        let characterised = Event::SolutionCharacterized {
            vessel,
            ph: 7.0,
            ionic_strength: 0.0,
        };
        assert_eq!(answer_event_count(&[]), 0);
        assert_eq!(answer_event_count(std::slice::from_ref(&announcement)), 0);
        assert_eq!(answer_event_count(std::slice::from_ref(&characterised)), 1);
        assert_eq!(
            answer_event_count(&[announcement, characterised]),
            1,
            "the answer counts and the sentence about it does not"
        );
    }

    #[test]
    fn an_explicit_model_boundary_is_not_a_successful_route_answer() {
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "peroxide domain boundary");
        vessel.deposit(SpeciesId::new("H2O2"), Moles(0.1), Phase::Liquid);
        let before = serde_json::to_value(&vessel.contents).unwrap();
        let mut stack = SolverStack::new(vec![Box::new(HonestyEquilibrator)]);
        let events = stack.equilibrate(&mut vessel).unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], Event::NotYetModeled { .. }));
        assert_eq!(serde_json::to_value(&vessel.contents).unwrap(), before);
        assert_eq!(answer_event_count(&events), 0);
        assert_eq!(stack.last_routes.len(), 1);
        assert!(matches!(
            stack.last_routes[0].outcome,
            SolverRouteOutcome::Succeeded { event_count: 0 }
        ));
    }

    #[test]
    fn stack_records_typed_routes_without_changing_events() {
        let mut stack = SolverStack::new(vec![
            Box::new(TestRoute {
                name: "computed-test",
                applies: false,
                kind: SolverRouteKind::Computed,
            }),
            Box::new(TestRoute {
                name: "curated-test",
                applies: true,
                kind: SolverRouteKind::Curated,
            }),
        ]);
        let events = stack.equilibrate(&mut Vessel::new(crate::vessel::VesselId(0), "beaker"));
        assert!(events.expect("stack succeeds").is_empty());
        assert_eq!(stack.last_routes.len(), 2);
        assert_eq!(
            stack.last_routes[0].outcome,
            SolverRouteOutcome::NotApplicable
        );
        assert_eq!(stack.last_routes[1].kind, SolverRouteKind::Curated);
        assert_eq!(
            stack.last_routes[1].outcome,
            SolverRouteOutcome::Succeeded { event_count: 0 }
        );
    }

    /// GUI-052: a declining solver says which vessel it looked at and, if
    /// it overrides `capability()`, why it declined. The default adapter
    /// still gives a sentence, so a reader is never left with a bare "no".
    #[test]
    fn declined_routes_name_the_vessel_and_the_reason() {
        let mut stack = SolverStack::new(vec![Box::new(TestRoute {
            name: "computed-test",
            applies: false,
            kind: SolverRouteKind::Computed,
        })]);
        let mut vessel = Vessel::new(crate::vessel::VesselId(3), "beaker");
        stack.equilibrate(&mut vessel).expect("stack succeeds");
        assert_eq!(
            stack.last_routes[0].vessel,
            Some(crate::vessel::VesselId(3))
        );
        let reason = stack.last_routes[0]
            .reason
            .as_deref()
            .expect("a decline carries the solver's own sentence");
        assert!(reason.contains("computed-test"), "{reason}");
    }

    /// A route that answered has nothing to explain, and the wire says so
    /// by omission rather than by a null.
    #[test]
    fn answered_routes_carry_no_reason() {
        let mut stack = SolverStack::new(vec![Box::new(TestRoute {
            name: "curated-test",
            applies: true,
            kind: SolverRouteKind::Curated,
        })]);
        stack
            .equilibrate(&mut Vessel::new(crate::vessel::VesselId(0), "beaker"))
            .expect("stack succeeds");
        assert_eq!(stack.last_routes[0].reason, None);
        let wire = serde_json::to_value(&stack.last_routes[0]).expect("route serialises");
        assert!(wire.get("reason").is_none(), "{wire}");
        assert_eq!(wire["vessel"], serde_json::json!(0));
    }
}

#[cfg(test)]
mod phase_residual_certificate_tests {
    use super::*;
    use crate::vessel::{Provenance, SolutionInfo, SpeciesDetail, VesselId};

    // Frozen independent Decimal/Simpson references in
    // audits/water-fusion-authority-20261023/references.json, T=270 K.
    const ACTIVITY_270: f64 = 0.969_899_189_624_049_9;
    const FUSION_270_J_MOL: f64 = 5_889.397_339_398_314;

    fn fresh_brine() -> Vessel {
        let kg = 5.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let particles = (1.0 / ACTIVITY_270 - 1.0) / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let mut vessel = Vessel::new(VesselId(0), "frozen-reference brine");
        vessel.temperature = Kelvin(270.0);
        vessel.deposit(SpeciesId::new(SOLVENT), Moles(5.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new(SOLVENT), Moles(1.0), Phase::Solid);
        for name in ["Na+", "Cl-"] {
            vessel.deposit(
                SpeciesId::new(name),
                Moles(particles * kg / 2.0),
                Phase::Aqueous,
            );
        }
        vessel.solution = Some(SolutionInfo {
            scope: crate::vessel::SolutionScope::Complete,
            solvent_kg: Some(kg),
            particle_molality: Some(particles),
            pe: None,
            redox: vec![],
            ph: 7.0,
            ionic_strength: particles / 2.0,
            species: ["Na+", "Cl-"]
                .into_iter()
                .map(|name| SpeciesDetail {
                    name: name.into(),
                    molality: particles / 2.0,
                    activity: particles / 2.0,
                })
                .collect(),
            provenance: Some(Provenance {
                engine: "synthetic certified-residual test".into(),
                dataset: "frozen independent reference".into(),
                model: "declared ideal activity".into(),
                dataset_sources: vec![],
                routing: "unit control".into(),
                routing_phrase: None,
                dataset_phrase: None,
                model_phrase: None,
            }),
            solvent_activity: None,
        });
        assert!((vessel_transitions(&vessel).0.freezing_k - 270.0).abs() < 1e-9);
        assert!((crate::water_fusion::enthalpy_at(270.0).unwrap() - FUSION_270_J_MOL).abs() < 2e-6);
        vessel
    }

    fn tiny_trial(fresh: &Vessel) -> (Vessel, Vec<Event>) {
        // A predeclared 10 nJ latent proposal, priced with the independent
        // reference above. It is not taken from a failed native trace.
        let transfer = 1e-8 / FUSION_270_J_MOL;
        let mut trial = fresh.clone();
        for portion in &mut trial.contents {
            if portion.species.0 == SOLVENT && portion.phase == Phase::Liquid {
                portion.moles = Moles(portion.moles.0 - transfer);
            }
        }
        trial.deposit(SpeciesId::new(SOLVENT), Moles(transfer), Phase::Solid);
        trial.temperature = Kelvin(fresh.temperature_after(1e-8));
        trial.solution = None;
        let event = Event::state_changed(
            fresh.id,
            SpeciesId::new(SOLVENT),
            Phase::Liquid,
            Phase::Solid,
            Kelvin(270.0),
            -3.15,
            Moles(transfer),
        );
        (trial, vec![event])
    }

    #[test]
    fn frozen_reference_microproposal_has_a_joint_material_and_energy_certificate() {
        let fresh = fresh_brine();
        let (trial, events) = tiny_trial(&fresh);
        let liquidus = certified_phase_residual(&fresh, &fresh, &trial, &events, &[], true)
            .expect("frozen-reference residual is within every budget");
        assert!((liquidus - 270.0).abs() < 1e-9);
        assert!(certified_phase_residual(&fresh, &fresh, &trial, &events, &[], false).is_none());
    }

    #[test]
    fn small_water_proposal_cannot_hide_chemical_drift_or_invalid_native_state() {
        let fresh = fresh_brine();
        let (trial, events) = tiny_trial(&fresh);
        let mut changed = fresh.clone();
        changed.deposit(SpeciesId::new("Na+"), Moles(1e-5), Phase::Aqueous);
        assert!(certified_phase_residual(&changed, &fresh, &trial, &events, &[], true).is_none());

        // Moving a represented ion between phases conserves every element
        // and formal charge, but is still a real chemistry-state change.
        let mut redistributed = fresh.clone();
        redistributed
            .contents
            .iter_mut()
            .find(|portion| portion.species.0 == "Na+")
            .unwrap()
            .phase = Phase::Solid;
        assert!(phase_ledger_delta(&redistributed, &fresh).unwrap() <= 1e-10);
        assert!(phase_inventory_delta(&redistributed, &fresh, false).unwrap() > 1e-10);
        assert!(
            certified_phase_residual(&redistributed, &fresh, &trial, &events, &[], true).is_none()
        );

        let mut diagnostic_drift = fresh.clone();
        diagnostic_drift.solution.as_mut().unwrap().ph += 0.1;
        assert!(
            certified_phase_residual(&diagnostic_drift, &fresh, &trial, &events, &[], true)
                .is_none()
        );

        let mut missing = fresh.clone();
        missing.solution.as_mut().unwrap().particle_molality = None;
        assert!(certified_phase_residual(&fresh, &missing, &trial, &events, &[], true).is_none());
        missing.solution.as_mut().unwrap().particle_molality = Some(f64::NAN);
        assert!(certified_phase_residual(&fresh, &missing, &trial, &events, &[], true).is_none());

        let mut outside_liquidus = fresh.clone();
        outside_liquidus
            .solution
            .as_mut()
            .unwrap()
            .particle_molality = Some(50.0);
        assert!(!vessel_transitions(&outside_liquidus)
            .0
            .freezing_k
            .is_finite());
        assert!(
            certified_phase_residual(&fresh, &outside_liquidus, &trial, &events, &[], true)
                .is_none()
        );

        let mut outside = fresh.clone();
        outside.temperature = Kelvin(251.0);
        assert!(certified_phase_residual(&fresh, &outside, &trial, &events, &[], true).is_none());
    }
}
