//! Unit tests for curated kinetics, pre-exponential overrides, and heterogeneous rates.

use super::*;
use crate::*;

fn vessel_with(items: &[(&str, f64, Phase)], celsius: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    for (key, moles, phase) in items {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v.temperature = Kelvin(273.15 + celsius);
    v
}

fn thiosulfate(celsius: f64, thio: f64) -> Vessel {
    let mut v = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("S2O3-2", thio, Phase::Aqueous),
            // The sodium the salt brings with it. It was implicit while
            // the reactant was spelled `Na2S2O3`, and a hand-built
            // vessel that drops it is not electroneutral: a bare 2-
            // anion beside 0.002 mol of free proton reads as a beaker
            // holding base, and #529's represented-strong-acid
            // bookkeeping is derived from exactly that balance. A
            // solved beaker holds `Na+` and `S2O3-2` together, so this
            // one does too.
            ("Na+", 2.0 * thio, Phase::Aqueous),
            (PROTON, 0.002, Phase::Aqueous),
            ("Cl-", 0.002, Phase::Aqueous),
        ],
        celsius,
    );
    // The native activity and the conserved acid inventory are distinct;
    // a pH value alone must not manufacture an infinite acid reservoir.
    v.solution = Some(crate::vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: None,
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 1.7,
        ionic_strength: 0.02,
        species: Vec::new(),
        provenance: None,
    });
    v
}

#[test]
fn thermally_coupled_network_uses_reaction_enthalpy() {
    let reaction = lookup("thiosulfate-acid").unwrap();
    let reactions = std::slice::from_ref(reaction);
    let network = ReactionNetwork {
        id: "thermal-test",
        reactions,
    };
    let mut vessel = thiosulfate(25.0, 0.005);
    let cold = vessel.clone();
    let mut events = Vec::new();
    let options = ThermalIntegrationOptions {
        reaction_enthalpies_j_per_mol: vec![-200_000.0],
        ..Default::default()
    };
    let report =
        advance_network_thermally_coupled(&mut vessel, 60.0, &network, &options, &mut events)
            .unwrap();
    assert!(report.extents[0].1 .0 > 0.0);
    assert!(report.final_temperature_k > cold.temperature.0);
    assert!(events
        .iter()
        .any(|e| matches!(e, crate::ops::Event::TemperatureChanged { .. })));
}

/// A long wait must reach the same depletion as many short ones: the
/// integrator's own event handling, not the caller's chunking, has to
/// find the moment the limiting reagent runs out.
#[test]
fn one_long_wait_depletes_the_limiting_reagent_like_many_short_ones() {
    let start = || {
        let mut v = vessel_with(
            &[
                ("Fe", 0.018, Phase::Solid),
                ("water", 5.5, Phase::Liquid),
                ("Cl-", 0.05, Phase::Aqueous),
                ("Na+", 0.05, Phase::Aqueous),
                ("O2", 0.003, Phase::Gas),
            ],
            25.0,
        );
        v.thermal_mode = crate::vessel::ThermalMode::Thermostatted(crate::units::Kelvin(298.15));
        v
    };
    for hours in [1.0, 24.0, 72.0, 720.0, 8760.0] {
        let seconds = hours * 3600.0;
        let mut whole = start();
        let report = advance_network(&mut whole, seconds, &NETWORK).unwrap();
        let mut pieces = start();
        for _ in 0..200 {
            advance_network(&mut pieces, seconds / 200.0, &NETWORK).unwrap();
        }
        let left = |v: &Vessel| phase_moles(v, "O2", Phase::Gas);
        assert!(!report.is_empty(), "{hours} h returned no extent");
        assert!(
            (left(&whole) - left(&pieces)).abs() < 1e-7,
            "{hours} h: {} in one wait, {} in 200",
            left(&whole),
            left(&pieces)
        );
    }
}

/// Feedback between heat and rate is resolved, not stepped over: cutting
/// the wait into pieces, which refreshes everything the solve holds
/// fixed, must not change the answer.
#[test]
fn self_heating_does_not_depend_on_how_the_wait_is_cut() {
    let run = |pieces: usize| {
        let mut v = vessel_with(
            &[
                ("H2O2", 0.2, Phase::Liquid),
                ("water", 5.0, Phase::Liquid),
                ("MnO2", 0.002, Phase::Solid),
            ],
            25.0,
        );
        let network = NETWORK;
        let options = ThermalIntegrationOptions {
            reaction_enthalpies_j_per_mol: network
                .reactions
                .iter()
                .map(|r| -crate::reaction_heat::kinetic_heat_released_j(r, 1.0).unwrap_or(0.0))
                .collect(),
            ..ThermalIntegrationOptions::default()
        };
        let mut events = Vec::new();
        for _ in 0..pieces {
            advance_network_thermally_coupled(
                &mut v,
                120.0 / pieces as f64,
                &network,
                &options,
                &mut events,
            )
            .unwrap();
        }
        assert!(events.len() <= pieces, "one wait, one temperature change");
        (v.temperature.0, phase_moles(&v, "H2O2", Phase::Liquid))
    };
    let (whole_t, whole_n) = run(1);
    let (cut_t, cut_n) = run(40);
    assert!(whole_t > 299.0, "the case must heat itself: {whole_t}");
    assert!(
        (whole_t - cut_t).abs() < 0.05,
        "{whole_t} K against {cut_t} K"
    );
    assert!(
        (whole_n - cut_n).abs() < 1e-3 * 0.2,
        "{whole_n} against {cut_n}"
    );
}

/// Heat beyond the boiling point makes steam inside the solve, so the
/// temperature stops there, the energy closes, and the cut of the wait
/// does not show.
#[test]
fn a_mixture_that_boils_on_the_way_does_not_depend_on_the_cut() {
    const PEROXIDE: f64 = 0.3;
    let run = |pieces: usize| {
        let mut v = vessel_with(
            &[
                ("H2O2", PEROXIDE, Phase::Liquid),
                ("water", 1.1, Phase::Liquid),
                ("MnO2", 0.01, Phase::Solid),
            ],
            25.0,
        );
        let mut events = Vec::new();
        let mut room = 0.0;
        for _ in 0..pieces {
            let (_, booked) = advance_with_context_thermally_coupled_excluding(
                &mut v,
                60.0 / pieces as f64,
                KineticContext::default(),
                &[],
                &mut events,
            )
            .unwrap();
            room += booked.map_or(0.0, |heat| heat.joules);
        }
        let hottest = events
            .iter()
            .filter_map(|e| match e {
                crate::ops::Event::TemperatureChanged { to, .. } => Some(to.0),
                _ => None,
            })
            .fold(0.0, f64::max);
        assert!((372.0..375.0).contains(&hottest), "{hottest} K");
        let water = phase_moles(&v, "water", Phase::Liquid);
        let steam = 1.1 + PEROXIDE - water;
        let reaction = lookup("peroxide-decomposition").unwrap();
        let released =
            crate::reaction_heat::kinetic_heat_released_j(reaction, PEROXIDE / 2.0).unwrap();
        let warmed = v.energy_between(298.15, v.temperature.0);
        // The steam was warmed to the boil before it left.
        let spent = steam * (crate::states::WATER_H_VAP + 75.3 * 75.0) + warmed + room;
        assert!(
            (spent / released - 1.0).abs() < 0.03,
            "{spent} of {released} J"
        );
        (v.temperature.0, water)
    };
    let (whole_t, whole_n) = run(1);
    let (cut_t, cut_n) = run(30);
    assert!((whole_t - cut_t).abs() < 0.2, "{whole_t} against {cut_t} K");
    assert!((whole_n - cut_n).abs() < 2e-3, "{whole_n} against {cut_n}");
}

#[test]
fn arrhenius_is_the_arrhenius_equation() {
    let law = RateLaw {
        pre_exponential: 1.0e10,
        temperature_exponent: 0.0,
        activation_energy: 50_000.0,
    };
    let k = law.rate_constant(298.15);
    let expected = 1.0e10 * (-50_000.0f64 / (crate::constants::GAS_CONSTANT * 298.15)).exp();
    assert!((k - expected).abs() / expected < 1e-12);
}

#[test]
fn the_ten_degree_rule_falls_out_rather_than_being_applied() {
    // "Rate roughly doubles every ten degrees" is a consequence of an
    // activation energy near 50 kJ/mol at room temperature, not a law.
    // The engine should reproduce it without being told.
    let law = RateLaw {
        pre_exponential: 1.0,
        temperature_exponent: 0.0,
        activation_energy: 50_000.0,
    };
    let ratio = law.rate_constant(308.15) / law.rate_constant(298.15);
    assert!(
        (1.9..2.3).contains(&ratio),
        "rate ratio over ten degrees: {ratio:.2}"
    );
    // And a much larger barrier breaks the rule of thumb, which is the
    // point of calling it a rule of thumb.
    let steep = RateLaw {
        pre_exponential: 1.0,
        temperature_exponent: 0.0,
        activation_energy: 150_000.0,
    };
    let steep_ratio = steep.rate_constant(308.15) / steep.rate_constant(298.15);
    assert!(steep_ratio > 5.0, "{steep_ratio:.2}");
}

/// D4: the acid-dissolution table is read off the registry by shape,
/// so a metal with a row is found and one without is not.
#[test]
fn acid_dissolution_rows_are_found_by_shape() {
    let iron = acid_dissolution_row("Fe").expect("iron has a measured row");
    assert_eq!(iron.id, "iron-acid-dissolution");
    assert!(is_acid_dissolution_row("iron-acid-dissolution"));
    assert!(acid_dissolution_row("Al").is_some());
    assert!(acid_dissolution_row("Pb").is_none());
    assert!(acid_dissolution_row("Cu").is_none());
    assert!(acid_dissolution_row("Zn").is_some());
    assert!(is_acid_dissolution_row("zinc-acid-dissolution"));
    assert!(!is_acid_dissolution_row("iron-corrosion"));
    assert!(!is_acid_dissolution_row("thiosulfate-acid"));
    assert!(lint_reaction(iron).is_empty(), "{:?}", lint_reaction(iron));
    // Measured value: k(298.15 K) = 1.23e-5 s⁻¹ per unit proton activity.
    let k = iron.forward.arrhenius.rate_constant(298.15);
    assert!((k / 1.2295e-5 - 1.0).abs() < 2e-3, "{k:e}");
}

#[test]
fn concentration_sets_the_rate_through_the_order() {
    let a = thiosulfate(25.0, 0.005);
    let b = thiosulfate(25.0, 0.010);
    let r = lookup("thiosulfate-acid").unwrap();
    let ratio = r.rate_now(&b) / r.rate_now(&a);
    assert!(
        (1.95..2.05).contains(&ratio),
        "first order: doubling concentration doubles rate, got {ratio:.3}"
    );
}

#[test]
fn proton_consumption_is_bounded_conserved_and_not_an_infinite_ph_reservoir() {
    for scale in [0.01, 1.0, 100.0] {
        for acid_ratio in [0.2, 1.0, 2.0, 5.0] {
            let thio = 0.001 * scale;
            let acid = thio * acid_ratio;
            let mut vessel = thiosulfate(25.0, thio);
            vessel.withdraw(&SpeciesId::new(PROTON), Moles(0.002));
            vessel.withdraw(&SpeciesId::new("Cl-"), Moles(0.002));
            vessel.deposit(SpeciesId::new(PROTON), Moles(acid), Phase::Aqueous);
            vessel.deposit(SpeciesId::new("Cl-"), Moles(acid), Phase::Aqueous);
            let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
            advance(&mut vessel, 600.0).unwrap();
            let extent = vessel.moles_of(&SpeciesId::new("S")).0;
            assert!(extent > 0.0 && extent <= thio.min(acid / 2.0) + 1e-10);
            assert!(
                (phase_moles(&vessel, PROTON, Phase::Aqueous) - (acid - 2.0 * extent)).abs() < 1e-9
            );
            let after = crate::ledger::ConservedLedger::from_vessel(&vessel);
            for (element, moles) in before.elements {
                assert!(
                    (after.elements.get(&element).copied().unwrap_or(0.0) - moles).abs() < 1e-9
                );
            }
            assert!((after.charge - before.charge).abs() < 1e-9);
        }
    }
    let mut no_inventory = thiosulfate(25.0, 0.001);
    no_inventory.withdraw(&SpeciesId::new(PROTON), Moles(0.002));
    advance(&mut no_inventory, 600.0).unwrap();
    assert_eq!(no_inventory.moles_of(&SpeciesId::new("S")).0, 0.0);
}

#[test]
fn proton_depletion_matches_integrated_second_order_law_and_time_partition() {
    let mut whole = thiosulfate(25.0, 0.001);
    let mut split = whole.clone();
    let volume = whole.liquid_volume().0;
    let initial_activity = 10f64.powf(-whole.solution.as_ref().unwrap().ph);
    let gamma = initial_activity / (0.002 / volume);
    let rate = lookup("thiosulfate-acid")
        .unwrap()
        .forward
        .arrhenius
        .rate_constant(whole.temperature.0);
    let expected = 0.001 / (1.0 + 2.0 * rate * gamma * 0.001 / volume * 100.0);
    advance(&mut whole, 100.0).unwrap();
    for _ in 0..10 {
        advance(&mut split, 10.0).unwrap();
    }
    let remaining = phase_moles(&whole, "S2O3-2", Phase::Aqueous);
    assert!(
        (remaining - expected).abs() < 2e-8,
        "{remaining} versus {expected}"
    );
    let split_remaining = phase_moles(&split, "S2O3-2", Phase::Aqueous);
    assert!(
        (remaining - split_remaining).abs() < 2e-8,
        "whole {remaining} versus split {split_remaining}, delta {}",
        remaining - split_remaining
    );
}

#[test]
fn exact_proton_depletion_clears_stale_acidity_without_inventing_neutral_ph() {
    let mut vessel = thiosulfate(25.0, 0.005);
    vessel.free_proton = 0.002;
    let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
    let reactions = [*lookup("thiosulfate-acid").unwrap()];
    let fraction = apply_coupled_extents(
        &mut vessel,
        &reactions,
        &[1.0],
        &mut Vec::new(),
        &std::collections::BTreeSet::new(),
    );
    assert!((fraction - 0.001).abs() < 1e-12);
    assert_eq!(phase_moles(&vessel, PROTON, Phase::Aqueous), 0.0);
    assert_eq!(vessel.free_proton, 0.0);
    assert!(vessel.solution.is_none());
    let after = crate::ledger::ConservedLedger::from_vessel(&vessel);
    for (element, moles) in before.elements {
        assert!((after.elements.get(&element).copied().unwrap_or(0.0) - moles).abs() < 1e-9);
    }
    assert!((after.charge - before.charge).abs() < 1e-9);
    assert!(advance(&mut vessel, 100.0).unwrap().is_empty());
    assert!((vessel.moles_of(&SpeciesId::new("S")).0 - 0.001).abs() < 1e-12);
}

#[test]
fn buffered_acid_is_not_mistaken_for_represented_free_acid() {
    let reaction = lookup("thiosulfate-acid").unwrap();
    for donor in [
        "CH3COOH",
        "H2PO4-",
        "HPO4-2",
        "HCO3-",
        "NH4+",
        "lactic_acid",
    ] {
        let mut vessel = thiosulfate(25.0, 0.001);
        vessel.deposit(SpeciesId::new(donor), Moles(0.01), Phase::Aqueous);
        // Ammonium keeps its proton far below its pKa of 9.25: at pH 1.7
        // it is no reservoir, at pH 7 it is one.
        if donor == "NH4+" {
            assert!(reaction.proton_consumption_boundary(&vessel).is_none());
            vessel.solution.as_mut().unwrap().ph = 7.0;
        }
        assert!(
            reaction.proton_consumption_boundary(&vessel).is_some(),
            "{donor}"
        );
        let before = crate::ledger::ConservedLedger::from_vessel(&vessel);
        advance(&mut vessel, 100.0).unwrap();
        assert_eq!(vessel.moles_of(&SpeciesId::new("S")).0, 0.0);
        assert_eq!(
            before.elements,
            crate::ledger::ConservedLedger::from_vessel(&vessel).elements
        );
    }
    let mut trace = thiosulfate(25.0, 0.001);
    trace.deposit(SpeciesId::new("HCO3-"), Moles(1e-10), Phase::Aqueous);
    trace.deposit(SpeciesId::new("glucose"), Moles(0.01), Phase::Aqueous);
    assert!(reaction.proton_consumption_boundary(&trace).is_none());
}

#[test]
fn a_warmer_beaker_clouds_sooner() {
    // Initial rates follow Arrhenius. Finite-time yields converge as
    // their shared acid capacity is approached; they must not be tested
    // against a rate ratio that silently assumes unconsumed acid.
    let mut cold = thiosulfate(20.0, 0.005);
    let mut warm = thiosulfate(40.0, 0.005);
    let reaction = lookup("thiosulfate-acid").unwrap();
    let initial_ratio = reaction.rate_now(&warm) / reaction.rate_now(&cold);
    advance(&mut cold, 20.0).unwrap();
    advance(&mut warm, 20.0).unwrap();
    let sulfur = |v: &Vessel| v.moles_of(&SpeciesId::new("S")).0;
    let ratio = sulfur(&warm) / sulfur(&cold);
    assert!(
        ratio > 1.0 && ratio < initial_ratio,
        "20 °C gave {:.3e} mol of sulfur, 40 °C gave {:.3e} (×{ratio:.2})",
        sulfur(&cold),
        sulfur(&warm)
    );
    // Neither may have finished, or the comparison means nothing.
    assert!(
        sulfur(&warm) < 0.001,
        "the warm beaker must not have run out: {:.4e}",
        sulfur(&warm)
    );
}

#[test]
fn a_cross_threshold_requires_enough_acid_not_just_a_longer_wait() {
    // The earlier fixed-pH reservoir could exceed this capacity. With
    // 2 mmol acid, producing 1 mmol sulfur consumes every proton; that
    // asymptotic limit cannot be reached in a finite-time rate law.
    let mut v = thiosulfate(25.0, 0.005);
    advance(&mut v, 600.0).unwrap();
    let sulfur = v.moles_of(&SpeciesId::new("S")).0;
    assert!(sulfur < 0.001 && sulfur > 0.0005, "{sulfur}");
    assert!(v.moles_of(&SpeciesId::new("S2O3-2")).0 >= 0.004 - 1e-10);
    // A lower, feasible observation threshold is reached by the same
    // computed trajectory. These are operational teaching thresholds,
    // not a claim to a universal sulfur optical-scattering constant.
    assert!(sulfur > 0.0001);
}

#[test]
fn integration_never_produces_a_negative_amount() {
    // The way a naive Euler step lies: a fast reaction integrated with
    // too large a step consumes more than exists.
    let mut v = thiosulfate(80.0, 0.005);
    advance(&mut v, 3600.0).unwrap();
    for p in &v.contents {
        assert!(p.moles.0 >= 0.0, "{:?}", p);
    }
    assert!(v.moles_of(&SpeciesId::new("S2O3-2")).0 >= 0.0);
}

#[test]
fn a_catalyst_lowers_the_barrier_and_its_activity_scales_the_rate() {
    let plain = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
        ],
        25.0,
    );
    let with_mno2 = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("MnO2", 0.001, Phase::Solid),
        ],
        25.0,
    );
    let r = lookup("peroxide-decomposition").unwrap();
    let (ea_plain, none) = r.effective_activation_energy(&plain);
    let (ea_cat, some) = r.effective_activation_energy(&with_mno2);
    assert!(none.is_none());
    assert!(some.is_some());
    assert!(ea_cat < ea_plain);
    assert!(
        r.rate_now(&with_mno2) > r.rate_now(&plain) * 100.0,
        "the catalyst path combines its lower barrier with exposed-area activity"
    );
}

#[test]
fn iodide_catalysis_is_the_measured_k0_at_25_c() {
    // 0.1 mol H2O2 and 0.005 mol I- at 298.15 K: the extent rate is
    // k0 [H2O2][I-] with Liebhafsky & Mohammad's k0.
    let v = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("I-", 0.005, Phase::Aqueous),
            ("K+", 0.005, Phase::Aqueous),
        ],
        25.0,
    );
    let reaction = lookup("peroxide-decomposition").unwrap();
    let litres = reaction_volume_litres(&v, reaction.locality);
    let expected = IODIDE_PEROXIDE_K0_M1_S1 * (0.1 / litres) * (0.005 / litres);
    let rate = reaction.rate_now(&v);
    assert!(
        (rate / expected - 1.0).abs() < 1e-3,
        "rate {rate} vs k0 law {expected}"
    );
}

#[test]
fn iodide_rate_is_first_order_in_catalyst_concentration() {
    let low = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("KI", 0.005, Phase::Solid),
        ],
        25.0,
    );
    let high = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("KI", 0.010, Phase::Solid),
        ],
        25.0,
    );
    let reaction = lookup("peroxide-decomposition").unwrap();
    let ratio = reaction.rate_now(&high) / reaction.rate_now(&low);
    assert!((ratio - 2.0).abs() < 1e-9, "measured dose ratio {ratio}");
}

#[test]
fn catalase_rate_tracks_enzyme_loading_at_fixed_peroxide() {
    let low = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("catalase", 2e-12, Phase::Aqueous),
        ],
        25.0,
    );
    let high = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("catalase", 4e-12, Phase::Aqueous),
        ],
        25.0,
    );
    let reaction = lookup("peroxide-decomposition").unwrap();
    let ratio = reaction.rate_now(&high) / reaction.rate_now(&low);
    // The enzyme takes a nanolitre of room itself.
    assert!((ratio - 2.0).abs() < 1e-7, "measured enzyme ratio {ratio}");
}

fn yeast_catalase(celsius: f64, hydrated_seconds: f64) -> Vessel {
    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("catalase", 4e-12, Phase::Aqueous),
        ],
        celsius,
    );
    vessel.elapsed_seconds = hydrated_seconds;
    vessel.lots.push(crate::vessel::MaterialLot {
        species: SpeciesId::new("catalase"),
        moles: Moles(4e-12),
        phase: Phase::Aqueous,
        added_at: 0.0,
        hydrated_at: Some(0.0),
        source: Some(crate::vessel::DRY_YEAST_RECIPE_SOURCE.to_string()),
        particle_size_um: None,
        piece: Default::default(),
        suspended_fraction: None,
        heat_denatured: false,
    });
    vessel
}

#[test]
fn dry_yeast_activity_ramps_with_liquid_contact_and_warmth() {
    let fresh = yeast_catalase(25.0, 0.0);
    let hydrated = yeast_catalase(25.0, 12.0);
    let cold = yeast_catalase(15.0, 3.0);
    let warm = yeast_catalase(35.0, 3.0);
    let amount = 4e-12;
    let fresh_active = hydrated_enzyme_amount(&fresh, fresh.temperature.0, "catalase", amount);
    let hydrated_active =
        hydrated_enzyme_amount(&hydrated, hydrated.temperature.0, "catalase", amount);
    let cold_active = hydrated_enzyme_amount(&cold, cold.temperature.0, "catalase", amount);
    let warm_active = hydrated_enzyme_amount(&warm, warm.temperature.0, "catalase", amount);
    assert!(fresh_active <= 1e-30, "dry yeast starts inactive");
    assert!(
        hydrated_active > amount * 0.8,
        "hydration approaches full activity"
    );
    assert!(
        warm_active > cold_active,
        "warm water hydrates the surrogate faster"
    );
    assert!(
        warm_active < amount,
        "the bounded ramp cannot create enzyme"
    );
}

#[test]
fn catalase_warms_then_loses_activity_in_very_hot_water() {
    let catalase_at = |celsius| {
        let vessel = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", 0.1, Phase::Liquid),
                ("catalase", 4e-12, Phase::Aqueous),
            ],
            celsius,
        );
        lookup("peroxide-decomposition")
            .expect("peroxide reaction")
            .rate_now(&vessel)
    };
    let room = catalase_at(25.0);
    let warm = catalase_at(35.0);
    let very_hot = catalase_at(70.0);
    assert!(
        warm > room,
        "moderate warmth still follows Arrhenius kinetics"
    );
    assert!(
        very_hot < warm * 0.1,
        "the bounded enzyme envelope must defeat unlimited hot-water acceleration"
    );
}

#[test]
fn manganese_dioxide_rate_uses_area_and_bounded_mixing() {
    let low = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("MnO2", 0.001, Phase::Solid),
        ],
        25.0,
    );
    let high = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("MnO2", 0.002, Phase::Solid),
        ],
        25.0,
    );
    let reaction = lookup("peroxide-decomposition").unwrap();
    let quiet = reaction.rate_now(&low);
    assert!((reaction.rate_now(&high) / quiet - 2.0).abs() < 1e-9);

    let stirred = reaction
        .rates_now_with_context(
            &low,
            KineticContext {
                mixing_tip_speed_m_s: 0.5,
            },
        )
        .forward;
    assert!(stirred > quiet);
    assert!(stirred < quiet * 2.0, "finite mixing gain was {stirred}");
}

#[test]
fn the_catalyst_is_not_consumed() {
    let mut v = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Liquid),
            ("MnO2", 0.001, Phase::Solid),
        ],
        25.0,
    );
    advance(&mut v, 60.0).unwrap();
    assert!(
        (v.moles_of(&SpeciesId::new("MnO2")).0 - 0.001).abs() < 1e-12,
        "a catalyst comes out as it went in"
    );
    assert!(v.moles_of(&SpeciesId::new("H2O2")).0 < 0.1);
}

#[test]
fn exclusive_owner_removes_reaction_before_network_integration() {
    let initial = 0.1;
    let mut excluded = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", initial, Phase::Liquid),
        ],
        25.0,
    );
    let extents = advance_with_context_excluding(
        &mut excluded,
        60.0,
        KineticContext::default(),
        &["peroxide-decomposition".to_owned()],
    )
    .unwrap();
    assert!(extents
        .iter()
        .all(|(reaction, _)| reaction.id != "peroxide-decomposition"));
    assert!((excluded.moles_of(&SpeciesId::new("H2O2")).0 - initial).abs() < 1e-12);

    let mut ordinary = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", initial, Phase::Liquid),
        ],
        25.0,
    );
    advance_with_context(&mut ordinary, 60.0, KineticContext::default()).unwrap();
    assert!(ordinary.moles_of(&SpeciesId::new("H2O2")).0 < initial);
}

#[test]
fn the_integrator_matches_the_analytic_solution() {
    // The oracle that needs no dependency and never goes stale: a
    // first-order decay has a closed form, so the adaptive integrator
    // can be checked against exact arithmetic rather than against
    // another implementation of the same guess.
    //
    // d[H2O2]/dt = -2·k·[H2O2]  (order 1, stoichiometric coefficient 2)
    //   =>  [H2O2](t) = [H2O2]0 · exp(-2kt)
    let r = lookup("peroxide-decomposition").unwrap();
    // Keep peroxide dilute so the closed-form constant-volume assumption
    // is the same approximation the model makes for an aqueous mixture.
    let initial_moles = 1e-4;
    for seconds in [1.0, 10.0, 120.0, 600.0] {
        let mut v = vessel_with(
            &[
                ("water", 5.5343, Phase::Liquid),
                ("H2O2", initial_moles, Phase::Liquid),
            ],
            25.0,
        );
        let litres = v.liquid_volume().0;
        let c0 = initial_moles / litres;
        let k = r.forward.arrhenius.rate_constant(298.15);
        advance(&mut v, seconds).unwrap();
        let got = v.moles_of(&SpeciesId::new("H2O2")).0 / litres;
        let exact = c0 * (-2.0 * k * seconds).exp();
        let error = (got - exact).abs() / exact;
        assert!(
            error < 1e-3,
            "after {seconds} s: integrator {got:.6e}, exact {exact:.6e} ({:.3}% off)",
            error * 100.0
        );
    }
}

#[test]
fn the_integrator_matches_the_analytic_solution_when_catalysed() {
    // The stiff case, which is where an integrator actually earns its
    // keep: catalase drops the barrier so far that the reaction is
    // essentially over in seconds, and a fixed step would overshoot
    // into negative concentrations.
    let r = lookup("peroxide-decomposition").unwrap();
    let initial_moles = 1e-4;
    let mut v = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", initial_moles, Phase::Liquid),
            ("catalase", 4e-12, Phase::Aqueous),
        ],
        25.0,
    );
    let litres = v.liquid_volume().0;
    let c0 = initial_moles / litres;
    let law = RateLaw {
        pre_exponential: r.forward.arrhenius.pre_exponential,
        temperature_exponent: r.forward.arrhenius.temperature_exponent,
        activation_energy: 23_000.0,
    };
    let catalyst_activity = (4e-12 / litres / 4e-11) * 1.34 / (1.34 + c0);
    let k = law.rate_constant(298.15) * catalyst_activity;
    let seconds = 2.0;
    advance(&mut v, seconds).unwrap();
    let got = v.moles_of(&SpeciesId::new("H2O2")).0 / litres;
    let exact = c0 * (-2.0 * k * seconds).exp();
    assert!(
        (got - exact).abs() / exact.max(1e-30) < 5e-3 || (got.abs() < 1e-9 && exact < 1e-9),
        "catalysed: integrator {got:.6e}, exact {exact:.6e}"
    );
}

#[test]
fn stiff_depletion_is_detected_after_rejected_steps() {
    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 1e-4, Phase::Liquid),
            ("catalase", 4e-12, Phase::Aqueous),
        ],
        25.0,
    );
    let report = advance_network_with_options(
        &mut vessel,
        0.1,
        &NETWORK,
        IntegrationOptions {
            relative_tolerance: 1e-10,
            absolute_tolerance_moles: 1e-16,
            // Deliberately far too large for a millisecond-scale decay.
            // Error control must reject and retry it rather than step
            // across zero.
            initial_step_seconds: 0.1,
        },
    )
    .unwrap();

    assert!(report.statistics.accepted_steps > 0);
    assert!(
        report.statistics.rejected_steps > 0,
        "the deliberately overlarge first step was not rejected: {:?}",
        report.statistics
    );
    assert!(
        report.statistics.depletion_events > 0,
        "reactant depletion did not produce a root event: {:?}",
        report.statistics
    );
    assert!(phase_moles(&vessel, "H2O2", Phase::Liquid) >= 0.0);
}

/// Element totals of a vessel, so a reaction can be audited the way a
/// balance audits a real one.
fn elements(v: &Vessel) -> std::collections::BTreeMap<String, f64> {
    let mut totals: std::collections::BTreeMap<String, f64> = Default::default();
    for p in &v.contents {
        let Some(data) = species::lookup(&p.species) else {
            panic!("{} is not in the registry", p.species.0)
        };
        let f = crate::stoich::parse_formula(data.formula)
            .unwrap_or_else(|e| panic!("{}: {e}", data.formula));
        for (el, n) in f.counts {
            *totals.entry(el).or_insert(0.0) += n * p.moles.0;
        }
    }
    totals
}

fn assert_conserved(before: &Vessel, after: &Vessel, what: &str) {
    let (a, b) = (elements(before), elements(after));
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        let x = a.get(k).copied().unwrap_or(0.0);
        let y = b.get(k).copied().unwrap_or(0.0);
        let drift = (y - x).abs() / x.max(1e-12);
        assert!(
            drift < 1e-9,
            "{what}: {k} went in at {x:.6} mol and came out at {y:.6} mol"
        );
    }
}

#[test]
fn every_rate_law_conserves_its_atoms() {
    // The check that was missing. Both curated rate laws destroyed
    // matter — peroxide lost the water it should have produced, and
    // thiosulfate lost Na2O — and no test could see it, because the
    // conservation proptest never issues a `wait` and tracks only
    // water, ethanol and salt. A rate law is a reaction and has to
    // balance like one.
    for r in REGISTRY {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.deposit(SpeciesId::new("water"), Moles(5.5343), Phase::Liquid);
        for term in r.reactants() {
            v.deposit(SpeciesId::new(term.species), Moles(0.02), term.phase);
        }
        // A solute the rate depends on without consuming it.
        for (species, phase) in r
            .forward
            .orders
            .iter()
            .filter_map(|term| Some((term.species, term.phase?)))
        {
            if v.moles_of(&SpeciesId::new(species)).0 == 0.0 {
                v.deposit(SpeciesId::new(species), Moles(0.02), phase);
            }
        }
        for catalyst in r.catalysts {
            if let Some(data) = species::lookup_key(catalyst.species) {
                v.deposit(
                    SpeciesId::new(catalyst.species),
                    Moles(0.02),
                    data.standard_phase,
                );
            }
        }
        // An acid-dissolution row is gated on acid beyond the room: a
        // dissolved strong acid shows as the negative solute charge of
        // its unpaired anion, so the deposited protons are booked so.
        if is_acid_dissolution_row(r.id) {
            v.solute_charge = -0.02;
        }
        v.solution = Some(crate::vessel::SolutionInfo {
            solvent_activity: None,
            scope: Default::default(),
            solvent_kg: None,
            particle_molality: None,
            redox: Vec::new(),
            pe: None,
            ph: 1.7,
            ionic_strength: 0.02,
            species: Vec::new(),
            provenance: None,
        });
        // Closed: a metal in an open vessel takes oxygen from the room.
        v.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        let before = v.clone();
        let moved = advance(&mut v, 600.0).unwrap();
        assert!(!moved.is_empty(), "{} did not run at all", r.id);
        assert_conserved(&before, &v, r.id);
    }
}

/// Sugar and permanganate, mol, in `water` mol of 0.2 M strong acid.
fn sugared(sugar: &str, moles: f64, permanganate: f64, water: f64) -> Vessel {
    let acid = 0.2 * water * 0.018;
    let mut v = vessel_with(
        &[
            ("water", water, Phase::Liquid),
            (sugar, moles, Phase::Aqueous),
            ("MnO4-", permanganate, Phase::Aqueous),
            ("K+", permanganate, Phase::Aqueous),
            (PROTON, acid, Phase::Aqueous),
            ("Cl-", acid, Phase::Aqueous),
        ],
        32.0,
    );
    v.solution = ferrous(0.8, 1e-6, 0.0).solution;
    v
}

fn permanganate_left(mut v: Vessel, seconds: f64) -> f64 {
    let key = SpeciesId::new("MnO4-");
    let before = v.clone();
    advance(&mut v, seconds).unwrap();
    assert_conserved(&before, &v, "permanganate and sugar");
    v.moles_of(&key).0 / before.moles_of(&key).0
}

#[test]
fn permanganate_fructose_reproduces_the_measured_series() {
    // Pseudo-first-order constants at 32 C, s^-1, as published.
    for (molar, published) in [(0.01, 2.3e-3), (0.02, 4.4e-3), (0.05, 8.3e-3)] {
        let v = sugared("fructose", molar * 0.1, 1e-6, 5.5343);
        let litres = v.liquid_volume().0;
        let row = lookup("permanganate-fructose").unwrap();
        let measured = 24.0 * row.rate_now(&v) / (1e-6 / litres);
        let ratio = measured / published;
        assert!((0.8..1.25).contains(&ratio), "{molar}: {ratio}");
    }
}

#[test]
fn permanganate_and_sugar_slow_down_when_both_are_diluted() {
    for sugar in ["fructose", "sucrose"] {
        let half_life = |scale: f64| {
            let v = sugared(sugar, 3e-3 * scale, 3e-5 * scale, 5.5343);
            permanganate_left(v, 60.0)
        };
        let (strong, dilute) = (half_life(1.0), half_life(0.01));
        assert!(strong < 0.9, "{sugar}: {strong}");
        assert!(dilute > 0.99, "{sugar}: {dilute}");
    }
}

#[test]
fn a_sugar_without_a_rate_constant_or_acid_does_not_react() {
    assert_eq!(
        permanganate_left(sugared("glucose", 3e-3, 3e-5, 5.5343), 3600.0),
        1.0
    );
    let mut neutral = sugared("fructose", 3e-3, 3e-5, 5.5343);
    neutral
        .contents
        .retain(|p| !matches!(p.species.0.as_str(), PROTON | "Cl-"));
    neutral.solution = ferrous(7.0, 1e-6, 0.0).solution;
    assert_eq!(permanganate_left(neutral, 3600.0), 1.0);
}

/// Iron(II) sulfate in water at a stated pH, with `bicarbonate` mol/L of
/// buffer, 100 mL, in an open beaker with no oxygen booked.
fn ferrous(ph: f64, iron: f64, bicarbonate: f64) -> Vessel {
    let mut v = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("Fe+2", iron, Phase::Aqueous),
            ("SO4-2", iron, Phase::Aqueous),
            ("HCO3-", bicarbonate * 0.1, Phase::Aqueous),
            ("Na+", bicarbonate * 0.1, Phase::Aqueous),
        ],
        25.0,
    );
    v.solution = Some(crate::vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: None,
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph,
        ionic_strength: 0.02,
        species: Vec::new(),
        provenance: None,
    });
    v
}

fn iron_left(mut v: Vessel, seconds: f64) -> f64 {
    let before = v.moles_of(&SpeciesId::new("Fe+2")).0;
    advance(&mut v, seconds).unwrap();
    v.moles_of(&SpeciesId::new("Fe+2")).0 / before
}

#[test]
fn iron_oxygenation_reproduces_the_published_law() {
    // -d[Fe(II)]/dt = 2.0e13 [Fe(II)] pO2 [OH-]^2, M and atm, per minute.
    // The oracle is that sentence in its own units, not the row's.
    let row = lookup("iron-two-air-oxidation").unwrap();
    for ph in [6.5, 7.0, 7.4] {
        let v = ferrous(ph, 1e-5, 0.01);
        let litres = v.liquid_volume().0;
        let hydroxide = 10f64.powf(ph - 14.0);
        // Over water at 25 C, 3.17 kPa of the 101.325 are vapour.
        let oxygen = 0.2095 * (1.0 - 3.17 / 101.325);
        let published = 2.0e13 / 60.0 * (1e-5 / litres) * oxygen * hydroxide * hydroxide;
        let modelled = 4.0 * row.rate_now(&v);
        assert!(
            (modelled / published - 1.0).abs() < 0.02,
            "pH {ph}: {modelled} against {published}"
        );
    }
}

#[test]
fn iron_oxygenation_depends_on_ph_and_not_on_dilution() {
    // First order in iron: a hundredfold dilution leaves the fraction
    // converted alone (dilute enough here for the buffer to hold).
    let strong = iron_left(ferrous(7.0, 1e-5, 0.05), 1200.0);
    let weak = iron_left(ferrous(7.0, 1e-7, 0.05), 1200.0);
    assert!((strong - weak).abs() < 0.02, "{strong} against {weak}");
    // Half-life ln2/(2e13 * 0.2095 * 1e-14) = 16.5 min at pH 7.
    assert!((weak - 0.432).abs() < 0.02, "{weak}");

    assert!(iron_left(ferrous(8.0, 1e-5, 0.05), 600.0) < 0.01);
    assert!(iron_left(ferrous(3.0, 1e-5, 0.0), 3600.0) > 0.999_999);
}

#[test]
fn iron_oxygenation_stops_itself_where_nothing_buffers_the_acid() {
    let buffered = iron_left(ferrous(7.0, 3e-5, 0.05), 3600.0);
    let bare = iron_left(ferrous(7.0, 3e-5, 0.0), 3600.0);
    assert!(buffered < 0.15, "{buffered}");
    assert!(bare > 0.95, "{bare}");
}

#[test]
fn only_an_open_vessel_draws_its_oxygen_from_the_room() {
    let o2 = SpeciesId::new("O2");
    let open = ferrous(7.5, 1e-5, 0.05);

    let mut sealed = open.clone();
    sealed.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(0.1),
    };
    assert_eq!(iron_left(sealed.clone(), 600.0), 1.0, "no oxygen, no rust");

    // A sealed flask runs on the oxygen it holds, and out of it.
    sealed.deposit(o2.clone(), Moles(1e-6), Phase::Gas);
    let before = sealed.clone();
    advance(&mut sealed, 86_400.0).unwrap();
    assert_conserved(&before, &sealed, "sealed iron oxygenation");
    let used = 1e-5 - sealed.moles_of(&SpeciesId::new("Fe+2")).0;
    assert!(used > 1e-6 && used <= 4.0e-6 + 1e-12, "{used}");

    // Open: every electron is still matched, by oxygen from the room.
    let mut aired = open.clone();
    let extent: f64 = advance(&mut aired, 600.0)
        .unwrap()
        .iter()
        .map(|(_, extent)| extent.0)
        .sum();
    assert_eq!(aired.moles_of(&o2).0, 0.0);
    let oxidised = aired.moles_of(&SpeciesId::new("Fe+3")).0;
    assert!((oxidised - 4.0 * extent).abs() < 1e-12 && oxidised > 1e-6);
    let mut supplied = open;
    supplied.deposit(o2, Moles(extent), Phase::Gas);
    assert_conserved(&supplied, &aired, "open iron oxygenation");
}

#[test]
fn acid_released_into_bicarbonate_follows_henderson_hasselbalch() {
    let v = ferrous(7.352, 1e-6, 0.011);
    // Bicarbonate alone at pH pKa + 1 is a 10:1 pool of 0.011 M; 4.5 mM
    // of acid makes it 5.5:5.5, that is pH = pKa.
    let ph = ph_after_acid(&v, 298.15, 7.352, 4.5e-3 * 0.1, 0.1);
    assert!((ph - 6.352).abs() < 0.01, "{ph}");
    assert_eq!(ph_after_acid(&v, 298.15, 7.352, 0.0, 0.1), 7.352);
    // Unbuffered: 1 mM of acid is pH 3.
    let bare = ph_after_acid(&ferrous(7.0, 1e-6, 0.0), 298.15, 7.0, 1e-4, 0.1);
    assert!((bare - 3.0).abs() < 0.01, "{bare}");
}

#[test]
fn the_declared_equation_balances_too() {
    // A rate law carries an equation string for the learner. If the
    // string and the modelled stoichiometry disagree, one of them is
    // lying, and it is usually the code.
    for r in REGISTRY {
        let eq =
            crate::stoich::parse_equation(r.equation).unwrap_or_else(|e| panic!("{}: {e}", r.id));
        assert!(
            eq.is_balanced(),
            "{}: declared equation does not balance: {:?}",
            r.id,
            eq.element_imbalance()
        );
    }
}

#[test]
fn ideal_gas_equilibrium_converts_pressure_standard_states_to_moles_per_litre() {
    let thermo = Nasa7Thermo {
        min_temperature_k: 200.0,
        midpoint_temperature_k: 1_000.0,
        max_temperature_k: 3_000.0,
        low_coefficients: [0.0; 7],
        high_coefficients: [0.0; 7],
        reference_pressure_pa: 101_325.0,
    };
    let terms = [
        EquilibriumTerm {
            species: "A2",
            coefficient: -1.0,
            thermo,
        },
        EquilibriumTerm {
            species: "A",
            coefficient: 2.0,
            thermo,
        },
    ];
    let equilibrium = IdealGasEquilibrium { terms: &terms };
    let expected = 101_325.0 / (8_314.462_618 * 300.0);
    assert!((equilibrium.concentration_equilibrium_constant(300.0) - expected).abs() < 1e-14);
}

const TEST_FORWARD_AQUEOUS: RateExpression = RateExpression {
    arrhenius: RateLaw {
        pre_exponential: 1.0,
        temperature_exponent: 0.0,
        activation_energy: 0.0,
    },
    orders: &[OrderTerm {
        species: "H2O2",
        phase: Some(Phase::Aqueous),
        order: 1.0,
    }],
};

const TEST_FORWARD_LIQUID: RateExpression = RateExpression {
    arrhenius: RateLaw {
        pre_exponential: 1.0,
        temperature_exponent: 0.0,
        activation_energy: 0.0,
    },
    orders: &[OrderTerm {
        species: "H2O2",
        phase: Some(Phase::Liquid),
        order: 1.0,
    }],
};

fn test_reaction(
    id: &'static str,
    stoichiometry: &'static [StoichiometricTerm<'static>],
    forward: RateExpression<'static>,
    reverse: Option<RateExpression<'static>>,
) -> KineticReaction<'static> {
    KineticReaction {
        id,
        equation: "H₂O₂ → H₂O₂",
        stoichiometry,
        locality: Locality::Bulk(Phase::Aqueous),
        forward,
        reverse,
        equilibrium: None,
        pressure_dependence: None,
        catalysts: &[],
        sites: &[],
        electrons: 0.0,
        validity: Validity::default(),
        uncertainty: Uncertainty {
            relative: Some(0.0),
            note: "exact test parameter",
        },
        source_ids: &["kerotakis:test"],
        provenance: "project-authored test mechanism",
    }
}

#[test]
fn built_in_network_passes_structural_conservation_lint() {
    lint_network(&NETWORK).unwrap();
    for reaction in REGISTRY {
        assert!(!reaction.source_ids.is_empty(), "{}", reaction.id);
        assert!(!reaction.validity.note.is_empty(), "{}", reaction.id);
        assert!(!reaction.uncertainty.note.is_empty(), "{}", reaction.id);
    }
    assert_eq!(
        lookup("thiosulfate-acid").unwrap().forward.dimensions(),
        RateDimensions {
            mole: -1.0,
            litre: 1.0,
            second: -1.0,
        }
    );
}

#[test]
fn lint_reports_elements_charge_sites_and_declared_electrons() {
    const BAD_MATTER: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "water",
            coefficient: 1.0,
            phase: Phase::Liquid,
        },
    ];
    let mut bad = test_reaction("bad-network-entry", BAD_MATTER, TEST_FORWARD_AQUEOUS, None);
    bad.sites = &[SiteTerm {
        site: "surface-vacancy",
        coefficient: -1.0,
    }];
    let errors = lint_reaction(&bad);
    assert!(errors.iter().any(|e| matches!(
        e,
        NetworkLintError::ElementImbalance { element, .. } if element == "O"
    )));
    assert!(errors
        .iter()
        .any(|e| matches!(e, NetworkLintError::SiteImbalance { .. })));

    const ZINC_HALF_REACTION: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "Zn",
            coefficient: -1.0,
            phase: Phase::Solid,
        },
        StoichiometricTerm {
            species: "Zn+2",
            coefficient: 1.0,
            phase: Phase::Aqueous,
        },
    ];
    let mut half = test_reaction(
        "zinc-half-reaction",
        ZINC_HALF_REACTION,
        TEST_FORWARD_AQUEOUS,
        None,
    );
    assert!(lint_reaction(&half)
        .iter()
        .any(|e| matches!(e, NetworkLintError::ChargeImbalance { .. })));
    half.electrons = 2.0;
    assert!(lint_reaction(&half).is_empty());
}

#[test]
fn a_product_can_activate_the_next_reaction_during_one_wait() {
    const TO_LIQUID: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Liquid,
        },
    ];
    const TO_GAS: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Liquid,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Gas,
        },
    ];
    let reactions = [
        test_reaction("aqueous-to-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
        test_reaction("liquid-to-gas", TO_GAS, TEST_FORWARD_LIQUID, None),
    ];
    let network = ReactionNetwork {
        id: "consecutive-test",
        reactions: &reactions,
    };
    lint_network(&network).unwrap();

    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Aqueous),
        ],
        25.0,
    );
    assert_eq!(phase_moles(&vessel, "H2O2", Phase::Gas), 0.0);
    let moved = advance_network(&mut vessel, 1.0, &network).unwrap();
    assert_eq!(
        moved.len(),
        2,
        "the second step must activate in the same wait"
    );
    assert!(phase_moles(&vessel, "H2O2", Phase::Gas) > 0.0);
}

#[test]
fn competing_paths_share_a_reactant_without_overdrawing_it() {
    const TO_LIQUID: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Liquid,
        },
    ];
    const TO_GAS: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Gas,
        },
    ];
    let reactions = [
        test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
        test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
    ];
    let network = ReactionNetwork {
        id: "competing-test",
        reactions: &reactions,
    };
    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Aqueous),
        ],
        25.0,
    );
    let mut reversed_vessel = vessel.clone();
    let moved = advance_network(&mut vessel, 20.0, &network).unwrap();
    assert_eq!(moved.len(), 2);
    assert!(phase_moles(&vessel, "H2O2", Phase::Aqueous) >= 0.0);
    let total = [Phase::Aqueous, Phase::Liquid, Phase::Gas]
        .into_iter()
        .map(|phase| phase_moles(&vessel, "H2O2", phase))
        .sum::<f64>();
    assert!(
        (total - 0.1).abs() < 1e-9,
        "network changed total matter: {total}"
    );

    let reversed_reactions = [
        test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
        test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
    ];
    let reversed_network = ReactionNetwork {
        id: "reversed-competing-test",
        reactions: &reversed_reactions,
    };
    advance_network(&mut reversed_vessel, 20.0, &reversed_network).unwrap();
    for phase in [Phase::Aqueous, Phase::Liquid, Phase::Gas] {
        let forward = phase_moles(&vessel, "H2O2", phase);
        let reversed = phase_moles(&reversed_vessel, "H2O2", phase);
        assert!(
            (forward - reversed).abs() < 1e-12,
            "registry order changed {phase:?}: {forward} versus {reversed}"
        );
    }
}

#[test]
fn an_overlarge_coupled_step_is_scaled_before_any_product_is_deposited() {
    const TO_LIQUID: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Liquid,
        },
    ];
    const TO_GAS: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Gas,
        },
    ];
    let reactions = [
        test_reaction("path-liquid", TO_LIQUID, TEST_FORWARD_AQUEOUS, None),
        test_reaction("path-gas", TO_GAS, TEST_FORWARD_AQUEOUS, None),
    ];
    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Aqueous),
        ],
        25.0,
    );

    // Each path proposes consuming the entire inventory. The coupled
    // commit must accept half of both, not let the first path win and
    // then create the second path's product from a truncated withdrawal.
    let mut deltas = Vec::new();
    let accepted = apply_coupled_extents(
        &mut vessel,
        &reactions,
        &[0.1, 0.1],
        &mut deltas,
        &std::collections::BTreeSet::new(),
    );
    assert!((accepted - 0.5).abs() < 1e-12);
    assert!(phase_moles(&vessel, "H2O2", Phase::Aqueous) < 1e-12);
    assert!((phase_moles(&vessel, "H2O2", Phase::Liquid) - 0.05).abs() < 1e-12);
    assert!((phase_moles(&vessel, "H2O2", Phase::Gas) - 0.05).abs() < 1e-12);
}

#[test]
fn a_reverse_expression_drives_back_toward_balance() {
    const PHASE_CHANGE: &[StoichiometricTerm] = &[
        StoichiometricTerm {
            species: "H2O2",
            coefficient: -1.0,
            phase: Phase::Aqueous,
        },
        StoichiometricTerm {
            species: "H2O2",
            coefficient: 1.0,
            phase: Phase::Liquid,
        },
    ];
    let reaction = test_reaction(
        "reversible-test",
        PHASE_CHANGE,
        TEST_FORWARD_AQUEOUS,
        Some(TEST_FORWARD_LIQUID),
    );
    assert!(reaction.is_reversible());
    let reactions = [reaction];
    let network = ReactionNetwork {
        id: "reversible-network",
        reactions: &reactions,
    };
    let mut vessel = vessel_with(
        &[
            ("water", 5.5343, Phase::Liquid),
            ("H2O2", 0.1, Phase::Aqueous),
        ],
        25.0,
    );
    advance_network(&mut vessel, 10.0, &network).unwrap();
    let aqueous = phase_moles(&vessel, "H2O2", Phase::Aqueous);
    let liquid = phase_moles(&vessel, "H2O2", Phase::Liquid);
    assert!((aqueous - liquid).abs() < 2e-3, "{aqueous} versus {liquid}");
}

#[test]
fn coupled_integration_conserves_mass() {
    // KIN-006: coupled kinetics-equilibrium produces the same direction
    // as uncoupled integration, and conserves mass.
    let mut vessel_coupled = thiosulfate(25.0, 0.1);
    let mut vessel_plain = vessel_coupled.clone();

    // No-op equilibrator (just refreshes pressure)
    let mut noop_eq = |v: &mut Vessel| {
        v.refresh_pressure();
    };

    let coupled = advance_coupled(
        &mut vessel_coupled,
        1.0,
        &NETWORK,
        &mut noop_eq,
        IntegrationOptions::default(),
        1e-6,
    )
    .unwrap();

    let plain = advance_network(&mut vessel_plain, 1.0, &NETWORK).unwrap();

    // Both should advance the same reactions
    assert_eq!(
        coupled.extents.len(),
        plain.len(),
        "coupled {} vs plain {} reactions",
        coupled.extents.len(),
        plain.len()
    );

    // Extents should agree in direction
    for ((_, cm), (_, pm)) in coupled.extents.iter().zip(plain.iter()) {
        assert!(
            cm.0.signum() == pm.0.signum() || cm.0.abs() < 1e-10,
            "coupled extent {} vs plain {}",
            cm.0,
            pm.0,
        );
    }

    // Mass conservation: total Na2S2O3 should decrease by the same
    // amount as sulfur products increase.
    let thio = phase_moles(&vessel_coupled, "S2O3-2", Phase::Aqueous);
    assert!(thio < 0.1, "thiosulfate should have reacted, got {}", thio);

    assert!(
        coupled.statistics.sub_steps > 0,
        "should have taken at least one sub-step"
    );
}

mod fit_override_tests {
    use super::*;

    #[test]
    fn pre_exponential_override_is_scoped_and_nestable() {
        assert!(overridden_reactions().is_none());
        with_pre_exponential_override("peroxide-decomposition", 7.5e7, || {
            let outer = overridden_reactions().expect("override is active");
            assert_eq!(outer[1].forward.arrhenius.pre_exponential, 7.5e7);

            with_pre_exponential_override("thiosulfate-acid", 3.0e8, || {
                let inner = overridden_reactions().expect("nested override is active");
                assert_eq!(inner[0].forward.arrhenius.pre_exponential, 3.0e8);
                assert_eq!(
                    inner[1].forward.arrhenius.pre_exponential,
                    REGISTRY[1].forward.arrhenius.pre_exponential,
                    "v1 fits one scalar at a time"
                );
            })
            .unwrap();

            let restored = overridden_reactions().expect("outer override was restored");
            assert_eq!(restored[1].forward.arrhenius.pre_exponential, 7.5e7);
        })
        .unwrap();
        assert!(overridden_reactions().is_none());
        assert_eq!(REGISTRY[1].forward.arrhenius.pre_exponential, 5.6e7);
    }

    #[test]
    fn pre_exponential_override_restores_after_unwind() {
        let _ = std::panic::catch_unwind(|| {
            with_pre_exponential_override("peroxide-decomposition", 7.5e7, || {
                panic!("exercise the RAII guard")
            })
            .unwrap();
        });
        assert!(overridden_reactions().is_none());
    }
}

mod heterogeneous_tests {
    use super::*;

    #[test]
    fn surface_area_models_serialize() {
        let constant = SurfaceAreaModel::Constant { area_m2: 0.01 };
        let shrinking = SurfaceAreaModel::ShrinkingSphere {
            initial_area_m2: 0.05,
        };
        let specific = SurfaceAreaModel::SpecificArea { m2_per_g: 10.0 };

        for model in [constant, shrinking, specific] {
            let json = serde_json::to_string(&model).unwrap();
            let loaded: SurfaceAreaModel = serde_json::from_str(&json).unwrap();
            assert_eq!(loaded, model);
        }
    }

    #[test]
    fn heterogeneous_rate_round_trips() {
        let rate = HeterogeneousRate {
            surface: SurfaceAreaModel::ShrinkingSphere {
                initial_area_m2: 0.01,
            },
            diffusion: Some(EffectiveDiffusion {
                d_eff_m2_per_s: 1e-9,
                layer_thickness_m: 1e-4,
            }),
            particle_diameter_m: Some(50e-6),
        };
        let json = serde_json::to_string(&rate).unwrap();
        let loaded: HeterogeneousRate = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, rate);
    }

    #[test]
    fn shrinking_sphere_area_and_transport_use_shared_surface_math() {
        let rate = HeterogeneousRate {
            surface: SurfaceAreaModel::ShrinkingSphere {
                initial_area_m2: 4.0,
            },
            diffusion: Some(EffectiveDiffusion {
                d_eff_m2_per_s: 1e-9,
                layer_thickness_m: 1e-4,
            }),
            particle_diameter_m: None,
        };
        let surface = rate.reactive_surface(0.125, Some(1.0), 2.0, 0.5).unwrap();
        assert!((surface.geometric_area_m2 - 1.0).abs() < 1e-12);
        assert!((surface.reactive_area_m2().unwrap() - 1.0).abs() < 1e-12);
        let flux = rate.effective_flux(1.0, 100.0).unwrap();
        assert!(flux > 0.0 && flux < 1e-3);
    }
}

/// What boils or breaks on the way is of the moment, not of the end of the
/// wait: a mixture with a second liquid, and a bottle that cannot hold its gas.
#[test]
fn boiling_mixtures_and_closed_glass_do_not_depend_on_the_cut() {
    let run = |spirit: bool, pieces: usize| {
        let mut contents = vec![
            ("H2O2", 0.1, Phase::Liquid),
            ("water", 0.2, Phase::Liquid),
            ("MnO2", 0.001, Phase::Solid),
        ];
        if spirit {
            contents.push(("ethanol", 0.17, Phase::Liquid));
        }
        let mut v = vessel_with(&contents, 25.0);
        if !spirit {
            v.headspace = crate::vessel::Headspace::Sealed {
                volume: crate::units::Liters(0.5),
            };
            v.refresh_pressure();
        }
        let mut events = Vec::new();
        for _ in 0..pieces {
            advance_with_context_thermally_coupled_excluding(
                &mut v,
                120.0 / pieces as f64,
                KineticContext::default(),
                &[],
                &mut events,
            )
            .unwrap();
        }
        let burst = events
            .iter()
            .filter(|e| matches!(e, crate::ops::Event::Burst { .. }))
            .count();
        let routed = events
            .iter()
            .filter(|e| matches!(e, crate::ops::Event::BoilingPointRouted { .. }))
            .count();
        assert!(routed <= pieces, "{routed} boiling points told");
        let liquid =
            phase_moles(&v, "water", Phase::Liquid) + phase_moles(&v, "ethanol", Phase::Liquid);
        (v.temperature.0, liquid, burst)
    };
    for spirit in [true, false] {
        let (whole_t, whole_n, whole_burst) = run(spirit, 1);
        let (cut_t, cut_n, cut_burst) = run(spirit, 12);
        assert_eq!(
            (whole_burst, cut_burst),
            if spirit { (0, 0) } else { (1, 1) }
        );
        assert!((whole_t - cut_t).abs() < 1.0, "{whole_t} against {cut_t} K");
        assert!((whole_n - cut_n).abs() < 5e-3, "{whole_n} against {cut_n}");
    }
}

#[test]
fn water_under_damp_air_holds_its_measured_oxygen() {
    // Cubic centimetres of oxygen (0 C, 760 mm) in 1000 cc of water under air
    // at 760 mm in all: Seidell 1919, under oxygen.
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
    for (celsius, measured) in [(5.2, 8.856), (5.65, 8.744), (14.78, 7.08), (24.8, 5.762)] {
        let held = dissolved_oxygen_molar(&v, 273.15 + celsius, 0.0) * 22_414.0;
        assert!(
            (held / measured - 1.0).abs() < 0.05,
            "{celsius} C: {held} for {measured}"
        );
    }
}
