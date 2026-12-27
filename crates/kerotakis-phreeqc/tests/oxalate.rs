//! Oxalic acid, its salts and its metal complexes on the solved route.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// 100 mL of water, grams of sweetened tea, then these added in turn.
fn mix(tea: f64, added: &[(&str, f64)]) -> Bench {
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut bench = Bench::new();
    let add = |key: &str, moles: f64| Operator::Add {
        vessel: VesselId(0),
        species: SpeciesId::new(key),
        moles: Moles(moles),
        at: None,
    };
    let mut steps = vec![add("water", 5.5335)];
    if tea > 0.0 {
        let recipe = material::lookup("sweetened_tea", None).expect("the tea recipe");
        steps.push(Operator::AddMaterial {
            vessel: VesselId(0),
            material: recipe.canonical_key.clone(),
            recipe_id: recipe.id.clone(),
            recipe_version: recipe.version,
            total_amount: tea,
            basis: recipe.basis,
            sample_seed: 0,
            at: None,
        });
    }
    steps.extend(added.iter().map(|(key, moles)| add(key, *moles)));
    for step in steps {
        bench
            .step_with(step, &mut solvers, &PermissiveScreen)
            .expect("step");
    }
    bench
}

fn beaker(added: &[(&str, f64)]) -> Bench {
    mix(0.0, added)
}

fn vessel(bench: &Bench) -> &Vessel {
    bench.vessel(VesselId(0)).unwrap()
}

fn moles(bench: &Bench, key: &str, phase: Phase) -> f64 {
    vessel(bench)
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn ph(bench: &Bench) -> f64 {
    vessel(bench).solution.as_ref().unwrap().ph
}

#[test]
fn the_acid_is_moderately_strong_and_its_salt_weakly_alkaline() {
    // 0.1 M with K1 = 0.040: h^2 / (0.1 - h) = K1 gives pH 1.35 without
    // activity corrections.
    let acid = ph(&beaker(&[("H2C2O4", 0.01)]));
    assert!((1.25..1.45).contains(&acid), "{acid}");
    let salt = ph(&beaker(&[("Na2C2O4", 0.01)]));
    assert!((7.8..8.8).contains(&salt), "{salt}");
}

#[test]
fn sparingly_soluble_oxalates_come_down_whatever_the_salt() {
    for (metal, n, oxalate, solid, least) in [
        ("CaCl2", 1.0, "Na2C2O4", "CaC2O4·H2O", 0.98),
        ("Ca(NO3)2", 1.0, "K2C2O4·H2O", "CaC2O4·H2O", 0.98),
        ("FeSO4", 1.0, "Na2C2O4", "FeC2O4·2H2O", 0.75),
        ("CuSO4", 1.0, "Na2C2O4", "CuC2O4", 0.95),
        ("ZnSO4", 1.0, "Na2C2O4", "ZnC2O4·2H2O", 0.95),
        ("AgNO3", 2.0, "Na2C2O4", "Ag2C2O4", 0.95),
        ("Pb(NO3)2", 1.0, "H2C2O4", "PbC2O4", 0.85),
    ] {
        let bench = beaker(&[(metal, 0.002 * n), (oxalate, 0.002)]);
        let down = moles(&bench, solid, Phase::Solid) / 0.002;
        assert!(
            (least..=1.001).contains(&down),
            "{metal} + {oxalate}: {down}"
        );
    }
}

#[test]
fn sodium_potassium_and_magnesium_oxalate_do_not_come_down_at_once() {
    for salt in ["NaCl", "KCl", "MgSO4"] {
        let bench = beaker(&[(salt, 0.005), ("Na2C2O4", 0.002)]);
        let solid: f64 = vessel(&bench)
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum();
        assert!(solid < 1e-6, "{salt}: {solid}");
    }
}

#[test]
fn strong_acid_dissolves_calcium_oxalate_and_vinegar_hardly_does() {
    let left = |acid: &str, n: f64| {
        let bench = beaker(&[("CaC2O4·H2O", 0.001), (acid, n)]);
        moles(&bench, "CaC2O4·H2O", Phase::Solid) / 0.001
    };
    assert!(left("HCl", 0.05) < 0.01);
    let vinegar = left("CH3COOH", 0.05);
    assert!(vinegar > 0.85, "{vinegar}");
}

/// Oxalic acid by itself follows Seidell's table from ice water to near the
/// boil, dissolving and coming back out, and a beaker left alone stays as it
/// is.
#[test]
fn oxalic_acid_stops_at_its_solubility_and_crystallises_with_water() {
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for celsius in [5.0, 25.0, 50.0, 80.0] {
        let kelvin = Kelvin(celsius + 273.15);
        let holds = kerotakis_core::solubility::molecule_g_per_100_g("H2C2O4", kelvin.0).unwrap();
        let mut bench = beaker(&[]);
        bench.vessels[0].temperature = kelvin;
        bench.vessels[0].thermal_mode = ThermalMode::Thermostatted(kelvin);
        // Under a lid: at 80 C an open beaker steams.
        bench
            .step_with(
                Operator::Seal {
                    vessel: VesselId(0),
                    headspace_volume: Liters(0.2),
                },
                &mut solvers,
                &PermissiveScreen,
            )
            .expect("lid");
        let mut held = Vec::new();
        let pour = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new("H2C2O4"),
            moles: Moles(2.0 * holds / 90.03),
            at: None,
        };
        let wait = Operator::Wait { seconds: 60.0 };
        for step in [pour, wait.clone(), wait] {
            bench
                .step_with(step, &mut solvers, &PermissiveScreen)
                .expect("step");
            held.push(moles(&bench, "H2C2O4", Phase::Aqueous));
        }
        let water = moles(&bench, "water", Phase::Liquid)
            * kerotakis_core::constants::WATER_MOLAR_MASS_G_PER_MOL
            / 100.0;
        let grams = held[0] * 90.03 / water;
        assert!(
            (grams / holds - 1.0).abs() < 0.04,
            "{celsius}: {grams} {holds}"
        );
        assert!((held[2] / held[0] - 1.0).abs() < 1e-3, "{held:?}");
        assert!(moles(&bench, "oxalic_acid_dihydrate", Phase::Solid) > 0.0);
    }
}

#[test]
fn iron_three_is_held_by_oxalate_and_let_go_without_it() {
    let share = |oxalate: f64| {
        let bench = beaker(&[("FeCl3", 0.001), ("H2C2O4", oxalate)]);
        let solution = vessel(&bench).solution.clone().unwrap();
        let sum = |pick: &dyn Fn(&str) -> bool| -> f64 {
            solution
                .species
                .iter()
                .filter(|s| pick(&s.name))
                .map(|s| s.molality)
                .sum()
        };
        sum(&|n| n.starts_with("Fe") && n.contains("Oxalate")) / sum(&|n| n.starts_with("Fe"))
    };
    assert!(share(0.01) > 0.99);
    let scant = share(0.0003);
    assert!(scant < 0.35, "{scant}");
}

#[test]
fn oxalic_acid_takes_the_iron_out_of_tea_ink_but_a_trace_does_not() {
    let tea = |acid: f64| {
        let bench = mix(15.0, &[("FeCl3", 0.0003), ("H2C2O4", acid)]);
        appearance::observe(vessel(&bench)).words
    };
    let bleached = tea(0.005);
    assert!(bleached.contains("oxalate holds its iron"), "{bleached}");
    let trace = tea(0.00005);
    assert!(trace.contains("black"), "{trace}");
    assert!(!trace.contains("lightened"), "{trace}");
}

#[test]
fn permanganate_still_oxidises_the_acid_five_to_two() {
    let bench = beaker(&[("H2SO4", 0.02), ("H2C2O4", 0.005), ("KMnO4", 0.001)]);
    let left = moles(&bench, "H2C2O4", Phase::Aqueous);
    assert!((left - 0.0025).abs() < 1e-5, "{left}");
}
