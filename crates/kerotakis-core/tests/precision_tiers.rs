//! WS-A: every shelf entry carries a precision/source tier for the scalars
//! the runtime reads, the bulk reagent set is reachable by key and routed
//! like any registry species, and a dissolved metal held mostly as an
//! anionic complex is named by that complex.
use kerotakis_core::precision::{self, Tier, REQUIRED_FIELDS};
use kerotakis_core::species::{self, Phase};
use kerotakis_core::vessel::{SolutionInfo, SpeciesDetail};
use kerotakis_core::*;

#[test]
fn every_registry_entry_has_a_tier_for_every_required_field() {
    let mut missing = Vec::new();
    for s in species::all_species() {
        let tiers = precision::tiers_for(s.key);
        for field in REQUIRED_FIELDS {
            if !tiers.iter().any(|t| t.field == *field) {
                missing.push(format!("{}.{field}", s.key));
            }
        }
        for t in &tiers {
            if t.tier == Tier::Estimated {
                assert!(
                    t.method.is_some_and(|m| !m.is_empty()),
                    "{}.{}: an estimate must name its method",
                    s.key,
                    t.field
                );
            }
            assert!(!t.source.is_empty(), "{}.{}: no source", s.key, t.field);
        }
    }
    assert!(missing.is_empty(), "entries without a tier: {missing:?}");
}

#[test]
fn the_bulk_set_is_large_and_reachable_by_key() {
    let bulk = precision::bulk_registry();
    assert!(bulk.len() >= 150, "only {} bulk reagents", bulk.len());
    for key in [
        "NiSO4",
        "MnSO4",
        "Na2C2O4",
        "LiCl",
        "K2MnO4",
        "methyl_acetate",
        "Pb(OH)2",
        "Mn(OH)2",
        "SrCl2",
        "CaC2O4·H2O",
    ] {
        let s = species::lookup_key(key).unwrap_or_else(|| panic!("{key} not found"));
        assert!(s.molar_mass > 0.0 && s.density > 0.0, "{key}");
        assert!(precision::is_bulk(key), "{key}");
    }
    // Curated rows always win: KNO3 is the curated row, not a bulk one.
    assert!(!precision::is_bulk("KNO3"));
}

#[test]
fn bulk_molar_masses_agree_with_the_formula() {
    // A cross-check against the curated rows that share an anion: the
    // generator's arithmetic and the registry's own must agree.
    let li = species::lookup_key("LiCl").unwrap().molar_mass;
    assert!((li - 42.39).abs() < 0.01, "LiCl {li}");
    let ni = species::lookup_key("NiSO4").unwrap().molar_mass;
    assert!((ni - 154.75).abs() < 0.01, "NiSO4 {ni}");
}

#[test]
fn bulk_liquids_are_classified_and_carry_a_sourced_heat_capacity() {
    for s in precision::bulk_registry() {
        if s.standard_phase == Phase::Liquid {
            assert!(nonaqueous::liquid_medium(s.key).is_some(), "{}", s.key);
            assert!(s.heat_capacity > 0.0, "{}", s.key);
        }
    }
}

#[test]
fn flame_colours_come_with_the_cation() {
    assert_eq!(
        species::lookup_key("LiCl").unwrap().flame_colour,
        Some("crimson red")
    );
    assert_eq!(
        species::lookup_key("SrCl2").unwrap().flame_colour,
        Some("crimson red")
    );
    assert_eq!(
        species::lookup_key("Ba(NO3)2").unwrap().flame_colour,
        Some("apple green")
    );
}

fn zinc_in_lye() -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(2.775), Phase::Liquid);
    v.deposit(SpeciesId::new("Zn+2"), Moles(2e-5), Phase::Aqueous);
    v.deposit(SpeciesId::new("Na+"), Moles(0.01), Phase::Aqueous);
    v.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: SolutionScope::Complete,
        solvent_kg: Some(0.05),
        particle_molality: None,
        ph: 13.1,
        ionic_strength: 0.2,
        pe: None,
        redox: vec![],
        species: vec![
            SpeciesDetail {
                name: "Zn(OH)4-2".into(),
                molality: 3.2e-4,
                activity: 1e-4,
            },
            SpeciesDetail {
                name: "Zn(OH)3-".into(),
                molality: 6.0e-5,
                activity: 4e-5,
            },
            SpeciesDetail {
                name: "Zn+2".into(),
                molality: 1e-12,
                activity: 1e-13,
            },
        ],
        provenance: None,
    });
    v
}

#[test]
fn zinc_in_strong_base_is_named_by_its_dominant_zincate() {
    let v = zinc_in_lye();
    let info = v.solution.as_ref().unwrap();
    let (form, share) = render::dominant_opposite_form(info, "Zn+2").expect("zincate");
    assert_eq!(form, "Zn(OH)4-2");
    assert!(share > 0.8 && share < 0.85, "{share}");
    let text = render_vessel_in(&v, Register::LV1, Locale::EN).join("\n");
    assert!(text.contains("% as Zn(OH)4-2"), "{text}");
    // A cation that stays a cation is not relabelled.
    assert!(render::dominant_opposite_form(info, "Na+").is_none());
}
