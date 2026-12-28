//! Solutions far stronger than the models were first made for, on the
//! production stack: that they settle at all, lose nothing, do not leave the
//! boil of what they are, and come out of their bottles at rest.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

fn go_on(bench: &mut Bench, stack: &mut SolverStack, script: &str) -> Vec<Event> {
    let mut said = Vec::new();
    for line in script.lines().filter(|line| !line.trim().is_empty()) {
        let op = parse_op(line).unwrap().expect("an operation");
        said.extend(bench.step_with(op, stack, &PermissiveScreen).unwrap());
    }
    let failed: Vec<_> = said
        .iter()
        .filter(|e| matches!(e, Event::SolverFailed { .. }))
        .collect();
    assert!(
        failed.is_empty(),
        "{script}: {failed:?} in {:?}",
        bench.vessels[0].contents
    );
    said
}

fn run(script: &str) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let said = go_on(&mut bench, &mut stack(), script);
    (bench, said)
}

/// In a bath from now on.
fn hold(bench: &mut Bench, celsius: f64) {
    bench.vessels[0].thermal_mode = ThermalMode::Thermostatted(Kelvin(celsius + 273.15));
    bench.vessels[0].temperature = Kelvin(celsius + 273.15);
}

fn celsius(bench: &Bench) -> f64 {
    bench.vessels[0].temperature.to_celsius()
}

fn moles(bench: &Bench, key: &str, phase: Phase) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// More quicklime than the water can cool boils it at 100 °C: the milk of
/// lime is a solid under a weak solution, not a brine.
#[test]
fn slaking_lime_boils_at_the_boil_of_limewater() {
    for lime in [0.3, 0.5] {
        let (bench, _) = run(&format!("add v1 water 50mL\nadd v1 CaO {lime}mol"));
        assert!((celsius(&bench) - 100.0).abs() < 0.5, "{}", celsius(&bench));
        let slaked = moles(&bench, "Ca(OH)2", Phase::Solid);
        assert!(slaked > 0.95 * lime, "{slaked} of {lime}");
    }
}

/// Whatever is in a bottled solution dissolved long ago.
#[test]
fn bottled_solutions_are_at_rest() {
    for bottle in [
        "sodium_hydroxide_solution_25_percent 50g",
        "sulfuric_acid_30_percent 50g",
        "hydrochloric_acid_20_percent 50g",
        "alkaline_battery_electrolyte 50g",
        "sugar_water 50g",
        "isopropanol_70_percent 50mL",
    ] {
        let (bench, _) = run(&format!("add v1 {bottle}"));
        let t = celsius(&bench);
        assert!((t - 25.0).abs() < 0.1, "{bottle} stands at {t} °C");
    }
}

/// Dissolved from the solid it gives far more than the same amount poured
/// from the bottle, and the bottle still gives something.
#[test]
fn a_bottled_lye_gives_only_its_heat_of_dilution() {
    let (poured, _) = run("add v1 water 50mL\nadd v1 sodium_hydroxide_solution_25_percent 50g");
    let (made, _) = run("add v1 water 87.5g\nadd v1 NaOH 12.5g");
    let (poured, made) = (celsius(&poured) - 25.0, celsius(&made) - 25.0);
    assert!(poured > 0.5 && poured < 4.0, "{poured}");
    assert!(made > 25.0, "{made}");
}

/// Past the strength the engine converges at, nothing may go missing.
#[test]
fn the_strongest_lyes_settle_and_keep_their_sodium() {
    let mut last = 0.0;
    for grams in [20.0, 40.0, 50.0, 60.0] {
        let (bench, _) = run(&format!("add v1 water 50g\nadd v1 NaOH {grams}g"));
        let sodium = moles(&bench, "Na+", Phase::Aqueous) + moles(&bench, "NaOH", Phase::Solid);
        assert!(
            (sodium - grams / 39.997).abs() < 1e-4,
            "{grams} g: {sodium}"
        );
        assert!(celsius(&bench) > last, "{grams} g: {}", celsius(&bench));
        last = celsius(&bench);
    }
}

/// The hydroxide a strong carbonate makes by itself is no reason to refuse
/// the heat of the step, on either side of a millimole.
#[test]
fn potash_dissolves_at_every_strength() {
    for grams in [10, 20, 30, 40, 55] {
        let (bench, _) = run(&format!("add v1 water 60mL\nadd v1 K2CO3 {grams}g"));
        let left = moles(&bench, "K2CO3", Phase::Solid);
        assert!(left < 1e-6, "{grams} g: {left} mol left");
        assert!(celsius(&bench) > 27.0, "{grams} g: {}", celsius(&bench));
    }
}

/// Lime is the salt that dissolves better in the cold: measured, 0.16 g of
/// the hydroxide in 100 g of water at 25 °C and 0.085 g at 90 °C.
#[test]
fn limewater_is_half_as_strong_near_the_boil() {
    let dissolved = |at: f64| {
        let (mut bench, _) = run("add v1 water 500mL");
        hold(&mut bench, at);
        go_on(&mut bench, &mut stack(), "add v1 Ca(OH)2 2g");
        let water = moles(&bench, "water", Phase::Liquid) * 0.018015;
        moles(&bench, "Ca+2", Phase::Aqueous) * 74.09 / water / 10.0
    };
    let (cold, hot) = (dissolved(25.0), dissolved(90.0));
    assert!((0.14..0.18).contains(&cold), "{cold} g at 25 °C");
    assert!((0.075..0.095).contains(&hot), "{hot} g at 90 °C");
}

/// Nearly all the chromate of a strong solution sits in pairs with sodium.
/// It is chromate all the same: yellow, and no dichromate at pH 9.
#[test]
fn a_strong_chromate_stays_chromate() {
    let (bench, _) = run("add v1 water 100g\nadd v1 Na2CrO4 60g\nwait 1min");
    let all = 60.0 / 161.97;
    let chromate = moles(&bench, "CrO4-2", Phase::Aqueous);
    assert!((chromate / all - 1.0).abs() < 0.01, "{chromate} of {all}");
    let base = moles(&bench, "base_equivalents", Phase::Aqueous);
    assert!(base < 1e-3, "{base} mol of alkali made up");
}

/// Sealed water taken past what the glass holds flashes when it breaks; it
/// does not stand about at 137 °C until somebody touches it again.
#[test]
fn water_flashes_in_the_step_that_breaks_the_flask() {
    let (bench, said) = run("add v1 water 100mL\nseal v1 200mL\nheat v1 48kJ");
    assert!(
        said.iter().any(|e| matches!(e, Event::Burst { .. })),
        "{said:?}"
    );
    assert!((celsius(&bench) - 100.0).abs() < 0.5, "{}", celsius(&bench));
}

/// Dissolve hot, let cool, and what no longer fits is on the bottom, with
/// its crystal water, and nothing lost.
#[test]
fn salts_with_a_measured_curve_come_back_out() {
    let mut wrong = Vec::new();
    for row in solubility::rows()
        .iter()
        .filter(|row| !row.waits_for_a_seed)
        // Leaves water of 80 °C as two gases.
        .filter(|row| row.dissolves != "(NH4)2CO3")
    {
        let Some(dry) = species::lookup_key(&row.dissolves) else {
            panic!("{} is not in the registry", row.dissolves);
        };
        let (warm, cold) = (row.grams_per_kg_at(353.15), row.grams_per_kg_at(293.15));
        if warm < 1.25 * cold {
            continue;
        }
        // Between the two limits: all of it dissolves warm. What the shelf
        // has as crystals brings water along, and past a strength it would
        // dissolve in that alone.
        let anhydrous = row.dry_g_per_mol();
        let brings = dry.molar_mass - anhydrous;
        let strength = (0.001 * (cold + 0.8 * (warm - cold))).min(0.8 * anhydrous / brings);
        let added = 100.0 * strength / (anhydrous - strength * brings);
        let grams = added * dry.molar_mass;
        let mut stack = stack();
        let mut bench = Bench::new();
        go_on(&mut bench, &mut stack, "add v1 water 100g");
        hold(&mut bench, 80.0);
        let add = format!("add v1 {} {grams:.4}g\nwait 1min", row.dissolves);
        go_on(&mut bench, &mut stack, &add);
        hold(&mut bench, 20.0);
        go_on(&mut bench, &mut stack, "wait 1min");
        let water = moles(&bench, "water", Phase::Liquid) * 0.018015;
        let dissolved = row.dissolved_moles(&bench.vessels[0]);
        // Borax and water make boric acid, sulfide and water hydrosulfide and
        // hydroxide, and the table counts that water.
        let water = water + 0.001 * row.water_in_the_ions_g(&bench.vessels[0]);
        let dissolved = dissolved * anhydrous / water;
        // The crystals of the last minute have warmed it a little.
        let cold = row.grams_per_kg_at(bench.vessels[0].temperature.0);
        // Where the crystals drank all the water, the last drop is no measure.
        if water > 1e-3 && (dissolved / cold - 1.0).abs() > 0.01 {
            wrong.push(format!(
                "{}: {dissolved:.1} g/kg dissolved at 20 °C, the table has {cold:.1}",
                row.dissolves
            ));
        }
        let out = moles(&bench, &row.crystal, Phase::Solid);
        if out <= 0.0 {
            wrong.push(format!("{}: no {}", row.dissolves, row.crystal));
        }
        // Counted by the metal: chromate and dichromate change places. Of
        // ammonium some leaves the open glass as gas, so its salt is counted
        // by the hydrogen phosphate.
        let volatile = row.crystal == "(NH4)2HPO4";
        let (metal, count) = &row.ions[usize::from(volatile)];
        let mut kept = out + moles(&bench, metal, Phase::Aqueous) / count;
        if volatile {
            kept += moles(&bench, "H2PO4-", Phase::Aqueous);
        }
        if row.crystal != row.dissolves {
            kept += moles(&bench, &row.dissolves, Phase::Solid);
        }
        // Short of water, some of it stays a drier crystal.
        for (_, drier) in &row.then {
            kept += moles(&bench, drier, Phase::Solid);
        }
        // An acid sulfate drops some of the neutral one beside itself.
        if row.dissolves == "KHSO4" {
            kept += 2.0 * moles(&bench, "K2SO4", Phase::Solid);
        }
        if (kept - added).abs() > 1e-3 * kept {
            wrong.push(format!("{}: {kept} mol of {added}", row.dissolves));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Hartshorn heated dry goes up as gas and leaves nothing. In hot water it
/// dissolves first, and the solution loses its carbon dioxide well ahead of
/// its ammonia.
#[test]
fn hartshorn_dissolves_in_hot_water_before_it_comes_apart() {
    let (bench, said) = run("add v1 water 100g\nheat v1 25kJ\nadd v1 (NH4)2CO3 10g\nwait 1min");
    let gone = |key: &str| -> f64 {
        said.iter()
            .filter_map(|event| match event {
                Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
                _ => None,
            })
            .sum()
    };
    let salt = 10.0 / species::lookup_key("(NH4)2CO3").unwrap().molar_mass;
    assert!(said.iter().any(
        |event| matches!(event, Event::Dissolved { species, .. } if species.0 == "(NH4)2CO3")
    ));
    let (ammonia, carbon_dioxide) = (gone("NH3"), gone("CO2"));
    assert!(
        carbon_dioxide > 1e-3 && carbon_dioxide < 0.9 * salt,
        "{carbon_dioxide}"
    );
    assert!(ammonia / 2.0 < carbon_dioxide, "{ammonia} {carbon_dioxide}");
    let kept = moles(&bench, "NH4+", Phase::Aqueous) + moles(&bench, "NH3", Phase::Aqueous);
    assert!(
        (kept + ammonia - 2.0 * salt).abs() < 1e-3 * salt,
        "{kept} + {ammonia}"
    );

    // At 215 kJ/mol; it used to go for nothing, after 2 kJ.
    let (bench, _) = run("add v1 (NH4)2CO3 5g\nheat v1 13kJ");
    assert!(moles(&bench, "(NH4)2CO3", Phase::Solid) < 1e-9);
}

/// Water holds 41 g of sodium fluoride a litre when it is cold and hardly more
/// when it boils, and the rest lies on the bottom.
#[test]
fn boiling_water_dissolves_no_more_than_was_measured() {
    let (bench, _) = run("add v1 water 100mL\nadd v1 NaF 60g\nheat v1 60kJ");
    assert!(celsius(&bench) < 101.5, "{} °C", celsius(&bench));
    let dissolved = moles(&bench, "F-", Phase::Aqueous);
    assert!((0.08..0.15).contains(&dissolved), "{dissolved} mol");
}

/// Baryta crystals melt at 78 °C. The heat they give out as they form warms
/// the solution to there and no further.
#[test]
fn crystals_warm_a_cold_solution_to_their_melting_point() {
    let (bench, _) = run("add v1 water 100mL\nadd v1 Ba(OH)2 90g\nheat v1 60kJ\ncool v1 30kJ");
    assert!(
        (76.5..78.5).contains(&celsius(&bench)),
        "{} °C",
        celsius(&bench)
    );
    let crystals = moles(&bench, "Ba(OH)2·8H2O", Phase::Solid);
    let drier = moles(&bench, "Ba(OH)2·3H2O", Phase::Solid);
    let dissolved = moles(&bench, "Ba+2", Phase::Aqueous);
    // Corrected 2026-12-25 (was more than 0.3 mol, at 83 kJ/mol): cooling the
    // melt to 78 °C takes 8.4 of the 30 kJ, and at 95 kJ/mol the rest sets 0.227.
    // Corrected 2026-12-28: that left 990 g in a kilogram of water, which holds
    // 841 at 78 °C. The rest lies there as the crystal with three waters. By the
    // heats of formation (NBS 1982) that one takes 64 of the 95 kJ less to
    // dissolve, 31, so that 0.197 · 95 + 0.103 · 31 make up the 21.6 kJ.
    assert!(
        (0.18..0.21).contains(&crystals) && (0.09..0.12).contains(&drier),
        "{crystals} {drier}"
    );
    assert!((crystals * 95.0 + drier * 31.0 - 21.6).abs() < 1.0);
    let kilograms = moles(&bench, "water", Phase::Liquid) * 0.018015;
    let held = dissolved * 171.34 / kilograms;
    assert!((held - 841.0).abs() < 25.0, "{held} g/kg");
    let base = moles(&bench, "base_equivalents", Phase::Aqueous);
    assert!((base - 2.0 * dissolved).abs() < 1e-3, "{base}");
}

/// Twice that heat is more than the melt has to give: it sets, and the
/// crystals go on cooling. The dose used to stop at -10 °C, 21 kJ short, and
/// leave the vessel at the melting point.
#[test]
fn a_melt_that_has_set_goes_on_cooling() {
    let (bench, events) = run("add v1 water 100mL\nadd v1 Ba(OH)2 90g\nheat v1 60kJ\ncool v1 60kJ");
    let given = events.iter().rev().find_map(|event| match event {
        Event::EnergyTransferred {
            heating: false,
            delivered_j,
            ..
        } => Some(*delivered_j),
        _ => None,
    });
    assert!((given.unwrap() - 60_000.0).abs() < 1.0, "{given:?}");
    // Corrected 2026-12-25 (was -10 to 20 °C, from a heat of setting that the
    // solubility gave, 83 kJ/mol). 171 g of melt cool from 103 to 78 °C for
    // 8.4 kJ, 0.513 mol set for 48.8 at the 95 kJ/mol that were measured, and
    // the 2.8 left cool the crystals by 14 degrees.
    assert!(
        (60.0..68.0).contains(&celsius(&bench)),
        "{}",
        celsius(&bench)
    );
    let crystals = moles(&bench, "Ba(OH)2·8H2O", Phase::Solid);
    assert!((0.51..0.53).contains(&crystals), "{crystals}");
}

/// Oxalate is booked by its acid, and still dissolves no further than the
/// table goes, whatever the time.
#[test]
fn sodium_oxalate_comes_to_rest() {
    let (mut bench, _) = run("add v1 water 100mL\nadd v1 Na2C2O4 60g\nwait 1h");
    let solid = moles(&bench, "Na2C2O4", Phase::Solid);
    go_on(&mut bench, &mut stack(), "wait 1h\nwait 1h");
    let later = moles(&bench, "Na2C2O4", Phase::Solid);
    assert!((solid - later).abs() < 1e-3, "{solid} then {later}");
    assert!((60.0 - 134.0 * later) < 5.0, "{later} mol left");
}

/// Iron(II) beside ammonium rusts in air as it does alone: the iron keeps its
/// books, and ammonium is not asked for electrons.
#[test]
fn iron_beside_ammonium_stands_in_air() {
    for salts in [
        "add v1 NH4Cl 5g\nadd v1 FeCl2 5g",
        "add v1 (NH4)2Fe(SO4)2·6H2O 15g",
    ] {
        let (bench, _) = run(&format!("add v1 water 100g\n{salts}\nwait 1h\nwait 5h"));
        let two = moles(&bench, "Fe+2", Phase::Aqueous);
        let three = moles(&bench, "Fe+3", Phase::Aqueous) + moles(&bench, "Fe(OH)3", Phase::Solid);
        assert!(three > 0.0 && three < 0.05 * two, "{two} {three}");
        let solution = bench.vessels[0].solution.as_ref().expect("an answer");
        assert!((2.0..7.0).contains(&solution.ph), "{}", solution.ph);
    }
}

/// What two dissolved salts make together comes out in the same step.
#[test]
fn silver_nitrate_and_copper_sulfate_throw_out_silver_sulfate() {
    let (bench, _) = run("add v1 water 100mL\nadd v1 AgNO3 0.01mol\nadd v1 CuSO4 0.01mol");
    let solid = moles(&bench, "Ag2SO4", Phase::Solid);
    assert!((0.002..0.003).contains(&solid), "{solid}");
}

/// Two neighbouring answers that the engine cannot tell apart are one answer.
#[test]
fn strong_sodium_sulfide_gets_an_answer() {
    let (bench, _) = run("add v1 water 100mL\nadd v1 Na2S 40g\nheat v1 10kJ");
    let ph = bench.vessels[0].solution.as_ref().expect("an answer").ph;
    assert!(ph > 12.0, "{ph}");
}

/// Adjacent heat doses used to exhaust the pass budget while the native
/// engine alternated among very close readings at the boiling point.
#[test]
fn concentrated_brine_closes_across_adjacent_heat_doses() {
    for joules in [9998, 10004, 10009, 10015, 10025] {
        let (bench, _) = run(&format!(
            "add v1 water 100mL\nadd v1 Na2S 40g\nheat v1 {joules}J"
        ));
        let v = &bench.vessels[0];
        let answer = v.solution.as_ref().unwrap();
        assert!(answer.ph > 12.0 && answer.ph.is_finite());
        assert!((moles(&bench, "Na+", Phase::Aqueous) - 1.0251218934).abs() < 1e-6);
    }
}

/// Ice and salt come down together in many small rounds of computing. What is
/// said of it is said once, and adds up to what there is.
#[test]
fn a_cold_pack_freezes_once() {
    let (bench, said) = run("add v1 water 100mL @ 10C\nadd v1 NH4NO3 100g @ 10C");
    let ice: Vec<f64> = said
        .iter()
        .filter_map(|event| match event {
            Event::StateChanged {
                to: Phase::Solid,
                moles: Some(moles),
                ..
            } => Some(moles.0),
            _ => None,
        })
        .collect();
    assert_eq!(ice.len(), 1, "{ice:?}");
    let there = moles(&bench, "water", Phase::Solid);
    assert!((ice[0] - there).abs() < 1e-6, "{ice:?} of {there}");
    let characterized = said
        .iter()
        .filter(|event| matches!(event, Event::SolutionCharacterized { .. }))
        .count();
    assert!(characterized <= 2, "{characterized}");
}

/// The hydroxides of the alkali metals dissolve as their salts do, up to the
/// limit that was measured where there is one.
#[test]
fn lithium_hydroxide_dissolves_with_heat_and_makes_a_strong_base() {
    let (bench, _) = run("add v1 water 100mL\nadd v1 LiOH 2g");
    assert!(moles(&bench, "LiOH", Phase::Solid) < 1e-6);
    assert!(celsius(&bench) > 27.0, "{}", celsius(&bench));
    let ph = bench.vessels[0].solution.as_ref().expect("solved").ph;
    assert!((13.0..14.0).contains(&ph), "{ph}");
}

/// The same salt in the same water is the same solution, whether the crystals
/// or the bottle brought the water.
#[test]
fn crystals_bring_their_water() {
    let (wet, _) = run("add v1 water 100g\nadd v1 Cu(NO3)2·3H2O 24.16g");
    let water = moles(&wet, "water", Phase::Liquid);
    assert!((water - 100.0 / 18.015 - 0.3).abs() < 2e-3, "{water}");
    let strength = wet.vessels[0]
        .solution
        .as_ref()
        .expect("solved")
        .ionic_strength;
    assert!(
        (strength - 0.3 / (water * 0.018015)).abs() < 0.02,
        "{strength}"
    );
}

/// What was measured out in a cylinder is what stands in the beaker, whatever
/// share of it is dissolved.
#[test]
fn a_measured_volume_of_a_strong_solution_is_that_volume() {
    for (add, ml) in [
        ("add v1 HCl 10mL 37%", 10.0),
        ("add v1 NaOH 100mL 10M", 100.0),
    ] {
        let (bench, _) = run(add);
        let stands = bench.vessels[0].liquid_volume().0 * 1000.0;
        assert!((stands / ml - 1.0).abs() < 0.015, "{add}: {stands} mL");
    }
    // 125 g of 40 % potash, 1.417 g/mL at 15 C, warmed by its own dissolving.
    let (bench, _) = run("add v1 water 75g\nadd v1 K2CO3 50g");
    let stands = bench.vessels[0].liquid_volume().0 * 1000.0;
    assert!((88.0..90.5).contains(&stands), "{stands} mL");
}

/// Sugar cools its water as it dissolves, and stops where the cooler syrup is
/// full (National Bureau of Standards Circular C440: 1.97 g to a gram of water
/// at 15 °C, 2.04 at 20).
#[test]
fn sugar_stops_where_its_own_chill_leaves_the_syrup_full() {
    let (bench, _) = run("add v1 water 9.97g @ 20C\nadd v1 table_sugar 30g @ 20C");
    let cold = celsius(&bench);
    assert!((14.5..18.0).contains(&cold), "{cold}");
    let holds = kerotakis_core::solubility::molecule_g_per_100_g("sucrose", cold + 273.15);
    let grams = moles(&bench, "sucrose", Phase::Aqueous) * 342.2965;
    let expected = holds.unwrap() * 0.0997;
    assert!((grams / expected - 1.0).abs() < 5e-3, "{grams} {expected}");
}

/// Nickel nitrate and water hold no base, so nothing can make a hydroxide of
/// more than a trace of it. A strong solution of a metal salt is sour, about
/// pH 3 to 5, by the little water its ions split. The activity equation used
/// to run away at this strength and gave pH 0.9 and solid nickel hydroxide.
#[test]
fn a_strong_metal_salt_alone_drops_no_hydroxide() {
    for (salt, hydroxide) in [
        ("Ni(NO3)2·6H2O 300g", "Ni(OH)2"),
        ("ZnCl2 300g", "Zn(OH)2"),
        ("CuCl2 60g", "atacamite"),
    ] {
        let mut stack = stack();
        let mut bench = Bench::new();
        go_on(
            &mut bench,
            &mut stack,
            &format!("add v1 water 100g\nadd v1 {salt}"),
        );
        assert_eq!(moles(&bench, hydroxide, Phase::Solid), 0.0, "{salt}");
        let ph = bench.vessels[0].solution.as_ref().expect("solved").ph;
        assert!((2.5..6.0).contains(&ph), "{salt}: pH {ph}");
        // With lye there is a base, and it does come out.
        go_on(&mut bench, &mut stack, "add v1 NaOH 4g");
        let solid: f64 = bench.vessels[0]
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum();
        assert!(solid > 0.01, "{salt} with lye: {solid} mol of solid");
    }
}

/// Salts the databases know as a mineral went into the solution unannounced.
#[test]
fn every_salt_with_a_measured_curve_says_that_it_dissolves() {
    use kerotakis_core::*;
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        kerotakis_phreeqc::PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut silent = Vec::new();
    for solid in solubility::rows()
        .iter()
        .flat_map(|row| [&row.dissolves, &row.crystal])
        .collect::<std::collections::BTreeSet<_>>()
    {
        // Thiocyanate is stocked as an aqueous reagent.
        if species::lookup_key(solid).is_none_or(|data| data.standard_phase != Phase::Solid) {
            continue;
        }
        let mut bench = Bench::new();
        let mut told = 0.0;
        for line in [
            "add v1 water 500mL".to_string(),
            format!("add v1 {solid} 0.001mol"),
        ] {
            let op = script::parse_op(&line).unwrap().unwrap();
            let events = bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
            for event in &events {
                if let Event::Dissolved { species, moles, .. } = event {
                    if species.0 == *solid {
                        told += moles.0;
                    }
                }
                // Metabisulfite tells what water makes of it.
                if matches!(event, Event::ReactionOccurred { .. }) {
                    told = 0.001;
                }
            }
        }
        if (told - 0.001).abs() > 1e-6 {
            silent.push(format!("{solid}: {told}"));
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

/// Two thirds more calcium chloride than water has room for in the equations:
/// it heats its water to boiling, and nothing but steam leaves. It used to end
/// in a failed solver, then to cool by 17 K a step late, and where it was
/// heated to give off hydrogen chloride by a pH the engine itself refuses.
#[test]
fn much_calcium_chloride_heats_its_water_to_boiling() {
    let (mut stack, mut bench) = (stack(), Bench::new());
    go_on(
        &mut bench,
        &mut stack,
        "add v1 water 100g\nadd v1 CaCl2 132g\nwait 1min\nheat v1 20kJ\nwait 1min",
    );
    let there = bench.vessels[0].temperature.to_celsius();
    assert!((130.0..155.0).contains(&there), "{there}");
    let salt = 132.0 / 110.98;
    for (ion, count) in [("Ca+2", 1.0), ("Cl-", 2.0)] {
        let kept = moles(&bench, ion, Phase::Aqueous);
        assert!((kept - count * salt).abs() < 1e-3, "{ion}: {kept}");
    }
    assert!(moles(&bench, "water", Phase::Liquid) < 5.0);
}

/// Whatever cools a solution, it lets go of what it can no longer hold: left
/// standing as much as cooled by hand. Seven salts did so only by hand.
#[test]
fn a_hot_saturated_solution_sets_crystals_as_it_stands() {
    // Moles per kilogram of water at 25 C, by the curve of each.
    for (key, grams, holds) in [
        ("KNO3", 60.0, 3.75),
        ("NaNO3", 140.0, 10.7),
        ("KBr", 95.0, 5.69),
        ("Pb(NO3)2", 100.0, 1.77),
    ] {
        let (bench, said) = run(&format!(
            "add v1 water 100mL @ 90C
            add v1 {key} {grams}g
            heat v1 25kJ
            wait 5h
            wait 10h"
        ));
        let water = moles(&bench, "water", Phase::Liquid) * 0.018015;
        let solid = moles(&bench, key, Phase::Solid);
        let dissolved = grams / species::lookup_key(key).unwrap().molar_mass - solid;
        let strength = dissolved / water;
        assert!((celsius(&bench) - 25.0).abs() < 1.0, "{key}");
        assert!(
            (strength - holds).abs() < 0.05 * holds,
            "{key}: {strength} mol/kg, not {holds}"
        );
        assert!(said
            .iter()
            .any(|e| matches!(e, Event::Precipitated { species, .. } if species.0 == key)));
    }
}

/// Acid added to a strong alkaline solution never raises its pH, whichever
/// acid it is. On a dataset for dilute water, which was the only one to know
/// citrate, 0.01 mol of it took this potash from pH 12.6 to 14.5 and cooled it
/// by 37 K.
#[test]
fn no_acid_raises_the_ph_of_strong_potash() {
    for acid in ["HCl", "citric_acid", "CH3COOH", "HNO3", "H3PO4"] {
        let (mut last, mut warmth) = (f64::INFINITY, 0.0);
        for tenths in [0, 1, 3, 10, 20] {
            let n = f64::from(tenths) / 100.0;
            let mut script = "add v1 water 100mL\nadd v1 K2CO3 0.5mol\n".to_string();
            if tenths > 0 {
                script += &format!("add v1 {acid} {n}mol\n");
            }
            let (bench, _) = run(&script);
            let ph = bench.vessels[0].solution.as_ref().expect("a solution").ph;
            assert!(ph < last, "{acid} {n} mol: pH {ph} after {last}");
            assert!(
                celsius(&bench) > warmth - 12.0,
                "{acid} {n} mol: {} C after {warmth}",
                celsius(&bench)
            );
            (last, warmth) = (ph, celsius(&bench));
        }
    }
}

/// Isopiestic measurements from the NIST ThermoML archive (DOI in each row).
/// The coefficients come from the rows with one salt alone, and with the acid
/// beside sodium chloride, nitrate and sulfate; the 106 mixtures of acid and
/// sodium citrate were fitted by nothing.
#[cfg(feature = "engine")]
#[test]
fn citric_acid_beside_salts_matches_measured_water_activities() {
    let table = include_str!("../../../data/thermo/citrate-water-activity.csv");
    let mut engine =
        kerotakis_phreeqc::Phreeqc::with_database(kerotakis_phreeqc::databases::pitzer())
            .expect("the brine dataset");
    engine
        .run("SELECTED_OUTPUT\n -reset false\nUSER_PUNCH\n -headings aw\n 10 PUNCH ACT(\"H2O\")\nEND\n")
        .expect("output");
    let mut worst = std::collections::BTreeMap::new();
    for line in table.lines().skip(1) {
        let cell: Vec<&str> = line.split(',').collect();
        let number = |i: usize| cell[i].parse::<f64>().unwrap();
        let (m, acid, measured) = (number(1), number(2), number(3));
        let (cation, atoms, anion, protons) = match cell[0] {
            "K3Citrate" => ("K", 3.0, "Citrate", 0.0),
            "Na3Citrate" => ("Na", 3.0, "Citrate", 0.0),
            "Na2HCitrate" => ("Na", 2.0, "Citrate", 1.0),
            "NaH2Citrate" => ("Na", 1.0, "Citrate", 2.0),
            "NaCl" => ("Na", 1.0, "Cl", 0.0),
            "NaNO3" => ("Na", 1.0, "N(5)", 0.0),
            "Na2SO4" => ("Na", 2.0, "S(6)", 0.0),
            other => panic!("{other}"),
        };
        let citrate = if anion == "Citrate" { m + acid } else { acid };
        let other = if anion == "Citrate" {
            String::new()
        } else {
            format!(" {anion} {m}\n")
        };
        let guess = if protons + acid > 0.0 { 4 } else { 8 };
        engine
            .run(&format!(
                "SOLUTION 1\n units mol/kgw\n pH {guess} charge\n {cation} {}\n{other} Citrate {citrate}\nEND\n",
                atoms * m
            ))
            .unwrap_or_else(|e| panic!("{line}: {e}"));
        let off = (engine.last_value("aw").expect("aw") - measured).abs();
        let group = (cell[0], acid > 0.0);
        let entry = worst.entry(group).or_insert((0.0_f64, 0.0, 0_u32));
        entry.0 = entry.0.max(off);
        entry.1 += off;
        entry.2 += 1;
    }
    for ((salt, mixed), (max, sum, n)) in &worst {
        let mean = sum / f64::from(*n);
        eprintln!("{salt} beside acid: {mixed}, {n} rows, mean {mean:.4}, most {max:.4}");
        assert!(mean < 0.005 && *max < 0.02, "{salt} {mixed}: {mean} {max}");
    }
}

/// All of the acid is used up here, so only a little gas leaves; whether it
/// does cannot hang on which side of 1 mol/kg the ions add up to.
#[test]
fn spent_acid_gives_off_a_little_gas_at_any_strength() {
    for acid in ["CH3COOH", "HCl", "HNO3"] {
        for n in [0.02, 0.05, 0.08, 0.15] {
            let (_, said) = run(&format!(
                "add v1 water 100mL\nadd v1 {acid} {n}mol\nadd v1 Na2CO3 {n}mol"
            ));
            let gas: f64 = said
                .iter()
                .filter_map(|e| match e {
                    Event::GasEvolved { species, moles, .. } if species.0 == "CO2" => Some(moles.0),
                    _ => None,
                })
                .sum();
            assert!(gas > 1e-4 && gas < 0.1 * n, "{acid} {n}: {gas} mol");
        }
    }
}

/// The salts of strong acids are no acids: a pinch of one leaves strong potash
/// as alkaline as it was. Iodide took it from pH 12.6 to 11.5.
#[test]
fn a_neutral_salt_leaves_the_ph_of_strong_potash() {
    let ph = |salt: &str| {
        let (bench, _) = run(&format!("add v1 water 100mL\nadd v1 K2CO3 0.5mol\n{salt}"));
        bench.vessels[0].solution.as_ref().expect("a solution").ph
    };
    let alone = ph("");
    for salt in ["KCl", "KNO3", "KI", "KSCN", "KClO3", "NaOAc"] {
        let with = ph(&format!("add v1 {salt} 0.002mol"));
        assert!((with - alone).abs() < 0.05, "{salt}: {with} after {alone}");
    }
}

/// Two millimoles cannot cool a strong solution by forty degrees. The little
/// acid sent strong potash to the Davies equation, which turned three quarters
/// of the carbonate into bicarbonate and charged the heat of that.
#[test]
fn a_pinch_of_an_acid_or_its_salt_does_not_cool_strong_potash() {
    let state = |pinch: &str| {
        let (bench, _) = run(&format!("add v1 water 100mL\nadd v1 K2CO3 0.5mol\n{pinch}"));
        let vessel = &bench.vessels[0];
        let solution = vessel.solution.as_ref().expect("a solution");
        (solution.ph, vessel.temperature.0)
    };
    let (ph, t) = state("");
    for pinch in [
        "Na2SO3",
        "Na2S2O3",
        "NaOCl",
        "KIO3",
        "lactic_acid",
        "malic_acid",
        "tartaric_acid",
        "H2C2O4",
        "ascorbic_acid",
    ] {
        let (with, warm) = state(&format!("add v1 {pinch} 0.002mol"));
        assert!((warm - t).abs() < 1.5, "{pinch}: {warm} K after {t} K");
        assert!(
            with < ph + 0.05 && with > ph - 0.7,
            "{pinch}: {with} after {ph}"
        );
    }
}

/// A closed brine with soda holds carbon dioxide beside the other gas.
#[test]
fn a_closed_brine_holds_carbon_dioxide_beside_another_acid_gas() {
    for (salt, acid, gas) in [("Na2SO3", "HCl", "SO2"), ("NaCl", "HBr", "CO2")] {
        let (bench, said) = run(&format!(
            "add v1 water 100mL\nadd v1 NaCl 0.4mol\nadd v1 {salt} 0.004mol\nadd v1 NaHCO3 0.002mol\nseal v1 200mL\nadd v1 {acid} 0.012mol"
        ));
        assert!(
            !said.iter().any(|e| matches!(e, Event::SolverFailed { .. })),
            "{said:?}"
        );
        let above = |key: &str| -> f64 {
            bench.vessels[0]
                .contents
                .iter()
                .filter(|p| p.species.0 == key && p.phase == Phase::Gas)
                .map(|p| p.moles.0)
                .sum()
        };
        assert!(
            above("CO2") > 1e-4 && above(gas) > 1e-5,
            "{gas}: {}",
            above(gas)
        );
    }
}
