//! Iron(III), aluminium and chromium(III) nitrate give off nitric acid with
//! their water and leave the oxide, from the crystal and from the solution.
//! Copper nitrate leaves its basic nitrate, and that the oxide.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

const CRYSTALS: [(&str, &str); 3] = [
    ("Fe(NO3)3·9H2O", "Fe2O3"),
    ("Al(NO3)3·9H2O", "Al2O3"),
    ("Cr(NO3)3·9H2O", "Cr2O3"),
];

fn run(lines: &[&str]) -> (Bench, Vec<Vec<Event>>, Vec<f64>) {
    let mut stack = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut bench = Bench::new();
    let (mut said, mut read) = (Vec::new(), Vec::new());
    for line in lines {
        let op = parse_op(line).unwrap().expect("an operation");
        said.push(bench.step_with(op, &mut stack, &PermissiveScreen).unwrap());
        read.push(bench.vessels[0].temperature.to_celsius());
    }
    (bench, said, read)
}

fn gone(said: &[Vec<Event>], key: &str) -> f64 {
    let all = said.iter().flatten();
    all.map(|event| match event {
        Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
        _ => 0.0,
    })
    .sum()
}

/// Vander Wall, IDO-14597 (1962): loss of weight in air, per cent, at 465 to
/// 1035 C. Neither value was used for the bench.
#[test]
fn the_crystals_lose_the_weight_that_was_measured() {
    for ((crystal, oxide), measured) in CRYSTALS.into_iter().zip([80.4, 86.1, 81.2]) {
        let mut lines = vec![
            "new beaker".to_string(),
            format!("add v1 {crystal} 0.02mol"),
        ];
        // Enough to finish, by the heat each takes up, and not so much that
        // iron(III) oxide gives off oxygen.
        let doses = if oxide == "Fe2O3" { 10 } else { 11 };
        lines.extend(vec!["heat v1 1.6kJ".to_string(); doses]);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let (bench, said, read) = run(&lines);
        let left = &bench.vessels[0].contents;
        assert_eq!(left.len(), 1, "{crystal}: {left:?}");
        assert_eq!(
            (left[0].species.0.as_str(), left[0].phase),
            (oxide, Phase::Solid)
        );
        let mass = |key: &str| species::lookup_key(key).unwrap().molar_mass;
        let loss = 100.0 * (1.0 - left[0].moles.0 * mass(oxide) / (0.02 * mass(crystal)));
        assert!((loss - measured).abs() < 0.5, "{crystal}: {loss}");
        // All the nitrogen leaves as the acid, and the water it needs with it.
        let (acid, water) = (gone(&said, "HNO3"), gone(&said, "water"));
        assert!((acid - 0.06).abs() < 1e-6, "{crystal}: {acid}");
        assert!((water - 0.15).abs() < 1e-5, "{crystal}: {water}");
        // No step cools, and the acid leaves near 150 C, where the balance
        // showed the steepest loss.
        assert!(read.windows(2).all(|two| two[1] > two[0] - 0.5), "{read:?}");
        let rests = read.iter().filter(|t| (**t - 150.0).abs() < 0.1).count();
        assert!(rests >= 2, "{crystal}: {read:?}");
    }
}

/// However strong the flame, the crystal melts and boils before it gives off
/// its acid; and a solution ends where the crystal does.
#[test]
fn one_large_dose_and_a_solution_end_alike() {
    for (crystal, oxide) in CRYSTALS {
        let add = format!("add v1 {crystal} 0.02mol");
        for water in ["add v1 water 1mL", "add v1 water 20mL"] {
            let (bench, _, _) = run(&["new beaker", &add, water, "heat v1 120kJ"]);
            let left = &bench.vessels[0].contents;
            assert_eq!(left.len(), 1, "{crystal}: {left:?}");
            // At 1500 C iron(III) oxide has given off some of its oxygen.
            let (oxide, metal) = match oxide {
                "Fe2O3" => ("Fe3O4", 3.0),
                other => (other, 2.0),
            };
            assert_eq!(left[0].species.0, oxide);
            assert!((left[0].moles.0 * metal - 0.02).abs() < 1e-7);
        }
        let (bench, _, read) = run(&["new beaker", &add, "heat v1 5kJ"]);
        let solid = |p: &&vessel::Portion| p.phase == Phase::Solid;
        assert_eq!(bench.vessels[0].contents.iter().filter(solid).count(), 0);
        assert!((100.0..142.0).contains(&read[2]), "{crystal}: {read:?}");
    }
}

/// Crystals that cool a little water below 0 C leave ice in a solution too
/// strong for the freezing model. It used to lie there at any temperature, at
/// 1500 C as well.
#[test]
fn no_ice_lies_above_its_melting_point() {
    let add = [
        "new beaker",
        "add v1 Fe(NO3)3·9H2O 0.02mol",
        "add v1 water 1mL",
    ];
    for heat in ["heat v1 0.1kJ", "heat v1 1kJ", "heat v1 5kJ"] {
        let mut lines = add.to_vec();
        lines.push(heat);
        let (bench, _, read) = run(&lines);
        let ice = |p: &&vessel::Portion| p.species.0 == "water" && p.phase == Phase::Solid;
        let ice = bench.vessels[0].contents.iter().filter(ice).count();
        assert!(ice == 0 || read[3] <= 0.01, "{read:?}");
    }
}

/// Copper nitrate melts, boils down, leaves its green basic nitrate, and that
/// turns to black oxide under brown fumes. The dry salt does not come of it.
#[test]
fn copper_nitrate_goes_through_its_basic_nitrate() {
    for water in ["add v1 water 0.1mL", "add v1 water 5mL"] {
        let mut lines = vec!["new beaker", "add v1 Cu(NO3)2·3H2O 0.02mol", water];
        lines.extend(vec!["heat v1 1kJ"; 24]);
        let (_, said, read) = run(&lines);
        assert!(
            read[3..].windows(2).all(|two| two[1] > two[0] - 0.5),
            "{read:?}"
        );
        for rests in [170.0, 215.0] {
            assert!(read.iter().any(|t| (t - rests).abs() < 0.1), "{read:?}");
        }
        let made = |key: &str| -> f64 {
            let all = said.iter().flatten();
            all.map(|event| match event {
                Event::Precipitated { species, moles, .. } if species.0 == key => moles.0,
                _ => 0.0,
            })
            .sum()
        };
        assert_eq!(made("Cu(NO3)2"), 0.0);
        assert!((made("Cu2(OH)3NO3") - 0.01).abs() < 1e-6);
        // Black oxide alone, before it gives off oxygen above 1000 C.
        let done = read
            .iter()
            .position(|t| *t > 230.0)
            .expect("past the last step");
        let (bench, ..) = run(&lines[..=done]);
        let left = &bench.vessels[0].contents;
        assert_eq!(
            (left.len(), left[0].species.0.as_str()),
            (1, "CuO"),
            "{left:?}"
        );
        assert!((left[0].moles.0 - 0.02).abs() < 1e-6);
        assert!((gone(&said, "HNO3") - 0.03).abs() < 1e-6);
        assert!((gone(&said, "NO2") - 0.01).abs() < 1e-6);
    }
}

/// The basic nitrate dissolves in acid, by the solubility product that the
/// databases carry; a solution of copper nitrate does not drop it.
#[test]
fn basic_copper_nitrate_dissolves_in_acid() {
    let solid = |bench: &Bench| bench.vessels[0].moles_of(&SpeciesId::new("Cu2(OH)3NO3")).0;
    let start = [
        "new beaker",
        "add v1 water 50mL",
        "add v1 Cu2(OH)3NO3 0.004mol",
    ];
    let (bench, ..) = run(&start);
    assert!(solid(&bench) > 0.0039);
    let mut lines = start.to_vec();
    lines.push("add v1 HCl 0.02mol");
    let (bench, ..) = run(&lines);
    assert!(solid(&bench) < 1e-9);
    let copper = bench.vessels[0].moles_of(&SpeciesId::new("Cu+2")).0;
    assert!((copper - 0.008).abs() < 1e-5, "{copper}");
    let (bench, ..) = run(&[
        "new beaker",
        "add v1 water 50mL",
        "add v1 Cu(NO3)2·3H2O 0.05mol",
    ]);
    assert_eq!(solid(&bench), 0.0);
}
