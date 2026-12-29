//! Unit tests for `crate::clock`.

use super::*;

/// Every gas of every rate law is reported at its own coefficient, not at
/// the reaction extent.
#[test]
fn gas_reports_scale_with_the_coefficient() {
    let mut seen_other_than_one = false;
    for reaction in crate::kinetics::REGISTRY {
        let mut events = Vec::new();
        push_gas_produced(
            &mut events,
            crate::VesselId(1),
            reaction,
            crate::Moles(1e-3),
            10.0,
        );
        for event in events {
            let Event::GasProduced {
                species,
                moles,
                rate_moles_per_second,
                ..
            } = event
            else {
                panic!("only gas reports here");
            };
            let n: f64 = reaction
                .products()
                .filter(|t| t.phase == crate::species::Phase::Gas && t.species == species.0)
                .map(|t| t.coefficient)
                .sum();
            assert!((moles.0 - n * 1e-3).abs() < 1e-15, "{}", reaction.id);
            assert!((rate_moles_per_second - n * 1e-4).abs() < 1e-15);
            seen_other_than_one |= n != 1.0;
        }
    }
    assert!(seen_other_than_one, "no row exercises the coefficient");
}

/// The order is physics, not history: pinned so that a new clock is
/// placed on purpose and a reordering is a reviewed change.
#[test]
fn the_standard_clocks_keep_their_order() {
    let names: Vec<&str> = standard_clocks().iter().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "emulsion",
            "gravity",
            "elapsed",
            "decay",
            // Before the rate laws: what it uses up they must not race.
            "standing",
            "curated-kinetics",
            "gas-mechanisms",
            "fermentation",
            "enzymes",
            // EXP-57. Ahead of the room, because the gas it moves is
            // a composition change and `ambient` spends the heat
            // capacity that change alters.
            "gas-exchange",
            "ambient"
        ]
    );
}

/// The conductance is arithmetic on two catalogue dimensions, so it
/// is checkable with a ruler: pi*0.070*0.095 side plus pi*0.070^2/4
/// base is 0.02474 m^2, and 7.0 W/(m^2 K) of that is 0.1732 W/K.
#[test]
fn a_beakers_conductance_is_arithmetic_on_its_geometry() {
    let area = exchange_area_m2("beaker");
    assert!(
        (area - 0.024_740).abs() < 1e-5,
        "beaker wall area {area} m^2"
    );
    let ua = ambient_conductance_w_per_k("beaker");
    assert!((ua - 0.173_18).abs() < 1e-4, "beaker hA {ua} W/K");
    // An unknown label is a beaker, exactly as the light path is.
    assert_eq!(
        ambient_conductance_w_per_k("v1"),
        ambient_conductance_w_per_k("beaker")
    );
    // A test tube is a much smaller thing and loses much less.
    assert!(ambient_conductance_w_per_k("tube") < ua / 3.0);
}

/// A vessel already at room temperature has nothing to exchange, and
/// half a minute of it is still nothing. The floor is the same 0.01 K
/// the reconciliation pass in `bench.rs` uses.
#[test]
fn a_room_temperature_beaker_says_nothing_in_thirty_seconds() {
    let mut v = Vessel::new(crate::vessel::VesselId(0), "beaker");
    let mut events = Vec::new();
    advance(&mut v, 30.0, ClockContext::default(), &mut events).expect("advances");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::TemperatureChanged { .. })),
        "{events:?}"
    );
    assert!((v.temperature.0 - ROOM_TEMPERATURE.0).abs() < 1e-12);
}

/// The glass is the only thermal mass an empty beaker has: 100 g of
/// borosilicate at 0.83 J/(g K) is 83 J/K, and 83/0.1732 is a 479 s
/// time constant, so an hour is seven and a half of them and almost
/// nothing of a 2471 K excess survives it.
#[test]
fn heat_of_a_wait_is_shared_with_the_room() {
    // Against a fine numerical integration of the same balance.
    for (x, y) in [
        (0.01, 0.0),
        (1.0, 0.0),
        (3.0, 8.0),
        (8.0, 3.0),
        (2.0, 2.0),
        (30.0, 0.0),
    ] {
        let n = 200_000;
        let (mut left, mut all) = (0.0_f64, 0.0_f64);
        for i in 0..n {
            let s = (f64::from(i) + 0.5) / f64::from(n);
            left += (-y * s).exp() * (-x * (1.0 - s)).exp();
            all += (-y * s).exp();
        }
        let share = share_left(x, y);
        assert!(
            (share - left / all).abs() < 1e-6,
            "{x} {y}: {share} {}",
            left / all
        );
    }
    assert!(share_left(1e6, 1e6) < 1e-6 && share_left(1e-12, 0.0) > 0.999_999);
}

#[test]
fn an_empty_beaker_left_at_flame_temperature_cools_on_the_glass_alone() {
    let mut v = Vessel::new(crate::vessel::VesselId(0), "beaker");
    v.temperature = Kelvin(2769.45);
    let mut events = Vec::new();
    advance(&mut v, 3600.0, ClockContext::default(), &mut events).expect("advances");
    let tau = wall_heat_capacity_j_per_k("beaker") / ambient_conductance_w_per_k("beaker");
    let expected = ROOM_TEMPERATURE.0 + (2769.45 - ROOM_TEMPERATURE.0) * (-3600.0 / tau).exp();
    assert!(
        (v.temperature.0 - expected).abs() < 0.5,
        "cooled to {} K, Newton says {expected} K (tau {tau} s)",
        v.temperature.0
    );
    assert!(v.temperature.0 < 373.15, "still {} K", v.temperature.0);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::TemperatureChanged { .. }))
            .count(),
        1,
        "one announcement per vessel per wait: {events:?}"
    );
}

/// A bath is the surroundings; a beaker in a bath is not also a beaker
/// in a room.
#[test]
fn a_thermostatted_vessel_does_not_drift() {
    let mut v = Vessel::new(crate::vessel::VesselId(0), "beaker");
    v.thermal_mode = ThermalMode::Thermostatted(Kelvin(350.0));
    v.temperature = Kelvin(350.0);
    let mut events = Vec::new();
    advance(&mut v, 3600.0, ClockContext::default(), &mut events).expect("advances");
    assert_eq!(v.temperature.0, 350.0);
}

#[test]
fn a_negative_interval_is_no_time_at_all() {
    let mut v = Vessel::new(crate::vessel::VesselId(0), "v1");
    let mut events = Vec::new();
    advance(&mut v, -5.0, ClockContext::default(), &mut events).expect("advances");
    assert!(events.is_empty());
    assert_eq!(v.elapsed_seconds, 0.0);
}

/// 200 mL of water in the default beaker, as a bench pours it.
fn open_beaker_of_water() -> Vessel {
    let mut v = Vessel::new(crate::vessel::VesselId(0), "beaker");
    v.temperature = Kelvin(298.15);
    // 200 g of water is 11.1 mol. The registry key is `water`, not
    // `H2O`: `liquid_volume` resolves the portion through
    // `species::lookup`, and a name it cannot resolve reads as no
    // liquid at all rather than as an error.
    v.deposit(
        SpeciesId::new("water"),
        Moles(200.0 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
        Phase::Liquid,
    );
    v
}

/// The mouth is not the wall, and gas uses the face heat does not.
#[test]
fn the_gas_surface_is_the_mouth_and_not_the_wall() {
    let mouth = free_surface_area_m2("beaker");
    assert!((mouth - std::f64::consts::PI * 0.070 * 0.070 / 4.0).abs() < 1e-9);
    // The wall the room takes heat through is the side plus the base,
    // which is a much larger face than the opening on top.
    assert!(mouth < exchange_area_m2("beaker") / 4.0);
}

/// EXP-57, the defect this clock exists for: a beaker of plain water
/// holds no carbon at all, and the aqueous reservoir was therefore
/// never offered to it. Air does not ask whether carbon is already
/// present, so neither does this.
#[test]
fn an_open_beaker_of_plain_water_takes_up_room_carbon() {
    let mut v = open_beaker_of_water();
    // No carbon: the solver measured a partial pressure of zero, which
    // is the largest driving force there is.
    v.co2_partial_pressure_atm = Some(0.0);
    let mut events = Vec::new();
    advance(&mut v, 3600.0, ClockContext::default(), &mut events).expect("advances");
    assert!(
        v.pending_co2_transfer_mol > 0.0,
        "an open beaker must take up CO2 from the room, got {}",
        v.pending_co2_transfer_mol
    );
}

/// The rate is the published one, arithmetic and all. Cole & Caraco's
/// still-air intercept over a beaker's mouth gives a time constant of
/// about two and a half hours for 200 mL — the number that decides
/// whether a glass left over a lunch break has visibly moved.
#[test]
fn the_uptake_is_the_published_transfer_velocity() {
    let area = free_surface_area_m2("beaker");
    let k_h = crate::properties::henry_at_t(
        crate::properties::henry_lookup("CO2").expect("CO2 is tabulated"),
        298.15,
    )
    .value;

    // The INITIAL slope is the published velocity outright, so a short
    // wait measures `k_L` and nothing else. One second, where the
    // exponential and its tangent agree to a part in ten thousand.
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(0.0);
    let mut events = Vec::new();
    advance(&mut v, 10.0, ClockContext::default(), &mut events).expect("advances");
    let slope = STILL_SURFACE_K_L_M_PER_S * area * k_h * ATMOSPHERIC_CO2_ATM * 1000.0 * 10.0;
    assert!(
        (v.pending_co2_transfer_mol - slope).abs() < slope * 1e-3,
        "the initial rate is k_L*A*K_H*p_air: expected {slope}, got {}",
        v.pending_co2_transfer_mol
    );

    // And an hour is that rate relaxing, not that rate held: the
    // vessel's own partial pressure rises as it fills and closes the
    // gap that drives the next molecule.
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(0.0);
    let mut events = Vec::new();
    advance(&mut v, 3600.0, ClockContext::default(), &mut events).expect("advances");
    let volume_l = v.solvent_volume().0;
    let tau = volume_l / (STILL_SURFACE_K_L_M_PER_S * area * 1000.0);
    let to_equilibrium = k_h * ATMOSPHERIC_CO2_ATM * volume_l;
    let expected = to_equilibrium * (1.0 - (-3600.0 / tau).exp());
    assert!(
        (v.pending_co2_transfer_mol - expected).abs() < expected * 1e-9,
        "expected {expected}, got {}",
        v.pending_co2_transfer_mol
    );
    assert!(
        v.pending_co2_transfer_mol < slope * 360.0,
        "and it must be BELOW the straight line, which is the point"
    );

    // The time constant the doc comment claims, checked rather than
    // asserted in prose.
    assert!(
        (7200.0..11000.0).contains(&tau),
        "the beaker's time constant should be hours, got {tau} s"
    );
}

/// A pressure hint alone is not matter available to leave a vessel.
#[test]
fn supersaturation_without_neutral_inventory_cannot_create_gas() {
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(1.0);
    let mut events = Vec::new();
    advance(&mut v, 86_400.0, ClockContext::default(), &mut events).expect("advances");
    assert_eq!(v.pending_co2_transfer_mol, 0.0);
}

#[test]
fn outward_film_transfer_is_finite_and_reserves_parked_carbon() {
    let mut original = open_beaker_of_water();
    let neutral = 0.001;
    original.deposit(SpeciesId::new("CO2(aq)"), Moles(neutral), Phase::Aqueous);
    let henry = crate::properties::henry_at_t(
        crate::properties::henry_lookup("CO2").unwrap(),
        original.temperature.0,
    )
    .value;
    original.co2_partial_pressure_atm = Some(neutral / (henry * original.solvent_volume().0));
    let mut short = original.clone();
    let mut long = original.clone();
    let mut events = Vec::new();
    GasExchangeClock
        .advance(&mut short, 1.0, &ClockContext::default(), &mut events)
        .unwrap();
    GasExchangeClock
        .advance(&mut long, 3600.0, &ClockContext::default(), &mut events)
        .unwrap();
    assert!(short.pending_co2_transfer_mol < 0.0);
    assert!(long.pending_co2_transfer_mol < short.pending_co2_transfer_mol);
    assert!(
        -long.pending_co2_transfer_mol < neutral,
        "a finite film interval must not discharge the entire inventory"
    );
    assert!(
        events.is_empty(),
        "the aqueous owner announces the actual applied parcel"
    );
    // Even without a solver spending each parked parcel, repeated clock
    // calls cannot reserve more neutral carbon than physically exists.
    for _ in 0..20 {
        GasExchangeClock
            .advance(&mut long, 86_400.0, &ClockContext::default(), &mut events)
            .unwrap();
    }
    assert!(-long.pending_co2_transfer_mol <= neutral);
    assert!(-long.pending_co2_transfer_mol > neutral * 0.99);
    let pending = long.pending_co2_transfer_mol;
    GasExchangeClock
        .advance(&mut long, 0.0, &ClockContext::default(), &mut events)
        .unwrap();
    assert_eq!(long.pending_co2_transfer_mol, pending);
    let mut sealed = original;
    sealed.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::Liters(0.1),
    };
    GasExchangeClock
        .advance(&mut sealed, 3600.0, &ClockContext::default(), &mut events)
        .unwrap();
    assert_eq!(sealed.pending_co2_transfer_mol, 0.0);
}

/// A long enough wait arrives, and does not sail past and come back.
#[test]
fn the_transfer_never_overshoots_equilibrium() {
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(0.0);
    // The clock works from the vessel's OWN volume, through the
    // registry's density for water; 200 g is near enough 0.2 L but not
    // exactly, and a ceiling checked against a rounder number than the
    // one the code used is a test that fails for arithmetic reasons.
    let volume_l = v.solvent_volume().0;
    let mut events = Vec::new();
    advance(
        &mut v,
        86_400.0 * 30.0,
        ClockContext::default(),
        &mut events,
    )
    .expect("advances");
    let k_h = crate::properties::henry_at_t(
        crate::properties::henry_lookup("CO2").expect("CO2 is tabulated"),
        298.15,
    )
    .value;
    let to_equilibrium = k_h * ATMOSPHERIC_CO2_ATM * volume_l;
    assert!(
        v.pending_co2_transfer_mol <= to_equilibrium * (1.0 + 1e-9),
        "a month of waiting must not overshoot: {} vs {to_equilibrium}",
        v.pending_co2_transfer_mol
    );
}

/// A sealed vessel has a headspace the aqueous adapter already owns.
/// Two engines moving the same CO2 would move it twice.
#[test]
fn a_sealed_vessel_exchanges_nothing_with_the_room() {
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(0.0);
    v.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(0.05),
    };
    let mut events = Vec::new();
    advance(&mut v, 86_400.0, ClockContext::default(), &mut events).expect("advances");
    assert_eq!(v.pending_co2_transfer_mol, 0.0);
}

/// The defect that would have left the hydroxide half of EXP-57
/// cosmetic. A solution that CONSUMES carbon dioxide takes up far more
/// than Henry's law alone permits, and a ceiling set at the Henry
/// figure let a beaker of alkali absorb one 7500th of what it should —
/// which over any wait a bench would actually type is indistinguishable
/// from inert.
#[test]
fn an_alkaline_vessel_may_take_up_more_than_henry_allows() {
    let mut v = open_beaker_of_water();
    v.co2_partial_pressure_atm = Some(0.0);
    // What the aqueous solver would have measured for a bench-strength
    // hydroxide: 0.1 mol/L in 200 mL.
    v.free_hydroxide = 0.02;
    let mut events = Vec::new();
    advance(
        &mut v,
        86_400.0 * 365.0,
        ClockContext::default(),
        &mut events,
    )
    .expect("advances");

    let k_h = crate::properties::henry_at_t(
        crate::properties::henry_lookup("CO2").expect("CO2 is tabulated"),
        298.15,
    )
    .value;
    let henry_only = k_h * ATMOSPHERIC_CO2_ATM * v.solvent_volume().0;
    assert!(
        v.pending_co2_transfer_mol > henry_only * 100.0,
        "the hydroxide sink must lift the ceiling: took {} against a \
         Henry capacity of {henry_only}",
        v.pending_co2_transfer_mol
    );
    // Still bounded by the alkali that is actually there.
    assert!(
        v.pending_co2_transfer_mol <= 0.02 + henry_only + 1e-12,
        "and not more than the hydroxide can consume, got {}",
        v.pending_co2_transfer_mol
    );
}

/// A thousand one-second waits and one thousand-second wait must move
/// the same carbon. They cannot be identical — the long wait sees the
/// gap close as it goes and the short ones do not — but they must not
/// differ by everything, which is what a floor applied to the EARNING
/// rather than the SPENDING did: a second's uptake is 2.9e-10 mol,
/// under [`CO2_TRANSFER_FLOOR_MOL`], and every one of the thousand was
/// thrown away.
#[test]
fn a_thousand_short_waits_are_not_nothing() {
    let mut short = open_beaker_of_water();
    short.co2_partial_pressure_atm = Some(0.0);
    let mut events = Vec::new();
    for _ in 0..1000 {
        advance(&mut short, 1.0, ClockContext::default(), &mut events).expect("advances");
    }

    let mut long = open_beaker_of_water();
    long.co2_partial_pressure_atm = Some(0.0);
    let mut events = Vec::new();
    advance(&mut long, 1000.0, ClockContext::default(), &mut events).expect("advances");

    assert!(
        short.pending_co2_transfer_mol > long.pending_co2_transfer_mol * 0.9,
        "a thousand seconds a second at a time moved {} mol against {} mol in one go",
        short.pending_co2_transfer_mol,
        long.pending_co2_transfer_mol
    );
}

/// What one interval took up and nobody booked yet counts in the next, so
/// waits without a solve between them end where one long wait does.
#[test]
fn unbooked_uptake_closes_the_gap_for_the_next_interval() {
    let taken = |pieces: usize| {
        let mut v = open_beaker_of_water();
        v.co2_partial_pressure_atm = Some(0.0);
        for _ in 0..pieces {
            advance(
                &mut v,
                86_400.0 / pieces as f64,
                ClockContext::default(),
                &mut Vec::new(),
            )
            .expect("advances");
        }
        v.pending_co2_transfer_mol
    };
    let (whole, cut) = (taken(1), taken(24));
    assert!((whole / cut - 1.0).abs() < 1e-6, "{whole} against {cut}");
    let held = co2_spending_floor_mol(&open_beaker_of_water()) * 100.0;
    assert!(whole < held * 1.1, "{whole} against {held}");
}

/// A vessel no solver has looked at has no measured pressure, and a
/// missing measurement is not a zero one — reading it as zero would
/// carbonate every unsolved beaker on the bench at full tilt.
#[test]
fn an_unsolved_vessel_exchanges_nothing() {
    let mut v = open_beaker_of_water();
    assert_eq!(v.co2_partial_pressure_atm, None);
    let mut events = Vec::new();
    advance(&mut v, 86_400.0, ClockContext::default(), &mut events).expect("advances");
    assert_eq!(v.pending_co2_transfer_mol, 0.0);
}

/// A solution above 100 °C comes to room temperature with all its water,
/// however long the wait, and the time after that is left for drying.
#[test]
fn a_long_wait_boils_nothing_away() {
    let mut v = Vessel::new(crate::VesselId(0), "beaker");
    for (key, moles, phase) in [
        ("water", 0.2767, Phase::Liquid),
        ("Mg+2", 0.01, Phase::Aqueous),
        ("Cl-", 0.02, Phase::Aqueous),
    ] {
        v.deposit(SpeciesId::new(key), Moles(moles), phase);
    }
    let water = v.moles_of(&SpeciesId::new("water")).0;
    for days in [1.0, 40.0] {
        let mut hot = v.clone();
        hot.temperature = Kelvin(376.0);
        let seconds = days * 86_400.0;
        AmbientClock
            .advance(&mut hot, seconds, &ClockContext::default(), &mut Vec::new())
            .expect("advances");
        assert!((hot.temperature.0 - ROOM_TEMPERATURE.0).abs() < 0.01);
        assert_eq!(hot.moles_of(&SpeciesId::new("water")).0, water);
        let dries: f64 = hot.airings.iter().map(|stretch| stretch.seconds).sum();
        assert!(dries > 0.98 * seconds && dries < seconds, "{dries}");
    }
}
