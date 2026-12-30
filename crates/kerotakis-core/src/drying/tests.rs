use super::*;

use crate::vessel::VesselId;

const DAY: f64 = 86_400.0;

fn beaker(contents: &[(&str, f64, Phase)]) -> Vessel {
    let mut vessel = Vessel::new(VesselId(1), "beaker");
    for (key, moles, phase) in contents {
        vessel.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    vessel.temperature = crate::clock::ROOM_TEMPERATURE;
    vessel
}

fn airing(vessel: &Vessel, seconds: f64) -> Airing {
    let glass = crate::clock::ambient_conductance_w_per_k(&vessel.label);
    Airing {
        seconds,
        from_k: vessel.temperature.0,
        room: Some((glass, crate::clock::ROOM_TEMPERATURE.0)),
    }
}

fn dried(vessel: &mut Vessel, seconds: f64) -> f64 {
    let was = vessel.moles_of(&SpeciesId::new("water")).0;
    let airing = airing(vessel, seconds);
    dry(vessel, &airing, 0.0, &mut Vec::new());
    was - vessel.moles_of(&SpeciesId::new("water")).0
}

#[test]
fn cooling_for_rates_tracks_the_surface_without_spending_water_twice() {
    let mut vessel = beaker(&[("water", 12.0, Phase::Liquid)]);
    let g = crate::clock::ambient_conductance_w_per_k(&vessel.label);
    let before = vessel.clone();
    let cooling = SurfaceCooling::predict(&vessel, g, 120.0);
    assert!(cooling.at(120.0) > 0.0);
    assert_eq!(vessel.temperature, before.temperature);
    assert!(dried(&mut vessel, 120.0) > 0.0);
    let actual = before.temperature.0 - vessel.temperature.0;
    assert!((actual - cooling.at(120.0)).abs() < 1e-4);
    vessel.thermal_mode = crate::vessel::ThermalMode::Thermostatted(vessel.temperature);
    assert_eq!(SurfaceCooling::predict(&vessel, g, 120.0).at(120.0), 0.0);
}

#[test]
fn rates_follow_the_drying_path_through_hot_and_cold_waits() {
    for c in [5.0, 52.0] {
        let mut v = beaker(&[
            ("water", 2.77, Phase::Liquid),
            ("ethanol", 0.003, Phase::Liquid),
        ]);
        v.temperature = Kelvin(273.15 + c);
        let before = serde_json::to_string(&v).unwrap();
        let g = crate::clock::ambient_conductance_w_per_k(&v.label);
        let forecast = SurfaceCooling::predict(&v, g, 600.0);
        assert_eq!(forecast.at(0.0), 0.0);
        assert_eq!(serde_json::to_string(&v).unwrap(), before);
        for seconds in [60.0, 300.0, 600.0] {
            let mut sample = v.clone();
            let a = airing(&sample, seconds);
            let actual = dry(&mut sample, &a, 0.0, &mut Vec::new());
            let expected = forecast.at(seconds);
            assert!(
                (actual - expected).abs() < 0.015,
                "{c} {seconds} {expected} {actual}"
            );
        }
        // The cold sample warms towards the dew point. Condensation
        // and evaporation can nearly cancel over the full ten minutes.
        let mut final_sample = v.clone();
        let final_drop = dry(&mut final_sample, &airing(&v, 600.0), 0.0, &mut Vec::new());
        assert!((forecast.at(600.0) - final_drop).abs() < 1e-10);
        if c < 25.0 {
            assert!(forecast.at(60.0) < 0.0, "{}", forecast.at(60.0));
        } else {
            assert!(forecast.at(600.0) > 0.02);
        }
        v.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        assert_eq!(SurfaceCooling::predict(&v, g, 600.0).at(600.0), 0.0);
    }
}

/// Water in air at 25 °C has 0.25 cm²/s, ethanol 0.12 and acetone 0.11.
#[test]
fn heavy_vapours_spread_more_slowly() {
    for (key, cm2) in [("water", 0.25), ("ethanol", 0.12), ("propanone", 0.11)] {
        assert!(species::lookup_key(key).is_some(), "{key}");
        let d = diffusivity(key, 298.15) * 1e4;
        assert!((d / cm2 - 1.0).abs() < 0.1, "{key}: {d}");
    }
}

/// Sparrow and co-workers weighed pans of water cooler than the room, full
/// to the rim: Sh = 0.764 Sc^(1/3) Ra^0.205 on the diameter, for Ra from
/// 2·10⁴ to 6·10⁵ (as given by Bower and Saylor 2009). Other pans in another
/// room than the relation used here comes from.
#[test]
fn full_pans_dry_as_others_have_weighed_them() {
    for (width, lift) in [(0.089, -0.004), (0.15, -0.004), (0.18, -0.003)] {
        let t = 295.0;
        let d = diffusivity("water", t);
        let nu = AIR_VISCOSITY * (t / 298.15_f64).powf(1.75);
        let ra = GRAVITY * -lift * width * width * width / nu.powi(2) * PRANDTL;
        assert!((2e4..6e5).contains(&ra), "{ra}");
        let measured = width / (0.764 * (nu / d).cbrt() * ra.powf(0.205));
        let mouth = Mouth {
            width,
            below: 0.0,
            diffusion_m: 0.0,
        };
        let ours = mouth.still_air_m(d, t, lift);
        assert!(
            (0.55..1.2).contains(&(ours / measured)),
            "{ours} {measured}"
        );
    }
}

/// Below the rim the air has to be crossed first, at most by diffusion.
#[test]
fn a_narrow_column_stays_still_and_a_wide_one_turns_over() {
    assert_eq!(turning_over(1e5, 0.10, 0.016), 1.0);
    assert!(turning_over(1e5, 0.05, 0.10) > 2.0);
}

#[test]
fn a_beaker_of_water_loses_a_gram_or_two_a_day_and_stays_near_the_room() {
    let mut vessel = beaker(&[("water", 5.55, Phase::Liquid)]);
    let grams = crate::constants::WATER_MOLAR_MASS_G_PER_MOL * dried(&mut vessel, DAY);
    assert!((0.5..3.0).contains(&grams), "{grams}");
    // Air of 25 °C and 50 % has its wet bulb at 18 °C.
    let c = vessel.temperature.0 - 273.15;
    assert!((18.0..25.0).contains(&c), "{c}");
}

#[test]
fn a_day_is_the_sum_of_its_hours() {
    let start = [
        ("water", 2.0, Phase::Liquid),
        ("ethanol", 0.5, Phase::Liquid),
    ];
    let (mut once, mut hourly) = (beaker(&start), beaker(&start));
    let long = dried(&mut once, DAY);
    let short: f64 = (0..24).map(|_| dried(&mut hourly, DAY / 24.0)).sum();
    assert!((long / short - 1.0).abs() < 0.03, "{long} {short}");
    let spirit = |v: &Vessel| v.moles_of(&SpeciesId::new("ethanol")).0;
    assert!((spirit(&once) - spirit(&hourly)).abs() < 0.01);
}

#[test]
fn spirit_loses_its_alcohol_first() {
    let mut vessel = beaker(&[
        ("water", 2.0, Phase::Liquid),
        ("ethanol", 0.5, Phase::Liquid),
    ]);
    let water = dried(&mut vessel, DAY) / 2.0;
    let ethanol = 1.0 - vessel.moles_of(&SpeciesId::new("ethanol")).0 / 0.5;
    assert!(ethanol > 3.0 * water, "{ethanol} {water}");
}

/// Over its saturated solution salt holds 75 % humidity and magnesium
/// chloride 33 % (Greenspan 1977): in a room of 50 % one dries up and the
/// other does not.
#[test]
fn salt_dries_up_and_magnesium_chloride_stays_wet() {
    let salt = [
        ("water", 0.5, Phase::Liquid),
        ("Na+", 0.01, Phase::Aqueous),
        ("Cl-", 0.01, Phase::Aqueous),
    ];
    let mut vessel = beaker(&salt);
    dried(&mut vessel, 60.0 * DAY);
    assert!(vessel.moles_of(&SpeciesId::new("water")).0 < 1e-6);
    let mut vessel = beaker(&[
        ("water", 0.5, Phase::Liquid),
        ("Mg+2", 0.02, Phase::Aqueous),
        ("Cl-", 0.04, Phase::Aqueous),
    ]);
    dried(&mut vessel, 60.0 * DAY);
    let left = vessel.moles_of(&SpeciesId::new("water")).0;
    assert!((0.05..0.35).contains(&left), "{left}");
    // At rest: nothing more goes.
    assert!(dried(&mut vessel, 10.0 * DAY) < 0.05 * left);
}

/// A film of water is gone within hours, and by the next day the glass has
/// the room's temperature again.
#[test]
fn a_vessel_that_dried_up_warms_again() {
    let mut vessel = beaker(&[("water", 0.02, Phase::Liquid), ("SiO2", 0.1, Phase::Solid)]);
    dried(&mut vessel, DAY);
    assert_eq!(vessel.moles_of(&SpeciesId::new("water")).0, 0.0);
    let below = crate::clock::ROOM_TEMPERATURE.0 - vessel.temperature.0;
    assert!(below.abs() < 0.01, "{below}");
}

/// A hot solution, a solution that turns to crystals: one long wait is worth
/// many short ones.
#[test]
fn long_waits_do_not_run_ahead_of_themselves() {
    let left = |salt: [(&str, f64); 2], kelvin: f64, waits: usize, days: f64| {
        let mut vessel = beaker(&[
            ("water", 0.2767, Phase::Liquid),
            (salt[0].0, salt[0].1, Phase::Aqueous),
            (salt[1].0, salt[1].1, Phase::Aqueous),
        ]);
        vessel.temperature = Kelvin(kelvin);
        for _ in 0..waits {
            dried(&mut vessel, days * DAY / waits as f64);
            // What the aqueous engine does after each wait.
            crate::solubility::crystallise_by_the_curves(&mut vessel);
        }
        vessel.moles_of(&SpeciesId::new("water")).0
    };
    let bittern = [("Mg+2", 0.01), ("Cl-", 0.02)];
    let (one, many) = (
        left(bittern, 370.0, 1, 40.0),
        left(bittern, 370.0, 120, 40.0),
    );
    assert!((0.09..0.19).contains(&many), "{many}");
    assert!((one / many - 1.0).abs() < 0.03, "{one} {many}");
    let brine = [("Na+", 0.0171), ("Cl-", 0.0171)];
    let (one, many) = (left(brine, 298.15, 1, 4.0), left(brine, 298.15, 96, 4.0));
    let gone = |left: f64| 0.2767 - left;
    assert!((gone(one) / gone(many) - 1.0).abs() < 0.03, "{one} {many}");
    assert_eq!(left(brine, 298.15, 1, 20.0), 0.0);
    assert_eq!(left(brine, 298.15, 40, 20.0), 0.0);
}

#[test]
fn a_lid_keeps_the_water_in() {
    let mut vessel = beaker(&[("water", 1.0, Phase::Liquid)]);
    vessel.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(0.2),
    };
    assert_eq!(dried(&mut vessel, DAY), 0.0);
}

#[test]
fn what_leaves_is_told() {
    let mut vessel = beaker(&[
        ("water", 1.0, Phase::Liquid),
        ("propanone", 0.1, Phase::Liquid),
    ]);
    let mut events = Vec::new();
    let airing = airing(&vessel, 3600.0);
    dry(&mut vessel, &airing, 0.0, &mut events);
    for key in ["water", "propanone"] {
        let told: f64 = events
            .iter()
            .filter_map(Event::left_as_gas)
            .filter(|(_, species, _)| species.0 == key)
            .map(|(_, _, moles)| moles.0)
            .sum();
        let was = if key == "water" { 1.0 } else { 0.1 };
        let left = vessel.moles_of(&SpeciesId::new(key)).0;
        assert!(told > 0.0 && (was - left - told).abs() < 1e-12, "{key}");
    }
}

/// Per cent of humidity over the saturated solutions at 25 °C: L. Greenspan,
/// J. Res. Natl. Bur. Stand. 81A (1977) 89, table 2. The bench has none of
/// them: it has solubilities, boiling points, heats of dilution and pressures
/// over weaker solutions. Calcium chloride is not in that table.
#[test]
fn saturated_salts_hold_the_air_as_dry_as_measured() {
    for (key, measured, within) in [
        ("KOH", 8.23, 2.0),
        ("LiBr", 6.37, 2.0),
        ("LiCl", 11.30, 4.0),
        ("MgCl2", 32.78, 7.5),
        ("NaI", 38.17, 7.0),
        ("K2CO3", 43.16, 2.0),
        ("Mg(NO3)2", 52.89, 6.5),
        ("KI", 68.86, 2.0),
        ("SrCl2", 70.85, 6.0),
        ("NaNO3", 74.25, 2.5),
        ("NaCl", 75.29, 1.0),
        ("NH4Cl", 78.57, 1.0),
        ("(NH4)2SO4", 80.99, 3.0),
        ("KCl", 84.34, 1.0),
        ("KNO3", 93.58, 2.0),
    ] {
        let ln = Melted::of(&beaker(&[(key, 0.1, Phase::Solid)]))
            .read(0.0, 298.15)
            .unwrap();
        let over = 100.0 * ln.exp();
        assert!((over - measured).abs() < within, "{key}: {over}");
    }
}

#[test]
fn what_is_drier_than_the_room_draws_water_from_it() {
    for (key, moles, wet) in [
        ("NaOH", 0.1, true),
        ("CaCl2", 0.09, true),
        ("K2CO3", 0.04, true),
        ("NaCl", 0.17, false),
        ("KNO3", 0.1, false),
        ("CaCO3", 0.1, false),
    ] {
        let mut vessel = beaker(&[(key, moles, Phase::Solid)]);
        let taken = -dried(&mut vessel, 86400.0);
        assert!(vessel.moles_of(&SpeciesId::new("water")).0 >= 0.0);
        // Some tenths of a gram a day, as much as a beaker of water loses.
        let expected = if wet { 0.002..0.08 } else { 0.0..1e-12 };
        assert!(expected.contains(&taken), "{key}: {taken}");
    }
}

#[test]
fn it_stops_where_its_vapour_is_the_rooms() {
    let mut vessel = beaker(&[("NaOH", 0.02, Phase::Solid)]);
    let taken = -dried(&mut vessel, 200.0 * 86400.0);
    let more = Melted::of(&beaker(&[("NaOH", 0.02, Phase::Solid)]));
    let over = more.read(taken, 298.15).unwrap().exp();
    assert!((over - ROOM_HUMIDITY).abs() < 0.01, "{over}");
}

#[test]
fn a_strong_solution_draws_water_and_a_weak_one_loses_it() {
    let lye = |water: f64| {
        beaker(&[
            ("water", water, Phase::Liquid),
            ("Na+", 0.5, Phase::Aqueous),
            ("OH-", 0.5, Phase::Aqueous),
        ])
    };
    assert!(dried(&mut lye(1.5), 3600.0) < 0.0);
    assert!(dried(&mut lye(20.0), 3600.0) > 0.0);
}

#[test]
fn taper_changes_resistance_in_both_directions() {
    let label = "flask_p_pet_3_0x60_120x60_150x20_180x20";
    let glass = crate::foam::custom_flask(label).unwrap();
    // 30 mm neck + 30/3 mm shoulder + 90/9 mm body.
    assert!((glass.air_path_m(0.150) - 0.050).abs() < 1e-12);
    assert!((glass.air_path_m(0.045) - 0.0375).abs() < 1e-12);
    assert!((glass.air_path_m(0.010) - 0.010).abs() < 1e-12);
    assert_eq!(glass.air_path_m(0.0), 0.0);
    let mut vessel = beaker(&[("water", 5.0, Phase::Liquid)]);
    vessel.label = label.into();
    let area = crate::clock::free_surface_area_m2(label);
    let litres = vessel.liquid_volume().0;
    let opening = mouth_at(&vessel, area);
    let full = opening(0.0);
    assert!(opening(-0.5 * litres).diffusion_m > full.diffusion_m);
    assert!(full.diffusion_m < full.below);
    for (celsius, direction) in [(5.0, -1.0), (35.0, 1.0)] {
        let mut sample = vessel.clone();
        sample.temperature = Kelvin(celsius + 273.15);
        assert!(dried(&mut sample, 60.0) * direction > 0.0);
    }
}

#[test]
fn water_condenses_into_a_beaker_colder_than_the_dew_point() {
    let loses = |celsius: f64| {
        let mut vessel = beaker(&[("water", 5.0, Phase::Liquid)]);
        vessel.temperature = Kelvin(celsius + 273.15);
        let airing = Airing {
            seconds: 60.0,
            from_k: vessel.temperature.0,
            room: None,
        };
        let before = vessel.moles_of(&SpeciesId::new("water")).0;
        dry(&mut vessel, &airing, 0.0, &mut Vec::new());
        before - vessel.moles_of(&SpeciesId::new("water")).0
    };
    // At 25 °C and half humidity it lies at 13.9 °C.
    assert!(loses(12.0) < 0.0 && loses(16.0) > 0.0);
}

#[test]
fn a_lid_keeps_the_rooms_water_out() {
    let mut vessel = beaker(&[("CaCl2", 0.09, Phase::Solid)]);
    vessel.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(0.2),
    };
    assert_eq!(dried(&mut vessel, 86400.0), 0.0);
}

/// Between the strengths in the table, against Greenewalt's own printed
/// pressures at 25 C (International Critical Tables III, p. 303).
#[test]
fn acid_holds_its_water_as_measured() {
    for (percent, mmhg, off) in [
        (90.0, 0.00765, 0.02),
        (80.0, 0.124, 0.02),
        (60.0, 3.97, 0.02),
        (45.0, 10.9, 0.05),
        (25.0, 19.4, 0.03),
    ] {
        let water = (100.0 - percent) / crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
        let vessel = beaker(&[
            ("water", water, Phase::Liquid),
            ("H2SO4", percent / 98.079, Phase::Liquid),
        ]);
        let acid = crate::electrolyte::LoneAcid::of(&vessel).unwrap();
        let over = acid.ln_water_activity(water, 298.15).exp() * 23.76;
        assert!((over / mmhg - 1.0).abs() < off, "{percent}: {over} {mmhg}");
    }
}

/// Strong acid draws water until its vapour is the room's, near 43 %, and
/// thin acid dries to the same strength.
#[test]
fn strong_acid_and_thin_acid_meet() {
    for water in [0.0, 0.05, 30.0] {
        let mut vessel = beaker(&[
            ("water", water, Phase::Liquid),
            ("H2SO4", 0.1, Phase::Liquid),
        ]);
        dried(&mut vessel, 400.0 * DAY);
        let grams = crate::constants::WATER_MOLAR_MASS_G_PER_MOL
            * vessel.moles_of(&SpeciesId::new("water")).0;
        let percent = 980.79 / (9.8079 + grams);
        assert!((41.5..44.5).contains(&percent), "{water}: {percent}");
    }
}

/// Pure acid and acid with a little water in it draw much the same, some
/// hundredths of a mole a day: what a beaker of water loses.
#[test]
fn a_first_drop_does_not_fill_the_beaker() {
    let drawn = |water: f64| {
        let mut vessel = beaker(&[
            ("water", water, Phase::Liquid),
            ("H2SO4", 0.374, Phase::Liquid),
        ]);
        -dried(&mut vessel, 2.0 * DAY)
    };
    let (pure, wet) = (drawn(0.0), drawn(0.1));
    assert!((0.05..0.2).contains(&pure), "{pure}");
    assert!((pure / wet - 1.0).abs() < 0.1, "{pure} {wet}");
}

/// White copper sulfate turns blue within days, a crumbling phosphate loses all
/// its water, blue vitriol and salt lie as they are, and a lid stops all of it.
#[test]
fn crystals_go_with_the_air() {
    let after = |key: &str, days: f64, lid: bool| {
        let mut vessel = beaker(&[(key, 0.01, Phase::Solid)]);
        if lid {
            vessel.headspace = crate::vessel::Headspace::Sealed {
                volume: crate::units::Liters(0.2),
            };
        }
        dried(&mut vessel, days * DAY);
        move |key: &str| vessel.moles_of(&SpeciesId::new(key)).0
    };
    let hour = after("CuSO4", 1.0 / 24.0, false)("CuSO4·H2O");
    assert!((1e-4..0.005).contains(&hour), "{hour}");
    for (put_in, days, lid, found) in [
        ("CuSO4", 30.0, false, "chalcanthite"),
        ("CuSO4", 30.0, true, "CuSO4"),
        ("chalcanthite", 300.0, false, "chalcanthite"),
        ("Na2HPO4·12H2O", 60.0, false, "Na2HPO4"),
        ("NaCl", 60.0, false, "NaCl"),
    ] {
        let left = after(put_in, days, lid)(found);
        assert!((left - 0.01).abs() < 1e-9, "{put_in}: {left} {found}");
    }
}

/// Whether a salt that flows away has begun to take water into its crystals or
/// not, it goes on.
#[test]
fn a_little_crystal_water_does_not_keep_a_salt_dry() {
    let drawn = |hydrate: f64| {
        let mut vessel = beaker(&[
            ("MgCl2", 0.05 - hydrate, Phase::Solid),
            ("bischofite", hydrate, Phase::Solid),
        ]);
        -dried(&mut vessel, 5.0 * DAY)
    };
    let (dry, begun) = (drawn(0.0), drawn(0.0005));
    assert!(
        begun > 0.05 && (begun / dry - 1.0).abs() < 0.2,
        "{dry} {begun}"
    );
}

/// A salt still warm from its first drop of water waits until it has cooled.
#[test]
fn a_warm_salt_draws_water_once_it_is_cool() {
    let drawn = |kelvin: f64| {
        let mut vessel = beaker(&[("CaCl2", 0.05, Phase::Solid)]);
        vessel.temperature = Kelvin(kelvin);
        -dried(&mut vessel, 2.0 * DAY)
    };
    let (cool, warm) = (drawn(298.15), drawn(360.0));
    assert!(
        warm > 0.04 && (warm / cool - 1.0).abs() < 0.05,
        "{cool} {warm}"
    );
}
