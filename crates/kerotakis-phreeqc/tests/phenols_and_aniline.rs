//! Weak organic acids and bases that hardly dissolve: phenol, 2-naphthol,
//! vanillin and paracetamol go into lye, aniline into acid, and all come back.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// 100 g of water with these moles added in turn, kept at 25 °C or left to
/// warm itself.
fn made(added: &[(&str, f64)], kept: bool) -> Bench {
    made_at(25.0, added, kept)
}

fn made_at(celsius: f64, added: &[(&str, f64)], kept: bool) -> Bench {
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut bench = Bench::new();
    for (key, moles) in std::iter::once(&("water", 100.0 / 18.015)).chain(added) {
        let step = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new(key),
            moles: Moles(*moles),
            at: None,
        };
        bench
            .step_with(step, &mut solvers, &PermissiveScreen)
            .expect("step");
        if kept {
            bench.vessels[0].thermal_mode = ThermalMode::Thermostatted(Kelvin(celsius + 273.15));
            bench.vessels[0].temperature = Kelvin(celsius + 273.15);
        }
    }
    bench
}

fn moles(bench: &Bench, key: &str, phase: Phase) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn ph(bench: &Bench) -> f64 {
    bench.vessels[0].solution.as_ref().expect("solution").ph
}

/// The readings are Seidell's (1919) and, for paracetamol, Granberg and
/// Rasmuson's (1999), as the curves carry them.
#[test]
fn each_stops_at_its_measured_solubility() {
    for (acid, within, temperatures) in [
        ("phenol", 0.10, &[10.0, 25.0, 60.0][..]),
        ("naphthol", 0.05, &[12.5, 25.0, 29.5]),
        ("vanillin", 0.05, &[25.0]),
        ("paracetamol", 0.02, &[5.0, 25.0, 30.0]),
    ] {
        let molar_mass = species::lookup_key(acid).unwrap().molar_mass;
        for &celsius in temperatures {
            let holds = solubility::molecule_g_per_100_g(acid, celsius + 273.15).unwrap();
            let bench = made_at(celsius, &[(acid, 2.0 * holds / molar_mass)], true);
            let grams = moles(&bench, acid, Phase::Aqueous) * molar_mass;
            println!("{acid} {celsius}: {grams} against {holds}");
            assert!(
                (grams / holds - 1.0).abs() < within,
                "{acid} {celsius}: {grams} against {holds}"
            );
        }
    }
}

#[test]
fn weak_acids_dissolve_in_lye_and_come_back_with_acid() {
    for acid in ["phenol", "naphthol", "vanillin", "paracetamol"] {
        let beside = made(&[(acid, 0.2)], true);
        assert!(moles(&beside, acid, Phase::Solid) > 0.09, "{acid}");
        assert!((4.0..6.5).contains(&ph(&beside)), "{acid}: {}", ph(&beside));

        let lye = made(&[(acid, 0.1), ("NaOH", 0.12)], true);
        assert!(moles(&lye, acid, Phase::Solid) < 1e-9, "{acid}");
        assert!((moles(&lye, acid, Phase::Aqueous) - 0.1).abs() < 1e-9);

        let back = made(&[(acid, 0.2), ("NaOH", 0.25), ("HCl", 0.3)], true);
        let undissolved = moles(&back, acid, Phase::Solid);
        assert!(undissolved > 0.09, "{acid}: {undissolved}");
        let all = undissolved + moles(&back, acid, Phase::Aqueous);
        assert!((all - 0.2).abs() < 1e-9, "{acid}: {all}");
    }
}

/// The classic separation: soda takes the carboxylic acid and vanillin, and
/// leaves naphthol to the lye.
#[test]
fn soda_tells_the_acids_apart_by_strength() {
    for (acid, whole) in [
        ("benzoic_acid", true),
        ("vanillin", true),
        ("naphthol", false),
    ] {
        let bicarbonate = made(&[("NaHCO3", 0.03), (acid, 0.01)], true);
        let left = moles(&bicarbonate, acid, Phase::Solid);
        assert_eq!(left < 1e-9, whole, "{acid}: {left}");
    }
}

#[test]
fn aniline_dissolves_in_acid_and_lye_sets_it_free() {
    let beside = made(&[("aniline", 0.1)], true);
    let dissolved = moles(&beside, "aniline", Phase::Aqueous);
    // 3.55 g to 100 g of water at 25 °C.
    assert!((dissolved * 93.13 / 3.55 - 1.0).abs() < 0.05, "{dissolved}");
    // The square root of base constant times molality: 9.1.
    assert!((ph(&beside) - 9.1).abs() < 0.05, "{}", ph(&beside));

    let acid = made(&[("aniline", 0.1), ("HCl", 0.12)], true);
    assert!(moles(&acid, "aniline", Phase::Liquid) < 1e-9);

    let free = made(&[("aniline", 0.1), ("HCl", 0.12), ("NaOH", 0.15)], true);
    assert!(moles(&free, "aniline", Phase::Liquid) > 0.05);
    assert_eq!(moles(&free, "aniline", Phase::Solid), 0.0);
}

/// Aniline between water and toluene at 25 °C, grams in 100 cc of each, after
/// Riedel (1906) in Seidell (1919), p. 76. The constant for the pair comes from a fifth, thinner
/// solution.
#[test]
fn toluene_holds_aniline_back_from_the_water() {
    for (in_toluene, in_water) in [(41.5, 2.14), (20.7, 1.5), (8.62, 0.86), (3.87, 0.45)] {
        let toluene = (100.0 - in_toluene / 1.022) * 0.862 / 92.14;
        let bench = made(
            &[
                ("toluene", toluene),
                ("aniline", (in_toluene + in_water) / 93.13),
            ],
            true,
        );
        let grams = moles(&bench, "aniline", Phase::Aqueous) * 93.13;
        println!("{in_toluene}: {grams} against {in_water}");
        assert!(
            (grams / in_water - 1.0).abs() < 0.15,
            "{in_toluene}: {grams} against {in_water}"
        );
    }
}

/// Heat given off by the dissolved molecule and its counterpart, Cal/mol:
/// aniline with hydrochloric acid 7.74 (Thomsen), vanillin with lye 9.3 and
/// phenol 8.0 (Berthelot).
#[test]
fn neutralising_warms_by_the_measured_heat() {
    for (solute, partner, heat) in [
        ("aniline", "HCl", 7.74),
        ("vanillin", "NaOH", 9.3),
        ("phenol", "NaOH", 8.0),
    ] {
        let n = 0.005;
        let warmed = |added: &[(&str, f64)]| made(added, false).vessels[0].temperature.0 - 298.15;
        let alone = warmed(&[(solute, n)]) + warmed(&[(partner, 1.2 * n)]);
        let rise = warmed(&[(solute, n), (partner, 1.2 * n)]) - alone;
        let cal = rise * 100.8 * 0.998 / n / 1000.0;
        println!("{solute}: {cal} against {heat}");
        assert!(
            (cal / heat - 1.0).abs() < 0.06,
            "{solute}: {cal} against {heat}"
        );
    }
}

/// Moles that the organic layer holds, and that the water does.
fn between(bench: &Bench, key: &str) -> (f64, f64) {
    let over = layers::organic_moles(&bench.vessels[0], key);
    (over, moles(bench, key, Phase::Aqueous) - over)
}

/// Grams of an acid in 100 cc of an organic liquid over water, with crystals
/// left. The coefficients come from thin solutions at 10 and 40 °C; these are
/// Seidell's saturated solutions at 25 °C (pp. 136 and 592), made without
/// water. Chloroform is a known miss: 13.5 of benzoic acid, where Herz and
/// Rathmann found 18.0 and Seidell 22.0, and 1.25 of salicylic, for 2.17.
#[test]
fn a_saturated_organic_layer_holds_what_was_measured() {
    for (acid, liquid, measured) in [
        ("benzoic_acid", "benzene", 10.97),
        ("salicylic_acid", "benzene", 0.762),
    ] {
        let data = species::lookup_key(liquid).unwrap();
        let amount = 0.05 / data.molar_volume_l_per_mol().unwrap();
        let molar_mass = species::lookup_key(acid).unwrap().molar_mass;
        let bench = made(
            &[(liquid, amount), (acid, 1.5 * measured / molar_mass)],
            true,
        );
        assert!(moles(&bench, acid, Phase::Solid) > 0.0, "{acid} {liquid}");
        let grams = between(&bench, acid).0 * molar_mass * 2.0;
        println!("{acid} in {liquid}: {grams} against {measured}");
        assert!(
            (grams / measured - 1.0).abs() < 0.3,
            "{acid} in {liquid}: {grams} against {measured}"
        );
    }
}

/// Benzoic acid between water and benzene at 20 °C, grams in 100 cc of each,
/// by Nernst (1891) in Seidell, p. 137: not used for the constants. In the
/// thinnest solution the two authors differ by a sixth.
#[test]
fn benzoic_acid_stands_in_benzene_as_nernst_found() {
    for (in_water, in_benzene, within) in [
        (0.0163, 0.0535, 0.17),
        (0.0452, 0.273, 0.08),
        (0.0788, 0.737, 0.08),
        (0.150, 2.42, 0.08),
    ] {
        let benzene = species::lookup_key("benzene").unwrap();
        let bench = made_at(
            20.0,
            &[
                ("benzene", 0.1 / benzene.molar_volume_l_per_mol().unwrap()),
                ("benzoic_acid", (in_water + in_benzene) / 122.12),
            ],
            true,
        );
        let (over, under) = between(&bench, "benzoic_acid");
        println!("{} against {in_water}", under * 122.12);
        assert!(
            (under * 122.12 / in_water - 1.0).abs() < within,
            "{in_water}"
        );
        assert!((over * 122.12 / in_benzene - 1.0).abs() < within);
    }
}

/// Lye calls the acid back out of the benzene, acid sends it over again, and
/// soda keeps benzoic acid in the water while phenol stays above.
#[test]
fn acid_and_lye_move_a_molecule_between_the_layers() {
    let over = |added: &[(&str, f64)], key: &str| {
        let (over, under) = between(&made(added, true), key);
        over / (over + under)
    };
    let mut steps = vec![("benzoic_acid", 0.01), ("benzene", 0.5)];
    assert!(over(&steps, "benzoic_acid") > 0.8);
    steps.push(("NaOH", 0.012));
    assert!(over(&steps, "benzoic_acid") < 1e-6);
    steps.push(("HCl", 0.02));
    assert!(over(&steps, "benzoic_acid") > 0.8);

    let both = [
        ("benzoic_acid", 0.002),
        ("phenol", 0.005),
        ("NaHCO3", 0.02),
        ("benzene", 1.1),
    ];
    assert!(over(&both, "benzoic_acid") < 0.01);
    assert!(over(&both, "phenol") > 0.6);
}

/// The water becomes less acid by what leaves it.
#[test]
fn the_ph_follows_what_the_organic_layer_takes() {
    let alone = made(&[("salicylic_acid", 0.002)], true);
    let shaken = made(&[("salicylic_acid", 0.002), ("chloroform", 0.6)], true);
    let (_, under) = between(&shaken, "salicylic_acid");
    let rest = made(&[("salicylic_acid", under)], true);
    assert!(ph(&shaken) > ph(&alone) + 0.05);
    assert!((ph(&shaken) - ph(&rest)).abs() < 0.01);
}

/// Two portions one after the other take what `extract` says they do.
#[test]
fn extracting_agrees_with_the_layers() {
    let toluene = 0.05
        / species::lookup_key("toluene")
            .unwrap()
            .molar_volume_l_per_mol()
            .unwrap();
    let (_, under) = between(
        &made(&[("phenol", 0.02), ("toluene", toluene)], true),
        "phenol",
    );
    let (_, left) = between(
        &made(&[("phenol", under), ("toluene", toluene)], true),
        "phenol",
    );

    let mut bench = made(&[("phenol", 0.02)], true);
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    bench
        .step_with(
            Operator::Extract {
                from: VesselId(0),
                to: VesselId(1),
                solvent: SpeciesId::new("toluene"),
                total_solvent: Moles(2.0 * toluene),
                stages: 2,
            },
            &mut solvers,
            &PermissiveScreen,
        )
        .expect("extraction");
    let remaining = moles(&bench, "phenol", Phase::Aqueous);
    assert!(
        (remaining / left - 1.0).abs() < 0.03,
        "{remaining} against {left}"
    );
}

/// Forty grams of phenol under 100 g of water melt at 40.9 °C, in as much heat
/// as they take, and freeze there again. The solver took everything for
/// crystal at the melting point itself, gave the heat back and never settled.
#[test]
fn phenol_melts_and_freezes_under_water() {
    let mut bench = made(&[("phenol", 0.425)], false);
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut dose = |joules: f64| -> (f64, f64, f64) {
        let vessel = VesselId(0);
        let step = if joules > 0.0 {
            Operator::Heat {
                vessel,
                energy: Joules(joules),
                source: None,
            }
        } else {
            Operator::Cool {
                vessel,
                energy: Joules(-joules),
            }
        };
        let events = bench
            .step_with(step, &mut solvers, &PermissiveScreen)
            .expect("step");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{events:#?}"
        );
        (
            bench.vessels[0].temperature.to_celsius(),
            moles(&bench, "phenol", Phase::Solid),
            moles(&bench, "phenol", Phase::Liquid),
        )
    };
    let at_rest = |(celsius, solid, melt): (f64, f64, f64)| {
        solid > 1e-6 && melt > 1e-6 && (celsius - 40.85).abs() < 0.15
    };
    let warm: Vec<_> = (0..25).map(|_| dose(1000.0)).collect();
    // 0.32 mol lie undissolved, and take 11.4 kJ/mol.
    let plateau = warm.iter().filter(|now| at_rest(**now)).count();
    assert!((3..=4).contains(&plateau), "{warm:?}");
    assert!(warm.last().unwrap().1 < 1e-9, "{warm:?}");
    let cold: Vec<_> = (0..20).map(|_| dose(-1000.0)).collect();
    let plateau = cold.iter().filter(|now| at_rest(**now)).count();
    assert!((2..=4).contains(&plateau), "{cold:?}");
    assert!(cold.last().unwrap().2 < 1e-9, "{cold:?}");
}
