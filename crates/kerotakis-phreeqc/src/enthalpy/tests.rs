use super::*;
use kerotakis_core::{Moles, SpeciesId};

fn portion(key: &str, moles: f64, phase: Phase) -> Portion {
    Portion {
        species: SpeciesId::new(key),
        moles: Moles(moles),
        phase,
    }
}

const DB: &str = "minteq.v4";

/// Each database heat of a solid that has formation heats too agrees with
/// them. `databases` corrects the entries that did not: by WATEQ4F
/// MnCl2·4H2O took up 73 kJ/mol, which froze the glass, and nickel
/// hydroxide dissolved in lye ten times over when that got warm.
#[test]
fn no_database_heat_contradicts_the_formation_heats() {
    let mut compared = 0;
    for data in species::REGISTRY
        .iter()
        .chain(kerotakis_core::precision::bulk_registry())
        .filter(|data| data.standard_phase == Phase::Solid)
    {
        for tag in crate::derived::DB_TAGS {
            let (Ok((_, written)), Some(formed)) = (
                mineral_reference(data.key, tag),
                formation_solid(data.key, tag),
            ) else {
                continue;
            };
            compared += 1;
            let apart = written - formed;
            assert!(
                apart.abs() <= EVALUATIONS_KJ,
                "{} on {tag}: {apart} kJ/mol apart",
                data.key
            );
        }
    }
    assert!(compared >= 50, "{compared}");
    // -220.75 - 2 x 167.16 - 4 x 285.83 + 1687.4, by the NBS tables.
    let released = solid_route("MnCl2·4H2O", "wateq4f").unwrap().enthalpy_kj;
    assert!((released - 11.0).abs() < 1.0, "{released}");
}

/// `sit.dat` writes `- H+ + H2O = OH-`; the proton in front was lost, and
/// with it the heat of everything written that way.
#[test]
fn every_database_has_the_heat_of_making_hydroxide() {
    for tag in ["wateq4f", "minteq.v4", "pitzer", "sit"] {
        let h = aqueous_enthalpy("OH-", tag);
        assert!(h.is_some_and(|h| (h - 55.8).abs() < 0.6), "{tag}: {h:?}");
    }
    let idx = derived::index_for("sit");
    let known = idx.species_basis_h_kj.len();
    let lost = idx.species_basis_declined.len();
    assert!(lost * 50 < known, "{lost} lost of {known}");
}

/// The crystals a cooled solution gives back are priced by the same
/// ions as the solution, whatever the acid or base among them.
#[test]
fn crystals_give_back_what_dissolving_took() {
    // Formation enthalpies (NBS 1982, TN 270-3): 2 Na+ -480.24,
    // 2 H3BO3 -2144.64, 2 B(OH)4- -2688.06, 3 H2O -857.49, less the
    // decahydrate's -6288.6. The databases give up 13.49 kJ per borate
    // where these formation values have 14.1: 116.9.
    // What baking soda is charged with going in, on every database.
    let soda = dissolution_enthalpy_kj("NaHCO3").unwrap();
    assert!((soda - 16.7).abs() < 0.1, "{soda}");
    let borax = dissolution_enthalpy_kj("Na2B4O7·10H2O").unwrap();
    assert!((borax - 118.2).abs() < 1.5, "{borax}");
    let drier = |row: &'static kerotakis_core::solubility::Row| {
        std::iter::once(&row.crystal).chain(row.then.iter().map(|(_, solid)| solid))
    };
    for key in kerotakis_core::solubility::rows().iter().flat_map(drier) {
        let Some(heat) = dissolution_enthalpy_kj(key) else {
            continue;
        };
        assert!((-100.0..130.0).contains(&heat), "{key}: {heat}");
    }
}

/// A species is priced against the PRIMARY master basis, not against
/// whatever its defining reaction happens to start from.
///
/// wateq4f defines `NH4+` from `NO3-` by an eight-electron reduction
/// (-782.6 kJ/mol) and `NH3` from `NH4+` (+52.2). Reading the two raw
/// put an acid-base pair 835 kJ/mol apart: `NH4Cl + NaOH` cooled 50 mL
/// of water by 26 K and froze it, and `NH3 + HCl` heated it by 40 K.
/// The same split sits under ferric complexes (`Fe+3` from `Fe+2`) and
/// sulfides (`HS-` from `SO4-2`), so the check covers all three
/// families on every routed database that defines them.
///
/// Literature (NBS/NIST standard enthalpies of formation, aqueous,
/// 298.15 K): NH4+ -132.51, NH3 -80.29, OH- -229.99, H2O(l) -285.83
/// kJ/mol, so `NH4+ + OH- -> NH3 + H2O` is -3.62 and
/// `NH3 + H+ -> NH4+` is -52.22 kJ/mol.
#[test]
fn derived_species_are_priced_against_the_primary_basis() {
    for db in ["wateq4f", "minteq.v4"] {
        let n = 0.01;
        // NH4+ + OH- -> NH3 + H2O: nearly thermoneutral.
        let ions = |nh: &str| {
            vec![
                portion(nh, n, Phase::Aqueous),
                portion("Na+", n, Phase::Aqueous),
                portion("Cl-", n, Phase::Aqueous),
            ]
        };
        let released = heat_released_j(&ions("NH4+"), n, &ions("NH3"), 0.0, &[], db)
            .expect("ammonium/ammonia priced");
        let dh = -released / n / 1e3;
        assert!(
            (dh + 3.62).abs() < 0.6,
            "{db}: NH4+ + OH- -> NH3 + H2O came out {dh:.2} kJ/mol, literature -3.62"
        );
        // NH3 + H+ -> NH4+ (free acid H+ is the basis zero).
        let protonation =
            aqueous_enthalpy("NH4+", db).unwrap() - aqueous_enthalpy("NH3", db).unwrap();
        assert!(
            (protonation + 52.22).abs() < 1.0,
            "{db}: NH3 + H+ -> NH4+ came out {protonation:.2} kJ/mol, literature -52.22"
        );
    }
    // Within every family, a defining reaction's own enthalpy is
    // recovered exactly from the basis: pricing a step against the
    // basis never changes a heat the database states directly.
    let idx = derived::index_for("wateq4f");
    for (species, parent, extra) in [
        ("NH3", "NH4+", 0.0),
        ("FeOH+2", "Fe+3", 0.0),
        (
            "FeCl+2",
            "Fe+3",
            aqueous_enthalpy("Cl-", "wateq4f").unwrap(),
        ),
        ("HS-", "H2S", 0.0),
    ] {
        let stated = idx.species_delta_h_kj[species];
        let basis = aqueous_enthalpy(species, "wateq4f").unwrap()
            - aqueous_enthalpy(parent, "wateq4f").unwrap()
            - extra;
        assert!(
            (basis - stated).abs() < 1e-9,
            "{species} from {parent}: basis gives {basis}, database states {stated}"
        );
    }
    // And the cross-family member is genuinely chained, not left raw.
    assert!(aqueous_enthalpy("NH3", "wateq4f").unwrap() < -700.0);
}

#[test]
fn aqueous_thiocyanate_relabelling_preserves_known_heat_not_unknown_properties() {
    for db in ["wateq4f", "minteq.v4"] {
        let neutralisation =
            heat_released_j(&[], 0.01, &[], 0.0, &[], db).expect("known hydroxide heat");
        assert!(neutralisation > 0.0);
        for moles in [1e-6, 0.001, 0.1] {
            let before = [portion("KSCN", moles, Phase::Aqueous)];
            let after = [
                portion("K+", moles, Phase::Aqueous),
                portion("SCN-", moles, Phase::Aqueous),
            ];
            let relabel = heat_released_j(&before, 0.0, &after, 0.0, &[], db)
                .expect("same aqueous master-basis inventory");
            assert!(relabel.abs() < 1e-12, "{db}: {relabel}");
            let combined = heat_released_j(&before, 0.01, &after, 0.0, &[], db)
                .expect("analytical relabelling cannot suppress known reaction heat");
            assert!((combined - neutralisation).abs() < 1e-10);
        }
        // The crystal has its own formation enthalpy since 2026-12-25:
        // it takes 24.22 kJ/mol to dissolve (NBS 1982).
        let crystal = species_enthalpy("KSCN", Phase::Solid, db).unwrap();
        assert!((crystal + 24.22).abs() < 0.02, "{db}: {crystal}");
        assert!(species_enthalpy("NaHSO3", Phase::Solid, db).is_err());
        for complex in [
            "Fe(SCN)+2",
            "Fe(SCN)2+",
            "Fe(Thiocyanate)+2",
            "Fe(Thiocyanate)2+",
        ] {
            assert!(species_enthalpy(complex, Phase::Aqueous, db).is_err());
        }
        // The copper ammine has a stated heat: 4 NH3 taken up, -92.1 kJ.
        let of = |key: &str| species_enthalpy(key, Phase::Aqueous, db).unwrap();
        let taken_up = of("Cu(NH3)4+2") - 4.0 * of("NH3");
        assert!((taken_up + 92.1).abs() < 0.05, "{db}: {taken_up}");
    }
    // A brine knows the ion since 2026-12-25, and no iron complex of it.
    let ion = species_enthalpy("SCN-", Phase::Aqueous, "pitzer").unwrap();
    let salt = species_enthalpy("KSCN", Phase::Aqueous, "pitzer").unwrap();
    let potassium = species_enthalpy("K+", Phase::Aqueous, "pitzer").unwrap();
    assert!((salt - ion - potassium).abs() < 1e-12);
    let crystal = species_enthalpy("KSCN", Phase::Solid, "pitzer").unwrap();
    assert!((crystal - salt + 24.22).abs() < 0.02, "{crystal} {salt}");
    assert!(species_enthalpy("Fe(SCN)+2", Phase::Aqueous, "pitzer").is_err());
}

/// A solid is where its ions go, less what the trip costs. Both terms
/// belong in this one number: charging the dissolution separately, per
/// event, was the last second path in the balance and it made the
/// answer depend on which solver happened to consume the solid.
#[test]
fn a_solids_enthalpy_is_its_ions_less_the_cost_of_getting_there() {
    // NaHCO3 -> Na+ (0) + HCO3- (-14.6), less +16.7 of dissolution.
    // Taking the dissolution alone gives -16.7 and puts the volcano at
    // +12.2 kJ/mol instead of +26.8. Both look reasonable; one is not.
    let h = species_enthalpy("NaHCO3", Phase::Solid, DB).expect("priced");
    assert!((h - (-31.3)).abs() < 1e-9, "{h}");
    // NaOH -> Na+ (0) + OH- (+55.81), less -44.5 of dissolution. Both
    // halves of `NaOH + HCl` are in this one number.
    let h = species_enthalpy("NaOH", Phase::Solid, DB).expect("priced");
    assert!((h - 100.31).abs() < 1e-9, "{h}");
    // NaCl -> two master species, so it is only its dissolution.
    let h = species_enthalpy("NaCl", Phase::Solid, DB).expect("priced");
    assert!((h - (-3.88)).abs() < 1e-9, "{h}");
}

/// The anhydrous reagent has its own standard reference, independent of
/// any hydrated carbonate phase in the native databases. Both intermediate
/// dissolution and direct precipitation must use that same reference.
#[test]
fn sodium_carbonate_reference_closes_dissolution_and_calcium_cycle_on_each_basis() {
    let data = species::lookup_key("Na2CO3").expect("anhydrous reagent");
    assert_eq!(data.dissolution_enthalpy_kj, Some(-26.656));
    let formula = kerotakis_core::stoich::parse_formula(data.formula).unwrap();
    let products = DISSOCIATION
        .iter()
        .find(|(key, _)| *key == "Na2CO3")
        .unwrap()
        .1;
    let mut dissolved = kerotakis_core::stoich::Formula::default();
    for (key, n) in products {
        let ion = species::lookup_key(key).expect("registered dissociation product");
        let f = kerotakis_core::stoich::parse_formula(ion.formula).unwrap();
        for (element, count) in f.counts {
            *dissolved.counts.entry(element).or_default() += count * n;
        }
        dissolved.charge += f.charge * n;
    }
    assert_eq!(
        formula, dissolved,
        "dissociation preserves atoms and charge"
    );

    for db in ["wateq4f", "minteq.v4", "pitzer"] {
        let before = [portion("Na2CO3", 0.01, Phase::Solid)];
        let ions = [
            portion("Na+", 0.02, Phase::Aqueous),
            portion("CO3-2", 0.01, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &ions, 0.0, &[], db)
            .expect("anhydrous dissolution is priced");
        assert!((q - 266.56).abs() < 1e-9, "{db}: {q} J");
        let reverse = heat_released_j(&ions, 0.0, &before, 0.0, &[], db).unwrap();
        assert!((q + reverse).abs() < 1e-9, "{db}: reverse sign");

        let salts = [
            portion("Na2CO3", 0.01, Phase::Solid),
            portion("CaCl2", 0.01, Phase::Solid),
        ];
        let intermediate = [
            portion("Na2CO3", 0.01, Phase::Solid),
            portion("Ca+2", 0.01, Phase::Aqueous),
            portion("Cl-", 0.02, Phase::Aqueous),
        ];
        let precipitated = [
            portion("CaCO3", 0.01, Phase::Solid),
            portion("Na+", 0.02, Phase::Aqueous),
            portion("Cl-", 0.02, Phase::Aqueous),
        ];
        let direct = heat_released_j(&salts, 0.0, &precipitated, 0.0, &[], db)
            .expect("complete salt and mineral heat");
        let first = heat_released_j(&salts, 0.0, &intermediate, 0.0, &[], db).unwrap();
        let second = heat_released_j(&intermediate, 0.0, &precipitated, 0.0, &[], db).unwrap();
        assert!((direct - first - second).abs() < 1e-9, "{db}: Hess cycle");
        assert!(species_enthalpy("unregistered_carbonate", Phase::Solid, db).is_err());
        assert!(species_enthalpy("NaHSO3", Phase::Solid, db).is_err());
    }
}

/// The native phase reaction, not a nearest curated salt or a registry
/// heat-capacity guess, supplies the solid reference. The pre-existing
/// exact native aqueous-complex heat keeps priority where the database
/// gives one; only its absence admits the analytical master-ion fallback.
/// This preserves a legacy reference, not a new molecular-state claim.
#[test]
fn calcite_reference_prices_solid_and_analytical_aqueous_on_each_routed_basis() {
    for (db, dissolution, native_aqueous) in [
        ("wateq4f", -9.610_648, 3.545 * 4.184),
        ("minteq.v4", -8.0, 16.0),
    ] {
        let index = derived::index_for(db);
        let phase = &index.phases["Calcite"];
        assert_eq!(derived::phase_in_db("Calcite", db), Some("Calcite"));
        assert_eq!(phase.products.len(), 2);
        assert!((phase.delta_h_kj.expect("phase delta H") - dissolution).abs() < 1e-9);
        assert_eq!(
            index.species_delta_h_kj.get("CaCO3").copied(),
            Some(native_aqueous),
            "{db}: explicit aqueous complex reference"
        );
        let solid = species_enthalpy("CaCO3", Phase::Solid, db).expect("Calcite solid");
        let native = species_enthalpy("CaCO3", Phase::Aqueous, db).expect("dissolved CaCO3 amount");
        assert!((solid + dissolution).abs() < 1e-9, "{db}: {solid}");
        assert!((native - native_aqueous).abs() < 1e-12, "{db}: {native}");
    }
    // Pitzer's inline -delta_h is attached to the log_k line; the
    // source parser instead takes the slope of its separate -analytic
    // expression. Differentiate the literal source coefficients by a
    // symmetric finite difference, independently of dbindex's formula.
    let log_k = |t: f64| -67.278 - 5.0767e-2 * t + 29.8956 * t.log10();
    let t = 298.15_f64;
    let dt = 1e-3;
    let slope = (log_k(t + dt) - log_k(t - dt)) / (2.0 * dt);
    let independently_derived =
        8.314_462_618_153_24 * t * t * std::f64::consts::LN_10 * slope / 1000.0;
    assert!((independently_derived + 12.287_557_49).abs() < 1e-5);
    assert!((independently_derived + 12.300_96).abs() > 0.01);
    let indexed = derived::index_for("pitzer").phases["Calcite"]
        .delta_h_kj
        .expect("Pitzer analytic phase reference");
    assert!((indexed - independently_derived).abs() < 1e-6);
    let solid = species_enthalpy("CaCO3", Phase::Solid, "pitzer").expect("Pitzer Calcite");
    assert!((solid + indexed).abs() < 1e-9);
    assert!(
        species_enthalpy("CaCO3", Phase::Aqueous, "pitzer")
            .expect("Pitzer analytical CaCO3")
            .abs()
            < 1e-12
    );
    // Existing curated values and honest unknowns retain their paths.
    assert!((species_enthalpy("NaCl", Phase::Solid, DB).unwrap() + 3.88).abs() < 1e-9);
    assert!(species_enthalpy("NaHSO3", Phase::Solid, DB).is_err());
    assert!(species_enthalpy("CaCO3", Phase::Solid, "unknown-db").is_err());
}

#[test]
fn pseudo_master_alias_is_not_a_new_mineral_reference_and_hydrates_decline() {
    let mut index = dbindex::DbIndex::default();
    // The parser records Alkalinity's HCO3- alias here even though it
    // does not put it in masters. That mapping cannot invent zero heat.
    index.species_element.insert("HCO3-".into(), "C".into());
    assert_eq!(mineral_product_reference("HCO3-", &index), None);
    index.species_delta_h_kj.insert("HCO3-".into(), -14.6);
    assert_eq!(
        mineral_product_reference("HCO3-", &index),
        Some((-14.6, false))
    );
    index.masters.insert(
        "C".into(),
        dbindex::MasterSpecies {
            element: "C".into(),
            species: "HCO3-".into(),
        },
    );
    assert_eq!(
        mineral_product_reference("HCO3-", &index),
        Some((-14.6, true))
    );
    assert_eq!(mineral_product_reference("H2O", &index), Some((0.0, true)));
    assert!(mineral_product_reference("unknown", &index).is_none());
    let gypsum = mineral_reference("gypsum", "wateq4f").expect_err("hydrate water is not priced");
    assert_eq!(
        gypsum.why,
        "hydration water is not balanced by this mineral reference path"
    );
}

/// The strong-acid/strong-base heat is not a special case in here; it
/// is one hydroxide going to water, and the sum says so.
#[test]
fn neutralisation_falls_out_of_the_basis() {
    // A beaker holding 0.1 mol of free base, neutralised to nothing.
    let before = [portion("Na+", 0.1, Phase::Aqueous)];
    let after = [
        portion("Na+", 0.1, Phase::Aqueous),
        portion("Cl-", 0.1, Phase::Aqueous),
    ];
    let q = heat_released_j(&before, 0.1, &after, 0.0, &[], DB).expect("priced");
    // 0.1 mol x -55.81 kJ/mol of enthalpy lost = that much heat out.
    assert!(
        (q - 5581.0).abs() < 1e-6,
        "expected the database's own 55.81 kJ/mol, got {} J",
        q
    );
}

/// Hydrogen sulfide takes 19.07 kJ/mol to leave water (NBS tables: the gas
/// at -20.63, dissolved at -39.7), under the bench's own name for it.
#[test]
fn a_gas_is_priced_under_the_name_the_bench_gives_it() {
    // Both have the gas by its measured curve, 18.9 at 25 C.
    for (db, off) in [("wateq4f", 0.3), ("minteq.v4", 0.3)] {
        let gas = species_enthalpy("hydrogen_sulfide", Phase::Gas, db).expect("priced");
        let water = aqueous_enthalpy("H2S", db).or_else(|| aqueous_enthalpy("H2S(aq)", db));
        let leaving = gas - water.expect("dissolved");
        assert!((leaving - 19.07).abs() < off, "{db}: {leaving}");
    }
}

/// What an acid gives off on its way into much water stands in the neat
/// liquid's price, on every database, and the dissolved acid's is as ever.
#[test]
fn a_neat_weak_acid_carries_its_heat_of_solution() {
    for (key, evolved) in [
        ("CH3COOH", 0.46),
        ("formic_acid", 1.28),
        ("propanoic_acid", -1.27),
        ("butanoic_acid", -0.74),
    ] {
        let neat = species_enthalpy(key, Phase::Liquid, DB).expect("priced");
        let dissolved = species_enthalpy(key, Phase::Aqueous, DB).expect("priced");
        let found = neat - dissolved;
        assert!((found - evolved).abs() < 0.01, "{key}: {found}");
    }
}

/// The reaction this module was written for, and the number the world
/// already knows: +25 to +30 kJ/mol endothermic.
#[test]
fn the_volcano_is_endothermic_and_the_right_size() {
    let before = [
        portion("NaHCO3", 0.02, Phase::Solid),
        portion("CH3COOH", 0.02, Phase::Liquid),
    ];
    let after = [
        portion("Na+", 0.02, Phase::Aqueous),
        portion("CH3COO-", 0.02, Phase::Aqueous),
    ];
    let q =
        heat_released_j(&before, 0.0, &after, 0.0, &[("CO2".into(), 0.02)], DB).expect("priced");
    let kj_per_mol = -q / 1000.0 / 0.02;
    // The whole reaction now, dissolution included, against the
    // literature's +25 to +30 for baking soda and vinegar. Pinned to
    // the BAND rather than to our own figure, so a correction to the
    // registry's enthalpy of dissolution (its +16.7 is flagged as not
    // reproducible) moves the answer without breaking the test.
    assert!(
        (25.0..=30.0).contains(&kj_per_mol),
        "expected +25..30 kJ/mol endothermic, got {kj_per_mol}"
    );
}

/// A spectator nobody can price must not silence a reaction it took no
/// part in — it is on both sides and cancels.
#[test]
fn an_unpriceable_spectator_that_does_not_move_is_harmless() {
    let before = [
        portion("Na+", 0.1, Phase::Aqueous),
        portion("glitter", 1.0, Phase::Solid),
    ];
    let after = [
        portion("Na+", 0.1, Phase::Aqueous),
        portion("Cl-", 0.1, Phase::Aqueous),
        portion("glitter", 1.0, Phase::Solid),
    ];
    assert!(heat_released_j(&before, 0.1, &after, 0.0, &[], DB).is_ok());
}

/// But one that MOVES stops the balance, by name, rather than being
/// charged the nearest number that happens to be to hand.
#[test]
fn something_unpriceable_that_moves_declines_by_name() {
    let before = [portion("glitter", 1.0, Phase::Solid)];
    let after = [portion("glitter", 0.5, Phase::Solid)];
    let err = heat_released_j(&before, 0.0, &after, 0.0, &[], DB).expect_err("declines");
    assert_eq!(err.species, "glitter");
}

/// The basis must not be able to collapse to all-zeros.
///
/// Every fallback in `aqueous_enthalpy` ends at "it is a master
/// species, so it is zero" — which is correct, and is also what a
/// BROKEN PARSE looks like. If `species_delta_h_kj` came back empty,
/// HCO3- would not be found as a species, would be found as
/// Alkalinity's master, and would price at 0.0 instead of -14.6. Every
/// test above would still pass except the two that pin numbers, and
/// every heat in the bench would quietly go to zero without a single
/// refusal, because zero is a number and the balance would sum it
/// happily.
///
/// So assert the corpus is really there before trusting anything drawn
/// from it: a population of enthalpies, and non-zero ones at that.
#[test]
fn the_basis_is_populated_and_not_silently_zero() {
    let idx = derived::index_for(DB);
    assert!(
        idx.species_delta_h_kj.len() > 100,
        "only {} species enthalpies parsed — suspect the parser, not the file",
        idx.species_delta_h_kj.len()
    );
    let nonzero = idx
        .species_delta_h_kj
        .values()
        .filter(|v| **v != 0.0)
        .count();
    assert!(nonzero > 100, "only {nonzero} of them are non-zero");
    let phases = idx
        .phases
        .values()
        .filter(|p| p.delta_h_kj.is_some_and(|d| d != 0.0))
        .count();
    assert!(phases > 50, "only {phases} phase enthalpies");
    // And the three the carbonate and neutralisation answers actually
    // rest on, by name and value — a populated map is not the same as
    // a map containing what this module reads out of it.
    assert!((aqueous_enthalpy("HCO3-", DB).unwrap() + 14.6).abs() < 1e-9);
    assert!((aqueous_enthalpy("OH-", DB).unwrap() - 55.81).abs() < 1e-9);
    assert!(
        (species_enthalpy("CO2", Phase::Gas, DB).unwrap() + 4.06).abs() < 1e-9,
        "the CO2(g) phase enthalpy"
    );
}

/// Every row prices, and a solid prices as its ions LESS its enthalpy
/// of dissolution — both terms, once each. If the dissolution ever
/// leaves this number it becomes an event-driven second path, and the
/// same reaction then costs different amounts depending on which
/// solver consumed the solid.
///
/// Compared against the products directly rather than against the
/// same key priced as aqueous, because those are not always the same
/// substance: minteq.v4 defines an aqueous ION PAIR called `NaHCO3`
/// (`Na+ + H+ + CO3-2 = NaHCO3`, -28.33 kJ/mol) which is a different
/// thing from dissolved sodium bicarbonate, and comparing the two
/// would be comparing a salt with a complex that shares its name.
#[test]
fn a_solid_prices_as_its_ions_less_its_dissolution() {
    for (key, products) in DISSOCIATION {
        let expected: f64 = products
            .iter()
            .map(|(product, n)| {
                aqueous_enthalpy(product, DB)
                    .unwrap_or_else(|| panic!("{key}: no h for product {product}"))
                    * n
            })
            .sum();
        // The rows below the solids arrive ALREADY dissolved and have
        // no dissolution to charge — they only have to price in
        // solution, as the sum of what they are.
        let Some(dissolution) =
            species::lookup(&SpeciesId::new(key)).and_then(|d| d.dissolution_enthalpy_kj)
        else {
            let aqueous = species_enthalpy(key, Phase::Aqueous, DB).unwrap_or_else(|e| {
                panic!(
                    "{key} arrives dissolved and does not price: {} ({})",
                    e.species, e.why
                )
            });
            assert!(
                (aqueous - expected).abs() < 1e-9,
                "{key} in solution: priced {aqueous}, its ions come to {expected}"
            );
            continue;
        };
        let solid = species_enthalpy(key, Phase::Solid, DB)
            .unwrap_or_else(|e| panic!("{key} as a solid: {} ({})", e.species, e.why));
        assert!(
            (solid - (expected - dissolution)).abs() < 1e-9,
            "{key}: priced {solid}, expected its ions ({expected}) less \
             its dissolution ({dissolution})"
        );
        // And it must price in solution too, by whichever route.
        species_enthalpy(key, Phase::Aqueous, DB)
            .unwrap_or_else(|e| panic!("{key} in solution: {} ({})", e.species, e.why));
    }
}

/// A neat liquid acid with a reviewed dissolution enthalpy warms the
/// water it is poured into: liquid -> ions releases -dH_dissolution.
#[test]
fn a_neat_liquid_acid_prices_its_dilution_heat() {
    for key in ["HNO3", "H2SO4"] {
        let data = species::lookup_key(key).expect("registry acid");
        assert_eq!(data.standard_phase, Phase::Liquid, "{key}");
        let dissolution = data
            .dissolution_enthalpy_kj
            .unwrap_or_else(|| panic!("{key}: reviewed dissolution enthalpy"));
        assert!(dissolution < 0.0, "{key}: dilution is exothermic");
        let liquid = species_enthalpy(key, Phase::Liquid, DB).expect("liquid prices");
        let aqueous = species_enthalpy(key, Phase::Aqueous, DB).expect("aqueous prices");
        assert!(
            (aqueous - liquid - dissolution).abs() < 1e-9,
            "{key}: liquid {liquid}, aqueous {aqueous}, dissolution {dissolution}"
        );
    }
    // Without the datum a liquid still prices as its ions.
    let hcl_liquid = species_enthalpy("HCl", Phase::Liquid, DB).expect("HCl liquid");
    let hcl_aqueous = species_enthalpy("HCl", Phase::Aqueous, DB).expect("HCl aqueous");
    assert!((hcl_liquid - hcl_aqueous).abs() < 1e-9);
}

/// TH-009. Quicklime's hydration comes from ONE database that writes
/// both phases with the same convention (minteq.v4 Lime and
/// Portlandite), and is the -65.17 kJ/mol of the standard tables.
#[test]
fn lime_hydration_is_reviewed_and_validated_against_its_own_convention() {
    let h = hydration_enthalpy("CaO").expect("validated hydration");
    // -986.09 + 635.09 + 285.83 in the NBS tables (Wagman et al. 1982).
    assert!((h - (-65.17)).abs() < 0.05, "{h}");
    // The same generic rule owns magnesia (minteq.v4 Periclase less
    // Brucite; standard tables -601.6 - 285.8 -> -924.5, i.e. -37.1).
    let mgo = hydration_enthalpy("MgO").expect("periclase hydration");
    assert!((mgo - (-37.1)).abs() < 1.0, "{mgo}");
    // Nothing without a registry hydroxide partner is invented.
    for oxide in ["Na2O", "CaCO3", "SiO2", "glitter"] {
        assert!(hydration_enthalpy(oxide).is_none(), "{oxide}");
    }
}

/// TH-009 on every route, including wateq4f which has no Lime phase:
/// slaking 0.01 mol releases about 0.65 kJ, and dissolving part of the
/// portlandite adds its own (exothermic) solution heat rather than the
/// old fallback's lone endothermic precipitation term.
#[test]
fn slaking_quicklime_warms_on_every_route() {
    for db in ["wateq4f", "minteq.v4"] {
        let before = [
            portion("water", 5.5509, Phase::Liquid),
            portion("CaO", 0.01, Phase::Solid),
        ];
        let slaked = [
            portion("water", 5.5409, Phase::Liquid),
            portion("Ca(OH)2", 0.01, Phase::Solid),
        ];
        let q = heat_released_j(&before, 0.0, &slaked, 0.0, &[], db).expect("owned");
        assert!((q - 651.7).abs() < 0.5, "{db}: {q} J");
        // The production state: part of the hydroxide dissolved.
        let partly = [
            portion("water", 5.5409, Phase::Liquid),
            portion("Ca(OH)2", 0.007967, Phase::Solid),
            portion("Ca+2", 0.002033, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &partly, 0.004066, &[], db)
            .expect("free hydroxide is supplied by the oxide");
        assert!(q > 651.7 && q < 720.0, "{db}: {q} J");
    }
}

/// TH-015. Neutralising 5 mmol of carried hydroxide with strong acid
/// releases ~55.8 kJ per mole of water formed, ~0.28 kJ here.
#[test]
fn carried_hydroxide_neutralised_by_acid_releases_its_heat() {
    for db in ["wateq4f", "minteq.v4"] {
        let mixed = [
            portion("water", 5.5509, Phase::Liquid),
            portion("Na+", 0.005, Phase::Aqueous),
            portion("Cl-", 0.005, Phase::Aqueous),
        ];
        let q = heat_released_j(&mixed, 0.005, &mixed, 1e-7, &[], db).expect("priced");
        assert!(q > 270.0 && q < 285.0, "{db}: {q} J");
    }
}

/// Negative: table salt dissolving is small and endothermic (+3.88
/// kJ/mol), not a reaction heat.
#[test]
fn table_salt_dissolution_is_near_zero_and_endothermic() {
    for db in ["wateq4f", "minteq.v4"] {
        let before = [portion("NaCl", 0.01, Phase::Solid)];
        let after = [
            portion("Na+", 0.01, Phase::Aqueous),
            portion("Cl-", 0.01, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
        assert!((q - (-38.8)).abs() < 1e-9, "{db}: {q} J");
    }
}

/// Potassium nitrate has no registry enthalpy and no Niter on the
/// shipped routes; llnl.dat's Niter (`KNO3 = K+ + NO3-`, +35.48 kJ/mol)
/// is used because both ions are basis species of the routed database.
/// Dissolving it COOLS the vessel (TH-007), by ~35 kJ/mol.
#[test]
fn potassium_nitrate_dissolution_is_priced_from_llnl_niter() {
    for db in ["wateq4f", "minteq.v4", "pitzer"] {
        let before = [
            portion("water", 2.775, Phase::Liquid),
            portion("KNO3", 0.2967, Phase::Solid),
        ];
        let after = [
            portion("water", 2.775, Phase::Liquid),
            portion("K+", 0.2967, Phase::Aqueous),
            portion("NO3-", 0.2967, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
        assert!((q - (-35_479.4 * 0.2967)).abs() < 1e-6, "{db}: {q} J");
        assert_eq!(
            solid_route("KNO3", db).unwrap().route,
            SolidRoute::Reference {
                source: "llnl.dat",
                phase: "Niter".into()
            }
        );
    }
}

/// Sodium nitrate has no dissolution reaction in any vendored database;
/// the NBS 1982 formation enthalpies of the solid (-467.85 kJ/mol), Na+
/// (-240.12) and NO3- (-205.0) give the 22.7 kJ/mol it takes up.
#[test]
fn a_solid_without_a_database_reaction_is_priced_by_formation() {
    for db in ["wateq4f", "minteq.v4"] {
        let before = [portion("NaNO3", 0.1, Phase::Solid)];
        let after = [
            portion("Na+", 0.1, Phase::Aqueous),
            portion("NO3-", 0.1, Phase::Aqueous),
        ];
        let q = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect("priced");
        assert!((q + 2273.0).abs() < 10.0, "{db}: {q} J");
    }
}

/// Negative: potassium hydrogen phthalate has neither a reviewed dissolution
/// reaction nor a formation enthalpy here, so a step that dissolves it
/// declines whole.
#[test]
fn an_unsupported_solid_is_refused_whole() {
    for db in ["wateq4f", "minteq.v4"] {
        let before = [portion("KHP", 0.1, Phase::Solid)];
        let after = [
            portion("K+", 0.1, Phase::Aqueous),
            portion("phthalic_acid", 0.1, Phase::Aqueous),
        ];
        let err = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect_err("refused");
        assert_eq!(err.species, "KHP", "{db}");
    }
}

/// A trace mover with no reviewed enthalpy anywhere is bounded, not
/// allowed to veto the salt's own heat: 8 g of copper sulfate in 500 mL
/// precipitates 5.5e-5 mol of antlerite. Its worst case on the route
/// (Σ|Δn| × the largest phase |ΔH|) is a few tens of joules, so with a
/// thermometer-sized tolerance the priced heat is charged; the strict
/// ledger and a non-trace mover still refuse.
#[test]
fn a_trace_unpriced_mover_is_bounded_and_a_large_one_is_not() {
    let db = "wateq4f";
    let before = [portion("CuSO4", 0.05, Phase::Solid)];
    let trace = 5.5e-5;
    let after = [
        portion("Cu+2", 0.05 - 3.0 * trace, Phase::Aqueous),
        portion("SO4-2", 0.05 - trace, Phase::Aqueous),
        portion("antlerite", trace, Phase::Solid),
    ];
    let clean = [
        portion("Cu+2", 0.05, Phase::Aqueous),
        portion("SO4-2", 0.05, Phase::Aqueous),
    ];
    let strict = heat_released_j(&before, 0.0, &after, 0.0, &[], db).expect_err("strict");
    assert_eq!(strict.species, "antlerite");

    let quote = heat_quote(&before, 0.0, &after, 0.0, &[], db).expect("quoted");
    assert_eq!(quote.unpriced.as_ref().unwrap().species, "antlerite");
    let bound_j = quote.unpriced_bound_j;
    assert!(bound_j > 0.0 && bound_j < 15.0, "bound {bound_j} J");
    let family = unpriced_ceiling_kj("antlerite", db);
    assert!(
        family > 0.0 && family < largest_phase_enthalpy_kj(db),
        "copper-and-sulfur phases bound antlerite more tightly than the file: {family}"
    );
    let q = quote.released_j;
    let full = heat_released_j(&before, 0.0, &clean, 0.0, &[], db).expect("priced");
    assert!(q > 0.0, "copper sulfate dissolving warms: {q} J");
    assert!((q - full).abs() < full.abs() * 0.05, "{q} vs {full}");

    let lots = [
        portion("Cu+2", 0.02, Phase::Aqueous),
        portion("SO4-2", 0.04, Phase::Aqueous),
        portion("antlerite", 0.01, Phase::Solid),
    ];
    let lots = heat_quote(&before, 0.0, &lots, 0.0, &[], db).expect("quoted");
    assert!(
        lots.unpriced_bound_j > 2090.0 * 0.1,
        "a material mover is not a trace"
    );
}

/// Blue crystals: chalcanthite is priced from the routed database's own
/// Chalcanthite with its five waters balanced, so crystallising it from
/// copper sulfate solution releases heat instead of declining.
#[test]
fn chalcanthite_crystallisation_stays_priced_on_both_routes() {
    for db in ["wateq4f", "minteq.v4"] {
        let solution = [
            portion("water", 5.0, Phase::Liquid),
            portion("Cu+2", 0.01, Phase::Aqueous),
            portion("SO4-2", 0.01, Phase::Aqueous),
        ];
        let crystals = [
            portion("water", 4.95, Phase::Liquid),
            portion("chalcanthite", 0.01, Phase::Solid),
        ];
        let route = solid_route("chalcanthite", db).expect("priced").route;
        assert_eq!(
            route,
            SolidRoute::Reference {
                source: if db == "wateq4f" {
                    "wateq4f"
                } else {
                    "minteq.v4"
                },
                phase: "Chalcanthite".into()
            },
            "{db}"
        );
        // Endothermic dissolution (+6.0 kJ/mol) means crystallising
        // releases about 60 J here, whatever the ion-pair basis.
        let q = heat_released_j(&solution, 0.0, &crystals, 0.0, &[], db).expect("priced");
        assert!(q > 0.0 && q < 200.0, "{db}: {q} J");
    }
}

/// Hydrates and hydroxides written with left-hand protons now balance
/// over every term: gypsum and brucite are owned on the default route.
#[test]
fn hydrates_and_proton_written_hydroxides_balance_every_term() {
    for key in ["gypsum", "epsomite", "Mg(OH)2", "SiO2", "MgO"] {
        assert!(
            species_enthalpy(key, Phase::Solid, "wateq4f").is_ok(),
            "{key}: {:?}",
            solid_route(key, "wateq4f")
        );
    }
    // Brucite consumes two protons: it is a hydroxide supplier.
    assert!((hydroxide_equivalents("Mg(OH)2", "wateq4f") - 2.0).abs() < 1e-12);
    assert!((hydroxide_equivalents("MgO", "wateq4f") - 2.0).abs() < 1e-12);
    assert_eq!(hydroxide_equivalents("KNO3", "wateq4f"), 0.0);
}

/// Boundary: an exact-zero `delta_h` is a placeholder, not a datum, and
/// a species the routed database prices by a reaction the source does
/// not also write (Fe+3 is not a wateq4f basis species) is not mixed.
#[test]
fn placeholders_and_unlinked_conventions_are_refused() {
    let zero = solid_route("octacalcium_phosphate", "minteq.v4").expect_err("placeholder");
    assert_eq!(
        zero.why,
        "the reviewed phase states an exact-zero enthalpy placeholder"
    );
    // The reference phase of iron(III) chloride has iron on another
    // convention than the route; its formation heats price it instead.
    assert_eq!(
        solid_route("FeCl3", "wateq4f").unwrap().route,
        SolidRoute::Formation
    );
    // Elemental solids are owned by displacement, never by this path.
    assert!(solid_route("Zn", "wateq4f").is_err());
}

/// A bulk salt without a database phase is priced by Hess's law, and only
/// where solid and ions all have a value.
#[test]
fn formation_enthalpies_price_a_bulk_salt() {
    // Heat of dissolving to the ideal ions, kJ/mol, by hand from the
    // same tables.
    for (salt, ions, expected) in [
        ("LiCl", vec![("Li+", 1.0), ("Cl-", 1.0)], -37.04),
        ("BaCl2·2H2O", vec![("Ba+2", 1.0), ("Cl-", 2.0)], 16.51),
        ("NH4Br", vec![("NH4+", 1.0), ("Br-", 1.0)], 16.77),
        ("FeCl3·6H2O", vec![("Fe+3", 1.0), ("Cl-", 3.0)], -41.16),
    ] {
        let priced = solid_route(salt, "wateq4f").unwrap();
        assert_eq!(priced.route, SolidRoute::Formation, "{salt}");
        let dissolved: f64 = ions
            .iter()
            .map(|(ion, n)| n * aqueous_enthalpy(ion, "wateq4f").unwrap())
            .sum();
        let heat = dissolved - priced.enthalpy_kj;
        assert!((heat - expected).abs() < 0.02, "{salt}: {heat}");
    }
    // No formation enthalpy, no price.
    assert!(solid_route("K2MnO4", "wateq4f").is_err());
}

/// A database that keeps an oxidation state on a zero of its own, or
/// prints a wrong unit, would charge a wrong heat without a word. So
/// every redox species it prices is held against the NBS tables.
#[test]
fn redox_species_agree_with_the_nbs_tables() {
    use kerotakis_core::{formation, stoich};
    let oxygens = |key: &str| {
        let formula = stoich::parse_formula(species::lookup_key(key).unwrap().formula).unwrap();
        formula.counts.get("O").copied().unwrap_or(0.0)
    };
    let formed = |key: &str| formation::enthalpy_kj(key, Phase::Aqueous).unwrap();
    let mut compared = 0;
    for db in derived::DB_TAGS {
        for (key, ion, n) in [
            ("Fe+3", "Fe+2", 1.0),
            ("Cu+1", "Cu+2", 1.0),
            ("MnO4-", "Mn+2", 1.0),
            ("Cr2O7-2", "CrO4-2", 2.0),
            ("Cr+3", "CrO4-2", 1.0),
            ("NO2-", "NO3-", 1.0),
            ("HS-", "SO4-2", 1.0),
            ("SO3-2", "SO4-2", 1.0),
            ("HSO3-", "SO4-2", 1.0),
            ("SO2", "SO4-2", 1.0),
            ("S2O3-2", "SO4-2", 2.0),
            ("S4O6-2", "SO4-2", 4.0),
            ("ClO-", "Cl-", 1.0),
            ("HClO", "Cl-", 1.0),
            ("Cl2", "Cl-", 2.0),
            ("Br2", "Br-", 2.0),
            ("I2", "I-", 2.0),
        ] {
            let price = |k| species_enthalpy(k, Phase::Aqueous, db).ok();
            let (Some(have), Some(base)) = (price(key), price(ion)) else {
                continue;
            };
            let waters = oxygens(key) - n * oxygens(ion);
            let want = formed(key) - n * formed(ion) + waters * 285.83;
            assert!(
                (have - n * base - want).abs() < 8.0,
                "{db} {key}: {:.1}, NBS {want:.1} kJ/mol",
                have - n * base
            );
            compared += 1;
        }
    }
    assert!(compared > 25, "{compared}");
}

/// Manganese dioxide goes into solution only by redox, so its price comes
/// from formation enthalpies on the manganese(II) of each database.
#[test]
fn manganese_dioxide_is_priced_beside_permanganate() {
    // MnO2 + 4 H+ + 2 e- -> Mn+2 + 2 H2O: -220.75 - 571.66 + 520.03 kJ.
    for db in ["minteq.v4", "wateq4f"] {
        let ion = species_enthalpy("Mn+2", Phase::Aqueous, db).unwrap();
        let solid = species_enthalpy("MnO2", Phase::Solid, db).unwrap();
        assert!((ion - solid + 272.38).abs() < 0.01, "{db}: {}", ion - solid);
    }
    // The two scales meet: 2 MnO4- + 3 Mn+2 + 2 H2O -> 5 MnO2 + 4 H+.
    let h = |key, phase| species_enthalpy(key, phase, "minteq.v4").unwrap();
    let heat = 5.0 * h("MnO2", Phase::Solid)
        - 2.0 * h("MnO4-", Phase::Aqueous)
        - 3.0 * h("Mn+2", Phase::Aqueous);
    let hess = 5.0 * -520.03 + 2.0 * 541.4 + 3.0 * 220.75 + 2.0 * 285.83;
    assert!((heat - hess).abs() < 3.0, "{heat} against {hess}");
}

/// Hydroxide that a reaction made is priced; hydroxide that only balances
/// ions poured without their partner is not.
#[test]
fn hydroxide_from_a_reaction_is_priced_and_from_bare_ions_is_not() {
    let portion = |key: &str, moles, phase| Portion {
        species: SpeciesId::new(key),
        moles: Moles(moles),
        phase,
    };
    let aq = |key, moles| portion(key, moles, Phase::Aqueous);
    let before = [
        aq("Na+", 0.006),
        aq("SO3-2", 0.003),
        aq("K+", 0.002),
        aq("MnO4-", 0.002),
    ];
    let after = [
        aq("Na+", 0.006),
        aq("SO4-2", 0.003),
        aq("K+", 0.002),
        portion("MnO2", 0.002, Phase::Solid),
    ];
    let quote = heat_quote(&before, 0.0, &after, 0.002, &[], "minteq.v4").unwrap();
    assert!(quote.unpriced.is_none(), "{:?}", quote.unpriced);
    // 476.4 kJ per permanganate from the formation enthalpies.
    assert!(
        (quote.released_j - 953.0).abs() < 10.0,
        "{}",
        quote.released_j
    );
    let bare = [aq("Na+", 0.002)];
    assert!(heat_quote(&bare, 0.0, &bare, 0.002, &[], "minteq.v4").is_err());
}
