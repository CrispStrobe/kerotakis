use super::*;

use crate::species::SpeciesId;

/// The product water is absent at the start, so the extent probe is tiny.
#[test]
fn an_unreachable_reaction_has_no_extent_of_any_size() {
    let network = crate::kinetics::NETWORK;
    let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
    for (species, moles, phase) in [
        ("water", 0.28, Phase::Liquid),
        ("H2O2", 0.005, Phase::Liquid),
        ("Cu+2", 1e-4, Phase::Aqueous),
    ] {
        vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
    }
    let reachable = |vessel: &Vessel, id: &str| {
        let index = network.reactions.iter().position(|r| r.id == id).unwrap();
        reachable_reactions(vessel, network.reactions)[index]
    };
    assert!(!reachable(&vessel, "iron-two-air-oxidation"));
    vessel.deposit(SpeciesId::new("Fe+2"), Moles(1e-4), Phase::Aqueous);
    assert!(reachable(&vessel, "iron-two-air-oxidation"));
}

/// The solve that ends when a reagent runs out can leave it a rounding error
/// above the mark. The next one has to get past that.
#[test]
fn a_reagent_that_just_ran_out_does_not_stop_the_next_solve() {
    for over in [0.0, 3.8e-25, 1e-20, 9e-18] {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        for (species, moles, phase) in [
            ("water", 5.5, Phase::Liquid),
            ("H2O2", DEPLETION_EVENT + over, Phase::Liquid),
            ("MnO2", 0.01, Phase::Solid),
        ] {
            vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
        }
        let done = advance_network_with_options(
            &mut vessel,
            3600.0,
            &crate::kinetics::NETWORK,
            IntegrationOptions::default(),
        );
        assert!(done.is_ok(), "{over:e}: {done:?}");
    }
}

fn zinc_under_air(water_mol: f64) -> Vessel {
    let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
    vessel.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(1.0),
    };
    for (species, moles, phase) in [
        ("water", water_mol, Phase::Liquid),
        ("O2", 8.56e-3, Phase::Gas),
        ("Zn", 0.5, Phase::Solid),
    ] {
        vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
    }
    vessel
}

fn oxygen_used(vessel: &Vessel, seconds: f64, tip_speed: f64) -> (f64, Vessel) {
    let mut after = vessel.clone();
    let context = KineticContext {
        mixing_tip_speed_m_s: tip_speed,
    };
    advance_network_with_context_and_options(
        &mut after,
        seconds,
        &crate::kinetics::NETWORK,
        IntegrationOptions::default(),
        context,
    )
    .unwrap();
    let gas = |v: &Vessel| phase_moles(v, "O2", Phase::Gas);
    (gas(vessel) - gas(&after), after)
}

/// Plenty of metal takes what is dissolved and then what the surface lets
/// in: k·A·c, with the water nearly empty of oxygen.
#[test]
fn metal_under_water_gets_the_oxygen_that_crosses_the_surface() {
    let start = zinc_under_air(5.55);
    let full = dissolved_oxygen_in(&start);
    let (first, after) = oxygen_used(&start, 6.0 * 3600.0, 0.0);
    assert!(after.oxygen_deficit > 0.5, "{}", after.oxygen_deficit);
    let (second, _) = oxygen_used(&after, 6.0 * 3600.0, 0.0);
    let film = oxygen_exchange_per_s(&start, KineticContext::default()) * full * 6.0 * 3600.0;
    assert!(second < film && second > 0.5 * film, "{second:e} {film:e}");
    assert!(first > second && first < film + full, "{first:e}");
    // Two waits are one wait.
    let (whole, _) = oxygen_used(&start, 12.0 * 3600.0, 0.0);
    assert!((whole / (first + second) - 1.0).abs() < 1e-3);
}

#[test]
fn stirring_and_a_thin_film_of_water_let_more_oxygen_in() {
    let still = oxygen_used(&zinc_under_air(5.55), 3600.0, 0.0).0;
    let stirred = oxygen_used(&zinc_under_air(5.55), 3600.0, 0.3).0;
    assert!(stirred > 3.0 * still, "{stirred:e} {still:e}");
    let rate = |water: f64| {
        let vessel = zinc_under_air(water);
        oxygen_exchange_per_s(&vessel, KineticContext::default()) * dissolved_oxygen_in(&vessel)
    };
    assert!(rate(0.01) > 5.0 * rate(5.55));
}

#[test]
fn heat_enters_the_jacobian_without_rounding_noise() {
    let mut vessel = Vessel::new(crate::VesselId(0), "flask");
    for (key, moles) in [("H2O2", 0.1), ("catalase", 1.0e-6)] {
        vessel.deposit(SpeciesId::new(key), Moles(moles), Phase::Liquid);
    }
    let network = crate::kinetics::NETWORK;
    let n = network.reactions.len();
    let index = network
        .reactions
        .iter()
        .position(|r| r.id == "peroxide-decomposition")
        .unwrap();
    let mut enthalpies = vec![0.0; n];
    enthalpies[index] = -196_000.0;
    let intermediates = intermediate_keys(network.reactions);
    let system = ExtentSystem {
        vessel: &vessel,
        reactions: network.reactions,
        context: KineticContext::default(),
        intermediates: &intermediates,
        enthalpies: &enthalpies,
        room_w_per_k: 0.0,
        rate_cooling_k: 0.0,
        held_at_k: None,
        oxygen: None,
    };
    let rate = |x: f64| {
        let mut extents = vec![0.0; n];
        extents[index] = x;
        system.rhs_values(&extents)[index]
    };
    let secant = (rate(1.0e-7) - rate(0.0)) / 1.0e-7;
    let mut direction = vec![0.0; n];
    direction[index] = 1.0;
    let mut product = vec![0.0; n];
    system.jacobian_vector(&vec![0.0; n], &direction, &mut product);
    assert!(secant > 0.0, "heat outruns the reagent it uses: {secant}");
    assert!(
        // The extent probe is too small to see 0.1 mol of peroxide
        // shrink, a 3 % term here.
        (product[index] / secant - 1.0).abs() < 0.05,
        "{} against {secant}",
        product[index]
    );
}

#[test]
fn rounding_on_an_absent_reagent_does_not_cancel_the_step() {
    let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
    for (key, moles, phase) in [
        ("Fe", 0.1755, Phase::Solid),
        ("water", 0.2767, Phase::Liquid),
        ("O2", 5.0e-4, Phase::Gas),
    ] {
        vessel.deposit(SpeciesId::new(key), Moles(moles), phase);
    }
    let network = crate::kinetics::NETWORK;
    let index = |id: &str| network.reactions.iter().position(|r| r.id == id).unwrap();
    let (absent, rusting) = (index("peroxide-decomposition"), index("iron-corrosion"));
    let intermediates = intermediate_keys(network.reactions);
    for noise in [4.8e-27, -4.8e-27] {
        let mut extents = vec![0.0; network.reactions.len()];
        extents[absent] = noise;
        extents[rusting] = 1.0e-4;
        let system = ExtentSystem {
            vessel: &vessel,
            reactions: network.reactions,
            context: KineticContext::default(),
            intermediates: &intermediates,
            enthalpies: &[],
            room_w_per_k: 0.0,
            rate_cooling_k: 0.0,
            held_at_k: None,
            oxygen: None,
        };
        drop_noise_extents(&system, 1e-12, &mut extents);
        assert_eq!(extents[absent], 0.0);
        assert_eq!(extents[rusting], 1.0e-4);
        let mut after = vessel.clone();
        assert_eq!(commit_extents(&mut after, &network, &extents), 1.0);
        assert!((phase_moles(&after, "O2", Phase::Gas) - 2.0e-4).abs() < 1e-12);
    }
}
