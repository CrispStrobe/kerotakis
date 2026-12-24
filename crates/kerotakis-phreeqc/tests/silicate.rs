//! Water glass, silica gel and sand.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// 100 g of water with these moles added in turn, not thermostatted.
fn beaker(added: &[(&str, f64)]) -> Bench {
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

/// Silicic acid's second pKa is 13.2, so metasilicate is nearly as alkaline as
/// lye. By the NBS formation heats 5 g in 100 mL give off 1.3 kJ, a third of
/// what the salt gives to acid.
#[test]
fn metasilicate_dissolves_to_a_strongly_alkaline_solution() {
    let bench = beaker(&[("Na2SiO3", 0.041)]);
    assert!(moles(&bench, "Na2SiO3", Phase::Solid) < 1e-9);
    assert!((moles(&bench, "H4SiO4", Phase::Aqueous) - 0.041).abs() < 1e-9);
    assert!((12.0..13.0).contains(&ph(&bench)), "{}", ph(&bench));
    let warmed = bench.vessels[0].temperature.0 - 298.15;
    assert!((2.5..4.0).contains(&warmed), "{warmed}");
}

/// Acid throws the silica out as gel. What stays is its solubility, about 0.1 g
/// per litre, and stirring in more acid does not bring the gel back.
#[test]
fn acid_turns_water_glass_to_gel() {
    let bench = beaker(&[("Na2SiO3", 0.04), ("HCl", 0.1)]);
    let gel = moles(&bench, "silica_gel", Phase::Solid);
    let dissolved = moles(&bench, "H4SiO4", Phase::Aqueous);
    assert!((gel + dissolved - 0.04).abs() < 1e-9, "{gel} + {dissolved}");
    assert!((0.0001..0.0004).contains(&dissolved), "{dissolved}");
}

/// Lye takes up the gel and leaves the sand, which needs days or heat.
#[test]
fn lye_dissolves_the_gel_and_not_the_sand() {
    let gel = beaker(&[("silica_gel", 0.01), ("NaOH", 0.1)]);
    assert!(moles(&gel, "silica_gel", Phase::Solid) < 1e-9);
    let sand = beaker(&[("SiO2", 0.08), ("NaOH", 0.1)]);
    assert!(moles(&sand, "SiO2", Phase::Solid) > 0.0799);
    assert!(moles(&sand, "H4SiO4", Phase::Aqueous) < 1e-9);
}

/// No quartz grows in an afternoon, however far past its solubility.
#[test]
fn sand_does_not_fall_out_of_a_silicate_solution() {
    let bench = beaker(&[("Na2SiO3", 0.04), ("HCl", 0.1), ("CuSO4", 0.001)]);
    assert!(moles(&bench, "SiO2", Phase::Solid) < 1e-12);
}
