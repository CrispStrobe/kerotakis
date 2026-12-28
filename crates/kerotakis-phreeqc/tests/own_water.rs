//! Crystals that melt in their own water, on the production stack: a heat
//! pack from beginning to end, and the heat measured for others.

use kerotakis_core::own_water::heat_of_melting;
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

/// The thermometer after each line, and what was said.
fn run(script: &str) -> (Bench, Vec<f64>, Vec<Event>) {
    let (mut bench, mut stack) = (Bench::new(), stack());
    let (mut read, mut said) = (Vec::new(), Vec::new());
    for line in script.lines().filter(|line| !line.trim().is_empty()) {
        let op = parse_op(line).unwrap().expect("an operation");
        said.extend(bench.step_with(op, &mut stack, &PermissiveScreen).unwrap());
        read.push(bench.vessels[0].temperature.to_celsius());
    }
    let failed = |e: &&Event| matches!(e, Event::SolverFailed { .. });
    assert!(!said.iter().any(|e| failed(&e)), "{script}: {said:?}");
    (bench, read, said)
}

fn solid(bench: &Bench, key: &str) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn near(got: f64, want: f64, by: f64, what: &str) {
    assert!((got - want).abs() <= by, "{what}: {got}, not {want}");
}

/// A crystal lying in its strong solution does not outlive its transition: it
/// rests there until all of it has become the drier solid, which takes the
/// water up again on the way back. Nothing says that a melting was left out.
#[test]
fn a_wet_crystal_turns_into_the_drier_one_and_back() {
    for (hydrate, dry, transition, grams, water, joules, steps) in [
        ("LiCl·H2O", "LiCl", 98.0, 60, 3, 2, 9),
        ("MnCl2·4H2O", "MnCl2·2H2O", 58.1, 60, 5, 1, 8),
        ("CoSO4·7H2O", "CoSO4·6H2O", 40.7, 60, 5, 1, 12),
    ] {
        let start = format!("new beaker\nadd v1 water {water}mL\nadd v1 {hydrate} {grams}g\n");
        let warm = format!("heat v1 {joules}kJ\n").repeat(steps);
        let (bench, read, said) = run(&(start.clone() + &warm));
        assert!(solid(&bench, hydrate) < 1e-6 && solid(&bench, dry) > 0.05);
        let there = |t: &&f64| (**t - transition).abs() < 0.6;
        assert!(
            read.iter().filter(there).count() >= 2,
            "{hydrate}: {read:?}"
        );
        let rises = read[2..].windows(2).all(|pair| pair[1] > pair[0]);
        assert!(rises, "{hydrate}: {read:?}");
        let said = format!("{said:?}");
        assert!(!said.contains("melting is not modelled"), "{said}");

        let cold = format!("cool v1 {joules}kJ\n").repeat(steps);
        let (bench, read, _) = run(&(start + &warm + &cold));
        let back = &read[3 + steps..];
        assert!(
            back.iter().filter(there).count() >= 2,
            "{hydrate}: {back:?}"
        );
        assert!(solid(&bench, dry) < 1e-6 && solid(&bench, hydrate) > 0.1);
        near(back[steps - 1], read[2], 2.0, hydrate);
    }
}

/// Green vitriol, white vitriol, Epsom salt and nickel chloride lose their
/// water in two steps each. Warmed and cooled in small doses the glass stands
/// at both temperatures on the way up and on the way down, and ends with the
/// crystals it began with.
#[test]
fn a_salt_rests_at_each_of_its_transitions() {
    for (hydrate, last, transitions, joules, steps) in [
        ("FeSO4·7H2O", "FeSO4·H2O", [56.6, 64.0], 1.5, 12),
        ("ZnSO4·7H2O", "ZnSO4·H2O", [39.0, 70.0], 1.5, 10),
        ("epsomite", "MgSO4·H2O", [48.2, 68.0], 1.5, 12),
        ("NiCl2·6H2O", "NiCl2·2H2O", [35.2, 72.0], 0.75, 14),
    ] {
        let start = format!("new beaker\nadd v1 water 5mL\nadd v1 {hydrate} 60g\n");
        let warm = format!("heat v1 {joules}kJ\n").repeat(steps);
        let (bench, up, _) = run(&(start.clone() + &warm));
        assert!(solid(&bench, last) > 0.01 && solid(&bench, hydrate) < 1e-6);
        let cold = format!("cool v1 {joules}kJ\n").repeat(steps);
        let (bench, all, _) = run(&(start + &warm + &cold));
        let down = &all[up.len()..];
        for transition in transitions {
            for way in [&up[..], down] {
                let rests = way.iter().any(|t| (t - transition).abs() < 0.6);
                assert!(rests, "{hydrate} at {transition}: {way:?}");
            }
        }
        assert!(solid(&bench, last) < 1e-6 && solid(&bench, hydrate) > 0.1);
        near(down[steps - 1], up[2], 2.0, hydrate);
    }
}

/// Heated without liquid water a crystal gives its water off in steps too. It
/// rests at each while two crystals lie side by side, and nothing dissolves in
/// the water that is part of them.
#[test]
fn a_dry_crystal_gives_its_water_off_in_steps() {
    for chain in [
        &["chalcanthite", "CuSO4·3H2O", "CuSO4·H2O", "CuSO4"][..],
        &["epsomite", "MgSO4·6H2O", "MgSO4·H2O", "MgSO4"],
        &["MnCl2·4H2O", "MnCl2·2H2O", "MnCl2"],
        &["SrCl2·6H2O", "SrCl2·2H2O", "SrCl2·H2O", "SrCl2"],
        &["NiCl2·6H2O", "NiCl2·4H2O", "NiCl2·2H2O", "NiCl2"],
        &["CoSO4·7H2O", "CoSO4·6H2O", "CoSO4·H2O", "CoSO4"],
        &[
            "NiSO4·7H2O",
            "NiSO4·6H2O",
            "NiSO4·4H2O",
            "NiSO4·H2O",
            "NiSO4",
        ],
    ] {
        let start = format!("new beaker\nadd v1 {} 10g\n", chain[0]);
        let formula_units = solid(&run(&start).0, chain[0]);
        let (mut seen, mut script) = (vec![false; chain.len() - 1], start);
        for _ in 0..36 {
            script += "heat v1 0.6kJ\n";
        }
        let lines: Vec<&str> = script.lines().collect();
        let mut before = 0.0;
        for end in 3..=lines.len() {
            let (bench, read, said) = run(&lines[..end].join("\n"));
            let held: Vec<f64> = chain.iter().map(|key| solid(&bench, key)).collect();
            near(held.iter().sum(), formula_units, 1e-9, chain[0]);
            assert_eq!(
                bench.vessels[0].contents.len(),
                held.iter().filter(|n| **n > 0.0).count()
            );
            assert!(!said.iter().any(|e| matches!(e, Event::Dissolved { .. })));
            let now = read[end - 1];
            for step in 0..seen.len() {
                let both = held[step] > 1e-6 && held[step + 1] > 1e-6;
                seen[step] |= both && (now - before).abs() < 0.5;
            }
            before = now;
            if held[chain.len() - 1] > formula_units * 0.999 {
                break;
            }
        }
        assert!(seen.iter().all(|rested| *rested), "{chain:?}: {seen:?}");
    }
}

/// International Critical Tables V, p. 131, kJ/mol. The first was not used for
/// the tables of the bench: there the heat follows from the heats of solution
/// and dilution alone.
#[test]
fn melting_takes_up_the_heat_that_was_measured() {
    PhreeqcEquilibrator::new().expect("engine");
    for (key, measured, within) in [
        ("Zn(NO3)2·6H2O", 38.6, 0.12),
        ("Na2S2O3·5H2O", 49.65, 0.01),
        ("Na2HPO4·12H2O", 100.1, 0.01),
        ("CaCl2·6H2O", 37.3, 0.01),
        ("Ca(NO3)2·4H2O", 33.6, 0.01),
        ("Mg(NO3)2·6H2O", 41.0, 0.01),
        ("bischofite", 35.1, 0.01),
        ("Ni(NO3)2·6H2O", 44.3, 0.01),
        ("cobalt_nitrate_hexahydrate", 36.8, 0.01),
        // Of single papers, see the rows of `electrolyte-solutions-v1.toml`.
        ("FeCl3·6H2O", 55.7, 0.01),
        ("Fe(NO3)3·9H2O", 69.8, 0.01),
        ("Ba(OH)2·8H2O", 95.0, 0.01),
        ("KAl(SO4)2·12H2O", 124.0, 0.01),
        ("Na3PO4·12H2O", 78.0, 0.01),
        // Nothing was entered for this one: its heat follows from the rows of
        // aluminium and ammonium sulfate, 132 kJ/mol.
        ("NH4Al(SO4)2·12H2O", 119.7, 0.12),
    ] {
        let (_, heat) = heat_of_melting(key).unwrap_or_else(|| panic!("{key} melts"));
        near(heat / 1000.0, measured, within * measured, key);
    }
}

/// As anything at rest does. Two temperatures for one content of heat let
/// baryta get warmer as it was cooled. With the crystal's own water and with
/// some to spare. Not with less: the dry salt that is over then dissolves by a
/// curve that belongs to a drier hydrate, which the bench does not have.
#[test]
fn a_melt_holds_more_heat_the_warmer_it_is() {
    PhreeqcEquilibrator::new().expect("engine");
    let mut tried = 0;
    let mut cooler = Vec::new();
    for row in kerotakis_core::solubility::rows_for_melts() {
        let key = &row.crystal;
        if !kerotakis_core::own_water::melts(key) {
            continue;
        }
        let from = row.crystal_melts_at() - 20.0;
        let kelvins: Vec<f64> = (0..200).map(|step| from + 0.25 * f64::from(step)).collect();
        for water in [0.0, 0.1, 0.4, 1.5] {
            let held = kerotakis_core::own_water::heat_held(key, water, &kelvins)
                .unwrap_or_else(|| panic!("{key} +{water}"));
            tried += 1;
            if let Some(at) = held.windows(2).position(|w| w[1] <= w[0]) {
                cooler.push(format!("{key} +{water} at {} K", kelvins[at]));
            }
        }
    }
    assert!(tried > 50, "{tried}");
    assert!(cooler.is_empty(), "{cooler:#?}");
}

/// Four crystals that got as hot as a stone without melting: iron(III)
/// chloride at 37 °C, iron(III) nitrate at 47, barium hydroxide at 78 and
/// potassium alum at 93.
#[test]
fn these_crystals_melt_where_they_were_measured_to() {
    for (key, half, celsius) in [
        ("FeCl3·6H2O", 6, 36.9),
        ("Fe(NO3)3·9H2O", 6, 46.9),
        ("Ba(OH)2·8H2O", 12, 77.9),
        ("KAl(SO4)2·12H2O", 11, 92.9),
    ] {
        let (bench, read, _) = run(&format!("add v1 {key} 50g\nheat v1 {half}kJ"));
        near(read[1], celsius, 0.6, key);
        let units = 50.0 / species::lookup_key(key).unwrap().molar_mass;
        let left = solid(&bench, key) / units;
        assert!((0.05..0.95).contains(&left), "{key}: {left}");
    }
}

/// Baryta from the dry salt and water is the same melt as baryta crystals, and
/// heat taken out in small doses is worth as much as in one. Dry salt used to
/// come out for nothing: fifteen doses ended 22 degrees above a single one, and
/// one of them warmed the vessel.
#[test]
fn small_doses_of_cold_are_worth_as_much_as_a_large_one() {
    let start = "add v1 water 100mL\nadd v1 Ba(OH)2 90g\nheat v1 60kJ\n";
    let end = |doses: usize| {
        let cool = format!("cool v1 {}kJ\n", 60 / doses);
        let (_, read, _) = run(&format!("{start}{}", cool.repeat(doses)));
        let cooling = &read[2..];
        assert!(cooling.windows(2).all(|w| w[1] <= w[0] + 0.01), "{read:?}");
        cooling[doses]
    };
    let one = end(1);
    for doses in [4, 15] {
        near(end(doses), one, 0.2, &format!("{doses} doses"));
    }
}

/// Some of the water boils off, and the crystals that form on cooling cannot
/// bind all of the salt: what is over stays in a little of the water.
#[test]
fn an_alum_short_of_water_sets_without_leaving_dry_ions() {
    let (bench, read, _) = run("add v1 KAl(SO4)2·12H2O 50g
        heat v1 23kJ
        cool v1 25kJ");
    let vessel = &bench.vessels[0];
    let of = |phase: Phase, key: &str| -> f64 {
        let ours = |p: &&Portion| p.phase == phase && p.species.0 == key;
        vessel.contents.iter().filter(ours).map(|p| p.moles.0).sum()
    };
    assert!(read[1] > 100.0 && read[2] < 90.0, "{read:?}");
    assert!(solid(&bench, "KAl(SO4)2·12H2O") > 0.05);
    let (salt, water) = (of(Phase::Aqueous, "K+"), of(Phase::Liquid, "water"));
    assert!(salt > 0.0 && water / salt > 5.0, "{salt}, {water}");
}

#[test]
fn a_heat_pack_stays_liquid_until_it_is_seeded() {
    let (bench, read, said) = run("add v1 NaCH3COO·3H2O 100g
        heat v1 15kJ
        heat v1 20kJ
        cool v1 23kJ
        add v1 NaCH3COO·3H2O 0.1g
        cool v1 12kJ");
    let [_, melting, melted, cold, seeded, set] = read[..] else {
        panic!("{read:?}")
    };
    near(melting, 57.7, 0.4, "half melted it is as warm as it melts");
    assert!(melted > 60.0, "{melted}");
    assert!(cold < 0.0, "the melt cools without setting: {cold}");
    near(seeded, 57.7, 0.4, "a seed crystal warms it back");
    // What went in came out again.
    near(set, 25.0, 0.5, "set and cold");
    near(solid(&bench, "NaCH3COO·3H2O"), 0.7356, 1e-4, "crystals");
    assert!(said.iter().any(
        |e| matches!(e, Event::MeltedInOwnWater { hydrate, .. } if hydrate.0 == "NaCH3COO·3H2O")
    ));
    assert!(said
        .iter()
        .any(|e| matches!(e, Event::Supersaturated { .. })));
}

/// Standing in the room it keeps its warmth while it sets, and is cold once
/// it has.
#[test]
fn a_setting_melt_keeps_its_warmth_in_the_room() {
    let (_, read, said) = run("add v1 NaCH3COO·3H2O 50g
        heat v1 18kJ
        wait 2h
        add v1 NaCH3COO·3H2O 0.1g
        wait 20min
        wait 3h");
    let [_, _, cold, seeded, standing, end] = read[..] else {
        panic!("{read:?}")
    };
    near(cold, 25.0, 0.5, "melted and cold");
    near(seeded, 57.7, 0.4, "seeded");
    near(standing, 57.5, 0.6, "20 minutes on");
    near(end, 25.0, 0.5, "hours on");
    let crystals = said
        .iter()
        .filter(
            |e| matches!(e, Event::Precipitated { species, .. } if species.0 == "NaCH3COO·3H2O"),
        )
        .count();
    assert!(crystals <= 5, "told once in a wait, not {crystals} times");
}

/// Melting and setting are one path walked both ways, whatever the size of
/// the steps, and also where the crystal melts at one temperature sharply.
#[test]
fn melting_and_setting_close() {
    for key in [
        "CaCl2·6H2O",
        "Mg(NO3)2·6H2O",
        "Ca(NO3)2·4H2O",
        "Na2HPO4·12H2O",
        "Zn(NO3)2·6H2O",
    ] {
        let (bench, read, _) = run(&format!(
            "add v1 {key} 50g
            heat v1 6kJ
            heat v1 6kJ
            cool v1 4kJ
            cool v1 4kJ
            cool v1 3.9kJ"
        ));
        let end = read[read.len() - 1];
        assert!((25.0..28.0).contains(&end), "{key}: {read:?}");
        let grams = species::lookup_key(key).unwrap().molar_mass;
        near(solid(&bench, key) * grams, 50.0, 0.01, key);
    }
}

/// The colder a strong solution, the less it holds: with a little water over
/// its crystals the same state is reached from either side.
#[test]
fn a_little_water_dissolves_crystals_and_cools() {
    let (bench, read, said) = run("add v1 Na2S2O3·5H2O 50g
        add v1 water 2g");
    assert!((10.0..22.0).contains(&read[1]), "{read:?}");
    assert!(solid(&bench, "Na2S2O3·5H2O") > 0.1);
    let dissolved =
        |e: &Event| matches!(e, Event::Dissolved { species, .. } if species.0 == "Na2S2O3·5H2O");
    assert!(said.iter().any(dissolved), "{said:?}");
    // No pH is claimed for it, and that is said.
    assert!(bench.vessels[0].solution.is_none());
    assert!(bench.vessels[0].activity_range_refusal.is_some());
}

/// The heat that melts a solid never warmed it: the step tells where the
/// thermometer began and ended, and one melting.
#[test]
fn a_heated_hydrate_is_told_without_the_heat_it_never_had() {
    for key in ["Na2SO4·10H2O", "NaCH3COO·3H2O"] {
        let (_, read, said) = run(&format!("add v1 {key} 50g\nheat v1 10kJ"));
        let told: Vec<_> = said
            .iter()
            .filter_map(|e| match e {
                Event::TemperatureChanged { to, .. } => Some(to.to_celsius()),
                _ => None,
            })
            .collect();
        assert_eq!(told.len(), 1, "{key}: {told:?}");
        near(told[0], read[1], 0.01, key);
        let melted = |e: &&Event| matches!(e, Event::MeltedInOwnWater { .. });
        assert_eq!(said.iter().filter(melted).count(), 1, "{key}");
    }
}

/// It sets over hours and takes its water back all along: one line, not one
/// for every few minutes of the wait, whether it was heated to the boil first
/// or only melted. (Until 2026-12-27 the clock cooled the melt to the room at
/// once unless something else in it had a transition to pass.)
#[test]
fn glaubers_salt_that_sets_as_it_stands_says_so_once() {
    for heat in ["30kJ", "18kJ"] {
        let (_, temperatures, said) = run(&format!(
            "add v1 Na2SO4·10H2O 60g
            heat v1 {heat}
            wait 3h"
        ));
        let taken_back = |e: &&Event| matches!(e, Event::Hydrated { hydrate, .. } if hydrate.0 == "Na2SO4·10H2O");
        assert_eq!(said.iter().filter(taken_back).count(), 1, "{said:?}");
        // Still setting: it holds its melting point for as long as that takes,
        // and is never colder on the way.
        near(*temperatures.last().unwrap(), 32.0, 0.5, "setting");
        let coldest = said.iter().filter_map(|e| match e {
            Event::TemperatureChanged { to, .. } => Some(to.to_celsius()),
            _ => None,
        });
        let coldest = coldest.fold(f64::INFINITY, f64::min);
        assert!(coldest > 31.0, "{heat}: {coldest}");
    }
}

/// The room supplies the water. A refused operation partway through must
/// leave the uptake, elapsed time and the record of earlier steps intact.
#[test]
fn long_exposure_accounts_for_the_rooms_water_across_a_refusal() {
    let (mut bench, mut stack) = (Bench::new(), stack());
    let op = |line: &str| parse_op(line).unwrap().unwrap();
    bench
        .step_with(op("add v1 MgCl2 0.05mol"), &mut stack, &PermissiveScreen)
        .unwrap();
    let mut uptake = 0.0;
    for day in 1..=4 {
        let events = bench
            .step_with(op("wait 24h"), &mut stack, &PermissiveScreen)
            .unwrap();
        for event in events {
            match event {
                Event::GasAbsorbed { species, moles, .. } if species.0 == "water" => {
                    uptake += moles.0;
                }
                Event::SolverFailed { .. } => panic!("{event:?}"),
                other => {
                    if let Some((_, species, moles)) = other.left_as_gas() {
                        if species.0 == "water" {
                            uptake -= moles.0;
                        }
                    }
                }
            }
        }
        let vessel = &bench.vessels[0];
        let ledger = ConservedLedger::from_vessel(vessel);
        near(
            vessel.elapsed_seconds,
            f64::from(day) * 86400.0,
            1e-8,
            "clock",
        );
        near(ledger.elements["Mg"], 0.05, 1e-10, "Mg");
        near(ledger.elements["Cl"], 0.10, 1e-10, "Cl");
        assert!(uptake > 0.0);
        near(ledger.elements["H"], 2.0 * uptake, 1e-10, "H");
        near(ledger.elements["O"], uptake, 1e-10, "O");
        near(ledger.charge, 0.0, 1e-10, "charge");
        let before = format!("{bench:?}");
        let refused = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new("water"),
            moles: Moles(f64::INFINITY),
            at: None,
        };
        // The numeric API returns an error. The explicit solver API
        // records a diagnostic and leaves everything else unchanged.
        assert!(bench.step(refused.clone()).is_err());
        assert_eq!(format!("{bench:?}"), before);
        let mut expected = bench.clone();
        let reply = bench
            .step_with(refused.clone(), &mut stack, &PermissiveScreen)
            .unwrap();
        assert!(matches!(reply.as_slice(), [Event::NotYetModeled { .. }]));
        expected.log.push(kerotakis_core::ops::LogEntry {
            step: expected.log.len(),
            operator: refused,
            events: reply,
        });
        assert_eq!(format!("{bench:?}"), format!("{expected:?}"));
    }
}

/// Washing phosphate under a little water, warmed in one dose or in nine:
/// the crystals dissolve over the same heat and end at the same temperature.
/// `run` fails if a solver gives up on the way, as it did at 30 and 34 C.
#[test]
fn phosphate_crystals_warm_the_same_in_one_dose_or_nine() {
    let start = "new beaker\nadd v1 Na2HPO4·12H2O 0.03mol\nadd v1 water 5mL\n";
    let (whole, one, _) = run(&format!("{start}heat v1 4500J"));
    let (parts, nine, _) = run(&format!("{start}{}", "heat v1 500J\n".repeat(9)));
    near(*nine.last().unwrap(), *one.last().unwrap(), 0.1, "C");
    for bench in [&whole, &parts] {
        near(solid(bench, "Na2HPO4·12H2O"), 0.0, 1e-6, "crystals left");
    }
}

/// A thin solution chilled hard makes ice at its freezing point and stays
/// there, in one dose as in six. In one it went to -47 °C without any ice:
/// the chemistry was asked down there, and dissolved 40 mol/kg of air.
#[test]
fn a_hard_chill_makes_ice_and_no_supercooled_brine() {
    let held = |bench: &Bench, phase: Phase| -> f64 {
        let water = |p: &&Portion| p.species.0 == "water" && p.phase == phase;
        let contents = bench.vessels[0].contents.iter();
        contents.filter(water).map(|p| p.moles.0).sum()
    };
    for (salt, celsius) in [
        // Ice and salt together, worked out from the solubility at 0 C.
        ("KIO3 8g", -0.72),
        ("KClO3 8g", -0.87),
        ("Na3PO4·12H2O 5g", -0.43),
    ] {
        let start = format!("new beaker\nadd v1 water 100g\nadd v1 {salt}\n");
        let (whole, one, _) = run(&format!("{start}cool v1 30kJ"));
        let (parts, six, _) = run(&format!("{start}{}", "cool v1 5kJ\n".repeat(6)));
        near(*one.last().unwrap(), celsius, 0.2, salt);
        near(*six.last().unwrap(), *one.last().unwrap(), 0.05, salt);
        for bench in [&whole, &parts] {
            let (ice, liquid) = (held(bench, Phase::Solid), held(bench, Phase::Liquid));
            assert!(ice > 2.0 && liquid > 1.0, "{salt}: {ice} mol of ice");
        }
    }
}
