use super::*;

fn budget(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

/// Every element that goes in comes out. This is not a quality metric
/// to be tuned — it is the one law the minimiser is not permitted to
/// break, and it broke silently for as long as convergence was tested
/// on the size of the Newton step instead of on the residual: heating
/// chalk produced 0.20 mol of CO2 from 0.10 mol of carbonate.
fn assert_conserved(eq: &Equilibrium, budget: &BTreeMap<String, f64>, what: &str) {
    let db = crate::db();
    for (el, target) in budget {
        let have: f64 = eq
            .composition
            .iter()
            .filter_map(|(name, m)| {
                let s = db.get(name)?;
                Some(s.composition.get(el).copied().unwrap_or(0.0) * m)
            })
            .sum();
        let drift = (have - target).abs() / target.max(1e-12);
        assert!(
            drift < 1e-6,
            "{what}: {el} went in at {target:.6} mol and came out at {have:.6} mol \
                 ({:.2}% drift)",
            drift * 100.0
        );
    }
}

/// Every name must resolve. Filtering silently is how a test pool
/// loses the very phase it was written to exercise — `CaO(a)` is not a
/// species in the NASA set, and a pool that quietly dropped it made
/// chalk look thermally stable at 1500 K.
fn pool_of(names: &[&str]) -> Vec<&'static crate::nasa9::Species> {
    names
        .iter()
        .map(|n| {
            crate::db()
                .get(n)
                .unwrap_or_else(|| panic!("{n} is not in the NASA data"))
        })
        .collect()
}

/// A vessel of chalk standing open, as `thermal.rs` actually charges
/// the solver: the atmosphere is always part of the problem.
fn chalk_in_air() -> (BTreeMap<String, f64>, Vec<&'static crate::nasa9::Species>) {
    let b = budget(&[
        ("Ca", 0.0999),
        ("C", 0.0999),
        ("O", 0.2997 + 0.336),
        ("N", 1.248),
    ]);
    let pool = pool_of(&[
        "CO2",
        "CO",
        "O2",
        "N2",
        "NO",
        "CaO(cr)",
        "CaCO3(cr)",
        "Ca(a)",
        "C(gr)",
    ]);
    (b, pool)
}

/// The atmosphere `chalk_in_air` puts in that budget, by name.
fn admitted_air() -> BTreeMap<String, f64> {
    budget(&[("N2", 0.624), ("O2", 0.168)])
}

/// Enthalpy of a composition at `t`, less whatever of it is still the
/// room's own air: what the VESSEL is holding, in J.
fn own_enthalpy(eq: &Equilibrium, t: f64) -> f64 {
    let db = crate::db();
    let air = admitted_air();
    eq.composition
        .iter()
        .filter_map(|(name, moles)| {
            let s = db.get(name)?;
            let mine = moles - air.get(name).copied().unwrap_or(0.0).min(*moles);
            Some(s.h(t)? * mine)
        })
        .sum()
}

#[test]
fn hp_resolves_a_phase_enthalpy_gap_by_the_lever_rule() {
    // Deliberately synthetic, disjoint phase domains with a 10 kJ/mol
    // latent jump at 1000 K. A TP solve can return either pure phase,
    // but not the phase fraction this HP target needs. That used to be
    // refused; it is now the coexistence state at the transition: half
    // a mole melted, at 1000 K, energy closed, every atom kept.
    let mut solid = crate::db().get("Zn(cr)").unwrap().clone();
    let mut liquid = crate::db().get("Zn(L)").unwrap().clone();
    solid.intervals = vec![crate::nasa9::Interval {
        t_min: 250.0,
        t_max: 1000.0,
        coeffs: [0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    }];
    liquid.intervals = vec![crate::nasa9::Interval {
        t_min: 1000.0,
        t_max: 6000.0,
        coeffs: [0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 10000.0 / R, 10.0 / R],
    }];
    let nitrogen = crate::db().get("N2").unwrap();
    let pool = [&solid, &liquid, nitrogen];
    let b = budget(&[("Zn", 1.0), ("N", 2.0)]);
    let low = equilibrate_tp(&b, &pool, 999.0, 1.0).unwrap();
    let high = equilibrate_tp(&b, &pool, 1001.0, 1.0).unwrap();
    assert_conserved(&low, &b, "synthetic solid");
    assert_conserved(&high, &b, "synthetic liquid");
    assert!(low.moles_of("Zn(cr)") > 0.99);
    assert!(high.moles_of("Zn(L)") > 0.99);
    assert!(high.enthalpy - low.enthalpy > 10000.0);
    let target = solid.h(1000.0).unwrap() + nitrogen.h(1000.0).unwrap() + 5000.0;
    let melt = equilibrate_hp(&b, &pool, target, 1.0).expect("a partial melt");
    assert_conserved(&melt, &b, "partial melt");
    assert!(
        (melt.temperature - 1000.0).abs() < 1e-3,
        "{}",
        melt.temperature
    );
    assert!((melt.enthalpy - target).abs() <= 1.0 + target.abs() * 1e-8);
    assert!(
        (melt.moles_of("Zn(L)") - 0.5).abs() < 1e-3,
        "half melted: {:?}",
        melt.composition
    );
    assert!((melt.moles_of("Zn(cr)") + melt.moles_of("Zn(L)") - 1.0).abs() < 1e-9);
    // Nearby continuous targets still close the original energy bound.
    let target = low.enthalpy;
    let solved = equilibrate_hp(&b, &pool, target, 1.0).unwrap();
    assert!((solved.enthalpy - target).abs() <= 1.0 + target.abs() * 1e-8);
}

#[test]
fn hp_cannot_return_a_floor_or_ceiling_with_unpaid_energy() {
    let nitrogen = crate::db().get("N2").unwrap();
    let pool = [nitrogen];
    let b = budget(&[("N", 2.0)]);
    for target in [
        nitrogen.h(250.0).unwrap() - 100.0,
        nitrogen.h(6000.0).unwrap() + 100.0,
    ] {
        assert!(matches!(
            equilibrate_hp(&b, &pool, target, 1.0),
            Err(CeaError::NotConverged(_))
        ));
    }
}

#[test]
fn the_room_a_vessel_stands_in_may_be_warmed_and_may_never_pay() {
    // 0.1 mol of chalk at burner temperature, charged the way
    // `thermal.rs` charges it: with eight times its own moles of air in
    // the budget, because the gas phase needs to exist.
    //
    // That air is 0.792 mol of N2 and O2 at 1773 K. Let it into the
    // energy balance and it is a 26 J/K flywheel against the chalk's
    // own 10 — so a calcination that costs 17.9 kJ barely moves the
    // thermometer, and most of the bill is paid by room air cooling
    // down. It cannot be: room air is at 298 K, and a crucible standing
    // in it is not a bomb calorimeter.
    let (b, pool) = chalk_in_air();
    let t = 1773.15;
    let db = crate::db();
    let chalk = 0.0999 * db.get("CaCO3(cr)").unwrap().h(t).unwrap();
    let air: f64 = admitted_air()
        .iter()
        .map(|(name, moles)| db.get(name).unwrap().h(t).unwrap() * moles)
        .sum();

    let as_inventory = equilibrate_hp(&b, &pool, chalk + air, 1.0).expect("closed answer");
    let atmosphere = OpenAtmosphere {
        admitted: admitted_air(),
        inlet_k: t,
        wall_j_per_k: 0.0,
    };
    let as_a_room =
        equilibrate_hp_open(&b, &pool, chalk + air, 1.0, Some(&atmosphere)).expect("open answer");

    assert!(
            as_a_room.temperature < as_inventory.temperature - 100.0,
            "treating the room as a thermal store holds the crucible up at {:.0} K              where its own enthalpy only reaches {:.0} K",
            as_inventory.temperature,
            as_a_room.temperature
        );
    assert_conserved(&as_a_room, &b, "chalk in a room");

    // And the open answer BALANCES on the vessel alone: what the chalk
    // was worth at 1773 K is what the crucible's own matter is worth
    // where the solve lands, to a few joules out of 17 900.
    let before = chalk;
    let after = own_enthalpy(&as_a_room, as_a_room.temperature);
    assert!(
            (after - before).abs() < 100.0,
            "the vessel's own energy balance must close: {before:.1} J of chalk went in              and {after:.1} J came out, a gap of {:.1} J against a 17 880 J calcination",
            after - before
        );
    // The same balance on the old answer is the size of the defect.
    let inventory_after = own_enthalpy(&as_inventory, as_inventory.temperature);
    assert!(
            inventory_after - before > 5_000.0,
            "the closed reading should be the one that invents energy, but it is out              by only {:.1} J",
            inventory_after - before
        );
}

#[test]
fn declaring_the_room_does_not_move_a_flame() {
    // The rule is one-sided on purpose. A flame really does entrain the
    // room and really does heat it, and the nitrogen it drags through
    // the front is the diluent that keeps the adiabatic temperature
    // finite — so every solve that ends HOTTER than it started is the
    // number it was before this existed.
    let species = pool_of(&[
        "CH4", "O2", "N2", "CO2", "H2O", "CO", "H2", "OH", "O", "H", "NO",
    ]);
    let reactants = [("CH4", 1.0), ("O2", 2.0), ("N2", 7.52)];
    let h_cold: f64 = reactants
        .iter()
        .map(|(n, m)| crate::db().get(n).unwrap().h(298.15).unwrap() * m)
        .sum();
    let b = budget(&[("C", 1.0), ("H", 4.0), ("O", 4.0), ("N", 15.04)]);

    let plain = equilibrate_hp(&b, &species, h_cold, 1.0).expect("flame");
    let atmosphere = OpenAtmosphere {
        admitted: budget(&[("N2", 7.52), ("O2", 2.0)]),
        inlet_k: 298.15,
        wall_j_per_k: 0.0,
    };
    let open =
        equilibrate_hp_open(&b, &species, h_cold, 1.0, Some(&atmosphere)).expect("flame in a room");
    assert!(
        (plain.temperature - open.temperature).abs() < 1e-9,
        "an exothermic solve may not move: {:.1} K became {:.1} K",
        plain.temperature,
        open.temperature
    );
}

#[test]
fn calcining_chalk_conserves_every_element() {
    // The case that exposed the bug: 0.1 mol of chalk heated in air
    // used to yield 0.20 mol of CO2 and 0.11 mol of quicklime.
    let (b, pool) = chalk_in_air();
    for t in [800.0, 1100.0, 1400.0, 2000.0] {
        let eq = equilibrate_tp(&b, &pool, t, 1.0).expect("a solution");
        assert_conserved(&eq, &b, &format!("calcite at {t} K"));
    }
}

#[test]
fn chalk_decomposes_when_it_is_hot_enough_and_not_before() {
    // The decomposition temperature is a computed result, so the two
    // sides of it are worth pinning: at 800 K the carbonate stands,
    // near 1200 K it does not.
    let (b, pool) = chalk_in_air();
    let cold = equilibrate_tp(&b, &pool, 800.0, 1.0).expect("a solution");
    let hot = equilibrate_tp(&b, &pool, 1500.0, 1.0).expect("a solution");
    assert!(
        cold.moles_of("CaCO3(cr)") > 0.09,
        "chalk survives 800 K: {:?}",
        cold.composition
    );
    assert!(
        hot.moles_of("CaO(cr)") > 0.09,
        "chalk calcines by 1500 K: {:?}",
        hot.composition
    );
}

#[test]
fn a_crucible_half_way_through_a_calcination_still_solves() {
    // What one pass of a burner leaves: 0.052 mol of chalk beside
    // 0.048 mol of lime, standing in the same air. Calcium has no
    // gaseous carrier at all, so it has to be shared between two
    // solids — and the initial basis seeds exactly one of them, with
    // the whole calcium budget, which no amount of carbonate can hold
    // when there is only half as much carbon. Every temperature failed
    // with a singular matrix until the phase rescue existed.
    let b = budget(&[("C", 0.052207), ("Ca", 0.1), ("N", 1.248), ("O", 0.540414)]);
    let pool = pool_of(&["C(gr)", "CO", "CO2", "CaCO3(cr)", "CaO(cr)", "N2", "O2"]);
    let mut refused = Vec::new();
    for t in [400.0, 700.0, 1000.0, 1500.0] {
        match equilibrate_tp(&b, &pool, t, 1.0) {
            Ok(eq) => assert_conserved(&eq, &b, &format!("half-calcined chalk at {t} K")),
            Err(e) => refused.push(format!("{t} K: {e}")),
        }
    }
    assert!(
        refused.is_empty(),
        "a crucible half way through a calcination must still solve: {refused:?}"
    );
    // And the answer is chemistry, not merely arithmetic that closed:
    // cold, the carbon stays locked up as carbonate and the spare
    // calcium is lime; hot, nothing is left but lime and gas.
    let cold = equilibrate_tp(&b, &pool, 400.0, 1.0).expect("cold");
    assert!(
        (cold.moles_of("CaCO3(cr)") - 0.052207).abs() < 1e-4
            && (cold.moles_of("CaO(cr)") - 0.047793).abs() < 1e-4,
        "at 400 K both solids stand: {:?}",
        cold.composition
    );
    let hot = equilibrate_tp(&b, &pool, 1500.0, 1.0).expect("hot");
    assert!(
        hot.moles_of("CaCO3(cr)") < 1e-6 && (hot.moles_of("CaO(cr)") - 0.1).abs() < 1e-4,
        "at 1500 K the rest gives way too: {:?}",
        hot.composition
    );
}

#[test]
fn a_degenerate_problem_is_refused_rather_than_guessed() {
    // Chalk alone, no atmosphere: one condensed phase holds every
    // element and the gas phase collapses, so the element-balance rows
    // become linearly dependent and the multipliers are
    // underdetermined. The composition is obvious to a chemist and
    // unavailable to this formulation; the solver must say so rather
    // than return whichever answer the arithmetic fell into.
    let b = budget(&[("Ca", 0.0999), ("C", 0.0999), ("O", 0.2997)]);
    let pool = pool_of(&["CO2", "CO", "O2", "CaO(cr)", "CaCO3(cr)", "Ca(a)", "C(gr)"]);
    match equilibrate_tp(&b, &pool, 800.0, 1.0) {
        Err(CeaError::NotConverged(_)) => {}
        Err(other) => panic!("expected a non-convergence, got {other}"),
        Ok(eq) => {
            // If it ever does solve, it must at least conserve.
            assert_conserved(&eq, &b, "degenerate chalk");
        }
    }
}

#[test]
fn burning_magnesium_conserves_every_element() {
    let b = budget(&[("Mg", 0.0494), ("O", 0.4), ("N", 1.5)]);
    let pool = pool_of(&["MgO(cr)", "Mg(cr)", "O2", "N2", "MgO", "Mg"]);
    assert!(!pool.is_empty());
    let eq = equilibrate_tp(&b, &pool, 2450.0, 1.0).expect("a solution");
    assert_conserved(&eq, &b, "magnesium in air");
}

#[test]
fn oxygen_does_not_leave_solid_carbon_behind() {
    // Graphite condensing out of an oxidising atmosphere was the visible
    // symptom of admitting phases on Lagrange multipliers taken from an
    // unconverged system.
    let b = budget(&[("C", 0.1), ("O", 1.0)]);
    let pool = pool_of(&["CO2", "CO", "O2", "C(gr)"]);
    let eq = equilibrate_tp(&b, &pool, 1500.0, 1.0).expect("a solution");
    assert_conserved(&eq, &b, "carbon in excess oxygen");
    assert!(
        eq.moles_of("C(gr)") < 1e-9,
        "carbon cannot stay solid in excess oxygen: {:?}",
        eq.composition
    );
}

#[test]
fn the_adiabatic_solve_conserves_too() {
    let (b, pool) = chalk_in_air();
    let warm = equilibrate_tp(&b, &pool, 1000.0, 1.0).expect("a reference");
    let eq = equilibrate_hp(&b, &pool, warm.enthalpy, 1.0).expect("a solution");
    assert_conserved(&eq, &b, "adiabatic calcite");
}

/// The lever rule only ever resolves a bracket that has collapsed onto
/// a single temperature; two states far apart are an unconverged
/// search, and mixing them would invent a state that is neither.
#[test]
fn the_lever_rule_refuses_states_at_different_temperatures() {
    let (b, pool) = chalk_in_air();
    let cold = equilibrate_tp(&b, &pool, 900.0, 1.0).expect("cold");
    let hot = equilibrate_tp(&b, &pool, 1400.0, 1.0).expect("hot");
    let target = 0.5 * (cold.enthalpy + hot.enthalpy);
    assert!(lever_rule(&cold, &hot, target, None, 1.0).is_none());
    // Same temperature, but a target outside both: also refused.
    assert!(lever_rule(&cold, &cold, cold.enthalpy + 1e6, None, 1.0).is_none());
}

/// Of two condensed records of one composition, only the stable one
/// takes part: a pure phase above its own melting point is never in the
/// answer beside the liquid, and both columns would be degenerate.
#[test]
fn only_the_stable_polymorph_enters_the_pool() {
    let b = budget(&[("Fe", 0.01), ("O", 1e-6)]);
    let pool = pool_of(&["Fe(a)", "Fe(c)", "Fe(d)", "Fe(L)", "Fe", "O2", "FeO"]);
    let eq = equilibrate_tp(&b, &pool, 2000.0, 1.0).expect("molten iron");
    assert_conserved(&eq, &b, "molten iron");
    assert!(eq.moles_of("Fe(L)") > 0.009, "{:?}", eq.composition);
}
