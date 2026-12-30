//! T4 — generic phase, thermal, dissolution and solid-state routes.
//!
//! These pin the state-driven rules rather than any experiment script: the
//! same rule must read temperature, phases and the vessel's own inventory.

use kerotakis_core::species::{self, Phase};
use kerotakis_core::vessel::{SolutionInfo, UnresolvedMaterialPortion};
use kerotakis_core::{
    appearance, crystallisation, reducing_sugar, solve, species as species_mod, thermal_chemistry,
    Event, Kelvin, Moles, SpeciesId, Vessel, VesselId,
};

const TRACE: f64 = 1e-12;

fn vessel(label: &str) -> Vessel {
    Vessel::new(VesselId(0), label)
}

fn water(v: &mut Vessel, ml: f64) {
    v.deposit(SpeciesId::new("water"), Moles(ml / 18.015), Phase::Liquid);
}

fn solid(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn aq(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum()
}

fn run(v: &mut Vessel) -> Vec<Event> {
    let mut events = Vec::new();
    let _ = thermal_chemistry::apply(v, &mut events);
    events
}

fn reaction(events: &[Event], needle: &str) -> bool {
    events.iter().any(|e| match e {
        Event::ReactionOccurred { equation, .. } => equation.contains(needle),
        _ => false,
    })
}

#[test]
fn nh4cl_measured_solubility_and_cooling_crystallisation() {
    let nh4cl = species::lookup_key("NH4Cl").expect("NH4Cl");
    let cold = nh4cl.aqueous_solubility_at(298.15).expect("measured point");
    assert!((cold - 39.3).abs() < 1e-6, "{cold}");
    let hot = nh4cl.aqueous_solubility_at(353.15).expect("measured point");
    assert!((hot - 65.6).abs() < 1e-6, "{hot}");

    // A cold saturated charge keeps an undissolved sediment.
    let mut v = vessel("tube");
    water(&mut v, 5.0);
    v.deposit(SpeciesId::new("NH4Cl"), Moles(0.0561), Phase::Solid);
    let dissolves = |v: &Vessel| {
        solve::saturation_moves(v)
            .iter()
            .find_map(|m| match m {
                solve::SaturationMove::Dissolve(sp, n) if sp.0 == "NH4Cl" => Some(n.0),
                _ => None,
            })
            .expect("saturation move")
    };
    // 3 g in 5 mL water: its saturated share, with the rest remaining solid.
    v.thermal_mode = kerotakis_core::ThermalMode::Thermostatted(Kelvin(298.15));
    let dissolved = dissolves(&v);
    assert!(dissolved > 0.035 && dissolved < 0.042, "{dissolved}");
    assert!(0.0561 - dissolved > 0.012);
    // Out of the bath the salt chills its water, and less goes in: what is
    // left at the end is full, not a fifth over.
    v.thermal_mode = kerotakis_core::ThermalMode::Adiabatic;
    let chilled = dissolves(&v);
    assert!(chilled > 0.028 && chilled < 0.035, "{chilled}");

    // Cooled, the salt comes out by the brine database; that is tested with it
    // (`kno3_cooling`). Here: a solution with crystals in it is read as one.
    let mut end = vessel("tube");
    water(&mut end, 5.0);
    end.deposit(SpeciesId::new("NH4+"), Moles(0.0561), Phase::Aqueous);
    end.deposit(SpeciesId::new("Cl-"), Moles(0.0561), Phase::Aqueous);
    end.temperature = Kelvin(318.15);
    let curve = crystallisation::curve_for("NH4Cl").expect("NH4Cl curve");
    crystallisation::apply(&mut end, curve, 0.01);
    assert!(crystallisation::holds_solid(&end, "NH4Cl"));
    // Oxygen/hydrolysis traces from the aqueous solver must not make the
    // saturated NH4Cl solution refuse as non-binary.
    end.deposit(SpeciesId::new("NH3"), Moles(1.7e-6), Phase::Aqueous);
    end.deposit(SpeciesId::new("H+"), Moles(1.7e-6), Phase::Aqueous);
    assert!(matches!(
        crystallisation::binary_solution(&end),
        Some(Ok((c, _))) if c.salt == "NH4Cl"
    ));
}

#[test]
fn sucrose_caramelises_and_chars_and_plain_sugar_has_an_ignition_barrier() {
    let mut v = vessel("crucible");
    water(&mut v, 0.1);
    v.deposit(SpeciesId::new("sucrose"), Moles(0.00584), Phase::Solid);
    v.temperature = Kelvin(1464.0);
    let events = run(&mut v);
    assert!(v.thermal_state.sucrose_caramelized);
    assert!(v.thermal_state.sucrose_charred);
    assert!(solid(&v, "C") > 0.05, "{}", solid(&v, "C"));
    assert!(solid(&v, "sucrose") <= TRACE);
    assert!(reaction(&events, "caramel"));
    let look = appearance::observe(&v);
    assert!(look.words.contains("yellow mass"), "{}", look.words);
    assert!(look.words.contains("black porous carbon"), "{}", look.words);

    // Plain dry crystalline sugar does not catch from a match.
    let mut plain = vessel("crucible");
    plain.deposit(SpeciesId::new("sucrose"), Moles(0.00584), Phase::Solid);
    plain.ignition = true;
    plain.temperature = Kelvin(500.0);
    run(&mut plain);
    assert!(plain.thermal_state.sugar_ignition_barrier);
    assert!(solid(&plain, "sucrose") > 0.005);
    assert!(solid(&plain, "C") <= TRACE);
    let look = appearance::observe(&plain);
    assert!(look.words.contains("difficult or impossible to light"));

    // Alkaline carbonate flux makes sugar puff into black carbon snakes.
    let mut flux = vessel("crucible");
    flux.deposit(SpeciesId::new("sucrose"), Moles(0.00584), Phase::Solid);
    flux.deposit(SpeciesId::new("NaHCO3"), Moles(0.001), Phase::Solid);
    flux.ignition = true;
    flux.temperature = Kelvin(900.0);
    run(&mut flux);
    assert!(flux.thermal_state.sucrose_charred);
    assert!(solid(&flux, "sucrose") <= TRACE);
    assert!(solid(&flux, "C") > 0.05);
    let look = appearance::observe(&flux);
    assert!(look.words.contains("black carbon balls"), "{}", look.words);
}

#[test]
fn gypsum_dehydrates_by_stage_and_plaster_paste_sets_with_time() {
    let mut v = vessel("tube");
    v.deposit(SpeciesId::new("gypsum"), Moles(0.01), Phase::Solid);
    // Its own warmth above 100 °C pays for a little of the drying only.
    let mut unheated = v.clone();
    unheated.temperature = Kelvin(380.0);
    run(&mut unheated);
    let plaster = solid(&unheated, "bassanite");
    assert!(plaster > 0.0 && plaster < 0.002, "{plaster}");
    assert!((unheated.temperature.0 - 373.15).abs() < 1e-6);
    // In an oven the heat keeps coming.
    let oven = |k: f64| kerotakis_core::vessel::ThermalMode::Thermostatted(Kelvin(k));
    v.thermal_mode = oven(380.0);
    v.temperature = Kelvin(380.0);
    let events = run(&mut v);
    assert!(solid(&v, "bassanite") > 0.009);
    assert!(solid(&v, "gypsum") <= TRACE);
    assert!(reaction(&events, "CaSO₄·0.5H₂O"));
    v.thermal_mode = oven(460.0);
    v.temperature = Kelvin(460.0);
    let events = run(&mut v);
    assert!(solid(&v, "CaSO4") > 0.009);
    assert!(solid(&v, "bassanite") <= TRACE);
    assert!(reaction(&events, "CaSO₄ + 0.5 H₂O"));

    let mut paste = vessel("beaker");
    paste.deposit(SpeciesId::new("gypsum"), Moles(0.01), Phase::Solid);
    water(&mut paste, 0.4);
    let mut events = Vec::new();
    thermal_chemistry::advance_time(&mut paste, 5.0, &mut events);
    assert!(thermal_chemistry::gypsum_paste_thick(&paste));
    assert!(!thermal_chemistry::gypsum_paste_hardened(&paste));
    thermal_chemistry::advance_time(&mut paste, 11.0, &mut events);
    assert!(thermal_chemistry::gypsum_paste_hardened(&paste));
    assert!(appearance::observe(&paste)
        .words
        .contains("completely hard solid"));
}

#[test]
fn ammonium_chloride_open_sublimation_and_bisulfate_copper_fusion() {
    let mut v = vessel("tube");
    v.deposit(SpeciesId::new("NH4Cl"), Moles(0.01), Phase::Solid);
    v.temperature = Kelvin(500.0);
    // By itself it cools as the first of it leaves; kept hot, it all goes.
    run(&mut v);
    assert!((solid(&v, "NH4Cl") - 0.01).abs() < 1e-9);
    v.thermal_mode = kerotakis_core::vessel::ThermalMode::Thermostatted(Kelvin(500.0));
    let events = run(&mut v);
    assert!(solid(&v, "NH4Cl") <= TRACE);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GasEvolved { species, .. } if species.0 == "NH4Cl"
    )));

    let mut f = vessel("tube");
    f.deposit(SpeciesId::new("NaHSO4"), Moles(0.04), Phase::Solid);
    f.deposit(SpeciesId::new("Cu"), Moles(0.01), Phase::Solid);
    f.temperature = Kelvin(500.0);
    let events = run(&mut f);
    assert!(f.thermal_state.bisulfate_fusion);
    assert!(solid(&f, "CuSO4") > 0.009);
    assert!(solid(&f, "Na2SO4") > 0.018);
    assert!(solid(&f, "Cu") <= TRACE);
    assert!(reaction(&events, "NaHSO₄ + Cu"));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GasEvolved { species, .. } if species.0 == "SO2"
    )));
    let look = appearance::observe(&f);
    assert!(
        look.words.contains("gray to bluish-green"),
        "{}",
        look.words
    );
}

#[test]
fn neutral_permanganate_peroxide_bleaches_to_manganese_dioxide() {
    let mut v = vessel("tube");
    water(&mut v, 10.0);
    v.deposit(SpeciesId::new("KMnO4"), Moles(1e-4), Phase::Solid);
    v.deposit(SpeciesId::new("H2O2"), Moles(2e-4), Phase::Liquid);
    v.deposit(SpeciesId::new("Na2CO3"), Moles(1e-3), Phase::Solid);
    let events = run(&mut v);
    assert!(solid(&v, "MnO2") > 9e-5);
    assert!(aq(&v, "MnO4-") <= TRACE);
    assert!(reaction(&events, "2 MnO₄⁻ + 3 H₂O₂"));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GasEvolved { species, .. } if species.0 == "O2"
    )));

    // A laundry powder's declared peroxide-bleach role drives the same rule
    // without any experiment-id branch.
    let mut d = vessel("tube");
    water(&mut d, 5.0);
    d.deposit(SpeciesId::new("MnO4-"), Moles(2e-5), Phase::Aqueous);
    d.deposit(SpeciesId::new("Na2CO3"), Moles(8e-4), Phase::Solid);
    d.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "laundry_detergent".into(),
        recipe_id: "household/laundry-detergent-powder".into(),
        recipe_version: 1,
        basis: kerotakis_data::MaterialBasis::MassFraction,
        amount: 0.21,
        enzyme_hydrolysis: None,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
    });
    let events = run(&mut d);
    assert!(solid(&d, "MnO2") > 1.5e-5, "{}", solid(&d, "MnO2"));
    assert!(aq(&d, "MnO4-") <= TRACE);
    assert!(reaction(&events, "MnO₂"));
}

#[test]
fn neutral_permanganate_peroxide_reads_dissolved_sulfate_medium() {
    // After the salts have dissolved, the sodium-sulfate diluent exists as
    // ions rather than a molecular solid; the neutral/basic route must still
    // read that declared medium (a disposal jar).
    let mut v = vessel("beaker");
    water(&mut v, 5.0);
    v.deposit(SpeciesId::new("MnO4-"), Moles(3.16e-3), Phase::Aqueous);
    v.deposit(SpeciesId::new("K+"), Moles(3.16e-3), Phase::Aqueous);
    v.deposit(SpeciesId::new("SO4-2"), Moles(7.04e-3), Phase::Aqueous);
    v.deposit(SpeciesId::new("Na+"), Moles(0.0141), Phase::Aqueous);
    v.deposit(SpeciesId::new("H2O2"), Moles(5.5e-3), Phase::Liquid);
    let events = run(&mut v);
    assert!(solid(&v, "MnO2") > 3e-3);
    assert!(aq(&v, "MnO4-") <= TRACE);
    assert!(reaction(&events, "2 MnO₄⁻ + 3 H₂O₂"));

    // Pure water without the declared medium keeps the acid route available.
    let mut bare = vessel("beaker");
    water(&mut bare, 5.0);
    bare.deposit(SpeciesId::new("MnO4-"), Moles(1e-4), Phase::Aqueous);
    bare.deposit(SpeciesId::new("H2O2"), Moles(1e-4), Phase::Liquid);
    let events = run(&mut bare);
    assert!(aq(&bare, "MnO4-") > 9e-5);
    assert!(!reaction(&events, "2 MnO₄⁻ + 3 H₂O₂"));
}

#[test]
fn acid_sugar_inversion_and_starch_gelatinisation() {
    let mut sugar = vessel("tube");
    water(&mut sugar, 4.0);
    sugar.deposit(SpeciesId::new("sucrose"), Moles(0.005), Phase::Aqueous);
    sugar.deposit(SpeciesId::new("citric_acid"), Moles(0.001), Phase::Aqueous);
    // Characterise the hot citric-acid solution as mildly acidic before the
    // pre-aqueous thermal pass reads it.
    sugar.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: None,
        particle_molality: None,
        ph: 2.2,
        pe: None,
        redox: Vec::new(),
        ionic_strength: 0.01,
        species: Vec::new(),
        provenance: None,
    });
    sugar.temperature = Kelvin(373.0);
    let events = run(&mut sugar);
    assert!(aq(&sugar, "glucose") > 0.004);
    assert!(aq(&sugar, "fructose") > 0.004);
    assert!(aq(&sugar, "sucrose") <= TRACE);
    assert!(reaction(&events, "C₆H₁₂O₆ (glucose)"));

    let mut starch = vessel("tube");
    water(&mut starch, 10.0);
    starch.deposit(SpeciesId::new("starch"), Moles(0.002), Phase::Solid);
    starch.temperature = Kelvin(363.0);
    let events = run(&mut starch);
    assert!(aq(&starch, "starch") > 0.0019);
    assert!(solid(&starch, "starch") <= TRACE);
    assert!(reaction(&events, "gelatinised"));
}

#[test]
fn protein_pyrolyses_to_char_and_releases_ammonia_with_alkali() {
    let mut v = vessel("tube");
    v.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "egg_white".into(),
        recipe_id: "food/egg-white".into(),
        recipe_version: 1,
        basis: kerotakis_data::MaterialBasis::MassFraction,
        amount: 0.25,
        enzyme_hydrolysis: None,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
    });
    v.temperature = Kelvin(600.0);
    let events = run(&mut v);
    assert!(thermal_chemistry::protein_charred(&v));
    assert!(reaction(&events, "charred black protein"));
    let look = appearance::observe(&v);
    assert!(look.words.contains("turned black"), "{}", look.words);
    assert!(kerotakis_core::senses::waft(&v)
        .iter()
        .any(|o| o.description.contains("burnt-hair")));

    let mut alkali = vessel("tube");
    alkali.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "egg_white".into(),
        recipe_id: "food/egg-white".into(),
        recipe_version: 1,
        basis: kerotakis_data::MaterialBasis::MassFraction,
        amount: 0.25,
        enzyme_hydrolysis: None,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
    });
    water(&mut alkali, 1.0);
    alkali.deposit(SpeciesId::new("Ca(OH)2"), Moles(0.005), Phase::Solid);
    alkali.temperature = Kelvin(370.0);
    let events = run(&mut alkali);
    assert!(aq(&alkali, "NH3") > 0.0);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GasEvolved { species, .. } if species.0 == "NH3"
    )));
    let look = appearance::observe(&alkali);
    assert!(
        look.clauses
            .iter()
            .any(|p| p.key == "look.protein-coagulated")
            || look.words.contains("denatured")
    );
}

#[test]
fn buffered_citrate_copper_still_reduces_a_reducing_sugar_on_heating() {
    let mut v = vessel("tube");
    water(&mut v, 4.0);
    v.deposit(SpeciesId::new("glucose"), Moles(1e-3), Phase::Aqueous);
    v.deposit(SpeciesId::new("fructose"), Moles(1e-3), Phase::Aqueous);
    v.deposit(SpeciesId::new("Cu+2"), Moles(3e-4), Phase::Aqueous);
    v.deposit(SpeciesId::new("C6H5O7-3"), Moles(8e-4), Phase::Aqueous);
    v.deposit(SpeciesId::new("HCO3-"), Moles(4e-5), Phase::Aqueous);
    v.temperature = Kelvin(355.0);
    let mut events = Vec::new();
    assert!(reducing_sugar::apply(&mut v, &mut events));
    assert!(solid(&v, "Cu2O") > 1e-4);
    assert!(reaction(&events, "Cu₂O↓"));
    let look = appearance::observe(&v);
    assert!(look.words.contains("red copper(I) oxide"), "{}", look.words);

    // A sucrose control stays blue and untouched: no reducing sugar.
    let mut negative = vessel("tube");
    water(&mut negative, 4.0);
    negative.deposit(SpeciesId::new("sucrose"), Moles(1e-3), Phase::Aqueous);
    negative.deposit(SpeciesId::new("Cu+2"), Moles(3e-4), Phase::Aqueous);
    negative.deposit(SpeciesId::new("C6H5O7-3"), Moles(8e-4), Phase::Aqueous);
    negative.deposit(SpeciesId::new("HCO3-"), Moles(4e-5), Phase::Aqueous);
    negative.temperature = Kelvin(355.0);
    let mut events = Vec::new();
    assert!(!reducing_sugar::apply(&mut negative, &mut events));
    assert!(solid(&negative, "Cu2O") <= TRACE);
}

#[test]
fn extra_species_are_bounded_editorial_teaching_states() {
    for key in ["bassanite", "caramel", "anthocyanin_sulfonate"] {
        let data = species_mod::lookup_key(key).expect("extra species registered");
        assert!(
            data.provenance.contains("Kerotakis"),
            "{key}: {}",
            data.provenance
        );
        assert!(
            data.provenance.to_lowercase().contains("teaching")
                || data.provenance.to_lowercase().contains("editorial")
                || data.provenance.to_lowercase().contains("bounded"),
            "{key}"
        );
    }
}

#[test]
fn dry_permanganate_respects_onset_and_excludes_liquid_water() {
    for (kelvin, wet, reacts) in [
        (510.0, false, false),
        (515.0, false, true),
        (550.0, true, false),
    ] {
        let mut v = vessel("crucible");
        v.deposit(SpeciesId::new("KMnO4"), Moles(0.002), Phase::Solid);
        if wet {
            water(&mut v, 10.0);
        }
        v.temperature = Kelvin(kelvin);
        assert_eq!(thermal_chemistry::fires(&v), reacts, "{kelvin} K wet={wet}");
        let mut events = Vec::new();
        thermal_chemistry::apply(&mut v, &mut events);
        let converted = if reacts { 0.002 } else { 0.0 };
        assert!((solid(&v, "KMnO4") + converted - 0.002).abs() < TRACE);
        for key in ["K2MnO4", "MnO2"] {
            assert!((solid(&v, key) - 0.5 * converted).abs() < TRACE);
        }
        let oxygen: f64 = events
            .iter()
            .filter_map(|event| match event {
                Event::GasEvolved { species, moles, .. } if species.0 == "O2" => Some(moles.0),
                _ => None,
            })
            .sum();
        assert!((oxygen - 0.5 * converted).abs() < TRACE);
    }
}

#[test]
fn dry_permanganate_balances_the_first_stage_exotherm() {
    let peak = 523.15;
    for (amount, start) in [(0.001, peak), (0.008, 540.0)] {
        let mut v = vessel("crucible");
        v.deposit(SpeciesId::new("KMnO4"), Moles(amount), Phase::Solid);
        v.temperature = Kelvin(start);
        let before = v.energy_between(peak, start);
        assert!(thermal_chemistry::apply(&mut v, &mut vec![]));
        let end = v.temperature.0;
        let oxygen = species::lookup_key("O2").unwrap();
        let escaped =
            amount * 0.5 * kerotakis_core::states::enthalpy_between(oxygen, Phase::Gas, peak, end);
        let released = v.energy_between(peak, end) + escaped - before;
        assert!(
            (released - amount * 10_000.0).abs() < 1e-6,
            "released {released} J"
        );
        assert!(!thermal_chemistry::apply(&mut v, &mut vec![]));
    }
}

#[test]
fn dry_permanganate_in_a_rigid_vessel_accounts_for_gas_work_once() {
    use kerotakis_core::{constants::GAS_CONSTANT, Headspace, Liters};
    let mut v = vessel("crucible");
    v.headspace = Headspace::Sealed {
        volume: Liters(1.0),
    };
    let peak = 523.15;
    v.temperature = Kelvin(peak);
    v.deposit(SpeciesId::new("KMnO4"), Moles(0.002), Phase::Solid);
    v.retain_gas(SpeciesId::new("N2"), Moles(0.003));
    assert!(thermal_chemistry::apply(&mut v, &mut vec![]));
    assert!((v.gas_moles().0 - 0.004).abs() < TRACE);
    let internal = v.energy_between(peak, v.temperature.0);
    assert!(
        (internal - 20.0 - 0.001 * GAS_CONSTANT * peak).abs() < 1e-6,
        "{internal}"
    );
}

#[test]
fn dry_permanganate_distinguishes_a_spark_from_a_hot_bath() {
    let mut v = vessel("crucible");
    v.deposit(SpeciesId::new("KMnO4"), Moles(0.002), Phase::Solid);
    v.ignition = true;
    v.temperature = Kelvin(1200.0);
    assert!(!thermal_chemistry::fires(&v));
    assert!(!thermal_chemistry::apply(&mut v, &mut vec![]));
    assert!((solid(&v, "KMnO4") - 0.002).abs() < TRACE);

    v.ignition = false;
    v.temperature = Kelvin(523.15);
    v.thermal_mode = kerotakis_core::ThermalMode::Thermostatted(v.temperature);
    let events = run(&mut v);
    assert!((solid(&v, "MnO2") - 0.001).abs() < TRACE);
    assert!((v.temperature.0 - 523.15).abs() < TRACE);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::TemperatureChanged { .. })));
    assert!(events.iter().any(|e| matches!(e,
        Event::NotYetModeled { reason: Some(r), .. } if r.key == "not-modeled.dry-permanganate"
    )));
}
