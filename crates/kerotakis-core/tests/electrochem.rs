//! Focused controls for the generic electrochemistry module: active metal
//! anodes, local electrode zones, paper-wick cells, concentrated-brine
//! hypochlorite/odour, ferrocyanide oxidation, copper-ammonia/peroxide
//! ambient chemistry, and conservation including local zone products.

use kerotakis_core::electrochem::{self, AmbientPhase, ZoneFeature, ZoneTerminal};
use kerotakis_core::{appearance, chemiluminescence, displacement, senses, Event, *};

fn put(v: &mut Vessel, key: &str, n: f64, phase: Phase) {
    v.deposit(SpeciesId::new(key), Moles(n), phase);
}

fn amount(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn evolved(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

fn ledger_with_evolved(vessel: &Vessel, events: &[Event]) -> ledger::ConservedLedger {
    let mut system = vessel.clone();
    for event in events {
        if let Event::GasEvolved { species, moles, .. } = event {
            system.deposit(species.clone(), *moles, Phase::Gas);
        }
    }
    ledger::ConservedLedger::from_vessel(&system)
}

fn close(a: f64, b: f64) {
    let scale = a.abs().max(b.abs()).max(1.0);
    assert!((a - b).abs() / scale < 1e-9, "{a} != {b}");
}

#[test]
fn copper_anode_dissolves_locally_and_aluminium_cathode_plates_copper() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 4.15, Phase::Liquid);
    put(&mut v, "Na+", 0.0167, Phase::Aqueous);
    put(&mut v, "SO4-2", 0.0167, Phase::Aqueous);
    put(&mut v, "H+", 0.0167, Phase::Aqueous);
    put(&mut v, "Cu+2", 0.0006, Phase::Aqueous);
    put(&mut v, "Cu", 0.0078, Phase::Solid);
    put(&mut v, "Al", 0.0185, Phase::Solid);
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.0748),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 0.94,
        ionic_strength: 0.2,
        species: Vec::new(),
        provenance: None,
    });
    v.solute_charge = displacement::solute_charge(&v);
    let before = ledger::ConservedLedger::from_vessel(&v);
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(&mut v, 0.5, 120.0, &mut events);
    let after = ledger_with_evolved(&v, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    assert!(amount(&v, "Cu+2") > 0.0005, "copper dissolved at the anode");
    // 60 C / 2F = 311 µmol anodic copper dissolves and the same amount
    // plates on the aluminium foil, so total copper metal is unchanged.
    close(amount(&v, "Cu"), 0.0078);
    assert!(
        evolved(&events, "H2") > 0.001,
        "aluminium in acid evolves hydrogen"
    );
    let words = appearance::observe(&v).words;
    assert!(words.contains("positive copper electrode"));
    assert!(words.contains("negative aluminium electrode"));
    assert!(electrochem::zones(&v).iter().any(|z| {
        z.terminal == ZoneTerminal::Cathode && z.features.contains(&ZoneFeature::CopperDeposit)
    }));
}

#[test]
fn iron_anode_dissolves_as_iron_two_by_faradays_law_with_hydrogen() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.77, Phase::Liquid);
    put(&mut v, "Na+", 0.034, Phase::Aqueous);
    put(&mut v, "Cl-", 0.034, Phase::Aqueous);
    put(&mut v, "Fe", 0.0179, Phase::Solid);
    put(&mut v, "litmus", 2.6e-6, Phase::Aqueous);
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.05),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 4.8,
        ionic_strength: 0.7,
        species: Vec::new(),
        provenance: None,
    });
    // Conservation and the anode's electron balance are checked inside.
    let events = run_checked(&mut v, 0.5, 120.0);
    // Two electrons per iron atom. Iron's own potential is more than a volt
    // below Fe3+/Fe2+, so the ion leaving the metal is iron(II); a brown
    // iron(III) hydroxide needs oxygen or a halogen afterwards.
    let electrons = 0.5 * 120.0 / displacement::FARADAY;
    let lost = 0.0179 - amount(&v, "Fe");
    assert!((lost - electrons / 2.0).abs() < 1e-12, "{lost}");
    assert!((amount(&v, "Fe+2") - electrons / 2.0).abs() < 1e-12);
    assert_eq!(amount(&v, "Fe+3"), 0.0);
    assert!((evolved(&events, "H2") - electrons / 2.0).abs() < 1e-12);
    assert!(electrochem::zones(&v).iter().any(|z| {
        z.terminal == ZoneTerminal::Anode && z.features.contains(&ZoneFeature::IronDissolved)
    }));
    assert!(electrochem::zones(&v).iter().any(|z| {
        z.terminal == ZoneTerminal::Cathode
            && z.features.contains(&ZoneFeature::Hydroxide)
            && z.litmus_started_red == Some(true)
    }));
    let words = appearance::observe(&v).words;
    assert!(words.contains("positive iron electrode"), "{words}");
    assert!(!words.contains("brown"), "nothing oxidised it: {words}");
    assert!(
        words.contains("litmus turns blue at the terminal"),
        "{words}"
    );
}

#[test]
fn passive_iron_anode_in_carbonate_splits_water_two_to_one() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 5.53, Phase::Liquid);
    put(&mut v, "Na+", 0.0476, Phase::Aqueous);
    put(&mut v, "HCO3-", 0.046, Phase::Aqueous);
    put(&mut v, "CO3-2", 0.0004, Phase::Aqueous);
    put(&mut v, "Fe", 0.0358, Phase::Solid);
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.1),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 7.81,
        ionic_strength: 0.43,
        species: Vec::new(),
        provenance: None,
    });
    let before_iron = amount(&v, "Fe");
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(&mut v, 0.1, 120.0, &mut events);
    let h2 = evolved(&events, "H2");
    let o2 = evolved(&events, "O2");
    assert!(h2 > 0.0 && o2 > 0.0, "both gases evolve: {events:#?}");
    close(h2 / o2, 2.0);
    close(amount(&v, "Fe"), before_iron);
    assert!(
        amount(&v, "Fe+2") + amount(&v, "Fe+3") < 1e-12,
        "passive iron does not dissolve"
    );
}

#[test]
fn paper_cell_bleaches_at_positive_contact_and_turns_red_then_blue_with_limewater() {
    let mut v = Vessel::new(VesselId(0), "paper_towel");
    put(&mut v, "water", 0.277, Phase::Liquid);
    put(&mut v, "Na+", 0.00856, Phase::Aqueous);
    put(&mut v, "Cl-", 0.00856, Phase::Aqueous);
    put(&mut v, "litmus", 5.3e-6, Phase::Aqueous);
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.005),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 6.84,
        ionic_strength: 1.7,
        species: Vec::new(),
        provenance: None,
    });
    let mut events = Vec::new();
    electrochem::electrolyse_paper(&mut v, 0.5, 25.0, &mut events);
    let words = appearance::observe(&v).words;
    assert!(
        words.contains("bleached pale at the positive carbon contact"),
        "{words}"
    );
    assert!(words.contains("turns red in places"), "{words}");
    // Limewater drop raises the bulk pH; the bleached spot stays pale and
    // blue appears beside it, without the old hard-coded negative-pole line.
    put(&mut v, "Ca(OH)2", 6.7e-6, Phase::Aqueous);
    put(&mut v, "base_equivalents", 1.35e-5, Phase::Aqueous);
    if let Some(sol) = v.solution.as_mut() {
        sol.ph = 11.2;
    }
    let words = appearance::observe(&v).words;
    assert!(
        words.contains("bleached contact point remains pale"),
        "{words}"
    );
    assert!(
        words.contains("blue colour appears to the left and right"),
        "{words}"
    );
    assert!(!words.contains("negative-pole spot"), "{words}");
}

#[test]
fn an_alkaline_drop_without_electrolysis_never_claims_a_negative_pole_spot() {
    let mut v = Vessel::new(VesselId(0), "paper_towel");
    put(&mut v, "water", 0.277, Phase::Liquid);
    put(&mut v, "litmus", 5.3e-6, Phase::Aqueous);
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.005),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 11.2,
        ionic_strength: 0.01,
        species: Vec::new(),
        provenance: None,
    });
    let words = appearance::observe(&v).words;
    assert!(words.contains("alkaline solution reaches it"), "{words}");
    assert!(!words.contains("negative-pole spot"), "{words}");
}

#[test]
fn paper_cell_detects_polarity_and_leaves_an_iodine_mark() {
    let mut red = Vessel::new(VesselId(0), "paper_towel");
    put(&mut red, "water", 0.277, Phase::Liquid);
    put(&mut red, "Na+", 0.0085, Phase::Aqueous);
    put(&mut red, "Cl-", 0.0085, Phase::Aqueous);
    put(&mut red, "litmus", 5.3e-6, Phase::Aqueous);
    put(&mut red, "CH3COOH", 1.6e-5, Phase::Aqueous);
    put(&mut red, "H+", 9.3e-7, Phase::Aqueous);
    red.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.005),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 3.49,
        ionic_strength: 1.7,
        species: Vec::new(),
        provenance: None,
    });
    let before = ledger::ConservedLedger::from_vessel(&red);
    let mut events = Vec::new();
    electrochem::electrolyse_paper(&mut red, 0.5, 20.0, &mut events);
    let after = ledger_with_evolved(&red, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    assert!(appearance::observe(&red)
        .words
        .contains("blue spot forms at the negative terminal"));

    let mut iodide = Vessel::new(VesselId(0), "paper_towel");
    put(&mut iodide, "water", 0.248, Phase::Liquid);
    put(&mut iodide, "I-", 8.13e-5, Phase::Aqueous);
    put(&mut iodide, "K+", 4.92e-5, Phase::Aqueous);
    put(&mut iodide, "H+", 3.22e-5, Phase::Aqueous);
    iodide.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.0045),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 2.19,
        ionic_strength: 0.018,
        species: Vec::new(),
        provenance: None,
    });
    let before = ledger::ConservedLedger::from_vessel(&iodide);
    let mut events = Vec::new();
    electrochem::electrolyse_paper(&mut iodide, 0.5, 10.0, &mut events);
    let after = ledger_with_evolved(&iodide, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    assert!(amount(&iodide, "I-") < 8.13e-5);
    assert!(appearance::observe(&iodide)
        .words
        .contains("blackish-brown iodine impression"));
    assert!(electrochem::paper_zone_has(
        &iodide,
        ZoneTerminal::Anode,
        ZoneFeature::IodineBrown
    ));
}

#[test]
fn concentrated_brine_electrolysis_makes_hypochlorite_that_smells() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.767, Phase::Liquid);
    put(&mut v, "Na+", 0.2224, Phase::Aqueous);
    put(&mut v, "Cl-", 0.2224, Phase::Aqueous);
    assert!(electrochem::wants_bulk_cell(&v));
    let before = ledger::ConservedLedger::from_vessel(&v);
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(&mut v, 0.5, 30.0, &mut events);
    let after = ledger_with_evolved(&v, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    assert!(
        amount(&v, "ClO-") > 7e-5,
        "hypochlorite forms in concentrated brine"
    );
    assert!(evolved(&events, "H2") > 7e-5);
    let odours = senses::waft(&v);
    assert!(
        odours
            .iter()
            .any(|o| o.description.contains("swimming-pool chlorine")),
        "odours: {:?}",
        odours.iter().map(|o| o.description).collect::<Vec<_>>()
    );
    let words = appearance::observe(&v).words;
    assert!(words.contains("positive carbon electrode"));
    assert!(words.contains("negative aluminium terminal"));
}

#[test]
fn dilute_chloride_keeps_the_existing_solvent_route() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.767, Phase::Liquid);
    put(&mut v, "Na+", 0.05, Phase::Aqueous);
    put(&mut v, "Cl-", 0.05, Phase::Aqueous);
    assert!(!electrochem::wants_bulk_cell(&v));
}

#[test]
fn ferrocyanide_is_oxidised_at_the_inert_anode_to_ferricyanide() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.767, Phase::Liquid);
    put(&mut v, "Na+", 0.2224, Phase::Aqueous);
    put(&mut v, "Cl-", 0.2224, Phase::Aqueous);
    put(&mut v, "Fe(CN)6-4", 0.00118, Phase::Aqueous);
    put(&mut v, "K+", 0.00473, Phase::Aqueous);
    let before = ledger::ConservedLedger::from_vessel(&v);
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(&mut v, 0.5, 30.0, &mut events);
    let after = ledger_with_evolved(&v, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    let oxidised = 0.5 * 30.0 / displacement::FARADAY;
    assert!((amount(&v, "Fe(CN)6-3") - oxidised).abs() < 1e-9);
    assert!((amount(&v, "Fe(CN)6-4") - (0.00118 - oxidised)).abs() < 1e-9);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ReactionOccurred { equation, .. } if equation.contains("Fe(CN)₆]⁴⁻")
    )));
    assert!(electrochem::zones(&v)
        .iter()
        .any(|z| z.features.contains(&ZoneFeature::FerricyanideOxidised)));
}

#[test]
fn ammoniacal_peroxide_etches_copper_and_evolves_oxygen() {
    let mut v = Vessel::new(VesselId(0), "tube");
    put(&mut v, "water", 0.83, Phase::Liquid);
    put(&mut v, "Na+", 0.028, Phase::Aqueous);
    put(&mut v, "CO3-2", 0.003, Phase::Aqueous);
    put(&mut v, "NH3", 0.006, Phase::Aqueous);
    put(&mut v, "H2O2", 0.00178, Phase::Liquid);
    put(&mut v, "Cu", 0.0157, Phase::Solid);
    v.unresolved_materials
        .push(vessel::UnresolvedMaterialPortion {
            material: "luminol glow solution".into(),
            recipe_id: chemiluminescence::RECIPE_ID.into(),
            recipe_version: 1,
            basis: material::MaterialBasis::MassFraction,
            amount: 10.0,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
            enzyme_hydrolysis: None,
        });
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.015),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph: 9.2,
        ionic_strength: 1.8,
        species: Vec::new(),
        provenance: None,
    });
    let mut events = Vec::new();
    electrochem::ambient_step(&mut v, AmbientPhase::Contact, &mut events);
    assert!(
        amount(&v, "Cu+2") > 0.0,
        "copper enters the ammoniacal liquor"
    );
    assert!(amount(&v, "H2O2") < 0.00178);
    assert!(evolved(&events, "O2") > 0.0);
    let words = appearance::observe(&v).words;
    assert!(words.contains("blue glow halo"), "{words}");
    assert!(words.contains("turns blue as copper dissolves"), "{words}");
}

#[test]
fn copper_ammonia_on_damp_folded_paper_turns_blue() {
    let mut v = Vessel::new(VesselId(0), "folded_paper");
    put(&mut v, "water", 0.00383, Phase::Liquid);
    put(&mut v, "Cu", 1.57e-4, Phase::Solid);
    put(&mut v, "NH3", 0.00128, Phase::Aqueous);
    let mut events = Vec::new();
    electrochem::ambient_step(&mut v, AmbientPhase::Contact, &mut events);
    assert!(amount(&v, "Cu+2") > 0.0);
    let words = appearance::observe(&v).words;
    assert!(words.contains("dark spots of copper"), "{words}");
    assert!(words.contains("turn blue with the ammonia"), "{words}");
}

#[test]
fn hypochlorite_triggers_the_luminol_observable() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.77, Phase::Liquid);
    put(&mut v, "CO3-2", 0.047, Phase::Aqueous);
    put(&mut v, "Na+", 0.116, Phase::Aqueous);
    v.unresolved_materials
        .push(vessel::UnresolvedMaterialPortion {
            material: "luminol glow solution".into(),
            recipe_id: chemiluminescence::RECIPE_ID.into(),
            recipe_version: 1,
            basis: material::MaterialBasis::MassFraction,
            amount: 5.0,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
            enzyme_hydrolysis: None,
        });
    put(&mut v, "ClO-", 7.77e-6, Phase::Aqueous);
    let seen = chemiluminescence::observe(&v).expect("hypochlorite oxidises luminol");
    assert!(seen.relative_intensity > 0.0);
    assert!(appearance::observe(&v)
        .words
        .contains("blue flash or blue cloud"));
}

#[test]
fn brine_salt_recovery_restores_dissolved_ions_conservatively() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 2.767, Phase::Liquid);
    put(&mut v, "Na+", 0.20, Phase::Aqueous);
    put(&mut v, "Cl-", 0.1999, Phase::Aqueous);
    put(&mut v, "ClO-", 7.77e-5, Phase::Aqueous);
    put(&mut v, "NaCl", 0.02, Phase::Solid);
    v.electrode_zones.push(electrochem::ElectrodeZone {
        terminal: ZoneTerminal::Anode,
        material: "carbon".into(),
        site: electrochem::ZoneSite::BulkLiquid,
        features: vec![ZoneFeature::ChlorineBleach],
        products: Vec::new(),
        charge_mol: 0.0,
        litmus_started_red: Some(false),
    });
    let before = ledger::ConservedLedger::from_vessel(&v);
    let recovered = electrochem::recover_precipitated_brine_salt(&mut v).expect("salt recovered");
    assert!((recovered - 0.02).abs() < 1e-12);
    let after = ledger::ConservedLedger::from_vessel(&v);
    if let Some(violation) = before
        .check_against(&after, 1e-12, 1e-15)
        .into_iter()
        .next()
    {
        panic!("{violation}");
    }
    assert!(v
        .contents
        .iter()
        .all(|p| !(p.species.0 == "NaCl" && p.phase == Phase::Solid)));
}

// ── Potential-ordered anode ────────────────────────────────────────

/// 100 mL beaker with the given ions (mol/kg water), solids (mol) and pH.
fn cell(ions: &[(&str, f64)], solids: &[(&str, f64)], ph: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 100.0 / 18.015_28, Phase::Liquid);
    for (key, molal) in ions {
        put(&mut v, key, molal * 0.1, Phase::Aqueous);
    }
    for (key, moles) in solids {
        put(&mut v, key, *moles, Phase::Solid);
    }
    v.solution = Some(vessel::SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.1),
        particle_molality: None,
        redox: Vec::new(),
        pe: None,
        ph,
        ionic_strength: 0.1,
        species: Vec::new(),
        provenance: None,
    });
    v
}

/// Run the bulk cell; check atoms, charge and that the anode products add up
/// to the electrons Faraday's law delivers.
fn run_checked(v: &mut Vessel, amps: f64, seconds: f64) -> Vec<Event> {
    let start = v.clone();
    let before = ledger::ConservedLedger::from_vessel(v);
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(v, amps, seconds, &mut events);
    let after = ledger_with_evolved(v, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    let gained = |key: &str| amount(v, key) - amount(&start, key);
    // Ions the cathode plated out are not missing anode product.
    let plated: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::Electrolysed { species, moles, .. } if species.0 != "H2" => Some(moles.0),
            _ => None,
        })
        .sum();
    let taken: f64 = 2.0 * plated
        + 3.0 * (gained("Fe+3") + gained("Al+3"))
        + 2.0 * (gained("Fe+2") + gained("Cu+2") + gained("Zn+2") + gained("I2") + gained("Br2"))
        + gained("Fe(CN)6-3")
        + 2.0 * (gained("ClO-") + evolved(&events, "Cl2"))
        + 4.0 * evolved(&events, "O2");
    let passed = amps * seconds / displacement::FARADAY;
    assert!(
        (taken - passed).abs() < 1e-9 * passed.max(1e-3),
        "anode gave {taken} mol of electrons, the cell passed {passed}: {events:#?}"
    );
    events
}

fn equations(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ReactionOccurred { equation, .. } => Some(equation.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn chloride_breaks_iron_passivity_that_traces_of_bicarbonate_cannot_keep() {
    // 10 g NaCl and 0.05 g NaHCO3 in 100 mL.
    let ions = [("Na+", 1.717), ("Cl-", 1.711), ("HCO3-", 0.00595)];
    let mut v = cell(&ions, &[("Fe", 0.05)], 8.1);
    let events = run_checked(&mut v, 0.1, 120.0);
    close(
        amount(&v, "Fe+2"),
        0.1 * 120.0 / displacement::FARADAY / 2.0,
    );
    assert_eq!(evolved(&events, "Cl2"), 0.0);
    assert_eq!(evolved(&events, "O2"), 0.0);
}

#[test]
fn iron_passivity_follows_the_ratio_of_chloride_to_inhibitor() {
    let dissolved = |ions: &[(&str, f64)], ph: f64| {
        let mut v = cell(ions, &[("Fe", 0.05)], ph);
        run_checked(&mut v, 0.1, 120.0);
        assert_eq!(amount(&v, "Fe+3"), 0.0);
        amount(&v, "Fe+2")
    };
    // Bicarbonate: a little chloride is held off, an excess is not.
    assert_eq!(
        dissolved(&[("Na+", 0.5), ("HCO3-", 0.48), ("Cl-", 0.02)], 8.2),
        0.0
    );
    assert!(dissolved(&[("Na+", 1.48), ("HCO3-", 0.48), ("Cl-", 1.0)], 8.2) > 6e-5);
    // Hydroxide, 0.25 mol/kg: the same, with its own ratio.
    assert_eq!(dissolved(&[("Na+", 0.25), ("OH-", 0.25)], 13.3), 0.0);
    assert_eq!(
        dissolved(&[("Na+", 0.30), ("OH-", 0.25), ("Cl-", 0.05)], 13.3),
        0.0
    );
    assert!(dissolved(&[("Na+", 0.75), ("OH-", 0.25), ("Cl-", 0.5)], 13.3) > 6e-5);
    // Neutral sulfate has nothing to build a film with.
    assert!(dissolved(&[("Na+", 0.2), ("SO4-2", 0.1)], 7.0) > 6e-5);
    // Nor does acid, whatever the carbonate around it.
    assert!(dissolved(&[("Na+", 0.1), ("HCO3-", 0.1)], 5.5) > 6e-5);
}

#[test]
fn passive_iron_in_caustic_evolves_oxygen_and_is_called_iron() {
    let mut v = cell(&[("Na+", 0.25), ("OH-", 0.25)], &[("Fe", 0.05)], 13.3);
    let events = run_checked(&mut v, 0.1, 120.0);
    close(evolved(&events, "H2") / evolved(&events, "O2"), 2.0);
    close(amount(&v, "Fe"), 0.05);
    let text = format!("{}\n{}", equations(&events), appearance::observe(&v).words);
    assert!(text.contains("positive iron electrode"), "{text}");
    assert!(!text.contains("carbon"), "{text}");
}

#[test]
fn chlorine_share_rises_with_chloride_and_a_trace_leaves_water_the_current() {
    let share = |chloride: f64| {
        let mut v = cell(&[("Na+", chloride), ("Cl-", chloride)], &[], 7.0);
        let events = run_checked(&mut v, 0.1, 120.0);
        let chlorine = evolved(&events, "Cl2") + amount(&v, "ClO-");
        2.0 * chlorine / (0.1 * 120.0 / displacement::FARADAY)
    };
    let shares: Vec<f64> = [0.002, 0.02, 0.2, 4.0].into_iter().map(share).collect();
    assert!(shares.windows(2).all(|w| w[0] < w[1]), "{shares:?}");
    assert!(shares[0] < 0.05, "a trace cannot carry it: {shares:?}");
    assert!(shares[3] > 0.95, "brine gives chlorine: {shares:?}");
}

#[test]
fn a_trace_of_ferrocyanide_is_limited_by_diffusion_without_a_halide() {
    let mut v = cell(
        &[
            ("K+", 0.004),
            ("Fe(CN)6-4", 0.001),
            ("Na+", 0.4),
            ("SO4-2", 0.2),
        ],
        &[],
        7.0,
    );
    let events = run_checked(&mut v, 0.1, 600.0);
    let passed = 0.1 * 600.0 / displacement::FARADAY;
    assert!(4.0 * evolved(&events, "O2") > 0.9 * passed);
    let oxidised = amount(&v, "Fe(CN)6-3");
    // Never more than the diffusion limit of the starting solution carries.
    let limit = displacement::FARADAY * 7.2e-10 * 1.0 / 1e-4 * 1e-3 * 600.0 / displacement::FARADAY;
    assert!(oxidised > 0.5 * limit && oxidised <= limit, "{oxidised}");
}

#[test]
fn anodic_chlorine_oxidises_the_iodide_still_dissolved() {
    let mut v = cell(&[("Na+", 4.05), ("Cl-", 4.0), ("I-", 0.05)], &[], 7.0);
    let events = run_checked(&mut v, 0.5, 60.0);
    assert!(equations(&events).contains("Cl₂ + 2 I⁻ → 2 Cl⁻ + I₂"));
    close(amount(&v, "I2"), 0.5 * 60.0 / displacement::FARADAY / 2.0);
    assert_eq!(evolved(&events, "Cl2") + amount(&v, "ClO-"), 0.0);
}

#[test]
fn active_metals_dissolve_before_chloride_and_hand_over_when_used_up() {
    for (metal, ion, electrons) in [
        ("Cu", "Cu+2", 2.0),
        ("Zn", "Zn+2", 2.0),
        ("Al", "Al+3", 3.0),
    ] {
        let mut v = cell(&[("Na+", 1.0), ("Cl-", 1.0)], &[(metal, 0.05)], 7.0);
        let events = run_checked(&mut v, 0.1, 120.0);
        close(
            amount(&v, ion),
            0.1 * 120.0 / displacement::FARADAY / electrons,
        );
        assert_eq!(evolved(&events, "Cl2"), 0.0);
    }
    let mut v = cell(&[("Na+", 0.4), ("SO4-2", 0.2)], &[("Cu", 2e-5)], 7.0);
    let events = run_checked(&mut v, 0.1, 120.0);
    assert!((amount(&v, "Cu+2") - 2e-5).abs() < 1e-11);
    assert!(evolved(&events, "O2") > 0.0, "water finishes the charge");
}

#[test]
fn a_metal_without_kinetics_is_named_and_its_gap_is_stated() {
    let mut v = cell(&[("Na+", 4.0), ("Cl-", 4.0)], &[("Ag", 0.05)], 7.0);
    let events = run_checked(&mut v, 0.1, 120.0);
    let text = format!("{}\n{}", equations(&events), appearance::observe(&v).words);
    assert!(text.contains("positive silver electrode"), "{text}");
    assert!(!text.contains("carbon"), "{text}");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::NotYetModeled { what, .. } if what.contains("silver"))));
}

// ── Iron(II) at the electrodes ─────────────────────────────────────

fn passed(amps: f64, seconds: f64) -> f64 {
    amps * seconds / displacement::FARADAY
}

#[test]
fn iron_two_is_oxidised_at_carbon_before_water_and_diffusion_limits_a_trace() {
    // Half molal iron(II) carries a small current alone.
    let mut v = cell(&[("Fe+2", 0.5), ("SO4-2", 0.5)], &[], 3.0);
    assert!(electrochem::wants_bulk_cell(&v));
    let events = run_checked(&mut v, 0.1, 120.0);
    assert!((amount(&v, "Fe+3") - passed(0.1, 120.0)).abs() < 1e-9);
    assert_eq!(evolved(&events, "O2"), 0.0);
    // One millimolal cannot; water takes the rest.
    let ions = [("Fe+2", 0.001), ("Na+", 0.4), ("SO4-2", 0.201)];
    let mut v = cell(&ions, &[], 3.0);
    let events = run_checked(&mut v, 0.1, 120.0);
    let limit = 0.719e-9 * 1.0 / 1e-4 * 1e-3 * 120.0;
    let oxidised = amount(&v, "Fe+3");
    assert!(oxidised > 0.5 * limit && oxidised <= limit, "{oxidised}");
    assert!(4.0 * evolved(&events, "O2") > 0.9 * passed(0.1, 120.0));
}

#[test]
fn anodic_chlorine_and_bromine_oxidise_iron_two_but_iodine_does_not() {
    for (halide, expected) in [("Cl-", true), ("Br-", true), ("I-", false)] {
        let mut v = cell(&[("Na+", 4.0), (halide, 4.04), ("Fe+2", 0.02)], &[], 4.0);
        run_checked(&mut v, 0.5, 60.0);
        let ferric = amount(&v, "Fe+3");
        if expected {
            assert!(
                (ferric - passed(0.5, 60.0)).abs() < 1e-9,
                "{halide}: {ferric}"
            );
        } else {
            assert!(ferric < 0.05 * passed(0.5, 60.0), "{halide}: {ferric}");
        }
    }
}

#[test]
fn a_trace_of_iron_two_is_not_plated_by_the_whole_current() {
    // Hydrogen is easier to make than iron at pH 7; the ion reaches the
    // cathode no faster than it diffuses.
    let ions = [("Fe+2", 0.001), ("Na+", 1.0), ("Cl-", 1.002)];
    let mut v = cell(&ions, &[("Fe", 0.05)], 7.0);
    let events = run_checked(&mut v, 0.1, 120.0);
    let hydrogen = evolved(&events, "H2");
    let plated = passed(0.1, 120.0) / 2.0 - hydrogen;
    assert!((0.0..2e-6).contains(&plated), "{plated}");
    let lost = 0.05 - amount(&v, "Fe");
    assert!((lost + plated - passed(0.1, 120.0) / 2.0).abs() < 1e-9);
}

#[test]
fn cathodic_hydroxide_mixes_into_the_beaker_with_time_and_at_once_when_stirred() {
    let mut v = cell(&[("Na+", 1.0), ("Cl-", 1.0)], &[("Fe", 0.05)], 7.0);
    let before = ledger::ConservedLedger::from_vessel(&v);
    let mut events = Vec::new();
    electrochem::electrolyse_bulk(&mut v, 0.1, 120.0, &mut events);
    let made = passed(0.1, 120.0);
    let at_cathode = |v: &Vessel| -> f64 {
        electrochem::zones(v)
            .iter()
            .flat_map(|z| &z.products)
            .filter(|p| p.species.0 == "OH-")
            .map(|p| p.moles.0)
            .sum()
    };
    let start = at_cathode(&v);
    assert!((start - made).abs() < 1e-12, "{start}");
    // Two waits of 30 s are one of 60 s.
    let mut twice = v.clone();
    for _ in 0..2 {
        assert!(electrochem::mix_bulk_zones(&mut twice, 30.0));
    }
    let mut once = v.clone();
    assert!(electrochem::mix_bulk_zones(&mut once, 60.0));
    assert!((at_cathode(&twice) - at_cathode(&once)).abs() < 1e-12);
    let expected = made * (-1.0_f64).exp();
    assert!((at_cathode(&once) - expected).abs() < 1e-12);
    electrochem::ambient_step(&mut v, AmbientPhase::Stirred, &mut events);
    assert_eq!(at_cathode(&v), 0.0);
    assert!(!electrochem::mix_bulk_zones(&mut v, 60.0));
    assert!(!electrochem::zones(&v)
        .iter()
        .any(|z| z.features.contains(&ZoneFeature::Hydroxide)));
    for vessel in [&v, &once, &twice] {
        let after = ledger_with_evolved(vessel, &events);
        assert!(before.check_against(&after, 1e-7, 1e-12).is_empty());
    }
}

// ── Damp paper: the same anode at a contact ────────────────────────

/// Damp paper with 5 g of water, ions in mol/kg water.
fn damp(ions: &[(&str, f64)], solids: &[(&str, f64)], ph: f64) -> Vessel {
    let mut v = cell(&[], solids, ph);
    v.label = "paper_towel".into();
    v.contents.retain(|p| p.phase == Phase::Solid);
    put(&mut v, "water", 5.0 / 18.015_28, Phase::Liquid);
    for (key, molal) in ions {
        put(&mut v, key, molal * 0.005, Phase::Aqueous);
    }
    v
}

fn at_contact(v: &Vessel, key: &str) -> f64 {
    electrochem::zones(v)
        .iter()
        .flat_map(|z| &z.products)
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

/// Run on paper; atoms, charge and the anode's electrons must balance.
fn run_paper(v: &mut Vessel, amps: f64, seconds: f64) -> Vec<Event> {
    let start = v.clone();
    let before = ledger::ConservedLedger::from_vessel(v);
    let mut events = Vec::new();
    electrochem::electrolyse_paper(v, amps, seconds, &mut events);
    let after = ledger_with_evolved(v, &events);
    if let Some(violation) = before.check_against(&after, 1e-7, 1e-12).into_iter().next() {
        panic!("{violation}");
    }
    // What is left between the contacts carries no net charge either.
    let bulk_charge = |vessel: &Vessel| -> f64 {
        let charge = |p: &Portion| {
            let formula = species::lookup(&p.species).map_or("", |d| d.formula);
            stoich::parse_formula(formula).map_or(0.0, |f| f.charge) * p.moles.0
        };
        vessel.contents.iter().map(charge).sum()
    };
    let moved = bulk_charge(v) - bulk_charge(&start);
    assert!(
        moved.abs() < 1e-10,
        "{moved} mol of charge left in the bulk"
    );
    let gained = |key: &str| amount(v, key) + at_contact(v, key) - amount(&start, key);
    let taken = 3.0 * (gained("Fe+3") + gained("Al+3"))
        + 2.0 * (gained("Fe+2") + gained("Cu+2") + gained("Zn+2"))
        + 2.0 * (gained("I2") + gained("Br2") + gained("Cl2"))
        + gained("Fe(CN)6-3")
        + 4.0 * evolved(&events, "O2");
    let charge = passed(amps, seconds);
    assert!(
        (taken - charge).abs() < 1e-10,
        "{taken} of {charge}: {events:#?}"
    );
    assert!((2.0 * evolved(&events, "H2") - charge).abs() < 1e-10);
    events
}

#[test]
fn splitting_water_on_paper_leaves_the_bulk_neutral() {
    for ions in [
        [("Na+", 1.4), ("SO4-2", 0.7)],
        [("K+", 1.0), ("NO3-", 1.0)],
        [("NH4+", 1.0), ("Cl-", 1.0)],
        [("Mg+2", 0.5), ("NO3-", 1.0)],
    ] {
        run_paper(&mut damp(&ions, &[], 7.0), 0.5, 20.0);
    }
}

#[test]
fn iron_on_paper_dissolves_in_brine_and_is_passive_in_soda() {
    let mut brine = damp(&[("Na+", 1.0), ("Cl-", 1.0)], &[("Fe", 0.01)], 7.0);
    let events = run_paper(&mut brine, 0.01, 60.0);
    assert!((amount(&brine, "Fe+2") - passed(0.01, 60.0) / 2.0).abs() < 1e-12);
    assert_eq!(evolved(&events, "O2"), 0.0);
    let mut soda = damp(&[("Na+", 1.0), ("CO3-2", 0.5)], &[("Fe", 0.01)], 11.3);
    let events = run_paper(&mut soda, 0.01, 60.0);
    close(amount(&soda, "Fe"), 0.01);
    assert!((4.0 * evolved(&events, "O2") - passed(0.01, 60.0)).abs() < 1e-12);
    // Salt in the soda breaks the film, on paper as in a beaker.
    let ions = [("Na+", 3.0), ("CO3-2", 0.5), ("Cl-", 2.0)];
    let mut both = damp(&ions, &[("Fe", 0.01)], 11.3);
    run_paper(&mut both, 0.01, 60.0);
    assert!(amount(&both, "Fe+2") > 0.0);
}

#[test]
fn on_paper_the_easiest_solute_goes_first_and_a_trace_leaves_the_rest_to_water() {
    // All four reductants, each able to carry this small current.
    let ions = [
        ("Na+", 3.9),
        ("Cl-", 1.0),
        ("Br-", 1.0),
        ("I-", 1.0),
        ("Fe(CN)6-4", 0.225),
    ];
    let mut v = damp(&ions, &[], 7.0);
    run_paper(&mut v, 0.005, 60.0);
    assert!((at_contact(&v, "Fe(CN)6-3") - passed(0.005, 60.0)).abs() < 1e-9);
    // Bromide alone, then chloride too dilute for the current.
    let mut v = damp(&[("K+", 1.0), ("Br-", 1.0)], &[], 7.0);
    run_paper(&mut v, 0.005, 60.0);
    assert!((at_contact(&v, "Br2") - passed(0.005, 60.0) / 2.0).abs() < 1e-9);
    let ions = [("Na+", 0.401), ("SO4-2", 0.2), ("Cl-", 0.001)];
    let mut v = damp(&ions, &[], 7.0);
    let events = run_paper(&mut v, 0.01, 60.0);
    assert!(4.0 * evolved(&events, "O2") > 0.95 * passed(0.01, 60.0));
    assert!(at_contact(&v, "Cl2") < 0.05 * passed(0.01, 60.0));
}
