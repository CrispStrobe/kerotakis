//! Dissolved iron(II) and air through the full solver stack: the sourced
//! homogeneous rate decides how much iron(III) there is, the aqueous solver
//! decides what it becomes, and the solver itself oxidises nothing.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &[&str]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut events = Vec::new();
    for op in script {
        events.extend(
            bench
                .step_with(
                    kerotakis_core::script::parse_op(op)
                        .expect("parse")
                        .expect("a known verb"),
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("step"),
        );
    }
    for event in &events {
        assert!(!matches!(event, Event::SolverFailed { .. }), "{event:?}");
    }
    (bench, events)
}

fn moles(bench: &Bench, key: &str) -> f64 {
    bench
        .vessel(VesselId(0))
        .unwrap()
        .moles_of(&SpeciesId::new(key))
        .0
}

fn iron(bench: &Bench) -> f64 {
    moles(bench, "Fe+2") + moles(bench, "Fe+3") + moles(bench, "Fe(OH)3")
}

fn drawn(events: &[Event]) -> f64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::GasAbsorbed { species, moles, .. } if species.0 == "O2" => Some(moles.0),
            _ => None,
        })
        .sum()
}

#[test]
fn bicarbonate_solution_turns_to_iron_three_hydroxide_within_the_hour() {
    let (bench, events) = run(&[
        "add v1 water 100mL",
        "add v1 NaHCO3 0.5g",
        "add v1 FeSO4 0.0003mol",
        "stir v1 300rpm 600s",
        "stir v1 300rpm 3000s",
    ]);
    assert!(moles(&bench, "Fe+2") < 3e-6, "{}", moles(&bench, "Fe+2"));
    assert!(moles(&bench, "Fe(OH)3") > 2.9e-4);
    assert!((iron(&bench) - 3e-4).abs() < 1e-9);
    // Four irons per oxygen molecule, all of it from the room.
    let ferric = 3e-4 - moles(&bench, "Fe+2");
    assert!((4.0 * drawn(&events) / ferric - 1.0).abs() < 1e-3);
}

#[test]
fn near_neutral_is_slower_and_acid_shows_nothing() {
    let (neutral, _) = run(&[
        "add v1 water 100mL",
        "add v1 NaH2PO4 0.005mol",
        "add v1 Na2HPO4 0.005mol",
        "add v1 FeSO4 0.0000003mol",
        "wait 1h",
    ]);
    let left = moles(&neutral, "Fe+2") / 3e-7;
    assert!((0.4..0.9).contains(&left), "{left}");

    let (acid, events) = run(&[
        "add v1 water 100mL",
        "add v1 HCl 0.0001mol",
        "add v1 FeSO4 0.0003mol",
        "wait 1h",
    ]);
    assert!((moles(&acid, "Fe+2") - 3e-4).abs() < 1e-9);
    assert!(moles(&acid, "Fe(OH)3") < 1e-9);
    assert_eq!(drawn(&events), 0.0);
}

#[test]
fn a_trace_of_iron_three_does_not_make_the_solver_oxidise_iron_two() {
    // The phase step used to feed the hydroxide from iron(II) with oxygen
    // the ledger never held. No clock runs here, so nothing may oxidise.
    for (buffer, ferric) in [
        (None, 5e-7),
        (None, 1e-4),
        (Some("add v1 NaHCO3 0.5g"), 1e-4),
    ] {
        let dose = format!("add v1 FeCl3 {ferric}mol");
        let mut script = vec!["add v1 water 100mL"];
        script.extend(buffer);
        script.extend(["add v1 FeSO4 0.0003mol", dose.as_str()]);
        let (bench, _) = run(&script);
        assert!(
            (moles(&bench, "Fe+2") - 3e-4).abs() < 3e-7,
            "{buffer:?} {ferric}: {}",
            moles(&bench, "Fe+2")
        );
        assert!((iron(&bench) - 3e-4 - ferric).abs() < 1e-9);
    }
}

#[test]
fn iron_two_and_hexacyanoferrate_three_trade_exactly_the_electrons_they_hold() {
    // No air reaches this before a clock runs: every iron(III) made must be
    // matched by one hexacyanoferrate(III) reduced, wherever each ends up.
    let (bench, _) = run(&[
        "add v1 water 10mL",
        "add v1 FeSO4 0.0004mol",
        "add v1 K3Fe(CN)6 0.0003mol",
    ]);
    let blue = moles(&bench, "Prussian_blue");
    let oxidised = moles(&bench, "Fe+3") + moles(&bench, "Fe(OH)3") + 4.0 * blue;
    let reduced = moles(&bench, "Fe(CN)6-4") + moles(&bench, "iron_ii_ferrocyanide") + 3.0 * blue;
    assert!(blue > 1e-5, "{blue}");
    assert!((oxidised - reduced).abs() < 1e-8, "{oxidised} {reduced}");
}

#[test]
fn manganese_two_beside_permanganate_is_not_treated_as_a_closed_couple() {
    // The database also knows Mn(III) and Mn(VI), so holding oxygen out
    // would not hold this split. Its electron budget does, and a mixture held
    // out of equilibrium has no single pe: none need be reported, but a low
    // one would mean the permanganate had been overlooked.
    let (bench, _) = run(&[
        "add v1 water 100mL",
        "add v1 H2SO4 0.002mol",
        "add v1 MnSO4 0.00008mol",
        "add v1 KMnO4 0.000001mol",
    ]);
    assert!((moles(&bench, "MnO4-") - 1e-6).abs() < 1e-10);
    assert!((moles(&bench, "Mn+2") - 8e-5).abs() < 1e-9);
    let solution = bench.vessel(VesselId(0)).unwrap().solution.clone();
    assert!(solution.unwrap().pe.is_none_or(|pe| pe > 15.0));
}

const IRON_ANODE: [&str; 4] = [
    "add v1 water 100mL",
    "add v1 NaCl 4g",
    "add v1 iron_nail 2g",
    "electrolyse v1 0.1A 120s",
];
/// 12 C at two electrons per iron.
const DISSOLVED: f64 = 12.0 / 96_485.332_12 / 2.0;

#[test]
fn an_iron_anode_gives_iron_two_that_browns_in_air_and_its_iron_adds_up() {
    let (start, _) = run(&IRON_ANODE[..3]);
    let (fresh, _) = run(&IRON_ANODE);
    let lost = moles(&start, "Fe") - moles(&fresh, "Fe");
    assert!((lost - DISSOLVED).abs() < 1e-9, "{lost}");
    // Around the anode: iron(II), and nothing brown before air has acted.
    assert!((moles(&fresh, "Fe+2") - DISSOLVED).abs() < 1e-9);
    assert!(moles(&fresh, "Fe+3") + moles(&fresh, "Fe(OH)3") < 1e-9);

    // One wait or ten: the cathode's hydroxide mixes in, throws down
    // iron(II) hydroxide, and that browns with oxygen from the room.
    for waits in [vec!["wait 600s"], vec!["wait 60s"; 10]] {
        let script: Vec<_> = IRON_ANODE.into_iter().chain(waits).collect();
        let (aired, events) = run(&script);
        let brown = moles(&aired, "Fe(OH)3");
        assert!(brown > 0.95 * DISSOLVED, "{brown}");
        let green = moles(&aired, "Fe(OH)2");
        assert!((iron(&aired) + green - DISSOLVED).abs() < 1e-9);
        if script.len() == IRON_ANODE.len() + 1 {
            // Ten short waits draw parcels too small to be reported.
            // The nail itself rusts a little as well, six electrons an oxide.
            let ferric = brown + moles(&aired, "Fe+3") + 6.0 * moles(&aired, "Fe2O3");
            assert!((4.0 * drawn(&events) / ferric - 1.0).abs() < 1e-3);
        }
        assert!(events.iter().any(|e| matches!(e,
            Event::Precipitated { species, .. } if species.0 == "Fe(OH)2")));
    }
}

#[test]
fn iron_two_hydroxide_stays_without_oxygen() {
    let script = IRON_ANODE.into_iter().chain(["sweep v1 1atm", "wait 1h"]);
    let (bench, _) = run(&script.collect::<Vec<_>>());
    assert!(moles(&bench, "Fe(OH)2") > 0.9 * DISSOLVED);
    assert!(moles(&bench, "Fe(OH)3") < 1e-9);
}

#[test]
fn iron_with_a_little_of_its_own_ion_is_still_the_anode() {
    // Its own earlier run, or a pinch of iron(II) sulfate.
    for before in [
        vec!["electrolyse v1 0.1A 120s"],
        vec!["electrolyse v1 0.1A 120s", "wait 60s"],
        vec!["add v1 FeSO4 0.00002mol"],
    ] {
        let mut script = IRON_ANODE[..3].to_vec();
        script.extend(before);
        let (ready, _) = run(&script);
        script.push(IRON_ANODE[3]);
        let (after, events) = run(&script);
        assert!(events.iter().any(|e| matches!(e,
            Event::ReactionOccurred { equation, .. } if equation.starts_with("Fe → Fe²⁺"))));
        let lost = moles(&ready, "Fe") - moles(&after, "Fe");
        // A few percent plate back at the cathode.
        assert!(lost > 0.9 * DISSOLVED && lost <= DISSOLVED + 1e-9, "{lost}");
    }
}

#[test]
fn indicators_see_the_iron_two_an_anode_makes_as_they_see_it_from_a_salt() {
    let anode = |indicator: &str| {
        let mut script = IRON_ANODE[..3].to_vec();
        script.extend([indicator, IRON_ANODE[3]]);
        run(&script).0
    };
    let salt = |indicator: &str| {
        let dose = format!("add v1 FeCl2 {DISSOLVED}mol");
        run(&[IRON_ANODE[0], IRON_ANODE[1], indicator, &dose]).0
    };
    // Thiocyanate needs iron(III): no red complex beside either.
    let indicator = "add v1 KSCN 0.1g";
    for bench in [anode(indicator), salt(indicator)] {
        assert!(moles(&bench, "Fe+3") < 1e-9);
    }
    for indicator in ["add v1 K3Fe(CN)6 0.1g", "add v1 K4Fe(CN)6 0.1g"] {
        let (a, s) = (anode(indicator), salt(indicator));
        for key in ["Prussian_blue", "Fe(CN)6-4", "Fe(CN)6-3", "Fe+2"] {
            let (a, s) = (moles(&a, key), moles(&s, key));
            assert!((a - s).abs() < 2e-7, "{indicator} {key}: {a} against {s}");
        }
    }
}

/// All iron, in ions, hydroxide and both hexacyanoferrate solids.
fn all_iron(bench: &Bench) -> f64 {
    iron(bench)
        + 3.0 * moles(bench, "iron_ii_ferrocyanide")
        + 7.0 * moles(bench, "Prussian_blue")
        + moles(bench, "Fe(CN)6-4")
        + moles(bench, "Fe(CN)6-3")
}

#[test]
fn iron_two_and_hexacyanoferrate_two_give_a_pale_solid_that_air_turns_blue() {
    let mix = [
        "add v1 water 50mL",
        "add v1 FeSO4 0.001mol",
        "add v1 K4Fe(CN)6 0.001mol",
    ];
    let (fresh, _) = run(&mix);
    assert!((moles(&fresh, "iron_ii_ferrocyanide") - 5e-4).abs() < 1e-6);
    assert!(moles(&fresh, "Prussian_blue") < 1e-9);
    assert!((all_iron(&fresh) - 2e-3).abs() < 1e-8);

    let (once, events) = run(&[&mix[..], &["stir v1 600rpm 1800s"]].concat());
    let blue = moles(&once, "Prussian_blue");
    assert!((5e-5..1.2e-4).contains(&blue), "{blue}");
    assert!((all_iron(&once) - 2e-3).abs() < 1e-8);
    // Every electron the iron gave up went to oxygen, four to a molecule:
    // four iron(III) in each Prussian blue and one in each hydroxide.
    let given = 4.0 * blue + moles(&once, "Fe(OH)3") + moles(&once, "Fe+3");
    assert!((given - 4.0 * drawn(&events)).abs() < 1e-8);

    let (steps, _) = run(&[&mix[..], &["stir v1 600rpm 360s"; 5]].concat());
    assert!((moles(&steps, "Prussian_blue") - blue).abs() < 0.02 * blue);
}

#[test]
fn the_pale_solid_stays_pale_without_oxygen_and_needs_enough_of_both_ions() {
    let (swept, _) = run(&[
        "sweep v1 1atm",
        "add v1 water 50mL",
        "add v1 FeSO4 0.001mol",
        "add v1 K4Fe(CN)6 0.001mol",
        "wait 1h",
    ]);
    assert!(moles(&swept, "Prussian_blue") < 1e-9);
    assert!(moles(&swept, "iron_ii_ferrocyanide") > 4.9e-4);

    let (dilute, _) = run(&[
        "sweep v1 1atm",
        "add v1 water 1000mL",
        "add v1 FeSO4 0.000001mol",
        "add v1 K4Fe(CN)6 0.000001mol",
    ]);
    assert_eq!(moles(&dilute, "iron_ii_ferrocyanide"), 0.0);
}

#[test]
fn iron_three_turns_the_pale_solid_blue_without_any_air() {
    for (salt, amount) in [("FeCl3", 0.002), ("FeCl3", 0.0004)] {
        let ferric = format!("add v1 {salt} {amount}mol");
        let (bench, _) = run(&[
            "sweep v1 1atm",
            "add v1 water 50mL",
            "add v1 FeSO4 0.001mol",
            "add v1 K4Fe(CN)6 0.0005mol",
            &ferric,
            "wait 10s",
        ]);
        let blue = moles(&bench, "Prussian_blue");
        // How far it goes rests on an estimated solubility product, so only
        // that a visible amount forms is asked.
        assert!(blue > 1e-6, "{blue}");
        assert!((all_iron(&bench) - 1.5e-3 - amount).abs() < 1e-8);
        // Nothing was oxidised: the iron(II) put in is all still there.
        let two = moles(&bench, "Fe+2") + 2.0 * moles(&bench, "iron_ii_ferrocyanide");
        assert!((two - 1e-3).abs() < 1e-8, "{two}");
    }
}

/// An open beaker rusts on the air of the room: a nail in salt water loses about
/// 0.3 mm a year and one in plain water about a third of that (S235 steel,
/// Materials 2024, doi:10.3390/ma17235979: 0.30 and 0.05 over the first months).
#[test]
fn a_nail_in_an_open_beaker_rusts_as_fast_as_measured() {
    let mm_per_year = |salt: &str| {
        let mut script = vec!["add v1 water 200mL", "add v1 iron_nail 3g", "wait 24h"];
        if !salt.is_empty() {
            script.insert(1, salt);
        }
        let (bench, _) = run(&script);
        let molar_volume = 55.845 / 7.874 * 1e-6;
        let surface = 6.0 * 3.0 / 55.845 * molar_volume / 3.75e-3;
        2.0 * moles(&bench, "Fe2O3") * molar_volume / surface * 1000.0 * 365.25
    };
    let (salt, plain) = (mm_per_year("add v1 NaCl 7g"), mm_per_year(""));
    assert!((0.2..0.4).contains(&salt), "{salt} mm a year in salt water");
    assert!(
        (0.04..0.2).contains(&plain),
        "{plain} mm a year in plain water"
    );
}
