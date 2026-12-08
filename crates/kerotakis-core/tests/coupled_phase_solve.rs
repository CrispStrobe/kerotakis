//! Temperature and phase solved together in the phase-coupled loop.
//!
//! Two failures of reading a phase boundary at a trial temperature instead of
//! solving it jointly with the energy balance:
//!
//! * the freezing onset of a brine was taken from a speciation solved at the
//!   supercooled trial temperature, where an ion-interaction fit is
//!   extrapolated (1 mol/kg NaCl "began to freeze" at -2.24 C after 40 kJ and
//!   at -3.4 C after 12 kJ);
//! * a mixture heated past its boiling point was speciated first, and when
//!   the native solve refused the superheated liquid, the liquid water stayed
//!   above 100 C with the delivered energy unspent (TH010 baking soda).
//!
//! The chemistry here is a declared stand-in, not native speciation.

use kerotakis_core::*;

const MW: f64 = 0.018_015;

fn water(v: &Vessel, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// Reports an ion-interaction solvent activity whose osmotic coefficient
/// is right near the liquidus and badly extrapolated far below it.
struct TrialTemperatureSolver {
    particle_moles: f64,
    /// Fails above this temperature, the way a native solve can refuse a
    /// superheated liquid.
    refuse_above_k: f64,
}

impl TrialTemperatureSolver {
    fn phi(temperature: f64) -> f64 {
        if temperature >= 265.0 {
            1.0
        } else {
            1.6
        }
    }
}

impl Equilibrator for TrialTemperatureSolver {
    fn name(&self) -> &'static str {
        "trial-temperature-test"
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        if vessel.temperature.0 > self.refuse_above_k {
            return Err(SolveError::NotConverged {
                solver: "trial-temperature-test".into(),
                detail: "declared refusal above the stand-in's range".into(),
                reason: None,
            });
        }
        let kg = water(vessel, Phase::Liquid) * MW;
        if kg <= 0.0 {
            vessel.solution = None;
            return Ok(Vec::new());
        }
        let m = self.particle_moles / kg;
        let phi = Self::phi(vessel.temperature.0);
        vessel.solution = Some(SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: None,
            particle_molality: None,
            pe: None,
            redox: Vec::new(),
            ph: 7.0,
            ionic_strength: m / 2.0,
            species: vec![
                SpeciesDetail {
                    name: "test particles".into(),
                    molality: m,
                    activity: m,
                },
                SpeciesDetail {
                    name: "H2O".into(),
                    molality: 1.0 / MW,
                    activity: (-MW * phi * m).exp(),
                },
            ],
            provenance: Some(kerotakis_core::vessel::Provenance {
                engine: "trial-temperature-test".into(),
                dataset: "test".into(),
                model: format!(
                    "{} stand-in with a cold-extrapolated osmotic coefficient",
                    kerotakis_core::states::ION_INTERACTION_MODEL_PREFIX
                ),
                dataset_sources: Vec::new(),
                routing: "fixture".into(),
                routing_phrase: None,
                dataset_phrase: None,
                model_phrase: None,
            }),
        });
        Ok(Vec::new())
    }
}

fn brine(temperature: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "brine");
    v.deposit(SpeciesId::new("water"), Moles(5.5509), Phase::Liquid);
    v.deposit(SpeciesId::new("Na+"), Moles(0.05), Phase::Aqueous);
    v.deposit(SpeciesId::new("Cl-"), Moles(0.05), Phase::Aqueous);
    v.temperature = Kelvin(temperature);
    v
}

#[test]
fn freezing_onset_uses_the_activity_at_the_liquidus_not_at_the_trial_temperature() {
    // The liquidus the solution really has: its activity read near 0 C.
    let mut reference = brine(272.0);
    TrialTemperatureSolver {
        particle_moles: 0.1,
        refuse_above_k: f64::INFINITY,
    }
    .equilibrate(&mut reference)
    .unwrap();
    let expected = solve::vessel_transitions(&reference).0.freezing_k;
    // …and the one the cold extrapolation would have claimed.
    let mut cold = brine(250.0);
    TrialTemperatureSolver {
        particle_moles: 0.1,
        refuse_above_k: f64::INFINITY,
    }
    .equilibrate(&mut cold)
    .unwrap();
    let extrapolated = solve::vessel_transitions(&cold).0.freezing_k;
    assert!(
        (expected - extrapolated).abs() > 0.5,
        "fixture must separate the two: {expected} / {extrapolated}"
    );

    for start in [250.0, 260.0, 268.0] {
        let mut vessel = brine(start);
        let mut coupled = PhaseEquilibrator::wrapping(Box::new(TrialTemperatureSolver {
            particle_moles: 0.1,
            refuse_above_k: f64::INFINITY,
        }));
        let events = coupled.equilibrate(&mut vessel).unwrap();
        let onset = events
            .iter()
            .filter_map(|e| match e {
                Event::StateChanged {
                    species,
                    from: Phase::Liquid,
                    to: Phase::Solid,
                    at,
                    ..
                } if species.0 == "water" => Some(at.0),
                _ => None,
            })
            .next_back()
            .expect("a supercooled brine freezes");
        // The reported boundary is the coexistence liquidus the solve
        // settles at (the last freezing event is annotated with it). It
        // must be the one the activity AT that liquidus gives, never the
        // one the cold extrapolation would give for the same brine.
        assert!(water(&vessel, Phase::Solid) > 0.0);
        let liquidus = solve::vessel_transitions(&vessel).0.freezing_k;
        let mut cold_reading = vessel.clone();
        cold_reading.temperature = Kelvin(250.0);
        TrialTemperatureSolver {
            particle_moles: 0.1,
            refuse_above_k: f64::INFINITY,
        }
        .equilibrate(&mut cold_reading)
        .unwrap();
        let cold_liquidus = solve::vessel_transitions(&cold_reading).0.freezing_k;
        assert!(
            (onset - liquidus).abs() < 0.01 && (onset - cold_liquidus).abs() > 0.3,
            "{start} K: reported {onset} K, liquidus {liquidus} K, cold-read {cold_liquidus} K \
             (initial {expected} K, extrapolated {extrapolated} K)"
        );
        assert!(
            (vessel.temperature.0 - liquidus).abs() < 0.05,
            "{start} K: settled {} K vs liquidus {liquidus} K",
            vessel.temperature.0
        );
    }
}

#[test]
fn a_superheated_mixture_boils_at_its_plateau_before_it_is_speciated() {
    // Characterised at 373 K, then heated past its boiling point.
    let mut vessel = brine(373.0);
    TrialTemperatureSolver {
        particle_moles: 0.1,
        refuse_above_k: f64::INFINITY,
    }
    .equilibrate(&mut vessel)
    .unwrap();
    vessel.temperature = Kelvin(400.0);
    let before_water = water(&vessel, Phase::Liquid);
    let mut coupled = PhaseEquilibrator::wrapping(Box::new(TrialTemperatureSolver {
        particle_moles: 0.1,
        refuse_above_k: 374.0,
    }));
    let events = coupled.equilibrate(&mut vessel).unwrap();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::SolverFailed { .. })),
        "boiling first leaves a state the solver accepts: {events:?}"
    );
    let boiled: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "water" => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!(boiled > 0.0, "{events:?}");
    assert!((water(&vessel, Phase::Liquid) + boiled - before_water).abs() < 1e-9);
    let boiling = solve::vessel_transitions(&vessel).0.boiling_k;
    assert!(
        vessel.temperature.0 <= boiling + 1e-6 && vessel.temperature.0 > 372.0,
        "plateau, not superheat: {} K (boiling {boiling} K)",
        vessel.temperature.0
    );
}

#[test]
fn a_failed_speciation_still_pays_the_boiling_plateau() {
    let mut vessel = brine(400.0);
    let mut coupled = PhaseEquilibrator::wrapping(Box::new(TrialTemperatureSolver {
        particle_moles: 0.1,
        refuse_above_k: 0.0,
    }));
    let events = coupled.equilibrate(&mut vessel).unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "water")));
    let boiling = solve::vessel_transitions(&vessel).0.boiling_k;
    assert!(
        water(&vessel, Phase::Liquid) == 0.0 || vessel.temperature.0 <= boiling + 1e-6,
        "liquid water left at {} K above boiling {boiling} K",
        vessel.temperature.0
    );
}
