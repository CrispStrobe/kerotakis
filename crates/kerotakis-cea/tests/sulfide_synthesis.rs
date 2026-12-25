//! D6 (2026-12-01 sweep): a metal and sulfur heated together in a crucible
//! make the metal sulfide, one row per metal in
//! `kerotakis_core::sulfide_synthesis`, ahead of the open-air route that
//! burnt the pair to Fe3O4 and SO2 at 2790 K.

use kerotakis_cea::ThermalEquilibrator;
use kerotakis_core::sulfide_synthesis::{self, holds_synthesis_charge};
use kerotakis_core::*;

const V: VesselId = VesselId(0);

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(CuratedEquilibrator),
        Box::new(ThermalEquilibrator),
        Box::new(HonestyEquilibrator),
    ])
}

fn step(bench: &mut Bench, stack: &mut SolverStack, op: Operator) -> Vec<Event> {
    bench.step_with(op, stack, &PermissiveScreen).expect("step")
}

fn add(bench: &mut Bench, stack: &mut SolverStack, key: &str, moles: f64) {
    step(
        bench,
        stack,
        Operator::Add {
            vessel: V,
            species: SpeciesId::new(key),
            moles: Moles(moles),
            at: None,
        },
    );
}

fn heat(bench: &mut Bench, stack: &mut SolverStack, kj: f64) -> Vec<Event> {
    step(
        bench,
        stack,
        Operator::Heat {
            vessel: V,
            energy: Joules(kj * 1000.0),
            source: None,
        },
    )
}

fn moles(bench: &Bench, key: &str) -> f64 {
    bench.vessel(V).unwrap().moles_of(&SpeciesId::new(key)).0
}

fn gas_out(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

/// Mass of every solid and liquid portion, grams.
fn condensed_mass(bench: &Bench) -> f64 {
    bench
        .vessel(V)
        .unwrap()
        .contents
        .iter()
        .filter(|p| matches!(p.phase, species::Phase::Solid | species::Phase::Liquid))
        .map(|p| {
            p.moles.0
                * species::lookup(&p.species)
                    .map(|d| d.molar_mass)
                    .unwrap_or(0.0)
        })
        .sum()
}

fn heated_pair(metal: &str, n: f64) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut stack = stack();
    add(&mut bench, &mut stack, metal, n);
    add(&mut bench, &mut stack, "S", n);
    let events = heat(&mut bench, &mut stack, 10.0);
    (bench, events)
}

#[test]
fn zinc_and_sulfur_lit_together_make_zinc_sulfide_and_no_sulfur_dioxide() {
    let (bench, events) = heated_pair("Zn", 0.01);
    let zns = moles(&bench, "ZnS");
    assert!((zns - 0.01).abs() < 1e-9, "ZnS {zns}: {events:?}");
    assert!(moles(&bench, "Zn") < 1e-9 && moles(&bench, "S") < 1e-9);
    assert!(moles(&bench, "ZnO") < 1e-12, "no zinc oxide from air");
    assert_eq!(gas_out(&events, "SO2"), 0.0, "{events:?}");
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ReactionOccurred { equation, .. } if equation.contains("ZnS")
    )));
}

#[test]
fn iron_and_sulfur_lit_together_make_iron_sulfide_never_burnt_in_air() {
    let mut bench = Bench::new();
    let mut stack = stack();
    add(&mut bench, &mut stack, "Fe", 0.01);
    add(&mut bench, &mut stack, "S", 0.01);
    let mass_before = condensed_mass(&bench);
    let t_before = bench.vessel(V).unwrap().temperature.0;
    let events = heat(&mut bench, &mut stack, 10.0);
    // The 2026-12-01 failure: no Fe3O4 and no SO2 from this charge.
    assert!(moles(&bench, "Fe3O4") < 1e-12, "{events:?}");
    assert_eq!(gas_out(&events, "SO2"), 0.0, "{events:?}");
    let fes = moles(&bench, "FeS");
    assert!((fes - 0.01).abs() < 1e-9, "FeS {fes}: {events:?}");
    assert!(moles(&bench, "Fe") < 1e-9 && moles(&bench, "S") < 1e-9);
    // Atoms: every iron and every sulfur is now in the sulfide.
    assert!((fes * 1.0 - 0.01).abs() < 1e-9);
    // Mass: the condensed charge weighs what went in.
    let mass_after = condensed_mass(&bench);
    assert!(
        (mass_after - mass_before).abs() < 1e-6 * mass_before,
        "{mass_before} g -> {mass_after} g"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ReactionOccurred { equation, .. } if equation == "Fe + S →Δ FeS"
    )));
    // Heat: the formation enthalpy warms the charge beyond what the burner
    // alone did, from the temperature it lit at, and past what a burner can
    // reach.
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::TemperatureChanged { from, to, .. } if to.0 > from.0 && from.0 > 523.0
        )),
        "{events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::TemperatureChanged { to, .. } if to.0 > 1773.15
        )),
        "{events:?}"
    );
    assert!(bench.vessel(V).unwrap().temperature.0 > t_before);
}

#[test]
fn iron_and_sulfur_below_ignition_do_not_react() {
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Fe"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Solid);
    v.temperature = Kelvin(500.0);
    assert!(!sulfide_synthesis::fires(&v));
    let mut events = Vec::new();
    assert!(!sulfide_synthesis::apply(&mut v, &mut events));
    assert!(events.is_empty());
    assert!(v.moles_of(&SpeciesId::new("FeS")).0 == 0.0);
    assert!((v.moles_of(&SpeciesId::new("Fe")).0 - 0.01).abs() < 1e-15);
}

#[test]
fn iron_sulfide_releases_its_formation_enthalpy() {
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Fe"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Liquid);
    v.temperature = Kelvin(600.0);
    let mut events = Vec::new();
    assert!(sulfide_synthesis::apply(&mut v, &mut events));
    assert!(v.temperature.0 > 600.0, "exothermic: {}", v.temperature.0);
    assert!((v.moles_of(&SpeciesId::new("FeS")).0 - 0.01).abs() < 1e-12);
}

#[test]
fn copper_and_sulfur_make_copper_one_sulfide() {
    let mut bench = Bench::new();
    let mut stack = stack();
    add(&mut bench, &mut stack, "Cu", 0.02);
    add(&mut bench, &mut stack, "S", 0.01);
    let events = heat(&mut bench, &mut stack, 10.0);
    assert!((moles(&bench, "Cu2S") - 0.01).abs() < 1e-9, "{events:?}");
    assert!(moles(&bench, "Cu") < 1e-9 && moles(&bench, "S") < 1e-9);
    assert_eq!(gas_out(&events, "SO2"), 0.0, "{events:?}");
}

#[test]
fn magnesium_sulfide_is_refused_by_name_without_a_registry_row() {
    // MgS has no registry row: no sourced appearance for the bench product
    // and no Cp at 298.15 K were found. The pair is held, not burnt.
    assert!(species::lookup_key("MgS").is_none());
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Mg"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Liquid);
    v.temperature = Kelvin(900.0);
    let mut events = Vec::new();
    assert!(!sulfide_synthesis::apply(&mut v, &mut events));
    assert!((v.moles_of(&SpeciesId::new("Mg")).0 - 0.01).abs() < 1e-15);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::NotYetModeled { reason: Some(r), .. }
            if r.key == "not-modeled.sulfide-synthesis-product-missing"
    )));
    assert!(holds_synthesis_charge(&v));
}

#[test]
fn excess_metal_is_left_over_and_sulfur_is_the_limit() {
    let mut bench = Bench::new();
    let mut stack = stack();
    add(&mut bench, &mut stack, "Zn", 0.02);
    add(&mut bench, &mut stack, "S", 0.01);
    let events = heat(&mut bench, &mut stack, 10.0);
    assert!((moles(&bench, "ZnS") - 0.01).abs() < 1e-9, "{events:?}");
    assert_eq!(gas_out(&events, "SO2"), 0.0);
}

#[test]
fn iron_alone_still_oxidises_in_air() {
    let mut bench = Bench::new();
    let mut stack = stack();
    add(&mut bench, &mut stack, "Fe", 0.01);
    let events = heat(&mut bench, &mut stack, 10.0);
    let oxide = moles(&bench, "Fe3O4") + moles(&bench, "Fe2O3") + moles(&bench, "FeO");
    assert!(oxide > 1e-6, "{events:?}");
}

#[test]
fn a_cold_pair_does_not_react() {
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Zn"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Solid);
    v.temperature = Kelvin(600.0);
    assert!(!sulfide_synthesis::fires(&v));
    let mut events = Vec::new();
    assert!(!sulfide_synthesis::apply(&mut v, &mut events));
    assert!(events.is_empty());
    // Held from the open-air route all the same: below ignition it sits.
    assert!(holds_synthesis_charge(&v));
}

#[test]
fn a_lit_pair_releases_its_formation_enthalpy() {
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Zn"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Liquid);
    v.temperature = Kelvin(800.0);
    let mut events = Vec::new();
    assert!(sulfide_synthesis::apply(&mut v, &mut events));
    assert!(v.temperature.0 > 800.0, "exothermic: {}", v.temperature.0);
    assert!((v.moles_of(&SpeciesId::new("ZnS")).0 - 0.01).abs() < 1e-12);
}

#[test]
fn a_metal_without_a_row_and_a_wet_vessel_are_not_claimed() {
    let mut v = Vessel::new(V, "crucible");
    v.deposit(SpeciesId::new("Al"), Moles(0.01), species::Phase::Solid);
    v.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Solid);
    v.temperature = Kelvin(1500.0);
    assert!(sulfide_synthesis::row_of("Al").is_none());
    assert!(!sulfide_synthesis::fires(&v));
    assert!(!holds_synthesis_charge(&v));

    let mut wet = Vessel::new(V, "beaker");
    wet.deposit(SpeciesId::new("water"), Moles(1.0), species::Phase::Liquid);
    wet.deposit(SpeciesId::new("Zn"), Moles(0.01), species::Phase::Solid);
    wet.deposit(SpeciesId::new("S"), Moles(0.01), species::Phase::Solid);
    wet.temperature = Kelvin(900.0);
    assert!(!sulfide_synthesis::fires(&wet));
    assert!(!holds_synthesis_charge(&wet));
}
